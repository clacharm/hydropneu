//! Panneau des courbes : graphes sur un axe du temps commun (par défaut un
//! par grandeur, réglable voie par voie, deux grandeurs au plus par graphe),
//! zoom au rectangle et à la molette, curseurs de mesure A et B, calculs
//! (moyenne, extremums, pentes, temps de montée, temps de réponse à 5 %,
//! dépassement), couleur de chaque voie, export CSV.

use std::collections::{HashMap, HashSet};

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, PointerButton, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui,
};
use hydropneu_ui::widgets::bar_button;
use hydropneu_ui::{Palette, ThemeKind};

use crate::analysis;
use crate::recording::{ChannelKey, Recording, Unit, Window};
use crate::simulation::fr;

/// Demande du panneau à l'application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    ExportCsv,
    Close,
    /// Panneau sur toute la fenêtre, ou retour sous le schéma.
    ToggleFull,
    ExportPdf,
}

/// Couleurs des voies, dans un ordre fixe (rang de la voie) :
/// palette catégorielle validée pour le daltonisme, réglée pour chaque thème.
const SERIES_LIGHT: [u32; 8] = [
    0x257de0, 0xf47230, 0x00b894, 0xf2a600, 0xee7fac, 0x008a17, 0x6a4ce2, 0xec4647,
];
const SERIES_DARK: [u32; 8] = [
    0x338ced, 0xe76624, 0x00a888, 0xd28e05, 0xe24d8b, 0x0aac23, 0x9887ef, 0xeb6263,
];
const SERIES_NAMES: [&str; 8] = [
    "Bleu",
    "Orange",
    "Turquoise",
    "Jaune",
    "Rose",
    "Vert",
    "Violet",
    "Rouge",
];

pub fn series_color(pal: &Palette, slot: usize) -> Color32 {
    let table = match pal.kind {
        ThemeKind::Dark => SERIES_DARK,
        ThemeKind::Light => SERIES_LIGHT,
    };
    let rgb = table[slot % table.len()];
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Couleur choisie pour une voie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    /// Une des couleurs de la palette (suit le thème clair ou sombre).
    Slot(usize),
    /// Couleur libre.
    Custom(Color32),
}

/// Marges de la zone tracée (px).
const AXIS_LEFT: f32 = 58.0;
const AXIS_RIGHT_DUAL: f32 = 58.0;
const AXIS_RIGHT: f32 = 12.0;
const AXIS_BOTTOM: f32 = 22.0;
/// Bande du haut, pour les étiquettes des curseurs A et B.
const TAGS_TOP: f32 = 18.0;
const STRIP_GAP: f32 = 14.0;
const LIST_WIDTH: f32 = 250.0;
const CALC_WIDTH: f32 = 262.0;
/// Distance de prise d'un curseur A ou B (px).
const GRAB: f32 = 6.0;
/// Plus petite durée affichée (s) : quelques échantillons.
const MIN_SPAN: f64 = 0.02;

/// Zoom : plage de temps, et plages verticales imposées par le rectangle de
/// zoom (graphe, unité, bas, haut).
#[derive(Clone, Debug, PartialEq)]
pub struct Zoom {
    pub t: (f64, f64),
    pub y: Vec<(usize, Unit, f64, f64)>,
}

/// Curseur de mesure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    A,
    B,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    /// Rectangle de zoom, depuis le graphe où il a commencé.
    Box {
        from: Pos2,
        to: Pos2,
        graph: Option<usize>,
    },
    Cursor(Which),
    Pan {
        from_x: f32,
        t: (f64, f64),
    },
}

/// Réglages d'affichage des courbes d'un montage : ils survivent aux essais
/// successifs (les voies sont retrouvées par composant et grandeur).
#[derive(Default)]
pub struct CurvesView {
    pub hidden: HashSet<ChannelKey>,
    /// Graphe imposé à chaque voie ; vide : un graphe par grandeur.
    pub graph_of: HashMap<ChannelKey, usize>,
    pub paint: HashMap<ChannelKey, Paint>,
    pub window: Window,
    pub zoom: Option<Zoom>,
    history: Vec<Option<Zoom>>,
    pub a: Option<f64>,
    pub b: Option<f64>,
    /// Voie des calculs.
    pub analysed: Option<ChannelKey>,
    pub hide_marks: bool,
    drag: Option<Drag>,
}

impl CurvesView {
    pub fn set_zoom(&mut self, zoom: Option<Zoom>) {
        if self.zoom != zoom {
            self.history.push(self.zoom.take());
            if self.history.len() > 50 {
                self.history.remove(0);
            }
            self.zoom = zoom;
        }
    }

    pub fn zoom_back(&mut self) {
        if let Some(z) = self.history.pop() {
            self.zoom = z;
        }
    }

    pub fn shown(&self, key: &ChannelKey) -> bool {
        !self.hidden.contains(key)
    }

    pub fn color(&self, pal: &Palette, rec: &Recording, i: usize) -> Color32 {
        let ch = &rec.channels[i];
        match self.paint.get(&ch.key()) {
            Some(Paint::Custom(c)) => *c,
            Some(Paint::Slot(s)) => series_color(pal, *s),
            None => series_color(pal, ch.slot),
        }
    }

    /// Met la voie `i` dans le graphe `id` (les autres gardent le leur).
    pub fn assign(&mut self, rec: &Recording, i: usize, id: usize) {
        if self.graph_of.is_empty() {
            for g in layout(rec, self) {
                for c in g.channels {
                    self.graph_of.insert(rec.channels[c].key(), g.id);
                }
            }
        }
        self.graph_of.insert(rec.channels[i].key(), id);
        self.clear_y_zoom();
    }

    pub fn group_by_unit(&mut self) {
        self.graph_of.clear();
        self.clear_y_zoom();
    }

    pub fn one_graph_per_channel(&mut self, rec: &Recording) {
        self.graph_of = rec.channels.iter().enumerate().map(|(i, c)| (c.key(), i)).collect();
        self.clear_y_zoom();
    }

    fn clear_y_zoom(&mut self) {
        if let Some(z) = &mut self.zoom {
            z.y.clear();
        }
    }

    /// Instants A et B rangés, s'ils sont posés tous les deux.
    pub fn interval(&self) -> Option<(f64, f64)> {
        let (a, b) = (self.a?, self.b?);
        Some((a.min(b), a.max(b)))
    }
}

/// Un graphe : une ou deux grandeurs (axe de gauche, axe de droite).
#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    pub id: usize,
    pub units: Vec<Unit>,
    pub channels: Vec<usize>,
}

impl Graph {
    /// Côté de l'axe d'une voie : 0 à gauche (trait plein), 1 à droite (tirets).
    pub fn side(&self, unit: Unit) -> usize {
        self.units.iter().position(|u| *u == unit).unwrap_or(0)
    }
}

/// Rang de l'unité parmi celles présentes : graphe par défaut.
fn auto_graph(rec: &Recording, unit: Unit) -> usize {
    Unit::ALL
        .iter()
        .filter(|u| rec.channels.iter().any(|c| c.unit() == **u))
        .position(|u| *u == unit)
        .unwrap_or(0)
}

/// Graphes de toutes les voies (affichées ou non), rangés par numéro. Une
/// voie qui serait la troisième grandeur d'un graphe part dans un nouveau.
pub fn layout(rec: &Recording, view: &CurvesView) -> Vec<Graph> {
    let wanted: Vec<usize> = rec
        .channels
        .iter()
        .map(|c| {
            view.graph_of
                .get(&c.key())
                .copied()
                .unwrap_or_else(|| auto_graph(rec, c.unit()))
        })
        .collect();
    let mut graphs: Vec<Graph> = Vec::new();
    for (i, ch) in rec.channels.iter().enumerate() {
        let unit = ch.unit();
        let mut id = wanted[i];
        loop {
            match graphs.iter_mut().find(|g| g.id == id) {
                None => {
                    graphs.push(Graph {
                        id,
                        units: vec![unit],
                        channels: vec![i],
                    });
                    break;
                }
                Some(g) if g.units.contains(&unit) || g.units.len() < 2 => {
                    if !g.units.contains(&unit) {
                        g.units.push(unit);
                    }
                    g.channels.push(i);
                    break;
                }
                Some(_) => {
                    id = wanted
                        .iter()
                        .chain(graphs.iter().map(|g| &g.id))
                        .max()
                        .map_or(0, |m| m + 1);
                }
            }
        }
    }
    graphs.sort_by_key(|g| g.id);
    graphs
}

pub fn show(
    ui: &mut Ui,
    pal: &Palette,
    rec: Option<&Recording>,
    view: &mut CurvesView,
    running: bool,
    full: bool,
) -> Option<PanelAction> {
    let mut action = None;
    let has_data = rec.is_some_and(|r| !r.is_empty() && !r.channels.is_empty());
    ui.horizontal(|ui| {
        ui.label(RichText::new("Courbes").strong().size(14.0));
        if let Some(r) = rec {
            let state = if running { "en cours" } else { "arrêtée" };
            ui.label(
                RichText::new(format!("{} s enregistrées, simulation {state}", fr(r.duration(), 2)))
                    .size(12.5)
                    .color(pal.text_dim),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if bar_button(ui, pal, "×", "Fermer le panneau des courbes", true).clicked() {
                action = Some(PanelAction::Close);
            }
            let (text, tip) = if full {
                ("Réduire", "Revenir au schéma, courbes en bas (Échap)")
            } else {
                ("Plein écran", "Courbes sur toute la fenêtre")
            };
            if ui.button(format!("⛶ {text}")).on_hover_text(tip).clicked() {
                action = Some(PanelAction::ToggleFull);
            }
            if ui
                .add_enabled(has_data, egui::Button::new("PDF…"))
                .on_hover_text("Compte rendu : schéma, réglages, valeurs, calculs et ces courbes")
                .clicked()
            {
                action = Some(PanelAction::ExportPdf);
            }
            if ui
                .add_enabled(has_data, egui::Button::new("Exporter en CSV…"))
                .on_hover_text("Toutes les voies, une ligne par échantillon : à ouvrir dans un tableur")
                .clicked()
            {
                action = Some(PanelAction::ExportCsv);
            }
        });
    });

    let Some(rec) = rec else {
        hint(
            ui,
            pal,
            "Démarrer la simulation (▶ ou Espace) : manomètres, débitmètres et vérins sont enregistrés ici.",
        );
        return action;
    };
    if rec.channels.is_empty() {
        hint(
            ui,
            pal,
            "Rien à enregistrer : placer un manomètre ou un débitmètre sur le schéma (onglet Mesures).",
        );
        return action;
    }
    toolbar(ui, pal, rec, view);
    ui.add_space(4.0);

    let graphs = layout(rec, view);
    ui.horizontal_top(|ui| {
        let height = ui.available_height();
        ui.allocate_ui_with_layout(
            vec2(LIST_WIDTH, height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("hp_voies")
                    .auto_shrink([false, false])
                    .show(ui, |ui| channel_list(ui, pal, rec, view, &graphs));
            },
        );
        ui.add_space(6.0);
        let plot_w = (ui.available_width() - CALC_WIDTH - 8.0).max(200.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(plot_w, height), Sense::click_and_drag());
        interact(ui, rec, view, &graphs, rect, &resp);
        let geo = geometry(rec, view, &graphs, rect);
        paint(ui, pal, rec, view, &geo, resp.hover_pos());
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("hp_calculs")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        calculations(ui, pal, rec, view, geo.as_ref().map(|g| (g.t0, g.t1)))
                    });
            },
        );
    });
    action
}

/// Courbes à imprimer : les graphes tels que réglés (voies, zoom, curseurs,
/// couleurs, repères des calculs), sans survol, légende dessous.
pub fn print(ui: &mut Ui, pal: &Palette, rec: &Recording, view: &CurvesView) {
    let graphs = layout(rec, view);
    let mut legend: Vec<(Color32, bool, String)> = Vec::new();
    for (n, g) in graphs.iter().enumerate() {
        for &c in &g.channels {
            let ch = &rec.channels[c];
            if view.shown(&ch.key()) {
                legend.push((
                    view.color(pal, rec, c),
                    g.side(ch.unit()) == 1,
                    format!("{} ({}) — graphe {}", ch.label(), ch.unit().symbol(), n + 1),
                ));
            }
        }
    }
    const ROW: f32 = 16.0;
    const COL: f32 = 230.0;
    let full = ui.available_rect_before_wrap();
    let per_row = ((full.width() / COL).floor() as usize).max(1);
    let legend_h = legend.len().div_ceil(per_row) as f32 * ROW + 8.0;
    let plot = Rect::from_min_max(full.min, pos2(full.right(), full.bottom() - legend_h));
    let geo = geometry(rec, view, &graphs, plot);
    paint(ui, pal, rec, view, &geo, None);
    let painter = ui.painter();
    for (k, (color, dashed, text)) in legend.iter().enumerate() {
        let at = pos2(
            full.left() + AXIS_LEFT + (k % per_row) as f32 * COL,
            plot.bottom() + 8.0 + (k / per_row) as f32 * ROW + ROW / 2.0,
        );
        swatch(
            painter,
            Rect::from_center_size(at + vec2(10.0, 0.0), vec2(20.0, 2.0)),
            *color,
            *dashed,
        );
        painter.text(
            at + vec2(26.0, 0.0),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(11.0),
            pal.text,
        );
    }
    ui.allocate_rect(full, Sense::hover());
}

fn hint(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.centered_and_justified(|ui| {
        ui.label(RichText::new(text).color(pal.text_dim));
    });
}

fn toolbar(ui: &mut Ui, pal: &Palette, rec: &Recording, view: &mut CurvesView) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(RichText::new("Durée").size(12.5).color(pal.text_dim));
        for w in Window::ALL {
            if ui
                .selectable_label(view.window == w && view.zoom.is_none(), w.label())
                .clicked()
            {
                view.window = w;
                view.set_zoom(None);
            }
        }
        ui.separator();
        if ui
            .add_enabled(view.zoom.is_some(), egui::Button::new("Zoom complet"))
            .on_hover_text("Toute la durée choisie, échelles automatiques (double-clic sur une courbe)")
            .clicked()
        {
            view.set_zoom(None);
        }
        if ui
            .add_enabled(!view.history.is_empty(), egui::Button::new("Zoom précédent"))
            .clicked()
        {
            view.zoom_back();
        }
        ui.separator();
        if ui
            .selectable_label(view.graph_of.is_empty(), "Un graphe par grandeur")
            .on_hover_text("Les voies de même unité ensemble")
            .clicked()
        {
            view.group_by_unit();
        }
        if ui
            .button("Un graphe par voie")
            .on_hover_text("Chaque courbe seule ; le menu « G » de chaque voie la remet dans un autre graphe")
            .clicked()
        {
            view.one_graph_per_channel(rec);
        }
        ui.separator();
        if ui
            .add_enabled(
                view.a.is_some() || view.b.is_some(),
                egui::Button::new("Effacer A et B"),
            )
            .clicked()
        {
            view.a = None;
            view.b = None;
        }
        ui.label(
            RichText::new("Glisser : zoom · molette : temps · clic / clic droit : curseurs A / B · double-clic : tout")
                .size(11.5)
                .color(pal.text_dim),
        );
    });
}

/// Trait de légende d'une voie : plein (axe de gauche) ou tirets (droite).
fn swatch(painter: &egui::Painter, r: Rect, color: Color32, dashed: bool) {
    let a = r.left_center();
    let b = r.right_center();
    if dashed {
        painter.extend(Shape::dashed_line(&[a, b], Stroke::new(2.5_f32, color), 4.0, 3.0));
    } else {
        painter.line_segment([a, b], Stroke::new(2.5_f32, color));
    }
}

/// Liste des voies, par graphe : case à cocher, couleur (clic : la changer),
/// nom, graphe, valeur actuelle.
fn channel_list(ui: &mut Ui, pal: &Palette, rec: &Recording, view: &mut CurvesView, graphs: &[Graph]) {
    let next_id = graphs.iter().map(|g| g.id + 1).max().unwrap_or(0);
    for (n, g) in graphs.iter().enumerate() {
        let units: Vec<String> = g
            .units
            .iter()
            .map(|u| format!("{} ({})", u.quantity(), u.symbol()))
            .collect();
        ui.label(
            RichText::new(format!("Graphe {} — {}", n + 1, units.join(", ")))
                .size(12.0)
                .strong()
                .color(pal.text_dim),
        );
        for &i in &g.channels {
            let ch = &rec.channels[i];
            let key = ch.key();
            let unit = ch.unit();
            let color = view.color(pal, rec, i);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let mut shown = view.shown(&key);
                if ui.checkbox(&mut shown, "").changed() {
                    if shown {
                        view.hidden.remove(&key);
                    } else {
                        view.hidden.insert(key);
                    }
                }
                let (r, resp) = ui.allocate_exact_size(vec2(20.0, 14.0), Sense::click());
                swatch(ui.painter(), r, color, g.side(unit) == 1);
                let resp = resp.on_hover_text("Couleur de la courbe");
                egui::Popup::menu(&resp).show(|ui| color_menu(ui, pal, view, key, color));
                ui.label(RichText::new(ch.label()).size(12.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    graph_menu(ui, rec, view, graphs, n, i, next_id);
                    let text = rec.last(i).map_or("—".to_owned(), |v| fr(v, unit.decimals()));
                    ui.label(RichText::new(text).monospace().size(12.0).color(pal.text_dim));
                });
            });
        }
        ui.add_space(4.0);
    }
}

fn color_menu(ui: &mut Ui, pal: &Palette, view: &mut CurvesView, key: ChannelKey, current: Color32) {
    ui.label(RichText::new("Couleur de la courbe").strong());
    for (s, name) in SERIES_NAMES.iter().enumerate() {
        let c = series_color(pal, s);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(22.0, 14.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(3), c);
            if ui.selectable_label(current == c, *name).clicked() {
                view.paint.insert(key, Paint::Slot(s));
                ui.close();
            }
        });
    }
    ui.separator();
    let mut c = current;
    ui.horizontal(|ui| {
        ui.label("Autre :");
        if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).changed() {
            view.paint.insert(key, Paint::Custom(c));
        }
    });
    if ui.button("Couleur d'origine").clicked() {
        view.paint.remove(&key);
        ui.close();
    }
}

/// Menu « G n » : graphe de la voie.
fn graph_menu(
    ui: &mut Ui,
    rec: &Recording,
    view: &mut CurvesView,
    graphs: &[Graph],
    n: usize,
    i: usize,
    next_id: usize,
) {
    let unit = rec.channels[i].unit();
    egui::ComboBox::from_id_salt(("hp_graphe", i))
        .width(44.0)
        .selected_text(format!("G{}", n + 1))
        .show_ui(ui, |ui| {
            for (k, g) in graphs.iter().enumerate() {
                // Grandeurs du graphe sans cette voie : place pour la sienne ?
                let others: HashSet<Unit> = g
                    .channels
                    .iter()
                    .filter(|c| **c != i)
                    .map(|c| rec.channels[*c].unit())
                    .collect();
                let fits = others.contains(&unit) || others.len() < 2;
                let resp = ui
                    .add_enabled(fits, egui::Button::selectable(k == n, format!("Graphe {}", k + 1)))
                    .on_disabled_hover_text("Deux grandeurs déjà dans ce graphe");
                if resp.clicked() && k != n {
                    view.assign(rec, i, g.id);
                }
            }
            if ui.button("Nouveau graphe").clicked() {
                view.assign(rec, i, next_id);
            }
        })
        .response
        .on_hover_text("Graphe de la courbe : la mettre avec une autre, ou seule");
}

/// Graduation « ronde » : 1, 2 ou 5 × 10ⁿ, environ `target` intervalles.
fn nice_step(span: f64, target: f64) -> f64 {
    let raw = (span / target).max(1e-9);
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let nice = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

/// Décimales utiles pour un pas de graduation.
fn step_decimals(step: f64) -> usize {
    if step >= 1.0 {
        0
    } else {
        (-step.log10().floor()) as usize
    }
}

/// Plage de temps de la durée choisie, sans zoom.
fn full_range(rec: &Recording, window: Window) -> (f64, f64) {
    let d = rec.duration();
    match window {
        Window::All => (0.0, d.max(5.0)),
        Window::Last(w) => {
            let t1 = d.max(w);
            (t1 - w, t1)
        }
    }
}

fn time_range(rec: &Recording, view: &CurvesView) -> (f64, f64) {
    view.zoom.as_ref().map_or_else(|| full_range(rec, view.window), |z| z.t)
}

/// Échelle verticale d'une grandeur dans un graphe.
#[derive(Clone, Copy, Debug)]
struct Axis {
    unit: Unit,
    lo: f64,
    hi: f64,
    step: f64,
}

/// Un graphe placé à l'écran.
struct Panel {
    /// Rang dans la disposition (numéro affiché − 1).
    index: usize,
    id: usize,
    area: Rect,
    /// Une ou deux échelles (gauche, droite) ; une grandeur sans voie
    /// affichée n'en a pas.
    axes: Vec<Option<Axis>>,
    channels: Vec<usize>,
}

impl Panel {
    fn y_of(&self, side: usize, v: f64) -> f32 {
        let a = self.axes[side].expect("échelle");
        self.area.bottom() - ((v - a.lo) / (a.hi - a.lo)) as f32 * self.area.height()
    }

    fn v_of(&self, side: usize, y: f32) -> Option<f64> {
        let a = self.axes.get(side).copied().flatten()?;
        Some(a.lo + f64::from((self.area.bottom() - y) / self.area.height()) * (a.hi - a.lo))
    }
}

struct Geometry {
    rect: Rect,
    left: f32,
    right: f32,
    t0: f64,
    t1: f64,
    from: usize,
    to: usize,
    panels: Vec<Panel>,
    axis_y: f32,
}

impl Geometry {
    fn x_of(&self, t: f64) -> f32 {
        self.left + ((t - self.t0) / (self.t1 - self.t0)) as f32 * (self.right - self.left)
    }

    fn t_of(&self, x: f32) -> f64 {
        self.t0 + f64::from((x - self.left) / (self.right - self.left)) * (self.t1 - self.t0)
    }

    fn panel_at(&self, p: Pos2) -> Option<&Panel> {
        self.panels.iter().find(|g| g.area.y_range().contains(p.y))
    }
}

fn geometry(rec: &Recording, view: &CurvesView, graphs: &[Graph], rect: Rect) -> Option<Geometry> {
    let shown: Vec<(usize, &Graph)> = graphs
        .iter()
        .enumerate()
        .filter(|(_, g)| g.channels.iter().any(|c| view.shown(&rec.channels[*c].key())))
        .collect();
    if shown.is_empty() {
        return None;
    }
    let (t0, t1) = time_range(rec, view);
    let from = rec.times.partition_point(|t| *t < t0).saturating_sub(1);
    let to = (rec.times.partition_point(|t| *t <= t1) + 1).min(rec.times.len());
    let dual = shown.iter().any(|(_, g)| g.units.len() > 1);
    let left = rect.left() + AXIS_LEFT;
    let right = rect.right() - if dual { AXIS_RIGHT_DUAL } else { AXIS_RIGHT };
    let n = shown.len() as f32;
    let strip_h = ((rect.height() - TAGS_TOP - AXIS_BOTTOM - STRIP_GAP * (n - 1.0)) / n).max(30.0);
    // Une graduation pour 26 px de hauteur au plus, quatre au plus.
    let intervals = f64::from((strip_h / 26.0).clamp(1.0, 4.0));
    let mut panels = Vec::new();
    for (k, (index, g)) in shown.iter().enumerate() {
        let top = rect.top() + TAGS_TOP + k as f32 * (strip_h + STRIP_GAP);
        let area = Rect::from_min_max(pos2(left, top), pos2(right, top + strip_h));
        let channels: Vec<usize> = g
            .channels
            .iter()
            .copied()
            .filter(|c| view.shown(&rec.channels[*c].key()))
            .collect();
        let axes = g
            .units
            .iter()
            .map(|unit| {
                let mine: Vec<usize> = channels
                    .iter()
                    .copied()
                    .filter(|c| rec.channels[*c].unit() == *unit)
                    .collect();
                if mine.is_empty() {
                    return None;
                }
                let forced = view
                    .zoom
                    .as_ref()
                    .and_then(|z| z.y.iter().find(|(id, u, _, _)| *id == g.id && u == unit))
                    .map(|(_, _, lo, hi)| (*lo, *hi));
                Some(match forced {
                    Some((lo, hi)) => Axis {
                        unit: *unit,
                        lo,
                        hi,
                        step: nice_step(hi - lo, intervals),
                    },
                    None => {
                        let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
                        for c in &mine {
                            for v in rec.values[*c][from..to].iter().filter(|v| v.is_finite()) {
                                lo = lo.min(*v);
                                hi = hi.max(*v);
                            }
                        }
                        if hi - lo < 1e-6 {
                            hi = lo + 1.0;
                        }
                        let step = nice_step(hi - lo, intervals);
                        Axis {
                            unit: *unit,
                            lo: (lo / step).floor() * step,
                            hi: (hi / step).ceil() * step,
                            step,
                        }
                    }
                })
            })
            .collect();
        panels.push(Panel {
            index: *index,
            id: g.id,
            area,
            axes,
            channels,
        });
    }
    let axis_y = rect.top() + TAGS_TOP + n * strip_h + (n - 1.0) * STRIP_GAP + 4.0;
    Some(Geometry {
        rect,
        left,
        right,
        t0,
        t1,
        from,
        to,
        panels,
        axis_y,
    })
}

/// Instant de l'échantillon le plus proche, dans l'enregistrement.
fn snap(rec: &Recording, t: f64) -> Option<f64> {
    rec.index_at(t).map(|i| rec.times[i])
}

fn interact(ui: &Ui, rec: &Recording, view: &mut CurvesView, graphs: &[Graph], rect: Rect, resp: &egui::Response) {
    let Some(geo) = geometry(rec, view, graphs, rect) else {
        return;
    };
    let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
    let in_plot = |p: Pos2| p.x >= geo.left - 2.0 && p.x <= geo.right + 2.0 && p.y <= geo.axis_y;

    if resp.double_clicked() {
        view.set_zoom(None);
    } else if resp.clicked() {
        if let Some(p) = pointer.filter(|p| in_plot(*p)) {
            view.a = snap(rec, geo.t_of(p.x));
        }
    }
    if resp.secondary_clicked() {
        if let Some(p) = pointer.filter(|p| in_plot(*p)) {
            view.b = snap(rec, geo.t_of(p.x));
        }
    }

    if let Some(p) = pointer {
        if resp.drag_started_by(PointerButton::Primary) {
            let near = |t: Option<f64>| t.is_some_and(|t| (geo.x_of(t) - p.x).abs() <= GRAB);
            view.drag = Some(if near(view.a) {
                Drag::Cursor(Which::A)
            } else if near(view.b) {
                Drag::Cursor(Which::B)
            } else {
                Drag::Box {
                    from: p,
                    to: p,
                    graph: geo.panel_at(p).map(|g| g.index),
                }
            });
        } else if resp.drag_started_by(PointerButton::Secondary) {
            view.drag = Some(Drag::Pan {
                from_x: p.x,
                t: (geo.t0, geo.t1),
            });
            // Un seul retour en arrière pour tout le glissement.
            view.history.push(view.zoom.clone());
        }
    }
    if let (Some(drag), Some(p)) = (view.drag, pointer) {
        if resp.dragged() {
            match drag {
                Drag::Box { from, graph, .. } => view.drag = Some(Drag::Box { from, to: p, graph }),
                Drag::Cursor(w) => {
                    let t = snap(rec, geo.t_of(p.x.clamp(geo.left, geo.right)));
                    match w {
                        Which::A => view.a = t,
                        Which::B => view.b = t,
                    }
                }
                Drag::Pan { from_x, t: (t0, t1) } => {
                    let dt = f64::from((p.x - from_x) / (geo.right - geo.left)) * (t1 - t0);
                    let y = view.zoom.as_ref().map(|z| z.y.clone()).unwrap_or_default();
                    view.zoom = Some(Zoom {
                        t: (t0 - dt, t1 - dt),
                        y,
                    });
                }
            }
        }
    }
    if resp.drag_stopped() {
        if let Some(Drag::Box { from, to, graph }) = view.drag.take() {
            box_zoom(view, &geo, graphs, from, to, graph);
        }
        view.drag = None;
    }

    // Molette : zoom du temps autour du pointeur ; défilement horizontal :
    // déplacement dans le temps.
    if resp.hovered() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        if let Some(p) = resp.hover_pos().filter(|_| scroll != egui::Vec2::ZERO || pinch != 1.0) {
            let (t0, t1) = (geo.t0, geo.t1);
            let span = t1 - t0;
            let full = full_range(rec, view.window);
            let factor = (-f64::from(scroll.y) * 0.002).exp() / f64::from(pinch);
            let new_span = (span * factor).max(MIN_SPAN);
            let at = geo.t_of(p.x.clamp(geo.left, geo.right));
            let shift = -f64::from(scroll.x / (geo.right - geo.left)) * span;
            let start = at - (at - t0) * new_span / span + shift;
            let y = view.zoom.as_ref().map(|z| z.y.clone()).unwrap_or_default();
            view.zoom = if new_span >= full.1 - full.0 && y.is_empty() && scroll.x == 0.0 {
                None
            } else {
                Some(Zoom {
                    t: (start, start + new_span),
                    y,
                })
            };
        }
    }
}

/// Fin du rectangle de zoom : le temps toujours, les valeurs du graphe de
/// départ si le rectangle a de la hauteur.
fn box_zoom(view: &mut CurvesView, geo: &Geometry, graphs: &[Graph], from: Pos2, to: Pos2, graph: Option<usize>) {
    if (to.x - from.x).abs() < 6.0 {
        return;
    }
    let (xa, xb) = (from.x.min(to.x).max(geo.left), from.x.max(to.x).min(geo.right));
    let t = (geo.t_of(xa), geo.t_of(xb));
    if t.1 - t.0 < MIN_SPAN {
        return;
    }
    let mut y = view.zoom.as_ref().map(|z| z.y.clone()).unwrap_or_default();
    if let Some(panel) = graph.and_then(|k| geo.panels.iter().find(|p| p.index == k)) {
        if (to.y - from.y).abs() >= 12.0 {
            let (ya, yb) = (from.y.max(to.y), from.y.min(to.y));
            y.retain(|(id, ..)| *id != panel.id);
            for (side, unit) in graphs[panel.index].units.iter().enumerate() {
                if let (Some(lo), Some(hi)) = (panel.v_of(side, ya), panel.v_of(side, yb)) {
                    if hi - lo > 1e-9 {
                        y.push((panel.id, *unit, lo, hi));
                    }
                }
            }
        }
    }
    view.set_zoom(Some(Zoom { t, y }));
}

fn paint(ui: &Ui, pal: &Palette, rec: &Recording, view: &CurvesView, geo: &Option<Geometry>, hover: Option<Pos2>) {
    let Some(geo) = geo else {
        let rect = ui.min_rect();
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Cocher une voie pour tracer sa courbe.",
            FontId::proportional(13.0),
            pal.text_dim,
        );
        return;
    };
    let painter = ui.painter_at(geo.rect);
    let small = FontId::proportional(11.0);
    let t_step = nice_step(geo.t1 - geo.t0, ((geo.right - geo.left) / 90.0).max(2.0) as f64);
    let ab = view.interval();

    for panel in &geo.panels {
        let area = panel.area;
        painter.rect_filled(area, CornerRadius::same(4), pal.canvas);
        // Intervalle A–B, en fond.
        if let Some((a, b)) = ab {
            let (xa, xb) = (geo.x_of(a).max(area.left()), geo.x_of(b).min(area.right()));
            if xb > xa {
                painter.rect_filled(
                    Rect::from_x_y_ranges(xa..=xb, area.y_range()),
                    CornerRadius::ZERO,
                    pal.accent.gamma_multiply(0.10),
                );
            }
        }
        // Graduations : grille de l'axe de gauche, valeurs des deux côtés.
        for (side, axis) in panel.axes.iter().enumerate() {
            let Some(axis) = axis else { continue };
            let decimals = step_decimals(axis.step);
            let mut v = (axis.lo / axis.step).ceil() * axis.step;
            while v <= axis.hi + axis.step * 1e-6 {
                let y = panel.y_of(side, v);
                if side == 0 {
                    let color = if v.abs() < axis.step * 1e-6 {
                        pal.grid_major
                    } else {
                        pal.grid
                    };
                    painter.line_segment(
                        [pos2(area.left(), y), pos2(area.right(), y)],
                        Stroke::new(1.0_f32, color),
                    );
                }
                let y = y.clamp(area.top() + 6.0, area.bottom() - 6.0);
                let (x, align) = if side == 0 {
                    (geo.left - 6.0, Align2::RIGHT_CENTER)
                } else {
                    painter.line_segment(
                        [pos2(area.right(), y), pos2(area.right() + 4.0, y)],
                        Stroke::new(1.0_f32, pal.text_dim),
                    );
                    (geo.right + 6.0, Align2::LEFT_CENTER)
                };
                painter.text(pos2(x, y), align, fr(v, decimals), small.clone(), pal.text_dim);
                v += axis.step;
            }
        }
        let mut t = (geo.t0 / t_step).ceil() * t_step;
        while t <= geo.t1 + 1e-9 {
            let x = geo.x_of(t);
            painter.line_segment(
                [pos2(x, area.top()), pos2(x, area.bottom())],
                Stroke::new(1.0_f32, pal.grid),
            );
            t += t_step;
        }

        // Courbes, découpées au graphe ; grandeur de droite en tirets.
        let clip = painter.with_clip_rect(area.expand(1.0));
        let x_of = |t: f64| geo.x_of(t);
        for &c in &panel.channels {
            let side = side_of(panel, rec, c);
            let y_of = |v: f64| panel.y_of(side, v);
            let stroke = Stroke::new(2.0_f32, view.color(pal, rec, c));
            let (from, to) = (geo.from, geo.to);
            for line in polylines(&rec.times[from..to], &rec.values[c][from..to], &x_of, &y_of) {
                if side == 1 {
                    clip.extend(Shape::dashed_line(&line, stroke, 7.0, 4.0));
                } else {
                    clip.add(Shape::line(line, stroke));
                }
            }
        }
        if !view.hide_marks {
            marks(&clip, pal, rec, view, geo, panel);
        }
        painter.rect_stroke(
            area,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, pal.border),
            egui::StrokeKind::Inside,
        );

        // Titres : grandeur de gauche dans l'angle, celle de droite en face.
        for (side, axis) in panel.axes.iter().enumerate() {
            let Some(axis) = axis else { continue };
            let title = painter.layout_no_wrap(
                format!("{} ({})", axis.unit.quantity(), axis.unit.symbol()),
                FontId::proportional(11.5),
                pal.text_dim,
            );
            let w = title.size().x + if side == 1 { 26.0 } else { 0.0 };
            let at = if side == 0 {
                area.left_top() + vec2(6.0, 4.0)
            } else {
                pos2(area.right() - 6.0 - w, area.top() + 4.0)
            };
            painter.rect_filled(
                Rect::from_min_size(at - vec2(3.0, 1.0), vec2(w, title.size().y) + vec2(6.0, 2.0)),
                CornerRadius::same(3),
                pal.canvas.gamma_multiply(0.9),
            );
            if side == 1 {
                let r = Rect::from_min_size(at + vec2(0.0, 2.0), vec2(20.0, title.size().y - 4.0));
                swatch(&painter, r, pal.text_dim, true);
                painter.galley(at + vec2(26.0, 0.0), title, pal.text_dim);
            } else {
                painter.galley(at, title, pal.text_dim);
            }
        }
    }

    // Axe du temps, sous le dernier graphe.
    let decimals = step_decimals(t_step);
    let mut t = (geo.t0 / t_step).ceil() * t_step;
    // La dernière graduation laisse la place à « t (s) ».
    while t <= geo.t1 + 1e-9 && geo.x_of(t) < geo.right - 40.0 {
        painter.text(
            pos2(geo.x_of(t), geo.axis_y),
            Align2::CENTER_TOP,
            fr(t, decimals),
            small.clone(),
            pal.text_dim,
        );
        t += t_step;
    }
    painter.text(
        pos2(geo.right, geo.axis_y),
        Align2::RIGHT_TOP,
        "t (s)",
        small.clone(),
        pal.text_dim,
    );

    // Curseurs A et B.
    let bottom = geo.panels.last().map_or(geo.rect.bottom(), |p| p.area.bottom());
    for (which, t) in [("A", view.a), ("B", view.b)] {
        let Some(t) = t else { continue };
        let x = geo.x_of(t);
        if x < geo.left - 1.0 || x > geo.right + 1.0 {
            continue;
        }
        painter.line_segment(
            [pos2(x, geo.rect.top() + 15.0), pos2(x, bottom)],
            Stroke::new(1.5_f32, pal.accent),
        );
        let tag = Rect::from_center_size(pos2(x, geo.rect.top() + 8.0), vec2(16.0, 15.0));
        painter.rect_filled(tag, CornerRadius::same(3), pal.accent);
        painter.text(
            tag.center(),
            Align2::CENTER_CENTER,
            which,
            FontId::proportional(11.0),
            Color32::WHITE,
        );
    }

    // Rectangle de zoom en cours.
    if let Some(Drag::Box { from, to, .. }) = view.drag {
        let r = Rect::from_two_pos(from, to).intersect(Rect::from_x_y_ranges(geo.left..=geo.right, geo.rect.y_range()));
        painter.rect_filled(r, CornerRadius::ZERO, pal.accent.gamma_multiply(0.12));
        painter.rect_stroke(
            r,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, pal.accent),
            egui::StrokeKind::Inside,
        );
    }

    // Curseur de lecture : trait vertical commun, valeurs de chaque graphe.
    let Some(i) = hover
        .filter(|p| p.x >= geo.left && p.x <= geo.right && p.y <= geo.axis_y && view.drag.is_none())
        .and_then(|p| rec.index_at(geo.t_of(p.x)))
        .filter(|i| *i >= geo.from && *i < geo.to)
    else {
        return;
    };
    let x = geo.x_of(rec.times[i]);
    painter.line_segment(
        [pos2(x, geo.rect.top()), pos2(x, bottom)],
        Stroke::new(1.0_f32, pal.text_dim),
    );
    let label = painter.layout_no_wrap(format!("t = {} s", fr(rec.times[i], 3)), small.clone(), pal.text);
    let r = Rect::from_center_size(
        pos2(
            x.clamp(geo.left + 30.0, geo.right - 30.0),
            geo.axis_y + label.size().y / 2.0,
        ),
        label.size() + vec2(10.0, 2.0),
    );
    painter.rect_filled(r, CornerRadius::same(3), pal.panel);
    painter.rect_stroke(
        r,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, pal.border),
        egui::StrokeKind::Inside,
    );
    painter.galley(r.min + vec2(5.0, 1.0), label, pal.text);

    for panel in &geo.panels {
        let mut rows = Vec::new();
        for &c in &panel.channels {
            let v = rec.values[c][i];
            if !v.is_finite() {
                continue;
            }
            let side = side_of(panel, rec, c);
            let unit = rec.channels[c].unit();
            let color = view.color(pal, rec, c);
            let at = pos2(x, panel.y_of(side, v).clamp(panel.area.top(), panel.area.bottom()));
            painter.circle(at, 4.0, color, Stroke::new(2.0_f32, pal.canvas));
            rows.push((
                color,
                side == 1,
                format!(
                    "{}  {} {}",
                    rec.channels[c].label(),
                    fr(v, unit.decimals()),
                    unit.symbol()
                ),
            ));
        }
        bubble(&painter, pal, panel.area, x, &rows);
    }
}

fn side_of(panel: &Panel, rec: &Recording, c: usize) -> usize {
    let unit = rec.channels[c].unit();
    panel
        .axes
        .iter()
        .position(|a| a.is_some_and(|a| a.unit == unit))
        .unwrap_or(0)
}

/// Intervalle des calculs : A–B s'ils sont posés, sinon la vue affichée
/// (bornée à l'enregistrement).
pub(crate) fn calc_interval(rec: &Recording, view: &CurvesView, shown: (f64, f64)) -> Option<(f64, f64, bool)> {
    if let Some((a, b)) = view.interval() {
        return (b > a).then_some((a, b, true));
    }
    let (first, last) = (*rec.times.first()?, *rec.times.last()?);
    let (a, b) = (shown.0.max(first), shown.1.min(last));
    (b > a).then_some((a, b, false))
}

/// Voie des calculs : celle choisie si elle est affichée, sinon la première
/// affichée.
pub(crate) fn analysed_index(rec: &Recording, view: &CurvesView) -> Option<usize> {
    let shown = |i: &usize| view.shown(&rec.channels[*i].key());
    view.analysed
        .and_then(|k| rec.channels.iter().position(|c| c.key() == k))
        .filter(shown)
        .or_else(|| (0..rec.channels.len()).find(shown))
}

/// Repères des calculs sur la courbe analysée : moyenne, bande à ±5 % de la
/// valeur finale, passages à 10 et 90 %, entrée dans la bande.
fn marks(painter: &egui::Painter, pal: &Palette, rec: &Recording, view: &CurvesView, geo: &Geometry, panel: &Panel) {
    let Some(c) = analysed_index(rec, view).filter(|c| panel.channels.contains(c)) else {
        return;
    };
    let Some((a, b, _)) = calc_interval(rec, view, (geo.t0, geo.t1)) else {
        return;
    };
    let side = side_of(panel, rec, c);
    let color = view.color(pal, rec, c);
    let (times, values) = (&rec.times, &rec.values[c]);
    let font = FontId::proportional(10.5);
    let (xa, xb) = (geo.x_of(a), geo.x_of(b));
    if let Some(s) = analysis::stats(times, values, a, b) {
        let y = panel.y_of(side, s.mean);
        painter.extend(Shape::dotted_line(
            &[pos2(xa, y), pos2(xb, y)],
            color.gamma_multiply(0.8),
            6.0,
            1.2,
        ));
        // Au-dessus du trait, ou dessous s'il touche le haut du graphe.
        let (dy, align) = if y - panel.area.top() < 16.0 {
            (2.0, Align2::RIGHT_TOP)
        } else {
            (-2.0, Align2::RIGHT_BOTTOM)
        };
        painter.text(pos2(xb - 4.0, y + dy), align, "moyenne", font.clone(), pal.text_dim);
    }
    if view.interval().is_none() {
        return;
    }
    let Some(step) = analysis::step_response(times, values, a, b) else {
        return;
    };
    let band = step.band();
    let (y_hi, y_lo) = (panel.y_of(side, step.last + band), panel.y_of(side, step.last - band));
    painter.rect_filled(
        Rect::from_x_y_ranges(xa..=xb, y_hi.min(y_lo)..=y_hi.max(y_lo)),
        CornerRadius::ZERO,
        color.gamma_multiply(0.14),
    );
    let delta = step.last - step.initial;
    for (t, level, name) in [(step.t10, 0.1, "10 %"), (step.t90, 0.9, "90 %")] {
        if let Some(t) = t {
            let at = pos2(geo.x_of(t), panel.y_of(side, step.initial + level * delta));
            painter.circle(at, 4.0, pal.canvas, Stroke::new(2.0_f32, color));
            painter.text(at + vec2(6.0, 0.0), Align2::LEFT_CENTER, name, font.clone(), pal.text);
        }
    }
    if let Some(ts) = step.t_settle {
        let x = geo.x_of(ts);
        painter.extend(Shape::dashed_line(
            &[pos2(x, panel.area.top()), pos2(x, panel.area.bottom())],
            Stroke::new(1.2_f32, color),
            5.0,
            3.0,
        ));
        painter.text(
            pos2(x + 4.0, panel.area.bottom() - 4.0),
            Align2::LEFT_BOTTOM,
            "réponse à 5 %",
            font,
            pal.text,
        );
    }
}

/// Unité d'une pente : « bar/s », « (L/min)/s ».
pub(crate) fn per_second(unit: Unit) -> String {
    let s = unit.symbol();
    if s.contains('/') {
        if unit == Unit::CmPerS {
            "cm/s²".to_owned()
        } else {
            format!("({s})/s")
        }
    } else {
        format!("{s}/s")
    }
}

/// Résultats des calculs sur une voie, prêts à afficher ou imprimer.
pub(crate) struct CalcRows {
    pub stats: Vec<(String, String)>,
    pub step: Vec<(String, String)>,
    /// Pourquoi la réponse à un échelon manque ou est incomplète.
    pub step_note: Option<&'static str>,
}

/// Calculs sur la voie `c` entre `a` et `b` ; réponse à un échelon
/// seulement entre les curseurs A et B (`between`).
pub(crate) fn calc_rows(rec: &Recording, c: usize, a: f64, b: f64, between: bool) -> CalcRows {
    let unit = rec.channels[c].unit();
    let (times, values) = (&rec.times, &rec.values[c]);
    let d = unit.decimals();
    let sym = unit.symbol();
    let row = |name: &str, value: String| (name.to_owned(), value);
    let mut out = CalcRows {
        stats: Vec::new(),
        step: Vec::new(),
        step_note: None,
    };
    if let Some(s) = analysis::stats(times, values, a, b) {
        let slope = |v: Option<f64>| v.map_or("—".to_owned(), |v| format!("{} {}", fr(v, d + 1), per_second(unit)));
        out.stats = vec![
            row("Moyenne", format!("{} {sym}", fr(s.mean, d))),
            row("Minimum", format!("{} {sym} à {} s", fr(s.min, d), fr(s.t_min, 3))),
            row("Maximum", format!("{} {sym} à {} s", fr(s.max, d), fr(s.t_max, 3))),
            row("Écart max − min", format!("{} {sym}", fr(s.max - s.min, d))),
            row("Pente A → B", slope(s.slope_ab)),
            row("Pente (régression)", slope(s.slope_fit)),
        ];
    }
    if !between {
        out.step_note =
            Some("Poser A à l'instant de l'échelon et B quand la courbe s'est stabilisée (B donne la valeur finale).");
        return out;
    }
    match analysis::step_response(times, values, a, b) {
        None => out.step_note = Some("Pas de variation entre A et B."),
        Some(s) => {
            let secs = |v: Option<f64>| v.map_or("—".to_owned(), |v| format!("{} s", fr(v, 3)));
            out.step = vec![
                row("Valeur initiale (A)", format!("{} {sym}", fr(s.initial, d))),
                row("Valeur finale (B)", format!("{} {sym}", fr(s.last, d))),
                row("Temps de montée 10–90 %", secs(s.rise_time())),
                row("Temps de réponse à 5 %", secs(s.settling_time())),
                row("Dépassement", format!("{} %", fr(s.overshoot_pct, 1))),
            ];
            if s.t_settle.is_none() {
                out.step_note = Some("Pas encore dans la bande ±5 % en B : placer B plus loin.");
            }
        }
    }
    out
}

/// Colonne des calculs : curseurs, valeurs en A et B, calculs sur une voie.
fn calculations(ui: &mut Ui, pal: &Palette, rec: &Recording, view: &mut CurvesView, shown: Option<(f64, f64)>) {
    let dim = |t: &str| RichText::new(t).size(12.0).color(pal.text_dim);
    ui.label(RichText::new("Curseurs").strong());
    match (view.a, view.b) {
        (None, None) => {
            ui.label(dim("Clic sur une courbe : curseur A ; clic droit : curseur B."));
        }
        (a, b) => {
            let t = |v: Option<f64>| v.map_or("—".to_owned(), |v| format!("{} s", fr(v, 3)));
            ui.label(format!("A : t = {}    B : t = {}", t(a), t(b)));
            if let Some((a, b)) = view.interval() {
                let dt = b - a;
                let f = if dt > 0.0 {
                    format!(" (1/Δt = {} Hz)", fr(1.0 / dt, 3))
                } else {
                    String::new()
                };
                ui.label(format!("Δt = {} s{f}", fr(dt, 3)));
            }
            egui::Grid::new("hp_ab")
                .num_columns(4)
                .spacing([10.0, 2.0])
                .striped(true)
                .show(ui, |ui| {
                    ui.label(dim("Voie"));
                    ui.label(dim("A"));
                    ui.label(dim("B"));
                    ui.label(dim("B − A"));
                    ui.end_row();
                    for (c, ch) in rec.channels.iter().enumerate() {
                        if !view.shown(&ch.key()) {
                            continue;
                        }
                        let unit = ch.unit();
                        let at = |t: Option<f64>| t.and_then(|t| analysis::value_at(&rec.times, &rec.values[c], t));
                        let (va, vb) = (at(view.a), at(view.b));
                        let cell = |v: Option<f64>| v.map_or("—".to_owned(), |v| fr(v, unit.decimals()));
                        ui.label(format!("{} ({})", ch.label(), unit.symbol()));
                        ui.label(RichText::new(cell(va)).monospace());
                        ui.label(RichText::new(cell(vb)).monospace());
                        let d = va.zip(vb).map(|(a, b)| b - a);
                        ui.label(RichText::new(cell(d)).monospace());
                        ui.end_row();
                    }
                });
        }
    }
    ui.add_space(8.0);
    ui.label(RichText::new("Calculs").strong());
    let Some(c) = analysed_index(rec, view) else {
        ui.label(dim("Cocher une voie."));
        return;
    };
    let unit = rec.channels[c].unit();
    egui::ComboBox::from_id_salt("hp_voie_calcul")
        .width(CALC_WIDTH - 30.0)
        .selected_text(format!("{} ({})", rec.channels[c].label(), unit.symbol()))
        .show_ui(ui, |ui| {
            for (i, ch) in rec.channels.iter().enumerate() {
                if view.shown(&ch.key()) && ui.selectable_label(i == c, ch.label()).clicked() {
                    view.analysed = Some(ch.key());
                }
            }
        });
    let Some((a, b, between)) = shown.and_then(|s| calc_interval(rec, view, s)) else {
        return;
    };
    ui.label(dim(&if between {
        format!("Entre A et B ({} s → {} s)", fr(a, 3), fr(b, 3))
    } else {
        format!("Sur la vue affichée ({} s → {} s)", fr(a, 2), fr(b, 2))
    }));
    let rows = calc_rows(rec, c, a, b, between);
    let grid = |ui: &mut Ui, id: &str, rows: &[(String, String)]| {
        egui::Grid::new(id).num_columns(2).spacing([10.0, 2.0]).show(ui, |ui| {
            for (name, value) in rows {
                ui.label(name);
                ui.label(RichText::new(value).monospace());
                ui.end_row();
            }
        });
    };
    grid(ui, "hp_stats", &rows.stats);
    ui.add_space(6.0);
    ui.label(RichText::new("Réponse à un échelon").strong().size(12.5));
    grid(ui, "hp_echelon", &rows.step);
    if let Some(note) = rows.step_note {
        ui.label(dim(note));
    }
    ui.add_space(4.0);
    let mut show_marks = !view.hide_marks;
    if ui.checkbox(&mut show_marks, "Repères sur la courbe").changed() {
        view.hide_marks = !show_marks;
    }
}

/// Bulle des valeurs lues par le curseur, à côté du trait.
fn bubble(painter: &egui::Painter, pal: &Palette, area: Rect, x: f32, rows: &[(Color32, bool, String)]) {
    if rows.is_empty() {
        return;
    }
    let font = FontId::proportional(12.0);
    let galleys: Vec<_> = rows
        .iter()
        .map(|(_, _, t)| painter.layout_no_wrap(t.clone(), font.clone(), pal.text))
        .collect();
    let w = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max) + 30.0;
    let line_h = 16.0;
    let h = line_h * rows.len() as f32 + 8.0;
    let left = if x + 12.0 + w <= area.right() {
        x + 12.0
    } else {
        x - 12.0 - w
    };
    let r = Rect::from_min_size(pos2(left, area.top() + 6.0), vec2(w, h));
    painter.rect_filled(r, CornerRadius::same(6), pal.panel);
    painter.rect_stroke(
        r,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, pal.border),
        egui::StrokeKind::Inside,
    );
    for (k, ((color, dashed, _), g)) in rows.iter().zip(galleys).enumerate() {
        let y = r.top() + 4.0 + line_h * k as f32 + line_h / 2.0;
        swatch(
            painter,
            Rect::from_min_max(pos2(r.left() + 8.0, y - 1.0), pos2(r.left() + 20.0, y + 1.0)),
            *color,
            *dashed,
        );
        painter.galley(pos2(r.left() + 26.0, y - g.size().y / 2.0), g, pal.text);
    }
}

/// Points écran d'une série : au plus un minimum et un maximum par colonne
/// de pixels (les pics restent visibles), coupés là où la valeur manque.
fn polylines(times: &[f64], values: &[f64], x_of: &impl Fn(f64) -> f32, y_of: &impl Fn(f64) -> f32) -> Vec<Vec<Pos2>> {
    let mut lines = Vec::new();
    let mut current: Vec<Pos2> = Vec::new();
    // Colonne en cours : x entier, (y du premier, min, max, dernier).
    let mut column: Option<(i32, [f32; 4])> = None;
    let flush = |current: &mut Vec<Pos2>, col: Option<(i32, [f32; 4])>| {
        if let Some((cx, [first, lo, hi, last])) = col {
            let x = cx as f32;
            current.push(pos2(x, first));
            current.push(pos2(x, lo));
            current.push(pos2(x, hi));
            current.push(pos2(x, last));
        }
    };
    for (t, v) in times.iter().zip(values) {
        if !v.is_finite() {
            flush(&mut current, column.take());
            if current.len() > 1 {
                lines.push(std::mem::take(&mut current));
            }
            current.clear();
            continue;
        }
        let (x, y) = (x_of(*t).round() as i32, y_of(*v));
        match &mut column {
            Some((cx, c)) if *cx == x => {
                c[1] = c[1].min(y);
                c[2] = c[2].max(y);
                c[3] = y;
            }
            _ => {
                flush(&mut current, column.take());
                column = Some((x, [y, y, y, y]));
            }
        }
    }
    flush(&mut current, column);
    if current.len() > 1 {
        lines.push(current);
    }
    for line in &mut lines {
        line.dedup();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::tests::with_gauge;
    use crate::recording::Probe;

    #[test]
    fn round_steps() {
        assert_eq!(nice_step(100.0, 4.0), 50.0);
        assert_eq!(nice_step(7.0, 4.0), 2.0);
        assert!((nice_step(0.3, 4.0) - 0.1).abs() < 1e-12);
        assert_eq!(step_decimals(50.0), 0);
        assert_eq!(step_decimals(0.2), 1);
        assert_eq!(step_decimals(0.05), 2);
    }

    #[test]
    fn dense_series_keep_their_peaks() {
        let times: Vec<f64> = (0..1000).map(|i| f64::from(i) * 0.001).collect();
        let mut values = vec![0.0; 1000];
        values[500] = 100.0;
        values[700] = f64::NAN;
        let lines = polylines(&times, &values, &|t| (t * 100.0) as f32, &|v| -(v as f32));
        assert_eq!(lines.len(), 2, "coupée au trou");
        let peak = lines.iter().flatten().map(|p| p.y).fold(0.0, f32::min);
        assert_eq!(peak, -100.0, "pic conservé");
        assert!(lines.iter().map(Vec::len).sum::<usize>() < 500);
    }

    #[test]
    fn graphs_follow_units_then_the_user() {
        let circuit = with_gauge();
        let rec = Recording::new(&circuit);
        let mut view = CurvesView::default();
        let units = |g: &[Graph]| g.iter().map(|g| g.units.clone()).collect::<Vec<_>>();
        // Par défaut : un graphe par grandeur.
        let auto = layout(&rec, &view);
        assert_eq!(units(&auto), vec![vec![Unit::Bar], vec![Unit::Mm], vec![Unit::CmPerS]]);

        // Position et vitesse de la tige ensemble : axe de droite pour la vitesse.
        let speed = rec.channels.iter().position(|c| c.probe == Probe::RodSpeed).unwrap();
        view.assign(&rec, speed, auto[1].id);
        let g = layout(&rec, &view);
        assert_eq!(units(&g), vec![vec![Unit::Bar], vec![Unit::Mm, Unit::CmPerS]]);
        assert_eq!(g[1].side(Unit::CmPerS), 1);

        // Une troisième grandeur ne rentre pas : nouveau graphe.
        let gauge = rec.channels.iter().position(|c| c.probe == Probe::Gauge).unwrap();
        view.graph_of.insert(rec.channels[gauge].key(), g[1].id);
        assert_eq!(layout(&rec, &view).len(), 2, "le manomètre repart seul");

        view.one_graph_per_channel(&rec);
        assert_eq!(layout(&rec, &view).len(), rec.channels.len());
        view.group_by_unit();
        assert_eq!(layout(&rec, &view), auto);
    }

    #[test]
    fn zoom_history_goes_back() {
        let mut view = CurvesView::default();
        let z = |a, b| {
            Some(Zoom {
                t: (a, b),
                y: Vec::new(),
            })
        };
        view.set_zoom(z(1.0, 2.0));
        view.set_zoom(z(1.2, 1.4));
        view.set_zoom(None);
        view.zoom_back();
        assert_eq!(view.zoom, z(1.2, 1.4));
        view.zoom_back();
        view.zoom_back();
        assert_eq!(view.zoom, None);
        assert!(view.history.is_empty());
    }

    #[test]
    fn slope_units() {
        assert_eq!(per_second(Unit::Bar), "bar/s");
        assert_eq!(per_second(Unit::Lpm), "(L/min)/s");
        assert_eq!(per_second(Unit::CmPerS), "cm/s²");
    }
}
