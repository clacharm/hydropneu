//! Symboles ISO 1219-1 en primitives vectorielles.
//!
//! Chaque symbole est décrit dans son repère local, en pas de grille (x vers
//! la droite, y vers le bas), centré sur la position du composant. Le rendu
//! (egui, SVG, export) applique la rotation, la translation et l'échelle.
//! Aucun dessin n'est repris du logiciel d'origine.

pub mod svg;

use hydropneu_core::{
    Circuit, Command, Component, ComponentKind, Connection, Controls, GridPos, Params, PneuCenter, Rotation, Side,
    TimerMode, ValveCenter, ValvePosition,
};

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
    /// Voyant allumé.
    Lit,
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
    /// Sortie de tige d'un vérin, de 0 (rentrée) à 1 (sortie) ; pour une
    /// charge, celle du vérin qui la porte.
    pub extension: f32,
    /// Coulissement du corps d'un distributeur (repère local, en pas de
    /// grille) : les orifices restent fixes et la case active vient sous les
    /// conduites. 0 : position de repos dessinée (schéma normalisé).
    pub valve_shift: f32,
    /// Partie électrique : contact actionné (bouton appuyé, relais
    /// alimenté, capteur atteint), bobine ou voyant alimenté.
    pub active: bool,
    /// Contact d'un relais temporisé : sens de sa temporisation.
    pub timer: Option<TimerMode>,
}

/// Coulissement qui amène la case active d'un distributeur sous ses orifices
/// (ils sont dessinés sur la case de repos : centre d'un 4/3, case de droite
/// d'un distributeur à deux positions). 0 pour les autres composants.
pub fn valve_shift(params: &Params) -> f32 {
    let cells = cells(params.kind());
    match (cells.get(1), params.active_cell().and_then(|i| cells.get(i))) {
        (Some(rest), Some(active)) => rest - active,
        _ => 0.0,
    }
}

fn translate(prim: &mut Prim, [dx, dy]: V) {
    let mv = |v: &mut V| *v = [v[0] + dx, v[1] + dy];
    match prim {
        Prim::Segment { a, b, .. } => {
            mv(a);
            mv(b);
        }
        Prim::Polyline { pts, .. } | Prim::Polygon { pts, .. } => pts.iter_mut().for_each(mv),
        Prim::Circle { c, .. } => mv(c),
        Prim::Rect { min, max, .. } => {
            mv(min);
            mv(max);
        }
        Prim::Text { pos, .. } => mv(pos),
    }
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

fn rect(min: V, max: V, line: Line, fill: Option<Paint>) -> Prim {
    Prim::Rect { min, max, line, fill }
}

fn polyline(pts: &[V], line: Line) -> Prim {
    Prim::Polyline {
        pts: pts.to_vec(),
        closed: false,
        line,
    }
}

/// Bouts de conduite d'un composant en ligne (entrée en haut, sortie en bas).
fn inline_stubs(half: f32, out: &mut Vec<Prim>) {
    out.push(seg([0.0, -3.0], [0.0, -half], Line::Normal));
    out.push(seg([0.0, half], [0.0, 3.0], Line::Normal));
}

/// Ressort réglable à droite d'un carré de demi-côté 2.
fn adjustable_spring(out: &mut Vec<Prim>) {
    out.push(polyline(
        &[[2.0, 0.0], [2.5, -0.8], [3.0, 0.8], [3.5, -0.8], [4.0, 0.8], [4.5, 0.0]],
        Line::Thin,
    ));
    arrow([2.3, 1.6], [4.4, -1.6], Line::Thin, out);
}

/// Contact électrique vertical (bornes en (0, -3) et (0, 3)) : ouvert (NO)
/// ou fermé (NF) au repos, dessiné dans sa position actionnée si
/// `actuated`. Rend l'abscisse de la lame à mi-hauteur, où s'accroche
/// l'organe de commande.
fn contact(normally_open: bool, actuated: bool, out: &mut Vec<Prim>) -> f32 {
    let closed = actuated == normally_open;
    out.push(seg([0.0, -3.0], [0.0, -1.5], Line::Normal));
    out.push(seg([0.0, 1.5], [0.0, 3.0], Line::Normal));
    if !normally_open {
        // Contact à ouverture : butée tournée vers la lame.
        out.push(seg([0.0, -1.5], [1.0, -1.5], Line::Normal));
    }
    let end = match (closed, normally_open) {
        (true, true) => [0.2, -1.6],
        (true, false) => [1.2, -1.8],
        (false, _) => [-1.3, -1.3],
    };
    out.push(seg([0.0, 1.5], end, Line::Normal));
    end[0] * 1.5 / (1.5 - end[1])
}

/// Commande d'un contact : trait mixte de la lame vers la gauche.
fn contact_link(blade_x: f32, to: f32, out: &mut Vec<Prim>) {
    out.push(seg([blade_x, 0.0], [to, 0.0], Line::Dashed));
}

/// Retard d'un contact : double trait de la lame à un arc, ouvert du côté
/// vers lequel le mouvement est retardé (CEI 60617, « action retardée »).
/// Dessin recoupé sur trois documents publics (symboles CEI 60617 de Maxem,
/// aide AutoCAD Electrical, cours de temporisation du LP Alfred-de-Musset).
fn contact_delay(blade_x: f32, mode: TimerMode, out: &mut Vec<Prim>) {
    use std::f32::consts::PI;
    let (apex, pts) = match mode {
        // « ( » : retard quand la lame part vers la droite (travail).
        TimerMode::OnDelay => (-3.2, arc([-2.2, 0.0], 1.0, PI * 2.0 / 3.0, PI * 4.0 / 3.0)),
        // « ) » : retard quand elle revient vers la gauche (repos).
        TimerMode::OffDelay => (-2.5, arc([-3.5, 0.0], 1.0, -PI / 3.0, PI / 3.0)),
    };
    out.push(polyline(&pts, Line::Normal));
    for y in [-0.25, 0.25] {
        out.push(seg([blade_x, y], [apex, y], Line::Thin));
    }
}

/// Bobine (relais, électroaimant) ou charge rectangulaire entre A1 et A2.
fn coil(active: bool, out: &mut Vec<Prim>) {
    out.push(seg([0.0, -3.0], [0.0, -1.1], Line::Normal));
    out.push(seg([0.0, 1.1], [0.0, 3.0], Line::Normal));
    out.push(rect(
        [-1.8, -1.1],
        [1.8, 1.1],
        Line::Normal,
        Some(if active { Paint::AccentSoft } else { Paint::Background }),
    ));
}

/// Valve de pression à action directe (limiteur, clapet de séquence).
fn pressure_valve(out: &mut Vec<Prim>) {
    inline_stubs(2.0, out);
    out.push(rect([-2.0, -2.0], [2.0, 2.0], Line::Normal, Some(Paint::Background)));
    // Passage normalement fermé : flèche décalée de l'axe des orifices.
    arrow([0.8, -1.4], [0.8, 1.4], Line::Normal, out);
    // Pilotage par la pression d'entrée.
    out.push(polyline(
        &[[0.0, -2.6], [-3.0, -2.6], [-3.0, 0.0], [-2.0, 0.0]],
        Line::Dashed,
    ));
    adjustable_spring(out);
}

/// Étranglement réglable sur l'axe vertical, centré en (0, 0).
fn restriction(out: &mut Vec<Prim>) {
    out.push(seg([0.0, -3.0], [0.0, 3.0], Line::Normal));
    for s in [-1.0_f32, 1.0] {
        out.push(polyline(
            &[[0.9 * s, -1.3], [0.35 * s, -0.45], [0.35 * s, 0.45], [0.9 * s, 1.3]],
            Line::Normal,
        ));
    }
    arrow([-1.5, 1.5], [1.5, -1.5], Line::Thin, out);
}

/// Clapet anti-retour en dérivation à droite (`x` > 0), passant de la
/// sortie vers l'entrée (de bas en haut).
fn bypass_check_valve(x: f32, y: f32, out: &mut Vec<Prim>) {
    out.push(polyline(&[[0.0, -y], [x, -y], [x, y], [0.0, y]], Line::Normal));
    // Siège en V ouvert vers le haut, bille posée dessus.
    out.push(polyline(&[[x - 0.9, -0.2], [x, 0.8], [x + 0.9, -0.2]], Line::Normal));
    out.push(Prim::Circle {
        c: [x, -0.35],
        r: 0.6,
        line: Line::Normal,
        fill: Some(Paint::Background),
    });
}

/// Orifice obturé (trait et butée), de `edge` vers l'intérieur de la case.
fn blocked(x: f32, edge: f32, out: &mut Vec<Prim>) {
    let inner = edge - edge.signum();
    out.push(seg([x, edge], [x, inner], Line::Normal));
    out.push(seg([x - 0.6, inner], [x + 0.6, inner], Line::Normal));
}

fn cell(x0: f32, active: bool) -> Prim {
    rect(
        [x0, -2.0],
        [x0 + 6.0, 2.0],
        Line::Normal,
        Some(if active { Paint::AccentSoft } else { Paint::Background }),
    )
}

/// Points d'un arc de cercle (angles en radians, y vers le bas).
fn arc(c: V, r: f32, from: f32, to: f32) -> Vec<V> {
    (0..=8)
        .map(|i| {
            let a = from + (to - from) * i as f32 / 8.0;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// Ressort horizontal partant du bord `x` vers l'extérieur (`s` = ±1).
fn spring(x: f32, s: f32, y: f32, out: &mut Vec<Prim>) {
    let pts: Vec<V> = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5]
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let dy = match i {
                0 | 5 => 0.0,
                i if i % 2 == 1 => -0.7,
                _ => 0.7,
            };
            [x + s * d, y + dy]
        })
        .collect();
    out.push(polyline(&pts, Line::Thin));
}

/// Commande d'un côté de distributeur, du bord `x` vers l'extérieur (`s` = ±1).
/// `air` : pilotage pneumatique (triangle ouvert).
fn command(cmd: Command, x: f32, s: f32, y: f32, air: bool, out: &mut Vec<Prim>) {
    let at = |d: f32, dy: f32| [x + s * d, y + dy];
    match cmd {
        Command::None => {}
        Command::Lever => {
            out.push(seg(at(0.0, 0.0), at(1.5, 0.0), Line::Normal));
            out.push(seg(at(1.5, 0.0), at(2.5, -1.2), Line::Normal));
        }
        Command::PushButton => {
            out.push(seg(at(0.0, 0.0), at(1.4, 0.0), Line::Normal));
            // Tête bombée vers l'extérieur.
            let c = at(1.4, 0.0);
            let (from, to) = if s > 0.0 {
                (-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2)
            } else {
                (std::f32::consts::FRAC_PI_2, 3.0 * std::f32::consts::FRAC_PI_2)
            };
            out.push(polyline(&arc(c, 0.8, from, to), Line::Normal));
            out.push(seg(at(1.4, -0.8), at(1.4, 0.8), Line::Normal));
        }
        Command::Pedal => {
            out.push(seg(at(0.0, 0.0), at(1.2, 0.0), Line::Normal));
            out.push(seg(at(1.2, 1.0), at(2.6, -1.0), Line::Normal));
            out.push(seg(at(1.2, 1.0), at(1.8, 1.0), Line::Normal));
        }
        Command::Roller => {
            out.push(seg(at(0.0, 0.0), at(1.3, 0.0), Line::Normal));
            out.push(Prim::Circle {
                c: at(1.9, 0.0),
                r: 0.6,
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
        }
        Command::Solenoid => {
            let (a, b) = (at(0.0, -0.9), at(1.8, 0.9));
            out.push(rect(
                [a[0].min(b[0]), a[1]],
                [a[0].max(b[0]), b[1]],
                Line::Normal,
                Some(Paint::Background),
            ));
            out.push(seg(at(0.3, 0.9), at(1.5, -0.9), Line::Normal));
        }
        Command::Pilot => {
            out.push(seg(at(COMMAND_W, 0.0), at(0.9, 0.0), Line::Dashed));
            let pts = vec![at(0.0, 0.0), at(0.9, -0.5), at(0.9, 0.5)];
            if air {
                out.push(Prim::Polygon {
                    pts: pts.clone(),
                    fill: Paint::Background,
                });
                out.push(Prim::Polyline {
                    pts,
                    closed: true,
                    line: Line::Thin,
                });
            } else {
                out.push(Prim::Polygon { pts, fill: Paint::Ink });
            }
        }
    }
}

/// Un côté de distributeur : commande et ressort ; empilés s'il y a les deux
/// (un pilotage reste sur l'axe, en face de son orifice).
fn side(sd: Side, x: f32, s: f32, air: bool, out: &mut Vec<Prim>) {
    match (sd.command, sd.spring) {
        (Command::None, false) => {}
        (Command::None, true) => spring(x, s, 0.0, out),
        (cmd, false) => command(cmd, x, s, 0.0, air, out),
        (Command::Pilot, true) => {
            command(Command::Pilot, x, s, 0.0, air, out);
            spring(x, s, 1.3, out);
        }
        (cmd, true) => {
            command(cmd, x, s, -0.9, air, out);
            spring(x, s, 1.1, out);
        }
    }
}

fn controls(c: &Controls, left: f32, right: f32, out: &mut Vec<Prim>) {
    side(c.left, left, -1.0, false, out);
    side(c.right, right, 1.0, false, out);
}

fn air_controls(c: &Controls, out: &mut Vec<Prim>) {
    side(c.left, -6.0, -1.0, true, out);
    side(c.right, 6.0, 1.0, true, out);
}

/// Cases d'un distributeur 3/2 : orifices 2 (ou A) en (1, -2), 1 (ou P) en
/// (1, 2), 3 (ou T) en (5, 2) sur la case de repos (à droite).
fn valve32_cells(normally_open: bool, actuated: bool, out: &mut Vec<Prim>) {
    out.push(cell(-6.0, actuated));
    out.push(cell(0.0, !actuated));
    let (pa, at) = if normally_open { (1.0, -5.0) } else { (-5.0, 1.0) };
    // Case 1→2 (alimentation vers l'utilisation, échappement obturé).
    arrow([pa, 1.6], [pa, -1.6], Line::Normal, out);
    blocked(pa + 4.0, 2.0, out);
    // Case 2→3 (utilisation à l'échappement, alimentation obturée).
    arrow([at, -1.6], [at + 4.0, 1.6], Line::Normal, out);
    blocked(at, 2.0, out);
}

/// Cercle de rayon `r` (centre `c`) au fond masquant.
fn disc(c: V, r: f32, line: Line) -> Prim {
    Prim::Circle {
        c,
        r,
        line,
        fill: Some(Paint::Background),
    }
}

/// Triangle ouvert (énergie pneumatique) de pointe `tip`, de base à `base`
/// le long de l'axe vertical, demi-largeur 0,6.
fn open_triangle(tip: V, base_y: f32, out: &mut Vec<Prim>) {
    let pts = vec![tip, [tip[0] - 0.6, base_y], [tip[0] + 0.6, base_y]];
    out.push(Prim::Polygon {
        pts: pts.clone(),
        fill: Paint::Background,
    });
    out.push(Prim::Polyline {
        pts,
        closed: true,
        line: Line::Thin,
    });
}

/// Symbole d'un composant avec ses échappements laissés libres (triangle
/// ouvert sous l'orifice, ISO 1219) ; `connected` dit si un orifice est relié.
pub fn symbol_in(params: &Params, dynamic: Dynamic, connected: impl Fn(&str) -> bool) -> Vec<Prim> {
    let mut out = symbol(params, dynamic);
    let kind = params.kind();
    for p in kind.ports().iter().filter(|p| p.vent && !connected(p.id)) {
        if let Some([x, y]) = port_offset(kind, p.id) {
            out.push(seg([x, y], [x, y + 0.5], Line::Normal));
            open_triangle([x, y + 1.6], y + 0.5, &mut out);
        }
    }
    out
}

/// Symbole d'un composant du schéma (échappements libres compris).
/// Repère affiché d'un composant : un contact de relais porte celui de son
/// relais (K1), comme sur un schéma électrique.
pub fn shown_tag(circuit: &Circuit, c: &Component) -> String {
    match c.params {
        Params::RelayContact { relay: Some(k), .. } => {
            circuit.component(k).map_or_else(|| c.tag.clone(), |k| k.tag.clone())
        }
        // Durée réglée à côté du repère : « KT1 · 3 s ».
        Params::TimerCoil { delay_s, .. } => {
            format!("{} · {} s", c.tag, delay_text(delay_s))
        }
        _ => c.tag.clone(),
    }
}

/// Durée en secondes, au centième, sans zéro inutile : « 3 », « 0,25 ».
pub fn delay_text(delay_s: f64) -> String {
    let s = format!("{delay_s:.2}");
    s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

/// Bord gauche du dessin d'un contact temporisé, au-delà de son cadre.
pub const DELAY_MARK_X: f32 = -3.4;

/// Temporisation d'un contact : celle du relais qu'il désigne.
pub fn contact_timer(circuit: &Circuit, c: &Component) -> Option<TimerMode> {
    let Params::RelayContact { relay: Some(k), .. } = c.params else {
        return None;
    };
    match circuit.component(k)?.params {
        Params::TimerCoil { mode, .. } => Some(mode),
        _ => None,
    }
}

pub fn component_symbol(circuit: &Circuit, c: &Component, dynamic: Dynamic) -> Vec<Prim> {
    let dynamic = Dynamic {
        timer: contact_timer(circuit, c),
        ..dynamic
    };
    symbol_in(&c.params, dynamic, |port| {
        circuit.is_connected(&hydropneu_core::PortRef::new(c.id, port))
    })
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
        Params::ThermalEngine { .. } => {
            out.push(rect([-3.0, -3.0], [3.0, 3.0], Line::Normal, Some(Paint::Background)));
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
        Params::VariablePump { compensated, .. } => {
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
            // Cylindrée variable : flèche oblique au travers.
            arrow([-2.8, 2.8], [2.8, -2.8], Line::Thin, &mut out);
            if *compensated {
                // Compensateur de pression : ressort réglé par la pression
                // de refoulement.
                spring(3.0, 1.0, 0.0, &mut out);
                out.push(polyline(&[[0.9, -2.85], [5.5, -2.85], [5.5, -0.9]], Line::Dashed));
            }
        }
        Params::CounterbalanceValve { .. } => {
            inline_stubs(2.0, &mut out);
            out.push(rect([-2.0, -2.0], [2.0, 2.0], Line::Normal, Some(Paint::Background)));
            arrow([0.8, -1.4], [0.8, 1.4], Line::Normal, &mut out);
            // Pilotage interne (pression de la charge) et externe (X).
            out.push(polyline(&[[0.0, -2.6], [-1.2, -2.6], [-1.2, -2.0]], Line::Dashed));
            out.push(seg([-3.0, 0.0], [-2.0, 0.0], Line::Dashed));
            adjustable_spring(&mut out);
            // Clapet libre vers le vérin.
            bypass_check_valve(6.6, 2.6, &mut out);
        }
        Params::ShutoffValve { opening_pct, .. } => {
            inline_stubs(1.8, &mut out);
            let fill = if *opening_pct <= 0.0 {
                Paint::Ink
            } else {
                Paint::Background
            };
            for sy in [-1.0_f32, 1.0] {
                let pts = vec![[-1.2, 1.8 * sy], [1.2, 1.8 * sy], [0.0, 0.0]];
                out.push(Prim::Polygon { pts: pts.clone(), fill });
                out.push(Prim::Polyline {
                    pts,
                    closed: true,
                    line: Line::Normal,
                });
            }
            // Volant de manœuvre.
            out.push(seg([0.0, 0.0], [2.2, 0.0], Line::Normal));
            out.push(seg([2.2, -1.0], [2.2, 1.0], Line::Normal));
        }
        Params::FlowDivider { .. } => {
            out.push(rect([-3.0, -2.0], [3.0, 2.0], Line::Normal, Some(Paint::Background)));
            out.push(seg([0.0, 3.0], [0.0, 0.8], Line::Normal));
            out.push(seg([-2.0, 0.8], [2.0, 0.8], Line::Normal));
            for x in [-2.0_f32, 2.0] {
                out.push(seg([x, -2.0], [x, -3.0], Line::Normal));
                // Étranglement et sens du débit dans chaque branche.
                out.push(polyline(
                    &[[x - 0.7, 0.3], [x - 0.3, -0.2], [x - 0.7, -0.7]],
                    Line::Thin,
                ));
                out.push(polyline(
                    &[[x + 0.7, 0.3], [x + 0.3, -0.2], [x + 0.7, -0.7]],
                    Line::Thin,
                ));
                arrow([x, 0.8], [x, -2.0], Line::Normal, &mut out);
            }
        }
        Params::RotaryActuator { .. } => {
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 3.0,
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            for x in [-2.0_f32, 2.0] {
                out.push(seg([x, 2.24], [x, 3.0], Line::Normal));
            }
            // Rotation limitée : arc fléché aux deux bouts.
            let pts = arc([0.0, 0.0], 2.2, -2.6, -0.54);
            out.push(polyline(&pts, Line::Thin));
            for (tip, back) in [(pts[0], pts[1]), (pts[8], pts[7])] {
                arrow(back, tip, Line::Thin, &mut out);
            }
            // Palette : sa position suit l'angle (0 à gauche, 1 à droite).
            let a = std::f32::consts::PI * (1.0 + dynamic.extension.clamp(0.0, 1.0));
            out.push(seg([0.0, 0.0], [1.6 * a.cos(), 1.6 * a.sin()], Line::Normal));
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 0.35,
                line: Line::Thin,
                fill: Some(Paint::Ink),
            });
        }
        Params::PowerSupply => {
            out.push(seg([0.0, -3.0], [0.0, -2.0], Line::Normal));
            out.push(seg([0.0, 2.0], [0.0, 3.0], Line::Normal));
            out.push(rect([-2.2, -2.0], [2.2, 2.0], Line::Normal, Some(Paint::Background)));
            out.push(Prim::Text {
                pos: [0.0, 0.0],
                text: "24 V",
                size: 1.3,
            });
            out.push(Prim::Text {
                pos: [-1.3, -1.2],
                text: "+",
                size: 1.1,
            });
            out.push(Prim::Text {
                pos: [-1.3, 1.2],
                text: "−",
                size: 1.1,
            });
        }
        Params::ManualSwitch {
            normally_open,
            latching,
            ..
        } => {
            let x = contact(*normally_open, dynamic.active, &mut out);
            contact_link(x, -3.2, &mut out);
            if *latching {
                // Interrupteur : levier à accrochage.
                out.push(seg([-3.2, 0.0], [-3.9, -0.9], Line::Normal));
                out.push(polyline(&[[-2.4, -0.5], [-2.0, 0.0], [-2.4, 0.5]], Line::Thin));
            } else {
                // Bouton-poussoir.
                out.push(polyline(
                    &[[-3.7, -0.9], [-3.2, -0.9], [-3.2, 0.9], [-3.7, 0.9]],
                    Line::Normal,
                ));
            }
        }
        Params::RelayContact { normally_open, .. } => {
            let x = contact(*normally_open, dynamic.active, &mut out);
            if let Some(mode) = dynamic.timer {
                contact_delay(x, mode, &mut out);
            }
        }
        Params::LimitSwitch { normally_open, .. } => {
            let x = contact(*normally_open, dynamic.active, &mut out);
            contact_link(x, -2.6, &mut out);
            out.push(Prim::Circle {
                c: [-3.2, 0.0],
                r: 0.6,
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
        }
        Params::PressureSwitch { normally_open, .. } => {
            let x = contact(*normally_open, dynamic.active, &mut out);
            contact_link(x, -2.4, &mut out);
            out.push(rect([-3.6, -0.8], [-2.4, 0.8], Line::Normal, Some(Paint::Background)));
            out.push(Prim::Text {
                pos: [-3.0, 0.0],
                text: "p",
                size: 1.1,
            });
            out.push(seg([-4.5, 0.0], [-3.6, 0.0], Line::Normal));
        }
        Params::RelayCoil => coil(dynamic.active, &mut out),
        Params::TimerCoil { mode, .. } => {
            coil(dynamic.active, &mut out);
            // Case barrée d'une croix : retard à l'enclenchement ; case
            // noire : retard au déclenchement (CEI 60617, mêmes documents que
            // `contact_delay`).
            match mode {
                TimerMode::OnDelay => {
                    out.push(seg([-0.9, -1.1], [-0.9, 1.1], Line::Normal));
                    out.push(seg([-1.8, -1.1], [-0.9, 1.1], Line::Thin));
                    out.push(seg([-1.8, 1.1], [-0.9, -1.1], Line::Thin));
                }
                TimerMode::OffDelay => out.push(rect([-1.8, -1.1], [-0.9, 1.1], Line::Normal, Some(Paint::Ink))),
            }
        }
        Params::SolenoidCoil { .. } => {
            coil(dynamic.active, &mut out);
            out.push(seg([-1.8, 1.1], [1.8, -1.1], Line::Thin));
        }
        Params::Lamp => {
            out.push(seg([0.0, -3.0], [0.0, -1.4], Line::Normal));
            out.push(seg([0.0, 1.4], [0.0, 3.0], Line::Normal));
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 1.4,
                line: Line::Normal,
                fill: Some(if dynamic.active { Paint::Lit } else { Paint::Background }),
            });
            out.push(seg([-0.99, -0.99], [0.99, 0.99], Line::Thin));
            out.push(seg([-0.99, 0.99], [0.99, -0.99], Line::Thin));
        }
        Params::HydraulicMotor { .. } => {
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 3.0,
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            // Triangles pointés vers l'intérieur : récepteur, deux sens.
            out.push(Prim::Polygon {
                pts: vec![[0.0, -1.2], [-1.2, -2.75], [1.2, -2.75]],
                fill: Paint::Ink,
            });
            out.push(Prim::Polygon {
                pts: vec![[0.0, 1.2], [-1.2, 2.75], [1.2, 2.75]],
                fill: Paint::Ink,
            });
            // Arbre de sortie.
            out.push(seg([3.0, -0.25], [4.5, -0.25], Line::Thin));
            out.push(seg([3.0, 0.25], [4.5, 0.25], Line::Thin));
        }
        Params::Tank => {
            out.push(polyline(
                &[[-2.5, 0.6], [-2.5, 2.5], [2.5, 2.5], [2.5, 0.6]],
                Line::Normal,
            ));
            out.push(seg([0.0, 0.0], [0.0, 1.8], Line::Normal));
        }
        Params::Accumulator { .. } => {
            out.push(seg([0.0, 0.0], [0.0, -1.0], Line::Normal));
            let mut capsule = arc([0.0, -2.6], 1.6, 0.0, std::f32::consts::PI);
            capsule.extend(arc([0.0, -5.4], 1.6, std::f32::consts::PI, 2.0 * std::f32::consts::PI));
            out.push(Prim::Polygon {
                pts: capsule.clone(),
                fill: Paint::Background,
            });
            out.push(Prim::Polyline {
                pts: capsule,
                closed: true,
                line: Line::Normal,
            });
            // Séparateur gaz / huile.
            out.push(seg([-1.6, -4.0], [1.6, -4.0], Line::Normal));
            out.push(Prim::Polygon {
                pts: vec![[0.0, -6.4], [-0.6, -5.5], [0.6, -5.5]],
                fill: Paint::Ink,
            });
        }
        Params::SingleActingCylinder { load_mass_kg, .. } | Params::PneuSingleActingCylinder { load_mass_kg, .. } => {
            let piston_y = cylinder(dynamic, *load_mass_kg, &mut out);
            // Ressort de rappel dans la chambre côté tige (de l'aération au piston).
            let top = -8.0;
            let n = 6;
            let pts: Vec<V> = (0..=n)
                .map(|i| {
                    let y = top + (piston_y - 0.5 - top) * i as f32 / n as f32;
                    let x = if i == 0 || i == n {
                        0.0
                    } else if i % 2 == 1 {
                        -1.5
                    } else {
                        1.5
                    };
                    [x, y]
                })
                .collect();
            out.push(polyline(&pts, Line::Thin));
        }
        Params::DoubleActingCylinder {
            load_mass_kg,
            cushioned,
            ..
        }
        | Params::PneuDoubleActingCylinder {
            load_mass_kg,
            cushioned,
            ..
        } => {
            cylinder(dynamic, *load_mass_kg, &mut out);
            if *cushioned {
                for y in [-8.0_f32, 8.0] {
                    let inner = y - y.signum() * 1.4;
                    out.push(rect([-0.9, inner.min(y)], [0.9, inner.max(y)], Line::Thin, None));
                }
            }
        }
        Params::DoubleRodCylinder { load_mass_kg, .. } => {
            let piston_y = cylinder(dynamic, *load_mass_kg, &mut out);
            out.push(rect(
                [-0.5, piston_y + 0.5],
                [0.5, piston_y + 14.5],
                Line::Normal,
                Some(Paint::Background),
            ));
            // Le corps repasse par-dessus la tige basse.
            out.push(rect([-2.0, piston_y + 0.5], [2.0, 8.0], Line::Normal, None));
        }
        Params::Valve22 {
            normally_open,
            actuated,
            controls: c,
        } => {
            out.push(cell(-6.0, *actuated));
            out.push(cell(0.0, !*actuated));
            // Case de droite (repos) : orifices à x = 3.
            let (open_x, closed_x) = if *normally_open { (3.0, -3.0) } else { (-3.0, 3.0) };
            arrow([open_x, 1.6], [open_x, -1.6], Line::Normal, &mut out);
            blocked(closed_x, 2.0, &mut out);
            blocked(closed_x, -2.0, &mut out);
            controls(c, -6.0, 6.0, &mut out);
        }
        Params::Valve32 {
            normally_open,
            actuated,
            controls: c,
        } => {
            valve32_cells(*normally_open, *actuated, &mut out);
            controls(c, -6.0, 6.0, &mut out);
        }
        Params::PneuValve32 {
            normally_open,
            actuated,
            controls: c,
            cam,
        } => {
            valve32_cells(*normally_open, *actuated, &mut out);
            air_controls(c, &mut out);
            // Galet escamotable : levier articulé, marqué d'un trait oblique
            // sur la tige du galet.
            if cam.is_some_and(|k| k.one_way) && c.left.command == Command::Roller {
                out.push(seg([-6.3, 0.8], [-7.1, -0.8], Line::Normal));
            }
        }
        Params::PneuValve52 {
            actuated, controls: c, ..
        } => {
            out.push(cell(-6.0, *actuated));
            out.push(cell(0.0, !*actuated));
            // Case de repos (droite) : 1→2, 4→5, 3 obturé. Orifices : 4 (1, -2),
            // 2 (5, -2), 5 (1, 2), 1 (3, 2), 3 (5, 2).
            arrow([3.0, 1.6], [5.0, -1.6], Line::Normal, &mut out);
            arrow([1.0, -1.6], [1.0, 1.6], Line::Normal, &mut out);
            blocked(5.0, 2.0, &mut out);
            // Case actionnée (gauche) : 1→4, 2→3, 5 obturé.
            arrow([-3.0, 1.6], [-5.0, -1.6], Line::Normal, &mut out);
            arrow([-1.0, -1.6], [-1.0, 1.6], Line::Normal, &mut out);
            blocked(-5.0, 2.0, &mut out);
            air_controls(c, &mut out);
        }
        Params::PneuValve53 {
            center,
            position,
            controls: c,
        } => {
            for (x0, p) in [-9.0, -3.0, 3.0].into_iter().zip(ValvePosition::ALL) {
                out.push(cell(x0, p == *position));
            }
            // Gauche : 1→4, 2→3, 5 obturé ; droite : 1→2, 4→5, 3 obturé.
            arrow([-6.0, 1.6], [-8.0, -1.6], Line::Normal, &mut out);
            arrow([-4.0, -1.6], [-4.0, 1.6], Line::Normal, &mut out);
            blocked(-8.0, 2.0, &mut out);
            arrow([6.0, 1.6], [8.0, -1.6], Line::Normal, &mut out);
            arrow([4.0, -1.6], [4.0, 1.6], Line::Normal, &mut out);
            blocked(8.0, 2.0, &mut out);
            // Centre : 4 (-2, -2), 2 (2, -2), 5 (-2, 2), 1 (0, 2), 3 (2, 2).
            match center {
                PneuCenter::Closed => {
                    for (x, edge) in [(-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (0.0, 2.0), (2.0, 2.0)] {
                        blocked(x, edge, &mut out);
                    }
                }
                PneuCenter::Exhaust => {
                    arrow([-2.0, -1.6], [-2.0, 1.6], Line::Normal, &mut out);
                    arrow([2.0, -1.6], [2.0, 1.6], Line::Normal, &mut out);
                    blocked(0.0, 2.0, &mut out);
                }
                PneuCenter::Pressure => {
                    arrow([0.0, 1.6], [-2.0, -1.6], Line::Normal, &mut out);
                    arrow([0.0, 1.6], [2.0, -1.6], Line::Normal, &mut out);
                    blocked(-2.0, 2.0, &mut out);
                    blocked(2.0, 2.0, &mut out);
                }
            }
            side(c.left, -9.0, -1.0, true, &mut out);
            side(c.right, 9.0, 1.0, true, &mut out);
        }
        Params::AirTank { .. } => {
            // Réservoir couché, orifice dessus.
            out.push(seg([0.0, -3.0], [0.0, -1.6], Line::Normal));
            let mut pts = arc(
                [-1.6, 0.0],
                1.6,
                std::f32::consts::FRAC_PI_2,
                1.5 * std::f32::consts::PI,
            );
            pts.extend(arc(
                [1.6, 0.0],
                1.6,
                -std::f32::consts::FRAC_PI_2,
                std::f32::consts::FRAC_PI_2,
            ));
            out.push(Prim::Polyline {
                pts,
                closed: true,
                line: Line::Normal,
            });
        }
        Params::QuickExhaust => {
            // Boîtier, membrane (bille) au centre ; 2 dessus vers le vérin,
            // 1 et 3 dessous.
            out.push(seg([0.0, -3.0], [0.0, -1.2], Line::Normal));
            out.push(seg([-1.2, 1.2], [-1.2, 3.0], Line::Normal));
            out.push(seg([1.2, 1.2], [1.2, 3.0], Line::Normal));
            out.push(rect([-2.0, -1.2], [2.0, 1.2], Line::Normal, Some(Paint::Background)));
            out.push(polyline(
                &[[-1.2, 1.2], [-0.5, 0.0], [0.5, 0.0], [1.2, 1.2]],
                Line::Thin,
            ));
            out.push(disc([0.0, -0.4], 0.45, Line::Thin));
            arrow([0.0, -1.0], [1.0, 0.9], Line::Thin, &mut out);
        }
        Params::VacuumGenerator => {
            // Venturi entre 1 et 3, aspiration 2 au col.
            out.push(seg([-1.5, 1.5], [-1.5, 3.0], Line::Normal));
            out.push(seg([1.5, 1.5], [1.5, 3.0], Line::Normal));
            out.push(seg([0.0, -3.0], [0.0, -1.5], Line::Normal));
            out.push(rect([-2.5, -1.5], [2.5, 1.5], Line::Normal, Some(Paint::Background)));
            out.push(polyline(
                &[[-1.5, 1.5], [-1.5, 0.6], [0.0, 0.15], [1.5, 0.6], [1.5, 1.5]],
                Line::Thin,
            ));
            out.push(polyline(
                &[[-2.0, 1.5], [-2.0, 0.1], [0.0, -0.45], [2.0, 0.1], [2.0, 1.5]],
                Line::Thin,
            ));
            out.push(seg([0.0, -0.45], [0.0, -1.5], Line::Thin));
            open_triangle([0.0, -0.9], -1.5, &mut out);
        }
        Params::SuctionCup { .. } => {
            // Cloche ouverte vers le bas, pièce dessous.
            out.push(seg([0.0, -3.0], [0.0, -1.2], Line::Normal));
            out.push(polyline(
                &[
                    [-0.5, -1.2],
                    [-0.5, -0.4],
                    [-2.0, 0.8],
                    [2.0, 0.8],
                    [0.5, -0.4],
                    [0.5, -1.2],
                ],
                Line::Normal,
            ));
            out.push(rect([-2.5, 1.0], [2.5, 2.0], Line::Thin, Some(Paint::Background)));
        }
        Params::AirSource { .. } => {
            out.push(seg([0.0, -3.0], [0.0, -1.6], Line::Normal));
            out.push(disc([0.0, 0.0], 1.6, Line::Normal));
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 0.35,
                line: Line::Thin,
                fill: Some(Paint::Ink),
            });
        }
        Params::AirServiceUnit { .. } => {
            // Symbole simplifié : boîtier, filtre, régulateur réglable, manomètre.
            inline_stubs(2.0, &mut out);
            out.push(rect([-2.0, -2.0], [2.0, 2.0], Line::Normal, Some(Paint::Background)));
            let diamond = vec![[0.0, -1.3], [1.3, 0.0], [0.0, 1.3], [-1.3, 0.0]];
            out.push(Prim::Polyline {
                pts: diamond,
                closed: true,
                line: Line::Thin,
            });
            out.push(seg([-1.3, 0.0], [1.3, 0.0], Line::Dashed));
            arrow([-1.6, 1.6], [1.6, -1.6], Line::Thin, &mut out);
            out.push(seg([2.0, 0.0], [2.6, 0.0], Line::Thin));
            out.push(disc([3.4, 0.0], 0.8, Line::Thin));
            arrow([2.95, 0.45], [3.85, -0.45], Line::Thin, &mut out);
        }
        Params::PneuThrottle { .. } => restriction(&mut out),
        Params::Load { law, .. } => {
            load_block(law, &mut out);
            out.iter_mut().for_each(|p| translate(p, load_shift(dynamic.extension)));
        }
        Params::Tachometer { .. } => {
            // Cadran « n » et l'arbre mesuré, flèche de rotation.
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 1.8,
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            out.push(Prim::Text {
                pos: [0.0, 0.0],
                text: "n",
                size: 2.2,
            });
            out.push(seg([0.0, 1.8], [0.0, 2.8], Line::Normal));
            out.push(seg([-0.25, 1.8], [-0.25, 2.8], Line::Thin));
            out.push(seg([0.25, 1.8], [0.25, 2.8], Line::Thin));
        }
        Params::Wattmeter => {
            // Cadran « W » traversé par la conduite.
            inline_stubs(1.8, &mut out);
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 1.8,
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            out.push(Prim::Text {
                pos: [0.0, 0.0],
                text: "W",
                size: 2.0,
            });
        }
        Params::PneuFlowRestrictor { .. } => {
            restriction(&mut out);
            bypass_check_valve(3.2, 2.4, &mut out);
        }
        Params::ShuttleValve | Params::TwoPressureValve => {
            // Entrées a et b aux extrémités, sortie au milieu du dessus.
            out.push(seg([-3.0, 0.0], [-2.0, 0.0], Line::Normal));
            out.push(seg([2.0, 0.0], [3.0, 0.0], Line::Normal));
            out.push(seg([0.0, -2.0], [0.0, -1.2], Line::Normal));
            out.push(rect([-2.0, -1.2], [2.0, 1.2], Line::Normal, Some(Paint::Background)));
            for s in [-1.0_f32, 1.0] {
                // Sièges en V ouverts vers le centre.
                out.push(polyline(
                    &[[1.0 * s, -0.9], [1.6 * s, 0.0], [1.0 * s, 0.9]],
                    Line::Normal,
                ));
            }
            if matches!(params, Params::ShuttleValve) {
                // OU : une bille qui ferme l'entrée la plus faible.
                out.push(disc([0.0, 0.0], 0.6, Line::Normal));
            } else {
                // ET : deux clapets reliés, l'entrée seule ferme son propre passage.
                out.push(rect([-1.0, -0.45], [1.0, 0.45], Line::Normal, Some(Paint::Background)));
            }
        }
        Params::Silencer => {
            out.push(seg([0.0, 0.0], [0.0, 0.6], Line::Normal));
            out.push(rect([-1.0, 0.6], [1.0, 2.6], Line::Normal, Some(Paint::Background)));
            for x in [-0.5_f32, 0.0, 0.5] {
                out.push(seg([x, 0.9], [x, 2.3], Line::Thin));
            }
        }
        Params::Valve42 { actuated, controls: c } => {
            out.push(cell(-6.0, *actuated));
            out.push(cell(0.0, !*actuated));
            // Case de gauche : P→A, B→T ; de droite (repos) : P→B, A→T.
            arrow([-5.0, 1.6], [-5.0, -1.6], Line::Normal, &mut out);
            arrow([-1.0, -1.6], [-1.0, 1.6], Line::Normal, &mut out);
            arrow([1.0, 1.6], [5.0, -1.6], Line::Normal, &mut out);
            arrow([1.0, -1.6], [5.0, 1.6], Line::Normal, &mut out);
            controls(c, -6.0, 6.0, &mut out);
        }
        Params::Valve43 {
            center,
            position,
            controls: c,
        } => {
            valve43(*center, *position, &mut out);
            controls(c, -9.0, 9.0, &mut out);
        }
        Params::CheckValve { .. } => {
            out.push(seg([0.0, -3.0], [0.0, -0.8], Line::Normal));
            out.push(seg([0.0, 0.95], [0.0, 3.0], Line::Normal));
            check(&mut out);
        }
        Params::PilotCheckValve { .. } => {
            out.push(seg([0.0, -3.0], [0.0, -0.8], Line::Normal));
            out.push(seg([0.0, 0.95], [0.0, 3.0], Line::Normal));
            check(&mut out);
            // Pilotage X : déverrouille le clapet.
            out.push(polyline(&[[-3.0, 0.0], [-1.6, 0.0], [-0.6, 0.35]], Line::Dashed));
        }
        Params::ReliefValve { .. } => pressure_valve(&mut out),
        Params::SequenceValve { .. } => {
            pressure_valve(&mut out);
            // Drain extérieur.
            out.push(polyline(&[[-1.2, 2.0], [-1.2, 3.0], [-2.4, 3.0]], Line::Dashed));
        }
        Params::PressureReducingValve { .. } => {
            inline_stubs(2.0, &mut out);
            out.push(rect([-2.0, -2.0], [2.0, 2.0], Line::Normal, Some(Paint::Background)));
            // Normalement ouvert : passage sur l'axe.
            arrow([0.0, -1.4], [0.0, 1.4], Line::Normal, &mut out);
            // Pilotage par la pression de sortie.
            out.push(polyline(
                &[[0.0, 2.6], [-3.0, 2.6], [-3.0, 0.0], [-2.0, 0.0]],
                Line::Dashed,
            ));
            adjustable_spring(&mut out);
        }
        Params::Throttle { .. } => restriction(&mut out),
        Params::FlowRestrictor { .. } => {
            restriction(&mut out);
            bypass_check_valve(3.2, 2.4, &mut out);
        }
        Params::FlowRegulator { .. } => {
            out.push(rect([-2.2, -2.2], [2.0, 2.2], Line::Normal, Some(Paint::Background)));
            restriction(&mut out);
            // Balance de pression : flèche verticale dans le boîtier.
            arrow([-1.4, 1.4], [-1.4, -1.4], Line::Thin, &mut out);
            bypass_check_valve(3.6, 2.7, &mut out);
        }
        Params::Filter { .. } => {
            inline_stubs(2.0, &mut out);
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
        Params::PressureGauge => {
            // Cadran sur une tige, aiguille en flèche oblique (ISO 1219).
            out.push(seg([0.0, 2.0], [0.0, 0.2], Line::Normal));
            out.push(Prim::Circle {
                c: [0.0, -1.4],
                r: 1.6,
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            arrow([-0.9, -0.4], [0.9, -2.5], Line::Thin, &mut out);
        }
        Params::FlowMeter => {
            // Cadran traversé par la conduite, aiguille en flèche oblique.
            inline_stubs(1.6, &mut out);
            out.push(Prim::Circle {
                c: [0.0, 0.0],
                r: 1.6,
                line: Line::Normal,
                fill: Some(Paint::Background),
            });
            out.push(seg([0.0, -1.6], [0.0, 1.6], Line::Thin));
            arrow([-1.0, 1.0], [1.0, -1.0], Line::Thin, &mut out);
        }
    }
    if dynamic.valve_shift != 0.0 && !cells(params.kind()).is_empty() {
        out.iter_mut().for_each(|p| translate(p, [dynamic.valve_shift, 0.0]));
        // Les orifices de pilotage restent en place : la ligne s'allonge.
        if let Some(c) = params.controls().filter(|_| params.pilot_ports().is_some()) {
            let cs = cells(params.kind());
            let (left, right) = (cs[0] - COMMAND_W, cs[cs.len() - 1] + 6.0 + COMMAND_W);
            for (sd, x) in [(c.left, left), (c.right, right)] {
                if sd.command == Command::Pilot {
                    out.push(seg([x, 0.0], [x + dynamic.valve_shift, 0.0], Line::Dashed));
                }
            }
        }
    }
    out
}

/// Corps, tige et piston d'un vérin vertical (tige vers le haut) ; masse
/// éventuelle en bout de tige. Rend l'ordonnée du piston.
/// Déplacement d'une charge (repère local) quand sa tige sort.
pub fn load_shift(extension: f32) -> V {
    [0.0, -12.0 * extension.clamp(0.0, 1.0)]
}

/// Bloc de charge : la tige pousse la face du bas (y = 2,5).
fn load_block(law: &hydropneu_core::LoadLaw, out: &mut Vec<Prim>) {
    use hydropneu_core::LoadLaw as L;
    out.push(rect([-3.0, -2.5], [3.0, 2.5], Line::Normal, Some(Paint::Background)));
    let text = |pos, text| Prim::Text { pos, text, size: 2.2 };
    match law {
        L::Mass { .. } => out.push(text([0.0, 0.0], "m")),
        L::Constant { force_n } => {
            let (a, b) = if *force_n < 0.0 { (1.7, -1.7) } else { (-1.7, 1.7) };
            arrow([-1.3, a], [-1.3, b], Line::Normal, out);
            out.push(text([1.0, 0.0], "F"));
        }
        L::Spring { .. } => {
            let zigzag: Vec<V> = (0..=8)
                .map(|i| {
                    let x = [0.0, 1.2, 0.0, -1.2][i % 4];
                    [x, 2.0 - 0.5 * i as f32]
                })
                .collect();
            out.push(polyline(&zigzag, Line::Normal));
            out.push(seg([-2.0, -2.0], [2.0, -2.0], Line::Normal));
        }
        L::Stop { .. } => {
            // Mors et pièce hachurée.
            out.push(seg([-2.2, 0.4], [2.2, 0.4], Line::Thick));
            for x in [-1.8, -0.6, 0.6, 1.8] {
                out.push(seg([x, 0.4], [x + 0.8, -1.8], Line::Thin));
            }
        }
        L::Curve { .. } => {
            out.push(polyline(&[[-2.2, -1.8], [-2.2, 1.7], [2.3, 1.7]], Line::Thin));
            out.push(polyline(
                &[[-2.2, 1.4], [-0.6, 0.9], [0.6, -0.8], [2.0, -1.3]],
                Line::Normal,
            ));
        }
    }
}

fn cylinder(dynamic: Dynamic, load_mass_kg: f64, out: &mut Vec<Prim>) -> f32 {
    let e = dynamic.extension.clamp(0.0, 1.0);
    let piston_y = 6.0 - 12.0 * e;
    let rod_top = piston_y - 0.5 - 15.0;
    out.push(rect([-2.0, -8.0], [2.0, 8.0], Line::Normal, Some(Paint::Background)));
    out.push(rect(
        [-0.5, rod_top],
        [0.5, piston_y - 0.5],
        Line::Normal,
        Some(Paint::Background),
    ));
    out.push(rect(
        [-2.0, piston_y - 0.5],
        [2.0, piston_y + 0.5],
        Line::Thin,
        Some(Paint::Ink),
    ));
    if load_mass_kg > 0.0 {
        out.push(rect(
            [-2.2, rod_top - 3.0],
            [2.2, rod_top],
            Line::Normal,
            Some(Paint::Background),
        ));
        out.push(Prim::Text {
            pos: [0.0, rod_top - 1.5],
            text: "m",
            size: 1.8,
        });
    }
    piston_y
}

/// Clapet sur l'axe : passage libre de haut en bas (siège en V ouvert vers
/// le bas, bille dessous).
fn check(out: &mut Vec<Prim>) {
    out.push(polyline(&[[-0.9, 0.2], [0.0, -0.8], [0.9, 0.2]], Line::Normal));
    out.push(Prim::Circle {
        c: [0.0, 0.35],
        r: 0.6,
        line: Line::Normal,
        fill: Some(Paint::Background),
    });
}

/// Abscisse du bord gauche de chaque case d'un distributeur.
fn cells(kind: ComponentKind) -> &'static [f32] {
    match kind {
        ComponentKind::Valve43 => &[-9.0, -3.0, 3.0],
        ComponentKind::Valve22
        | ComponentKind::Valve32
        | ComponentKind::Valve42
        | ComponentKind::PneuValve32
        | ComponentKind::PneuValve52 => &[-6.0, 0.0],
        ComponentKind::PneuValve53 => &[-9.0, -3.0, 3.0],
        // Bouton ou interrupteur : tout le symbole est une seule « case »,
        // celle de la position actionnée.
        ComponentKind::ManualSwitch => &[-3.0],
        _ => &[],
    }
}

fn valve43(center: ValveCenter, position: ValvePosition, out: &mut Vec<Prim>) {
    for (x0, p) in [-9.0, -3.0, 3.0].into_iter().zip(ValvePosition::ALL) {
        out.push(cell(x0, p == position));
    }
    // Case de gauche : passages parallèles P→A et B→T.
    arrow([-8.0, 1.6], [-8.0, -1.6], Line::Normal, out);
    arrow([-4.0, -1.6], [-4.0, 1.6], Line::Normal, out);
    // Case centrale : P (-2, 2), T (2, 2), A (-2, -2), B (2, -2).
    match center {
        ValveCenter::Closed => {
            for (x, edge) in [(-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)] {
                blocked(x, edge, out);
            }
        }
        ValveCenter::Tandem => {
            blocked(-2.0, -2.0, out);
            blocked(2.0, -2.0, out);
            out.push(polyline(
                &[[-2.0, 2.0], [-2.0, 0.8], [2.0, 0.8], [2.0, 2.0]],
                Line::Normal,
            ));
        }
        ValveCenter::Open => {
            out.push(seg([-2.0, -2.0], [-2.0, 2.0], Line::Normal));
            out.push(seg([2.0, -2.0], [2.0, 2.0], Line::Normal));
            out.push(seg([-2.0, 0.0], [2.0, 0.0], Line::Normal));
        }
        ValveCenter::Float => {
            blocked(-2.0, 2.0, out);
            out.push(seg([2.0, -2.0], [2.0, 2.0], Line::Normal));
            out.push(polyline(&[[-2.0, -2.0], [-2.0, -0.6], [2.0, -0.6]], Line::Normal));
        }
    }
    // Case de droite : passages croisés P→B et A→T.
    arrow([4.0, 1.6], [8.0, -1.6], Line::Normal, out);
    arrow([4.0, -1.6], [8.0, 1.6], Line::Normal, out);
}

/// Largeur de la commande dessinée de part et d'autre des cases.
const COMMAND_W: f32 = 3.0;

/// Case d'un distributeur sous un point du repère local (0 = la plus à
/// gauche). La commande d'un côté (bouton, levier…) vaut la case qu'elle
/// amène : appuyer sur le bouton de gauche, c'est demander la case de gauche.
pub fn cell_at(kind: ComponentKind, local: V) -> Option<usize> {
    let [x, y] = local;
    let cells = cells(kind);
    let (first, last) = (*cells.first()?, *cells.last()? + 6.0);
    if !(-2.0..=2.0).contains(&y) || x < first - COMMAND_W || x > last + COMMAND_W {
        return None;
    }
    Some(
        cells
            .iter()
            .position(|x0| x >= *x0 && x <= x0 + 6.0)
            .unwrap_or(if x < first { 0 } else { cells.len() - 1 }),
    )
}

/// Position d'un orifice dans le repère local.
pub fn port_offset(kind: ComponentKind, port: &str) -> Option<V> {
    use ComponentKind as K;
    let v = match (kind, port) {
        (K::ElectricMotor | K::ThermalEngine, "shaft") => [3.0, 0.0],
        (K::FixedPump | K::VariablePump, "shaft") => [-3.0, 0.0],
        (K::FixedPump | K::VariablePump, "out") => [0.0, -3.0],
        (K::FixedPump | K::VariablePump, "in") => [0.0, 3.0],
        (K::RotaryActuator, "A") => [-2.0, 3.0],
        (K::RotaryActuator, "B") => [2.0, 3.0],
        (K::FlowDivider, "P") => [0.0, 3.0],
        (K::FlowDivider, "A") => [-2.0, -3.0],
        (K::FlowDivider, "B") => [2.0, -3.0],
        (K::CounterbalanceValve, "X") => [-3.0, 0.0],
        (K::Valve43, "X") => [-12.0, 0.0],
        (K::Valve43, "Y") => [12.0, 0.0],
        (K::HydraulicMotor, "A") => [0.0, -3.0],
        (K::HydraulicMotor, "B") => [0.0, 3.0],
        (K::Tank | K::Accumulator, "port") => [0.0, 0.0],
        (K::PressureGauge, "port") => [0.0, 2.0],
        (K::DoubleActingCylinder | K::SingleActingCylinder, "cap") => [2.0, 7.0],
        (K::DoubleActingCylinder, "rod") => [2.0, -7.0],
        (K::DoubleRodCylinder, "a") => [2.0, 7.0],
        (K::DoubleRodCylinder, "b") => [2.0, -7.0],
        (K::Valve43, "A") => [-2.0, -2.0],
        (K::Valve43, "B") => [2.0, -2.0],
        (K::Valve43, "P") => [-2.0, 2.0],
        (K::Valve43, "T") => [2.0, 2.0],
        (K::Valve42, "A") => [1.0, -2.0],
        (K::Valve42, "B") => [5.0, -2.0],
        (K::Valve42 | K::Valve32, "P") => [1.0, 2.0],
        (K::Valve42 | K::Valve32, "T") => [5.0, 2.0],
        (K::Valve32, "A") => [1.0, -2.0],
        (K::Valve22, "P") => [3.0, 2.0],
        (K::Valve22, "A") => [3.0, -2.0],
        (K::PilotCheckValve, "X") => [-3.0, 0.0],
        (
            K::CheckValve
            | K::PilotCheckValve
            | K::ReliefValve
            | K::SequenceValve
            | K::PressureReducingValve
            | K::Throttle
            | K::FlowRestrictor
            | K::FlowRegulator
            | K::Filter
            | K::FlowMeter
            | K::Wattmeter
            | K::CounterbalanceValve
            | K::ShutoffValve,
            "in",
        ) => [0.0, -3.0],
        (
            K::CheckValve
            | K::PilotCheckValve
            | K::ReliefValve
            | K::SequenceValve
            | K::PressureReducingValve
            | K::Throttle
            | K::FlowRestrictor
            | K::FlowRegulator
            | K::Filter
            | K::FlowMeter
            | K::Wattmeter
            | K::CounterbalanceValve
            | K::ShutoffValve,
            "out",
        ) => [0.0, 3.0],
        (K::Tee, "1" | "2" | "3") => [0.0, 0.0],
        (K::AirSource, "out") => [0.0, -3.0],
        (K::AirServiceUnit | K::PneuFlowRestrictor | K::PneuThrottle, "in") => [0.0, -3.0],
        (K::AirServiceUnit | K::PneuFlowRestrictor | K::PneuThrottle, "out") => [0.0, 3.0],
        (K::PneuValve32, "2") => [1.0, -2.0],
        (K::PneuValve32, "1") => [1.0, 2.0],
        (K::PneuValve32, "3") => [5.0, 2.0],
        (K::PneuValve32, "12") | (K::PneuValve52, "14") => [-9.0, 0.0],
        (K::PneuValve32, "10") | (K::PneuValve52, "12") => [9.0, 0.0],
        (K::PneuValve52, "4") => [1.0, -2.0],
        (K::PneuValve52, "2") => [5.0, -2.0],
        (K::PneuValve52, "5") => [1.0, 2.0],
        (K::PneuValve52, "1") => [3.0, 2.0],
        (K::PneuValve52, "3") => [5.0, 2.0],
        (K::PneuValve53, "14") => [-12.0, 0.0],
        (K::PneuValve53, "12") => [12.0, 0.0],
        (K::PneuValve53, "4") => [-2.0, -2.0],
        (K::PneuValve53, "2") => [2.0, -2.0],
        (K::PneuValve53, "5") => [-2.0, 2.0],
        (K::PneuValve53, "1") => [0.0, 2.0],
        (K::PneuValve53, "3") => [2.0, 2.0],
        (K::AirTank | K::SuctionCup, "port") => [0.0, -3.0],
        (K::QuickExhaust, "2") | (K::VacuumGenerator, "2") => [0.0, -3.0],
        (K::QuickExhaust, "1") => [-1.2, 3.0],
        (K::QuickExhaust, "3") => [1.2, 3.0],
        (K::VacuumGenerator, "1") => [-1.5, 3.0],
        (K::VacuumGenerator, "3") => [1.5, 3.0],
        (K::PneuSingleActingCylinder | K::PneuDoubleActingCylinder, "cap") => [2.0, 7.0],
        (K::PneuDoubleActingCylinder, "rod") => [2.0, -7.0],
        (K::ShuttleValve | K::TwoPressureValve, "a") => [-3.0, 0.0],
        (K::ShuttleValve | K::TwoPressureValve, "b") => [3.0, 0.0],
        (K::ShuttleValve | K::TwoPressureValve, "out") => [0.0, -2.0],
        (K::Silencer, "port") => [0.0, 0.0],
        (K::ManualSwitch | K::RelayContact | K::LimitSwitch | K::PressureSwitch, "1") => [0.0, -3.0],
        (K::ManualSwitch | K::RelayContact | K::LimitSwitch | K::PressureSwitch, "2") => [0.0, 3.0],
        (K::PressureSwitch, "p") => [-4.5, 0.0],
        (K::RelayCoil | K::TimerCoil | K::SolenoidCoil | K::Lamp, "A1") => [0.0, -3.0],
        (K::RelayCoil | K::TimerCoil | K::SolenoidCoil | K::Lamp, "A2") => [0.0, 3.0],
        (K::PowerSupply, "+") => [0.0, -3.0],
        (K::PowerSupply, "0V") => [0.0, 3.0],
        _ => return None,
    };
    Some(v)
}

/// Rectangle englobant du symbole au repos, repère local : [xmin, ymin, xmax, ymax].
pub fn bounds(kind: ComponentKind) -> [f32; 4] {
    use ComponentKind as K;
    match kind {
        K::ElectricMotor | K::ThermalEngine | K::FixedPump => [-3.0, -3.0, 3.0, 3.0],
        K::VariablePump => [-3.0, -3.0, 5.6, 3.0],
        K::CounterbalanceValve => [-3.0, -3.0, 7.5, 3.0],
        K::ShutoffValve => [-1.2, -3.0, 2.2, 3.0],
        K::FlowDivider => [-3.0, -3.0, 3.0, 3.0],
        K::RotaryActuator => [-3.0, -3.0, 3.0, 3.0],
        K::HydraulicMotor => [-3.0, -3.0, 4.5, 3.0],
        K::Tank => [-2.5, 0.0, 2.5, 2.5],
        K::Accumulator => [-1.6, -7.0, 1.6, 0.0],
        K::DoubleActingCylinder | K::SingleActingCylinder => [-2.2, -9.5, 2.2, 8.0],
        K::DoubleRodCylinder => [-2.2, -9.5, 2.2, 20.5],
        K::Valve43 => [-12.0, -2.0, 12.0, 2.0],
        K::Valve22 | K::Valve32 | K::Valve42 => [-9.0, -2.0, 9.0, 2.0],
        K::CheckValve => [-1.0, -3.0, 1.0, 3.0],
        K::PilotCheckValve => [-3.0, -3.0, 1.0, 3.0],
        K::ReliefValve | K::SequenceValve | K::PressureReducingValve => [-3.0, -3.0, 4.6, 3.0],
        K::Throttle => [-1.6, -3.0, 1.6, 3.0],
        K::FlowRestrictor => [-1.6, -3.0, 4.1, 3.0],
        K::FlowRegulator => [-2.2, -3.0, 4.5, 3.0],
        K::Filter => [-2.0, -3.0, 2.0, 3.0],
        K::Tee => [-0.8, -0.8, 0.8, 0.8],
        K::PressureGauge => [-1.8, -3.2, 1.8, 2.0],
        K::FlowMeter => [-1.8, -3.0, 1.8, 3.0],
        K::AirSource => [-1.6, -3.0, 1.6, 1.6],
        K::AirServiceUnit => [-2.0, -3.0, 4.2, 3.0],
        K::PneuValve32 | K::PneuValve52 => [-9.0, -2.0, 9.0, 3.6],
        K::PneuFlowRestrictor => [-1.6, -3.0, 4.1, 3.0],
        K::PneuValve53 => [-12.0, -2.0, 12.0, 3.6],
        K::AirTank => [-3.2, -3.0, 3.2, 1.6],
        K::QuickExhaust => [-2.0, -3.0, 2.0, 3.0],
        K::VacuumGenerator => [-2.5, -3.0, 2.5, 3.0],
        K::SuctionCup => [-2.5, -3.0, 2.5, 2.0],
        K::PneuThrottle => [-1.6, -3.0, 1.6, 3.0],
        K::Tachometer => [-1.8, -1.8, 1.8, 2.8],
        K::Load => [-3.0, -2.5, 3.0, 2.5],
        K::Wattmeter => [-1.8, -3.0, 1.8, 3.0],
        K::PneuSingleActingCylinder | K::PneuDoubleActingCylinder => [-2.2, -9.5, 2.2, 8.0],
        K::ShuttleValve | K::TwoPressureValve => [-3.0, -2.0, 3.0, 1.2],
        K::Silencer => [-1.0, 0.0, 1.0, 2.6],
        K::PowerSupply => [-2.2, -3.0, 2.2, 3.0],
        K::ManualSwitch | K::LimitSwitch => [-3.9, -3.0, 1.4, 3.0],
        K::RelayContact => [-1.4, -3.0, 1.4, 3.0],
        K::PressureSwitch => [-4.5, -3.0, 1.4, 3.0],
        K::RelayCoil | K::TimerCoil | K::SolenoidCoil => [-1.8, -3.0, 1.8, 3.0],
        K::Lamp => [-1.4, -3.0, 1.4, 3.0],
    }
}

/// Sens de sortie d'un orifice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    fn other(self) -> Self {
        match self {
            Axis::Horizontal => Axis::Vertical,
            Axis::Vertical => Axis::Horizontal,
        }
    }
}

/// Sens dans lequel une conduite quitte un orifice (aucun pour un raccord en T).
pub fn port_axis(kind: ComponentKind, port: &str, rotation: Rotation) -> Option<Axis> {
    use ComponentKind as K;
    let local = match (kind, port) {
        (K::Tee, _) => return None,
        (K::ElectricMotor | K::ThermalEngine | K::FixedPump | K::VariablePump, "shaft") => Axis::Horizontal,
        (K::CounterbalanceValve, "X") | (K::Valve43, "X" | "Y") | (K::PressureSwitch, "p") => Axis::Horizontal,
        (
            K::DoubleActingCylinder
            | K::SingleActingCylinder
            | K::DoubleRodCylinder
            | K::PneuSingleActingCylinder
            | K::PneuDoubleActingCylinder,
            _,
        ) => Axis::Horizontal,
        (K::PilotCheckValve, "X") => Axis::Horizontal,
        (K::PneuValve32, "12" | "10") | (K::PneuValve52 | K::PneuValve53, "14" | "12") => Axis::Horizontal,
        (K::ShuttleValve | K::TwoPressureValve, "a" | "b") => Axis::Horizontal,
        _ => Axis::Vertical,
    };
    Some(match rotation {
        Rotation::R0 | Rotation::R180 => local,
        Rotation::R90 | Rotation::R270 => local.other(),
    })
}

const EPS: f32 = 1e-3;

/// Tracé orthogonal passant par `pts` : ajoute des coudes là où deux points
/// successifs ne sont pas alignés, en partant dans le sens `start` et en
/// arrivant dans le sens `end` quand ils sont connus.
pub fn orthogonal_route(pts: &[V], start: Option<Axis>, end: Option<Axis>) -> Vec<V> {
    let mut out: Vec<V> = Vec::with_capacity(pts.len() + 4);
    let Some(first) = pts.first() else { return out };
    out.push(*first);
    let mut dir = start;
    for (i, next) in pts.iter().enumerate().skip(1) {
        let cur = *out.last().unwrap_or(first);
        let (dx, dy) = (next[0] - cur[0], next[1] - cur[1]);
        let last = i + 1 == pts.len();
        if dx.abs() > EPS && dy.abs() > EPS {
            let along = dir.unwrap_or(if dx.abs() >= dy.abs() {
                Axis::Horizontal
            } else {
                Axis::Vertical
            });
            match (along, if last { end } else { None }) {
                // Départ et arrivée dans le même sens : tracé en Z.
                (Axis::Vertical, Some(Axis::Vertical)) => {
                    let mid = ((cur[1] + next[1]) / 2.0).round();
                    out.push([cur[0], mid]);
                    out.push([next[0], mid]);
                }
                (Axis::Horizontal, Some(Axis::Horizontal)) => {
                    let mid = ((cur[0] + next[0]) / 2.0).round();
                    out.push([mid, cur[1]]);
                    out.push([mid, next[1]]);
                }
                (Axis::Vertical, _) => out.push([cur[0], next[1]]),
                (Axis::Horizontal, _) => out.push([next[0], cur[1]]),
            }
        }
        let prev = *out.last().unwrap_or(first);
        if (next[0] - prev[0]).abs() > EPS {
            dir = Some(Axis::Horizontal);
        } else if (next[1] - prev[1]).abs() > EPS {
            dir = Some(Axis::Vertical);
        }
        out.push(*next);
    }
    out.dedup_by(|a, b| (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS);
    out
}

fn mirror(v: V, mirrored: bool) -> V {
    if mirrored {
        [-v[0], v[1]]
    } else {
        v
    }
}

/// Point du repère local d'un composant, en coordonnées du schéma.
pub fn to_world(c: &Component, local: V) -> V {
    let [x, y] = rotate(mirror(local, c.mirrored), c.rotation);
    [x + c.pos.x as f32, y + c.pos.y as f32]
}

/// Inverse de [`to_world`].
pub fn to_local(c: &Component, world: V) -> V {
    let v = unrotate([world[0] - c.pos.x as f32, world[1] - c.pos.y as f32], c.rotation);
    mirror(v, c.mirrored)
}

/// Rectangle englobant d'un composant, en coordonnées du schéma.
pub fn world_bounds(c: &Component) -> [f32; 4] {
    let [x0, y0, x1, y1] = rotated_bounds(c.kind(), c.rotation, c.mirrored);
    let (px, py) = (c.pos.x as f32, c.pos.y as f32);
    [x0 + px, y0 + py, x1 + px, y1 + py]
}

/// Point d'ancrage du repère (en haut à droite du symbole), en coordonnées
/// du schéma : le corps d'un distributeur décalé de `shift` l'écarte.
pub fn tag_anchor(c: &Component, shift: f32) -> V {
    let [x0, y0, x1, y1] = bounds(c.kind());
    let (x0, x1) = (x0 + shift.min(0.0), x1 + shift.max(0.0));
    let corners = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]].map(|v| rotate(mirror(v, c.mirrored), c.rotation));
    let right = corners.iter().map(|v| v[0]).fold(f32::MIN, f32::max);
    let top = corners.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
    [right + c.pos.x as f32 + 0.6, top + c.pos.y as f32]
}

/// Position d'un orifice en coordonnées du schéma.
pub fn port_world(c: &Component, port: &str) -> Option<V> {
    Some(to_world(c, port_offset(c.kind(), port)?))
}

/// Tracé d'une conduite : orifice, points de passage, orifice, avec des
/// coudes droits là où il en faut.
pub fn connection_route(circuit: &Circuit, conn: &Connection) -> Option<Vec<V>> {
    let ca = circuit.component(conn.a.component)?;
    let cb = circuit.component(conn.b.component)?;
    let mut pts = vec![port_world(ca, &conn.a.port)?];
    pts.extend(conn.waypoints.iter().map(|w| [w.x as f32, w.y as f32]));
    pts.push(port_world(cb, &conn.b.port)?);
    Some(orthogonal_route(
        &pts,
        port_axis(ca.kind(), &conn.a.port, ca.rotation),
        port_axis(cb.kind(), &conn.b.port, cb.rotation),
    ))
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

/// Rotation qui amène la direction locale `local` sur la direction `world`
/// (directions unitaires selon les axes).
pub fn rotation_for(local: V, world: V) -> Rotation {
    [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270]
        .into_iter()
        .find(|r| {
            let [x, y] = rotate(local, *r);
            (x - world[0]).abs() < 1e-3 && (y - world[1]).abs() < 1e-3
        })
        .unwrap_or(Rotation::R0)
}

/// Point d'une conduite le plus proche d'un point du schéma.
#[derive(Clone, Debug, PartialEq)]
pub struct PipePoint {
    /// Indice de la conduite dans `circuit.connections`.
    pub index: usize,
    /// Point de la grille sur la conduite.
    pub at: GridPos,
    /// Points de passage de part et d'autre de ce point.
    pub before: Vec<GridPos>,
    pub after: Vec<GridPos>,
    /// Distance du point visé à la conduite (pas de grille).
    pub distance: f32,
    /// Direction unitaire du tronçon, de l'extrémité `a` vers `b`.
    pub direction: V,
    /// Extrémités du tronçon (coordonnées du schéma).
    pub segment: [V; 2],
}

fn grid_of(v: V) -> GridPos {
    GridPos::new(v[0].round() as i32, v[1].round() as i32)
}

/// Conduite (de tout domaine) la plus proche de `w`.
pub fn nearest_pipe_point(circuit: &Circuit, w: V) -> Option<PipePoint> {
    let mut best: Option<PipePoint> = None;
    for (index, conn) in circuit.connections.iter().enumerate() {
        let Some(pts) = connection_route(circuit, conn) else {
            continue;
        };
        for k in 0..pts.len().saturating_sub(1) {
            let (a, b) = (pts[k], pts[k + 1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 {
                (((w[0] - a[0]) * dx + (w[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let q = [a[0] + dx * t, a[1] + dy * t];
            let distance = ((w[0] - q[0]).powi(2) + (w[1] - q[1]).powi(2)).sqrt();
            if best.as_ref().is_some_and(|b| b.distance <= distance) {
                continue;
            }
            // Sur la grille, sans quitter le tronçon (droit, à coordonnée entière).
            let snapped = [
                q[0].round().clamp(a[0].min(b[0]).ceil(), a[0].max(b[0]).floor()),
                q[1].round().clamp(a[1].min(b[1]).ceil(), a[1].max(b[1]).floor()),
            ];
            let len = len2.sqrt().max(1e-6);
            best = Some(PipePoint {
                index,
                at: grid_of(snapped),
                before: pts[1..=k].iter().map(|v| grid_of(*v)).collect(),
                after: pts[k + 1..pts.len() - 1].iter().map(|v| grid_of(*v)).collect(),
                distance,
                direction: [dx / len, dy / len],
                segment: [a, b],
            });
        }
    }
    best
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

/// Rectangle englobant après retournement puis rotation : [xmin, ymin, xmax, ymax].
pub fn rotated_bounds(kind: ComponentKind, rotation: Rotation, mirrored: bool) -> [f32; 4] {
    let [x0, y0, x1, y1] = bounds(kind);
    let corners = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]].map(|c| rotate(mirror(c, mirrored), rotation));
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

    fn is_orthogonal(pts: &[V]) -> bool {
        pts.windows(2)
            .all(|w| (w[0][0] - w[1][0]).abs() < 1e-3 || (w[0][1] - w[1][1]).abs() < 1e-3)
    }

    #[test]
    fn route_adds_elbows() {
        let r = orthogonal_route(&[[0.0, 0.0], [4.0, 6.0]], Some(Axis::Vertical), None);
        assert_eq!(r, vec![[0.0, 0.0], [0.0, 6.0], [4.0, 6.0]]);
        let r = orthogonal_route(&[[0.0, 0.0], [4.0, 6.0]], Some(Axis::Vertical), Some(Axis::Vertical));
        assert_eq!(r, vec![[0.0, 0.0], [0.0, 3.0], [4.0, 3.0], [4.0, 6.0]]);
        let r = orthogonal_route(
            &[[0.0, 0.0], [5.0, 1.0], [5.0, 9.0], [7.0, 12.0]],
            None,
            Some(Axis::Vertical),
        );
        assert!(is_orthogonal(&r), "{r:?}");
        assert_eq!(r.first(), Some(&[0.0, 0.0]));
        assert_eq!(r.last(), Some(&[7.0, 12.0]));
    }

    #[test]
    fn route_keeps_aligned_points_and_drops_duplicates() {
        let r = orthogonal_route(&[[0.0, 0.0], [0.0, 0.0], [0.0, 5.0], [3.0, 5.0]], None, None);
        assert_eq!(r, vec![[0.0, 0.0], [0.0, 5.0], [3.0, 5.0]]);
    }

    #[test]
    fn port_axes_follow_rotation() {
        use ComponentKind::*;
        assert_eq!(port_axis(FixedPump, "out", Rotation::R0), Some(Axis::Vertical));
        assert_eq!(port_axis(FixedPump, "out", Rotation::R90), Some(Axis::Horizontal));
        assert_eq!(
            port_axis(DoubleActingCylinder, "cap", Rotation::R0),
            Some(Axis::Horizontal)
        );
        assert_eq!(port_axis(Tee, "1", Rotation::R0), None);
    }

    #[test]
    fn every_port_has_a_position_within_bounds() {
        for kind in ComponentKind::ALL {
            let [x0, y0, x1, y1] = bounds(kind);
            for p in kind.ports() {
                let [x, y] = port_offset(kind, p.id).unwrap_or_else(|| panic!("{kind:?}.{}", p.id));
                assert!(
                    x >= x0 - 0.01 && x <= x1 + 0.01 && y >= y0 - 0.01 && y <= y1 + 0.01,
                    "{kind:?}.{}",
                    p.id
                );
            }
            assert!(
                !symbol(&kind.default_params(), Dynamic::default()).is_empty(),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn every_command_is_drawn_on_both_sides() {
        for cmd in Command::ALL.into_iter().skip(1) {
            for spring in [false, true] {
                let sd = Side { command: cmd, spring };
                let mut out = Vec::new();
                side(sd, -6.0, -1.0, false, &mut out);
                assert!(!out.is_empty());
                let mut right = Vec::new();
                side(sd, 6.0, 1.0, false, &mut right);
                assert_eq!(out.len(), right.len(), "{cmd:?}");
            }
        }
    }

    #[test]
    fn valve_cells() {
        use ComponentKind::{Valve22, Valve43};
        assert_eq!(cell_at(Valve43, [-6.0, 0.0]), Some(0));
        assert_eq!(cell_at(Valve43, [0.0, 1.0]), Some(1));
        assert_eq!(cell_at(Valve43, [6.0, -1.0]), Some(2));
        // La commande dessinée de chaque côté amène la case de son côté.
        assert_eq!(cell_at(Valve43, [10.0, 0.0]), Some(2));
        assert_eq!(cell_at(Valve43, [-11.5, 0.0]), Some(0));
        assert_eq!(cell_at(Valve43, [12.5, 0.0]), None);
        assert_eq!(cell_at(Valve22, [-8.0, 0.0]), Some(0));
        assert_eq!(cell_at(Valve43, [0.0, 3.0]), None);
        assert_eq!(cell_at(Valve22, [-3.0, 0.0]), Some(0));
        assert_eq!(cell_at(Valve22, [3.0, 0.0]), Some(1));
        assert_eq!(cell_at(ComponentKind::Filter, [0.0, 0.0]), None);
    }

    #[test]
    fn the_active_cell_slides_under_the_ports() {
        use ComponentKind as K;
        for kind in [
            K::Valve43,
            K::Valve42,
            K::Valve32,
            K::Valve22,
            K::PneuValve32,
            K::PneuValve52,
            K::PneuValve53,
        ] {
            let mut params = kind.default_params();
            let n = cells(kind).len();
            for cell in 0..n {
                assert!(params.set_cell(cell) || params.active_cell() == Some(cell));
                let shift = valve_shift(&params);
                // La case active, décalée, couvre maintenant les orifices.
                let x0 = cells(kind)[cell] + shift;
                // Les pilotages restent hors des cases.
                for port in kind
                    .ports()
                    .iter()
                    .filter(|p| port_axis(kind, p.id, Rotation::R0) == Some(Axis::Vertical))
                {
                    let [x, _] = port_offset(kind, port.id).unwrap();
                    assert!(x > x0 && x < x0 + 6.0, "{kind:?} case {cell} : orifice {}", port.id);
                }
                let moved = symbol(
                    &params,
                    Dynamic {
                        valve_shift: shift,
                        ..Dynamic::default()
                    },
                );
                let rest = symbol(&params, Dynamic::default());
                assert_eq!(moved.len(), rest.len());
            }
        }
        assert_eq!(valve_shift(&K::FixedPump.default_params()), 0.0);
    }

    /// Un contact prend le dessin temporisé du relais qu'il désigne : l'arc
    /// s'ouvre vers la droite au travail, vers la gauche au repos.
    #[test]
    fn a_contact_shows_the_delay_of_its_relay() {
        let mut c = Circuit::new("temporisé");
        let relay = c.add(Params::RelayCoil, GridPos::new(0, 0));
        for normally_open in [true, false] {
            let k = c.add(
                Params::RelayContact {
                    relay: Some(relay),
                    normally_open,
                },
                GridPos::new(9, 0),
            );
            c.component_mut(relay).unwrap().params = Params::RelayCoil;
            let draw = |c: &Circuit| component_symbol(c, c.component(k).unwrap(), Dynamic::default());
            let plain = draw(&c).len();
            for (mode, opens_right) in [(TimerMode::OnDelay, true), (TimerMode::OffDelay, false)] {
                c.component_mut(relay).unwrap().params = Params::TimerCoil { mode, delay_s: 1.5 };
                assert_eq!(shown_tag(&c, c.component(relay).unwrap()), "K1 · 1,5 s");
                let prims = draw(&c);
                assert_eq!(prims.len(), plain + 3, "{mode:?}");
                let arc = prims.iter().find_map(|p| match p {
                    Prim::Polyline { pts, .. } if pts.len() > 4 => Some(pts.clone()),
                    _ => None,
                });
                let arc = arc.expect("arc");
                let (end, middle) = (arc[0][0], arc[arc.len() / 2][0]);
                assert_eq!(end > middle, opens_right, "{mode:?}");
            }
        }
    }

    #[test]
    fn the_tag_moves_away_from_a_sliding_body() {
        let mut c = Component {
            id: hydropneu_core::ComponentId(1),
            tag: "DIS1".into(),
            pos: hydropneu_core::GridPos { x: 10, y: 4 },
            rotation: Rotation::R0,
            mirrored: false,
            params: ComponentKind::PneuValve52.default_params(),
        };
        let [_, y0, x1, _] = world_bounds(&c);
        assert_eq!(tag_anchor(&c, 0.0), [x1 + 0.6, y0]);
        assert_eq!(tag_anchor(&c, 6.0), [x1 + 6.6, y0]);
        assert_eq!(tag_anchor(&c, -6.0), [x1 + 0.6, y0]);
        c.rotation = Rotation::R180;
        assert!(tag_anchor(&c, -6.0)[0] > tag_anchor(&c, 0.0)[0]);
    }

    #[test]
    fn free_exhausts_are_drawn() {
        let p = ComponentKind::PneuValve52.default_params();
        let all = symbol_in(&p, Dynamic::default(), |_| false).len();
        let none = symbol_in(&p, Dynamic::default(), |_| true).len();
        assert_eq!(all - none, 2 * 3);
        assert_eq!(none, symbol(&p, Dynamic::default()).len());
    }

    #[test]
    fn pilot_lines_stretch_when_the_body_slides() {
        let mut p = ComponentKind::PneuValve52.default_params();
        *p.controls_mut().unwrap() = hydropneu_core::ControlPreset::DoublePilot.controls(false);
        p.set_cell(0);
        let shift = valve_shift(&p);
        assert_eq!(shift, 6.0);
        let moved = symbol(
            &p,
            Dynamic {
                valve_shift: shift,
                ..Dynamic::default()
            },
        );
        let stretch = [-9.0, 0.0];
        assert!(moved
            .iter()
            .any(|q| matches!(q, Prim::Segment { a, .. } if *a == stretch)));
    }

    #[test]
    fn active_cell_is_highlighted() {
        let prims = symbol(
            &Params::Valve43 {
                center: ValveCenter::Tandem,
                position: ValvePosition::Right,
                controls: Controls::three_position(),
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
