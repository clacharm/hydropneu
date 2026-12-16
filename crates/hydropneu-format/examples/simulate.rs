//! Simule un montage (.h+p ou .hpn) sans interface et affiche, à intervalles
//! réguliers, la position et la vitesse des tiges et la pression maximale.
//!
//! `cargo run -p hydropneu-format --example simulate -- montage.h+p [durée_s] [case]`
//!
//! `case` : case active imposée à tous les distributeurs (0 = gauche, par
//! défaut ; 1 = droite ou centre selon le distributeur).

use std::process::ExitCode;

use hydropneu_core::sim::Simulation;
use hydropneu_core::{Circuit, ComponentKind, Params};

fn load(path: &str) -> Result<Circuit, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path} : {e}"))?;
    if path.ends_with(".hpn") {
        let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
        return hydropneu_format::from_str(&text).map_err(|e| e.to_string());
    }
    let name = std::path::Path::new(path)
        .file_stem()
        .map_or_else(|| "montage".to_owned(), |s| s.to_string_lossy().into_owned());
    let imp = hydropneu_format::hplus::import(&hydropneu_format::hplus::decode(&bytes), &name)
        .map_err(|e| format!("{path} : {e}"))?;
    Ok(imp.circuit)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage : simulate montage.h+p [durée_s] [case]");
        return ExitCode::FAILURE;
    };
    let duration: f64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let cell: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut circuit = match load(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    for c in &mut circuit.components {
        c.params.set_cell(cell);
    }
    for c in &circuit.components {
        let detail = match &c.params {
            Params::DoubleActingCylinder {
                load_mass_kg,
                driving_load,
                ..
            } => {
                format!(
                    "charge {load_mass_kg} kg{}",
                    if *driving_load { " motrice" } else { "" }
                )
            }
            Params::FlowRestrictor { section_mm2 } | Params::FlowRegulator { section_mm2 } => {
                format!("section {section_mm2} mm²")
            }
            Params::ReliefValve { cracking_pressure_bar } => format!("tarage {cracking_pressure_bar} bar"),
            Params::SequenceValve { opening_pressure_bar } => format!("ouverture {opening_pressure_bar} bar"),
            _ => continue,
        };
        println!("{} ({}) : {detail}", c.tag, c.kind().label());
    }
    let cylinders: Vec<_> = circuit
        .components
        .iter()
        .filter(|c| {
            matches!(
                c.kind(),
                ComponentKind::DoubleActingCylinder
                    | ComponentKind::SingleActingCylinder
                    | ComponentKind::DoubleRodCylinder
            )
        })
        .map(|c| (c.id, c.tag.clone()))
        .collect();
    print!("{:>7}", "t (s)");
    for (_, tag) in &cylinders {
        print!(" | {tag:>6} x (mm)  v (cm/s)");
    }
    println!(" | p max (bar)");
    let mut sim = Simulation::new(&circuit);
    let step = (duration / 40.0).max(0.05);
    let mut t = 0.0;
    while t < duration - 1e-9 {
        if let Err(e) = sim.advance(&circuit, step) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
        t += step;
        print!("{t:>7.2}");
        for (id, _) in &cylinders {
            let rod = sim.rod(*id).expect("vérin");
            print!(" | {:>13.1} {:>9.3}", rod.position_mm, rod.velocity_mm_s / 10.0);
        }
        println!(" | {:>8.1}", sim.max_pressure_bar());
    }
    ExitCode::SUCCESS
}
