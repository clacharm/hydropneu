//! Zone de schéma : grille, conduites, symboles, sélection, zoom et déplacements.

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2,
};
use hydropneu_core::{Component, ComponentId, ComponentKind, Connection, GridPos, PortDomain};
use hydropneu_symbols::{self as sym, Dynamic, Line, Paint, Prim, V};
use hydropneu_ui::Palette;

use crate::document::{Document, Drag, View};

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

/// Composant sous un point de l'écran (le dernier dessiné l'emporte).
fn hit(doc: &Document, tf: &Transform, p: Pos2) -> Option<ComponentId> {
    let margin = (0.4 * tf.scale).max(3.0);
    doc.circuit
        .components
        .iter()
        .rev()
        .find(|c| screen_bounds(c, tf).expand(margin).contains(p))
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
    let [x0, y0, x1, y1] = sym::bounds(kind);
    let (w, h) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    let scale = (rect.width() / w).min(rect.height() / h).min(4.5);
    let center = vec2((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let origin = rect.center() - center * scale;
    let mut icon_pal = *pal;
    icon_pal.canvas = Color32::TRANSPARENT;
    let prims = sym::symbol(&kind.default_params(), Dynamic::default());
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

/// Couleur d'une conduite à la pression `bar` (échelle `scale`) pendant la
/// simulation : gris au repos, vers le rouge sous pression, bleu en dépression.
pub fn pressure_color(bar: f64, scale: f64, pal: &Palette) -> Color32 {
    const HIGH: Color32 = Color32::from_rgb(0xe5, 0x48, 0x4d);
    const LOW: Color32 = Color32::from_rgb(0x3e, 0x8e, 0xde);
    let rest = pal.pipe;
    if bar < -0.05 {
        lerp(rest, LOW, (-bar as f32).clamp(0.3, 1.0))
    } else {
        // Racine : les faibles pressions (retour, gavage) restent visibles.
        lerp(rest, HIGH, ((bar / scale).clamp(0.0, 1.0) as f32).sqrt())
    }
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn paint_connection(painter: &Painter, doc: &Document, conn: &Connection, tf: &Transform, pal: &Palette) {
    let Some(pts) = route(doc, conn) else { return };
    let mechanical = doc
        .circuit
        .component(conn.a.component)
        .and_then(|c| c.kind().port(&conn.a.port))
        .is_some_and(|p| p.domain == PortDomain::Mechanical);
    if mechanical {
        // Arbre : trait double.
        let half = 0.22 * tf.scale;
        let stroke = Stroke::new(line_width(Line::Thin, tf.scale), pal.shaft);
        for w in pts.windows(2) {
            let (a, b) = (tf.to_screen(w[0]), tf.to_screen(w[1]));
            let n = (b - a).normalized().rot90() * half;
            painter.line_segment([a + n, b + n], stroke);
            painter.line_segment([a - n, b - n], stroke);
        }
    } else {
        let screen: Vec<Pos2> = pts.iter().map(|v| tf.to_screen(*v)).collect();
        let (color, width) = match &doc.run {
            Some(run) => (
                pressure_color(
                    run.pressure(&doc.circuit, &conn.a),
                    crate::simulation::color_scale_bar(&doc.circuit),
                    pal,
                ),
                1.6,
            ),
            None => (pal.pipe, 1.0),
        };
        painter.add(Shape::line(
            screen,
            Stroke::new(line_width(Line::Normal, tf.scale) * width, color),
        ));
    }
}

fn paint_component(
    painter: &Painter,
    c: &Component,
    tf: &Transform,
    pal: &Palette,
    state: (bool, bool),
    dynamic: Dynamic,
) {
    let (selected, hovered) = state;
    let frame = screen_bounds(c, tf).expand((0.6 * tf.scale).max(4.0));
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
    let prims = sym::symbol(&c.params, dynamic);
    paint_prims(painter, &prims, &|v| tf.to_screen(sym::to_world(c, v)), tf.scale, pal);
    if c.kind() != ComponentKind::Tee {
        let [_, y0, x1, _] = sym::world_bounds(c);
        painter.text(
            tf.to_screen([x1 + 0.6, y0]),
            Align2::LEFT_TOP,
            &c.tag,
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

    let tf = Transform::of(rect, &doc.view);
    doc.hovered = resp.hover_pos().and_then(|p| hit(doc, &tf, p));

    // Glisser : déplacer un composant, ou la vue.
    if resp.drag_started() {
        let origin = ui.input(|i| i.pointer.press_origin());
        let pan_button = ui.input(|i| i.pointer.middle_down() || i.pointer.secondary_down());
        doc.drag = match origin.and_then(|p| hit(doc, &tf, p)).filter(|_| !pan_button) {
            Some(id) => {
                doc.selection = Some(id);
                let start = doc.circuit.component(id).map(|c| c.pos).unwrap_or_default();
                Drag::Move {
                    id,
                    start,
                    origin: tf.to_world(origin.unwrap_or_default()),
                    moved: false,
                }
            }
            None => Drag::Pan,
        };
    }
    if resp.dragged() {
        match doc.drag {
            Drag::Pan => doc.view.offset += resp.drag_delta(),
            Drag::Move {
                id,
                start,
                origin,
                moved,
            } => {
                if let Some(p) = resp.interact_pointer_pos() {
                    let w = tf.to_world(p);
                    let target = GridPos::new(
                        start.x + (w[0] - origin[0]).round() as i32,
                        start.y + (w[1] - origin[1]).round() as i32,
                    );
                    let current = doc.circuit.component(id).map(|c| c.pos);
                    if current.is_some_and(|pos| pos != target) {
                        if !moved {
                            doc.checkpoint();
                            doc.drag = Drag::Move {
                                id,
                                start,
                                origin,
                                moved: true,
                            };
                        }
                        if let Some(c) = doc.circuit.component_mut(id) {
                            c.pos = target;
                        }
                        doc.circuit.reroute(id);
                    }
                }
            }
            Drag::None => {}
        }
    }
    if resp.drag_stopped() {
        doc.drag = Drag::None;
    }

    // Clic : sélection, et manœuvre d'un distributeur sur la case visée.
    if resp.clicked() {
        let pointer = resp.interact_pointer_pos();
        doc.selection = pointer.and_then(|p| hit(doc, &tf, p));
        if let (Some(id), Some(p)) = (doc.selection, pointer) {
            let w = tf.to_world(p);
            if let Some(c) = doc.circuit.component_mut(id) {
                let local = sym::to_local(c, w);
                if let Some(cell) = sym::cell_at(c.kind(), local) {
                    if c.params.set_cell(cell) {
                        doc.dirty = true;
                    }
                }
            }
        }
    }

    // Dessin.
    let tf = Transform::of(rect, &doc.view);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(10), pal.canvas);
    paint_grid(&painter, rect.shrink(1.0), &tf, pal);
    for conn in &doc.circuit.connections {
        paint_connection(&painter, doc, conn, &tf, pal);
    }
    for c in &doc.circuit.components {
        let state = (doc.selection == Some(c.id), doc.hovered == Some(c.id));
        let dynamic = Dynamic {
            extension: doc
                .run
                .as_ref()
                .and_then(|r| r.engine.rod(c.id))
                .map_or(0.0, |rod| rod.extension as f32),
        };
        paint_component(&painter, c, &tf, pal, state, dynamic);
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, pal.border),
        StrokeKind::Inside,
    );

    match doc.drag {
        Drag::Pan => ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing),
        Drag::Move { .. } => ui.ctx().set_cursor_icon(egui::CursorIcon::Move),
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
}
