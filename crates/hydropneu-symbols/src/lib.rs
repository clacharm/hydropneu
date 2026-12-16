//! Symboles ISO 1219-1 en primitives vectorielles.
//!
//! Chaque symbole est décrit dans son repère local, en pas de grille (x vers
//! la droite, y vers le bas), centré sur la position du composant. Le rendu
//! (egui, SVG, export) applique la rotation, la translation et l'échelle.
//! Aucun dessin n'est repris du logiciel d'origine.

use hydropneu_core::{ComponentKind, Params, Rotation, ValvePosition};

/// Point dans le repère local, en pas de grille.
pub type V = [f32; 2];

/// Épaisseur ou style de trait (le rendu choisit les pixels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Normal,
    Thin,
    Thick,
    Dashed,
}

/// Couleur de remplissage, choisie par le thème au rendu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    /// Couleur du trait.
    Ink,
    /// Fond du schéma (masque ce qui est dessous).
    Background,
    /// Mise en évidence douce (case active d'un distributeur).
    AccentSoft,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    Segment {
        a: V,
        b: V,
        line: Line,
    },
    Polyline {
        pts: Vec<V>,
        closed: bool,
        line: Line,
    },
    Circle {
        c: V,
        r: f32,
        line: Line,
        fill: Option<Paint>,
    },
    Polygon {
        pts: Vec<V>,
        fill: Paint,
    },
    Rect {
        min: V,
        max: V,
        line: Line,
        fill: Option<Paint>,
    },
    Text {
        pos: V,
        text: &'static str,
        size: f32,
    },
}

/// État variable d'un symbole pendant la simulation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dynamic {
    /// Sortie de tige d'un vérin, de 0 (rentrée) à 1 (sortie).
    pub extension: f32,
}

fn seg(a: V, b: V, line: Line) -> Prim {
    Prim::Segment { a, b, line }
}

/// Flèche de `a` vers `b`, pointe pleine en `b`.
fn arrow(a: V, b: V, line: Line, out: &mut Vec<Prim>) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    let (ux, uy) = (dx / len, dy / len);
    let head = 0.7;
    let half = 0.3;
    let base = [b[0] - ux * head, b[1] - uy * head];
    out.push(seg(a, base, line));
    out.push(Prim::Polygon {
        pts: vec![
            b,
            [base[0] - uy * half, base[1] + ux * half],
            [base[0] + uy * half, base[1] - ux * half],
        ],
        fill: Paint::Ink,
    });
}

/// Primitives du symbole d'un composant.
pub fn symbol(params: &Params, dynamic: Dynamic) -> Vec<Prim> {
    let mut out = Vec::new();
    match params {
        Params::ElectricMotor { .. } => {
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 3.0,
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            out.push(Prim::Text {
                pos: [0.0, 0.0],
                text: "M",
                size: 2.6,
            });
        }
        Params::FixedPump { .. } => {
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 3.0,
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            out.push(Prim::Polygon {
                pts: vec![[0.0, -3.0], [-1.2, -1.2], [1.2, -1.2]],
                fill: Paint::Ink,
            });
        }
        Params::Tank => {
            out.push(Prim::Polyline {
                pts: vec![[-2.5, 0.6], [-2.5, 2.5], [2.5, 2.5], [2.5, 0.6]],
                closed: false,
                line: Line::Normal,
            });
            out.push(seg([0.0, 0.0], [0.0, 1.8], Line::Normal));
        }
        Params::DoubleActingCylinder { load_mass_kg, .. } => {
            let e = dynamic.extension.clamp(0.0, 1.0);
            let piston_y = 6.0 - 12.0 * e;
            let rod_top = piston_y - 0.5 - 15.0;
            out.push(Prim::Rect {
                min: [-2.0, -8.0],
                max: [2.0, 8.0],
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            out.push(Prim::Rect {
                min: [-0.5, rod_top],
                max: [0.5, piston_y - 0.5],
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            out.push(Prim::Rect {
                min: [-2.0, piston_y - 0.5],
                max: [2.0, piston_y + 0.5],
                line: Line::Thin,
                fill: Some(Paint::Ink),
            });
            if *load_mass_kg > 0.0 {
                out.push(Prim::Rect {
                    min: [-2.2, rod_top - 3.0],
                    max: [2.2, rod_top],
                    line: Line::Normal,
                    fill: Some(Paint::Background),
                });
                out.push(Prim::Text {
                    pos: [0.0, rod_top - 1.5],
                    text: "m",
                    size: 1.8,
                });
            }
        }
        Params::Valve43ClosedCenter { position } => valve43(*position, &mut out),
        Params::ReliefValve { .. } => {
            out.push(seg([0.0, -3.0], [0.0, -2.0], Line::Normal));
            out.push(seg([0.0, 2.0], [0.0, 3.0], Line::Normal));
            out.push(Prim::Rect {
                min: [-2.0, -2.0],
                max: [2.0, 2.0],
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            // Passage normalement fermé : flèche décalée de l'axe des orifices.
            arrow([0.8, -1.4], [0.8, 1.4], Line::Normal, &mut out);
            // Pilotage par la pression d'entrée.
            out.push(Prim::Polyline {
                pts: vec![[0.0, -2.6], [-3.0, -2.6], [-3.0, 0.0], [-2.0, 0.0]],
                closed: false,
                line: Line::Dashed,
            });
            // Ressort réglable.
            out.push(Prim::Polyline {
                pts: vec![[2.0, 0.0], [2.5, -0.8], [3.0, 0.8], [3.5, -0.8], [4.0, 0.8], [4.5, 0.0]],
                closed: false,
                line: Line::Thin,
            });
            arrow([2.3, 1.6], [4.4, -1.6], Line::Thin, &mut out);
        }
        Params::Filter { .. } => {
            out.push(seg([0.0, -3.0], [0.0, -2.0], Line::Normal));
            out.push(seg([0.0, 2.0], [0.0, 3.0], Line::Normal));
            let diamond = vec![[0.0, -2.0], [2.0, 0.0], [0.0, 2.0], [-2.0, 0.0]];
            out.push(Prim::Polygon {
                pts: diamond.clone(),
                fill: Paint::Background,
            });
            out.push(Prim::Polyline {
                pts: diamond,
                closed: true,
                line: Line::Normal,
            });
            out.push(seg([-2.0, 0.0], [2.0, 0.0], Line::Dashed));
        }
        Params::Tee => {
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 0.45,
                line: Line::Thin,
                fill: Some(Paint::Ink),
            });
        }
    }
    out
}

/// Abscisses des trois cases du distributeur 4/3.
const CELLS: [(ValvePosition, f32); 3] = [
    (ValvePosition::Left, -9.0),
    (ValvePosition::Center, -3.0),
    (ValvePosition::Right, 3.0),
];

fn valve43(position: ValvePosition, out: &mut Vec<Prim>) {
    for (pos, x0) in CELLS {
        out.push(Prim::Rect {
            min: [x0, -2.0],
            max: [x0 + 6.0, 2.0],
            line: Line::Normal,
            fill: Some(if pos == position {
                Paint::AccentSoft
            } else {
                Paint::Background
            }),
        });
    }
    // Case de gauche : passages parallèles P→A et B→T.
    arrow([-8.0, 1.6], [-8.0, -1.6], Line::Normal, out);
    arrow([-4.0, -1.6], [-4.0, 1.6], Line::Normal, out);
    // Case centrale : quatre orifices obturés.
    for x in [-2.0_f32, 2.0] {
        out.push(seg([x, -2.0], [x, -1.0], Line::Normal));
        out.push(seg([x - 0.6, -1.0], [x + 0.6, -1.0], Line::Normal));
        out.push(seg([x, 2.0], [x, 1.0], Line::Normal));
        out.push(seg([x - 0.6, 1.0], [x + 0.6, 1.0], Line::Normal));
    }
    // Case de droite : passages croisés P→B et A→T.
    arrow([4.0, 1.6], [8.0, -1.6], Line::Normal, out);
    arrow([4.0, -1.6], [8.0, 1.6], Line::Normal, out);
    // Commande manuelle par levier, des deux côtés.
    for s in [-1.0_f32, 1.0] {
        out.push(seg([9.0 * s, 0.0], [10.5 * s, 0.0], Line::Normal));
        out.push(seg([10.5 * s, 0.0], [11.5 * s, -1.2], Line::Normal));
    }
}

/// Case du distributeur 4/3 sous un point du repère local.
pub fn valve43_cell_at(local: V) -> Option<ValvePosition> {
    let [x, y] = local;
    if !(-2.0..=2.0).contains(&y) {
        return None;
    }
    CELLS
        .iter()
        .find(|(_, x0)| x >= *x0 && x <= x0 + 6.0)
        .map(|(pos, _)| *pos)
}

/// Position d'un orifice dans le repère local.
pub fn port_offset(kind: ComponentKind, port: &str) -> Option<V> {
    use ComponentKind as K;
    let v = match (kind, port) {
        (K::ElectricMotor, "shaft") => [3.0, 0.0],
        (K::FixedPump, "shaft") => [-3.0, 0.0],
        (K::FixedPump, "out") => [0.0, -3.0],
        (K::FixedPump, "in") => [0.0, 3.0],
        (K::Tank, "port") => [0.0, 0.0],
        (K::DoubleActingCylinder, "cap") => [2.0, 7.0],
        (K::DoubleActingCylinder, "rod") => [2.0, -7.0],
        (K::Valve43ClosedCenter, "A") => [-2.0, -2.0],
        (K::Valve43ClosedCenter, "B") => [2.0, -2.0],
        (K::Valve43ClosedCenter, "P") => [-2.0, 2.0],
        (K::Valve43ClosedCenter, "T") => [2.0, 2.0],
        (K::ReliefValve | K::Filter, "in") => [0.0, -3.0],
        (K::ReliefValve | K::Filter, "out") => [0.0, 3.0],
        (K::Tee, "1" | "2" | "3") => [0.0, 0.0],
        _ => return None,
    };
    Some(v)
}

/// Rectangle englobant du symbole au repos, repère local : [xmin, ymin, xmax, ymax].
pub fn bounds(kind: ComponentKind) -> [f32; 4] {
    use ComponentKind as K;
    match kind {
        K::ElectricMotor | K::FixedPump => [-3.0, -3.0, 3.0, 3.0],
        K::Tank => [-2.5, 0.0, 2.5, 2.5],
        K::DoubleActingCylinder => [-2.2, -9.5, 2.2, 8.0],
        K::Valve43ClosedCenter => [-11.5, -2.0, 11.5, 2.0],
        K::ReliefValve => [-3.0, -3.0, 4.6, 3.0],
        K::Filter => [-2.0, -3.0, 2.0, 3.0],
        K::Tee => [-0.8, -0.8, 0.8, 0.8],
    }
}

/// Applique une rotation (sens horaire, y vers le bas).
pub fn rotate(v: V, rotation: Rotation) -> V {
    let [x, y] = v;
    match rotation {
        Rotation::R0 => [x, y],
        Rotation::R90 => [-y, x],
        Rotation::R180 => [-x, -y],
        Rotation::R270 => [y, -x],
    }
}

/// Rotation inverse de [`rotate`].
pub fn unrotate(v: V, rotation: Rotation) -> V {
    let inverse = match rotation {
        Rotation::R0 => Rotation::R0,
        Rotation::R90 => Rotation::R270,
        Rotation::R180 => Rotation::R180,
        Rotation::R270 => Rotation::R90,
    };
    rotate(v, inverse)
}

/// Rectangle englobant après rotation : [xmin, ymin, xmax, ymax].
pub fn rotated_bounds(kind: ComponentKind, rotation: Rotation) -> [f32; 4] {
    let [x0, y0, x1, y1] = bounds(kind);
    let corners = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]].map(|c| rotate(c, rotation));
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for [x, y] in corners {
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_port_has_a_position() {
        for kind in ComponentKind::ALL {
            for p in kind.ports() {
                assert!(port_offset(kind, p.id).is_some(), "{kind:?} {}", p.id);
            }
        }
    }

    #[test]
    fn ports_lie_within_bounds() {
        for kind in ComponentKind::ALL {
            let [x0, y0, x1, y1] = bounds(kind);
            for p in kind.ports() {
                let [x, y] = port_offset(kind, p.id).unwrap();
                assert!(x >= x0 && x <= x1 && y >= y0 && y <= y1, "{kind:?} {}", p.id);
            }
        }
    }

    #[test]
    fn every_kind_draws_something() {
        for kind in ComponentKind::ALL {
            assert!(!symbol(&kind.default_params(), Dynamic::default()).is_empty());
        }
    }

    #[test]
    fn rotation_inverse() {
        for r in [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270] {
            assert_eq!(unrotate(rotate([3.0, -1.0], r), r), [3.0, -1.0]);
        }
        assert_eq!(rotate([1.0, 0.0], Rotation::R90), [0.0, 1.0]);
    }

    #[test]
    fn valve_cells() {
        assert_eq!(valve43_cell_at([-6.0, 0.0]), Some(ValvePosition::Left));
        assert_eq!(valve43_cell_at([0.0, 1.0]), Some(ValvePosition::Center));
        assert_eq!(valve43_cell_at([6.0, -1.0]), Some(ValvePosition::Right));
        assert_eq!(valve43_cell_at([10.0, 0.0]), None);
        assert_eq!(valve43_cell_at([0.0, 3.0]), None);
    }

    #[test]
    fn active_cell_is_highlighted() {
        let prims = symbol(
            &Params::Valve43ClosedCenter {
                position: ValvePosition::Right,
            },
            Dynamic::default(),
        );
        let highlighted: Vec<_> = prims
            .iter()
            .filter_map(|p| match p {
                Prim::Rect {
                    min,
                    fill: Some(Paint::AccentSoft),
                    ..
                } => Some(min[0]),
                _ => None,
            })
            .collect();
        assert_eq!(highlighted, [3.0]);
    }
}
