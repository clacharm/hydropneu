//! Convertit un montage Hydro+Pneu en schéma SVG et affiche le compte rendu.
//!
//! `cargo run -p hydropneu-format --example hplus2svg -- montage.h+p schema.svg`

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("usage : hplus2svg montage.h+p schema.svg");
        return ExitCode::FAILURE;
    };
    let bytes = match std::fs::read(input) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{input} : {e}");
            return ExitCode::FAILURE;
        }
    };
    let name = std::path::Path::new(input)
        .file_stem()
        .map_or_else(|| "montage".to_owned(), |s| s.to_string_lossy().into_owned());
    let imp = match hydropneu_format::hplus::import(&hydropneu_format::hplus::decode(&bytes), &name) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("{input} : {e}");
            return ExitCode::FAILURE;
        }
    };
    for n in &imp.notes {
        println!("  · {n}");
    }
    for i in imp.circuit.issues() {
        println!("  ⚠ {i}");
    }
    if let Err(e) = std::fs::write(output, hydropneu_symbols::svg::circuit_svg(&imp.circuit)) {
        eprintln!("{output} : {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
