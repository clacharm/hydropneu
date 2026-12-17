//! Validation du calcul pneumatique (docs/CADRAGE.md §3.4) : chaque essai
//! est comparé au calcul à la main, à ±2 %.

use super::laws::{conductance, restriction_conductance, P_ATM, RHO_ANR, R_AIR};
use super::*;
use crate::catalog::ComponentKind as K;
use crate::circuit::GridPos;
use crate::examples::pneumatique1;

fn find(c: &Circuit, kind: K) -> ComponentId {
    c.components.iter().find(|x| x.kind() == kind).unwrap().id
}

fn within(value: f64, expected: f64, pct: f64) -> bool {
    (value - expected).abs() <= expected.abs() * pct / 100.0
}

fn g(x: i32, y: i32) -> GridPos {
    GridPos::new(x, y)
}

fn p(c: ComponentId, port: &str) -> PortRef {
    PortRef::new(c, port)
}

fn set_actuated(c: &mut Circuit, id: ComponentId, on: bool) {
    if let Some(x) = c.component_mut(id) {
        x.params.set_cell(if on { 0 } else { 1 });
    }
}

const T: f64 = 293.15;

#[test]
fn a_volume_fills_at_the_sonic_rate() {
    // Source 7 bar → étranglement de 1 mm² → manomètre sur 1 L.
    let mut c = Circuit::new("remplissage");
    c.settings.air.pipe_volume_cm3 = 1000.0;
    let source = c.add(K::AirSource.default_params(), g(0, 0));
    let restrictor = c.add(K::PneuFlowRestrictor.default_params(), g(0, -10));
    let gauge = c.add(K::PressureGauge.default_params(), g(0, -20));
    c.connect(p(source, "out"), p(restrictor, "in"), vec![]).unwrap();
    c.connect(p(restrictor, "out"), p(gauge, "port"), vec![]).unwrap();
    assert!(c.issues().is_empty(), "{:?}", c.issues());
    let mut sim = Simulation::new(&c);
    // L'amont (1 L lui aussi) se remplit en une centaine de ms ; ensuite
    // l'écoulement reste sonique tant que p_aval < b · p_amont : pente
    // constante dp/dt = r T C ρ0 p_amont / V.
    sim.advance(&c, 0.5).unwrap();
    let start = sim.pressure_bar(&c, &p(gauge, "port")).unwrap();
    sim.advance(&c, 0.5).unwrap();
    let got = sim.pressure_bar(&c, &p(gauge, "port")).unwrap() - start;
    let slope = R_AIR * T * restriction_conductance(1.0) * RHO_ANR * (7.0e5 + P_ATM) / 1.0e-3;
    let expected = slope * 0.5 / 1.0e5;
    assert!(within(got, expected, 2.0), "{got} bar au lieu de {expected}");
    // Le débit se lit en L/min normaux.
    let q = sim.flow_lpm(&c, &p(gauge, "port")).unwrap_or(0.0);
    assert_eq!(q, 0.0, "un manomètre ne consomme pas d'air");
    let q = sim.flow_lpm(&c, &p(restrictor, "in")).unwrap();
    let expected_q = restriction_conductance(1.0) * (7.0e5 + P_ATM) * 60_000.0;
    assert!(within(q, expected_q, 2.0), "{q} L/min au lieu de {expected_q}");
}

/// Vitesse de sortie de tige du montage pneumatique 1 et pression au fond en
/// fin de course.
fn extend(c: &Circuit) -> (f64, f64, f64) {
    let mut c = c.clone();
    let valve = find(&c, K::PneuValve52);
    let cylinder = find(&c, K::PneuDoubleActingCylinder);
    let mut sim = Simulation::new(&c);
    // Mise en pression, tige rentrée.
    sim.advance(&c, 0.5).unwrap();
    assert!(sim.rod(cylinder).unwrap().position_mm < 0.5);
    set_actuated(&mut c, valve, true);
    let mut speed = None;
    for _ in 0..3000 {
        sim.advance(&c, 0.001).unwrap();
        let rod = sim.rod(cylinder).unwrap();
        if speed.is_none() && rod.position_mm >= 50.0 {
            speed = Some(rod.velocity_mm_s);
        }
    }
    let rod = sim.rod(cylinder).unwrap();
    let cap = sim.pressure_bar(&c, &p(cylinder, "cap")).unwrap();
    (speed.expect("la tige sort"), rod.position_mm, cap)
}

#[test]
fn meter_out_sets_the_speed_whatever_the_pressure() {
    let c = pneumatique1();
    let (speed, position, cap) = extend(&c);
    // Échappement étranglé et sonique : débit massique C ρ0 p, masse volumique
    // p / (r T), d'où v = C ρ0 r T / A_annulaire, sans la pression.
    let annulus = std::f64::consts::PI / 4.0 * (32.0e-3_f64.powi(2) - 12.0e-3_f64.powi(2));
    let expected = restriction_conductance(1.0) * RHO_ANR * R_AIR * T / annulus * 1.0e3;
    assert!(within(speed, expected, 2.0), "{speed} mm/s au lieu de {expected}");
    // En fin de course, la chambre côté fond monte à la pression du FRL.
    assert!(within(position, 100.0, 0.5), "{position}");
    assert!(within(cap, 6.0, 2.0), "{cap} bar au fond");

    // Même vitesse avec un réseau à 5 bar (FRL à 4 bar) : la pression ne la règle pas.
    let mut low = pneumatique1();
    for x in &mut low.components {
        match &mut x.params {
            Params::AirSource { pressure_bar } => *pressure_bar = 5.0,
            Params::AirServiceUnit { set_pressure_bar } => *set_pressure_bar = 4.0,
            _ => {}
        }
    }
    let (slow, _, cap) = extend(&low);
    assert!(within(slow, expected, 2.0), "{slow} mm/s sous 4 bar");
    assert!(within(cap, 4.0, 2.0), "{cap} bar au fond");
}

#[test]
fn a_wide_open_restrictor_lets_the_cylinder_go_faster() {
    let mut c = pneumatique1();
    let slow = extend(&c).0;
    for x in &mut c.components {
        if let Params::PneuFlowRestrictor { section_mm2 } = &mut x.params {
            *section_mm2 = 4.0;
        }
    }
    let fast = extend(&c).0;
    assert!(fast > 2.0 * slow, "{fast} mm/s contre {slow}");
}

#[test]
fn thrust_of_a_cylinder_at_rest() {
    // Vérin vertical tige en haut chargé de 30 kg : à l'équilibre au milieu de
    // sa course ? Non : il sort si p A > m g. Avec 4 bar et Ø 32, 321 N > 294 N.
    let mut c = pneumatique1();
    let cylinder = find(&c, K::PneuDoubleActingCylinder);
    for x in &mut c.components {
        match &mut x.params {
            Params::AirServiceUnit { set_pressure_bar } => *set_pressure_bar = 4.0,
            Params::PneuDoubleActingCylinder { load_mass_kg, .. } => *load_mass_kg = 30.0,
            _ => {}
        }
    }
    let (_, position, _) = extend(&c);
    assert!(position > 99.0, "{position}");
    // 3,5 bar : 281 N < 294 N, la charge ne monte pas.
    for x in &mut c.components {
        if let Params::AirServiceUnit { set_pressure_bar } = &mut x.params {
            *set_pressure_bar = 3.5;
        }
    }
    let valve = find(&c, K::PneuValve52);
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 0.5).unwrap();
    set_actuated(&mut c, valve, true);
    sim.advance(&c, 2.0).unwrap();
    assert!(sim.rod(cylinder).unwrap().position_mm < 1.0);
}

/// Deux distributeurs 3/2 à bouton-poussoir alimentent les entrées d'une
/// cellule ; un manomètre lit la sortie.
fn logic(cell: K, a: bool, b: bool) -> f64 {
    let mut c = Circuit::new("cellule");
    let logic = c.add(cell.default_params(), g(0, 0));
    let gauge = c.add(K::PressureGauge.default_params(), g(0, -6));
    c.connect(p(logic, "out"), p(gauge, "port"), vec![]).unwrap();
    let mut valves = Vec::new();
    for (input, x) in [("a", -15), ("b", 15)] {
        let source = c.add(K::AirSource.default_params(), g(x, 20));
        let valve = c.add(K::PneuValve32.default_params(), g(x, 10));
        c.connect(p(source, "out"), p(valve, "1"), vec![]).unwrap();
        c.connect(p(valve, "2"), p(logic, input), vec![]).unwrap();
        valves.push(valve);
    }
    assert!(c.issues().is_empty(), "{:?}", c.issues());
    set_actuated(&mut c, valves[0], a);
    set_actuated(&mut c, valves[1], b);
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 0.5).unwrap();
    sim.pressure_bar(&c, &p(gauge, "port")).unwrap()
}

#[test]
fn or_and_cells() {
    let on = |v: f64| within(v, 7.0, 2.0);
    let off = |v: f64| v.abs() < 0.1;
    for (a, b) in [(false, false), (true, false), (false, true), (true, true)] {
        let or = logic(K::ShuttleValve, a, b);
        let and = logic(K::TwoPressureValve, a, b);
        assert!(if a || b { on(or) } else { off(or) }, "OU {a} {b} : {or} bar");
        assert!(if a && b { on(and) } else { off(and) }, "ET {a} {b} : {and} bar");
    }
}

#[test]
fn a_service_unit_holds_its_pressure() {
    let c = pneumatique1();
    let frl = find(&c, K::AirServiceUnit);
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 0.5).unwrap();
    let out = sim.pressure_bar(&c, &p(frl, "out")).unwrap();
    assert!(within(out, 6.0, 1.0), "{out} bar");
    let _ = conductance(1.0);
}
