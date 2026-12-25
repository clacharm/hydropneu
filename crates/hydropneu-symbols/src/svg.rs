//! Export d'un schéma noir sur blanc, pour les sujets et les comptes rendus
//! de TP : une liste d'éléments placés ([`Drawing`]), écrite ici en SVG et
//! dessinée en PDF par l'application.

use std::fmt::Write as _;

use hydropneu_core::{Circuit, ComponentKind, PortDomain};

use crate::{component_symbol, connection_route, to_world, world_bounds, Dynamic, Line, Paint, Prim, V};

/// Taille d'un pas de grille dans le dessin, en pixels (points en PDF).
pub const UNIT: f32 = 10.0;
const MARGIN: f32 = 3.0;

/// Les teintes d'un schéma imprimé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ink,
    Paper,
    Highlight,
    /// Liaisons : huile, air, électricité (couleurs du thème clair).
    Oil,
    Air,
    Wire,
}

impl Tone {
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Tone::Ink => [0x1a, 0x1a, 0x1a],
            Tone::Paper => [0xff, 0xff, 0xff],
            Tone::Highlight => [0xd6, 0xeb, 0xf7],
            Tone::Oil => [0xa8, 0x45, 0x2f],
            Tone::Air => [0x0f, 0x7f, 0x76],
            Tone::Wire => [0x7a, 0x4f, 0xc0],
        }
    }

    fn hex(self) -> String {
        let [r, g, b] = self.rgb();
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}

/// Trait d'un élément : épaisseur, tirets, teinte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pen {
    pub width: f32,
    pub dashed: bool,
    pub tone: Tone,
}

impl Pen {
    fn of(line: Line) -> Self {
        Self {
            width: match line {
                Line::Normal | Line::Dashed => 1.6,
                Line::Thin => 1.0,
                Line::Thick => 2.6,
            },
            dashed: line == Line::Dashed,
            tone: Tone::Ink,
        }
    }

    /// Longueurs du tiret et de l'espace.
    pub const DASH: [f32; 2] = [4.0, 3.0];
}

/// Point d'accroche d'un texte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// Centré sur le point, horizontalement et verticalement.
    Center,
    /// Coin haut gauche.
    TopLeft,
}

/// Élément placé, coordonnées en pixels depuis le coin haut gauche.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Path {
        pts: Vec<V>,
        closed: bool,
        fill: Option<Tone>,
        pen: Option<Pen>,
    },
    Circle {
        c: V,
        r: f32,
        fill: Option<Tone>,
        pen: Option<Pen>,
    },
    Text {
        pos: V,
        text: String,
        size: f32,
        anchor: Anchor,
    },
}

/// Schéma prêt à imprimer.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub title: String,
    pub size: [f32; 2],
    pub items: Vec<Item>,
}

fn tone(fill: Paint) -> Tone {
    match fill {
        Paint::Ink => Tone::Ink,
        Paint::Background => Tone::Paper,
        Paint::AccentSoft | Paint::Lit => Tone::Highlight,
    }
}

fn prim(items: &mut Vec<Item>, p: &Prim, map: &dyn Fn(V) -> V) {
    let path = |pts: &[V], closed, fill, pen| Item::Path {
        pts: pts.iter().map(|p| map(*p)).collect(),
        closed,
        fill,
        pen,
    };
    items.push(match p {
        Prim::Segment { a, b, line } => path(&[*a, *b], false, None, Some(Pen::of(*line))),
        Prim::Polyline { pts, closed, line } => path(pts, *closed, None, Some(Pen::of(*line))),
        Prim::Circle { c, r, line, fill } => Item::Circle {
            c: map(*c),
            r: r * UNIT,
            fill: fill.map(tone),
            pen: Some(Pen::of(*line)),
        },
        Prim::Polygon { pts, fill } => path(pts, true, Some(tone(*fill)), None),
        // Le rectangle peut avoir tourné : on le trace comme un polygone.
        Prim::Rect { min, max, line, fill } => path(
            &[*min, [max[0], min[1]], *max, [min[0], max[1]]],
            true,
            fill.map(tone),
            Some(Pen::of(*line)),
        ),
        Prim::Text { pos, text, size } => Item::Text {
            pos: map(*pos),
            text: (*text).to_owned(),
            size: size * UNIT,
            anchor: Anchor::Center,
        },
    });
}

/// Schéma complet : conduites, symboles au repos, repères.
pub fn circuit_drawing(circuit: &Circuit) -> Drawing {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for c in &circuit.components {
        let [x0, y0, x1, y1] = world_bounds(c);
        // Place pour le repère, à droite.
        b = [b[0].min(x0), b[1].min(y0), b[2].max(x1 + 4.0), b[3].max(y1)];
    }
    for conn in &circuit.connections {
        for [x, y] in connection_route(circuit, conn).unwrap_or_default() {
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
    }
    if b[0] > b[2] {
        b = [0.0, 0.0, 10.0, 10.0];
    }
    let (ox, oy) = (b[0] - MARGIN, b[1] - MARGIN);
    let size = [(b[2] - b[0] + 2.0 * MARGIN) * UNIT, (b[3] - b[1] + 2.0 * MARGIN) * UNIT];
    let to_px = |v: V| [(v[0] - ox) * UNIT, (v[1] - oy) * UNIT];

    let mut items = Vec::new();
    for conn in &circuit.connections {
        let Some(route) = connection_route(circuit, conn) else {
            continue;
        };
        let domain = circuit.line_domain(conn);
        let mechanical = domain == PortDomain::Mechanical;
        let tone = match domain {
            PortDomain::Electrical => Tone::Wire,
            PortDomain::Pneumatic => Tone::Air,
            _ => Tone::Oil,
        };
        let pts: Vec<V> = route.iter().map(|p| to_px(*p)).collect();
        let pen = |width, tone| {
            Some(Pen {
                width,
                dashed: false,
                tone,
            })
        };
        if mechanical {
            // Arbre : trait double.
            for (width, t) in [(5.0, Tone::Ink), (3.0, Tone::Paper)] {
                items.push(Item::Path {
                    pts: pts.clone(),
                    closed: false,
                    fill: None,
                    pen: pen(width, t),
                });
            }
        } else {
            items.push(Item::Path {
                pts,
                closed: false,
                fill: None,
                pen: Some(Pen {
                    width: if tone == Tone::Wire { 1.2 } else { 1.6 },
                    dashed: false,
                    tone,
                }),
            });
        }
    }

    for c in &circuit.components {
        let map = |v: V| to_px(to_world(c, v));
        for p in component_symbol(circuit, c, Dynamic::default()) {
            prim(&mut items, &p, &map);
        }
        if c.kind() != ComponentKind::Tee {
            let [_, y0, x1, _] = world_bounds(c);
            items.push(Item::Text {
                pos: to_px([x1 + 0.6, y0]),
                text: crate::shown_tag(circuit, c),
                size: 11.0,
                anchor: Anchor::TopLeft,
            });
        }
    }
    Drawing {
        title: circuit.name.clone(),
        size,
        items,
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn points(pts: &[V]) -> String {
    pts.iter()
        .map(|[x, y]| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn paint_attrs(fill: Option<Tone>, pen: Option<Pen>) -> String {
    let mut a = format!(r#"fill="{}""#, fill.map_or("none".to_owned(), Tone::hex));
    if let Some(p) = pen {
        let _ = write!(a, r#" stroke="{}" stroke-width="{}""#, p.tone.hex(), p.width);
        if p.dashed {
            let [d, g] = Pen::DASH;
            let _ = write!(a, r#" stroke-dasharray="{d} {g}""#);
        }
    }
    a
}

/// Schéma complet en SVG autonome.
pub fn circuit_svg(circuit: &Circuit) -> String {
    let d = circuit_drawing(circuit);
    let [w, h] = d.size;
    let mut out = String::new();
    // L'écriture dans une String ne peut pas échouer.
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.0}" height="{h:.0}" viewBox="0 0 {w:.0} {h:.0}" font-family="IBM Plex Sans, Helvetica, Arial, sans-serif" stroke-linecap="round" stroke-linejoin="round">"#
    );
    let _ = writeln!(out, "<title>{}</title>", escape(&d.title));
    let _ = writeln!(
        out,
        r#"<rect width="100%" height="100%" fill="{}"/>"#,
        Tone::Paper.hex()
    );
    for item in &d.items {
        let _ = match item {
            Item::Path { pts, closed, fill, pen } => {
                let tag = if *closed { "polygon" } else { "polyline" };
                writeln!(out, r#"<{tag} points="{}" {}/>"#, points(pts), paint_attrs(*fill, *pen))
            }
            Item::Circle {
                c: [cx, cy],
                r,
                fill,
                pen,
            } => writeln!(
                out,
                r#"<circle cx="{cx:.1}" cy="{cy:.1}" r="{r:.1}" {}/>"#,
                paint_attrs(*fill, *pen)
            ),
            Item::Text {
                pos: [x, y],
                text,
                size,
                anchor,
            } => {
                let place = match anchor {
                    Anchor::Center => r#"text-anchor="middle" dominant-baseline="central""#,
                    Anchor::TopLeft => r#"dominant-baseline="hanging""#,
                };
                writeln!(
                    out,
                    r#"<text x="{x:.1}" y="{y:.1}" font-size="{size:.1}" {place} fill="{}">{}</text>"#,
                    Tone::Ink.hex(),
                    escape(text)
                )
            }
        };
    }
    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydropneu_core::examples;

    #[test]
    fn montage1_exports_every_component() {
        let c = examples::montage1();
        let svg = circuit_svg(&c);
        assert!(svg.starts_with("<svg"));
        assert!(svg.trim_end().ends_with("</svg>"));
        for comp in c.components.iter().filter(|c| c.kind() != ComponentKind::Tee) {
            assert!(svg.contains(&format!(">{}</text>", comp.tag)), "{}", comp.tag);
        }
        assert!(svg.matches("<polyline points=").count() >= c.connections.len());
        let d = circuit_drawing(&c);
        let texts = d.items.iter().filter(|i| {
            matches!(
                i,
                Item::Text {
                    anchor: Anchor::TopLeft,
                    ..
                }
            )
        });
        assert_eq!(
            texts.count(),
            c.components.iter().filter(|c| c.kind() != ComponentKind::Tee).count()
        );
    }

    /// Huile, air et électricité ont chacun leur couleur.
    #[test]
    fn each_domain_has_its_color() {
        let has = |svg: &str, t: Tone| svg.contains(&format!("stroke=\"{}\"", t.hex()));
        let oil = circuit_svg(&examples::montage1());
        assert!(has(&oil, Tone::Oil) && !has(&oil, Tone::Air) && !has(&oil, Tone::Wire));
        let air = circuit_svg(&examples::pneumatique4());
        assert!(has(&air, Tone::Air) && !has(&air, Tone::Oil));
        let mixed = examples::Example::ALL.map(|e| circuit_svg(&e.build()));
        assert!(mixed.iter().any(|s| has(s, Tone::Wire)));
    }

    #[test]
    fn empty_circuit_is_valid() {
        let svg = circuit_svg(&Circuit::new("vide"));
        assert!(svg.contains("viewBox=\"0 0 160 160\""));
    }

    #[test]
    fn text_is_escaped() {
        assert_eq!(escape("a<b & c>"), "a&lt;b &amp; c&gt;");
    }
}
