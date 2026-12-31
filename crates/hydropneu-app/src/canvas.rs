//! Zone de schéma : grille, conduites, symboles, sélection, zoom et déplacements.

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2,
};
use hydropneu_core::{Component, ComponentId, ComponentKind, Connection, GridPos, Params, PortDomain, PortRef};
use hydropneu_symbols::{self as sym, Dynamic, Line, Paint, Prim, V};
use hydropneu_ui::Palette;

use crate::document::{Document, Drag, View, WireStart};

/// Taille d'un pas de grille à 100 % (px).
pub const GRID_PX: f32 = 12.0;
const ZOOM_MIN: f32 = 0.2;
const ZOOM_MAX: f32 = 6.0;

/// Passage repère du schéma (pas de grille) → écran.
#[derive(Clone, Copy, Debug)]
pub struct Transform {
    pub origin: Pos2,
    pub scale: f32,
}

impl Transform {
    pub fn of(rect: Rect, view: &View) -> Self {
        Self {
            origin: rect.center() + view.offset,
            scale: GRID_PX * view.zoom,
        }
    }

    pub fn to_screen(self, v: V) -> Pos2 {
        self.origin + vec2(v[0], v[1]) * self.scale
    }

    pub fn to_world(self, p: Pos2) -> V {
        let d = (p - self.origin) / self.scale;
        [d.x, d.y]
    }
}

fn screen_bounds(c: &Component, tf: &Transform) -> Rect {
    let [x0, y0, x1, y1] = sym::world_bounds(c);
    Rect::from_two_pos(tf.to_screen([x0, y0]), tf.to_screen([x1, y1]))
}

/// Sortie (0 à 1) de la tige qui porte une charge, en simulation.
fn load_extension(doc: &Document, c: &Component) -> Option<f32> {
    let Params::Load { cylinder, .. } = c.params else {
        return None;
    };
    let rod = doc.run.as_ref()?.engine.rod(cylinder?)?;
    Some(rod.extension as f32)
}

/// Déplacement d'une charge avec sa tige, en pas de grille.
fn load_offset(doc: &Document, c: &Component) -> Vec2 {
    let e = load_extension(doc, c).unwrap_or(0.0);
    let [x, y] = sym::rotate(sym::load_shift(e), c.rotation);
    vec2(x, y)
}

/// Comme [`screen_bounds`], étendu au corps coulissé d'un distributeur.
fn shown_bounds(doc: &Document, c: &Component, tf: &Transform) -> Rect {
    let rest = screen_bounds(c, tf);
    if c.kind() == ComponentKind::Load {
        return rest.translate(load_offset(doc, c) * tf.scale);
    }
    if sym::contact_timer(&doc.circuit, c).is_some() {
        let edge = tf.to_screen(sym::to_world(c, [sym::DELAY_MARK_X, 0.0]));
        return rest.union(Rect::from_center_size(edge, Vec2::ZERO));
    }
    let shift = doc.valve_shifts.get(&c.id).copied().unwrap_or(0.0);
    if shift == 0.0 {
        return rest;
    }
    let [x0, y0, x1, y1] = sym::bounds(c.kind());
    let corners = [[x0 + shift, y0], [x1 + shift, y1]];
    corners.iter().fold(rest, |r, v| {
        r.union(Rect::from_center_size(tf.to_screen(sym::to_world(c, *v)), Vec2::ZERO))
    })
}

/// Durée du coulissement d'un distributeur (s).
const SLIDE_S: f32 = 0.25;

/// Met à jour le coulissement animé des distributeurs : en simulation, la
/// case active vient sous les orifices ; à l'arrêt, retour au repos.
fn animate_valves(ctx: &egui::Context, doc: &mut Document) {
    let running = doc.run.is_some();
    doc.valve_shifts.clear();
    for c in &doc.circuit.components {
        let target = if running { sym::valve_shift(&c.params) } else { 0.0 };
        let id = egui::Id::new(("hp_tiroir", c.id.0));
        let now = ctx.animate_value_with_time(id, target, SLIDE_S);
        if now != 0.0 {
            doc.valve_shifts.insert(c.id, now);
        }
    }
}

/// Case (ou commande) d'un distributeur sous un point de l'écran.
fn cell_under(doc: &Document, tf: &Transform, id: ComponentId, p: Pos2) -> Option<usize> {
    let c = doc.circuit.component(id)?;
    let [x, y] = sym::to_local(c, tf.to_world(p));
    let shift = doc.valve_shifts.get(&id).copied().unwrap_or(0.0);
    sym::cell_at(c.kind(), [x - shift, y])
}

/// Bouton-poussoir (ou pédale) contre un ressort : la case est prise dès
/// l'appui et rendue au relâchement, où que soit alors le pointeur.
fn press_and_release(ui: &Ui, doc: &mut Document, tf: &Transform, hover: Option<Pos2>) {
    let (pressed, down) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
    if pressed && doc.held.is_none() {
        if let Some(p) = hover {
            if let Some(id) = hit(doc, tf, p) {
                let cell = cell_under(doc, tf, id, p);
                if let (Some(cell), Some(c)) = (cell, doc.circuit.component_mut(id)) {
                    if c.params.is_momentary(cell) {
                        c.params.set_cell(cell);
                        doc.held = Some(id);
                        doc.selection = Some(id);
                        doc.pipe = None;
                        doc.message = Some(format!(
                            "{} actionné : relâcher le bouton, le ressort le ramène au repos.",
                            c.tag
                        ));
                    }
                }
            }
        }
    }
    if !down {
        if let Some(id) = doc.held.take() {
            if let Some(c) = doc.circuit.component_mut(id) {
                if let Some(rest) = c.params.rest_cell() {
                    c.params.set_cell(rest);
                }
            }
        }
    }
}

/// Composant sous un point de l'écran (le dernier dessiné l'emporte).
fn hit(doc: &Document, tf: &Transform, p: Pos2) -> Option<ComponentId> {
    let margin = (0.4 * tf.scale).max(3.0);
    doc.circuit
        .components
        .iter()
        .rev()
        .find(|c| shown_bounds(doc, c, tf).expand(margin).contains(p))
        .map(|c| c.id)
}

fn route(doc: &Document, conn: &Connection) -> Option<Vec<V>> {
    sym::connection_route(&doc.circuit, conn)
}

fn line_width(line: Line, scale: f32) -> f32 {
    match line {
        Line::Normal | Line::Dashed => (0.16 * scale).clamp(1.0, 3.2),
        Line::Thin => (0.1 * scale).clamp(0.8, 2.0),
        Line::Thick => (0.3 * scale).clamp(1.5, 5.0),
    }
}

fn paint_color(paint: Paint, pal: &Palette) -> Color32 {
    match paint {
        Paint::Ink => pal.ink,
        Paint::Background => pal.canvas,
        Paint::AccentSoft => pal.accent_soft,
        Paint::Lit => Color32::from_rgb(0xf5, 0xc5, 0x42),
    }
}

fn polyline(painter: &Painter, pts: Vec<Pos2>, line: Line, color: Color32, scale: f32) {
    let stroke = Stroke::new(line_width(line, scale), color);
    if line == Line::Dashed {
        painter.extend(Shape::dashed_line(&pts, stroke, 0.5 * scale, 0.35 * scale));
    } else {
        painter.add(Shape::line(pts, stroke));
    }
}

/// Dessine des primitives ; `map` passe du repère local à l'écran.
pub fn paint_prims(painter: &Painter, prims: &[Prim], map: &dyn Fn(V) -> Pos2, scale: f32, pal: &Palette) {
    for prim in prims {
        match prim {
            Prim::Segment { a, b, line } => polyline(painter, vec![map(*a), map(*b)], *line, pal.ink, scale),
            Prim::Polyline { pts, closed, line } => {
                let mut pts: Vec<Pos2> = pts.iter().map(|v| map(*v)).collect();
                if *closed {
                    if let Some(first) = pts.first().copied() {
                        pts.push(first);
                    }
                }
                polyline(painter, pts, *line, pal.ink, scale);
            }
            Prim::Circle { c, r, line, fill } => {
                let fill = fill.map_or(Color32::TRANSPARENT, |f| paint_color(f, pal));
                painter.circle(map(*c), r * scale, fill, Stroke::new(line_width(*line, scale), pal.ink));
            }
            Prim::Polygon { pts, fill } => {
                painter.add(Shape::convex_polygon(
                    pts.iter().map(|v| map(*v)).collect(),
                    paint_color(*fill, pal),
                    Stroke::NONE,
                ));
            }
            Prim::Rect { min, max, line, fill } => {
                let fill = fill.map_or(Color32::TRANSPARENT, |f| paint_color(f, pal));
                painter.rect(
                    Rect::from_two_pos(map(*min), map(*max)),
                    CornerRadius::ZERO,
                    fill,
                    Stroke::new(line_width(*line, scale), pal.ink),
                    StrokeKind::Middle,
                );
            }
            Prim::Text { pos, text, size } => {
                painter.text(
                    map(*pos),
                    Align2::CENTER_CENTER,
                    *text,
                    FontId::proportional(size * scale),
                    pal.ink,
                );
            }
        }
    }
}

/// Icône d'un composant pour le ruban et la palette : son symbole réduit.
pub fn paint_symbol_icon(painter: &Painter, rect: Rect, kind: ComponentKind, pal: &Palette) {
    paint_params_icon(painter, rect, &kind.default_params(), pal);
}

/// Icône d'un composant réglé ainsi (un distributeur montre ses commandes).
pub fn paint_params_icon(painter: &Painter, rect: Rect, params: &Params, pal: &Palette) {
    let [x0, y0, x1, y1] = sym::bounds(params.kind());
    let (w, h) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    let scale = (rect.width() / w).min(rect.height() / h).min(4.5);
    let center = vec2((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let origin = rect.center() - center * scale;
    let mut icon_pal = *pal;
    icon_pal.canvas = Color32::TRANSPARENT;
    let prims = sym::symbol_in(params, Dynamic::default(), |_| false);
    paint_prims(
        painter,
        &prims,
        &|v| origin + vec2(v[0], v[1]) * scale,
        scale.max(5.0),
        &icon_pal,
    );
}

fn paint_grid(painter: &Painter, rect: Rect, tf: &Transform, pal: &Palette) {
    let major_every = 5;
    let minor_visible = tf.scale >= 7.0;
    let [wx0, wy0] = tf.to_world(rect.min);
    let [wx1, wy1] = tf.to_world(rect.max);
    for i in wx0.floor() as i32..=wx1.ceil() as i32 {
        let major = i.rem_euclid(major_every) == 0;
        if !major && !minor_visible {
            continue;
        }
        let x = tf.to_screen([i as f32, 0.0]).x;
        let color = if major { pal.grid_major } else { pal.grid };
        painter.line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new(1.0_f32, color),
        );
    }
    for j in wy0.floor() as i32..=wy1.ceil() as i32 {
        let major = j.rem_euclid(major_every) == 0;
        if !major && !minor_visible {
            continue;
        }
        let y = tf.to_screen([0.0, j as f32]).y;
        let color = if major { pal.grid_major } else { pal.grid };
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(1.0_f32, color),
        );
    }
}

/// Orifice libre sous un point de l'écran, et sa position (repère du schéma).
/// Une borne électrique reçoit plusieurs fils : elle reste libre.
fn free_port_at(doc: &Document, tf: &Transform, p: Pos2) -> Option<(PortRef, V)> {
    let reach = (0.7 * tf.scale).max(7.0);
    let mut best: Option<(f32, PortRef, V)> = None;
    for c in &doc.circuit.components {
        for spec in c.params.ports() {
            let port = PortRef::new(c.id, spec.id);
            if spec.domain != PortDomain::Electrical && doc.circuit.is_connected(&port) {
                continue;
            }
            let Some(w) = sym::port_world(c, spec.id) else { continue };
            let d = tf.to_screen(w).distance(p);
            if d <= reach && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, port, w));
            }
        }
    }
    best.map(|(_, port, w)| (port, w))
}

/// Point d'une conduite sous le curseur.
#[derive(Clone, Debug, PartialEq)]
pub struct PipeHit {
    pub index: usize,
    /// Point de la grille sur la conduite, le plus proche du curseur.
    pub at: GridPos,
    /// Points de passage avant et après ce point.
    pub before: Vec<GridPos>,
    pub after: Vec<GridPos>,
    /// Conduite de fluide (pas un arbre) : on peut y piquer.
    pub fluid: bool,
}

/// Conduite sous un point de l'écran.
fn pipe_at(doc: &Document, tf: &Transform, p: Pos2) -> Option<PipeHit> {
    let reach = (0.4 * tf.scale).max(5.0);
    let near = sym::nearest_pipe_point(&doc.circuit, tf.to_world(p))?;
    if near.distance * tf.scale > reach {
        return None;
    }
    let conn = &doc.circuit.connections[near.index];
    let fluid = doc
        .circuit
        .component(conn.a.component)
        .and_then(|c| c.kind().port(&conn.a.port))
        .is_some_and(|s| s.domain.is_fluid());
    Some(PipeHit {
        index: near.index,
        at: near.at,
        before: near.before,
        after: near.after,
        fluid,
    })
}

/// Fin d'un tracé de conduite au point `end` de l'écran.
fn finish_wire(doc: &mut Document, tf: &Transform, from: WireStart, end: Pos2) {
    let target_port = free_port_at(doc, tf, end).map(|(p, _)| p);
    let target_pipe = if target_port.is_none() {
        pipe_at(doc, tf, end)
    } else {
        None
    };
    let before = doc.circuit.clone();
    let result: Result<String, String> = match (from, target_port, target_pipe) {
        (WireStart::Port(a), Some(b), _) => doc
            .circuit
            .connect(a, b, Vec::new())
            .map(|_| "Conduite tracée.".to_owned())
            .map_err(|e| e.to_string()),
        (WireStart::Port(a), None, Some(hit)) if hit.fluid => {
            match doc.circuit.insert_tee(hit.index, hit.at, hit.before, hit.after) {
                Some(tee) => doc
                    .circuit
                    .connect(a, PortRef::new(tee, "3"), Vec::new())
                    .map(|_| "Conduite raccordée par un T.".to_owned())
                    .map_err(|e| e.to_string()),
                None => Err("on ne pique pas sur un arbre".to_owned()),
            }
        }
        (
            WireStart::Pipe {
                index,
                at,
                before: w0,
                after: w1,
            },
            Some(b),
            _,
        ) => match doc.circuit.insert_tee(index, at, w0, w1) {
            Some(tee) => doc
                .circuit
                .connect(PortRef::new(tee, "3"), b, Vec::new())
                .map(|_| "Conduite raccordée par un T.".to_owned())
                .map_err(|e| e.to_string()),
            None => Err("on ne pique pas sur un arbre".to_owned()),
        },
        (WireStart::Pipe { .. }, None, Some(_)) => {
            Err("relier une conduite à un orifice libre (pas deux conduites entre elles)".to_owned())
        }
        _ => Err("relâcher sur un orifice libre (cercle) ou sur une conduite".to_owned()),
    };
    match result {
        Ok(msg) => {
            doc.checkpoint_from(before);
            doc.pipe = None;
            doc.message = Some(msg);
        }
        Err(e) => {
            doc.circuit = before;
            doc.message = Some(format!("Conduite non tracée : {e}."));
        }
    }
}

/// Pression et débit d'une conduite, dans une bulle sous le curseur.
fn pipe_bubble(
    ctx: &egui::Context,
    pal: &Palette,
    doc: &Document,
    run: &crate::simulation::Run,
    index: usize,
    at: Pos2,
) {
    use crate::simulation::{color_scale_bar, fr, PressureClass};
    let Some(conn) = doc.circuit.connections.get(index) else {
        return;
    };
    let bar = run.pressure(&doc.circuit, &conn.a);
    let flow_text = run.pipe_flow_text(&doc.circuit, index);
    let class = PressureClass::of(bar, color_scale_bar(&doc.circuit));
    egui::Area::new(egui::Id::new("hp_bulle_conduite"))
        .order(egui::Order::Tooltip)
        .fixed_pos(at + vec2(16.0, 18.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(pal.panel)
                .stroke(Stroke::new(1.0_f32, class.color()))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    egui::Grid::new("hp_bulle_grille")
                        .num_columns(2)
                        .spacing([10.0, 2.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Pression").color(pal.text_dim));
                            ui.label(
                                egui::RichText::new(format!("{} bar", fr(bar, 2)))
                                    .monospace()
                                    .color(class.color()),
                            );
                            ui.end_row();
                            ui.label(egui::RichText::new("Débit").color(pal.text_dim));
                            ui.label(egui::RichText::new(flow_text).monospace());
                            ui.end_row();
                        });
                    ui.label(egui::RichText::new(class.label()).size(11.5).color(pal.text_dim));
                });
        });
}

/// Petite étiquette de valeur (fond, bord, texte à chasse fixe).
fn value_badge(painter: &Painter, at: Pos2, align: Align2, text: &str, pal: &Palette, accent: Color32) {
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::monospace(12.0), pal.text);
    let size = galley.size() + vec2(10.0, 4.0);
    let rect = align.anchor_size(at, size);
    painter.rect(
        rect,
        CornerRadius::same(4),
        pal.panel,
        Stroke::new(1.0_f32, accent),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + vec2(5.0, 2.0), galley, pal.text);
}

/// Valeur lue par chaque manomètre et débitmètre pendant la simulation.
fn paint_instrument_values(
    painter: &Painter,
    doc: &Document,
    run: &crate::simulation::Run,
    tf: &Transform,
    pal: &Palette,
) {
    use crate::simulation::{color_scale_bar, fr, PressureClass};
    let scale = color_scale_bar(&doc.circuit);
    for c in &doc.circuit.components {
        let (text, accent) = match c.kind() {
            ComponentKind::PressureGauge => {
                let bar = run.pressure(&doc.circuit, &PortRef::new(c.id, "port"));
                (format!("{} bar", fr(bar, 1)), PressureClass::of(bar, scale).color())
            }
            ComponentKind::FlowMeter => {
                let q = run
                    .engine
                    .flow_lpm(&doc.circuit, &PortRef::new(c.id, "in"))
                    .unwrap_or(0.0);
                (format!("{} L/min", fr(q, 2)), pal.accent)
            }
            ComponentKind::Wattmeter => {
                let w = run.engine.power_w(&doc.circuit, c.id).unwrap_or(0.0);
                (format!("{} W", fr(w, 0)), pal.accent)
            }
            ComponentKind::ElectricMotor => {
                let Params::ElectricMotor { rated_power_kw, .. } = c.params else {
                    continue;
                };
                let shaft = run.engine.shaft_power_w(&doc.circuit, c.id).unwrap_or(0.0);
                let electrical = run.engine.electrical_power_w(&doc.circuit, c.id).unwrap_or(0.0);
                let overload = shaft > rated_power_kw * 1000.0;
                let text = format!(
                    "utile {} W · absorbe {} W{}",
                    fr(shaft, 0),
                    fr(electrical, 0),
                    if overload { " · surcharge" } else { "" }
                );
                (text, if overload { pal.error } else { pal.accent })
            }
            ComponentKind::SuctionCup => {
                let Params::SuctionCup {
                    diameter_mm,
                    load_mass_kg,
                } = c.params
                else {
                    continue;
                };
                let bar = run.pressure(&doc.circuit, &PortRef::new(c.id, "port"));
                let force = (-bar).max(0.0) * 1.0e5 * hydropneu_core::calc::disc_area_cm2(diameter_mm) * 1.0e-4;
                let holds = force > load_mass_kg * hydropneu_core::units::GRAVITY;
                let text = format!(
                    "{} bar · {} N · {}",
                    fr(bar, 2),
                    fr(force, 0),
                    if holds { "tient" } else { "lâche" }
                );
                (text, if holds { pal.accent } else { pal.error })
            }
            ComponentKind::RotaryActuator => {
                let text = run
                    .engine
                    .rotation(c.id)
                    .map_or("—".to_owned(), |(a, w)| format!("{} ° · {} °/s", fr(a, 0), fr(w, 0)));
                (text, pal.accent)
            }
            ComponentKind::TimerCoil => match run.engine.timer_remaining_s(c.id) {
                Some(s) => (format!("reste {} s", fr(s, 1)), pal.accent),
                None => continue,
            },
            ComponentKind::Load => {
                let text = run
                    .engine
                    .load_force_n(&doc.circuit, c.id)
                    .map_or("vérin ?".to_owned(), |f| format!("{} N", fr(f, 0)));
                (text, pal.accent)
            }
            ComponentKind::Tachometer => {
                let text = match c.params {
                    Params::Tachometer { shaft: Some(shaft) } => run
                        .engine
                        .shaft_speed_rpm(shaft)
                        .map_or("—".to_owned(), |n| format!("{} tr/min", fr(n, 0))),
                    _ => "arbre ?".to_owned(),
                };
                (text, pal.accent)
            }
            _ => continue,
        };
        // À droite du symbole, sous le repère (écrit en haut à droite).
        let r = shown_bounds(doc, c, tf);
        // Moteur : au-dessus, vers la gauche, pour ne pas couvrir sa pompe
        // ni passer sous la légende.
        let (at, align) = if c.kind() == ComponentKind::ElectricMotor {
            (r.right_top() - vec2(0.0, 6.0), Align2::RIGHT_BOTTOM)
        } else {
            (r.right_bottom() + vec2(6.0, 0.0), Align2::LEFT_BOTTOM)
        };
        value_badge(painter, at, align, &text, pal, accent);
    }
}

/// Orifices libres, dessinés selon leur énergie ([`paint_end`]) ; celui sous le curseur est mis en valeur.
fn paint_free_ports(painter: &Painter, doc: &Document, tf: &Transform, pal: &Palette, hovered: Option<&PortRef>) {
    let wiring = matches!(doc.drag, Drag::Wire { .. });
    let r = (0.32 * tf.scale).clamp(2.5, 6.0);
    for c in &doc.circuit.components {
        for spec in c.params.ports() {
            let port = PortRef::new(c.id, spec.id);
            // Borne électrique déjà raccordée : montrée seulement pendant un
            // tracé, pour y ajouter un fil.
            let extra = wiring && spec.domain == PortDomain::Electrical;
            if doc.circuit.is_connected(&port) && !extra {
                continue;
            }
            let Some(w) = sym::port_world(c, spec.id) else { continue };
            let at = tf.to_screen(w);
            if hovered == Some(&port) {
                painter.circle(at, r * 1.6, pal.accent_soft, Stroke::new(1.5_f32, pal.accent));
            } else {
                // Un échappement libre n'est pas un défaut : il s'ouvre à l'air.
                let color = if wiring {
                    pal.accent
                } else if spec.vent {
                    pal.text_dim
                } else {
                    pal.error.gamma_multiply(0.8)
                };
                let domain = match (spec.domain, doc.circuit.workspace.fluid()) {
                    (PortDomain::Fluid, hydropneu_core::WorkFluid::Air) => PortDomain::Pneumatic,
                    (d, _) => d,
                };
                paint_end(painter, at, r, domain, pal.canvas, Stroke::new(1.2_f32, color));
            }
        }
    }
}

/// Conduite en cours de tracé, en pointillés jusqu'au curseur.
fn paint_wire_preview(painter: &Painter, doc: &Document, tf: &Transform, pal: &Palette, from: &WireStart, to: V) {
    let (start, axis) = match from {
        WireStart::Port(p) => {
            let Some(c) = doc.circuit.component(p.component) else {
                return;
            };
            let Some(w) = sym::port_world(c, &p.port) else { return };
            (w, sym::port_axis(c.kind(), &p.port, c.rotation))
        }
        WireStart::Pipe { at, .. } => ([at.x as f32, at.y as f32], None),
    };
    let pts = sym::orthogonal_route(&[start, to], axis, None);
    let screen: Vec<Pos2> = pts.iter().map(|v| tf.to_screen(*v)).collect();
    let stroke = Stroke::new(line_width(Line::Normal, tf.scale), pal.accent);
    for w in screen.windows(2) {
        painter.extend(Shape::dashed_line(&[w[0], w[1]], stroke, 6.0, 4.0));
    }
    if let WireStart::Pipe { .. } = from {
        painter.circle_filled(screen[0], (0.35 * tf.scale).clamp(2.5, 6.0), pal.accent);
    }
}

/// Couleur d'une liaison. À l'arrêt, celle de son énergie ; en simulation,
/// la pression, ou le potentiel d'un fil (+ 24 V marron, 0 V bleu, hors
/// tension gris).
fn line_color(doc: &Document, conn: &Connection, domain: PortDomain, pal: &Palette) -> Color32 {
    use hydropneu_core::sim::Potential;
    match (domain, &doc.run) {
        (PortDomain::Mechanical, _) => pal.shaft,
        (PortDomain::Electrical, None) => pal.wire,
        (PortDomain::Electrical, Some(run)) => match run.engine.potential(&doc.circuit, &conn.a) {
            Some(Potential::Plus) => Color32::from_rgb(0xc0, 0x6a, 0x2b),
            Some(Potential::Zero) => Color32::from_rgb(0x2f, 0x7f, 0xd6),
            _ => pal.pipe,
        },
        (PortDomain::Pneumatic, None) => pal.air,
        (_, None) => pal.oil,
        (_, Some(run)) => crate::simulation::PressureClass::of(
            run.pressure(&doc.circuit, &conn.a),
            crate::simulation::color_scale_bar(&doc.circuit),
        )
        .color(),
    }
}

/// Extrémité d'une liaison ou orifice libre : disque plein pour l'huile,
/// cercle creux pour l'air, carré pour l'électricité.
fn paint_end(painter: &Painter, at: Pos2, r: f32, domain: PortDomain, fill: Color32, stroke: Stroke) {
    if domain == PortDomain::Electrical {
        let square = Rect::from_center_size(at, vec2(1.8 * r, 1.8 * r));
        painter.rect(square, CornerRadius::ZERO, fill, stroke, StrokeKind::Middle);
        return;
    }
    painter.circle(at, r, fill, stroke);
    if !matches!(domain, PortDomain::Pneumatic | PortDomain::Mechanical) {
        painter.circle_filled(at, 0.45 * r, stroke.color);
    }
}

/// Extrémités des liaisons, sauf aux raccords en T (déjà marqués d'un point).
fn paint_line_ends(painter: &Painter, doc: &Document, tf: &Transform, pal: &Palette) {
    let r = (0.24 * tf.scale).clamp(1.8, 4.5);
    for conn in &doc.circuit.connections {
        let domain = doc.circuit.line_domain(conn);
        if domain == PortDomain::Mechanical {
            continue;
        }
        let color = line_color(doc, conn, domain, pal);
        let fill = if domain == PortDomain::Pneumatic {
            pal.canvas
        } else {
            color
        };
        for end in [&conn.a, &conn.b] {
            let Some(c) = doc.circuit.component(end.component) else {
                continue;
            };
            if c.kind() == ComponentKind::Tee {
                continue;
            }
            if let Some(w) = sym::port_world(c, &end.port) {
                paint_end(painter, tf.to_screen(w), r, domain, fill, Stroke::new(1.2_f32, color));
            }
        }
    }
}

fn paint_connection(
    painter: &Painter,
    doc: &Document,
    conn: &Connection,
    tf: &Transform,
    pal: &Palette,
    highlight: Option<Color32>,
) {
    let Some(pts) = route(doc, conn) else { return };
    let domain = doc.circuit.line_domain(conn);
    let color = line_color(doc, conn, domain, pal);
    if domain == PortDomain::Electrical {
        let screen: Vec<Pos2> = pts.iter().map(|v| tf.to_screen(*v)).collect();
        let width = if highlight.is_some() { 2.0 } else { 1.0 };
        painter.add(Shape::line(
            screen,
            Stroke::new(line_width(Line::Thin, tf.scale) * width, highlight.unwrap_or(color)),
        ));
        return;
    }
    if domain == PortDomain::Mechanical {
        // Arbre : trait double.
        let half = 0.22 * tf.scale;
        let stroke = Stroke::new(line_width(Line::Thin, tf.scale), highlight.unwrap_or(pal.shaft));
        for w in pts.windows(2) {
            let (a, b) = (tf.to_screen(w[0]), tf.to_screen(w[1]));
            let n = (b - a).normalized().rot90() * half;
            painter.line_segment([a + n, b + n], stroke);
            painter.line_segment([a - n, b - n], stroke);
        }
    } else {
        let screen: Vec<Pos2> = pts.iter().map(|v| tf.to_screen(*v)).collect();
        let width = if doc.run.is_some() { 1.6 } else { 1.0 };
        let (color, width) = match highlight {
            Some(h) => (h, width * 1.8),
            None => (color, width),
        };
        painter.add(Shape::line(
            screen,
            Stroke::new(line_width(Line::Normal, tf.scale) * width, color),
        ));
    }
}

/// Partie électrique : contact actionné, bobine ou voyant alimenté.
fn elec_active(doc: &Document, c: &Component) -> bool {
    if let Params::ManualSwitch { actuated, .. } = c.params {
        return actuated;
    }
    let Some(run) = &doc.run else { return false };
    match c.params {
        Params::RelayContact { normally_open, .. }
        | Params::LimitSwitch { normally_open, .. }
        | Params::PressureSwitch { normally_open, .. } => run.engine.contact_closed(c.id) == normally_open,
        Params::RelayCoil | Params::TimerCoil { .. } | Params::SolenoidCoil { .. } | Params::Lamp => {
            run.engine.energized(c.id)
        }
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_component(
    painter: &Painter,
    tag: &str,
    c: &Component,
    tf: &Transform,
    pal: &Palette,
    state: (bool, bool),
    (prims, tag_at): (Vec<sym::Prim>, sym::V),
    bounds: Rect,
) {
    let (selected, hovered) = state;
    let frame = bounds.expand((0.6 * tf.scale).max(4.0));
    if selected {
        painter.rect(
            frame,
            CornerRadius::same(6),
            pal.accent_soft.gamma_multiply(0.45),
            Stroke::new(1.5_f32, pal.accent),
            StrokeKind::Middle,
        );
    } else if hovered {
        painter.rect_stroke(
            frame,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, pal.border),
            StrokeKind::Middle,
        );
    }
    paint_prims(painter, &prims, &|v| tf.to_screen(sym::to_world(c, v)), tf.scale, pal);
    if c.kind() != ComponentKind::Tee {
        painter.text(
            tf.to_screen(tag_at),
            Align2::LEFT_TOP,
            tag,
            FontId::proportional((0.95 * tf.scale).clamp(9.0, 18.0)),
            if selected { pal.accent } else { pal.text_dim },
        );
    }
}

/// Ajuste zoom et décalage pour voir tout le schéma.
pub fn fit(doc: &mut Document, rect: Rect) {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut grow = |x0: f32, y0: f32, x1: f32, y1: f32| b = [b[0].min(x0), b[1].min(y0), b[2].max(x1), b[3].max(y1)];
    for c in &doc.circuit.components {
        let [x0, y0, x1, y1] = sym::world_bounds(c);
        grow(x0, y0, x1 + 4.0, y1);
    }
    for w in doc.circuit.connections.iter().flat_map(|c| &c.waypoints) {
        grow(w.x as f32, w.y as f32, w.x as f32, w.y as f32);
    }
    if b[0] > b[2] || rect.width() < 10.0 {
        doc.view.zoom = 1.0;
        doc.view.offset = Vec2::ZERO;
        return;
    }
    let (w, h) = ((b[2] - b[0]).max(10.0), (b[3] - b[1]).max(10.0));
    let zoom = ((rect.width() / (w * GRID_PX)).min(rect.height() / (h * GRID_PX)) * 0.82).clamp(ZOOM_MIN, ZOOM_MAX);
    doc.view.zoom = zoom;
    let center = vec2((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    doc.view.offset = -center * GRID_PX * zoom;
}

/// Zoom autour d'un point de l'écran.
pub fn zoom_about(doc: &mut Document, rect: Rect, anchor: Pos2, factor: f32) {
    let tf = Transform::of(rect, &doc.view);
    let w = tf.to_world(anchor);
    doc.view.zoom = (doc.view.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
    let scale = GRID_PX * doc.view.zoom;
    // anchor = center + offset + w·scale
    doc.view.offset = anchor - rect.center() - vec2(w[0], w[1]) * scale;
}

/// Point actuellement visé, au centre de la zone (pour insérer un composant).
pub fn view_center(doc: &Document) -> GridPos {
    let rect = doc.view.canvas_rect;
    if !rect.is_positive() {
        return GridPos::default();
    }
    let [x, y] = Transform::of(rect, &doc.view).to_world(rect.center());
    GridPos::new(x.round() as i32, y.round() as i32)
}

/// Dessine la zone de schéma et traite la souris. Renvoie la réponse de la zone.
pub fn show(ui: &mut Ui, pal: &Palette, doc: &mut Document) -> Response {
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    doc.view.canvas_rect = rect;
    if doc.view.fit_pending && rect.width() > 10.0 {
        fit(doc, rect);
        doc.view.fit_pending = false;
    }

    // Zoom : molette, pincement.
    if let Some(hover) = resp.hover_pos() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let factor = pinch * (scroll * 0.0015).exp();
        if (factor - 1.0).abs() > 1e-4 {
            zoom_about(doc, rect, hover, factor);
        }
    }

    animate_valves(ui.ctx(), doc);
    doc.circuit.place_loads();
    let tf = Transform::of(rect, &doc.view);
    doc.hovered = resp.hover_pos().and_then(|p| hit(doc, &tf, p));

    let hover_port = resp.hover_pos().and_then(|p| free_port_at(doc, &tf, p));
    let hover_pipe = resp
        .hover_pos()
        .filter(|_| doc.hovered.is_none())
        .and_then(|p| pipe_at(doc, &tf, p));

    press_and_release(ui, doc, &tf, resp.hover_pos());

    // Glisser : tracer une conduite depuis un orifice libre ou une conduite,
    // déplacer un composant, ou déplacer la vue. Pas pendant l'appui sur un
    // bouton-poussoir : le distributeur ne doit pas bouger sous le doigt.
    if resp.drag_started() && doc.held.is_some() {
        doc.drag = Drag::None;
    } else if resp.drag_started() {
        let origin = ui.input(|i| i.pointer.press_origin());
        let pan_button = ui.input(|i| i.pointer.middle_down() || i.pointer.secondary_down());
        doc.drag = match origin.filter(|_| !pan_button) {
            None => Drag::Pan,
            Some(o) => {
                let to = tf.to_world(o);
                if let Some((port, _)) = free_port_at(doc, &tf, o) {
                    Drag::Wire {
                        from: WireStart::Port(port),
                        to,
                    }
                } else if let Some(id) = hit(doc, &tf, o) {
                    doc.selection = Some(id);
                    doc.pipe = None;
                    let start = doc.circuit.component(id).map(|c| c.pos).unwrap_or_default();
                    Drag::Move {
                        id,
                        start,
                        origin: to,
                        moved: false,
                    }
                } else if let Some(hit) = pipe_at(doc, &tf, o).filter(|h| h.fluid) {
                    Drag::Wire {
                        from: WireStart::Pipe {
                            index: hit.index,
                            at: hit.at,
                            before: hit.before,
                            after: hit.after,
                        },
                        to,
                    }
                } else {
                    Drag::Pan
                }
            }
        };
    }
    if resp.dragged() {
        let pointer = resp.interact_pointer_pos();
        match &mut doc.drag {
            Drag::Pan => doc.view.offset += resp.drag_delta(),
            Drag::Wire { to, .. } => {
                if let Some(p) = pointer {
                    *to = tf.to_world(p);
                }
            }
            Drag::Move {
                id,
                start,
                origin,
                moved,
            } => {
                let (id, start, origin) = (*id, *start, *origin);
                if let Some(p) = pointer {
                    let w = tf.to_world(p);
                    let target = GridPos::new(
                        start.x + (w[0] - origin[0]).round() as i32,
                        start.y + (w[1] - origin[1]).round() as i32,
                    );
                    // En marche, une charge est dessinée au bout de la tige
                    // sortie, loin de sa place : elle se déplace à l'arrêt.
                    let running = doc.run.is_some();
                    let current = doc
                        .circuit
                        .component(id)
                        .filter(|c| !(running && c.kind() == ComponentKind::Load))
                        .map(|c| c.pos);
                    if current.is_some_and(|pos| pos != target) {
                        if !*moved {
                            *moved = true;
                            doc.checkpoint();
                        }
                        if let Some(c) = doc.circuit.component_mut(id) {
                            c.pos = target;
                        }
                        doc.circuit.reroute(id);
                        doc.circuit.attach_load(id);
                    }
                }
            }
            Drag::None => {}
        }
    }
    if resp.drag_stopped() {
        if matches!(doc.drag, Drag::Move { moved: true, .. }) {
            doc.drop_empty_checkpoint();
        }
        if let Drag::Wire { from, .. } = std::mem::take(&mut doc.drag) {
            let end = resp.interact_pointer_pos().or(resp.hover_pos());
            if let Some(end) = end {
                finish_wire(doc, &tf, from, end);
            }
        }
        doc.drag = Drag::None;
    }

    // Clic : sélection (composant, sinon conduite), et manœuvre d'un
    // distributeur sur la case visée.
    if resp.clicked() {
        let pointer = resp.interact_pointer_pos();
        doc.selection = pointer.and_then(|p| hit(doc, &tf, p));
        doc.pipe = match (doc.selection, pointer) {
            (None, Some(p)) => pipe_at(doc, &tf, p).map(|h| h.index),
            _ => None,
        };
        if let (Some(id), Some(p)) = (doc.selection, pointer) {
            // Une case momentanée a déjà été prise à l'appui (et rendue au relâchement).
            let cell = cell_under(doc, &tf, id, p);
            if let (Some(cell), Some(c)) = (cell, doc.circuit.component_mut(id)) {
                // Interrupteur à accrochage : un clic le bascule.
                let cell = match c.params {
                    Params::ManualSwitch {
                        latching: true,
                        actuated,
                        ..
                    } => usize::from(actuated),
                    _ => cell,
                };
                if !c.params.is_momentary(cell) && c.params.set_cell(cell) {
                    doc.dirty = true;
                }
            }
        }
    }

    // Dessin.
    let tf = Transform::of(rect, &doc.view);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(10), pal.canvas);
    paint_grid(&painter, rect.shrink(1.0), &tf, pal);
    for (i, conn) in doc.circuit.connections.iter().enumerate() {
        let highlight = if doc.pipe == Some(i) {
            Some(pal.accent)
        } else if hover_pipe.as_ref().is_some_and(|h| h.index == i)
            && matches!(doc.drag, Drag::None)
            && doc.run.is_none()
        {
            // En simulation, la conduite survolée garde sa couleur de pression (bulle à la place).
            Some(pal.accent.gamma_multiply(0.6))
        } else {
            None
        };
        paint_connection(&painter, doc, conn, &tf, pal, highlight);
    }
    for c in &doc.circuit.components {
        let state = (doc.selection == Some(c.id), doc.hovered == Some(c.id));
        let dynamic = Dynamic {
            extension: doc.run.as_ref().map_or(0.0, |r| {
                r.engine
                    .rod(c.id)
                    .map(|rod| rod.extension)
                    .or_else(|| load_extension(doc, c).map(f64::from))
                    .or_else(|| {
                        let (angle, _) = r.engine.rotation(c.id)?;
                        match c.params {
                            Params::RotaryActuator { angle_deg, .. } => Some(angle / angle_deg.max(1.0)),
                            _ => None,
                        }
                    })
                    .unwrap_or(0.0) as f32
            }),
            valve_shift: doc.valve_shifts.get(&c.id).copied().unwrap_or(0.0),
            active: elec_active(doc, c),
            ..Dynamic::default()
        };
        paint_component(
            &painter,
            &sym::shown_tag(&doc.circuit, c),
            c,
            &tf,
            pal,
            state,
            (sym::component_symbol(&doc.circuit, c, dynamic), {
                let [x, y] = sym::tag_anchor(c, dynamic.valve_shift);
                let d = load_offset(doc, c);
                [x + d.x, y + d.y]
            }),
            shown_bounds(doc, c, &tf),
        );
    }
    if let Some(run) = &doc.run {
        paint_instrument_values(&painter, doc, run, &tf, pal);
    }
    paint_line_ends(&painter, doc, &tf, pal);
    paint_free_ports(&painter, doc, &tf, pal, hover_port.as_ref().map(|(p, _)| p));
    if let Drag::Wire { from, to } = &doc.drag {
        paint_wire_preview(&painter, doc, &tf, pal, from, *to);
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, pal.border),
        StrokeKind::Inside,
    );

    if let (Some(run), Some(hit), Some(pointer), Drag::None) = (&doc.run, &hover_pipe, resp.hover_pos(), &doc.drag) {
        if hit.fluid {
            pipe_bubble(ui.ctx(), pal, doc, run, hit.index, pointer);
        }
    }

    match doc.drag {
        Drag::Pan => ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing),
        Drag::Move { .. } => ui.ctx().set_cursor_icon(egui::CursorIcon::Move),
        Drag::Wire { .. } => ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair),
        Drag::None if hover_port.is_some() || hover_pipe.as_ref().is_some_and(|h| h.fluid) => {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair)
        }
        Drag::None if doc.hovered.is_some() => ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand),
        Drag::None => {}
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydropneu_core::examples::montage1;

    #[test]
    fn transform_round_trip() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let view = View {
            offset: vec2(13.0, -7.0),
            zoom: 1.7,
            ..View::default()
        };
        let tf = Transform::of(rect, &view);
        let w = tf.to_world(tf.to_screen([3.5, -2.0]));
        assert!((w[0] - 3.5).abs() < 1e-4 && (w[1] + 2.0).abs() < 1e-4);
    }

    /// La marque de temporisation, à gauche de la lame, fait partie du contact.
    #[test]
    fn a_click_on_the_delay_mark_selects_the_contact() {
        let mut c = hydropneu_core::Circuit::new("temporisé");
        let timer = c.add(ComponentKind::TimerCoil.default_params(), GridPos::new(0, 0));
        let relay = c.add(Params::RelayCoil, GridPos::new(20, 0));
        for (k, wanted) in [(timer, true), (relay, false)] {
            let params = Params::RelayContact {
                relay: Some(k),
                normally_open: true,
            };
            let id = c.add(params, GridPos::new(40, 20));
            let doc = Document::new(c.clone());
            let tf = Transform::of(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)), &doc.view);
            let at = tf.to_screen(sym::to_world(c.component(id).unwrap(), [-3.1, 0.0]));
            assert_eq!(hit(&doc, &tf, at) == Some(id), wanted);
            c.remove(id);
        }
    }

    #[test]
    fn zoom_keeps_the_anchor_fixed() {
        let mut doc = Document::new(montage1());
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let anchor = pos2(250.0, 410.0);
        let before = Transform::of(rect, &doc.view).to_world(anchor);
        zoom_about(&mut doc, rect, anchor, 1.8);
        let after = Transform::of(rect, &doc.view).to_world(anchor);
        assert!((before[0] - after[0]).abs() < 1e-3 && (before[1] - after[1]).abs() < 1e-3);
    }

    #[test]
    fn fit_shows_every_component() {
        let mut doc = Document::new(montage1());
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        fit(&mut doc, rect);
        let tf = Transform::of(rect, &doc.view);
        for c in &doc.circuit.components {
            assert!(rect.contains_rect(screen_bounds(c, &tf)), "{}", c.tag);
        }
    }

    #[test]
    fn every_connection_has_a_route() {
        let doc = Document::new(montage1());
        for conn in &doc.circuit.connections {
            let pts = route(&doc, conn).expect("route");
            // Conduites orthogonales : chaque segment est horizontal ou vertical.
            for w in pts.windows(2) {
                assert!(
                    (w[0][0] - w[1][0]).abs() < 1e-3 || (w[0][1] - w[1][1]).abs() < 1e-3,
                    "{:?} → {:?}",
                    conn.a,
                    conn.b
                );
            }
        }
    }

    #[test]
    fn clicking_a_cell_hits_the_valve() {
        let mut doc = Document::new(montage1());
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        fit(&mut doc, rect);
        let tf = Transform::of(rect, &doc.view);
        let valve = doc
            .circuit
            .components
            .iter()
            .find(|c| c.kind() == ComponentKind::Valve43)
            .unwrap();
        let p = tf.to_screen(sym::to_world(valve, [6.0, 0.0]));
        assert_eq!(hit(&doc, &tf, p), Some(valve.id));
    }

    /// Pompe P1 en (0, 0) et réservoir R1 en (12, 8), sans conduite ; vue fixe.
    fn bench() -> (Document, Transform, ComponentId, ComponentId) {
        let mut c = hydropneu_core::Circuit::new("essai");
        let pump = c.add(ComponentKind::FixedPump.default_params(), GridPos::new(0, 0));
        let tank = c.add(ComponentKind::Tank.default_params(), GridPos::new(12, 8));
        let doc = Document::new(c);
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let tf = Transform::of(rect, &View::default());
        (doc, tf, pump, tank)
    }

    fn port_screen(doc: &Document, tf: &Transform, id: ComponentId, port: &str) -> Pos2 {
        tf.to_screen(sym::port_world(doc.circuit.component(id).unwrap(), port).unwrap())
    }

    #[test]
    fn a_wire_links_two_free_ports() {
        let (mut doc, tf, pump, tank) = bench();
        let from = port_screen(&doc, &tf, pump, "in") + vec2(2.0, -1.0);
        let (port, _) = free_port_at(&doc, &tf, from).expect("orifice d'aspiration");
        assert_eq!(port, PortRef::new(pump, "in"));
        let to = port_screen(&doc, &tf, tank, "port");
        finish_wire(&mut doc, &tf, WireStart::Port(port), to);
        assert_eq!(doc.circuit.connections.len(), 1, "{:?}", doc.message);
        assert!(doc.can_undo());
        // Un orifice relié n'est plus « libre ».
        assert!(free_port_at(&doc, &tf, from).is_none());
        doc.undo();
        assert!(doc.circuit.connections.is_empty());
    }

    #[test]
    fn dropping_on_a_pipe_inserts_a_tee() {
        let (mut doc, tf, pump, tank) = bench();
        let to = port_screen(&doc, &tf, tank, "port");
        finish_wire(&mut doc, &tf, WireStart::Port(PortRef::new(pump, "in")), to);
        let pts = route(&doc, &doc.circuit.connections[0]).unwrap();
        // Un deuxième réservoir, piqué au milieu du premier segment.
        let other = doc
            .circuit
            .add(ComponentKind::Tank.default_params(), GridPos::new(-10, 10));
        let mid = [(pts[0][0] + pts[1][0]) / 2.0, (pts[0][1] + pts[1][1]) / 2.0];
        let hit = pipe_at(&doc, &tf, tf.to_screen(mid)).expect("conduite visée");
        assert_eq!(hit.index, 0);
        finish_wire(
            &mut doc,
            &tf,
            WireStart::Port(PortRef::new(other, "port")),
            tf.to_screen(mid),
        );
        let tees: Vec<_> = doc
            .circuit
            .components
            .iter()
            .filter(|c| c.kind() == ComponentKind::Tee)
            .collect();
        assert_eq!(tees.len(), 1, "{:?}", doc.message);
        assert_eq!(doc.circuit.connections.len(), 3);
        // Les trois voies du T sont reliées (seuls l'arbre et le refoulement de P1 restent libres).
        let issues = doc.circuit.issues();
        assert!(issues.iter().all(|i| i.to_string().starts_with("P1")), "{issues:?}");
        // Le tracé de la conduite coupée passe toujours par les mêmes points.
        let tee = tees[0].pos;
        assert_eq!(hit.at, tee);
    }

    #[test]
    fn a_pipe_can_be_tapped_towards_a_port() {
        let (mut doc, tf, pump, tank) = bench();
        let to = port_screen(&doc, &tf, tank, "port");
        finish_wire(&mut doc, &tf, WireStart::Port(PortRef::new(pump, "in")), to);
        let pts = route(&doc, &doc.circuit.connections[0]).unwrap();
        let mid = [(pts[0][0] + pts[1][0]) / 2.0, (pts[0][1] + pts[1][1]) / 2.0];
        let hit = pipe_at(&doc, &tf, tf.to_screen(mid)).unwrap();
        let from = WireStart::Pipe {
            index: hit.index,
            at: hit.at,
            before: hit.before,
            after: hit.after,
        };
        let out = port_screen(&doc, &tf, pump, "out");
        finish_wire(&mut doc, &tf, from, out);
        assert_eq!(doc.circuit.connections.len(), 3, "{:?}", doc.message);
    }

    #[test]
    fn a_wire_dropped_in_the_void_changes_nothing() {
        let (mut doc, tf, pump, _) = bench();
        let before = doc.circuit.clone();
        finish_wire(&mut doc, &tf, WireStart::Port(PortRef::new(pump, "in")), pos2(5.0, 5.0));
        assert_eq!(doc.circuit, before);
        assert!(!doc.can_undo());
        assert!(doc.message.as_deref().is_some_and(|m| m.contains("non tracée")));
    }

    #[test]
    fn a_shaft_cannot_join_a_pipe() {
        let (mut doc, tf, pump, tank) = bench();
        let motor = doc
            .circuit
            .add(ComponentKind::ElectricMotor.default_params(), GridPos::new(-20, 0));
        let to = port_screen(&doc, &tf, tank, "port");
        finish_wire(&mut doc, &tf, WireStart::Port(PortRef::new(motor, "shaft")), to);
        assert!(doc.circuit.connections.is_empty());
        let _ = pump;
    }
}
