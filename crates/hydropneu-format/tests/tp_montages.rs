//! Comportement des montages fournis du TP (dossier `Source/`, non suivi),
//! comparé aux calculs faits à la main. Ignoré si les fichiers sont absents.
//!
//! Unités : section des vérins Ø100/40 → 78,54 cm² (fond) et 65,97 cm²
//! (tige) ; pompe 6,9 L/min → 1,464 cm/s en sortie à plein débit.

use std::path::PathBuf;

use hydropneu_core::sim::{Laws, Simulation};
use hydropneu_core::{Circuit, ComponentId, Params, PortRef};
use hydropneu_format::hplus;

const A_CAP: f64 = 78.54e-4;
const A_ROD: f64 = 65.97e-4;
const G: f64 = 9.81;
const FULL_SPEED: f64 = 14.64; // mm/s

fn open(name: &str) -> Option<Circuit> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../Source/Montages")
        .join(name);
    let bytes = std::fs::read(&path).ok()?;
    let mut circuit = hplus::import(&hplus::decode(&bytes), "tp").unwrap().circuit;
    // Distributeurs actionnés : sortie des tiges.
    for c in &mut circuit.components {
        c.params.set_cell(0);
    }
    Some(circuit)
}

fn id(c: &Circuit, tag: &str) -> ComponentId {
    c.components
        .iter()
        .find(|x| x.tag == tag)
        .unwrap_or_else(|| panic!("{tag}"))
        .id
}

fn speed(sim: &Simulation, c: &Circuit, tag: &str) -> f64 {
    sim.rod(id(c, tag)).unwrap().velocity_mm_s
}

fn position(sim: &Simulation, c: &Circuit, tag: &str) -> f64 {
    sim.rod(id(c, tag)).unwrap().position_mm
}

fn within(value: f64, expected: f64, pct: f64) -> bool {
    (value - expected).abs() <= expected.abs() * pct / 100.0
}

fn set_mass(c: &mut Circuit, tag: &str, kg: f64) {
    let i = id(c, tag);
    if let Some(Params::DoubleActingCylinder { load_mass_kg, .. }) = c.component_mut(i).map(|x| &mut x.params) {
        *load_mass_kg = kg;
    }
}

#[test]
fn parallel_cylinders_share_the_flow() {
    let Some(c) = open("2-1_Vérins en ll.h+p") else { return };
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 5.0).unwrap();
    for tag in ["VDE1", "VDE3"] {
        let v = speed(&sim, &c, tag);
        assert!(within(v, FULL_SPEED / 2.0, 2.0), "{tag} : {v} mm/s");
    }
}

#[test]
fn the_lighter_cylinder_moves_first() {
    let Some(c) = open("2-2_Vérins en ll désequilibrés.h+p") else {
        return;
    };
    // VDE1 : 1000 kg, VDE3 : 2000 kg.
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 10.0).unwrap();
    assert!(within(speed(&sim, &c, "VDE1"), FULL_SPEED, 2.0));
    assert!(position(&sim, &c, "VDE3") < 0.5);
    let p = sim.max_pressure_bar();
    assert!(within(p, 1000.0 * G / A_CAP / 1e5, 8.0), "{p} bar");
    // VDE1 en butée vers 34 s : VDE3 part, sous la pression de sa charge.
    sim.advance(&c, 30.0).unwrap();
    assert!(position(&sim, &c, "VDE1") > 499.0);
    assert!(within(speed(&sim, &c, "VDE3"), FULL_SPEED, 2.0));
    let p = sim.max_pressure_bar();
    assert!(within(p, 2000.0 * G / A_CAP / 1e5, 5.0), "{p} bar");
}

#[test]
fn the_sequence_valve_imposes_the_order() {
    let Some(c) = open("2-3_Vérins en ll séquencement strict.h+p") else {
        return;
    };
    // VDE1 (500 kg) est derrière le clapet de séquence taré à 40 bar :
    // il attend la fin de course de VDE3 (1000 kg), bien que plus léger.
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 10.0).unwrap();
    assert!(position(&sim, &c, "VDE1") < 0.5);
    assert!(within(speed(&sim, &c, "VDE3"), FULL_SPEED, 2.0));
    sim.advance(&c, 30.0).unwrap();
    assert!(position(&sim, &c, "VDE3") > 499.0);
    assert!(within(speed(&sim, &c, "VDE1"), FULL_SPEED, 2.0));
    let p = sim.max_pressure_bar();
    assert!((40.0..43.0).contains(&p), "{p} bar");
}

#[test]
fn a_meter_in_restrictor_slows_down_with_the_load() {
    let Some(mut c) = open("3-1 Réglage vitesse Limiteur_débit avec charge.h+p") else {
        return;
    };
    // Limiteur 0,5 mm² en admission : la pompe est au tarage (100 bar), le
    // limiteur voit 100 bar moins la pression de la charge.
    let laws = Laws::default();
    let mut previous = f64::MAX;
    for kg in [2000.0, 4000.0, 6000.0] {
        set_mass(&mut c, "VDE1", kg);
        let mut sim = Simulation::new(&c);
        sim.advance(&c, 3.0).unwrap();
        let v = speed(&sim, &c, "VDE1");
        let dp = 100.0e5 - kg * G / A_CAP;
        let expected = laws.orifice(0.5e-6, dp) / A_CAP * 1e3;
        assert!(within(v, expected, 3.0), "{kg} kg : {v} mm/s, attendu {expected}");
        assert!(v < previous);
        previous = v;
    }
}

#[test]
fn a_driving_load_intensifies_the_rod_side_pressure() {
    let Some(c) = open("3-2 Réglage vitesse Limiteur_débit echap avec charge motrice.h+p") else {
        return;
    };
    let mut sim = Simulation::new(&c);
    sim.advance(&c, 4.0).unwrap();
    let cyl = id(&c, "VDE1");
    let p_rod = sim.pressure_bar(&c, &PortRef::new(cyl, "rod")).unwrap();
    // Fond au tarage, charge motrice de 4000 kg : effet multiplicateur.
    let expected = (100.0e5 * A_CAP + 4000.0 * G) / A_ROD / 1e5;
    assert!(within(p_rod, expected, 2.0), "{p_rod} bar, attendu {expected}");
    assert!(p_rod > 150.0, "la pression côté tige dépasse le tarage du limiteur");
}

#[test]
fn a_flow_regulator_keeps_the_speed_whatever_the_load() {
    let Some(mut c) = open("3-3 Réglage vitesse Régulateur_débit echap avec charge.h+p") else {
        return;
    };
    let laws = Laws::default();
    // Régulateur 2 mm² à l'échappement : débit de consigne côté tige.
    let expected = laws.orifice(2.0e-6, laws.regulator_dp) / A_ROD * 1e3;
    for kg in [0.0, 2000.0, 6000.0] {
        set_mass(&mut c, "VDE1", kg);
        let mut sim = Simulation::new(&c);
        sim.advance(&c, 3.0).unwrap();
        let v = speed(&sim, &c, "VDE1");
        assert!(within(v, expected, 3.0), "{kg} kg : {v} mm/s, attendu {expected}");
    }
}
