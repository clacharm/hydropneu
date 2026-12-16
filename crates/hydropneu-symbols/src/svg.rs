//! Export d'un schéma en SVG, noir sur blanc, pour les sujets et les comptes
//! rendus de TP.

use std::fmt::Write as _;

use hydropneu_core::{Circuit, ComponentKind, PortDomain};

use crate::{connection_route, symbol, to_world, world_bounds, Dynamic, Line, Paint, Prim, V};

/// Taille d'un pas de grille dans le SVG, en pixels.
const UNIT: f32 = 10.0;
const MARGIN: f32 = 3.0;
const INK: &str = "#1a1a1a";
const PAPER: &str = "#ffffff";
const HIGHLIGHT: &str = "#d6ebf7";

fn width(line: Line) -> f32 {
    match line {
        Line::Normal | Line::Dashed => 1.6,
        Line::Thin => 1.0,
        Line::Thick => 2.6,
    }
}

fn stroke_attrs(line: Line) -> String {
    let dash = if line == Line::Dashed {
        r#" stroke-dasharray="4 3""#
    } else {
        ""
    };
    format!(r#"stroke="{INK}" stroke-width="{}"{dash}"#, width(line))
}

fn paint(fill: Paint) -> &'static str {
    match fill {
        Paint::Ink => INK,
        Paint::Background => PAPER,
        Paint::AccentSoft => HIGHLIGHT,
    }
}

fn fill_attr(fill: Option<Paint>) -> String {
    format!(r#"fill="{}""#, fill.map_or("none", paint))
}

fn points(pts: &[V], map: &dyn Fn(V) -> V) -> String {
    pts.iter()
        .map(|p| {
            let [x, y] = map(*p);
            format!("{x:.1},{y:.1}")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn prim(out: &mut String, p: &Prim, map: &dyn Fn(V) -> V) {
    // L'écriture dans une String ne peut pas échouer.
    let _ = match p {
        Prim::Segment { a, b, line } => {
            let ([x1, y1], [x2, y2]) = (map(*a), map(*b));
            writeln!(
                out,
                r#"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" {}/>"#,
                stroke_attrs(*line)
            )
        }
        Prim::Polyline { pts, closed, line } => {
            let tag = if *closed { "polygon" } else { "polyline" };
            writeln!(
                out,
                r#"<{tag} points="{}" fill="none" {}/>"#,
                points(pts, map),
                stroke_attrs(*line)
            )
        }
        Prim::Circle { c, r, line, fill } => {
            let [cx, cy] = map(*c);
            writeln!(
                out,
                r#"<circle cx="{cx:.1}" cy="{cy:.1}" r="{:.1}" {} {}/>"#,
                r * UNIT,
                fill_attr(*fill),
                stroke_attrs(*line)
            )
        }
        Prim::Polygon { pts, fill } => {
            writeln!(
                out,
                r#"<polygon points="{}" fill="{}"/>"#,
                points(pts, map),
                paint(*fill)
            )
        }
        Prim::Rect { min, max, line, fill } => {
            // Le rectangle peut avoir tourné : on le trace comme un polygone.
            let corners = [*min, [max[0], min[1]], *max, [min[0], max[1]]];
            writeln!(
                out,
                r#"<polygon points="{}" {} {}/>"#,
                points(&corners, map),
                fill_attr(*fill),
                stroke_attrs(*line)
            )
        }
        Prim::Text { pos, text, size } => {
            let [x, y] = map(*pos);
            writeln!(
                out,
                r#"<text x="{x:.1}" y="{y:.1}" font-size="{:.1}" text-anchor="middle" dominant-baseline="central" fill="{INK}">{}</text>"#,
                size * UNIT,
                escape(text)
            )
        }
    };
}

/// Schéma complet en SVG autonome.
pub fn circuit_svg(circuit: &Circuit) -> String {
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
    let (w, h) = ((b[2] - b[0] + 2.0 * MARGIN) * UNIT, (b[3] - b[1] + 2.0 * MARGIN) * UNIT);
    let to_px = |v: V| [(v[0] - ox) * UNIT, (v[1] - oy) * UNIT];

    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.0}" height="{h:.0}" viewBox="0 0 {w:.0} {h:.0}" font-family="IBM Plex Sans, Helvetica, Arial, sans-serif" stroke-linecap="round" stroke-linejoin="round">"#
    );
    let _ = writeln!(out, "<title>{}</title>", escape(&circuit.name));
    let _ = writeln!(out, r#"<rect width="100%" height="100%" fill="{PAPER}"/>"#);

    for conn in &circuit.connections {
        let Some(route) = connection_route(circuit, conn) else {
            continue;
        };
        let mechanical = circuit
            .component(conn.a.component)
            .and_then(|c| c.kind().port(&conn.a.port))
            .is_some_and(|p| p.domain == PortDomain::Mechanical);
        let pts = points(&route, &to_px);
        if mechanical {
            // Arbre : trait double.
            let _ = writeln!(
                out,
                r#"<polyline points="{pts}" fill="none" stroke="{INK}" stroke-width="5"/>"#
            );
            let _ = writeln!(
                out,
                r#"<polyline points="{pts}" fill="none" stroke="{PAPER}" stroke-width="3"/>"#
            );
        } else {
            let _ = writeln!(
                out,
                r#"<polyline points="{pts}" fill="none" {}/>"#,
                stroke_attrs(Line::Normal)
            );
        }
    }

    for c in &circuit.components {
        let map = |v: V| to_px(to_world(c, v));
        for p in symbol(&c.params, Dynamic::default()) {
            prim(&mut out, &p, &map);
        }
        if c.kind() != ComponentKind::Tee {
            let [_, y0, x1, _] = world_bounds(c);
            let [x, y] = to_px([x1 + 0.6, y0]);
            let _ = writeln!(
                out,
                r#"<text x="{x:.1}" y="{y:.1}" font-size="11" dominant-baseline="hanging" fill="{INK}">{}</text>"#,
                escape(&c.tag)
            );
        }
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
