//! Validation du moteur sur le montage 1 du TP (docs/CADRAGE.md §1 et §3.5).

use super::*;
use crate::calc;
use crate::catalog::{ComponentKind as K, ValvePosition};
use crate::examples::montage1;

fn find(c: &Circuit, kind: K) -> ComponentId {
    c.components.iter().find(|x| x.kind() == kind).unwrap().id
}

fn set_valve(c: &mut Circuit, position: ValvePosition) {
    let id = find(c, K::Valve43);
    if let Some(Params::Valve43 { position: p, .. }) = c.component_mut(id).map(|x| &mut x.params) {
        *p = position;
    }
}

fn set_load(c: &mut Circuit, kg: f64) {
    let id = find(c, K::DoubleActingCylinder);
    if let Some(Params::DoubleActingCylinder { load_mass_kg, .. }) = c.component_mut(id).map(|x| &mut x.params) {
        *load_mass_kg = kg;
    }
}

fn within(value: f64, expected: f64, pct: f64) -> bool {
    (value - expected).abs() <= expected.abs() * pct / 100.0
}

#[test]
fn pump_delivers_its_flow_into_the_relief_valve_when_centred() {
    let c = montage1();
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 1.0).unwrap();
    let pump = find(&c, K::FixedPump);
    let q = -sim.flow_lpm(&c, &PortRef::new(pump, "out")).unwrap();
    assert!(within(q, 6.9, 0.5), "débit pompe {q}");
    let relief = find(&c, K::ReliefValve);
    let q_relief = sim.flow_lpm(&c, &PortRef::new(relief, "in")).unwrap();
    assert!(within(q_relief, 6.9, 1.0), "débit au limiteur {q_relief}");
    let p = sim.pressure_bar(&c, &PortRef::new(pump, "out")).unwrap();
    assert!((100.0..=102.0).contains(&p), "pression de tarage {p}");
}

#[test]
fn rod_extends_and_retracts_at_the_computed_speeds() {
    let mut c = montage1();
    let cyl = find(&c, K::DoubleActingCylinder);
    set_valve(&mut c, ValvePosition::Left);
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 3.0).unwrap();
    let out = sim.rod(cyl).unwrap();
    let expected = calc::rod_speed_cm_s(6.9, calc::disc_area_cm2(100.0)) * 10.0;
    assert!(
        within(out.velocity_mm_s, expected, 2.0),
        "sortie {} mm/s, attendu {expected}",
        out.velocity_mm_s
    );
    assert!(
        within(out.position_mm, expected * 3.0, 3.0),
        "position {}",
        out.position_mm
    );

    set_valve(&mut c, ValvePosition::Right);
    sim.advance(&c, 1.0).unwrap();
    let back = sim.rod(cyl).unwrap();
    let expected = calc::rod_speed_cm_s(6.9, calc::annulus_area_cm2(100.0, 40.0)) * 10.0;
    assert!(
        within(-back.velocity_mm_s, expected, 2.0),
        "rentrée {} mm/s, attendu {expected}",
        back.velocity_mm_s
    );
}

#[test]
fn lifting_5000_kg_needs_the_computed_pressure() {
    let mut c = montage1();
    set_load(&mut c, 5000.0);
    set_valve(&mut c, ValvePosition::Left);
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 3.0).unwrap();
    let cyl = find(&c, K::DoubleActingCylinder);
    let p = sim.pressure_bar(&c, &PortRef::new(cyl, "cap")).unwrap();
    let expected = calc::pressure_to_lift_bar(5000.0, calc::disc_area_cm2(100.0));
    assert!(within(p, expected, 2.0), "pression {p} bar, attendu {expected}");
    assert!(sim.rod(cyl).unwrap().velocity_mm_s > 10.0);
}

#[test]
fn at_the_end_of_stroke_the_pump_flow_goes_to_the_relief_valve() {
    let mut c = montage1();
    set_valve(&mut c, ValvePosition::Left);
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 40.0).unwrap();
    let cyl = find(&c, K::DoubleActingCylinder);
    let rod = sim.rod(cyl).unwrap();
    assert!(rod.extension > 0.999 && rod.velocity_mm_s.abs() < 0.1, "{rod:?}");
    let p = sim.pressure_bar(&c, &PortRef::new(cyl, "cap")).unwrap();
    assert!((99.0..=102.0).contains(&p), "pression en butée {p}");
}

#[test]
fn load_stays_put_with_a_closed_centre() {
    let mut c = montage1();
    set_load(&mut c, 5000.0);
    set_valve(&mut c, ValvePosition::Left);
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 2.0).unwrap();
    set_valve(&mut c, ValvePosition::Center);
    sim.advance(&c, 0.5).unwrap();
    let cyl = find(&c, K::DoubleActingCylinder);
    let before = sim.rod(cyl).unwrap().position_mm;
    sim.advance(&c, 2.0).unwrap();
    let after = sim.rod(cyl).unwrap();
    assert!(
        (after.position_mm - before).abs() < 0.5,
        "la charge descend : {before} → {}",
        after.position_mm
    );
}

#[test]
fn editing_the_circuit_requires_a_restart() {
    let mut c = montage1();
    let mut sim = Simulation::new(&c);
    c.add(K::Filter.default_params(), crate::circuit::GridPos::new(0, 0));
    assert_eq!(sim.advance(&c, 0.1), Err(SimError::TopologyChanged));
}

/// Insère un composant en ligne (entrée côté `from`) à la place d'une conduite.
fn splice(c: &mut Circuit, from: PortRef, to: PortRef, params: Params) -> ComponentId {
    c.connections
        .retain(|k| !((k.a == from && k.b == to) || (k.a == to && k.b == from)));
    let id = c.add(params, crate::circuit::GridPos::new(0, 0));
    c.connect(from, PortRef::new(id, "in"), Vec::new()).unwrap();
    c.connect(PortRef::new(id, "out"), to, Vec::new()).unwrap();
    id
}

/// Vitesse de sortie établie (mm/s) avec un composant en admission.
fn meter_in_speed(params: Params, load_kg: f64) -> f64 {
    let mut c = montage1();
    let (valve, cyl) = (find(&c, K::Valve43), find(&c, K::DoubleActingCylinder));
    splice(&mut c, PortRef::new(valve, "A"), PortRef::new(cyl, "cap"), params);
    set_load(&mut c, load_kg);
    set_valve(&mut c, ValvePosition::Left);
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 4.0).unwrap();
    sim.rod(cyl).unwrap().velocity_mm_s
}

#[test]
fn flow_regulator_keeps_the_speed_whatever_the_load() {
    let reg = Params::FlowRegulator { section_mm2: 1.06 };
    let (free, loaded) = (meter_in_speed(reg.clone(), 0.0), meter_in_speed(reg, 4000.0));
    let laws = Laws::default();
    let q_set = laws.orifice(1.06e-6, laws.regulator_dp);
    let expected = q_set / piston_area(100.0) * 1.0e3;
    assert!(within(free, expected, 5.0), "vitesse {free} mm/s, attendu {expected}");
    assert!(within(loaded, free, 5.0), "à vide {free}, chargé {loaded}");
}

#[test]
fn a_plain_restrictor_slows_down_under_load() {
    let thr = Params::FlowRestrictor { section_mm2: 0.5 };
    let (free, loaded) = (meter_in_speed(thr.clone(), 0.0), meter_in_speed(thr, 4000.0));
    assert!(loaded < 0.8 * free, "à vide {free}, chargé {loaded}");
}

/// Charge motrice de 4000 kg : vitesse de sortie (mm/s) et pression mini côté fond.
fn driving_load_run(meter_out: bool) -> (f64, f64) {
    let mut c = montage1();
    let (valve, cyl) = (find(&c, K::Valve43), find(&c, K::DoubleActingCylinder));
    let restrictor = Params::FlowRestrictor { section_mm2: 0.5 };
    if meter_out {
        splice(&mut c, PortRef::new(cyl, "rod"), PortRef::new(valve, "B"), restrictor);
    } else {
        splice(&mut c, PortRef::new(valve, "A"), PortRef::new(cyl, "cap"), restrictor);
    }
    if let Some(Params::DoubleActingCylinder {
        load_mass_kg,
        driving_load,
        ..
    }) = c.component_mut(cyl).map(|x| &mut x.params)
    {
        *load_mass_kg = 4000.0;
        *driving_load = true;
    }
    set_valve(&mut c, ValvePosition::Left);
    let mut sim = Simulation::new(&c);
    // Après le démarrage (la charge prend un à-coup avant que la pression
    // ne monte), en régime établi.
    sim.advance(&c, 1.0).unwrap();
    let mut p_min = f64::MAX;
    for _ in 0..10 {
        sim.advance(&c, 0.1).unwrap();
        p_min = p_min.min(sim.pressure_bar(&c, &PortRef::new(cyl, "cap")).unwrap());
    }
    (sim.rod(cyl).unwrap().velocity_mm_s, p_min)
}

#[test]
fn driving_load_runs_away_with_meter_in_and_is_held_with_meter_out() {
    let (v_in, p_in) = driving_load_run(false);
    let (v_out, p_out) = driving_load_run(true);
    eprintln!("admission : {v_in:.1} mm/s, {p_in:.2} bar ; échappement : {v_out:.1} mm/s, {p_out:.2} bar");
    // Admission : la charge entraîne la tige, la chambre côté fond cavite.
    assert!((-1.0..-0.5).contains(&p_in), "cavitation en admission : {p_in} bar");
    // Échappement : la contre-pression retient la charge.
    assert!(v_out < v_in / 2.0, "admission {v_in} mm/s, échappement {v_out} mm/s");
    assert!(p_out > -0.5, "cavitation en échappement : {p_out} bar");
}

#[test]
fn calculation_settings_take_effect() {
    // Plus de surpression pour ouvrir le limiteur : pression plus haute au
    // même débit, et le réglage s'applique pendant la simulation.
    let mut c = montage1();
    let pump = find(&c, K::FixedPump);
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 1.0).unwrap();
    let p_default = sim.pressure_bar(&c, &PortRef::new(pump, "out")).unwrap();
    c.settings.pressure_override_bar = 30.0;
    sim.advance(&c, 1.0).unwrap();
    let p_soft = sim.pressure_bar(&c, &PortRef::new(pump, "out")).unwrap();
    assert!(p_soft > p_default + 1.0, "{p_default} → {p_soft}");
}

#[test]
fn instruments_read_without_disturbing_the_circuit() {
    // Débitmètre entre la pompe et le distributeur, manomètre sur la chambre
    // côté fond : mêmes vitesses qu'avant, et ils lisent le débit et la pression.
    let mut c = montage1();
    let (pump, cyl) = (find(&c, K::FixedPump), find(&c, K::DoubleActingCylinder));
    let k = c
        .connections
        .iter()
        .position(|k| k.a == PortRef::new(pump, "out") || k.b == PortRef::new(pump, "out"))
        .unwrap();
    let other = if c.connections[k].a.component == pump {
        c.connections[k].b.clone()
    } else {
        c.connections[k].a.clone()
    };
    let meter = splice(&mut c, PortRef::new(pump, "out"), other, Params::FlowMeter);
    set_load(&mut c, 5000.0);
    set_valve(&mut c, ValvePosition::Left);
    let rod_side = c
        .connections
        .iter()
        .position(|k| k.a == PortRef::new(cyl, "cap") || k.b == PortRef::new(cyl, "cap"))
        .unwrap();
    let tee = c
        .insert_tee(rod_side, crate::circuit::GridPos::new(0, 0), Vec::new(), Vec::new())
        .unwrap();
    let gauge = c.add(Params::PressureGauge, crate::circuit::GridPos::new(0, 0));
    c.connect(PortRef::new(tee, "3"), PortRef::new(gauge, "port"), Vec::new())
        .unwrap();
    assert!(c.issues().is_empty(), "{:?}", c.issues());
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 3.0).unwrap();
    let q = sim.flow_lpm(&c, &PortRef::new(meter, "in")).unwrap();
    assert!(within(q, 6.9, 1.0), "débitmètre {q}");
    let p = sim.pressure_bar(&c, &PortRef::new(gauge, "port")).unwrap();
    let expected = calc::pressure_to_lift_bar(5000.0, calc::disc_area_cm2(100.0));
    assert!(within(p, expected, 2.0), "manomètre {p}");
    let v = sim.rod(cyl).unwrap().velocity_mm_s;
    assert!(within(
        v,
        calc::rod_speed_cm_s(6.9, calc::disc_area_cm2(100.0)) * 10.0,
        2.0
    ));
}

#[test]
fn wattmeter_and_tachometer() {
    // Wattmètre en sortie de pompe, vérin en butée : tout le débit passe au
    // limiteur taré à 100 bar, P = 100 bar × 6,9 L/min ≈ 1150 W (§1 : la
    // puissance au tarage, 1250 W pour 7,5 L/min).
    let mut c = montage1();
    let pump = find(&c, K::FixedPump);
    let valve = find(&c, K::Valve43);
    let k = c
        .connections
        .iter()
        .position(|k| k.a == PortRef::new(pump, "out") || k.b == PortRef::new(pump, "out"))
        .unwrap();
    let other = if c.connections[k].a.component == pump {
        c.connections[k].b.clone()
    } else {
        c.connections[k].a.clone()
    };
    let meter = splice(&mut c, PortRef::new(pump, "out"), other, Params::Wattmeter);
    let tacho = c.add(
        Params::Tachometer { shaft: Some(pump) },
        crate::circuit::GridPos::new(0, 0),
    );
    assert!(c.issues().is_empty(), "{:?}", c.issues());
    let _ = valve;
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 1.0).unwrap();
    let p = sim.pressure_bar(&c, &PortRef::new(meter, "in")).unwrap();
    let q = sim.flow_lpm(&c, &PortRef::new(meter, "in")).unwrap();
    let w = sim.power_w(&c, meter).unwrap();
    assert!(within(w, calc::hydraulic_power_w(p, q), 0.01), "{w} W");
    assert!(
        within(w, calc::hydraulic_power_w(100.0, 6.9), 3.0),
        "{w} W sous {p} bar, {q} L/min"
    );
    assert!(within(sim.shaft_speed_rpm(pump).unwrap(), 1500.0, 0.01));
    assert_eq!(sim.shaft_speed_rpm(tacho), None);
}
