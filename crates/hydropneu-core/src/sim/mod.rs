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
//! Le moteur ne dépend d'aucune interface : [`Simulation::advance`] fait
//! avancer le temps, les accesseurs lisent pressions, débits et positions.

mod laws;
mod linalg;

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::fmt;

use crate::catalog::{ComponentKind, Params, PortDomain, ValveCenter, ValvePosition};
use crate::circuit::{Circuit, ComponentId, PortRef, Rotation};
use crate::units::{cm3_to_m3, lpm_to_m3s, mm2_to_m2, rpm_to_rad_s, GRAVITY};

pub use laws::Laws;

/// Pas de temps minimal (s) avant de déclarer l'échec.
const H_MIN: f64 = 1.0e-9;
const MAX_NEWTON: usize = 25;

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
}

pub struct Simulation {
    /// Paramètres du calcul, relus à chaque avance (réglables en marche).
    laws: Laws,
    /// Nœud fixé à la pression atmosphérique (réservoir).
    fixed: Vec<bool>,
    /// Inconnue de chaque nœud (aucune pour un nœud fixé).
    var: Vec<Option<usize>>,
    /// Nœud de chaque orifice hydraulique.
    port_node: HashMap<(ComponentId, &'static str), usize>,
    elements: Vec<Element>,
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

fn load_mass(params: &Params) -> f64 {
    match *params {
        Params::DoubleActingCylinder { load_mass_kg, .. }
        | Params::SingleActingCylinder { load_mass_kg, .. }
        | Params::DoubleRodCylinder { load_mass_kg, .. } => load_mass_kg.max(0.0),
        _ => 0.0,
    }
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
        _ => &[],
    }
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
                if p.domain == PortDomain::Hydraulic {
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
            (spec.domain == PortDomain::Hydraulic).then_some((c.id, spec.id))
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
            if ca.kind() == ComponentKind::FixedPump && is_motor(cb.kind()) {
                drivers.insert(ca.id, cb.id);
            } else if cb.kind() == ComponentKind::FixedPump && is_motor(ca.kind()) {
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
            let nodes = kind
                .ports()
                .iter()
                .map(|p| port_node.get(&(c.id, p.id)).copied().unwrap_or(usize::MAX))
                .collect();
            let mech = match kind {
                ComponentKind::DoubleActingCylinder
                | ComponentKind::SingleActingCylinder
                | ComponentKind::DoubleRodCylinder => {
                    let i = scale.len();
                    scale.extend([SCALE_X, SCALE_V]);
                    Some(i)
                }
                ComponentKind::HydraulicMotor => {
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
            });
        }
        let mut sim = Self {
            laws: Laws::from(&circuit.settings),
            fixed,
            var,
            port_node,
            elements,
            accumulators,
            u: vec![0.0; scale.len()],
            scale,
            time: 0.0,
            h: 1.0e-4,
            port_flow: HashMap::new(),
            topology: circuit.components.iter().map(|c| (c.id, c.kind())).collect(),
            connections: circuit.connections.len(),
        };
        sim.refresh(circuit);
        sim.record_flows();
        sim
    }

    /// Relit les réglages (positions des distributeurs, tarages, vitesses des
    /// moteurs…) sans toucher à l'état.
    fn refresh(&mut self, circuit: &Circuit) {
        self.laws = Laws::from(&circuit.settings);
        for el in &mut self.elements {
            if let Some(c) = circuit.component(el.id) {
                el.params = c.params.clone();
            }
            el.speed =
                el.driver
                    .and_then(|m| circuit.component(m))
                    .map_or(0.0, |m| match m.params {
                        Params::ElectricMotor { rated_speed_rpm, .. }
                        | Params::ThermalEngine { rated_speed_rpm, .. } => rpm_to_rad_s(rated_speed_rpm),
                        _ => 0.0,
                    });
        }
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
            let h = self.h.min(end - self.time).min(self.laws.h_max);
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

    /// Pressions de tous les nœuds pour les inconnues `u`.
    fn pressures(&self, u: &[f64]) -> Vec<f64> {
        self.var.iter().map(|v| v.map_or(0.0, |i| u[i])).collect()
    }

    /// Volume d'huile de chaque nœud (conduites et chambres de vérin) pour
    /// les positions de tige de `u`.
    fn volumes(&self, u: &[f64]) -> Vec<f64> {
        let mut vol = vec![self.laws.pipe_volume; self.fixed.len()];
        for el in &self.elements {
            let (Some((a_cap, a_rod, stroke)), Some(m)) = (cylinder_geometry(&el.params), el.mech) else {
                continue;
            };
            let x = u[m].clamp(0.0, stroke);
            if let Some(&n) = el.nodes.first().filter(|n| **n != usize::MAX) {
                vol[n] += self.laws.dead_volume + a_cap * x;
            }
            if let Some(&n) = el.nodes.get(1).filter(|n| **n != usize::MAX) {
                vol[n] += self.laws.dead_volume + a_rod * (stroke - x);
            }
        }
        vol
    }

    /// Huile stockée dans chaque nœud libre (compressibilité, accumulateurs).
    fn stored(&self, volumes: &[f64], p: &[f64], node: usize) -> f64 {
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
    fn element_flows(laws: &Laws, el: &Element, p: &[f64], u: &[f64], flows: &mut [f64; 4]) -> f64 {
        *flows = [0.0; 4];
        let kind = el.params.kind();
        let pr = |port: &str| {
            let i = port_index(kind, port);
            el.nodes.get(i).filter(|n| **n != usize::MAX).map_or(0.0, |n| p[*n])
        };
        let through = |from: &str, to: &str, q: f64, flows: &mut [f64; 4]| {
            let (i, j) = (port_index(kind, from), port_index(kind, to));
            if i < 4 && j < 4 {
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
            Params::FlowMeter => {
                // Quasi transparent : 0,01 bar sous 10 L/min.
                const CONDUCTANCE: f64 = 10.0 / 60_000.0 / 1.0e3;
                through("in", "out", (pr("in") - pr("out")) * CONDUCTANCE, flows);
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
            | Params::DoubleRodCylinder { .. } => {
                let Some(m) = el.mech else { return 0.0 };
                let Some((a_cap, a_rod, stroke)) = cylinder_geometry(&el.params) else {
                    return 0.0;
                };
                let (x, v) = (u[m], u[m + 1]);
                let load = load_mass(&el.params);
                let mass = laws.piston_mass + load;
                let mut force = -laws.friction(v) + laws::stop_force(x, v, stroke, mass);
                let p_cap = el.nodes.first().filter(|n| **n != usize::MAX).map_or(0.0, |n| p[*n]);
                let p_rod = el.nodes.get(1).filter(|n| **n != usize::MAX).map_or(0.0, |n| p[*n]);
                flows[0] = a_cap * v;
                force += p_cap * a_cap;
                match el.params {
                    Params::SingleActingCylinder { spring_force_n, .. } => {
                        force -= spring_force_n * (1.0 + x.clamp(0.0, stroke) / stroke.max(1e-6));
                    }
                    _ => {
                        flows[1] = -a_rod * v;
                        force -= p_rod * a_rod;
                    }
                }
                let driving = matches!(el.params, Params::DoubleActingCylinder { driving_load: true, .. });
                force += if driving {
                    load * GRAVITY
                } else {
                    el.gravity * load * GRAVITY
                };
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
        let mut flows = [0.0; 4];
        for el in &self.elements {
            let accel = Self::element_flows(&self.laws, el, &p, u, &mut flows);
            for (k, &n) in el.nodes.iter().enumerate().take(4) {
                if n != usize::MAX {
                    net[n] -= flows[k];
                }
            }
            if let Some(m) = el.mech {
                if el.params.kind() == ComponentKind::HydraulicMotor {
                    r[m] = u[m] - u0[m] - h * accel;
                } else {
                    r[m] = u[m] - u0[m] - h * u[m + 1];
                    r[m + 1] = u[m + 1] - u0[m + 1] - h * accel;
                }
            }
        }
        for (node, v) in self.var.iter().enumerate() {
            if let Some(i) = v {
                let gain = self.laws.beta / volumes[node];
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
        let mut flows = [0.0; 4];
        self.port_flow.clear();
        for el in &self.elements {
            Self::element_flows(&self.laws, el, &p, &self.u, &mut flows);
            for (k, spec) in el.params.kind().ports().iter().enumerate().take(4) {
                if spec.domain == PortDomain::Hydraulic {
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

    /// Débit entrant dans un composant par l'un de ses orifices (L/min).
    pub fn flow_lpm(&self, circuit: &Circuit, port: &PortRef) -> Option<f64> {
        let kind = circuit.component(port.component)?.kind();
        self.port_flow.get(&Self::port_key(port, kind)?).map(|q| q * 60_000.0)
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

    /// Vitesse d'un moteur hydraulique (tr/min).
    pub fn motor_speed_rpm(&self, id: ComponentId) -> Option<f64> {
        let el = self
            .elements
            .iter()
            .find(|e| e.id == id && e.params.kind() == ComponentKind::HydraulicMotor)?;
        Some(self.u[el.mech?] * 60.0 / TAU)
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
mod tests;
