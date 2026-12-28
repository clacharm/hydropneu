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
    // Chaîne de puissance, à la main : 1150 W hydrauliques (100 bar, 6,9 L/min),
    // / (0,92 · 0,97) = 1289 W sur l'arbre, / 0,877 = 1469 W électriques.
    let motor = find(&c, K::ElectricMotor);
    assert_eq!(sim.shaft_speed_rpm(motor), Some(1500.0));
    let shaft = sim.shaft_power_w(&c, motor).unwrap();
    assert!(within(shaft, 1289.0, 3.0), "{shaft} W sur l'arbre");
    assert_eq!(sim.shaft_power_w(&c, pump), Some(shaft));
    let electrical = sim.electrical_power_w(&c, motor).unwrap();
    assert!(within(electrical, 1469.0, 3.0), "{electrical} W absorbés");
    assert_eq!(sim.electrical_power_w(&c, pump), None);
}

/// Avance pas à pas (1 ms) en recopiant les distributeurs automatiques dans
/// le montage, comme l'application.
fn run_auto(sim: &mut Simulation, c: &mut Circuit, seconds: f64) {
    for _ in 0..(seconds * 1000.0).round() as usize {
        sim.advance(c, 0.001).unwrap();
        for (id, cell) in sim.valve_cells().collect::<Vec<_>>() {
            if let Some(v) = c.component_mut(id) {
                v.params.set_cell(cell);
            }
        }
    }
}

fn set_cell(c: &mut Circuit, id: ComponentId, cell: usize) {
    c.component_mut(id).unwrap().params.set_cell(cell);
}

#[test]
fn a_compensated_pump_stops_delivering_at_its_setting() {
    let mut c = crate::examples::hydraulique3();
    let pump = find(&c, K::VariablePump);
    let relief = find(&c, K::ReliefValve);
    let gauge = find(&c, K::PressureGauge);
    let shutoff = find(&c, K::ShutoffValve);
    if let Some(Params::ShutoffValve { opening_pct, .. }) = c.component_mut(shutoff).map(|x| &mut x.params) {
        *opening_pct = 0.0;
    }
    // Centre fermé : la pompe tient 80 bar sans rien envoyer au limiteur.
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 1.0).unwrap();
    let p = sim.pressure_bar(&c, &PortRef::new(pump, "out")).unwrap();
    assert!((78.0..=80.5).contains(&p), "{p} bar");
    let q_relief = sim.flow_lpm(&c, &PortRef::new(relief, "in")).unwrap();
    let q_pump = -sim.flow_lpm(&c, &PortRef::new(pump, "out")).unwrap();
    assert!(
        q_relief.abs() < 0.05 && q_pump.abs() < 0.05,
        "limiteur {q_relief}, pompe {q_pump} L/min"
    );
    // Robinet fermé : le manomètre ne voit rien ; ouvert, il lit 80 bar.
    assert!(sim.pressure_bar(&c, &PortRef::new(gauge, "port")).unwrap().abs() < 0.5);
    if let Some(Params::ShutoffValve { opening_pct, .. }) = c.component_mut(shutoff).map(|x| &mut x.params) {
        *opening_pct = 100.0;
    }
    sim.advance(&c, 0.2).unwrap();
    let read = sim.pressure_bar(&c, &PortRef::new(gauge, "port")).unwrap();
    assert!(within(read, p, 1.0), "manomètre {read} bar");
    // Sortie de tige : tout le débit, puis la moitié à 50 % de cylindrée.
    let cyl = find(&c, K::DoubleActingCylinder);
    set_valve(&mut c, ValvePosition::Left);
    sim.advance(&c, 1.0).unwrap();
    let full = calc::rod_speed_cm_s(6.9, calc::disc_area_cm2(100.0)) * 10.0;
    let v = sim.rod(cyl).unwrap().velocity_mm_s;
    assert!(within(v, full, 2.0), "{v} mm/s au lieu de {full}");
    if let Some(Params::VariablePump { setting_pct, .. }) = c.component_mut(pump).map(|x| &mut x.params) {
        *setting_pct = 50.0;
    }
    sim.advance(&c, 1.0).unwrap();
    let v = sim.rod(cyl).unwrap().velocity_mm_s;
    assert!(within(v, full / 2.0, 2.0), "{v} mm/s au lieu de {}", full / 2.0);
}

#[test]
fn a_counterbalance_valve_holds_back_the_driving_load() {
    let descent = |set_bar: f64| {
        let mut c = crate::examples::hydraulique2();
        let balance = find(&c, K::CounterbalanceValve);
        if let Some(Params::CounterbalanceValve { set_pressure_bar, .. }) =
            c.component_mut(balance).map(|x| &mut x.params)
        {
            *set_pressure_bar = set_bar;
        }
        let cyl = find(&c, K::DoubleActingCylinder);
        set_valve(&mut c, ValvePosition::Left);
        let mut sim = Simulation::new(&c);
        sim.advance(&c, 4.0).unwrap();
        let up = sim.rod(cyl).unwrap();
        set_valve(&mut c, ValvePosition::Right);
        sim.advance(&c, 0.3).unwrap();
        let rod_bar = sim.pressure_bar(&c, &PortRef::new(cyl, "rod")).unwrap();
        (up, sim.rod(cyl).unwrap().velocity_mm_s, rod_bar)
    };
    // Montée au débit de la pompe, par le clapet.
    let (up, v, rod_bar) = descent(35.0);
    let rise = calc::rod_speed_cm_s(6.9, calc::disc_area_cm2(100.0)) * 10.0;
    assert!(within(up.velocity_mm_s, rise, 3.0), "montée {} mm/s", up.velocity_mm_s);
    // Descente retenue : au débit de la pompe côté tige, sans cavitation.
    let expected = calc::rod_speed_cm_s(6.9, calc::annulus_area_cm2(100.0, 40.0)) * 10.0;
    assert!(within(-v, expected, 5.0), "descente {v} mm/s au lieu de {expected}");
    assert!(rod_bar > 1.0, "chambre côté tige à {rod_bar} bar");
    // Valve ouverte par la charge seule : la charge tombe et la chambre
    // côté tige se vide (cavitation).
    let (_, v_free, rod_free) = descent(1.0);
    assert!(-v_free > 1.5 * expected, "chute {v_free} mm/s");
    assert!(rod_free < -0.5, "chambre côté tige à {rod_free} bar");
}

#[test]
fn a_flow_divider_keeps_two_unequal_loads_together() {
    let positions = |split: f64| {
        let mut c = crate::examples::hydraulique4();
        let divider = find(&c, K::FlowDivider);
        if let Some(Params::FlowDivider { split_pct }) = c.component_mut(divider).map(|x| &mut x.params) {
            *split_pct = split;
        }
        let mut cyls: Vec<_> = c
            .components
            .iter()
            .filter(|x| x.kind() == K::DoubleActingCylinder)
            .map(|x| (x.pos.x, x.id))
            .collect();
        cyls.sort();
        set_valve(&mut c, ValvePosition::Left);
        let mut sim = Simulation::new(&c);
        sim.advance(&c, 3.0).unwrap();
        let out = [cyls[0].1, cyls[1].1].map(|id| sim.rod(id).unwrap().position_mm);
        set_valve(&mut c, ValvePosition::Right);
        sim.advance(&c, 1.0).unwrap();
        let back = [cyls[0].1, cyls[1].1].map(|id| sim.rod(id).unwrap().position_mm);
        (out, back)
    };
    let ([light, heavy], [light_back, heavy_back]) = positions(50.0);
    let expected = calc::rod_speed_cm_s(6.9 / 2.0, calc::disc_area_cm2(50.0)) * 10.0 * 3.0;
    assert!(
        within(light, expected, 4.0) && within(heavy, expected, 4.0),
        "{light} et {heavy} mm, attendu {expected}"
    );
    // Fuites internes des engrenages : quelques % d'écart sous 60 bar de
    // différence de charge, comme un diviseur réel.
    assert!((light - heavy).abs() < 0.04 * expected, "{light} et {heavy} mm");
    assert!(light_back < light - 20.0 && heavy_back < heavy - 20.0);
    assert!(
        (light_back - heavy_back).abs() < 0.06 * expected,
        "{light_back} et {heavy_back} mm"
    );
    // 70 % vers A : les courses suivent le partage.
    let ([a, b], _) = positions(70.0);
    assert!(within(a / b, 70.0 / 30.0, 5.0), "{a} / {b}");
}

#[test]
fn a_pilot_operated_valve_turns_the_rotary_actuator() {
    let mut c = crate::examples::hydraulique5();
    let rotary = find(&c, K::RotaryActuator);
    let valves: Vec<(ComponentId, bool)> = c
        .components
        .iter()
        .filter(|x| x.kind() == K::Valve43)
        .map(|x| (x.id, x.params.is_automatic()))
        .collect();
    let main = valves.iter().find(|v| v.1).unwrap().0;
    let pilot = valves.iter().find(|v| !v.1).unwrap().0;
    let mut sim = Simulation::new(&c);
    run_auto(&mut sim, &mut c, 0.3);
    assert_eq!(c.component(main).unwrap().params.active_cell(), Some(1));
    // Bouton de gauche : pression sur X, le distributeur passe à gauche.
    set_cell(&mut c, pilot, 0);
    run_auto(&mut sim, &mut c, 0.2);
    assert_eq!(c.component(main).unwrap().params.active_cell(), Some(0));
    let (angle, w) = sim.rotation(rotary).unwrap();
    // 6,9 L/min dans 100 cm³/tr : 414 °/s ; couple résistant de 20 N·m
    // sous 12,6 bar.
    let expected = 6.9e3 / 60.0 / 100.0 * 360.0;
    assert!(within(w, expected, 3.0), "{w} °/s au lieu de {expected}");
    assert!(angle > 20.0 && angle < 120.0, "{angle} °");
    let p_a = sim.pressure_bar(&c, &PortRef::new(rotary, "A")).unwrap();
    let p_b = sim.pressure_bar(&c, &PortRef::new(rotary, "B")).unwrap();
    let dp = calc::motor_torque_nm(100.0, 1.0);
    assert!(within((p_a - p_b) * dp, 20.0, 10.0), "{p_a} − {p_b} bar");
    run_auto(&mut sim, &mut c, 0.6);
    assert!(within(sim.rotation(rotary).unwrap().0, 180.0, 0.5));
    // Relâché : pilotages au réservoir, recentrage, l'angle reste.
    set_cell(&mut c, pilot, 1);
    run_auto(&mut sim, &mut c, 0.3);
    assert_eq!(c.component(main).unwrap().params.active_cell(), Some(1));
    // Bouton de droite : retour à 0°.
    set_cell(&mut c, pilot, 2);
    run_auto(&mut sim, &mut c, 0.8);
    assert_eq!(c.component(main).unwrap().params.active_cell(), Some(2));
    assert!(sim.rotation(rotary).unwrap().0 < 1.0);
}

fn with_load(law: crate::LoadLaw) -> (Circuit, ComponentId, ComponentId) {
    let mut c = montage1();
    let cylinder = find(&c, K::DoubleActingCylinder);
    let load = c.add(
        Params::Load {
            cylinder: Some(cylinder),
            law,
        },
        crate::circuit::GridPos::new(0, 0),
    );
    set_valve(&mut c, ValvePosition::Left);
    (c, cylinder, load)
}

/// Pression côté fond et sortie (mm) après `t` secondes.
fn pushed(c: &Circuit, cylinder: ComponentId, t: f64) -> (f64, f64) {
    let mut sim = Simulation::new(c);
    sim.advance(c, t).unwrap();
    let p = sim.pressure_bar(c, &PortRef::new(cylinder, "cap")).unwrap();
    (p, sim.rod(cylinder).unwrap().position_mm)
}

/// Un bloc « masse » vaut la masse réglée dans le vérin.
#[test]
fn a_mass_block_equals_the_cylinder_mass() {
    let (a, cylinder, load) = with_load(crate::LoadLaw::Mass { mass_kg: 2000.0 });
    let mut b = montage1();
    set_load(&mut b, 2000.0);
    set_valve(&mut b, ValvePosition::Left);
    let ((pa, xa), (pb, xb)) = (pushed(&a, cylinder, 2.0), pushed(&b, cylinder, 2.0));
    assert!((pa - pb).abs() < 1e-6 && (xa - xb).abs() < 1e-6, "{pa} {pb} {xa} {xb}");
    let mut sim = Simulation::new(&a);
    sim.advance(&a, 0.1).unwrap();
    assert!(within(
        sim.load_force_n(&a, load).unwrap(),
        2000.0 * crate::units::GRAVITY,
        0.01
    ));
}

/// Effort constant et ressort : la pression monte de F / A (A = 78,54 cm²).
#[test]
fn forces_raise_the_pressure() {
    let (free, cylinder, _) = with_load(crate::LoadLaw::Constant { force_n: 0.0 });
    let (p0, _) = pushed(&free, cylinder, 2.0);
    let (c, _, _) = with_load(crate::LoadLaw::Constant { force_n: 20_000.0 });
    let (p, _) = pushed(&c, cylinder, 2.0);
    let area = calc::disc_area_cm2(100.0);
    assert!(within(p - p0, 20_000.0 / (area * 10.0), 2.0), "{p} - {p0}");
    let (c, _, load) = with_load(crate::LoadLaw::Spring {
        force_n: 5_000.0,
        stiffness_n_mm: 500.0,
    });
    let (p, x) = pushed(&c, cylinder, 2.0);
    let force = 5_000.0 + 500.0 * x;
    assert!(within(p - p0, force / (area * 10.0), 3.0), "{p} - {p0} à {x} mm");
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 2.0).unwrap();
    assert!(within(sim.load_force_n(&c, load).unwrap(), force, 0.1));
}

/// Pièce à serrer : la tige s'y arrête, sous l'effort du tarage.
#[test]
fn a_clamped_part_stops_the_rod() {
    let (c, cylinder, load) = with_load(crate::LoadLaw::Stop {
        position_mm: 20.0,
        stiffness_n_mm: 50_000.0,
    });
    let (p, x) = pushed(&c, cylinder, 4.0);
    assert!((100.0..103.0).contains(&p), "{p} bar");
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 4.0).unwrap();
    let clamp = sim.load_force_n(&c, load).unwrap();
    let thrust = calc::thrust_n(p, calc::disc_area_cm2(100.0));
    assert!(within(clamp, thrust, 5.0), "serrage {clamp} N, poussée {thrust} N");
    assert!(within(x, 20.0 + clamp / 50_000.0, 0.5), "{x} mm");
}

/// Marche plus haute que la poussée : la tige s'y arrête, et le calcul
/// continue.
#[test]
fn a_step_in_the_curve_stops_the_rod() {
    let (c, cylinder, load) = with_load(crate::LoadLaw::Curve {
        points: vec![[0.0, 0.0], [20.0, 0.0], [20.0, 200_000.0]],
    });
    let (p, x) = pushed(&c, cylinder, 4.0);
    assert!(
        (100.0..103.0).contains(&p) && (20.0..20.1).contains(&x),
        "{p} bar, {x} mm"
    );
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 4.0).unwrap();
    let force = sim.load_force_n(&c, load).unwrap();
    let thrust = calc::thrust_n(p, calc::disc_area_cm2(100.0));
    assert!(within(force, thrust, 5.0), "{force} N, poussée {thrust} N");
}

/// Un ressort ou un effort, même énorme, ne tire jamais la pression sous le
/// vide absolu : l'huile cavite vers -1 bar (relatif).
#[test]
fn a_strong_spring_never_pulls_below_vacuum() {
    let mut worst = (0.0_f64, String::new());
    for (example, kind) in [
        (crate::examples::Example::Montage1, K::DoubleActingCylinder),
        (crate::examples::Example::Pneumatique1, K::PneuDoubleActingCylinder),
    ] {
        for (force_n, stiffness_n_mm) in [
            (0.0, 50.0),
            (0.0, 500.0),
            (0.0, 10_000.0),
            (50_000.0, 500.0),
            (-50_000.0, 500.0),
            (-500_000.0, 0.0),
        ] {
            for cells in [[0, 1, 2], [0, 2, 1], [1, 1, 1]] {
                let mut c = example.build();
                let cylinder = find(&c, kind);
                let law = crate::LoadLaw::Spring {
                    force_n,
                    stiffness_n_mm,
                };
                c.add(
                    Params::Load {
                        cylinder: Some(cylinder),
                        law,
                    },
                    crate::circuit::GridPos::new(0, 0),
                );
                let valves: Vec<_> = c
                    .components
                    .iter()
                    .filter(|x| x.params.active_cell().is_some())
                    .map(|x| x.id)
                    .collect();
                let mut sim = Simulation::new(&c);
                for cell in cells {
                    for v in &valves {
                        set_cell(&mut c, *v, cell);
                    }
                    for _ in 0..100 {
                        sim.advance(&c, 0.01).unwrap();
                        for port in ["cap", "rod"] {
                            let p = sim.pressure_bar(&c, &PortRef::new(cylinder, port)).unwrap();
                            if p < worst.0 {
                                worst = (p, format!("{kind:?} {port} F0 {force_n} k {stiffness_n_mm} {cells:?}"));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!((-1.0..-0.9).contains(&worst.0), "{:.3} bar : {}", worst.0, worst.1);
}

/// Conduite entre deux composants.
fn pipe(c: &Circuit, from: ComponentId, to: ComponentId) -> usize {
    let ends = (from, to);
    c.connections
        .iter()
        .position(|x| (x.a.component, x.b.component) == ends || (x.b.component, x.a.component) == ends)
        .unwrap()
}

/// Le débit se lit tout le long du chemin de l'huile, même dans une conduite
/// tracée depuis le T : vers le distributeur ouvert, ou vers le limiteur
/// quand le distributeur est bloqué.
#[test]
fn the_flow_is_read_on_each_side_of_a_tee() {
    let mut c = montage1();
    let [pump, tee, relief, valve] = [K::FixedPump, K::Tee, K::ReliefValve, K::Valve43].map(|k| find(&c, k));
    for (position, to_valve, to_relief) in [(ValvePosition::Left, 6.9, 0.0), (ValvePosition::Center, 0.0, 6.9)] {
        set_valve(&mut c, position);
        let mut sim = Simulation::new(&c);
        sim.advance(&c, 1.0).unwrap();
        for (from, to, expected) in [(pump, tee, 6.9), (tee, valve, to_valve), (tee, relief, to_relief)] {
            let k = pipe(&c, from, to);
            let sign = if c.connections[k].a.component == from {
                1.0
            } else {
                -1.0
            };
            let q = sign * sim.pipe_flow_lpm(&c, k).unwrap();
            assert!((q - expected).abs() < 0.05, "{position:?} : {q} au lieu de {expected}");
        }
    }
}

/// Entre deux T, le débit vient du bilan des autres conduites ; deux T reliés
/// par deux conduites ne le fixent pas.
#[test]
fn the_flow_between_two_tees_comes_from_the_balance() {
    let mut c = montage1();
    let (first, valve) = (find(&c, K::Tee), find(&c, K::Valve43));
    set_valve(&mut c, ValvePosition::Left);
    let k = pipe(&c, first, valve);
    let second = c.insert_tee(k, crate::GridPos::new(18, 6), vec![], vec![]).unwrap();
    let flow = |c: &Circuit| {
        let mut sim = Simulation::new(c);
        sim.advance(c, 1.0).unwrap();
        let k = pipe(c, first, second);
        let sign = if c.connections[k].a.component == first {
            1.0
        } else {
            -1.0
        };
        sim.pipe_flow_lpm(c, k).map(|q| sign * q)
    };
    let q = flow(&c).unwrap();
    assert!((q - 6.9).abs() < 0.05, "{q}");

    let relief = pipe(&c, first, find(&c, K::ReliefValve));
    c.connections.remove(relief);
    c.connect(PortRef::new(first, "3"), PortRef::new(second, "3"), vec![])
        .unwrap();
    assert_eq!(flow(&c), None);
}

/// Dans chaque exemple, toute conduite de fluide a un débit.
#[test]
fn every_pipe_of_the_examples_has_a_flow() {
    use crate::examples as ex;
    let all: [fn() -> Circuit; 19] = [
        ex::montage1,
        ex::hydraulique2,
        ex::hydraulique3,
        ex::hydraulique4,
        ex::hydraulique5,
        ex::pneumatique1,
        ex::pneumatique2,
        ex::pneumatique3,
        ex::pneumatique4,
        ex::pneumatique5,
        ex::pneumatique6,
        ex::electropneumatique1,
        ex::electropneumatique2,
        ex::electropneumatique3,
        ex::electropneumatique4,
        ex::electrohydraulique1,
        ex::electrohydraulique2,
        ex::electrohydraulique3,
        ex::electrohydraulique4,
    ];
    for example in all {
        let c = example();
        let name = &c.name;
        let mut sim = Simulation::new(&c);
        sim.advance(&c, 0.2).unwrap();
        for (k, conn) in c.connections.iter().enumerate() {
            let kind = c.component(conn.a.component).unwrap().kind();
            if kind.port(&conn.a.port).unwrap().domain.is_fluid() {
                let q = sim.pipe_flow_lpm(&c, k);
                assert!(q.is_some_and(f64::is_finite), "{name}, conduite {k} : {q:?}");
            }
        }
    }
}
