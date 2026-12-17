//! Validation de la partie commande électrique (docs/CADRAGE.md §7, 8 d).

use super::*;
use crate::catalog::ComponentKind as K;
use crate::examples;

fn all(c: &Circuit, kind: K) -> Vec<ComponentId> {
    let mut v: Vec<_> = c
        .components
        .iter()
        .filter(|x| x.kind() == kind)
        .map(|x| (x.pos.y, x.pos.x, x.id))
        .collect();
    v.sort_by_key(|(y, x, _)| (*y, *x));
    v.into_iter().map(|(_, _, id)| id).collect()
}

fn one(c: &Circuit, kind: K) -> ComponentId {
    all(c, kind)[0]
}

/// Bouton `id` appuyé ou relâché.
fn press(c: &mut Circuit, id: ComponentId, down: bool) {
    c.component_mut(id).unwrap().params.set_cell(if down { 0 } else { 1 });
}

/// Avance par pas de 1 ms en recopiant les distributeurs manœuvrés.
fn run(sim: &mut Simulation, c: &mut Circuit, seconds: f64) {
    for _ in 0..(seconds * 1000.0).round() as usize {
        sim.advance(c, 0.001).unwrap();
        for (id, cell) in sim.valve_cells().collect::<Vec<_>>() {
            if let Some(v) = c.component_mut(id) {
                v.params.set_cell(cell);
            }
        }
    }
}

fn rod_mm(sim: &Simulation, c: &Circuit) -> f64 {
    let cyl = c
        .components
        .iter()
        .find(|x| matches!(x.kind(), K::PneuDoubleActingCylinder | K::DoubleActingCylinder))
        .unwrap()
        .id;
    sim.rod(cyl).unwrap().position_mm
}

#[test]
fn a_button_drives_the_solenoid_directly() {
    let mut c = examples::electropneumatique1();
    let s1 = one(&c, K::ManualSwitch);
    let y1 = one(&c, K::SolenoidCoil);
    let g0 = one(&c, K::PowerSupply);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.3);
    assert!(!sim.energized(y1) && rod_mm(&sim, &c) < 1.0);
    // Le + arrive à S1, le 0 V à Y1 ; le fil entre les deux est hors tension.
    assert_eq!(sim.potential(&c, &PortRef::new(g0, "+")), Some(Potential::Plus));
    assert_eq!(sim.potential(&c, &PortRef::new(s1, "2")), Some(Potential::Floating));
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 1.0);
    assert!(sim.energized(y1));
    assert_eq!(sim.potential(&c, &PortRef::new(s1, "2")), Some(Potential::Plus));
    assert!(rod_mm(&sim, &c) > 99.0);
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 1.0);
    assert!(!sim.energized(y1) && rod_mm(&sim, &c) < 1.0);
}

#[test]
fn a_relay_switches_the_solenoid() {
    let mut c = examples::electropneumatique2();
    let s1 = one(&c, K::ManualSwitch);
    let k1 = one(&c, K::RelayCoil);
    let contact = one(&c, K::RelayContact);
    let y1 = one(&c, K::SolenoidCoil);
    let mut sim = Simulation::new(&c);
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.05);
    assert!(sim.energized(k1) && sim.contact_closed(contact) && sim.energized(y1));
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 0.05);
    assert!(!sim.energized(k1) && !sim.contact_closed(contact) && !sim.energized(y1));
}

#[test]
fn self_holding_keeps_the_relay_until_stop() {
    let mut c = examples::electropneumatique3();
    let buttons = all(&c, K::ManualSwitch);
    let (s0, s1) = (buttons[0], buttons[1]);
    let k1 = one(&c, K::RelayCoil);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.2);
    assert!(!sim.energized(k1));
    // Impulsion sur marche : K1 se maintient, la tige sort et y reste.
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 1.5);
    assert!(sim.energized(k1) && rod_mm(&sim, &c) > 99.0);
    // Arrêt : le maintien tombe et ne revient pas au relâché.
    press(&mut c, s0, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, s0, false);
    run(&mut sim, &mut c, 1.5);
    assert!(!sim.energized(k1) && rod_mm(&sim, &c) < 1.0);
    // Marche et arrêt ensemble : l'arrêt l'emporte.
    press(&mut c, s0, true);
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.1);
    assert!(!sim.energized(k1));
}

#[test]
fn a_limit_switch_ends_the_stroke() {
    let mut c = examples::electropneumatique4();
    let s1 = one(&c, K::ManualSwitch);
    let k1 = one(&c, K::RelayCoil);
    let b1 = one(&c, K::LimitSwitch);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.2);
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, s1, false);
    // Sortie, B1 s'ouvre en fin de course, K1 retombe, la tige rentre.
    let mut max = 0.0_f64;
    let mut opened = false;
    for _ in 0..30 {
        run(&mut sim, &mut c, 0.1);
        max = max.max(rod_mm(&sim, &c));
        opened |= !sim.contact_closed(b1);
    }
    assert!(max > 98.0, "course {max} mm");
    assert!(opened);
    assert!(!sim.energized(k1) && rod_mm(&sim, &c) < 1.0);
    // Tige rentrée, B1 refermé : rien ne repart sans nouvel appui.
    assert!(sim.contact_closed(b1));
}

#[test]
fn a_pressure_switch_lights_the_lamp_at_the_end_of_stroke() {
    let mut c = examples::electrohydraulique1();
    let buttons = all(&c, K::ManualSwitch);
    let (s1, s2) = (buttons[0], buttons[1]);
    let h1 = one(&c, K::Lamp);
    let valve = one(&c, K::Valve43);
    let cyl = one(&c, K::DoubleActingCylinder);
    // Course courte : la butée arrive vite.
    if let Some(Params::DoubleActingCylinder { stroke_mm, .. }) = c.component_mut(cyl).map(|x| &mut x.params) {
        *stroke_mm = 40.0;
    }
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.2);
    assert_eq!(c.component(valve).unwrap().params.active_cell(), Some(1));
    // S1 : Y1, sortie ; la pression reste basse tant que la tige avance.
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 2.0);
    assert_eq!(c.component(valve).unwrap().params.active_cell(), Some(0));
    assert!(sim.rod(cyl).unwrap().velocity_mm_s > 10.0 && !sim.energized(h1));
    // Butée : 100 bar au limiteur, le pressostat allume H1.
    run(&mut sim, &mut c, 1.0);
    assert!(
        sim.energized(h1),
        "{} bar",
        sim.pressure_bar(&c, &PortRef::new(cyl, "cap")).unwrap()
    );
    // Relâché : centre tandem, A et B obturés, la chambre reste en
    // pression (serrage tenu) et H1 reste allumé.
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 0.3);
    assert_eq!(c.component(valve).unwrap().params.active_cell(), Some(1));
    assert!(sim.energized(h1));
    // S2 : Y2, rentrée ; la chambre côté fond se vide, H1 s'éteint.
    press(&mut c, s2, true);
    run(&mut sim, &mut c, 0.5);
    assert_eq!(c.component(valve).unwrap().params.active_cell(), Some(2));
    assert!(sim.rod(cyl).unwrap().velocity_mm_s < -10.0);
    assert!(!sim.energized(h1));
}

#[test]
fn a_short_circuit_powers_nothing() {
    let mut c = examples::electropneumatique1();
    let g0 = one(&c, K::PowerSupply);
    let s1 = one(&c, K::ManualSwitch);
    let y1 = one(&c, K::SolenoidCoil);
    // S1 relié aussi directement au 0 V : appuyer court-circuite.
    c.connect(PortRef::new(s1, "2"), PortRef::new(g0, "0V"), vec![])
        .unwrap();
    let mut sim = Simulation::new(&c);
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.05);
    assert!(sim.short_circuit() && !sim.energized(y1));
}
