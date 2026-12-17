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

/// Distributeurs 3/2 à bouton-poussoir d'un montage, de gauche à droite.
fn push_buttons(c: &Circuit) -> Vec<ComponentId> {
    let mut v: Vec<&crate::circuit::Component> = c
        .components
        .iter()
        .filter(|x| x.kind() == K::PneuValve32 && x.params.cam().is_none())
        .collect();
    v.sort_by_key(|x| x.pos.x);
    v.into_iter().map(|x| x.id).collect()
}

/// Avance de `seconds` en recopiant les distributeurs automatiques dans le
/// montage, comme l'application ; rend les positions de tige relevées.
fn run(sim: &mut Simulation, c: &mut Circuit, cylinder: ComponentId, seconds: f64) -> Vec<f64> {
    let mut x = Vec::new();
    for _ in 0..(seconds * 1000.0).round() as usize {
        sim.advance(c, 0.001).unwrap();
        for (id, cell) in sim.valve_cells().collect::<Vec<_>>() {
            if let Some(v) = c.component_mut(id) {
                v.params.set_cell(cell);
            }
        }
        x.push(sim.rod(cylinder).unwrap().position_mm);
    }
    x
}

#[test]
fn two_hand_control_needs_both_buttons() {
    let mut c = crate::examples::pneumatique2();
    let cylinder = find(&c, K::PneuDoubleActingCylinder);
    let [left, right] = push_buttons(&c)[..] else {
        panic!("deux boutons")
    };
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, cylinder, 0.3);
    set_actuated(&mut c, left, true);
    let x = run(&mut sim, &mut c, cylinder, 1.0);
    assert!(x.last().unwrap() < &0.5, "un seul bouton : la tige reste rentrée");
    set_actuated(&mut c, right, true);
    let x = run(&mut sim, &mut c, cylinder, 1.0);
    assert!(x.last().unwrap() > &99.5, "deux boutons : la tige sort");
    set_actuated(&mut c, left, false);
    let x = run(&mut sim, &mut c, cylinder, 1.0);
    assert!(x.last().unwrap() < &0.5, "un bouton lâché : la tige rentre");
}

#[test]
fn semi_automatic_back_and_forth() {
    let mut c = crate::examples::pneumatique3();
    let cylinder = find(&c, K::PneuDoubleActingCylinder);
    let start = push_buttons(&c)[0];
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, cylinder, 0.3);
    // Une impulsion sur m : un aller-retour, puis la tige reste rentrée.
    set_actuated(&mut c, start, true);
    run(&mut sim, &mut c, cylinder, 0.1);
    set_actuated(&mut c, start, false);
    let x = run(&mut sim, &mut c, cylinder, 2.0);
    let top = x.iter().cloned().fold(0.0, f64::max);
    assert!(top > 99.5, "la tige va en fin de course ({top} mm)");
    assert!(x.last().unwrap() < &0.5, "puis revient et s'arrête");
    // Bouton maintenu : le cycle recommence tant qu'on appuie.
    set_actuated(&mut c, start, true);
    let x = run(&mut sim, &mut c, cylinder, 3.0);
    let outs = x.windows(2).filter(|w| w[0] < 99.0 && w[1] >= 99.0).count();
    assert!(outs >= 3, "{outs} sorties en 3 s");
}

#[test]
fn a_throttle_restricts_both_ways() {
    // Étrangleur de 1 mm² entre la source à 7 bar et un silencieux : débit
    // sonique C · p₁ = 0,2 L/(s·bar) × 8,01 bar = 96,2 L/min normaux, quel
    // que soit le sens de montage.
    for reversed in [false, true] {
        let mut c = Circuit::new("étrangleur");
        c.workspace = crate::catalog::Workspace::Pneumatic;
        let source = c.add(Params::AirSource { pressure_bar: 7.0 }, g(0, 0));
        let throttle = c.add(K::PneuThrottle.default_params(), g(0, -10));
        let silencer = c.add(Params::Silencer, g(0, -20));
        let (up, down) = if reversed { ("out", "in") } else { ("in", "out") };
        c.connect(p(source, "out"), p(throttle, up), vec![]).unwrap();
        c.connect(p(throttle, down), p(silencer, "port"), vec![]).unwrap();
        assert!(c.issues().is_empty(), "{:?}", c.issues());
        let mut sim = Simulation::new(&c);
        sim.advance(&c, 0.2).unwrap();
        let q = sim.flow_lpm(&c, &p(throttle, up)).unwrap().abs();
        assert!(
            within(q, crate::calc::sonic_flow_nlpm(1.0, 7.0), 2.0),
            "{reversed} : {q} L/min"
        );
    }
}

/// Source à `bar` → `first` ; rend la source.
fn supply(c: &mut Circuit, bar: f64, to: PortRef) -> ComponentId {
    let source = c.add(Params::AirSource { pressure_bar: bar }, g(0, 20));
    c.connect(p(source, "out"), to, vec![]).unwrap();
    source
}

#[test]
fn an_air_tank_adds_its_volume() {
    // Même pente sonique que pour 1 L de conduite, avec un réservoir de 1 L
    // derrière un T : dp/dt = r T C ρ0 p_amont / V.
    let mut c = Circuit::new("réservoir");
    c.workspace = crate::catalog::Workspace::Pneumatic;
    let restrictor = c.add(K::PneuFlowRestrictor.default_params(), g(0, -10));
    supply(&mut c, 7.0, p(restrictor, "in"));
    let tee = c.add(Params::Tee, g(0, -20));
    let gauge = c.add(Params::PressureGauge, g(5, -20));
    let tank = c.add(Params::AirTank { volume_l: 1.0 }, g(-5, -20));
    for (a, b) in [
        (p(restrictor, "out"), p(tee, "1")),
        (p(tee, "2"), p(gauge, "port")),
        (p(tee, "3"), p(tank, "port")),
    ] {
        c.connect(a, b, vec![]).unwrap();
    }
    assert!(c.issues().is_empty(), "{:?}", c.issues());
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 0.2).unwrap();
    let start = sim.pressure_bar(&c, &p(gauge, "port")).unwrap();
    sim.advance(&c, 0.5).unwrap();
    let got = sim.pressure_bar(&c, &p(gauge, "port")).unwrap() - start;
    let volume = 1.0e-3 + 5.0e-6;
    let expected = R_AIR * T * restriction_conductance(1.0) * RHO_ANR * (7.0e5 + P_ATM) / volume * 0.5 / 1.0e5;
    assert!(within(got, expected, 2.0), "{got} bar au lieu de {expected}");
}

#[test]
fn a_closed_centre_holds_the_rod_mid_stroke() {
    // 5/3 à centre fermé : la tige sort tant qu'on tient la case de gauche,
    // puis s'arrête et ne bouge plus au centre.
    let mut c = Circuit::new("5/3");
    c.workspace = crate::catalog::Workspace::Pneumatic;
    let cylinder = c.add(K::PneuDoubleActingCylinder.default_params(), g(0, -24));
    let valve = c.add(K::PneuValve53.default_params(), g(0, 0));
    let rod_restrictor = c.add(K::PneuFlowRestrictor.default_params(), g(10, -12));
    supply(&mut c, 6.0, p(valve, "1"));
    for (a, b) in [
        (p(valve, "4"), p(cylinder, "cap")),
        (p(cylinder, "rod"), p(rod_restrictor, "in")),
        (p(rod_restrictor, "out"), p(valve, "2")),
    ] {
        c.connect(a, b, vec![]).unwrap();
    }
    assert!(c.issues().is_empty(), "{:?}", c.issues());
    let mut sim = Simulation::new(&c);
    // Tige rentrée et chambre côté tige en pression (case de droite), comme
    // au banc : sinon rien ne freine la sortie.
    c.component_mut(valve).unwrap().params.set_cell(2);
    sim.advance(&c, 0.5).unwrap();
    assert!(sim.rod(cylinder).unwrap().position_mm < 0.5);
    c.component_mut(valve).unwrap().params.set_cell(0);
    sim.advance(&c, 0.15).unwrap();
    c.component_mut(valve).unwrap().params.set_cell(1);
    sim.advance(&c, 0.3).unwrap();
    let x = sim.rod(cylinder).unwrap().position_mm;
    assert!(x > 10.0 && x < 90.0, "{x} mm");
    sim.advance(&c, 1.0).unwrap();
    let later = sim.rod(cylinder).unwrap().position_mm;
    assert!((later - x).abs() < 1.0, "{x} → {later} mm");
    // Centre à l'échappement : plus rien ne retient la tige, qui ne repart
    // pas (pas de pression) ; les deux chambres se vident.
    if let Some(Params::PneuValve53 { center, .. }) = c.component_mut(valve).map(|v| &mut v.params) {
        *center = crate::catalog::PneuCenter::Exhaust;
    }
    sim.advance(&c, 1.0).unwrap();
    let cap = sim.pressure_bar(&c, &p(cylinder, "cap")).unwrap();
    assert!(cap < 0.1, "{cap} bar");
}

#[test]
fn a_quick_exhaust_vents_at_the_cylinder() {
    // Source → 3/2 à bouton → 1 de la soupape ; 2 → réservoir de 0,5 L.
    // Bouton relâché : le réservoir se vide par l'orifice 3 de la soupape,
    // pas en repassant par le distributeur.
    let mut c = Circuit::new("échappement rapide");
    c.workspace = crate::catalog::Workspace::Pneumatic;
    let valve = c.add(K::PneuValve32.default_params(), g(0, 0));
    supply(&mut c, 6.0, p(valve, "1"));
    let quick = c.add(Params::QuickExhaust, g(0, -10));
    let tank = c.add(Params::AirTank { volume_l: 0.5 }, g(0, -20));
    c.connect(p(valve, "2"), p(quick, "1"), vec![]).unwrap();
    c.connect(p(quick, "2"), p(tank, "port"), vec![]).unwrap();
    assert!(c.issues().is_empty(), "{:?}", c.issues());
    let mut sim = Simulation::new(&c);
    set_actuated(&mut c, valve, true);
    sim.advance(&c, 1.0).unwrap();
    let full = sim.pressure_bar(&c, &p(tank, "port")).unwrap();
    assert!(within(full, 6.0, 2.0), "{full} bar");
    set_actuated(&mut c, valve, false);
    sim.advance(&c, 0.02).unwrap();
    let out_3 = sim.flow_lpm(&c, &p(quick, "3")).unwrap().abs();
    let back_1 = sim.flow_lpm(&c, &p(quick, "1")).unwrap().abs();
    assert!(
        out_3 > 10.0 * back_1.max(1.0),
        "par 3 : {out_3}, par 1 : {back_1} L/min"
    );
    sim.advance(&c, 0.5).unwrap();
    assert!(sim.pressure_bar(&c, &p(tank, "port")).unwrap() < 0.2);
}

#[test]
fn a_venturi_holds_the_part() {
    // Générateur de vide sous 6 bar, ventouse Ø 40 : vide de -0,88 bar,
    // effort de maintien 0,88 bar × 12,57 cm² = 110,6 N.
    let mut c = Circuit::new("vide");
    c.workspace = crate::catalog::Workspace::Pneumatic;
    let venturi = c.add(Params::VacuumGenerator, g(0, 0));
    supply(&mut c, 6.0, p(venturi, "1"));
    let cup = c.add(K::SuctionCup.default_params(), g(0, -10));
    c.connect(p(venturi, "2"), p(cup, "port"), vec![]).unwrap();
    assert!(c.issues().is_empty(), "{:?}", c.issues());
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 1.0).unwrap();
    let vacuum = sim.pressure_bar(&c, &p(cup, "port")).unwrap();
    assert!(within(vacuum, -0.88, 2.0), "{vacuum} bar");
    let force = -vacuum * 1.0e5 * std::f64::consts::PI * 0.02 * 0.02;
    assert!(within(force, 110.6, 2.0), "{force} N");
}

/// Vérins double effet d'un montage, de gauche à droite.
fn cylinders(c: &Circuit) -> Vec<ComponentId> {
    let mut v: Vec<&crate::circuit::Component> = c
        .components
        .iter()
        .filter(|x| x.kind() == K::PneuDoubleActingCylinder)
        .collect();
    v.sort_by_key(|x| x.pos.x);
    v.into_iter().map(|x| x.id).collect()
}

/// Mouvements achevés pendant `seconds`, dans l'ordre : « A+ » quand la tige
/// du premier vérin arrive en fin de course, « A− » quand elle revient…,
/// avec l'instant d'arrivée (s, depuis l'appel).
fn movements(sim: &mut Simulation, c: &mut Circuit, seconds: f64) -> Vec<(String, f64)> {
    let ids = cylinders(c);
    let mut last: Vec<f64> = ids.iter().map(|id| sim.rod(*id).unwrap().position_mm).collect();
    let mut out = Vec::new();
    for step in 0..(seconds * 1000.0).round() as usize {
        sim.advance(c, 0.001).unwrap();
        for (id, cell) in sim.valve_cells().collect::<Vec<_>>() {
            if let Some(v) = c.component_mut(id) {
                v.params.set_cell(cell);
            }
        }
        for (k, id) in ids.iter().enumerate() {
            let x = sim.rod(*id).unwrap().position_mm;
            let name = ["A", "B"][k];
            let t = (step + 1) as f64 / 1000.0;
            if last[k] < 99.0 && x >= 99.0 {
                out.push((format!("{name}+"), t));
            }
            if last[k] > 1.0 && x <= 1.0 {
                out.push((format!("{name}−"), t));
            }
            last[k] = x;
        }
    }
    out
}

fn names(m: &[(String, f64)]) -> Vec<&str> {
    m.iter().map(|(n, _)| n.as_str()).collect()
}

#[test]
fn sequence_a_plus_b_plus_a_minus_b_minus() {
    let mut c = crate::examples::pneumatique5();
    let start = push_buttons(&c)[0];
    let mut sim = Simulation::new(&c);
    assert!(movements(&mut sim, &mut c, 0.5).is_empty(), "rien ne bouge sans départ");
    set_actuated(&mut c, start, true);
    let m = movements(&mut sim, &mut c, 0.1);
    set_actuated(&mut c, start, false);
    let mut m = [m, movements(&mut sim, &mut c, 3.0)].concat();
    assert_eq!(names(&m), ["A+", "B+", "A−", "B−"], "{m:?}");
    // Un seul cycle par impulsion.
    m = movements(&mut sim, &mut c, 1.0);
    assert!(m.is_empty(), "{m:?}");
}

#[test]
fn one_way_rollers_clear_the_blocking_signals() {
    let mut c = crate::examples::pneumatique6();
    let start = push_buttons(&c)[0];
    let mut sim = Simulation::new(&c);
    assert!(movements(&mut sim, &mut c, 0.5).is_empty());
    set_actuated(&mut c, start, true);
    let m = movements(&mut sim, &mut c, 0.1);
    set_actuated(&mut c, start, false);
    let m = [m, movements(&mut sim, &mut c, 3.0)].concat();
    assert_eq!(names(&m), ["A+", "B+", "B−", "A−"], "{m:?}");
    // Avec des galets ordinaires, b0 (tige B rentrée) pilote A− dès le
    // départ et bloque A+ : rien ne bouge.
    let mut c = crate::examples::pneumatique6();
    for x in &mut c.components {
        if let Some(Some(cam)) = x.params.cam_mut() {
            cam.one_way = false;
        }
    }
    let start = push_buttons(&c)[0];
    let mut sim = Simulation::new(&c);
    movements(&mut sim, &mut c, 0.5);
    set_actuated(&mut c, start, true);
    let m = movements(&mut sim, &mut c, 0.1);
    set_actuated(&mut c, start, false);
    let m = [m, movements(&mut sim, &mut c, 3.0)].concat();
    assert!(m.is_empty(), "{m:?}");
}

#[test]
fn continuous_cycle_waits_at_the_end_of_stroke() {
    // Sélecteur sur marche : cycles A+ A− successifs, avec un arrêt en fin
    // de course fixé par le réservoir de 0,1 L rempli à travers 0,2 mm² :
    // 2 bar atteints en V Δp / (r T C ρ0 p_amont) ≈ 0,7 s.
    let mut c = crate::examples::pneumatique4();
    let run = push_buttons(&c)[0];
    let mut sim = Simulation::new(&c);
    assert!(movements(&mut sim, &mut c, 0.5).is_empty(), "à l'arrêt");
    set_actuated(&mut c, run, true);
    let m = movements(&mut sim, &mut c, 6.0);
    let n = names(&m);
    assert!(
        n.len() >= 4 && n.chunks(2).all(|w| w[0] == "A+" && w.get(1).is_none_or(|x| *x == "A−")),
        "{m:?}"
    );
    let volume = 0.1e-3 + 2.0 * 5.0e-6;
    let wait = volume * 2.0e5 / (R_AIR * T * restriction_conductance(0.2) * RHO_ANR * (6.0e5 + P_ATM));
    // Départ du retour = fin de la temporisation : la tige met ~0,35 s à rentrer.
    let (out_at, back_at) = (m[0].1, m[1].1);
    let pause = back_at - out_at;
    assert!(
        pause > wait && pause < wait + 0.8,
        "{pause} s pour {wait} s de temporisation"
    );
    // Sélecteur sur arrêt : le cycle en cours se termine, puis plus rien.
    set_actuated(&mut c, run, false);
    let m = movements(&mut sim, &mut c, 3.0);
    let m2 = movements(&mut sim, &mut c, 2.0);
    assert!(m.len() <= 2 && m2.is_empty(), "{m:?} puis {m2:?}");
}
