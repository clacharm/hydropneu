//! Compte rendu PDF d'un montage : schéma, réglages des composants et du
//! calcul, valeurs mesurées, curseurs et calculs, courbes.
//!
//! Les pages sont composées ici : texte mis en page par egui (mesure et
//! coupure des lignes, polices IBM Plex), schéma tiré du dessin d'export
//! ([`hydropneu_symbols::svg::circuit_drawing`]), courbes peintes par le
//! panneau des courbes hors écran. Le tout devient une liste d'opérations
//! (chemins, cercles, lignes de texte, découpes) que krilla écrit en PDF,
//! texte vectoriel avec sous-ensemble des polices.

use std::sync::Arc;

use egui::epaint::{ClippedShape, ColorMode, Shape};
use egui::{pos2, vec2, Color32, FontFamily, FontId, Galley, Pos2, Rect, Vec2};
use hydropneu_core::{Circuit, ComponentKind, Params};
use hydropneu_symbols::svg::{circuit_drawing, Anchor, Item, Pen, Tone};
use hydropneu_ui::Palette;
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point};
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, LineCap, LineJoin, Stroke, StrokeDash};
use krilla::text::{Font, TextDirection};

use crate::analysis;
use crate::curves::{self, CurvesView};
use crate::document::Document;
use crate::navigator;
use crate::recording::Recording;
use crate::simulation::fr;

/// Parties du compte rendu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sections {
    pub schema: bool,
    pub settings: bool,
    pub values: bool,
    pub curves: bool,
}

impl Default for Sections {
    fn default() -> Self {
        Self {
            schema: true,
            settings: true,
            values: true,
            curves: true,
        }
    }
}

/// A4 portrait et paysage (points).
const PORTRAIT: Vec2 = vec2(595.28, 841.89);
const LANDSCAPE: Vec2 = vec2(841.89, 595.28);
const MARGIN: f32 = 42.0;
/// Hauteur de l'en-tête et du pied de page.
const HEADER: f32 = 26.0;
const FOOTER: f32 = 18.0;

const INK: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1a);
const DIM: Color32 = Color32::from_rgb(0x5b, 0x60, 0x66);
const RULE: Color32 = Color32::from_rgb(0xc9, 0xcd, 0xd2);
const BAND: Color32 = Color32::from_rgb(0xef, 0xf2, 0xf5);
const ACCENT: Color32 = Color32::from_rgb(0x1f, 0x6f, 0xc5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Face {
    Sans,
    Mono,
}

/// Trait : épaisseur, couleur, tirets éventuels (trait, espace).
#[derive(Clone, Copy, Debug)]
struct Line {
    width: f32,
    color: Color32,
    dash: Option<[f32; 2]>,
}

#[derive(Clone, Debug)]
enum Op {
    Path {
        pts: Vec<Pos2>,
        closed: bool,
        fill: Option<Color32>,
        line: Option<Line>,
    },
    Circle {
        c: Pos2,
        r: f32,
        fill: Option<Color32>,
        line: Option<Line>,
    },
    /// Une ligne de texte, depuis son point de base (gauche, ligne de base).
    Text {
        at: Pos2,
        text: String,
        size: f32,
        color: Color32,
        face: Face,
    },
    Clip(Rect),
    Unclip,
}

struct Page {
    size: Vec2,
    ops: Vec<Op>,
}

/// Compositeur de pages.
struct Composer {
    /// Contexte egui hors écran : polices et mise en page du texte, rendu
    /// des courbes.
    ctx: egui::Context,
    pages: Vec<Page>,
    y: f32,
    header: String,
    date: String,
}

impl Composer {
    fn new(header: String, date: String) -> Self {
        let ctx = egui::Context::default();
        hydropneu_ui::fonts::install(&ctx);
        // Les polices sont prêtes après une première image.
        for _ in 0..2 {
            let _ = ctx.run(egui::RawInput::default(), |_| {});
        }
        Self {
            ctx,
            pages: Vec::new(),
            y: 0.0,
            header,
            date,
        }
    }

    fn page_mut(&mut self) -> &mut Page {
        self.pages.last_mut().expect("une page")
    }

    fn size(&self) -> Vec2 {
        self.pages.last().map_or(PORTRAIT, |p| p.size)
    }

    fn width(&self) -> f32 {
        self.size().x - 2.0 * MARGIN
    }

    fn bottom(&self) -> f32 {
        self.size().y - MARGIN - FOOTER
    }

    fn new_page(&mut self, size: Vec2) {
        self.pages.push(Page { size, ops: Vec::new() });
        let left = self.galley(
            &format!("HYDROPNEU — {}", self.header),
            8.5,
            Face::Sans,
            DIM,
            f32::INFINITY,
        );
        let right = self.galley(&self.date.clone(), 8.5, Face::Sans, DIM, f32::INFINITY);
        self.put(&left, pos2(MARGIN, MARGIN));
        self.put(&right, pos2(size.x - MARGIN - right.size().x, MARGIN));
        let y = MARGIN + 14.0;
        self.rule(y, RULE, 0.6);
        self.y = MARGIN + HEADER;
    }

    /// Nouvelle page si `h` ne tient plus.
    fn ensure(&mut self, h: f32) {
        if self.y + h > self.bottom() {
            let size = self.size();
            self.new_page(size);
        }
    }

    fn rule(&mut self, y: f32, color: Color32, width: f32) {
        let x1 = self.size().x - MARGIN;
        self.page_mut().ops.push(Op::Path {
            pts: vec![pos2(MARGIN, y), pos2(x1, y)],
            closed: false,
            fill: None,
            line: Some(Line {
                width,
                color,
                dash: None,
            }),
        });
    }

    fn galley(&self, text: &str, size: f32, face: Face, color: Color32, wrap: f32) -> Arc<Galley> {
        let family = match face {
            Face::Sans => FontFamily::Proportional,
            Face::Mono => FontFamily::Monospace,
        };
        self.ctx
            .fonts_mut(|f| f.layout(text.to_owned(), FontId::new(size, family), color, wrap))
    }

    /// Place une galée (son coin haut gauche en `at`).
    fn put(&mut self, g: &Galley, at: Pos2) {
        let ops = galley_ops(g, at.to_vec2(), None);
        self.page_mut().ops.extend(ops);
    }

    fn heading(&mut self, text: &str) {
        let g = self.galley(text, 13.5, Face::Sans, INK, self.width());
        // Un titre ne reste pas seul en bas de page.
        self.ensure(g.size().y + 60.0);
        self.y += 8.0;
        self.put(&g, pos2(MARGIN, self.y));
        self.y += g.size().y + 2.0;
        let y = self.y;
        self.rule(y, ACCENT, 1.0);
        self.y += 8.0;
    }

    fn subheading(&mut self, text: &str) {
        let g = self.galley(text, 10.5, Face::Sans, INK, self.width());
        self.ensure(g.size().y + 40.0);
        self.y += 4.0;
        self.put(&g, pos2(MARGIN, self.y));
        self.y += g.size().y + 4.0;
    }

    fn paragraph(&mut self, text: &str, size: f32, color: Color32) {
        let g = self.galley(text, size, Face::Sans, color, self.width());
        self.ensure(g.size().y);
        self.put(&g, pos2(MARGIN, self.y));
        self.y += g.size().y + 6.0;
    }

    /// Tableau : largeurs relatives des colonnes, en-tête répété à chaque
    /// page, cellules coupées sur plusieurs lignes au besoin. `mono` : les
    /// colonnes de valeurs.
    fn table(&mut self, columns: &[(&str, f32, bool)], rows: &[Vec<String>]) {
        const PAD: f32 = 4.0;
        const SIZE: f32 = 9.0;
        let total: f32 = columns.iter().map(|c| c.1).sum();
        let widths: Vec<f32> = columns.iter().map(|c| c.1 / total * self.width()).collect();
        let lay = |me: &Self, cells: &[String], color: Color32, header: bool| -> (Vec<Arc<Galley>>, f32) {
            let gs: Vec<Arc<Galley>> = cells
                .iter()
                .zip(columns)
                .zip(&widths)
                .map(|((text, col), w)| {
                    let face = if col.2 && !header { Face::Mono } else { Face::Sans };
                    me.galley(text, SIZE, face, color, w - 2.0 * PAD)
                })
                .collect();
            let h = gs.iter().map(|g| g.size().y).fold(0.0, f32::max) + 2.0 * PAD;
            (gs, h)
        };
        let titles: Vec<String> = columns.iter().map(|c| c.0.to_owned()).collect();
        let draw_row = |me: &mut Self, gs: &[Arc<Galley>], h: f32, band: bool| {
            let y = me.y;
            if band {
                let r = Rect::from_min_size(pos2(MARGIN, y), vec2(me.width(), h));
                me.page_mut().ops.push(Op::Path {
                    pts: vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()],
                    closed: true,
                    fill: Some(BAND),
                    line: None,
                });
            }
            let mut x = MARGIN;
            for (g, w) in gs.iter().zip(&widths) {
                me.put(g, pos2(x + PAD, y + PAD));
                x += w;
            }
            me.y += h;
            let y = me.y;
            me.rule(y, RULE, 0.5);
        };
        let (head, head_h) = lay(self, &titles, DIM, true);
        let first_h = rows.first().map_or(0.0, |r| lay(self, r, INK, false).1);
        self.ensure(head_h + first_h);
        draw_row(self, &head, head_h, true);
        for row in rows {
            let (gs, h) = lay(self, row, INK, false);
            if self.y + h > self.bottom() {
                let size = self.size();
                self.new_page(size);
                draw_row(self, &head, head_h, true);
            }
            draw_row(self, &gs, h, false);
        }
        self.y += 8.0;
    }

    /// Schéma à l'échelle, centré, dans `max_h` de hauteur au plus.
    fn schema(&mut self, circuit: &Circuit, max_h: f32) {
        let d = circuit_drawing(circuit);
        let [w, h] = d.size;
        let scale = (self.width() / w).min(max_h / h).min(1.4);
        self.ensure(h * scale);
        let origin = vec2(MARGIN + (self.width() - w * scale) / 2.0, self.y);
        let at = |[x, y]: [f32; 2]| pos2(origin.x + x * scale, origin.y + y * scale);
        let tone = |t: Tone| {
            let [r, g, b] = t.rgb();
            Color32::from_rgb(r, g, b)
        };
        let line = |p: Pen| Line {
            width: (p.width * scale).max(0.4),
            color: tone(p.tone),
            dash: p.dashed.then(|| Pen::DASH.map(|v| v * scale)),
        };
        for item in &d.items {
            match item {
                Item::Path { pts, closed, fill, pen } => {
                    let op = Op::Path {
                        pts: pts.iter().map(|p| at(*p)).collect(),
                        closed: *closed,
                        fill: fill.map(tone),
                        line: pen.map(line),
                    };
                    self.page_mut().ops.push(op);
                }
                Item::Circle { c, r, fill, pen } => {
                    let op = Op::Circle {
                        c: at(*c),
                        r: r * scale,
                        fill: fill.map(tone),
                        line: pen.map(line),
                    };
                    self.page_mut().ops.push(op);
                }
                Item::Text {
                    pos,
                    text,
                    size,
                    anchor,
                } => {
                    let g = self.galley(text, size * scale, Face::Sans, INK, f32::INFINITY);
                    let p = at(*pos);
                    let top_left = match anchor {
                        Anchor::Center => p - g.size() / 2.0,
                        Anchor::TopLeft => p,
                    };
                    self.put(&g, top_left);
                }
            }
        }
        self.y += h * scale + 10.0;
    }

    /// Peint `draw` hors écran (thème clair) dans un rectangle de `size`
    /// placé en (MARGIN, y), puis reprend ses formes.
    fn egui_block(&mut self, size: Vec2, mut draw: impl FnMut(&mut egui::Ui)) {
        self.ensure(size.y);
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        Palette::light().apply(&self.ctx);
        let mut shapes = Vec::new();
        // Deux passes : la seconde a ses tailles de texte stables.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let out = self.ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| draw(ui));
            });
            shapes = out.shapes;
        }
        let offset = vec2(MARGIN, self.y);
        let ops = shapes_ops(&shapes, screen, offset);
        self.page_mut().ops.extend(ops);
        self.y += size.y + 8.0;
    }

    /// Numéros de page, puis le PDF.
    fn finish(mut self, title: &str) -> Result<Vec<u8>, String> {
        let n = self.pages.len();
        for k in 0..n {
            let text = format!("{} / {n}", k + 1);
            let g = self.galley(&text, 8.5, Face::Sans, DIM, f32::INFINITY);
            let size = self.pages[k].size;
            let at = pos2(size.x - MARGIN - g.size().x, size.y - MARGIN - g.size().y);
            self.pages[k].ops.extend(galley_ops(&g, at.to_vec2(), None));
        }
        emit(&self.pages, title)
    }
}

/// Lignes de texte d'une galée, décalées de `offset`.
fn galley_ops(g: &Galley, offset: Vec2, color: Option<Color32>) -> Vec<Op> {
    let mut ops = Vec::new();
    let Some(format) = g.job.sections.first().map(|s| &s.format) else {
        return ops;
    };
    let face = if format.font_id.family == FontFamily::Monospace {
        Face::Mono
    } else {
        Face::Sans
    };
    let color = color.unwrap_or(format.color);
    for row in &g.rows {
        let Some(first) = row.row.glyphs.first() else { continue };
        let text: String = row.row.text();
        let text = text.trim_end();
        if text.is_empty() {
            continue;
        }
        ops.push(Op::Text {
            at: pos2(offset.x + row.pos.x + first.pos.x, offset.y + row.pos.y + first.pos.y),
            text: text.to_owned(),
            size: format.font_id.size,
            color,
            face,
        });
    }
    ops
}

/// Formes egui (repère écran `screen`) en opérations, décalées de `offset`.
fn shapes_ops(shapes: &[ClippedShape], screen: Rect, offset: Vec2) -> Vec<Op> {
    let mut ops = Vec::new();
    for c in shapes {
        let clip = c.clip_rect.intersect(screen);
        if clip.width() <= 0.0 || clip.height() <= 0.0 {
            continue;
        }
        let clipped = clip != screen;
        if clipped {
            ops.push(Op::Clip(clip.translate(offset)));
        }
        shape_ops(&c.shape, offset, &mut ops);
        if clipped {
            ops.push(Op::Unclip);
        }
    }
    ops
}

fn visible(c: Color32) -> Option<Color32> {
    (c.a() > 0).then_some(c)
}

fn shape_ops(s: &Shape, off: Vec2, ops: &mut Vec<Op>) {
    let solid = |w: f32, c: Color32| {
        (w > 0.0).then_some(())?;
        visible(c).map(|color| Line {
            width: w,
            color,
            dash: None,
        })
    };
    match s {
        Shape::Vec(v) => v.iter().for_each(|s| shape_ops(s, off, ops)),
        Shape::LineSegment { points, stroke } => {
            if let Some(line) = solid(stroke.width, stroke.color) {
                ops.push(Op::Path {
                    pts: points.iter().map(|p| *p + off).collect(),
                    closed: false,
                    fill: None,
                    line: Some(line),
                });
            }
        }
        Shape::Path(p) => {
            let line = match p.stroke.color {
                ColorMode::Solid(c) => solid(p.stroke.width, c),
                ColorMode::UV(_) => None,
            };
            let fill = if p.closed { visible(p.fill) } else { None };
            if line.is_some() || fill.is_some() {
                ops.push(Op::Path {
                    pts: p.points.iter().map(|q| *q + off).collect(),
                    closed: p.closed,
                    fill,
                    line,
                });
            }
        }
        Shape::Rect(r) => {
            let q = r.rect.translate(off);
            let fill = visible(r.fill);
            let line = solid(r.stroke.width, r.stroke.color);
            if fill.is_some() || line.is_some() {
                ops.push(Op::Path {
                    pts: vec![q.left_top(), q.right_top(), q.right_bottom(), q.left_bottom()],
                    closed: true,
                    fill,
                    line,
                });
            }
        }
        Shape::Circle(c) => ops.push(Op::Circle {
            c: c.center + off,
            r: c.radius,
            fill: visible(c.fill),
            line: solid(c.stroke.width, c.stroke.color),
        }),
        Shape::Text(t) => {
            let color = t.override_text_color.unwrap_or_else(|| {
                let f = t.galley.job.sections.first().map(|s| s.format.color);
                match f {
                    Some(c) if c != Color32::PLACEHOLDER => c,
                    _ => t.fallback_color,
                }
            });
            ops.extend(galley_ops(&t.galley, off + t.pos.to_vec2(), Some(color)));
        }
        _ => {}
    }
}

fn fill(c: Color32) -> Fill {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    Fill {
        paint: rgb::Color::new(r, g, b).into(),
        opacity: NormalizedF32::new(f32::from(a) / 255.0).unwrap_or(NormalizedF32::ONE),
        rule: FillRule::NonZero,
    }
}

fn stroke(l: Line) -> Stroke {
    let [r, g, b, a] = l.color.to_srgba_unmultiplied();
    Stroke {
        paint: rgb::Color::new(r, g, b).into(),
        width: l.width,
        miter_limit: 4.0,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        opacity: NormalizedF32::new(f32::from(a) / 255.0).unwrap_or(NormalizedF32::ONE),
        dash: l.dash.map(|[d, g]| StrokeDash {
            array: vec![d, g],
            offset: 0.0,
        }),
    }
}

fn polygon(pts: &[Pos2], closed: bool) -> Option<krilla::geom::Path> {
    let (first, rest) = pts.split_first()?;
    let mut pb = PathBuilder::new();
    pb.move_to(first.x, first.y);
    for p in rest {
        pb.line_to(p.x, p.y);
    }
    if closed {
        pb.close();
    }
    pb.finish()
}

fn circle(c: Pos2, r: f32) -> Option<krilla::geom::Path> {
    // Quatre arcs de Bézier cubiques.
    const K: f32 = 0.552_284_8;
    let k = K * r;
    let mut pb = PathBuilder::new();
    pb.move_to(c.x + r, c.y);
    pb.cubic_to(c.x + r, c.y + k, c.x + k, c.y + r, c.x, c.y + r);
    pb.cubic_to(c.x - k, c.y + r, c.x - r, c.y + k, c.x - r, c.y);
    pb.cubic_to(c.x - r, c.y - k, c.x - k, c.y - r, c.x, c.y - r);
    pb.cubic_to(c.x + k, c.y - r, c.x + r, c.y - k, c.x + r, c.y);
    pb.close();
    pb.finish()
}

fn emit(pages: &[Page], title: &str) -> Result<Vec<u8>, String> {
    let font = |bytes: &'static [u8]| Font::new(bytes.into(), 0).ok_or("police illisible");
    let sans = font(hydropneu_ui::fonts::PLEX_SANS)?;
    let mono = font(hydropneu_ui::fonts::PLEX_MONO)?;
    let mut document = krilla::Document::new();
    document.set_metadata(
        Metadata::new()
            .title(title.to_owned())
            .creator("HYDROPNEU".to_owned())
            .language("fr".to_owned()),
    );
    for page in pages {
        let settings = PageSettings::from_wh(page.size.x, page.size.y).ok_or("format de page")?;
        let mut p = document.start_page_with(settings);
        let mut s = p.surface();
        for op in &page.ops {
            match op {
                Op::Path {
                    pts,
                    closed,
                    fill: f,
                    line,
                } => {
                    if let Some(path) = polygon(pts, *closed) {
                        s.set_fill(f.map(fill));
                        s.set_stroke(line.map(stroke));
                        s.draw_path(&path);
                    }
                }
                Op::Circle { c, r, fill: f, line } => {
                    if let Some(path) = circle(*c, *r) {
                        s.set_fill(f.map(fill));
                        s.set_stroke(line.map(stroke));
                        s.draw_path(&path);
                    }
                }
                Op::Text {
                    at,
                    text,
                    size,
                    color,
                    face,
                } => {
                    s.set_fill(Some(fill(*color)));
                    s.set_stroke(None);
                    let font = match face {
                        Face::Sans => sans.clone(),
                        Face::Mono => mono.clone(),
                    };
                    s.draw_text(
                        Point::from_xy(at.x, at.y),
                        font,
                        *size,
                        text,
                        false,
                        TextDirection::Auto,
                    );
                }
                Op::Clip(r) => {
                    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
                    if let Some(path) = polygon(&pts, true) {
                        s.push_clip_path(&path, &FillRule::NonZero);
                    }
                }
                Op::Unclip => s.pop(),
            }
        }
        s.finish();
        p.finish();
    }
    document.finish().map_err(|e| format!("écriture du PDF : {e:?}"))
}

/// Nombre lisible : sans zéros inutiles.
fn num(v: f64) -> String {
    let decimals = if v.abs() >= 100.0 { 1 } else { 3 };
    let s = fr(v, decimals);
    if s.contains(',') {
        s.trim_end_matches('0').trim_end_matches(',').to_owned()
    } else {
        s
    }
}

/// Réglages d'un composant, une ligne par paramètre.
fn component_settings(circuit: &Circuit, c: &hydropneu_core::Component) -> String {
    let mut lines = Vec::new();
    let mut params = c.params.clone();
    if let Some(p) = params.control_preset() {
        let three = params.cell_count() == Some(3);
        lines.push(format!("Commande : {}", p.label(three)));
    } else if let Some(k) = params.controls() {
        let side = |s: &hydropneu_core::Side| match (s.command, s.spring) {
            (hydropneu_core::Command::None, true) => "ressort".to_owned(),
            (c, true) => format!("{} et ressort", c.label()),
            (c, false) => c.label().to_owned(),
        };
        lines.push(format!("Commande : {} / {}", side(&k.left), side(&k.right)));
    }
    if let Params::TimerCoil { mode, .. } = &c.params {
        lines.push(format!("Temporisé {}", mode.label()));
    }
    if let Params::Load { law, .. } = &c.params {
        lines.push(format!("Type : {}", law.label()));
        if let hydropneu_core::LoadLaw::Curve { points } = law {
            let points: Vec<String> = points
                .iter()
                .map(|[x, f]| format!("{} mm : {} N", num(*x), num(*f)))
                .collect();
            lines.push(points.join(" ; "));
        }
    }
    for f in params.fields_mut() {
        lines.push(format!("{} : {} {}", f.label, num(*f.value), f.unit));
    }
    if let Params::DoubleActingCylinder {
        driving_load,
        cushioned,
        ..
    } = c.params
    {
        if driving_load {
            lines.push("Charge motrice".to_owned());
        }
        if cushioned {
            lines.push("Amortisseurs de fin de course".to_owned());
        }
    }
    lines.extend(navigator::derived(circuit, c.id));
    if lines.is_empty() {
        "—".to_owned()
    } else {
        lines.join("\n")
    }
}

/// Compte rendu complet. `date` : jour de l'export, affiché en en-tête.
pub fn build(doc: &Document, sections: Sections, date: &str) -> Result<Vec<u8>, String> {
    let circuit = &doc.circuit;
    let rec = doc.recording().filter(|r| !r.is_empty());
    let mut c = Composer::new(circuit.name.clone(), date.to_owned());
    c.new_page(PORTRAIT);

    let title = c.galley("Compte rendu de simulation", 20.0, Face::Sans, INK, c.width());
    c.put(&title, pos2(MARGIN, c.y));
    c.y += title.size().y + 2.0;
    let shown = circuit
        .components
        .iter()
        .filter(|x| x.kind() != ComponentKind::Tee)
        .count();
    let summary = match rec {
        Some(r) => format!(
            "{} — {shown} composants — {} s de simulation enregistrées ({} échantillons)",
            circuit.name,
            fr(r.duration(), 3),
            r.times.len()
        ),
        None => format!("{} — {shown} composants — pas de simulation enregistrée", circuit.name),
    };
    c.paragraph(&summary, 10.5, DIM);

    if sections.schema {
        c.heading("Schéma");
        let room = (c.bottom() - c.y).clamp(260.0, 420.0);
        c.schema(circuit, room);
    }
    if sections.settings {
        settings(&mut c, circuit);
    }
    if sections.values {
        c.heading("Valeurs mesurées");
        match rec {
            Some(r) => values(&mut c, r, &doc.curves),
            None => c.paragraph(
                "Pas de mesures : démarrer la simulation avant d'exporter le compte rendu.",
                10.0,
                DIM,
            ),
        }
    }
    if sections.curves {
        if let Some(r) = rec {
            c.new_page(LANDSCAPE);
            c.heading("Courbes");
            let size = vec2(c.width(), c.bottom() - c.y);
            let pal = Palette::light();
            c.egui_block(size, |ui| curves::print(ui, &pal, r, &doc.curves));
        }
    }
    c.finish(&format!("{} — compte rendu", circuit.name))
}

fn settings(c: &mut Composer, circuit: &Circuit) {
    c.heading("Réglages des composants");
    let rows: Vec<Vec<String>> = circuit
        .components
        .iter()
        .filter(|x| x.kind() != ComponentKind::Tee)
        .map(|x| {
            vec![
                x.tag.clone(),
                x.kind().label().to_owned(),
                component_settings(circuit, x),
            ]
        })
        .collect();
    c.table(
        &[
            ("Repère", 0.8, false),
            ("Composant", 2.0, false),
            ("Réglages", 4.6, false),
        ],
        &rows,
    );

    c.heading("Réglages du calcul");
    if circuit.settings.is_default() {
        c.paragraph("Valeurs par défaut d'HYDROPNEU.", 9.5, DIM);
    }
    let mut s = circuit.settings.clone();
    let mut rows = Vec::new();
    for g in s.groups_mut(circuit.workspace) {
        for f in g.fields {
            rows.push(vec![
                g.title.to_owned(),
                f.label.to_owned(),
                format!("{} {}", num(*f.value), f.unit),
            ]);
        }
    }
    c.table(
        &[("Groupe", 1.4, false), ("Réglage", 3.0, false), ("Valeur", 1.6, true)],
        &rows,
    );
}

fn values(c: &mut Composer, rec: &Recording, view: &CurvesView) {
    let end = rec.duration();
    let mut rows = Vec::new();
    for (i, ch) in rec.channels.iter().enumerate() {
        let unit = ch.unit();
        let d = unit.decimals();
        let cell = |v: Option<f64>| v.map_or("—".to_owned(), |v| format!("{} {}", fr(v, d), unit.symbol()));
        let s = analysis::stats(&rec.times, &rec.values[i], 0.0, end);
        rows.push(vec![
            ch.label(),
            cell(rec.last(i)),
            cell(s.map(|s| s.min)),
            cell(s.map(|s| s.max)),
            cell(s.map(|s| s.mean)),
        ]);
    }
    c.subheading(&format!("Sur tout l'enregistrement (0 → {} s)", fr(end, 3)));
    c.table(
        &[
            ("Voie", 1.6, false),
            ("Fin", 1.2, true),
            ("Minimum", 1.2, true),
            ("Maximum", 1.2, true),
            ("Moyenne", 1.2, true),
        ],
        &rows,
    );

    if view.a.is_some() || view.b.is_some() {
        let t = |v: Option<f64>| v.map_or("—".to_owned(), |v| format!("{} s", fr(v, 3)));
        let mut text = format!("Curseurs : A à t = {}, B à t = {}", t(view.a), t(view.b));
        if let Some((a, b)) = view.interval() {
            text.push_str(&format!(", Δt = {} s", fr(b - a, 3)));
        }
        c.subheading(&text);
        let mut rows = Vec::new();
        for (i, ch) in rec.channels.iter().enumerate() {
            if !view.shown(&ch.key()) {
                continue;
            }
            let unit = ch.unit();
            let at = |t: Option<f64>| t.and_then(|t| analysis::value_at(&rec.times, &rec.values[i], t));
            let (va, vb) = (at(view.a), at(view.b));
            let cell = |v: Option<f64>| v.map_or("—".to_owned(), |v| fr(v, unit.decimals()));
            rows.push(vec![
                format!("{} ({})", ch.label(), unit.symbol()),
                cell(va),
                cell(vb),
                cell(va.zip(vb).map(|(a, b)| b - a)),
            ]);
        }
        c.table(
            &[
                ("Voie", 2.0, false),
                ("A", 1.0, true),
                ("B", 1.0, true),
                ("B − A", 1.0, true),
            ],
            &rows,
        );
    }

    let Some(ch) = curves::analysed_index(rec, view) else {
        return;
    };
    let Some((a, b, between)) = curves::calc_interval(rec, view, (0.0, end)) else {
        return;
    };
    let name = &rec.channels[ch];
    let span = if between {
        format!("entre A et B ({} s → {} s)", fr(a, 3), fr(b, 3))
    } else {
        format!("sur tout l'enregistrement ({} s → {} s)", fr(a, 3), fr(b, 3))
    };
    c.subheading(&format!(
        "Calculs sur {} ({}), {span}",
        name.label(),
        name.unit().symbol()
    ));
    let calc = curves::calc_rows(rec, ch, a, b, between);
    let mut rows: Vec<Vec<String>> = calc.stats.into_iter().map(|(k, v)| vec![k, v]).collect();
    if !calc.step.is_empty() {
        rows.push(vec!["Réponse à un échelon".to_owned(), String::new()]);
        rows.extend(calc.step.into_iter().map(|(k, v)| vec![format!("   {k}"), v]));
    }
    c.table(&[("Grandeur", 2.0, false), ("Valeur", 2.0, true)], &rows);
    if let Some(note) = calc.step_note {
        c.paragraph(note, 9.0, DIM);
    }
}

/// Jour courant, JJ/MM/AAAA (heure de Paris en hiver pour le binaire de
/// bureau, heure locale du navigateur en wasm).
pub fn today() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let d = js_sys::Date::new_0();
        format!("{:02}/{:02}/{}", d.get_date(), d.get_month() + 1, d.get_full_year())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
            + 3600;
        let (y, m, d) = civil_from_days((secs / 86_400) as i64);
        format!("{d:02}/{m:02}/{y}")
    }
}

/// Date du calendrier grégorien d'un nombre de jours depuis le 01/01/1970
/// (algorithme de H. Hinnant).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_439), (2025, 12, 17));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn numbers_drop_useless_zeros() {
        assert_eq!(num(40.0), "40");
        assert_eq!(num(0.25), "0,25");
        assert_eq!(num(1450.0), "1450");
        assert_eq!(num(1.4642), "1,464");
    }
}
