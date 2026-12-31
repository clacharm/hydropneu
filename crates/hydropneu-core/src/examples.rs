//! Circuits d'exemple : les montages du TP1, et les premiers montages
//! pneumatiques (docs/CADRAGE.md §3.4).

use crate::catalog::{
    Cam, CoilSide, Command, ComponentKind as K, ControlPreset, Controls, Params, Side, TimerMode, ValveCenter,
    ValvePosition, Workspace,
};
use crate::circuit::{Circuit, ComponentId, GridPos, PortRef, Rotation};
use crate::load::LoadLaw;

fn p(c: ComponentId, port: &str) -> PortRef {
    PortRef::new(c, port)
}

fn g(x: i32, y: i32) -> GridPos {
    GridPos::new(x, y)
}

/// Montage 1 : alimentation d'un vérin double effet (TP1, p. 3 à 9).
///
/// Disposition reprise du sujet : vérin en haut à gauche, distributeur 4/3 au
/// centre, groupe moteur-pompe en bas, limiteur de pression et filtre à droite.
pub fn montage1() -> Circuit {
    let mut c = Circuit::new("Montage 1");
    let cylinder = c.add(K::DoubleActingCylinder.default_params(), g(0, -22));
    let valve = c.add(K::Valve43.default_params(), g(20, 0));
    let motor = c.add(K::ElectricMotor.default_params(), g(9, 20));
    let pump = c.add(K::FixedPump.default_params(), g(18, 20));
    let tee = c.add(K::Tee.default_params(), g(18, 10));
    let relief = c.add(K::ReliefValve.default_params(), g(30, 16));
    let filter = c.add(K::Filter.default_params(), g(38, 16));
    let tank_pump = c.add(K::Tank.default_params(), g(18, 26));
    let tank_relief = c.add(K::Tank.default_params(), g(30, 26));
    let tank_filter = c.add(K::Tank.default_params(), g(38, 26));

    let links = [
        (p(motor, "shaft"), p(pump, "shaft"), vec![]),
        (p(pump, "in"), p(tank_pump, "port"), vec![]),
        (p(pump, "out"), p(tee, "1"), vec![]),
        (p(tee, "2"), p(valve, "P"), vec![]),
        (p(tee, "3"), p(relief, "in"), vec![g(30, 10)]),
        (p(relief, "out"), p(tank_relief, "port"), vec![]),
        (p(valve, "A"), p(cylinder, "cap"), vec![g(18, -15)]),
        (p(valve, "B"), p(cylinder, "rod"), vec![g(22, -29)]),
        (p(valve, "T"), p(filter, "in"), vec![g(22, 6), g(38, 6)]),
        (p(filter, "out"), p(tank_filter, "port"), vec![]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("montage 1 : liaison valide");
    }
    c
}

/// Groupe moteur-pompe du montage 1 (pompe `pump`) avec son limiteur de
/// pression à 100 bar ; rend le raccord en T dont la voie 2 attend le
/// distributeur (P en (18, 2)).
fn power_unit(c: &mut Circuit, pump: Params) -> ComponentId {
    let motor = c.add(K::ElectricMotor.default_params(), g(9, 20));
    let pump = c.add(pump, g(18, 20));
    let tee = c.add(Params::Tee, g(18, 10));
    let relief = c.add(K::ReliefValve.default_params(), g(30, 16));
    let tank_pump = c.add(Params::Tank, g(18, 26));
    let tank_relief = c.add(Params::Tank, g(30, 26));
    let links = [
        (p(motor, "shaft"), p(pump, "shaft"), vec![]),
        (p(pump, "in"), p(tank_pump, "port"), vec![]),
        (p(pump, "out"), p(tee, "1"), vec![]),
        (p(tee, "3"), p(relief, "in"), vec![g(30, 10)]),
        (p(relief, "out"), p(tank_relief, "port"), vec![]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("groupe moteur-pompe");
    }
    tee
}

/// Distributeur 4/3 à leviers en (20, 0), P depuis `tee`, T au réservoir.
fn valve43(c: &mut Circuit, tee: ComponentId, center: ValveCenter) -> ComponentId {
    let valve = c.add(
        Params::Valve43 {
            center,
            position: ValvePosition::Center,
            controls: ControlPreset::Levers.controls(true),
        },
        g(20, 0),
    );
    let tank = c.add(Params::Tank, g(26, 4));
    c.connect(p(tee, "2"), p(valve, "P"), vec![]).expect("alimentation");
    c.connect(p(valve, "T"), p(tank, "port"), vec![]).expect("retour");
    valve
}

/// Hydraulique 2 : vérin vertical, tige en haut, portant 2 000 kg. À la
/// descente (case de droite), la charge entraîne la tige : sans retenue,
/// elle tomberait plus vite que la pompe ne remplit la chambre côté tige.
/// La valve d'équilibrage, sur la chambre côté fond, ne laisse sortir
/// l'huile que si p(fond) + 4 × p(tige) atteint 35 bar : la charge seule
/// (25 bar) ne l'ouvre pas, la pression de la pompe côté tige la fait
/// descendre au débit de la pompe. À la montée, l'huile passe par le clapet.
pub fn hydraulique2() -> Circuit {
    let mut c = Circuit::new("Hydraulique 2");
    let cylinder = c.add(
        Params::DoubleActingCylinder {
            piston_diameter_mm: 100.0,
            rod_diameter_mm: 40.0,
            stroke_mm: 500.0,
            load_mass_kg: 2000.0,
            driving_load: false,
            cushioned: false,
        },
        g(0, -22),
    );
    let tee = power_unit(&mut c, K::FixedPump.default_params());
    let valve = valve43(&mut c, tee, ValveCenter::Tandem);
    let balance = c.add(
        Params::CounterbalanceValve {
            set_pressure_bar: 35.0,
            pilot_ratio: 4.0,
        },
        g(12, -9),
    );
    let tee_rod = c.add(Params::Tee, g(22, -20));
    let links = [
        (p(cylinder, "cap"), p(balance, "in"), vec![g(12, -15)]),
        (p(balance, "out"), p(valve, "A"), vec![]),
        (p(valve, "B"), p(tee_rod, "1"), vec![]),
        (p(tee_rod, "2"), p(cylinder, "rod"), vec![g(22, -29)]),
        (p(tee_rod, "3"), p(balance, "X"), vec![g(6, -20), g(6, -9)]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("hydraulique 2");
    }
    c
}

/// Hydraulique 3 : le montage 1 avec une pompe à cylindrée variable
/// compensée à 80 bar (le limiteur, à 100 bar, ne sert plus que de
/// sécurité) et un manomètre isolé par un robinet d'arrêt.
pub fn hydraulique3() -> Circuit {
    let mut c = Circuit::new("Hydraulique 3");
    let cylinder = c.add(K::DoubleActingCylinder.default_params(), g(0, -22));
    let pump = Params::VariablePump {
        displacement_cm3: 5.0,
        setting_pct: 100.0,
        compensated: true,
        compensator_bar: 80.0,
        volumetric_efficiency_pct: 92.0,
        mechanical_efficiency_pct: 97.0,
    };
    let tee = power_unit(&mut c, pump);
    let tee_gauge = c.add(Params::Tee, g(18, 6));
    let valve = c.add(K::Valve43.default_params(), g(20, 0));
    let tank = c.add(Params::Tank, g(26, 4));
    let shutoff = c.add(
        Params::ShutoffValve {
            section_mm2: 20.0,
            opening_pct: 100.0,
        },
        g(4, 3),
    );
    let gauge = c.add(Params::PressureGauge, g(4, -2));
    let links = [
        (p(tee, "2"), p(tee_gauge, "1"), vec![]),
        (p(tee_gauge, "2"), p(valve, "P"), vec![]),
        (p(tee_gauge, "3"), p(shutoff, "out"), vec![g(4, 6)]),
        (p(shutoff, "in"), p(gauge, "port"), vec![]),
        (p(valve, "T"), p(tank, "port"), vec![]),
        (p(valve, "A"), p(cylinder, "cap"), vec![g(18, -15)]),
        (p(valve, "B"), p(cylinder, "rod"), vec![g(22, -29)]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("hydraulique 3");
    }
    c
}

/// Hydraulique 4 : deux vérins Ø 50 inégalement chargés (300 et 1 500 kg)
/// alimentés par un diviseur de débit : chacun reçoit la moitié du débit et
/// ils sortent ensemble ; en rentrée, le diviseur réunit les deux retours.
pub fn hydraulique4() -> Circuit {
    let mut c = Circuit::new("Hydraulique 4");
    let cylinder = |load_mass_kg| Params::DoubleActingCylinder {
        piston_diameter_mm: 50.0,
        rod_diameter_mm: 20.0,
        stroke_mm: 200.0,
        load_mass_kg,
        driving_load: false,
        cushioned: false,
    };
    let left = c.add(cylinder(300.0), g(0, -22));
    let right = c.add(cylinder(1500.0), g(16, -22));
    if let Some(x) = c.component_mut(right) {
        x.mirrored = true;
    }
    let tee = power_unit(&mut c, K::FixedPump.default_params());
    let valve = valve43(&mut c, tee, ValveCenter::Tandem);
    let divider = c.add(Params::FlowDivider { split_pct: 50.0 }, g(8, -8));
    let tee_rod = c.add(Params::Tee, g(8, -29));
    let links = [
        (p(valve, "A"), p(divider, "P"), vec![]),
        (p(divider, "A"), p(left, "cap"), vec![]),
        (p(divider, "B"), p(right, "cap"), vec![]),
        (p(left, "rod"), p(tee_rod, "1"), vec![]),
        (p(tee_rod, "2"), p(right, "rod"), vec![]),
        (
            p(tee_rod, "3"),
            p(valve, "B"),
            vec![g(8, -48), g(26, -48), g(26, -6), g(22, -6)],
        ),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("hydraulique 4");
    }
    c
}

/// Hydraulique 5 : un vérin rotatif (180°) commandé par un 4/3 à pilotage
/// hydraulique (X, Y), centré par ressorts. Un petit 4/3 à boutons, centre
/// flottant, envoie la pression du groupe sur X ou sur Y ; relâché, il met
/// les pilotages au réservoir et le distributeur principal se recentre : le
/// vérin rotatif s'arrête et reste en place (centre fermé).
pub fn hydraulique5() -> Circuit {
    let mut c = Circuit::new("Hydraulique 5");
    let rotary = c.add(K::RotaryActuator.default_params(), g(20, -14));
    let tee = power_unit(&mut c, K::FixedPump.default_params());
    let tee_pilot = c.add(Params::Tee, g(18, 6));
    let main = c.add(
        Params::Valve43 {
            center: ValveCenter::Closed,
            position: ValvePosition::Center,
            controls: ControlPreset::PilotSpring.controls(true),
        },
        g(20, 0),
    );
    let tank = c.add(Params::Tank, g(26, 4));
    let pilot = c.add(
        Params::Valve43 {
            center: ValveCenter::Float,
            position: ValvePosition::Center,
            controls: ControlPreset::PushButtonSpring.controls(true),
        },
        g(-4, 12),
    );
    let tank_pilot = c.add(Params::Tank, g(-2, 18));
    let links = [
        (p(tee, "2"), p(tee_pilot, "1"), vec![]),
        (p(tee_pilot, "2"), p(main, "P"), vec![]),
        (p(main, "T"), p(tank, "port"), vec![]),
        (p(main, "A"), p(rotary, "A"), vec![]),
        (p(main, "B"), p(rotary, "B"), vec![]),
        (p(tee_pilot, "3"), p(pilot, "P"), vec![g(12, 6), g(12, 16), g(-6, 16)]),
        (p(pilot, "T"), p(tank_pilot, "port"), vec![]),
        (p(pilot, "A"), p(main, "X"), vec![g(-6, 0)]),
        (p(pilot, "B"), p(main, "Y"), vec![g(-2, 8), g(36, 8), g(36, 0)]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("hydraulique 5");
    }
    c
}

/// Pneumatique 1 : vérin double effet commandé par un distributeur 5/2 à
/// bouton-poussoir et rappel par ressort, vitesse réglée à l'échappement par
/// deux réducteurs de débit unidirectionnels.
pub fn pneumatique1() -> Circuit {
    let mut c = Circuit::new("Pneumatique 1");
    c.workspace = Workspace::Pneumatic;
    let cylinder = c.add(K::PneuDoubleActingCylinder.default_params(), g(0, -22));
    // Entrée côté vérin : l'air qui s'échappe du vérin est étranglé, celui qui
    // y entre passe par le clapet.
    let restrictor_cap = c.add(K::PneuFlowRestrictor.default_params(), g(12, -9));
    let restrictor_rod = c.add(K::PneuFlowRestrictor.default_params(), g(32, -20));
    let valve = c.add(K::PneuValve52.default_params(), g(20, 0));
    let frl = c.add(K::AirServiceUnit.default_params(), g(23, 11));
    let source = c.add(K::AirSource.default_params(), g(23, 20));
    if let Some(f) = c.component_mut(frl) {
        f.rotation = Rotation::R180;
    }
    let links = [
        (p(cylinder, "cap"), p(restrictor_cap, "in"), vec![g(12, -15)]),
        (p(restrictor_cap, "out"), p(valve, "4"), vec![]),
        (p(cylinder, "rod"), p(restrictor_rod, "in"), vec![g(32, -29)]),
        (p(restrictor_rod, "out"), p(valve, "2"), vec![]),
        (p(source, "out"), p(frl, "in"), vec![]),
        (p(frl, "out"), p(valve, "1"), vec![]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("pneumatique 1 : liaison valide");
    }
    c
}

/// Montages d'exemple proposés dans le menu Fichier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Example {
    Montage1,
    Hydraulique2,
    Hydraulique3,
    Hydraulique4,
    Hydraulique5,
    Pneumatique1,
    Pneumatique2,
    Pneumatique3,
    Pneumatique4,
    Pneumatique5,
    Pneumatique6,
    Electropneumatique1,
    Electropneumatique2,
    Electropneumatique3,
    Electropneumatique4,
    Electrohydraulique1,
    Electrohydraulique2,
    Electrohydraulique3,
    Electrohydraulique4,
    Electrohydraulique5,
}

impl Example {
    pub const ALL: [Example; 20] = [
        Example::Montage1,
        Example::Hydraulique2,
        Example::Hydraulique3,
        Example::Hydraulique4,
        Example::Hydraulique5,
        Example::Pneumatique1,
        Example::Pneumatique2,
        Example::Pneumatique3,
        Example::Pneumatique4,
        Example::Pneumatique5,
        Example::Pneumatique6,
        Example::Electropneumatique1,
        Example::Electropneumatique2,
        Example::Electropneumatique3,
        Example::Electropneumatique4,
        Example::Electrohydraulique1,
        Example::Electrohydraulique2,
        Example::Electrohydraulique3,
        Example::Electrohydraulique4,
        Example::Electrohydraulique5,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Example::Montage1 => "Hydraulique — montage 1 du TP (vérin double effet, 4/3)",
            Example::Hydraulique2 => "Hydraulique 2 — charge motrice retenue par une valve d'équilibrage",
            Example::Hydraulique3 => "Hydraulique 3 — pompe à cylindrée variable compensée, robinet de manomètre",
            Example::Hydraulique4 => "Hydraulique 4 — deux vérins synchronisés par un diviseur de débit",
            Example::Hydraulique5 => "Hydraulique 5 — vérin rotatif, distributeur 4/3 à pilotage hydraulique",
            Example::Pneumatique1 => "Pneumatique 1 — commande directe, vitesse réglée à l'échappement",
            Example::Pneumatique2 => "Pneumatique 2 — commande bimanuelle (cellule ET)",
            Example::Pneumatique3 => "Pneumatique 3 — aller-retour semi-automatique A+ A−",
            Example::Pneumatique4 => "Pneumatique 4 — cycle continu A+ A− temporisé en fin de course",
            Example::Pneumatique5 => "Pneumatique 5 — séquence A+ B+ A− B−",
            Example::Pneumatique6 => "Pneumatique 6 — séquence A+ B+ B− A−, galets escamotables",
            Example::Electropneumatique1 => "Électropneumatique 1 — commande directe d'une électrovanne",
            Example::Electropneumatique2 => "Électropneumatique 2 — commande indirecte par un relais",
            Example::Electropneumatique3 => "Électropneumatique 3 — marche-arrêt par auto-maintien",
            Example::Electropneumatique4 => "Électropneumatique 4 — aller-retour par fin de course",
            Example::Electrohydraulique1 => "Électrohydraulique 1 — 4/3 à deux bobines, pressostat et voyant",
            Example::Electrohydraulique2 => "Électrohydraulique 2 — va-et-vient continu par fins de course",
            Example::Electrohydraulique3 => "Électrohydraulique 3 — presse, retour au pressostat",
            Example::Electrohydraulique4 => "Électrohydraulique 4 — pompe à vide au repos, relais verrouillés",
            Example::Electrohydraulique5 => "Électrohydraulique 5 — serrage maintenu 3 s par un relais temporisé",
        }
    }

    pub fn build(self) -> Circuit {
        match self {
            Example::Montage1 => montage1(),
            Example::Hydraulique2 => hydraulique2(),
            Example::Hydraulique3 => hydraulique3(),
            Example::Hydraulique4 => hydraulique4(),
            Example::Hydraulique5 => hydraulique5(),
            Example::Pneumatique1 => pneumatique1(),
            Example::Pneumatique2 => pneumatique2(),
            Example::Pneumatique3 => pneumatique3(),
            Example::Pneumatique4 => pneumatique4(),
            Example::Pneumatique5 => pneumatique5(),
            Example::Pneumatique6 => pneumatique6(),
            Example::Electropneumatique1 => electropneumatique1(),
            Example::Electropneumatique2 => electropneumatique2(),
            Example::Electropneumatique3 => electropneumatique3(),
            Example::Electropneumatique4 => electropneumatique4(),
            Example::Electrohydraulique1 => electrohydraulique1(),
            Example::Electrohydraulique2 => electrohydraulique2(),
            Example::Electrohydraulique3 => electrohydraulique3(),
            Example::Electrohydraulique4 => electrohydraulique4(),
            Example::Electrohydraulique5 => electrohydraulique5(),
        }
    }
}

/// Source d'air à 6 bar sous l'orifice 1 d'un distributeur 3/2 posé en `at`
/// (chaque distributeur a la sienne, comme sur les schémas usuels).
fn source_under(c: &mut Circuit, valve: ComponentId, at: GridPos, valve_port_x: i32) {
    let source = c.add(
        Params::AirSource { pressure_bar: 6.0 },
        g(at.x + valve_port_x, at.y + 8),
    );
    c.connect(p(source, "out"), p(valve, "1"), vec![])
        .expect("source sous le distributeur");
}

/// Distributeur 3/2 normalement fermé posé en `at`, avec sa source.
fn valve32(c: &mut Circuit, at: GridPos, preset: ControlPreset, cam: Option<Cam>) -> ComponentId {
    let id = c.add(
        Params::PneuValve32 {
            normally_open: false,
            actuated: false,
            controls: preset.controls(false),
            cam,
        },
        at,
    );
    source_under(c, id, at, 1);
    id
}

/// Vérin A, réducteurs de débit, distributeur 5/2 et cellule ET communs aux
/// montages pneumatiques 2 et 3 (disposition de [`pneumatique1`]) : la sortie
/// de la cellule pilote l'orifice 14.
fn cylinder_and_and_cell(c: &mut Circuit, preset: ControlPreset) -> (ComponentId, ComponentId, ComponentId) {
    c.workspace = Workspace::Pneumatic;
    let cylinder = c.add(K::PneuDoubleActingCylinder.default_params(), g(0, -22));
    let restrictor_cap = c.add(K::PneuFlowRestrictor.default_params(), g(12, -9));
    let restrictor_rod = c.add(K::PneuFlowRestrictor.default_params(), g(32, -20));
    let valve = c.add(
        Params::PneuValve52 {
            actuated: false,
            controls: preset.controls(false),
            cam: None,
        },
        g(20, 0),
    );
    let source = c.add(Params::AirSource { pressure_bar: 6.0 }, g(23, 9));
    let and = c.add(K::TwoPressureValve.default_params(), g(4, 12));
    let links = [
        (p(cylinder, "cap"), p(restrictor_cap, "in"), vec![g(12, -15)]),
        (p(restrictor_cap, "out"), p(valve, "4"), vec![]),
        (p(cylinder, "rod"), p(restrictor_rod, "in"), vec![g(32, -29)]),
        (p(restrictor_rod, "out"), p(valve, "2"), vec![]),
        (p(source, "out"), p(valve, "1"), vec![]),
        (p(and, "out"), p(valve, "14"), vec![]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("vérin et distributeur");
    }
    (cylinder, valve, and)
}

/// Pneumatique 2 : commande bimanuelle. Le vérin ne sort que si les deux
/// boutons sont enfoncés (cellule ET) ; il rentre dès qu'on en lâche un.
pub fn pneumatique2() -> Circuit {
    let mut c = Circuit::new("Pneumatique 2");
    let (_, _, and) = cylinder_and_and_cell(&mut c, ControlPreset::PilotSpring);
    let left = valve32(&mut c, g(-12, 24), ControlPreset::PushButtonSpring, None);
    let right = valve32(&mut c, g(16, 24), ControlPreset::PushButtonSpring, None);
    c.connect(p(left, "2"), p(and, "a"), vec![]).expect("bouton gauche");
    c.connect(p(right, "2"), p(and, "b"), vec![]).expect("bouton droit");
    c
}

/// Pneumatique 3 : aller-retour semi-automatique A+ A−. Un appui sur m,
/// tige rentrée (a0), fait sortir la tige ; en fin de course a1 la fait
/// rentrer. Bouton maintenu : le cycle recommence.
pub fn pneumatique3() -> Circuit {
    let mut c = Circuit::new("Pneumatique 3");
    let (cylinder, valve, and) = cylinder_and_and_cell(&mut c, ControlPreset::DoublePilot);
    let start = valve32(&mut c, g(-12, 24), ControlPreset::PushButtonSpring, None);
    let cam = |extended| {
        Some(Cam {
            cylinder,
            extended,
            one_way: false,
        })
    };
    let a0 = valve32(&mut c, g(16, 24), ControlPreset::PushButtonSpring, cam(false));
    let a1 = valve32(&mut c, g(44, 12), ControlPreset::PushButtonSpring, cam(true));
    for v in [a0, a1] {
        if let Some(ctl) = c.component_mut(v).and_then(|x| x.params.controls_mut()) {
            ctl.left.command = crate::catalog::Command::Roller;
        }
    }
    for (a, b) in [
        (p(start, "2"), p(and, "a")),
        (p(a0, "2"), p(and, "b")),
        (p(a1, "2"), p(valve, "12")),
    ] {
        c.connect(a, b, vec![]).expect("capteurs");
    }
    // Tige rentrée au départ : a0 est actionné.
    if let Some(x) = c.component_mut(a0) {
        x.params.set_cell(0);
    }
    c
}

/// Distributeur 3/2 à galet (capteur de fin de course) actionné par
/// `cylinder`, tige sortie (`extended`) ou rentrée ; escamotable si
/// `one_way`. Posé en `at` avec sa source.
fn roller(c: &mut Circuit, at: GridPos, cylinder: ComponentId, extended: bool, one_way: bool) -> ComponentId {
    let cam = Cam {
        cylinder,
        extended,
        one_way,
    };
    let id = valve32(c, at, ControlPreset::PushButtonSpring, Some(cam));
    if let Some(ctl) = c.component_mut(id).and_then(|x| x.params.controls_mut()) {
        ctl.left.command = crate::catalog::Command::Roller;
    }
    // Tige rentrée au départ : un capteur a0 non escamotable est actionné.
    if !extended && !one_way {
        if let Some(x) = c.component_mut(id) {
            x.params.set_cell(0);
        }
    }
    id
}

/// Un vérin double effet piloté par un 5/2 bistable (double pilotage), avec
/// la vitesse réglée à l'échappement des deux côtés, décalé de `dx` : même
/// disposition que [`pneumatique1`]. Rend (vérin, distributeur).
fn axis(c: &mut Circuit, dx: i32) -> (ComponentId, ComponentId) {
    let cylinder = c.add(K::PneuDoubleActingCylinder.default_params(), g(dx, -24));
    let restrictor_cap = c.add(K::PneuFlowRestrictor.default_params(), g(dx + 12, -9));
    let restrictor_rod = c.add(K::PneuFlowRestrictor.default_params(), g(dx + 32, -20));
    let valve = c.add(
        Params::PneuValve52 {
            actuated: false,
            controls: ControlPreset::DoublePilot.controls(false),
            cam: None,
        },
        g(dx + 20, 0),
    );
    let source = c.add(Params::AirSource { pressure_bar: 6.0 }, g(dx + 23, 9));
    let links = [
        (p(cylinder, "cap"), p(restrictor_cap, "in"), vec![g(dx + 12, -15)]),
        (p(restrictor_cap, "out"), p(valve, "4"), vec![]),
        (p(cylinder, "rod"), p(restrictor_rod, "in"), vec![g(dx + 32, -29)]),
        (p(restrictor_rod, "out"), p(valve, "2"), vec![]),
        (p(source, "out"), p(valve, "1"), vec![]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("axe pneumatique");
    }
    (cylinder, valve)
}

/// Pneumatique 4 : cycle continu A+ A−. Le sélecteur à levier (marche)
/// autorise le départ tige rentrée (cellule ET avec a0) ; en fin de course,
/// a1 remplit un réservoir de 0,1 L à travers un réducteur de 0,2 mm² : le
/// distributeur de temporisation bascule à 2 bar, environ 0,7 s plus tard,
/// et fait rentrer la tige.
pub fn pneumatique4() -> Circuit {
    let mut c = Circuit::new("Pneumatique 4");
    c.workspace = Workspace::Pneumatic;
    let (cylinder, valve) = axis(&mut c, 0);
    let and = c.add(K::TwoPressureValve.default_params(), g(4, 12));
    let run = valve32(&mut c, g(-12, 26), ControlPreset::Levers, None);
    let a0 = roller(&mut c, g(16, 26), cylinder, false, false);
    let a1 = roller(&mut c, g(52, 26), cylinder, true, false);
    // Temporisation : a1 remplit le réservoir à travers le réducteur
    // (étranglé dans ce sens, vidange rapide par le clapet) ; le
    // distributeur de temporisation, retourné, a son pilotage à droite.
    let restrictor = c.add(Params::PneuFlowRestrictor { section_mm2: 0.2 }, g(53, 16));
    let tee = c.add(Params::Tee, g(53, 6));
    let tank = c.add(Params::AirTank { volume_l: 0.1 }, g(60, 9));
    let timer = c.add(
        Params::PneuValve32 {
            normally_open: false,
            actuated: false,
            controls: ControlPreset::PilotSpring.controls(false),
            cam: None,
        },
        g(42, -2),
    );
    for (id, rotation, mirrored) in [(restrictor, Rotation::R180, false), (timer, Rotation::R0, true)] {
        if let Some(x) = c.component_mut(id) {
            x.rotation = rotation;
            x.mirrored = mirrored;
        }
    }
    source_under(&mut c, timer, g(42, -2), -1);
    for (a, b, waypoints) in [
        (p(and, "out"), p(valve, "14"), vec![]),
        (p(run, "2"), p(and, "a"), vec![]),
        (p(a0, "2"), p(and, "b"), vec![]),
        (p(a1, "2"), p(restrictor, "in"), vec![]),
        (p(restrictor, "out"), p(tee, "1"), vec![]),
        (p(tee, "2"), p(tank, "port"), vec![]),
        (p(tee, "3"), p(timer, "12"), vec![g(53, -2)]),
        (p(timer, "2"), p(valve, "12"), vec![g(41, -6), g(33, -6), g(33, 0)]),
    ] {
        c.connect(a, b, waypoints).expect("pneumatique 4");
    }
    c
}

/// Pneumatique 5 : A+ B+ A− B−, sans signal bloquant. A+ = m · b0,
/// B+ = a1, A− = b1, B− = a0.
pub fn pneumatique5() -> Circuit {
    let mut c = Circuit::new("Pneumatique 5");
    c.workspace = Workspace::Pneumatic;
    let (a, valve_a) = axis(&mut c, 0);
    let (b, valve_b) = axis(&mut c, 48);
    let and = c.add(K::TwoPressureValve.default_params(), g(4, 12));
    let start = valve32(&mut c, g(-12, 26), ControlPreset::PushButtonSpring, None);
    let b0 = roller(&mut c, g(16, 26), b, false, false);
    let a1 = roller(&mut c, g(36, 26), a, true, false);
    let b1 = roller(&mut c, g(56, 26), b, true, false);
    let a0 = roller(&mut c, g(76, 26), a, false, false);
    for (x, y) in [
        (p(start, "2"), p(and, "a")),
        (p(b0, "2"), p(and, "b")),
        (p(and, "out"), p(valve_a, "14")),
    ] {
        c.connect(x, y, vec![]).expect("pneumatique 5");
    }
    // Pilotages tracés à des hauteurs distinctes.
    for (x, y, waypoints) in [
        (p(a1, "2"), p(valve_b, "14"), vec![g(37, 16), g(55, 16), g(55, 0)]),
        (p(b1, "2"), p(valve_a, "12"), vec![g(57, 13), g(33, 13), g(33, 0)]),
        (p(a0, "2"), p(valve_b, "12"), vec![g(77, 19), g(81, 19), g(81, 0)]),
    ] {
        c.connect(x, y, waypoints).expect("pneumatique 5");
    }
    c
}

/// Pneumatique 6 : A+ B+ B− A−. Sans précaution, a1 bloquerait B− et b0
/// bloquerait A− : a1 et b0 sont des galets escamotables, qui ne donnent
/// qu'une impulsion au passage de la tige. A+ = m · a0, B+ = a1 (impulsion),
/// B− = b1, A− = b0 (impulsion, au retour de B).
pub fn pneumatique6() -> Circuit {
    let mut c = Circuit::new("Pneumatique 6");
    c.workspace = Workspace::Pneumatic;
    let (a, valve_a) = axis(&mut c, 0);
    let (b, valve_b) = axis(&mut c, 48);
    let and = c.add(K::TwoPressureValve.default_params(), g(4, 12));
    let start = valve32(&mut c, g(-12, 26), ControlPreset::PushButtonSpring, None);
    let a0 = roller(&mut c, g(16, 26), a, false, false);
    let a1 = roller(&mut c, g(36, 26), a, true, true);
    let b1 = roller(&mut c, g(56, 26), b, true, false);
    let b0 = roller(&mut c, g(76, 26), b, false, true);
    for (x, y) in [
        (p(start, "2"), p(and, "a")),
        (p(a0, "2"), p(and, "b")),
        (p(and, "out"), p(valve_a, "14")),
    ] {
        c.connect(x, y, vec![]).expect("pneumatique 6");
    }
    // Pilotages tracés à des hauteurs distinctes.
    for (x, y, waypoints) in [
        (p(a1, "2"), p(valve_b, "14"), vec![g(37, 16), g(55, 16), g(55, 0)]),
        (p(b1, "2"), p(valve_b, "12"), vec![g(57, 19), g(81, 19), g(81, 0)]),
        (p(b0, "2"), p(valve_a, "12"), vec![g(77, 13), g(33, 13), g(33, 0)]),
    ] {
        c.connect(x, y, waypoints).expect("pneumatique 6");
    }
    c
}

/// Côté d'un distributeur : commande et ressort.
fn side(command: Command, spring: bool) -> Side {
    Side { command, spring }
}

/// Fils d'un schéma électrique.
fn wires(c: &mut Circuit, links: Vec<(PortRef, PortRef, Vec<GridPos>)>) {
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("fil");
    }
}

/// Partie puissance des montages électropneumatiques : l'axe de
/// [`pneumatique1`] (vitesse réglée à l'échappement), 5/2 à électroaimant
/// Y1 et rappel par ressort. Rend (vérin, distributeur).
fn electro_axis(c: &mut Circuit) -> (ComponentId, ComponentId) {
    c.workspace = Workspace::ElectroPneumatic;
    let (cylinder, valve) = axis(c, 0);
    if let Some(ctl) = c.component_mut(valve).and_then(|v| v.params.controls_mut()) {
        *ctl = Controls {
            left: side(Command::Solenoid, false),
            right: side(Command::None, true),
        };
    }
    (cylinder, valve)
}

/// Alimentation 24 V en (46, -14) : + en (46, -17), 0 V en (46, -11).
fn supply(c: &mut Circuit) -> ComponentId {
    c.add(Params::PowerSupply, g(46, -14))
}

fn button(c: &mut Circuit, at: GridPos, normally_open: bool) -> ComponentId {
    c.add(
        Params::ManualSwitch {
            normally_open,
            latching: false,
            actuated: false,
        },
        at,
    )
}

fn coil(c: &mut Circuit, at: GridPos, valve: ComponentId) -> ComponentId {
    c.add(
        Params::SolenoidCoil {
            valve: Some(valve),
            side: CoilSide::Left,
        },
        at,
    )
}

/// Branche du + (rail en y = -30) vers la borne `to` en abscisse x.
fn plus(g0: ComponentId, to: PortRef, x: i32) -> (PortRef, PortRef, Vec<GridPos>) {
    (p(g0, "+"), to, vec![g(46, -30), g(x, -30)])
}

/// Branche de la borne `from` en abscisse x vers le 0 V (rail en y = 2).
fn zero(g0: ComponentId, from: PortRef, x: i32) -> (PortRef, PortRef, Vec<GridPos>) {
    (from, p(g0, "0V"), vec![g(x, 2), g(46, 2)])
}

/// Électropneumatique 1 : le bouton S1 alimente directement la bobine Y1
/// du distributeur ; relâché, le ressort ramène le distributeur et la tige
/// rentre.
pub fn electropneumatique1() -> Circuit {
    let mut c = Circuit::new("Électropneumatique 1");
    let (_, valve) = electro_axis(&mut c);
    let g0 = supply(&mut c);
    let s1 = button(&mut c, g(56, -18), true);
    let y1 = coil(&mut c, g(56, -6), valve);
    wires(
        &mut c,
        vec![
            plus(g0, p(s1, "1"), 56),
            (p(s1, "2"), p(y1, "A1"), vec![]),
            zero(g0, p(y1, "A2"), 56),
        ],
    );
    c
}

/// Électropneumatique 2 : S1 alimente la bobine du relais K1, dont le
/// contact à fermeture alimente Y1 (commande indirecte : le bouton ne porte
/// que le courant de la bobine du relais).
pub fn electropneumatique2() -> Circuit {
    let mut c = Circuit::new("Électropneumatique 2");
    let (_, valve) = electro_axis(&mut c);
    let g0 = supply(&mut c);
    let s1 = button(&mut c, g(56, -18), true);
    let k1 = c.add(Params::RelayCoil, g(56, -6));
    let k1_y = c.add(
        Params::RelayContact {
            relay: Some(k1),
            normally_open: true,
        },
        g(66, -18),
    );
    let y1 = coil(&mut c, g(66, -6), valve);
    wires(
        &mut c,
        vec![
            plus(g0, p(s1, "1"), 56),
            (p(s1, "2"), p(k1, "A1"), vec![]),
            zero(g0, p(k1, "A2"), 56),
            plus(g0, p(k1_y, "1"), 66),
            (p(k1_y, "2"), p(y1, "A1"), vec![]),
            zero(g0, p(y1, "A2"), 66),
        ],
    );
    c
}

/// Branche d'auto-maintien : `stop` (contact à ouverture) en tête, puis S1
/// (marche) en parallèle avec un contact de K1 ; bobine K1 en bas. Le
/// contact de K1 de la deuxième branche alimente Y1. Rend (S1, K1).
fn self_holding(c: &mut Circuit, g0: ComponentId, stop: ComponentId, valve: ComponentId) -> (ComponentId, ComponentId) {
    let s1 = button(c, g(56, -14), true);
    let k1 = c.add(Params::RelayCoil, g(56, -4));
    let hold = c.add(
        Params::RelayContact {
            relay: Some(k1),
            normally_open: true,
        },
        g(62, -14),
    );
    let k1_y = c.add(
        Params::RelayContact {
            relay: Some(k1),
            normally_open: true,
        },
        g(72, -14),
    );
    let y1 = coil(c, g(72, -4), valve);
    wires(
        c,
        vec![
            plus(g0, p(stop, "1"), 56),
            (p(stop, "2"), p(s1, "1"), vec![]),
            (p(stop, "2"), p(hold, "1"), vec![g(56, -19), g(62, -19)]),
            (p(s1, "2"), p(k1, "A1"), vec![]),
            (p(hold, "2"), p(k1, "A1"), vec![g(62, -9), g(56, -9)]),
            zero(g0, p(k1, "A2"), 56),
            plus(g0, p(k1_y, "1"), 72),
            (p(k1_y, "2"), p(y1, "A1"), vec![]),
            zero(g0, p(y1, "A2"), 72),
        ],
    );
    (s1, k1)
}

/// Électropneumatique 3 : marche-arrêt. Une impulsion sur S1 (marche)
/// alimente K1, qui se maintient par son propre contact : la tige sort et
/// reste sortie. S0 (arrêt, contact à ouverture) coupe le maintien.
pub fn electropneumatique3() -> Circuit {
    let mut c = Circuit::new("Électropneumatique 3");
    let (_, valve) = electro_axis(&mut c);
    let g0 = supply(&mut c);
    let s0 = button(&mut c, g(56, -24), false);
    let (s1, _) = self_holding(&mut c, g0, s0, valve);
    for (id, tag) in [(s0, "S0"), (s1, "S1")] {
        if let Some(x) = c.component_mut(id) {
            x.tag = tag.to_owned();
        }
    }
    c
}

/// Électropneumatique 4 : aller-retour semi-automatique. L'arrêt est le
/// fin de course B1 (contact à ouverture), actionné tige sortie (a1) : la
/// tige sort sur une impulsion de S1 et rentre d'elle-même en fin de
/// course.
pub fn electropneumatique4() -> Circuit {
    let mut c = Circuit::new("Électropneumatique 4");
    let (cylinder, valve) = electro_axis(&mut c);
    let g0 = supply(&mut c);
    let b1 = c.add(
        Params::LimitSwitch {
            cam: Some(Cam {
                cylinder,
                extended: true,
                one_way: false,
            }),
            normally_open: false,
        },
        g(56, -24),
    );
    self_holding(&mut c, g0, b1, valve);
    c
}

/// Électrohydraulique 1 : le 4/3 du montage 1 (centre tandem) commandé par
/// deux bobines, centré par ressorts : S1 alimente Y1 (sortie), S2 Y2
/// (rentrée). Le pressostat B1, piqué sur la chambre côté fond, allume le
/// voyant H1 au-dessus de 80 bar (tige en butée, pression du limiteur) ;
/// au centre tandem la chambre reste en pression (serrage tenu) et H1
/// reste allumé jusqu'à la rentrée.
pub fn electrohydraulique1() -> Circuit {
    let mut c = Circuit::new("Électrohydraulique 1");
    c.workspace = Workspace::ElectroHydraulic;
    let cylinder = c.add(K::DoubleActingCylinder.default_params(), g(0, -22));
    let tee = power_unit(&mut c, K::FixedPump.default_params());
    let valve = valve43(&mut c, tee, ValveCenter::Tandem);
    if let Some(ctl) = c.component_mut(valve).and_then(|v| v.params.controls_mut()) {
        *ctl = Controls {
            left: side(Command::Solenoid, true),
            right: side(Command::Solenoid, true),
        };
    }
    let tee_cap = c.add(Params::Tee, g(18, -12));
    let g0 = c.add(Params::PowerSupply, g(76, -14));
    let b1 = c.add(
        Params::PressureSwitch {
            set_pressure_bar: 80.0,
            normally_open: true,
        },
        g(44, -18),
    );
    let h1 = c.add(Params::Lamp, g(44, -6));
    let s1 = button(&mut c, g(56, -18), true);
    let y1 = c.add(
        Params::SolenoidCoil {
            valve: Some(valve),
            side: CoilSide::Left,
        },
        g(56, -6),
    );
    let s2 = button(&mut c, g(66, -18), true);
    let y2 = c.add(
        Params::SolenoidCoil {
            valve: Some(valve),
            side: CoilSide::Right,
        },
        g(66, -6),
    );
    let links = [
        (p(valve, "A"), p(tee_cap, "1"), vec![]),
        (p(tee_cap, "2"), p(cylinder, "cap"), vec![g(18, -15)]),
        (p(tee_cap, "3"), p(b1, "p"), vec![g(36, -12), g(36, -18)]),
        (p(valve, "B"), p(cylinder, "rod"), vec![g(22, -29)]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("électrohydraulique 1");
    }
    let rail_plus = |to: PortRef, x: i32| (p(g0, "+"), to, vec![g(76, -24), g(x, -24)]);
    let rail_zero = |from: PortRef, x: i32| (from, p(g0, "0V"), vec![g(x, 0), g(76, 0)]);
    wires(
        &mut c,
        vec![
            rail_plus(p(b1, "1"), 44),
            (p(b1, "2"), p(h1, "A1"), vec![]),
            rail_zero(p(h1, "A2"), 44),
            rail_plus(p(s1, "1"), 56),
            (p(s1, "2"), p(y1, "A1"), vec![]),
            rail_zero(p(y1, "A2"), 56),
            rail_plus(p(s2, "1"), 66),
            (p(s2, "2"), p(y2, "A1"), vec![]),
            rail_zero(p(y2, "A2"), 66),
        ],
    );
    c
}

/// Schéma électrique en colonnes, sous un rail + (en haut) et sur un rail
/// 0 V (y = 2). Les contacts d'une colonne sont espacés de 10, sa bobine est
/// en y = -4.
struct Ladder {
    supply: ComponentId,
    /// Abscisse de l'alimentation et ordonnée du rail +.
    x: i32,
    top: i32,
}

impl Ladder {
    fn new(c: &mut Circuit, x: i32, top: i32) -> Self {
        let supply = c.add(Params::PowerSupply, g(x, -14));
        Self { supply, x, top }
    }

    /// Du rail + à la borne `to`, en abscisse `x`.
    fn plus(&self, c: &mut Circuit, to: PortRef, x: i32) {
        let way = vec![g(self.x, self.top), g(x, self.top)];
        wires(c, vec![(p(self.supply, "+"), to, way)]);
    }

    /// Colonne en `x` : contacts en série du rail + à la charge, puis 0 V.
    fn column(&self, c: &mut Circuit, x: i32, contacts: &[ComponentId], load: ComponentId) {
        self.plus(c, p(contacts[0], "1"), x);
        for pair in contacts.windows(2) {
            wires(c, vec![(p(pair[0], "2"), p(pair[1], "1"), vec![])]);
        }
        let last = contacts[contacts.len() - 1];
        let zero = (p(load, "A2"), p(self.supply, "0V"), vec![g(x, 2), g(self.x, 2)]);
        wires(c, vec![(p(last, "2"), p(load, "A1"), vec![]), zero]);
    }
}

/// Contact du relais `relay`.
fn contact(c: &mut Circuit, at: GridPos, relay: ComponentId, normally_open: bool) -> ComponentId {
    let relay = Some(relay);
    c.add(Params::RelayContact { relay, normally_open }, at)
}

/// Fin de course de `cylinder`, tige sortie ou rentrée.
fn limit(c: &mut Circuit, at: GridPos, cylinder: ComponentId, extended: bool, normally_open: bool) -> ComponentId {
    let cam = Some(Cam {
        cylinder,
        extended,
        one_way: false,
    });
    c.add(Params::LimitSwitch { cam, normally_open }, at)
}

/// Bobines Y1 (sortie) et Y2 (rentrée) du distributeur `valve`.
fn two_coils(c: &mut Circuit, valve: ComponentId, x1: i32, x2: i32) -> [ComponentId; 2] {
    let y1 = coil(c, g(x1, -4), valve);
    let y2 = c.add(
        Params::SolenoidCoil {
            valve: Some(valve),
            side: CoilSide::Right,
        },
        g(x2, -4),
    );
    [y1, y2]
}

/// Vérin de 100 mm de course et 4/3 à deux électroaimants, centré par
/// ressorts, alimenté depuis `tee`. Rend (vérin, distributeur).
fn solenoid_axis(c: &mut Circuit, tee: ComponentId, center: ValveCenter) -> (ComponentId, ComponentId) {
    let mut params = K::DoubleActingCylinder.default_params();
    if let Params::DoubleActingCylinder { stroke_mm, .. } = &mut params {
        *stroke_mm = 100.0;
    }
    let cylinder = c.add(params, g(0, -22));
    let valve = valve43(c, tee, center);
    if let Some(ctl) = c.component_mut(valve).and_then(|v| v.params.controls_mut()) {
        *ctl = Controls {
            left: side(Command::Solenoid, true),
            right: side(Command::Solenoid, true),
        };
    }
    c.connect(p(valve, "B"), p(cylinder, "rod"), vec![g(22, -29)])
        .expect("côté tige");
    (cylinder, valve)
}

/// Électrohydraulique 2 : va-et-vient continu. S2 lance le cycle (K1 se
/// maintient), S1 l'arrête. K2 garde le sens : B2 (tige sortie) l'appelle,
/// B1 (tige rentrée) le relâche ; K2 au repos alimente Y1, au travail Y2.
/// À l'arrêt, le centre tandem immobilise la tige où elle est et met la
/// pompe à la bâche.
pub fn electrohydraulique2() -> Circuit {
    let mut c = Circuit::new("Électrohydraulique 2");
    c.workspace = Workspace::ElectroHydraulic;
    let tee = power_unit(&mut c, K::FixedPump.default_params());
    let (cylinder, valve) = solenoid_axis(&mut c, tee, ValveCenter::Tandem);
    c.connect(p(valve, "A"), p(cylinder, "cap"), vec![g(18, -15)])
        .expect("côté fond");
    let ladder = Ladder::new(&mut c, 46, -40);
    // K1 : marche.
    let stop = button(&mut c, g(56, -24), false);
    let start = button(&mut c, g(56, -14), true);
    let k1 = c.add(Params::RelayCoil, g(56, -4));
    ladder.column(&mut c, 56, &[stop, start], k1);
    let hold = contact(&mut c, g(62, -14), k1, true);
    wires(
        &mut c,
        vec![
            (p(stop, "2"), p(hold, "1"), vec![g(56, -19), g(62, -19)]),
            (p(hold, "2"), p(k1, "A1"), vec![g(62, -9), g(56, -9)]),
        ],
    );
    // K2 : sens.
    let k2 = c.add(Params::RelayCoil, g(74, -4));
    let run = contact(&mut c, g(74, -34), k1, true);
    let b1 = limit(&mut c, g(74, -24), cylinder, false, false);
    let b2 = limit(&mut c, g(74, -14), cylinder, true, true);
    ladder.column(&mut c, 74, &[run, b1, b2], k2);
    let hold = contact(&mut c, g(80, -14), k2, true);
    wires(
        &mut c,
        vec![
            (p(b1, "2"), p(hold, "1"), vec![g(74, -19), g(80, -19)]),
            (p(hold, "2"), p(k2, "A1"), vec![g(80, -9), g(74, -9)]),
        ],
    );
    // Y1 : sortie ; Y2 : rentrée.
    let [y1, y2] = two_coils(&mut c, valve, 92, 102);
    for (x, y, normally_open) in [(92, y1, false), (102, y2, true)] {
        let run = contact(&mut c, g(x, -24), k1, true);
        let way = contact(&mut c, g(x, -14), k2, normally_open);
        ladder.column(&mut c, x, &[run, way], y);
    }
    c
}

/// Électrohydraulique 3 : presse. S2 fait avancer l'outil (K1 se
/// maintient) ; il rencontre la pièce à 60 mm, la pression monte, et à
/// 80 bar le pressostat B1 appelle K2 : K1 retombe, l'outil recule jusqu'à
/// B2. L'effort sur la pièce est donc réglé par la pression, pas par la
/// position. S1 arrête l'avance.
pub fn electrohydraulique3() -> Circuit {
    let mut c = Circuit::new("Électrohydraulique 3");
    c.workspace = Workspace::ElectroHydraulic;
    let tee = power_unit(&mut c, K::FixedPump.default_params());
    let (cylinder, valve) = solenoid_axis(&mut c, tee, ValveCenter::Tandem);
    let law = LoadLaw::Stop {
        position_mm: 60.0,
        stiffness_n_mm: 20_000.0,
    };
    let part = Params::Load {
        cylinder: Some(cylinder),
        law,
    };
    c.add(part, g(0, -34));
    c.place_loads();
    let tee_cap = c.add(Params::Tee, g(18, -12));
    let ladder = Ladder::new(&mut c, 98, -40);
    // K2 : recul, appelé par la pression, relâché tige rentrée.
    let b1 = c.add(
        Params::PressureSwitch {
            set_pressure_bar: 80.0,
            normally_open: true,
        },
        g(46, -24),
    );
    for (a, b, way) in [
        (p(valve, "A"), p(tee_cap, "1"), vec![]),
        (p(tee_cap, "2"), p(cylinder, "cap"), vec![g(18, -15)]),
        (p(tee_cap, "3"), p(b1, "p"), vec![g(36, -12), g(36, -24)]),
    ] {
        c.connect(a, b, way).expect("électrohydraulique 3");
    }
    let k1 = c.add(Params::RelayCoil, g(64, -4));
    let k2 = c.add(Params::RelayCoil, g(46, -4));
    let b2 = limit(&mut c, g(46, -14), cylinder, false, false);
    ladder.column(&mut c, 46, &[b1, b2], k2);
    let hold = contact(&mut c, g(52, -24), k2, true);
    ladder.plus(&mut c, p(hold, "1"), 52);
    wires(&mut c, vec![(p(hold, "2"), p(b2, "1"), vec![g(52, -19), g(46, -19)])]);
    // K1 : avance.
    let stop = button(&mut c, g(64, -34), false);
    let start = button(&mut c, g(64, -24), true);
    let not_back = contact(&mut c, g(64, -14), k2, false);
    ladder.column(&mut c, 64, &[stop, start, not_back], k1);
    let hold = contact(&mut c, g(70, -24), k1, true);
    wires(
        &mut c,
        vec![
            (p(stop, "2"), p(hold, "1"), vec![g(64, -29), g(70, -29)]),
            (p(hold, "2"), p(not_back, "1"), vec![g(70, -19), g(64, -19)]),
        ],
    );
    let [y1, y2] = two_coils(&mut c, valve, 80, 90);
    for (x, relay, y) in [(80, k1, y1), (90, k2, y2)] {
        let on = contact(&mut c, g(x, -14), relay, true);
        ladder.column(&mut c, x, &[on], y);
    }
    c
}

/// Électrohydraulique 4 : le 4/3 à centre fermé retient la charge, mais la
/// pompe débiterait au limiteur à 100 bar entre deux mouvements. Le 2/2
/// ouvert au repos la met à la bâche ; sa bobine Y3 le ferme dès que K1
/// (S1, sortie) ou K2 (S2, rentrée) est appelé. Chaque relais ouvre la
/// branche de l'autre : Y1 et Y2 ne sont jamais alimentées ensemble.
pub fn electrohydraulique4() -> Circuit {
    let mut c = Circuit::new("Électrohydraulique 4");
    c.workspace = Workspace::ElectroHydraulic;
    let tee = power_unit(&mut c, K::FixedPump.default_params());
    let relief_line = c.connections.len() - 2;
    let tee_unload = c
        .insert_tee(relief_line, g(30, 10), vec![], vec![])
        .expect("piquage sur la conduite du limiteur");
    let (cylinder, valve) = solenoid_axis(&mut c, tee, ValveCenter::Closed);
    let unload = c.add(
        Params::Valve22 {
            normally_open: true,
            actuated: false,
            controls: Controls {
                left: side(Command::Solenoid, false),
                right: side(Command::None, true),
            },
        },
        g(55, 16),
    );
    if let Some(v) = c.component_mut(unload) {
        v.rotation = Rotation::R180;
    }
    let tank = c.add(Params::Tank, g(52, 26));
    for (a, b, way) in [
        (p(valve, "A"), p(cylinder, "cap"), vec![g(18, -15)]),
        (p(tee_unload, "3"), p(unload, "P"), vec![g(52, 10)]),
        (p(unload, "A"), p(tank, "port"), vec![]),
    ] {
        c.connect(a, b, way).expect("électrohydraulique 4");
    }
    let ladder = Ladder::new(&mut c, 46, -30);
    let k1 = c.add(Params::RelayCoil, g(56, -4));
    let k2 = c.add(Params::RelayCoil, g(66, -4));
    for (x, relay, other) in [(56, k1, k2), (66, k2, k1)] {
        let push = button(&mut c, g(x, -24), true);
        let interlock = contact(&mut c, g(x, -14), other, false);
        ladder.column(&mut c, x, &[push, interlock], relay);
    }
    let [y1, y2] = two_coils(&mut c, valve, 76, 86);
    for (x, relay, y) in [(76, k1, y1), (86, k2, y2)] {
        let on = contact(&mut c, g(x, -14), relay, true);
        ladder.column(&mut c, x, &[on], y);
    }
    let y3 = coil(&mut c, g(96, -4), unload);
    let out = contact(&mut c, g(96, -14), k1, true);
    ladder.column(&mut c, 96, &[out], y3);
    let back = contact(&mut c, g(102, -14), k2, true);
    ladder.plus(&mut c, p(back, "1"), 102);
    wires(&mut c, vec![(p(back, "2"), p(y3, "A1"), vec![g(102, -9), g(96, -9)])]);
    c
}

/// Électrohydraulique 5 : serrage minuté. S2 fait avancer le mors (K1 se
/// maintient) ; il serre la pièce à 60 mm, la pression monte, et à 80 bar le
/// pressostat B1 alimente le relais temporisé KT1. L'effort est tenu 3 s, au
/// tarage du limiteur ; puis le contact de KT1 appelle K2 : K1 retombe, le
/// mors recule jusqu'à B2. S1 (arrêt) pendant le serrage coupe K1 et KT1 : le
/// mors reste où il est, et la durée repart de zéro à la reprise.
pub fn electrohydraulique5() -> Circuit {
    let mut c = Circuit::new("Électrohydraulique 5");
    c.workspace = Workspace::ElectroHydraulic;
    let tee = power_unit(&mut c, K::FixedPump.default_params());
    let (cylinder, valve) = solenoid_axis(&mut c, tee, ValveCenter::Tandem);
    let part = Params::Load {
        cylinder: Some(cylinder),
        law: LoadLaw::Stop {
            position_mm: 60.0,
            stiffness_n_mm: 20_000.0,
        },
    };
    c.add(part, g(0, -34));
    c.place_loads();
    let tee_cap = c.add(Params::Tee, g(18, -12));
    // KT1 : serrage atteint.
    let b1 = c.add(
        Params::PressureSwitch {
            set_pressure_bar: 80.0,
            normally_open: true,
        },
        g(46, -24),
    );
    for (a, b, way) in [
        (p(valve, "A"), p(tee_cap, "1"), vec![]),
        (p(tee_cap, "2"), p(cylinder, "cap"), vec![g(18, -15)]),
        (p(tee_cap, "3"), p(b1, "p"), vec![g(36, -12), g(36, -24)]),
    ] {
        c.connect(a, b, way).expect("électrohydraulique 5");
    }
    let ladder = Ladder::new(&mut c, 118, -40);
    let timer = c.add(
        Params::TimerCoil {
            mode: TimerMode::OnDelay,
            delay_s: 3.0,
        },
        g(46, -4),
    );
    let k1 = c.add(Params::RelayCoil, g(84, -4));
    let advancing = contact(&mut c, g(46, -14), k1, true);
    ladder.column(&mut c, 46, &[b1, advancing], timer);
    // K2 : recul, appelé par KT1, relâché tige rentrée.
    let k2 = c.add(Params::RelayCoil, g(66, -4));
    let elapsed = contact(&mut c, g(66, -24), timer, true);
    let b2 = limit(&mut c, g(66, -14), cylinder, false, false);
    ladder.column(&mut c, 66, &[elapsed, b2], k2);
    let hold = contact(&mut c, g(72, -24), k2, true);
    ladder.plus(&mut c, p(hold, "1"), 72);
    wires(&mut c, vec![(p(hold, "2"), p(b2, "1"), vec![g(72, -19), g(66, -19)])]);
    // K1 : avance et serrage.
    let stop = button(&mut c, g(84, -34), false);
    let start = button(&mut c, g(84, -24), true);
    let not_back = contact(&mut c, g(84, -14), k2, false);
    ladder.column(&mut c, 84, &[stop, start, not_back], k1);
    let hold = contact(&mut c, g(90, -24), k1, true);
    wires(
        &mut c,
        vec![
            (p(stop, "2"), p(hold, "1"), vec![g(84, -29), g(90, -29)]),
            (p(hold, "2"), p(not_back, "1"), vec![g(90, -19), g(84, -19)]),
        ],
    );
    let [y1, y2] = two_coils(&mut c, valve, 100, 110);
    for (x, relay, y) in [(100, k1, y1), (110, k2, y2)] {
        let on = contact(&mut c, g(x, -14), relay, true);
        ladder.column(&mut c, x, &[on], y);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn montage1_is_complete() {
        let c = montage1();
        assert_eq!(c.components.len(), 10);
        assert_eq!(c.connections.len(), 10);
        assert!(c.issues().is_empty(), "{:?}", c.issues());
    }

    #[test]
    fn every_example_is_complete() {
        for e in Example::ALL {
            let c = e.build();
            assert!(c.issues().is_empty(), "{e:?} : {:?}", c.issues());
            assert!(e.label().contains(' '));
        }
        let c = pneumatique3();
        assert_eq!(c.components.iter().filter(|x| x.params.cam().is_some()).count(), 2);
    }

    /// Un exemple s'ouvre dans l'espace que dit son nom, et cet espace propose
    /// tous ses composants.
    #[test]
    fn every_example_has_its_workspace() {
        for e in Example::ALL {
            let c = e.build();
            let first = e.label().split_whitespace().next().unwrap();
            assert_eq!(c.workspace.label(), first, "{e:?}");
            let electrical = c
                .components
                .iter()
                .any(|x| x.kind().family() == crate::catalog::Family::Electrical);
            assert_eq!(c.workspace.is_electrical(), electrical, "{e:?}");
            assert!(c.components.iter().all(|x| x.kind().in_workspace(c.workspace)), "{e:?}");
        }
    }

    #[test]
    fn pneumatique1_is_complete() {
        let c = pneumatique1();
        assert_eq!(c.components.len(), 6);
        // Échappements 3 et 5 laissés libres : ouverts à l'atmosphère.
        assert!(c.issues().is_empty(), "{:?}", c.issues());
        // Pas d'air dans l'huile, même par un raccord en T.
        let mut both = c.clone();
        let tank = both.add(K::Tank.default_params(), g(60, 0));
        let valve = both.components.iter().find(|x| x.kind() == K::PneuValve52).unwrap().id;
        assert!(both.connect(p(valve, "3"), p(tank, "port"), vec![]).is_err());
        let index = both.connections.len() - 1;
        let tee = both.insert_tee(index, g(23, 5), vec![], vec![]).unwrap();
        assert!(both.connect(p(tee, "3"), p(tank, "port"), vec![]).is_err());
        let silencer = both.add(K::Silencer.default_params(), g(60, 10));
        assert!(both.connect(p(tee, "3"), p(silencer, "port"), vec![]).is_ok());
    }
}
