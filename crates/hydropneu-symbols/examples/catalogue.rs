//! Planche SVG de tout le catalogue, pour relire les symboles.
//!
//! `cargo run -p hydropneu-symbols --example catalogue -- planche.svg`

use hydropneu_core::{Circuit, Command, ComponentKind, Controls, GridPos, Params, Side, ValveCenter, ValvePosition};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "catalogue.svg".to_owned());
    let mut c = Circuit::new("Catalogue HYDROPNEU");
    for (i, kind) in ComponentKind::ALL.iter().enumerate() {
        let (col, row) = ((i % 6) as i32, (i / 6) as i32);
        c.add(kind.default_params(), GridPos::new(col * 30, row * 40));
    }
    // Sous le catalogue : centres du 4/3, puis commandes.
    let below = (ComponentKind::ALL.len() as i32 + 5) / 6 * 40;
    for (i, center) in ValveCenter::ALL.into_iter().enumerate() {
        c.add(
            Params::Valve43 {
                center,
                position: ValvePosition::Center,
                controls: Controls {
                    left: Side {
                        command: Command::Solenoid,
                        spring: true,
                    },
                    right: Side {
                        command: Command::Solenoid,
                        spring: true,
                    },
                },
            },
            GridPos::new(i as i32 * 32, below),
        );
    }
    for (i, command) in Command::ALL.into_iter().skip(1).enumerate() {
        c.add(
            Params::Valve42 {
                actuated: false,
                controls: Controls {
                    left: Side { command, spring: false },
                    right: Side {
                        command: Command::None,
                        spring: true,
                    },
                },
            },
            GridPos::new((i as i32 % 3) * 30, below + 20 + (i as i32 / 3) * 12),
        );
    }
    std::fs::write(&out, hydropneu_symbols::svg::circuit_svg(&c)).expect("écriture");
}
