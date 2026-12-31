//! Moteur de simulation hydraulique (docs/CADRAGE.md §3).
//!
//! Réseau à paramètres localisés : une conduite et ses raccords forment un
//! nœud dont l'inconnue est la pression ; les composants y font entrer ou
//! sortir du débit ; les tiges de vérin (position, vitesse) et les moteurs
//! hydrauliques (vitesse) ajoutent leurs états mécaniques. Intégration
//! d'Euler implicite, Newton à chaque pas (jacobien par différences finies),
//! pas adaptatif. Les nœuds stockent un volume d'huile par compressibilité
//! (et par l'accumulateur) : le bilan de volume est exact.
//!
//! Pneumatique (docs/CADRAGE.md §3.4) : un nœud où arrive un orifice
//! pneumatique est un nœud d'air ; il conserve la masse (air à température
//! constante) et les composants y échangent des débits massiques (orifices
//! ISO 6358). Les pressions restent relatives, comme en hydraulique.
//!
//! Le moteur ne dépend d'aucune interface : [`Simulation::advance`] fait
//! avancer le temps, les accesseurs lisent pressions, débits et positions.

mod elec;
mod laws;
mod linalg;

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::fmt;

use crate::catalog::{
    Cam, CoilSide, Command, ComponentKind, Params, PneuCenter, PortDomain, Side, ValveCenter, ValvePosition,
};
use crate::circuit::{Circuit, ComponentId, PortRef, Rotation};
use crate::load::LoadLaw;
use crate::units::{cm3_to_m3, lpm_to_m3s, mm2_to_m2, rpm_to_rad_s, GRAVITY};
use laws::{restriction_conductance, RHO_ANR, R_AIR};

pub use elec::Potential;
pub use laws::Laws;

/// Pas de temps minimal (s) avant de déclarer l'échec.
const H_MIN: f64 = 1.0e-9;
const MAX_NEWTON: usize = 25;

/// Orifices au plus par composant (distributeur 5/2 et ses pilotages).
const MAX_PORTS: usize = 8;
/// Générateur de vide : conductances de la buse et de l'aspiration
/// (m³/(s·Pa)), vide maximal (Pa) atteint dès la pression d'alimentation
/// VACUUM_FULL_SUPPLY (Pa).
const VACUUM_NOZZLE_C: f64 = 0.3e-3 / 1.0e5;
const VACUUM_SUCTION_C: f64 = 0.15e-3 / 1.0e5;
const VACUUM_DEPTH: f64 = 0.88e5;
const VACUUM_FULL_SUPPLY: f64 = 4.0e5;
/// Retombée d'un pilotage pneumatique sous sa pression de basculement (Pa).
const PILOT_HYSTERESIS: f64 = 0.5e5;
/// Distributeur hydraulique piloté (orifices X, Y) : basculement et
/// retombée (Pa).
const HYD_PILOT: f64 = 5.0e5;
const HYD_PILOT_HYSTERESIS: f64 = 1.0e5;
/// Pressostat : retombée sous le seuil, en part du seuil, au moins
/// PRESSURE_SWITCH_MIN_HYSTERESIS (Pa).
const PRESSURE_SWITCH_HYSTERESIS: f64 = 0.05;
const PRESSURE_SWITCH_MIN_HYSTERESIS: f64 = 0.2e5;
/// Diviseur de débit : cylindrée totale de ses deux éléments (m³/tr).
const DIVIDER_DISPLACEMENT: f64 = 10.0e-6;
/// Course de la tige sur laquelle elle appuie sur un galet (m).
const CAM_TRAVEL: f64 = 2.0e-3;
/// Galet escamotable : posé un peu avant la fin de course (m), il n'est
/// actionné que par une tige qui va vers lui plus vite que ONE_WAY_SPEED
/// (m/s).
const ONE_WAY_TRAVEL: f64 = 8.0e-3;
const ONE_WAY_SPEED: f64 = 5.0e-3;

/// Échelles de convergence de Newton, par nature d'inconnue.
const SCALE_P: f64 = 10.0; // Pa
const SCALE_X: f64 = 1.0e-7; // m
const SCALE_V: f64 = 1.0e-7; // m/s
const SCALE_W: f64 = 1.0e-5; // rad/s

#[derive(Debug, Clone, PartialEq)]
pub enum SimError {
    /// Le calcul ne converge plus (montage physiquement impossible, par
    /// exemple une pompe débitant dans un circuit fermé sans limiteur).
    NoConvergence { time: f64 },
    /// Un composant ou une conduite a changé depuis le démarrage.
    TopologyChanged,
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SimError::NoConvergence { time } => write!(
                f,
                "le calcul ne converge plus à t = {time:.3} s : vérifier le montage (limiteur de pression ? orifice libre ?)"
            ),
            SimError::TopologyChanged => write!(f, "le schéma a changé : relancer la simulation"),
        }
    }
}

impl std::error::Error for SimError {}

/// État d'une tige de vérin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RodState {
    pub position_mm: f64,
    pub velocity_mm_s: f64,
    /// Sortie relative (0 rentrée, 1 sortie).
    pub extension: f64,
}

/// Mise en équation d'un composant.
#[derive(Clone, Debug)]
struct Element {
    id: ComponentId,
    params: Params,
    /// Nœud de chaque orifice, dans l'ordre de `ComponentKind::ports` ;
    /// `usize::MAX` pour un arbre (domaine mécanique).
    nodes: Vec<usize>,
    /// Première inconnue mécanique (x puis v pour un vérin, ω pour un moteur).
    mech: Option<usize>,
    /// Pompe : moteur qui l'entraîne.
    driver: Option<ComponentId>,
    /// Vitesse d'entraînement d'une pompe (rad/s).
    speed: f64,
    /// Vérin : sens de la pesanteur sur la sortie de tige (-1 tige en haut,
    /// +1 tige en bas, 0 horizontal).
    gravity: f64,
    /// Charges posées au bout de la tige.
    loads: Vec<LoadLaw>,
    /// Composant relié à des nœuds d'air : débits massiques (kg/s).
    air: bool,
    /// Distributeur automatique : signal présent à gauche, à droite
    /// (hystérésis du pilotage).
    signals: [bool; 2],
}

pub struct Simulation {
    /// Paramètres du calcul, relus à chaque avance (réglables en marche).
    laws: Laws,
    /// Nœud fixé à la pression atmosphérique (réservoir, échappement libre).
    fixed: Vec<bool>,
    /// Nœud d'air (pneumatique) : on y conserve la masse.
    air: Vec<bool>,
    /// Inconnue de chaque nœud (aucune pour un nœud fixé).
    var: Vec<Option<usize>>,
    /// Nœud de chaque orifice hydraulique.
    port_node: HashMap<(ComponentId, &'static str), usize>,
    elements: Vec<Element>,
    /// Moteurs électriques et thermiques : vitesse (tr/min). Ils ne sont pas
    /// mis en équation.
    motors: HashMap<ComponentId, f64>,
    /// Accumulateurs : (nœud, volume m³, gonflage Pa).
    accumulators: Vec<(usize, f64, f64)>,
    /// Inconnues : pressions des nœuds libres, puis états mécaniques.
    u: Vec<f64>,
    scale: Vec<f64>,
    time: f64,
    h: f64,
    /// Débit entrant dans chaque composant par chaque orifice (m³/s).
    port_flow: HashMap<(ComponentId, &'static str), f64>,
    /// Empreinte de la topologie (composants et conduites).
    topology: Vec<(ComponentId, ComponentKind)>,
    connections: usize,
    /// Partie commande électrique : bornes réunies par les fils, et état.
    wiring: elec::Wiring,
    elec: elec::State,
    /// Durée tenue pendant sa saisie (relais temporisé, s).
    held_delay: Option<(ComponentId, f64)>,
}

struct UnionFind(Vec<usize>);

impl UnionFind {
    fn find(&mut self, i: usize) -> usize {
        let mut r = i;
        while self.0[r] != r {
            r = self.0[r];
        }
        let mut i = i;
        while self.0[i] != r {
            let next = self.0[i];
            self.0[i] = r;
            i = next;
        }
        r
    }

    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.0[ra] = rb;
        }
    }
}

fn piston_area(d_mm: f64) -> f64 {
    let r = d_mm * 1.0e-3 / 2.0;
    std::f64::consts::PI * r * r
}

/// Sections (fond, côté tige) et course d'un vérin, en SI.
fn cylinder_geometry(params: &Params) -> Option<(f64, f64, f64)> {
    match *params {
        Params::DoubleActingCylinder {
            piston_diameter_mm,
            rod_diameter_mm,
            stroke_mm,
            ..
        }
        | Params::SingleActingCylinder {
            piston_diameter_mm,
            rod_diameter_mm,
            stroke_mm,
            ..
        }
        | Params::PneuDoubleActingCylinder {
            piston_diameter_mm,
            rod_diameter_mm,
            stroke_mm,
            ..
        }
        | Params::PneuSingleActingCylinder {
            piston_diameter_mm,
            rod_diameter_mm,
            stroke_mm,
            ..
        } => {
            let cap = piston_area(piston_diameter_mm);
            Some((cap, cap - piston_area(rod_diameter_mm), stroke_mm * 1.0e-3))
        }
        Params::DoubleRodCylinder {
            piston_diameter_mm,
            rod_diameter_mm,
            stroke_mm,
            ..
        } => {
            let annulus = piston_area(piston_diameter_mm) - piston_area(rod_diameter_mm);
            Some((annulus, annulus, stroke_mm * 1.0e-3))
        }
        _ => None,
    }
}

/// Vérin rotatif : cylindrée par radian (m³/rad) et angle (rad).
fn rotary_geometry(params: &Params) -> Option<(f64, f64)> {
    match *params {
        Params::RotaryActuator {
            displacement_cm3,
            angle_deg,
            ..
        } => Some((cm3_to_m3(displacement_cm3) / TAU, angle_deg.to_radians())),
        _ => None,
    }
}

/// Composant à une seule inconnue mécanique, une vitesse de rotation.
fn spins(kind: ComponentKind) -> bool {
    matches!(kind, ComponentKind::HydraulicMotor | ComponentKind::FlowDivider)
}

/// Passages ouverts d'un distributeur : paires d'orifices reliés.
fn valve_passages(params: &Params) -> &'static [(&'static str, &'static str)] {
    match *params {
        Params::Valve43 { center, position, .. } => match position {
            ValvePosition::Left => &[("P", "A"), ("B", "T")],
            ValvePosition::Right => &[("P", "B"), ("A", "T")],
            ValvePosition::Center => match center {
                ValveCenter::Closed => &[],
                ValveCenter::Tandem => &[("P", "T")],
                ValveCenter::Open => &[("P", "T"), ("A", "T"), ("B", "T")],
                ValveCenter::Float => &[("A", "T"), ("B", "T")],
            },
        },
        Params::Valve42 { actuated, .. } => {
            if actuated {
                &[("P", "A"), ("B", "T")]
            } else {
                &[("P", "B"), ("A", "T")]
            }
        }
        Params::Valve32 {
            normally_open,
            actuated,
            ..
        } => {
            if actuated != normally_open {
                &[("P", "A")]
            } else {
                &[("A", "T")]
            }
        }
        Params::Valve22 {
            normally_open,
            actuated,
            ..
        } => {
            if actuated != normally_open {
                &[("P", "A")]
            } else {
                &[]
            }
        }
        Params::PneuValve32 {
            normally_open,
            actuated,
            ..
        } => {
            if actuated != normally_open {
                &[("1", "2")]
            } else {
                &[("2", "3")]
            }
        }
        Params::PneuValve52 { actuated, .. } => {
            if actuated {
                &[("1", "4"), ("2", "3")]
            } else {
                &[("1", "2"), ("4", "5")]
            }
        }
        Params::PneuValve53 { center, position, .. } => match position {
            ValvePosition::Left => &[("1", "4"), ("2", "3")],
            ValvePosition::Right => &[("1", "2"), ("4", "5")],
            ValvePosition::Center => match center {
                PneuCenter::Closed => &[],
                PneuCenter::Exhaust => &[("4", "5"), ("2", "3")],
                PneuCenter::Pressure => &[("1", "4"), ("1", "2")],
            },
        },
        _ => &[],
    }
}

/// Came actionnée par la tige d'un vérin (galet, fin de course) : à
/// CAM_TRAVEL de sa fin de course, ou, escamotable, au passage de la tige
/// qui va vers elle.
fn cam_actuated(cam: Cam, rods: &[(ComponentId, f64, f64, f64)]) -> bool {
    rods.iter().any(|&(id, x, v, stroke)| {
        id == cam.cylinder
            && match (cam.extended, cam.one_way) {
                (true, false) => x >= stroke - CAM_TRAVEL,
                (false, false) => x <= CAM_TRAVEL,
                (true, true) => x >= stroke - ONE_WAY_TRAVEL && v > ONE_WAY_SPEED,
                (false, true) => x <= ONE_WAY_TRAVEL && v < -ONE_WAY_SPEED,
            }
    })
}

fn port_index(kind: ComponentKind, id: &str) -> usize {
    kind.ports().iter().position(|p| p.id == id).unwrap_or(usize::MAX)
}

impl Simulation {
    /// Met le montage en équations. Tiges rentrées, circuit à la pression
    /// atmosphérique, moteurs démarrés.
    pub fn new(circuit: &Circuit) -> Self {
        // Un indice par orifice hydraulique de chaque composant.
        let mut flat: HashMap<(ComponentId, &'static str), usize> = HashMap::new();
        for c in &circuit.components {
            for p in c.kind().ports() {
                if p.domain.is_fluid() {
                    let n = flat.len();
                    flat.insert((c.id, p.id), n);
                }
            }
        }
        let mut uf = UnionFind((0..flat.len()).collect());
        for c in circuit.components.iter().filter(|c| c.kind() == ComponentKind::Tee) {
            let ports = c.kind().ports();
            for p in &ports[1..] {
                uf.union(flat[&(c.id, ports[0].id)], flat[&(c.id, p.id)]);
            }
        }
        let key = |r: &PortRef| {
            let c = circuit.component(r.component)?;
            let spec = c.kind().port(&r.port)?;
            spec.domain.is_fluid().then_some((c.id, spec.id))
        };
        for conn in &circuit.connections {
            if let (Some(a), Some(b)) = (key(&conn.a), key(&conn.b)) {
                uf.union(flat[&a], flat[&b]);
            }
        }
        // Nœuds numérotés dans l'ordre des racines.
        let mut root_node: HashMap<usize, usize> = HashMap::new();
        let mut port_node = HashMap::new();
        let mut entries: Vec<_> = flat.iter().map(|(k, v)| (*v, *k)).collect();
        entries.sort();
        for (i, k) in entries {
            let root = uf.find(i);
            let n = root_node.len();
            let node = *root_node.entry(root).or_insert(n);
            port_node.insert(k, node);
        }
        let n_nodes = root_node.len();
        let mut fixed = vec![false; n_nodes];
        let mut air = vec![false; n_nodes];
        for c in &circuit.components {
            for p in c.kind().ports() {
                let Some(&n) = port_node.get(&(c.id, p.id)) else {
                    continue;
                };
                air[n] |= p.domain == PortDomain::Pneumatic;
                // Échappement laissé libre : ouvert à l'atmosphère.
                if p.vent && !circuit.is_connected(&PortRef::new(c.id, p.id)) {
                    fixed[n] = true;
                }
            }
        }
        let mut accumulators = Vec::new();
        for c in &circuit.components {
            match c.params {
                Params::Tank => fixed[port_node[&(c.id, "port")]] = true,
                Params::Accumulator {
                    volume_l,
                    precharge_bar,
                } => accumulators.push((port_node[&(c.id, "port")], volume_l * 1.0e-3, precharge_bar * 1.0e5)),
                _ => {}
            }
        }
        let mut var = vec![None; n_nodes];
        let mut scale = Vec::new();
        for (i, f) in fixed.iter().enumerate() {
            if !f {
                var[i] = Some(scale.len());
                scale.push(SCALE_P);
            }
        }

        // Moteur qui entraîne chaque pompe (liaison d'arbre).
        let mut drivers: HashMap<ComponentId, ComponentId> = HashMap::new();
        for conn in &circuit.connections {
            let (Some(ca), Some(cb)) = (circuit.component(conn.a.component), circuit.component(conn.b.component))
            else {
                continue;
            };
            let is_motor = |k: ComponentKind| matches!(k, ComponentKind::ElectricMotor | ComponentKind::ThermalEngine);
            let is_pump = |k: ComponentKind| matches!(k, ComponentKind::FixedPump | ComponentKind::VariablePump);
            if is_pump(ca.kind()) && is_motor(cb.kind()) {
                drivers.insert(ca.id, cb.id);
            } else if is_pump(cb.kind()) && is_motor(ca.kind()) {
                drivers.insert(cb.id, ca.id);
            }
        }

        let mut elements = Vec::new();
        for c in &circuit.components {
            let kind = c.kind();
            if matches!(
                kind,
                ComponentKind::Tank
                    | ComponentKind::Tee
                    | ComponentKind::Accumulator
                    | ComponentKind::ElectricMotor
                    | ComponentKind::ThermalEngine
            ) {
                continue;
            }
            let nodes: Vec<usize> = kind
                .ports()
                .iter()
                .map(|p| port_node.get(&(c.id, p.id)).copied().unwrap_or(usize::MAX))
                .collect();
            let on_air = nodes.iter().any(|&n| n != usize::MAX && air[n]);
            let mech = match kind {
                ComponentKind::DoubleActingCylinder
                | ComponentKind::SingleActingCylinder
                | ComponentKind::DoubleRodCylinder
                | ComponentKind::PneuDoubleActingCylinder
                | ComponentKind::PneuSingleActingCylinder => {
                    let i = scale.len();
                    scale.extend([SCALE_X, SCALE_V]);
                    Some(i)
                }
                ComponentKind::RotaryActuator => {
                    let i = scale.len();
                    scale.extend([SCALE_W, SCALE_W]);
                    Some(i)
                }
                ComponentKind::HydraulicMotor | ComponentKind::FlowDivider => {
                    let i = scale.len();
                    scale.push(SCALE_W);
                    Some(i)
                }
                _ => None,
            };
            let gravity = match c.rotation {
                Rotation::R0 => -1.0,
                Rotation::R180 => 1.0,
                Rotation::R90 | Rotation::R270 => 0.0,
            };
            elements.push(Element {
                id: c.id,
                params: c.params.clone(),
                nodes,
                mech,
                driver: drivers.get(&c.id).copied(),
                speed: 0.0,
                gravity,
                loads: Vec::new(),
                air: on_air,
                signals: [false; 2],
            });
        }
        let mut sim = Self {
            laws: Laws::from(&circuit.settings),
            fixed,
            air,
            var,
            port_node,
            elements,
            motors: HashMap::new(),
            accumulators,
            u: vec![0.0; scale.len()],
            scale,
            time: 0.0,
            h: 1.0e-4,
            port_flow: HashMap::new(),
            topology: circuit.components.iter().map(|c| (c.id, c.kind())).collect(),
            connections: circuit.connections.len(),
            wiring: elec::Wiring::new(circuit),
            elec: elec::State::default(),
            held_delay: None,
        };
        sim.refresh(circuit);
        sim.record_flows();
        sim.update_elec();
        sim
    }

    /// Relit les réglages (positions des distributeurs, tarages, vitesses des
    /// moteurs…) sans toucher à l'état.
    fn refresh(&mut self, circuit: &Circuit) {
        self.laws = Laws::from(&circuit.settings);
        let motor = |c: &crate::circuit::Component| match c.params {
            Params::ElectricMotor { rated_speed_rpm, .. } | Params::ThermalEngine { rated_speed_rpm, .. } => {
                Some((c.id, rated_speed_rpm))
            }
            _ => None,
        };
        self.motors = circuit.components.iter().filter_map(motor).collect();
        for el in &mut self.elements {
            if let Some(c) = circuit.component(el.id) {
                el.params = c.params.clone();
            }
            if let (Params::TimerCoil { delay_s, .. }, Some((id, held))) = (&mut el.params, self.held_delay) {
                if id == el.id {
                    *delay_s = held;
                }
            }
            el.loads.clear();
            for c in &circuit.components {
                match &c.params {
                    Params::Load { cylinder, law } if *cylinder == Some(el.id) => el.loads.push(law.clone()),
                    _ => {}
                }
            }
            let rpm = el.driver.and_then(|m| self.motors.get(&m));
            el.speed = rpm.map_or(0.0, |n| rpm_to_rad_s(*n));
        }
    }

    /// Durée (s) que le calcul garde pour un relais temporisé, à la place de
    /// celle du montage, tant qu'on la saisit.
    pub fn hold_delay(&mut self, held: Option<(ComponentId, f64)>) {
        self.held_delay = held;
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    /// Fait avancer la simulation de `dt` secondes avec les réglages actuels
    /// du montage (un distributeur manœuvré prend effet tout de suite).
    pub fn advance(&mut self, circuit: &Circuit, dt: f64) -> Result<(), SimError> {
        let same = circuit.connections.len() == self.connections
            && circuit.components.len() == self.topology.len()
            && circuit
                .components
                .iter()
                .zip(&self.topology)
                .all(|(c, (id, kind))| c.id == *id && c.kind() == *kind);
        if !same {
            return Err(SimError::TopologyChanged);
        }
        self.refresh(circuit);
        let end = self.time + dt;
        while self.time < end - 1.0e-12 {
            self.switch_valves();
            let h = self.h.min(end - self.time).min(self.laws.h_max).min(self.next_timer());
            match self.step(h) {
                Some(iterations) => {
                    self.time += h;
                    if iterations <= 4 {
                        self.h = (self.h * 1.5).min(self.laws.h_max);
                    }
                }
                None => {
                    self.h = h / 4.0;
                    if self.h < H_MIN {
                        return Err(SimError::NoConvergence { time: self.time });
                    }
                }
            }
        }
        self.record_flows();
        Ok(())
    }

    /// Tiges : repère, position, vitesse, course.
    fn rods(&self) -> Vec<(ComponentId, f64, f64, f64)> {
        self.elements
            .iter()
            .filter_map(|e| {
                let m = e.mech?;
                let stroke = cylinder_geometry(&e.params)?.2;
                Some((e.id, self.u[m], self.u[m + 1], stroke))
            })
            .collect()
    }

    /// Recalcule la partie commande : capteurs (fins de course, pressostats)
    /// d'après l'état courant, puis logique des contacts et relais.
    fn update_elec(&mut self) {
        let p = self.pressures(&self.u);
        let rods = self.rods();
        let mut sensed = std::collections::HashSet::new();
        for el in &self.elements {
            let on = match el.params {
                Params::LimitSwitch { cam: Some(cam), .. } => cam_actuated(cam, &rods),
                Params::PressureSwitch { set_pressure_bar, .. } => {
                    let set = set_pressure_bar * 1.0e5;
                    let hysteresis = (set * PRESSURE_SWITCH_HYSTERESIS).max(PRESSURE_SWITCH_MIN_HYSTERESIS);
                    let pv = el.nodes.first().filter(|n| **n != usize::MAX).map_or(0.0, |n| p[*n]);
                    pv > if self.elec.sensed.contains(&el.id) {
                        set - hysteresis
                    } else {
                        set
                    }
                }
                _ => false,
            };
            if on {
                sensed.insert(el.id);
            }
        }
        let parts: Vec<(ComponentId, &Params)> = self
            .elements
            .iter()
            .filter(|e| e.params.kind().family() == crate::catalog::Family::Electrical)
            .map(|e| (e.id, &e.params))
            .collect();
        self.elec = elec::solve(&self.wiring, &parts, sensed, &self.elec, self.time);
    }

    /// Manœuvre les distributeurs pilotés, à galet ou à électroaimant d'après
    /// l'état courant : la case d'un côté dont le signal est présent (seul),
    /// sinon celle du ressort, sinon la case gardée (mémoire).
    fn switch_valves(&mut self) {
        self.update_elec();
        let p = self.pressures(&self.u);
        let rods = self.rods();
        // Bobines alimentées : distributeur et côté manœuvrés.
        let coils: Vec<(ComponentId, CoilSide)> = self
            .elements
            .iter()
            .filter(|e| self.elec.energized.contains(&e.id))
            .filter_map(|e| match e.params {
                Params::SolenoidCoil { valve: Some(v), side } => Some((v, side)),
                _ => None,
            })
            .collect();
        let air_pilot = self.laws.air.pilot;
        for el in &mut self.elements {
            let (pilot, hysteresis) = if el.air {
                (air_pilot, PILOT_HYSTERESIS)
            } else {
                (HYD_PILOT, HYD_PILOT_HYSTERESIS)
            };
            if !el.params.is_automatic() {
                continue;
            }
            let Some(c) = el.params.controls().copied() else {
                continue;
            };
            let (left_port, right_port) = el.params.pilot_ports().unwrap_or(("", ""));
            let kind = el.params.kind();
            let cam = el.params.cam();
            let id = el.id;
            let signal = |side: Side, port: &str, was: bool, coil: CoilSide| match side.command {
                Command::Pilot => {
                    let pv = el
                        .nodes
                        .get(port_index(kind, port))
                        .filter(|n| **n != usize::MAX)
                        .map_or(0.0, |n| p[*n]);
                    pv > if was { pilot - hysteresis } else { pilot }
                }
                Command::Roller => cam.is_some_and(|cam| cam_actuated(cam, &rods)),
                Command::Solenoid => coils.contains(&(id, coil)),
                _ => false,
            };
            let left = signal(c.left, left_port, el.signals[0], CoilSide::Left);
            let right = signal(c.right, right_port, el.signals[1], CoilSide::Right);
            el.signals = [left, right];
            let last = el.params.cell_count().unwrap_or(2) - 1;
            let target = match (left, right) {
                (true, false) => Some(0),
                (false, true) => Some(last),
                (true, true) => None,
                (false, false) => el.params.rest_cell(),
            };
            if let Some(cell) = target {
                el.params.set_cell(cell);
            }
        }
    }

    /// Case de chaque distributeur manœuvré par le calcul (pilotage, galet),
    /// à recopier dans le montage pour l'affichage.
    pub fn valve_cells(&self) -> impl Iterator<Item = (ComponentId, usize)> + '_ {
        self.elements
            .iter()
            .filter(|e| e.params.is_automatic())
            .filter_map(|e| Some((e.id, e.params.active_cell()?)))
    }

    /// Pressions de tous les nœuds pour les inconnues `u`.
    fn pressures(&self, u: &[f64]) -> Vec<f64> {
        self.var.iter().map(|v| v.map_or(0.0, |i| u[i])).collect()
    }

    /// Volume d'huile de chaque nœud (conduites et chambres de vérin) pour
    /// les positions de tige de `u`.
    fn volumes(&self, u: &[f64]) -> Vec<f64> {
        let mut vol: Vec<f64> = self
            .air
            .iter()
            .map(|&a| {
                if a {
                    self.laws.air.pipe_volume
                } else {
                    self.laws.pipe_volume
                }
            })
            .collect();
        for el in &self.elements {
            if let (Params::AirTank { volume_l }, Some(&n)) = (&el.params, el.nodes.first()) {
                if n != usize::MAX {
                    vol[n] += volume_l.max(0.001) * 1.0e-3;
                }
            }
            if let (Some((d, angle)), Some(m)) = (rotary_geometry(&el.params), el.mech) {
                let th = u[m].clamp(0.0, angle);
                for (k, swept) in [(0, d * th), (1, d * (angle - th))] {
                    if let Some(&n) = el.nodes.get(k).filter(|n| **n != usize::MAX) {
                        vol[n] += self.laws.dead_volume + swept;
                    }
                }
                continue;
            }
            let (Some((a_cap, a_rod, stroke)), Some(m)) = (cylinder_geometry(&el.params), el.mech) else {
                continue;
            };
            let dead = if el.air {
                self.laws.air.dead_volume
            } else {
                self.laws.dead_volume
            };
            let x = u[m].clamp(0.0, stroke);
            if let Some(&n) = el.nodes.first().filter(|n| **n != usize::MAX) {
                vol[n] += dead + a_cap * x;
            }
            if let Some(&n) = el.nodes.get(1).filter(|n| **n != usize::MAX) {
                vol[n] += dead + a_rod * (stroke - x);
            }
        }
        vol
    }

    /// Huile stockée dans chaque nœud libre (compressibilité, accumulateurs),
    /// ou masse d'air d'un nœud pneumatique.
    fn stored(&self, volumes: &[f64], p: &[f64], node: usize) -> f64 {
        if self.air[node] {
            return self.laws.air.density(p[node]) * volumes[node];
        }
        let mut s = self.laws.stored_volume(volumes[node], p[node]);
        for &(n, v, p0) in &self.accumulators {
            if n == node {
                s += self.laws.accumulator_oil(v, p0, p[node]);
            }
        }
        s
    }

    /// Débits entrant dans un composant par chacun de ses orifices (m³/s), et
    /// dérivées mécaniques : (accélération de la tige, ou du moteur).
    fn element_flows(laws: &Laws, el: &Element, p: &[f64], u: &[f64], flows: &mut [f64; MAX_PORTS]) -> f64 {
        *flows = [0.0; MAX_PORTS];
        let kind = el.params.kind();
        let air = &laws.air;
        let pr = |port: &str| {
            let i = port_index(kind, port);
            el.nodes.get(i).filter(|n| **n != usize::MAX).map_or(0.0, |n| p[*n])
        };
        let through = |from: &str, to: &str, q: f64, flows: &mut [f64; MAX_PORTS]| {
            let (i, j) = (port_index(kind, from), port_index(kind, to));
            if i < MAX_PORTS && j < MAX_PORTS {
                flows[i] += q;
                flows[j] -= q;
            }
        };
        match el.params {
            Params::FixedPump {
                displacement_cm3,
                volumetric_efficiency_pct,
                ..
            } => {
                let q = cm3_to_m3(displacement_cm3) * el.speed / TAU * volumetric_efficiency_pct / 100.0;
                through("in", "out", q, flows);
                0.0
            }
            Params::VariablePump {
                displacement_cm3,
                setting_pct,
                compensated,
                compensator_bar,
                volumetric_efficiency_pct,
                ..
            } => {
                // Le compensateur ramène la cylindrée à zéro sur la bande de
                // dépassement, juste sous son tarage.
                let stroke = if compensated {
                    laws::opening(compensator_bar * 1.0e5 - pr("out"), 0.0, laws.pressure_override)
                } else {
                    1.0
                };
                let q = cm3_to_m3(displacement_cm3) * setting_pct.clamp(0.0, 100.0) / 100.0 * stroke * el.speed / TAU
                    * volumetric_efficiency_pct
                    / 100.0;
                through("in", "out", q, flows);
                0.0
            }
            Params::CounterbalanceValve {
                set_pressure_bar,
                pilot_ratio,
            } => {
                let dp = pr("in") - pr("out");
                // Retenue : s'ouvre sous la charge (entrée) aidée du pilotage.
                let open = laws::opening(
                    pr("in") + pilot_ratio * pr("X"),
                    set_pressure_bar * 1.0e5,
                    laws.pressure_override,
                );
                let check = laws.check_area * laws::opening(-dp, 0.3e5, laws.check_band);
                let q = laws.orifice(laws.pressure_valve_area * open, dp) + laws.orifice(check, dp);
                through("in", "out", q, flows);
                0.0
            }
            Params::ShutoffValve {
                section_mm2,
                opening_pct,
            } => {
                let area = mm2_to_m2(section_mm2) * opening_pct.clamp(0.0, 100.0) / 100.0;
                through("in", "out", laws.orifice(area, pr("in") - pr("out")), flows);
                0.0
            }
            Params::FlowDivider { split_pct } => {
                // Deux éléments d'engrenages sur un même arbre : chacun débite
                // sa cylindrée par tour ; l'arbre tourne sous la différence
                // de leurs couples.
                let Some(m) = el.mech else { return 0.0 };
                let w = u[m];
                let share = split_pct.clamp(1.0, 99.0) / 100.0;
                let mut torque = -laws.motor_damping * w;
                for (port, d) in [("A", share), ("B", 1.0 - share)] {
                    let d = DIVIDER_DISPLACEMENT * d / TAU;
                    let dp = pr("P") - pr(port);
                    // Fuites internes : 2 % du débit à 1500 tr/min sous 100 bar.
                    let leak = 0.02 * d * rpm_to_rad_s(1500.0) / 100.0e5;
                    through("P", port, d * w + leak * dp, flows);
                    torque += d * dp;
                }
                torque / laws.motor_inertia
            }
            Params::RotaryActuator {
                load_torque_nm,
                inertia_kgm2,
                ..
            } => {
                let (Some(m), Some((d, angle))) = (el.mech, rotary_geometry(&el.params)) else {
                    return 0.0;
                };
                let (th, w) = (u[m], u[m + 1]);
                let inertia = inertia_kgm2.max(1.0e-4);
                flows[0] = d * w;
                flows[1] = -d * w;
                let torque = d * (pr("A") - pr("B")) - load_torque_nm * (w / 0.05).tanh() - laws.motor_damping * w
                    + laws::stop_force(th, w, angle, inertia);
                torque / inertia
            }
            Params::Valve22 { .. } | Params::Valve32 { .. } | Params::Valve42 { .. } | Params::Valve43 { .. } => {
                for (a, b) in valve_passages(&el.params) {
                    through(a, b, laws.orifice(laws.valve_area, pr(a) - pr(b)), flows);
                }
                0.0
            }
            Params::CheckValve { cracking_pressure_bar } => {
                let dp = pr("in") - pr("out");
                let open = laws::opening(dp, cracking_pressure_bar * 1.0e5, laws.check_band);
                through("in", "out", laws.orifice(laws.check_area * open, dp), flows);
                0.0
            }
            Params::PilotCheckValve {
                cracking_pressure_bar,
                pilot_ratio,
            } => {
                let dp = pr("in") - pr("out");
                let free = laws::opening(dp, cracking_pressure_bar * 1.0e5, laws.check_band);
                let piloted = laws::opening(pr("X") * pilot_ratio - pr("out"), 0.0, 5.0e5);
                through(
                    "in",
                    "out",
                    laws.orifice(laws.check_area * free.max(piloted), dp),
                    flows,
                );
                0.0
            }
            Params::ReliefValve { cracking_pressure_bar } => {
                let dp = pr("in") - pr("out");
                let open = laws::opening(dp, cracking_pressure_bar * 1.0e5, laws.pressure_override);
                through("in", "out", laws.orifice(laws.pressure_valve_area * open, dp), flows);
                0.0
            }
            Params::SequenceValve { opening_pressure_bar } => {
                let open = laws::opening(pr("in"), opening_pressure_bar * 1.0e5, laws.pressure_override);
                let dp = pr("in") - pr("out");
                through("in", "out", laws.orifice(laws.pressure_valve_area * open, dp), flows);
                0.0
            }
            Params::PressureReducingValve { set_pressure_bar } => {
                let open = laws::opening(set_pressure_bar * 1.0e5 - pr("out"), 0.0, laws.pressure_override);
                let dp = pr("in") - pr("out");
                through("in", "out", laws.orifice(laws.pressure_valve_area * open, dp), flows);
                0.0
            }
            Params::Throttle { section_mm2 } => {
                let dp = pr("in") - pr("out");
                through("in", "out", laws.orifice(mm2_to_m2(section_mm2), dp), flows);
                0.0
            }
            Params::FlowRestrictor { section_mm2 } => {
                let dp = pr("in") - pr("out");
                // Passage étranglé dans les deux sens, clapet libre de la sortie vers l'entrée.
                let check = laws.check_area * laws::opening(-dp, 0.3e5, laws.check_band);
                let q = laws.orifice(mm2_to_m2(section_mm2), dp) + laws.orifice(check, dp);
                through("in", "out", q, flows);
                0.0
            }
            Params::FlowRegulator { section_mm2 } => {
                let dp = pr("in") - pr("out");
                let area = mm2_to_m2(section_mm2);
                // La balance plafonne le débit à celui de l'orifice sous REGULATOR_DP.
                let q_set = laws.orifice(area, laws.regulator_dp);
                let x = laws.orifice(area, dp) / q_set;
                // Saturation lissée : débit de l'orifice sous la consigne, plafonné à q_set.
                let regulated = q_set * x / (1.0 + x.powi(8)).powf(0.125);
                let check = laws.check_area * laws::opening(-dp, 0.3e5, laws.check_band);
                through("in", "out", regulated + laws.orifice(check, dp), flows);
                0.0
            }
            Params::FlowMeter if el.air => {
                // Quasi transparent : grande conductance.
                through(
                    "in",
                    "out",
                    air.orifice(laws::conductance(50.0), pr("in"), pr("out")),
                    flows,
                );
                0.0
            }
            Params::FlowMeter | Params::Wattmeter => {
                // Quasi transparent : 0,01 bar sous 10 L/min.
                const CONDUCTANCE: f64 = 10.0 / 60_000.0 / 1.0e3;
                through("in", "out", (pr("in") - pr("out")) * CONDUCTANCE, flows);
                0.0
            }
            Params::AirSource { pressure_bar } => {
                let q = air.orifice(air.source_c, pressure_bar * 1.0e5, pr("out"));
                flows[port_index(kind, "out")] = -q;
                0.0
            }
            Params::AirServiceUnit { set_pressure_bar } => {
                // Régulateur à décharge : admission tant que la sortie est sous la
                // consigne, échappement à l'air au-dessus.
                let set = set_pressure_bar * 1.0e5;
                let admit = laws::opening(set - pr("out"), 0.0, air.band);
                through(
                    "in",
                    "out",
                    air.orifice(air.valve_c * admit, pr("in"), pr("out")),
                    flows,
                );
                let relieve = laws::opening(pr("out") - set, air.band / 2.0, air.band);
                flows[port_index(kind, "out")] += air.orifice(air.valve_c * 0.25 * relieve, pr("out"), 0.0);
                0.0
            }
            Params::PneuValve32 { .. } | Params::PneuValve52 { .. } | Params::PneuValve53 { .. } => {
                for (a, b) in valve_passages(&el.params) {
                    through(a, b, air.orifice(air.valve_c, pr(a), pr(b)), flows);
                }
                0.0
            }
            Params::QuickExhaust => {
                // Clapet à membrane : 1 → 2 tant que l'alimentation l'emporte,
                // sinon 2 → 3, grand ouvert, au plus près du vérin.
                let d = pr("1") - pr("2");
                let admit = laws::opening(d, 0.05e5, 0.1e5);
                let vent = laws::opening(-d, 0.05e5, 0.1e5);
                through("1", "2", air.orifice(air.valve_c * admit, pr("1"), pr("2")), flows);
                through("2", "3", air.orifice(air.silencer_c * vent, pr("2"), pr("3")), flows);
                0.0
            }
            Params::VacuumGenerator => {
                // Buse : l'air d'alimentation part à l'échappement ; le venturi
                // aspire l'orifice 2 vers un vide qui se creuse avec la
                // pression d'alimentation (-0,88 bar dès 4 bar).
                through("1", "3", air.orifice(VACUUM_NOZZLE_C, pr("1"), pr("3")), flows);
                let depth = VACUUM_DEPTH * laws::opening(pr("1"), 0.0, VACUUM_FULL_SUPPLY);
                through("2", "3", air.orifice(VACUUM_SUCTION_C, pr("2"), -depth), flows);
                0.0
            }
            Params::PneuThrottle { section_mm2 } => {
                let q = air.orifice(restriction_conductance(section_mm2), pr("in"), pr("out"));
                through("in", "out", q, flows);
                0.0
            }
            Params::PneuFlowRestrictor { section_mm2 } => {
                // Étranglé dans les deux sens, clapet libre de la sortie vers l'entrée.
                let c = restriction_conductance(section_mm2);
                let check = air.check_c * laws::opening(pr("out") - pr("in"), 0.1e5, 0.1e5);
                let q = air.orifice(c, pr("in"), pr("out")) + air.orifice(check, pr("in"), pr("out"));
                through("in", "out", q, flows);
                0.0
            }
            Params::ShuttleValve | Params::TwoPressureValve => {
                // OU : la bille ferme l'entrée la plus faible ; ET : la plus forte.
                let d = pr("a") - pr("b");
                let to_a = if matches!(el.params, Params::ShuttleValve) {
                    laws::opening(d, -air.band / 2.0, air.band)
                } else {
                    laws::opening(-d, -air.band / 2.0, air.band)
                };
                through("a", "out", air.orifice(air.valve_c * to_a, pr("a"), pr("out")), flows);
                through(
                    "b",
                    "out",
                    air.orifice(air.valve_c * (1.0 - to_a), pr("b"), pr("out")),
                    flows,
                );
                0.0
            }
            Params::Silencer => {
                flows[0] = air.orifice(air.silencer_c, pr("port"), 0.0);
                0.0
            }
            Params::Filter {
                nominal_flow_lpm,
                clogging_pct,
                ..
            } => {
                let r = laws.filter_dp * (1.0 + 3.0 * clogging_pct / 100.0) / lpm_to_m3s(nominal_flow_lpm.max(0.1));
                through("in", "out", (pr("in") - pr("out")) / r, flows);
                0.0
            }
            Params::DoubleActingCylinder { .. }
            | Params::SingleActingCylinder { .. }
            | Params::DoubleRodCylinder { .. }
            | Params::PneuDoubleActingCylinder { .. }
            | Params::PneuSingleActingCylinder { .. } => {
                let Some(m) = el.mech else { return 0.0 };
                let Some((a_cap, a_rod, stroke)) = cylinder_geometry(&el.params) else {
                    return 0.0;
                };
                let (x, v) = (u[m], u[m + 1]);
                let own = el.params.rod_mass_kg();
                let blocks: f64 = el.loads.iter().map(LoadLaw::mass_kg).sum();
                let load = own + blocks;
                let (mass, friction) = if el.air {
                    (air.piston_mass + load, air.friction(v))
                } else {
                    (laws.piston_mass + load, laws.friction(v))
                };
                let mut force = -friction + laws::stop_force(x, v, stroke, mass);
                let p_cap = el.nodes.first().filter(|n| **n != usize::MAX).map_or(0.0, |n| p[*n]);
                let p_rod = el.nodes.get(1).filter(|n| **n != usize::MAX).map_or(0.0, |n| p[*n]);
                // Volume balayé : débit d'huile, ou débit massique d'air à la
                // masse volumique de la chambre.
                let (rho_cap, rho_rod) = if el.air {
                    (air.density(p_cap), air.density(p_rod))
                } else {
                    (1.0, 1.0)
                };
                flows[0] = rho_cap * a_cap * v;
                force += p_cap * a_cap;
                match el.params {
                    Params::SingleActingCylinder { spring_force_n, .. }
                    | Params::PneuSingleActingCylinder { spring_force_n, .. } => {
                        force -= spring_force_n * (1.0 + x.clamp(0.0, stroke) / stroke.max(1e-6));
                    }
                    _ => {
                        flows[1] = -rho_rod * a_rod * v;
                        force -= p_rod * a_rod;
                    }
                }
                let driving = matches!(el.params, Params::DoubleActingCylinder { driving_load: true, .. });
                force += if driving {
                    own * GRAVITY + el.gravity * blocks * GRAVITY
                } else {
                    el.gravity * load * GRAVITY
                };
                for law in &el.loads {
                    let mut resist = law.force_n(x * 1000.0);
                    if let LoadLaw::Stop { stiffness_n_mm, .. } = law {
                        // Contact amorti, qui ne retient pas la tige.
                        if resist > 0.0 {
                            let damping = 2.0 * (stiffness_n_mm * 1000.0 * mass).sqrt();
                            resist = (resist + damping * v).max(0.0);
                        }
                    }
                    force -= resist;
                }
                force / mass
            }
            Params::HydraulicMotor {
                displacement_cm3,
                load_torque_nm,
                volumetric_efficiency_pct,
                mechanical_efficiency_pct,
            } => {
                let Some(m) = el.mech else { return 0.0 };
                let w = u[m];
                let d = cm3_to_m3(displacement_cm3) / TAU;
                let dp = pr("A") - pr("B");
                // Fuites réglées pour le rendement volumétrique à 1500 tr/min sous 100 bar.
                let leak = (100.0 / volumetric_efficiency_pct.max(1.0) - 1.0) * d * rpm_to_rad_s(1500.0) / 100.0e5;
                through("A", "B", d * w + leak * dp, flows);
                let torque = d * dp * mechanical_efficiency_pct / 100.0
                    - load_torque_nm * (w / 0.5).tanh()
                    - laws.motor_damping * w;
                torque / laws.motor_inertia
            }
            _ => 0.0,
        }
    }

    /// Résidus d'Euler implicite pour le pas `h` depuis `u0`.
    fn residual(&self, u: &[f64], u0: &[f64], p0: &[f64], volumes: &[f64], h: f64, r: &mut [f64]) {
        let p = self.pressures(u);
        let mut net = vec![0.0; self.fixed.len()];
        let mut flows = [0.0; MAX_PORTS];
        for el in &self.elements {
            let accel = Self::element_flows(&self.laws, el, &p, u, &mut flows);
            for (k, &n) in el.nodes.iter().enumerate().take(MAX_PORTS) {
                if n != usize::MAX {
                    net[n] -= flows[k];
                }
            }
            if let Some(m) = el.mech {
                if spins(el.params.kind()) {
                    r[m] = u[m] - u0[m] - h * accel;
                } else {
                    r[m] = u[m] - u0[m] - h * u[m + 1];
                    r[m + 1] = u[m + 1] - u0[m + 1] - h * accel;
                }
            }
        }
        for (node, v) in self.var.iter().enumerate() {
            if let Some(i) = v {
                // Résidu en pascals : Δp ≈ β ΔV / V (huile), r T Δm / V (air).
                let gain = if self.air[node] {
                    R_AIR * self.laws.air.temperature / volumes[node]
                } else {
                    self.laws.beta / volumes[node]
                };
                r[*i] = gain * (self.stored(volumes, &p, node) - self.stored(volumes, p0, node) - h * net[node]);
            }
        }
    }

    fn norm(&self, r: &[f64]) -> f64 {
        r.iter()
            .zip(&self.scale)
            .map(|(v, s)| (v / s).abs())
            .fold(0.0, f64::max)
    }

    /// Un pas d'Euler implicite ; rend le nombre d'itérations de Newton, ou
    /// rien s'il n'a pas convergé (l'état est alors inchangé).
    fn step(&mut self, h: f64) -> Option<usize> {
        let n = self.u.len();
        if n == 0 {
            return Some(1);
        }
        let u0 = self.u.clone();
        let p0 = self.pressures(&u0);
        let volumes = self.volumes(&u0);
        let mut u = u0.clone();
        let mut r = vec![0.0; n];
        let mut r_try = vec![0.0; n];
        let mut jac = vec![0.0; n * n];
        self.residual(&u, &u0, &p0, &volumes, h, &mut r);
        for iteration in 1..=MAX_NEWTON {
            // Jacobien par différences finies, colonne par colonne.
            for j in 0..n {
                let delta = 1.0e-6 * (u[j].abs() + self.scale[j] * 1.0e3);
                let saved = u[j];
                u[j] = saved + delta;
                self.residual(&u, &u0, &p0, &volumes, h, &mut r_try);
                u[j] = saved;
                for i in 0..n {
                    jac[i * n + j] = (r_try[i] - r[i]) / delta;
                }
            }
            let mut du: Vec<f64> = r.iter().map(|v| -v).collect();
            if !linalg::solve(&mut jac, &mut du) {
                return None;
            }
            // Pas de Newton amorti : on garde le premier qui réduit le résidu.
            let before = self.norm(&r);
            let mut lambda = 1.0;
            let mut trial = u.clone();
            loop {
                for i in 0..n {
                    trial[i] = u[i] + lambda * du[i];
                }
                self.residual(&trial, &u0, &p0, &volumes, h, &mut r_try);
                let after = self.norm(&r_try);
                if after.is_finite() && (after < before || lambda < 1.0 / 32.0) {
                    break;
                }
                lambda /= 2.0;
            }
            let moved = du
                .iter()
                .zip(&self.scale)
                .map(|(d, s)| (lambda * d / s).abs())
                .fold(0.0, f64::max);
            std::mem::swap(&mut u, &mut trial);
            std::mem::swap(&mut r, &mut r_try);
            if !moved.is_finite() {
                return None;
            }
            if moved < 1.0 && self.norm(&r) < 1.0e3 {
                self.u = u;
                return Some(iteration);
            }
        }
        None
    }

    fn record_flows(&mut self) {
        let p = self.pressures(&self.u);
        let mut flows = [0.0; MAX_PORTS];
        self.port_flow.clear();
        for el in &self.elements {
            Self::element_flows(&self.laws, el, &p, &self.u, &mut flows);
            for (k, spec) in el.params.kind().ports().iter().enumerate().take(MAX_PORTS) {
                if spec.domain.is_fluid() {
                    self.port_flow.insert((el.id, spec.id), flows[k]);
                }
            }
        }
    }

    fn port_key(circuit_port: &PortRef, kind: ComponentKind) -> Option<(ComponentId, &'static str)> {
        Some((circuit_port.component, kind.port(&circuit_port.port)?.id))
    }

    /// Pression relative à un orifice (bar).
    pub fn pressure_bar(&self, circuit: &Circuit, port: &PortRef) -> Option<f64> {
        let kind = circuit.component(port.component)?.kind();
        let node = *self.port_node.get(&Self::port_key(port, kind)?)?;
        Some(self.var[node].map_or(0.0, |i| self.u[i]) / 1.0e5)
    }

    /// Débit entrant dans un composant par l'un de ses orifices (L/min ; en
    /// pneumatique, L/min normaux ANR).
    pub fn flow_lpm(&self, circuit: &Circuit, port: &PortRef) -> Option<f64> {
        let kind = circuit.component(port.component)?.kind();
        let key = Self::port_key(port, kind)?;
        let q = *self.port_flow.get(&key)?;
        let on_air = self.port_node.get(&key).is_some_and(|&n| self.air[n]);
        Some(if on_air { q / RHO_ANR } else { q } * 60_000.0)
    }

    /// Débit dans la conduite `index`, compté de `a` vers `b` (L/min ; en
    /// pneumatique, L/min normaux ANR). Un raccord en T n'a pas de débit
    /// propre : il se lit à l'autre bout, ou par le bilan des autres
    /// conduites du T. `None` si rien ne le fixe (deux T reliés par deux
    /// conduites).
    pub fn pipe_flow_lpm(&self, circuit: &Circuit, index: usize) -> Option<f64> {
        let conn = circuit.connections.get(index)?;
        let known = |port| self.flow_lpm(circuit, port);
        known(&conn.a)
            .map(|q| -q)
            .or_else(|| known(&conn.b))
            .or_else(|| self.tee_outflow(circuit, &conn.a, index, &mut Vec::new()))
            .or_else(|| self.tee_outflow(circuit, &conn.b, index, &mut Vec::new()).map(|q| -q))
    }

    /// Débit que le T de l'orifice `port` envoie dans la conduite `pipe` : ce
    /// qui lui arrive par ses autres conduites. `seen` : T déjà traversés.
    fn tee_outflow(&self, circuit: &Circuit, port: &PortRef, pipe: usize, seen: &mut Vec<ComponentId>) -> Option<f64> {
        let tee = port.component;
        if circuit.component(tee)?.kind() != ComponentKind::Tee || seen.contains(&tee) {
            return None;
        }
        seen.push(tee);
        let mut sum = 0.0;
        for (k, conn) in circuit.connections.iter().enumerate() {
            let far = match (conn.a.component == tee, conn.b.component == tee) {
                (true, false) => &conn.b,
                (false, true) => &conn.a,
                _ => continue,
            };
            if k == pipe {
                continue;
            }
            sum += match self.flow_lpm(circuit, far) {
                Some(q) => -q,
                None => self.tee_outflow(circuit, far, k, seen)?,
            };
        }
        Some(sum)
    }

    /// Vrai si l'orifice est sur un nœud d'air.
    pub fn is_air(&self, circuit: &Circuit, port: &PortRef) -> bool {
        let Some(c) = circuit.component(port.component) else {
            return false;
        };
        Self::port_key(port, c.kind())
            .and_then(|k| self.port_node.get(&k))
            .is_some_and(|&n| self.air[n])
    }

    /// Tige d'un vérin.
    pub fn rod(&self, id: ComponentId) -> Option<RodState> {
        let el = self.elements.iter().find(|e| e.id == id)?;
        let (_, _, stroke) = cylinder_geometry(&el.params)?;
        let m = el.mech?;
        let (raw, v) = (self.u[m], self.u[m + 1]);
        let x = raw.clamp(0.0, stroke);
        // En butée, la tige affichée ne bouge plus : l'écrasement de la
        // butée n'est pas une vitesse de tige.
        let into_stop = (raw <= 0.0 && v < 0.0) || (raw >= stroke && v > 0.0);
        Some(RodState {
            position_mm: x * 1.0e3,
            velocity_mm_s: if into_stop { 0.0 } else { v * 1.0e3 },
            extension: if stroke > 0.0 { x / stroke } else { 0.0 },
        })
    }

    /// Potentiel d'une borne électrique.
    pub fn potential(&self, circuit: &Circuit, port: &PortRef) -> Option<Potential> {
        let kind = circuit.component(port.component)?.kind();
        let spec = kind.port(&port.port)?;
        let n = self.wiring.node(port.component, spec.id)?;
        self.elec.potential.get(n).copied()
    }

    /// Bobine (relais, distributeur) ou voyant alimenté.
    pub fn energized(&self, id: ComponentId) -> bool {
        self.elec.energized.contains(&id)
    }

    /// Temps restant d'une temporisation en cours (s) ; `None` si le relais
    /// n'attend rien.
    pub fn timer_remaining_s(&self, id: ComponentId) -> Option<f64> {
        let start = *self.elec.timers.get(&id)?;
        let el = self.elements.iter().find(|e| e.id == id)?;
        let Params::TimerCoil { delay_s, .. } = el.params else {
            return None;
        };
        Some(start + delay_s - self.time).filter(|t| *t > 1.0e-9)
    }

    /// Temps jusqu'à la prochaine échéance de temporisation (s) : le pas de
    /// calcul ne la dépasse pas.
    fn next_timer(&self) -> f64 {
        let timers = self.elec.timers.keys();
        timers
            .filter_map(|id| self.timer_remaining_s(*id))
            .fold(f64::INFINITY, f64::min)
    }

    /// Contact fermé (bouton, contact de relais, capteur).
    pub fn contact_closed(&self, id: ComponentId) -> bool {
        self.elec.closed.contains(&id)
    }

    /// Le + touche directement le 0 V : court-circuit, rien n'est alimenté.
    pub fn short_circuit(&self) -> bool {
        self.elec.short
    }

    /// Vérin rotatif : angle (°) et vitesse angulaire (°/s).
    pub fn rotation(&self, id: ComponentId) -> Option<(f64, f64)> {
        let el = self.elements.iter().find(|e| e.id == id)?;
        let (_, angle) = rotary_geometry(&el.params)?;
        let m = el.mech?;
        let (raw, w) = (self.u[m], self.u[m + 1]);
        let into_stop = (raw <= 0.0 && w < 0.0) || (raw >= angle && w > 0.0);
        Some((
            raw.clamp(0.0, angle).to_degrees(),
            if into_stop { 0.0 } else { w.to_degrees() },
        ))
    }

    /// Vitesse d'un moteur hydraulique (tr/min).
    pub fn motor_speed_rpm(&self, id: ComponentId) -> Option<f64> {
        let el = self
            .elements
            .iter()
            .find(|e| e.id == id && e.params.kind() == ComponentKind::HydraulicMotor)?;
        Some(self.u[el.mech?] * 60.0 / TAU)
    }

    /// Vitesse de l'arbre d'un composant tournant (tr/min) : moteur
    /// hydraulique (calculée), pompe (celle du moteur qui l'entraîne), moteur
    /// électrique ou thermique (vitesse nominale).
    pub fn shaft_speed_rpm(&self, id: ComponentId) -> Option<f64> {
        if let Some(rpm) = self.motors.get(&id) {
            return Some(*rpm);
        }
        let el = self.elements.iter().find(|e| e.id == id)?;
        match el.params {
            Params::HydraulicMotor { .. } => self.motor_speed_rpm(id),
            Params::FixedPump { .. } | Params::VariablePump { .. } => Some(el.speed * 60.0 / TAU),
            _ => None,
        }
    }

    /// Puissance hydraulique traversant un wattmètre (W) : pression d'entrée
    /// fois débit.
    pub fn power_w(&self, circuit: &Circuit, id: ComponentId) -> Option<f64> {
        let port = PortRef::new(id, "in");
        let p = self.pressure_bar(circuit, &port)?;
        let q = self.flow_lpm(circuit, &port)?;
        Some(p * 1.0e5 * q / 60_000.0)
    }

    /// Puissance prise sur l'arbre d'une pompe (W) : puissance hydraulique
    /// fournie, divisée par les rendements volumétrique et mécanique. Pour un
    /// moteur électrique ou thermique : somme des pompes qu'il entraîne.
    pub fn shaft_power_w(&self, circuit: &Circuit, id: ComponentId) -> Option<f64> {
        if self.motors.contains_key(&id) {
            let pumps = self.elements.iter().filter(|e| e.driver == Some(id));
            return Some(pumps.filter_map(|e| self.shaft_power_w(circuit, e.id)).sum());
        }
        let el = self.elements.iter().find(|e| e.id == id)?;
        match el.params {
            Params::FixedPump {
                volumetric_efficiency_pct: hv,
                mechanical_efficiency_pct: hm,
                ..
            }
            | Params::VariablePump {
                volumetric_efficiency_pct: hv,
                mechanical_efficiency_pct: hm,
                ..
            } => {
                let bar = |port| self.pressure_bar(circuit, &PortRef::new(id, port));
                let rise = bar("out")? - bar("in").unwrap_or(0.0);
                let q = self.flow_lpm(circuit, &PortRef::new(id, "out"))?.abs();
                let hydraulic = crate::calc::hydraulic_power_w(rise.max(0.0), q);
                Some(crate::calc::absorbed_power(
                    crate::calc::absorbed_power(hydraulic, hv),
                    hm,
                ))
            }
            _ => None,
        }
    }

    /// Puissance électrique absorbée par un moteur électrique (W).
    pub fn electrical_power_w(&self, circuit: &Circuit, id: ComponentId) -> Option<f64> {
        let Params::ElectricMotor { efficiency_pct, .. } = circuit.component(id)?.params else {
            return None;
        };
        let shaft = self.shaft_power_w(circuit, id)?;
        Some(crate::calc::absorbed_power(shaft, efficiency_pct))
    }

    /// Effort qu'une charge oppose à la sortie de la tige (N), poids compris.
    pub fn load_force_n(&self, circuit: &Circuit, id: ComponentId) -> Option<f64> {
        let Params::Load {
            cylinder: Some(cylinder),
            law,
        } = &circuit.component(id)?.params
        else {
            return None;
        };
        let el = self.elements.iter().find(|e| e.id == *cylinder)?;
        let x = self.rod(*cylinder)?.position_mm;
        Some(law.force_n(x) - el.gravity * law.mass_kg() * GRAVITY)
    }

    /// Pression la plus haute du circuit (bar).
    pub fn max_pressure_bar(&self) -> f64 {
        self.var
            .iter()
            .filter_map(|v| v.map(|i| self.u[i] / 1.0e5))
            .fold(0.0, f64::max)
    }
}

#[cfg(test)]
mod air_tests;
#[cfg(test)]
mod elec_tests;
#[cfg(test)]
mod tests;
