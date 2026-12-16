//! Application HYDROPNEU : fenêtre au style SolidCraft (onglets de documents,
//! ruban, navigateur, zone de schéma), sur bureau et sur le web.
//!
//! Pour ELEXIA, le lanceur crée un [`HydroPneuApp`] et appelle
//! [`HydroPneuApp::show`] à chaque image quand le module est affiché ; l'exécutable
//! autonome (`src/main.rs`) fait de même par `eframe::App`.

mod canvas;
mod document;
mod files;
mod navigator;
mod ribbon;
mod settings_window;
mod simulation;

use egui::{vec2, Align, Frame, Key, Layout, Margin, RichText, Sense, Ui};
use hydropneu_core::{examples, Circuit, ComponentKind, Issue};
use hydropneu_ui::widgets::{bar_button, card, doc_tab, TabAction};
use hydropneu_ui::{Palette, ThemeKind};

use crate::document::Document;
use crate::ribbon::RibbonTab;

/// Commande déclenchée par le ruban, la recherche, les menus ou le clavier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Insert(ComponentKind),
    Rotate,
    Mirror,
    Delete,
    Undo,
    Redo,
    Fit,
    ZoomIn,
    ZoomOut,
    ToggleTheme,
    Check,
    NewDocument,
    OpenExample,
    Open,
    Save,
    SaveAs,
    ExportSvg,
    CopyHpn,
    /// Démarrer ou reprendre la simulation.
    SimStart,
    SimPause,
    SimStep,
    SimStop,
    /// Facteur de vitesse, indice dans `simulation::SPEEDS`.
    SimSpeed(usize),
    /// Ouvrir ou fermer la fenêtre des paramètres du calcul.
    CalcSettings,
}

/// Compte rendu d'un import Hydro+Pneu, affiché jusqu'à fermeture.
struct Report {
    title: String,
    notes: Vec<String>,
}

pub struct HydroPneuApp {
    docs: Vec<Document>,
    active: usize,
    theme: ThemeKind,
    applied_theme: Option<ThemeKind>,
    tab: RibbonTab,
    query: String,
    status: String,
    untitled: u32,
    inbox: files::Inbox,
    report: Option<Report>,
    /// Facteur de vitesse des simulations.
    speed: f64,
    /// Fenêtre « Paramètres du calcul » ouverte.
    settings_open: bool,
    /// Installer les polices Plex (exécutable autonome) ; faux dans ELEXIA,
    /// dont le lanceur garde ses polices.
    own_fonts: bool,
}

impl Default for HydroPneuApp {
    fn default() -> Self {
        Self::new()
    }
}

impl HydroPneuApp {
    pub fn new() -> Self {
        Self {
            docs: vec![Document::new(examples::montage1())],
            active: 0,
            theme: ThemeKind::Dark,
            applied_theme: None,
            tab: RibbonTab::Schema,
            query: String::new(),
            status: "Montage 1 ouvert : cliquer une case du distributeur pour le manœuvrer.".to_owned(),
            untitled: 0,
            inbox: files::Inbox::default(),
            report: None,
            speed: 1.0,
            settings_open: false,
            own_fonts: true,
        }
    }

    /// Pour un hôte (lanceur ELEXIA) qui garde ses propres polices.
    pub fn without_fonts() -> Self {
        Self {
            own_fonts: false,
            ..Self::new()
        }
    }

    fn palette(&self) -> Palette {
        Palette::of(self.theme)
    }

    fn doc(&mut self) -> Option<&mut Document> {
        self.docs.get_mut(self.active)
    }

    /// Dessine tout le module dans le contexte donné.
    pub fn show(&mut self, ctx: &egui::Context) {
        let pal = self.palette();
        if self.applied_theme.is_none() && self.own_fonts {
            hydropneu_ui::fonts::install(ctx);
        }
        if self.applied_theme != Some(self.theme) {
            pal.apply(ctx);
            self.applied_theme = Some(self.theme);
        }
        let mut actions = Vec::new();
        self.keyboard(ctx, &mut actions);
        self.receive_files(ctx);
        self.tick(ctx);
        let sim = self.sim_status();

        egui::TopBottomPanel::top("hp_barre")
            .exact_height(44.0)
            .frame(Frame::new().fill(pal.app_bar).inner_margin(Margin::symmetric(10, 6)))
            .show(ctx, |ui| self.app_bar(ui, &pal, &mut actions));

        egui::TopBottomPanel::top("hp_ruban")
            .frame(Frame::new().fill(pal.app_bar).inner_margin(Margin {
                left: 8,
                right: 8,
                top: 2,
                bottom: 8,
            }))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    workspace_card(ui, &pal);
                    let selection = self
                        .docs
                        .get(self.active)
                        .is_some_and(|d| d.selection.is_some() || d.pipe.is_some());
                    if let Some(a) = ribbon::show(ui, &pal, &mut self.tab, &mut self.query, selection, sim) {
                        actions.push(a);
                    }
                });
            });

        egui::TopBottomPanel::bottom("hp_etat")
            .exact_height(28.0)
            .frame(Frame::new().fill(pal.app_bar).inner_margin(Margin::symmetric(12, 4)))
            .show(ctx, |ui| self.status_bar(ui, &pal));

        egui::SidePanel::left("hp_navigateur")
            .resizable(true)
            .default_width(320.0)
            .width_range(240.0..=520.0)
            .frame(Frame::new().fill(pal.app_bar).inner_margin(Margin {
                left: 8,
                right: 4,
                top: 0,
                bottom: 8,
            }))
            .show(ctx, |ui| {
                if let Some(doc) = self.docs.get_mut(self.active) {
                    navigator::show_tree(ui, &pal, doc);
                    ui.add_space(8.0);
                    if let Some(a) = navigator::show_properties(ui, &pal, doc) {
                        actions.push(a);
                    }
                }
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(pal.app_bar).inner_margin(Margin {
                left: 4,
                right: 8,
                top: 0,
                bottom: 8,
            }))
            .show(ctx, |ui| {
                if let Some(doc) = self.docs.get_mut(self.active) {
                    canvas::show(ui, &pal, doc);
                    if let Some(a) = simulation_overlay(ui, &pal, sim) {
                        actions.push(a);
                    }
                    if sim.started {
                        pressure_legend(ui, &pal, simulation::color_scale_bar(&doc.circuit));
                    }
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new("Aucun montage ouvert : Fichier → Nouveau montage").color(pal.text_dim));
                    });
                }
            });

        self.report_window(ctx, &pal);
        if let Some(doc) = self.docs.get_mut(self.active) {
            settings_window::show(ctx, &pal, doc, &mut self.settings_open);
        }
        if let Some(msg) = self.doc().and_then(|d| d.message.take()) {
            self.status = msg;
        }

        for a in actions {
            self.run(a, ctx);
        }
    }

    /// Fichiers déposés sur la fenêtre, ou arrivés du sélecteur du navigateur.
    fn receive_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<egui::DroppedFile> = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            if let Some(bytes) = &f.bytes {
                if files::is_montage(&f.name) {
                    self.open_picked(files::Picked {
                        name: f.name.clone(),
                        bytes: bytes.to_vec(),
                        path: None,
                    });
                }
                continue;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(path) = &f.path {
                match files::read_path(path) {
                    Ok(p) => self.open_picked(p),
                    Err(e) => self.status = e,
                }
            }
        }
        for item in self.inbox.take() {
            match item {
                Ok(p) => self.open_picked(p),
                Err(e) => self.status = e,
            }
        }
    }

    fn open_picked(&mut self, picked: files::Picked) {
        match files::load(&picked.name, &picked.bytes) {
            Ok(loaded) => {
                let mut doc = Document::new(loaded.circuit);
                // Un montage Hydro+Pneu s'enregistrera en .hpn, ailleurs.
                doc.path = picked.path.filter(|_| !loaded.imported);
                let name = doc.circuit.name.clone();
                self.docs.push(doc);
                self.active = self.docs.len() - 1;
                self.status = if loaded.imported {
                    format!(
                        "{} importé de Hydro+Pneu : l'enregistrer au format .hpn (Ctrl S).",
                        picked.name
                    )
                } else {
                    format!("{name} ouvert.")
                };
                self.report = (!loaded.notes.is_empty()).then_some(Report {
                    title: picked.name,
                    notes: loaded.notes,
                });
            }
            Err(e) => self.status = e,
        }
    }

    fn report_window(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(report) = &self.report else { return };
        let mut open = true;
        egui::Window::new("Compte rendu d'import")
            .id(egui::Id::new("hp_compte_rendu"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-16.0, -44.0))
            .show(ctx, |ui| {
                ui.label(RichText::new(&report.title).strong());
                ui.add_space(4.0);
                for n in &report.notes {
                    ui.label(RichText::new(format!("•  {n}")).color(pal.text_dim));
                }
            });
        if !open {
            self.report = None;
        }
    }

    fn save(&mut self, as_new: bool) {
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        let text = match hydropneu_format::to_string(&doc.circuit) {
            Ok(t) => t,
            Err(e) => {
                self.status = e.to_string();
                return;
            }
        };
        let known = if as_new { None } else { doc.path.as_deref() };
        let file_name = format!("{}.{}", doc.circuit.name, hydropneu_format::EXTENSION);
        match files::save(
            known,
            &file_name,
            ("HYDROPNEU (.hpn)", hydropneu_format::EXTENSION),
            text.as_bytes(),
        ) {
            Ok(Some(path)) => {
                if let Some(stem) = path.file_stem() {
                    doc.circuit.name = stem.to_string_lossy().into_owned();
                }
                self.status = format!("Enregistré : {}", path.display());
                // Dans le navigateur, chaque enregistrement est un nouveau téléchargement.
                doc.path = cfg!(not(target_arch = "wasm32")).then_some(path);
                doc.dirty = false;
            }
            Ok(None) => {}
            Err(e) => self.status = e,
        }
    }

    fn export_svg(&mut self) {
        let Some(doc) = self.docs.get(self.active) else { return };
        let svg = hydropneu_symbols::svg::circuit_svg(&doc.circuit);
        let file_name = format!("{}.svg", doc.circuit.name);
        match files::save(None, &file_name, ("Image SVG", "svg"), svg.as_bytes()) {
            Ok(Some(path)) => self.status = format!("Schéma exporté : {}", path.display()),
            Ok(None) => {}
            Err(e) => self.status = e,
        }
    }

    fn sim_status(&self) -> simulation::Status {
        self.docs.get(self.active).and_then(|d| d.run.as_ref()).map_or(
            simulation::Status {
                speed: self.speed,
                ..simulation::Status::STOPPED
            },
            |r| r.status(),
        )
    }

    /// Fait avancer la simulation du document actif d'une image.
    fn tick(&mut self, ctx: &egui::Context) {
        let frame_s = f64::from(ctx.input(|i| i.stable_dt));
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        let Some(run) = doc.run.as_mut() else { return };
        if !run.running {
            return;
        }
        if let Err(e) = run.tick(&doc.circuit, frame_s) {
            doc.run = None;
            self.status = format!("Simulation arrêtée : {e}");
            return;
        }
        ctx.request_repaint();
    }

    /// Commandes de simulation (document actif).
    fn run_simulation(&mut self, action: Action) {
        let speed = self.speed;
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        match action {
            Action::SimStart => match doc.run.as_mut() {
                Some(run) => run.running = true,
                None => {
                    let issues = doc.circuit.issues();
                    if !issues.is_empty() {
                        let list: Vec<String> = issues.iter().take(3).map(Issue::to_string).collect();
                        self.status = format!("Simulation impossible, schéma incomplet : {}", list.join(" · "));
                        return;
                    }
                    doc.run = Some(simulation::Run::new(&doc.circuit, speed));
                    self.status =
                        "Simulation en cours : cliquer les cases des distributeurs pour les manœuvrer.".to_owned();
                }
            },
            Action::SimPause => {
                if let Some(run) = doc.run.as_mut() {
                    run.running = false;
                }
            }
            Action::SimStep => {
                if doc.run.is_none() {
                    doc.run = Some(simulation::Run::new(&doc.circuit, speed));
                }
                if let Some(run) = doc.run.as_mut() {
                    run.running = false;
                    if let Err(e) = run.engine.advance(&doc.circuit, simulation::STEP_S) {
                        doc.run = None;
                        self.status = format!("Simulation arrêtée : {e}");
                    }
                }
            }
            Action::SimStop => {
                doc.run = None;
                self.status = "Simulation arrêtée, circuit remis au repos.".to_owned();
            }
            Action::SimSpeed(i) => {
                self.speed = simulation::SPEEDS.get(i).copied().unwrap_or(1.0);
                for d in &mut self.docs {
                    if let Some(run) = d.run.as_mut() {
                        run.speed = self.speed;
                    }
                }
            }
            _ => {}
        }
    }

    fn keyboard(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let running = self.sim_status().running;
        ctx.input(|i| {
            let cmd = i.modifiers.command;
            if cmd && i.key_pressed(Key::Z) {
                actions.push(if i.modifiers.shift { Action::Redo } else { Action::Undo });
            } else if cmd && i.key_pressed(Key::Y) {
                actions.push(Action::Redo);
            } else if i.key_pressed(Key::R) {
                actions.push(Action::Rotate);
            } else if i.key_pressed(Key::M) && !cmd {
                actions.push(Action::Mirror);
            } else if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                actions.push(Action::Delete);
            } else if i.key_pressed(Key::F) && !cmd {
                actions.push(Action::Fit);
            } else if i.key_pressed(Key::Space) {
                actions.push(if running { Action::SimPause } else { Action::SimStart });
            } else if cmd && i.key_pressed(Key::N) {
                actions.push(Action::NewDocument);
            } else if cmd && i.key_pressed(Key::O) {
                actions.push(Action::Open);
            } else if cmd && i.key_pressed(Key::S) {
                actions.push(if i.modifiers.shift {
                    Action::SaveAs
                } else {
                    Action::Save
                });
            }
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if let Some(doc) = self.doc() {
                doc.selection = None;
            }
        }
    }

    fn run(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::ToggleTheme => {
                self.theme = self.theme.toggled();
                return;
            }
            Action::NewDocument => {
                self.untitled += 1;
                let name = format!("Sans titre {}", self.untitled);
                self.docs.push(Document::new(Circuit::new(name)));
                self.active = self.docs.len() - 1;
                self.status = "Nouveau montage : insérer des composants depuis le ruban.".to_owned();
                return;
            }
            Action::OpenExample => {
                self.docs.push(Document::new(examples::montage1()));
                self.active = self.docs.len() - 1;
                self.status = "Exemple ouvert : montage 1 du TP.".to_owned();
                return;
            }
            Action::Open => {
                match files::pick_open(&self.inbox) {
                    Some(Ok(p)) => self.open_picked(p),
                    Some(Err(e)) => self.status = e,
                    None => {}
                }
                return;
            }
            Action::Save | Action::SaveAs => {
                self.save(action == Action::SaveAs);
                return;
            }
            Action::ExportSvg => {
                self.export_svg();
                return;
            }
            Action::SimStart | Action::SimPause | Action::SimStep | Action::SimStop | Action::SimSpeed(_) => {
                self.run_simulation(action);
                return;
            }
            Action::CalcSettings => {
                self.settings_open = !self.settings_open;
                return;
            }
            _ => {}
        }
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        match action {
            Action::Insert(kind) => {
                doc.checkpoint();
                let pos = canvas::view_center(doc);
                let id = doc.circuit.add(kind.default_params(), pos);
                doc.selection = Some(id);
                self.status = format!(
                    "{} inséré au centre de la vue : le glisser pour le placer.",
                    kind.label()
                );
            }
            Action::Rotate => {
                if let Some(id) = doc.selection {
                    doc.checkpoint();
                    if let Some(c) = doc.circuit.component_mut(id) {
                        c.rotation = c.rotation.next();
                    }
                    doc.circuit.reroute(id);
                }
            }
            Action::Mirror => {
                if let Some(id) = doc.selection {
                    doc.checkpoint();
                    if let Some(c) = doc.circuit.component_mut(id) {
                        c.mirrored = !c.mirrored;
                    }
                    doc.circuit.reroute(id);
                }
            }
            Action::Delete => {
                if let Some(id) = doc.selection.take() {
                    doc.checkpoint();
                    doc.pipe = None;
                    if let Some(c) = doc.circuit.remove(id) {
                        self.status = format!("{} supprimé (Ctrl Z pour annuler).", c.tag);
                    }
                } else if let Some(i) = doc.pipe.take() {
                    doc.checkpoint();
                    if doc.circuit.disconnect(i).is_some() {
                        self.status = "Conduite supprimée (Ctrl Z pour annuler).".to_owned();
                    }
                }
            }
            Action::Undo => doc.undo(),
            Action::Redo => doc.redo(),
            Action::Fit => doc.view.fit_pending = true,
            Action::ZoomIn | Action::ZoomOut => {
                let rect = doc.view.canvas_rect;
                let factor = if action == Action::ZoomIn { 1.25 } else { 0.8 };
                canvas::zoom_about(doc, rect, rect.center(), factor);
            }
            Action::Check => {
                let issues = doc.circuit.issues();
                self.status = if issues.is_empty() {
                    "Schéma complet : tous les orifices sont reliés.".to_owned()
                } else {
                    let list: Vec<String> = issues.iter().take(4).map(Issue::to_string).collect();
                    format!("{} défaut(s) : {}", issues.len(), list.join(" · "))
                };
            }
            Action::CopyHpn => match hydropneu_format::to_string(&doc.circuit) {
                Ok(text) => {
                    ctx.copy_text(text);
                    self.status = "Montage copié au format .hpn dans le presse-papiers.".to_owned();
                }
                Err(e) => self.status = e.to_string(),
            },
            Action::ToggleTheme
            | Action::NewDocument
            | Action::OpenExample
            | Action::Open
            | Action::Save
            | Action::SaveAs
            | Action::ExportSvg
            | Action::SimStart
            | Action::SimPause
            | Action::SimStep
            | Action::SimStop
            | Action::SimSpeed(_)
            | Action::CalcSettings => {}
        }
    }

    fn app_bar(&mut self, ui: &mut Ui, pal: &Palette, actions: &mut Vec<Action>) {
        ui.horizontal_centered(|ui| {
            // Marque : symbole de pompe dans la couleur d'accent.
            let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 12.0, pal.accent);
            let c = rect.center();
            ui.painter().add(egui::Shape::convex_polygon(
                vec![c + vec2(0.0, -6.5), c + vec2(-5.5, 4.0), c + vec2(5.5, 4.0)],
                pal.app_bar,
                egui::Stroke::NONE,
            ));
            ui.label(RichText::new("HYDROPNEU").strong().size(15.0).color(pal.text));
            ui.add_space(6.0);
            ui.menu_button(RichText::new("Fichier").size(15.0), |ui| {
                if ui.button("Nouveau montage").clicked() {
                    actions.push(Action::NewDocument);
                    ui.close();
                }
                let has_doc = !self.docs.is_empty();
                for (label, shortcut, action, enabled) in [
                    ("Ouvrir…", "Ctrl O", Action::Open, true),
                    ("Ouvrir l'exemple : montage 1", "", Action::OpenExample, true),
                    ("Enregistrer", "Ctrl S", Action::Save, has_doc),
                    ("Enregistrer sous…", "Maj Ctrl S", Action::SaveAs, has_doc),
                ] {
                    let button = egui::Button::new(label).shortcut_text(shortcut);
                    if ui.add_enabled(enabled, button).clicked() {
                        actions.push(action);
                        ui.close();
                    }
                }
                ui.separator();
                if ui
                    .add_enabled(has_doc, egui::Button::new("Exporter le schéma (SVG)…"))
                    .clicked()
                {
                    actions.push(Action::ExportSvg);
                    ui.close();
                }
                if ui
                    .add_enabled(has_doc, egui::Button::new("Copier le montage (.hpn)"))
                    .clicked()
                {
                    actions.push(Action::CopyHpn);
                    ui.close();
                }
                ui.separator();
                ui.label(
                    RichText::new("Glisser un fichier .hpn ou .h+p sur la fenêtre l'ouvre aussi.")
                        .size(12.0)
                        .color(pal.text_dim),
                );
            });
            let (can_undo, can_redo) = self
                .docs
                .get(self.active)
                .map_or((false, false), |d| (d.can_undo(), d.can_redo()));
            if bar_button(ui, pal, "⟲", "Annuler (Ctrl Z)", can_undo).clicked() {
                actions.push(Action::Undo);
            }
            if bar_button(ui, pal, "⟳", "Rétablir (Ctrl Y)", can_redo).clicked() {
                actions.push(Action::Redo);
            }
            ui.add_space(8.0);

            let mut close = None;
            for (i, d) in self.docs.iter().enumerate() {
                match doc_tab(ui, pal, &d.circuit.name, i == self.active, d.dirty) {
                    TabAction::Select => self.active = i,
                    TabAction::Close => close = Some(i),
                    TabAction::None => {}
                }
            }
            if bar_button(ui, pal, "+", "Nouveau montage (Ctrl N)", true).clicked() {
                actions.push(Action::NewDocument);
            }
            if let Some(i) = close {
                self.docs.remove(i);
                if self.active >= i && self.active > 0 {
                    self.active -= 1;
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).color(pal.text_dim));
                let tip = match self.theme {
                    ThemeKind::Dark => "Passer au thème clair",
                    ThemeKind::Light => "Passer au thème sombre",
                };
                if bar_button(ui, pal, "🌗", tip, true).clicked() {
                    actions.push(Action::ToggleTheme);
                }
            });
        });
    }

    fn status_bar(&self, ui: &mut Ui, pal: &Palette) {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new(&self.status).size(12.5).color(pal.text_dim));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(doc) = self.docs.get(self.active) {
                    ui.label(
                        RichText::new(format!("Zoom {} %", (doc.view.zoom * 100.0).round()))
                            .size(12.5)
                            .color(pal.text_dim),
                    );
                    ui.separator();
                    let issues = doc.circuit.issues().len();
                    let (text, color) = if issues == 0 {
                        ("✔ schéma complet".to_owned(), pal.ok)
                    } else {
                        (format!("⚠ {issues} défaut(s)"), pal.error)
                    };
                    ui.label(RichText::new(text).size(12.5).color(color));
                    ui.separator();
                    ui.label(
                        RichText::new(format!("{} composants", doc.circuit.components.len()))
                            .size(12.5)
                            .color(pal.text_dim),
                    );
                }
            });
        });
    }
}

/// Carte « espace de travail » à gauche du ruban, comme « Conception » dans SolidCraft.
fn workspace_card(ui: &mut Ui, pal: &Palette) {
    card(pal).show(ui, |ui| {
        ui.set_width(120.0);
        ui.set_height(112.0);
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
            canvas::paint_symbol_icon(ui.painter(), rect, ComponentKind::FixedPump, pal);
            ui.label(RichText::new("Hydraulique").strong().size(16.0));
            ui.menu_button(
                RichText::new("Espace de travail ⏷").size(12.5).color(pal.text_dim),
                |ui| {
                    let _ = ui.selectable_label(true, "Hydraulique");
                    ui.add_enabled(false, egui::Button::new("Pneumatique"))
                        .on_disabled_hover_text("Version 2");
                    ui.add_enabled(false, egui::Button::new("Électro-hydraulique"))
                        .on_disabled_hover_text("Montages mixtes avec ELEN et ENER (docs/CADRAGE.md §3.6)");
                },
            );
        });
    });
}

/// Légende des couleurs de pression, en bas à gauche du schéma.
fn pressure_legend(ui: &mut Ui, pal: &Palette, scale: f64) {
    let canvas = ui.min_rect();
    let size = vec2(300.0, 128.0);
    let rect = egui::Rect::from_min_size(canvas.left_bottom() + vec2(14.0, -size.y - 14.0), size);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        Frame::new()
            .fill(pal.panel.gamma_multiply(0.94))
            .stroke(egui::Stroke::new(1.0_f32, pal.border))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                egui::Grid::new("hp_legende_pression")
                    .num_columns(2)
                    .spacing([10.0, 2.0])
                    .show(ui, |ui| {
                        for class in simulation::PressureClass::ALL {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(22.0, 12.0), Sense::hover());
                                ui.painter().line_segment(
                                    [r.left_center(), r.right_center()],
                                    egui::Stroke::new(4.0_f32, class.color()),
                                );
                                ui.label(RichText::new(class.label()).size(12.0));
                            });
                            ui.label(RichText::new(class.range(scale)).size(12.0).color(pal.text_dim));
                            ui.end_row();
                        }
                    });
            });
    });
}

/// Commandes de simulation flottantes, en haut à droite du schéma.
fn simulation_overlay(ui: &mut Ui, pal: &Palette, sim: simulation::Status) -> Option<Action> {
    let mut action = None;
    let canvas = ui.min_rect();
    let size = vec2(262.0, 40.0);
    let rect = egui::Rect::from_min_size(canvas.right_top() + vec2(-size.x - 14.0, 14.0), size);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        Frame::new()
            .fill(pal.panel)
            .stroke(egui::Stroke::new(1.0_f32, pal.border))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let buttons = [
                        ("▶", "Démarrer (Espace)", !sim.running, Action::SimStart),
                        ("⏸", "Pause (Espace)", sim.running, Action::SimPause),
                        ("⏭", "Pas à pas : 0,1 s", !sim.running, Action::SimStep),
                        ("⏹", "Arrêt : circuit remis au repos", sim.started, Action::SimStop),
                    ];
                    for (glyph, tip, enabled, a) in buttons {
                        if bar_button(ui, pal, glyph, tip, enabled).clicked() {
                            action = Some(a);
                        }
                    }
                    ui.add_space(4.0);
                    let color = if sim.running { pal.ok } else { pal.text_dim };
                    ui.label(
                        RichText::new(simulation::format_time(sim.time))
                            .monospace()
                            .color(color),
                    );
                });
            });
    });
    action
}

impl eframe::App for HydroPneuApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.show(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_frame(app: &mut HydroPneuApp, ctx: &egui::Context) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.show(ctx));
    }

    #[test]
    fn simulation_runs_from_the_app() {
        use hydropneu_core::{Params, ValvePosition};
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        app.run(Action::SimStart, &ctx);
        assert!(app.sim_status().running);
        // Manœuvre du distributeur en cours de simulation.
        let doc = &mut app.docs[0];
        let valve = doc
            .circuit
            .components
            .iter()
            .find(|c| c.kind() == ComponentKind::Valve43)
            .unwrap()
            .id;
        if let Some(Params::Valve43 { position, .. }) = doc.circuit.component_mut(valve).map(|c| &mut c.params) {
            *position = ValvePosition::Left;
        }
        doc.selection = Some(valve);
        for _ in 0..10 {
            app.run(Action::SimStep, &ctx);
        }
        let status = app.sim_status();
        assert!(!status.running && (status.time - 1.0).abs() < 1e-6);
        let cyl = app.docs[0]
            .circuit
            .components
            .iter()
            .find(|c| c.kind() == ComponentKind::DoubleActingCylinder)
            .unwrap()
            .id;
        let rod = app.docs[0].run.as_ref().unwrap().engine.rod(cyl).unwrap();
        assert!(rod.position_mm > 10.0, "{rod:?}");
        // Dessin avec la simulation active, mesures comprises.
        app.tab = RibbonTab::Simulation;
        app.docs[0].selection = Some(cyl);
        run_frame(&mut app, &ctx);
        app.run(Action::SimSpeed(4), &ctx);
        assert_eq!(app.docs[0].run.as_ref().unwrap().speed, 5.0);
        app.run(Action::SimStop, &ctx);
        assert!(!app.sim_status().started);
    }

    #[test]
    fn calculation_settings_window_opens_and_draws() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        app.run(Action::CalcSettings, &ctx);
        assert!(app.settings_open);
        app.docs[0].circuit.settings.valve_section_mm2 = 40.0;
        run_frame(&mut app, &ctx);
        run_frame(&mut app, &ctx);
        assert!(app.settings_open);
        app.run(Action::CalcSettings, &ctx);
        assert!(!app.settings_open);
    }

    #[test]
    fn an_incomplete_circuit_does_not_start() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        app.run(Action::NewDocument, &ctx);
        app.run(Action::Insert(ComponentKind::FixedPump), &ctx);
        app.run(Action::SimStart, &ctx);
        assert!(!app.sim_status().started);
        assert!(app.status.contains("incomplet"), "{}", app.status);
    }

    #[test]
    fn draws_without_panicking_in_both_themes() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        run_frame(&mut app, &ctx);
        app.run(Action::ToggleTheme, &ctx);
        run_frame(&mut app, &ctx);
        for tab in [RibbonTab::Simulation, RibbonTab::Measures, RibbonTab::View] {
            app.tab = tab;
            run_frame(&mut app, &ctx);
        }
    }

    /// Textes dessinés dans une image, avec leur rectangle de découpe.
    fn drawn_texts(app: &mut HydroPneuApp, ctx: &egui::Context) -> Vec<(String, egui::Rect)> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0))),
            ..Default::default()
        };
        let mut texts = Vec::new();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1440.0, 900.0))),
            ..input
        };
        for _ in 0..3 {
            let out = ctx.run(input.clone(), |ctx| app.show(ctx));
            texts = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => Some((t.galley.text().to_owned(), c.clip_rect)),
                    _ => None,
                })
                .collect();
        }
        texts
    }

    #[test]
    fn ribbon_groups_are_visible() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        let texts = drawn_texts(&mut app, &ctx);
        let sources = texts.iter().find(|(t, _)| t.starts_with("Sources"));
        let (_, clip) = sources.expect("libellé du groupe Sources dessiné");
        assert!(clip.height() > 20.0, "groupe Sources découpé : {clip:?}");
        assert!(texts.iter().any(|(t, _)| t == "Pompe"), "bouton Pompe absent");
        let (_, clip) = texts
            .iter()
            .find(|(t, _)| t == "Supprimer")
            .expect("bouton Supprimer dessiné");
        assert!(
            clip.max.x <= 1440.0 && clip.width() > 40.0,
            "groupe Disposer hors de l'écran : {clip:?}"
        );
    }

    #[test]
    fn insert_rotate_delete_undo() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        run_frame(&mut app, &ctx);
        let n = app.docs[0].circuit.components.len();
        app.run(Action::Insert(ComponentKind::Filter), &ctx);
        assert_eq!(app.docs[0].circuit.components.len(), n + 1);
        app.run(Action::Rotate, &ctx);
        app.run(Action::Delete, &ctx);
        assert_eq!(app.docs[0].circuit.components.len(), n);
        app.run(Action::Undo, &ctx);
        app.run(Action::Undo, &ctx);
        app.run(Action::Undo, &ctx);
        assert_eq!(app.docs[0].circuit, examples::montage1());
    }

    #[test]
    fn opening_files_adds_documents() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        let text = hydropneu_format::to_string(&examples::montage1()).unwrap();
        app.open_picked(files::Picked {
            name: "copie.hpn".to_owned(),
            bytes: text.into_bytes(),
            path: None,
        });
        assert_eq!(app.docs.len(), 2);
        assert_eq!(app.active, 1);
        assert!(app.report.is_none());
        app.open_picked(files::Picked {
            name: "image.png".to_owned(),
            bytes: vec![0x89, b'P', b'N', b'G'],
            path: None,
        });
        assert_eq!(app.docs.len(), 2, "fichier refusé");
        assert!(app.status.contains("image.png"), "{}", app.status);
        run_frame(&mut app, &ctx);
    }

    #[test]
    fn new_document_and_check() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        app.run(Action::NewDocument, &ctx);
        assert_eq!(app.active, 1);
        app.run(Action::Insert(ComponentKind::FixedPump), &ctx);
        app.run(Action::Check, &ctx);
        assert!(app.status.contains("défaut"), "{}", app.status);
    }
}

#[cfg(test)]
mod glyph_tests {
    /// Tous les symboles de l'interface doivent exister dans les polices
    /// installées (sinon egui affiche un carré vide).
    #[test]
    fn every_ui_glyph_exists() {
        let used = "⏷◎⊞↔⇄◔⚙⟲⟳🗑▶⏸⏭⏹✔📈⛶−+×⚠🌗🔍→•·²³µΔ";
        let ctx = egui::Context::default();
        hydropneu_ui::fonts::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let font = egui::FontId::proportional(14.0);
        let missing: String = ctx.fonts_mut(|f| used.chars().filter(|c| !f.has_glyph(&font, *c)).collect());
        assert!(missing.is_empty(), "symboles absents des polices : {missing}");
    }
}
