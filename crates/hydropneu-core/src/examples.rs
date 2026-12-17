//! Circuits d'exemple : les montages du TP1, et les premiers montages
//! pneumatiques (docs/CADRAGE.md §3.4).

use crate::catalog::{Cam, ComponentKind as K, ControlPreset, Params, ValveCenter, ValvePosition, Workspace};
use crate::circuit::{Circuit, ComponentId, GridPos, PortRef, Rotation};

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
}

impl Example {
    pub const ALL: [Example; 11] = [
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
