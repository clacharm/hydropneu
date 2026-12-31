//! Application HYDROPNEU : fenêtre au style SolidCraft (onglets de documents,
//! ruban, navigateur, zone de schéma), sur bureau et sur le web.
//!
//! Pour ELEXIA, le lanceur crée le module par [`HydroPneuApp::embedded`],
//! lui donne son thème par [`HydroPneuApp::set_dark_mode`] et appelle
//! [`HydroPneuApp::show`] à chaque image quand le module est affiché.
//! L'exécutable autonome (`src/main.rs`) passe par `eframe::App`.

mod analysis;
mod canvas;
mod curves;
mod document;
mod files;
mod navigator;
mod recording;
mod report;
mod ribbon;
mod settings_window;
mod simulation;

use egui::{vec2, Align, Frame, Key, Layout, Margin, RichText, Sense, Ui};
use hydropneu_core::{examples, Circuit, ComponentKind, Issue, Workspace};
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
    /// Taille réelle : 100 %.
    ZoomReset,
    ToggleTheme,
    /// Replier le ruban (onglets seuls) ou le déplier.
    ToggleRibbon,
    Check,
    NewDocument,
    OpenExample(examples::Example),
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
    /// Afficher ou masquer le panneau des courbes.
    ToggleCurves,
    /// Courbes sur toute la fenêtre, ou retour sous le schéma.
    ToggleCurvesFull,
    /// Ouvrir la fenêtre du compte rendu PDF.
    ExportPdf,
    /// Exporter les mesures enregistrées en CSV.
    ExportCsv,
    /// Changer d'espace de travail (catalogue du ruban) du montage actif.
    SetWorkspace(Workspace),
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
    ribbon_open: bool,
    /// Largeur du ruban à la dernière image.
    ribbon_width: f32,
    /// Espace de travail que suit l'onglet du ruban.
    ribbon_workspace: Workspace,
    query: String,
    status: String,
    untitled: u32,
    inbox: files::Inbox,
    report: Option<Report>,
    /// Facteur de vitesse des simulations.
    speed: f64,
    /// Fenêtre « Paramètres du calcul » ouverte.
    settings_open: bool,
    /// Fenêtre du compte rendu PDF ouverte, et ses parties cochées.
    pdf_open: bool,
    pdf_sections: report::Sections,
    /// Panneau des courbes affiché sous le schéma.
    curves_open: bool,
    /// Courbes sur toute la fenêtre (schéma et navigateur masqués).
    curves_full: bool,
    /// Dans un hôte (lanceur ELEXIA) : ses polices et son thème restent les
    /// siens ; le style SolidCraft n'est appliqué que le temps de dessiner
    /// le module, et le thème clair / sombre suit celui de l'hôte.
    embedded: bool,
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
            ribbon_open: true,
            ribbon_width: 0.0,
            ribbon_workspace: Workspace::default(),
            query: String::new(),
            status: "Montage 1 ouvert : cliquer une case du distributeur pour le manœuvrer.".to_owned(),
            untitled: 0,
            inbox: files::Inbox::default(),
            report: None,
            speed: 1.0,
            settings_open: false,
            pdf_open: false,
            pdf_sections: report::Sections::default(),
            curves_open: false,
            curves_full: false,
            embedded: false,
        }
    }

    /// Module dans un hôte (lanceur ELEXIA), qui garde ses polices et son
    /// style ; `dark` : thème actuel de l'hôte.
    pub fn embedded(dark: bool) -> Self {
        let mut app = Self {
            embedded: true,
            ..Self::new()
        };
        app.set_dark_mode(dark);
        app
    }

    /// Thème clair ou sombre imposé par l'hôte.
    pub fn set_dark_mode(&mut self, dark: bool) {
        self.theme = if dark { ThemeKind::Dark } else { ThemeKind::Light };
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
        // Dans un hôte, son style est rendu à la fin de l'image : il peut le
        // changer à chaque image (ELEXIA le fait), on réapplique donc le nôtre.
        let host_style = self.embedded.then(|| ctx.style());
        if self.embedded {
            pal.apply(ctx);
        } else {
            if self.applied_theme.is_none() {
                hydropneu_ui::fonts::install(ctx);
            }
            if self.applied_theme != Some(self.theme) {
                pal.apply(ctx);
                self.applied_theme = Some(self.theme);
            }
        }
        let mut actions = Vec::new();
        // Avant `keyboard`, qui désélectionne le composant.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if let Some(doc) = self.docs.get_mut(self.active) {
                doc.cancel_delay_edit();
            }
        }
        self.keyboard(ctx, &mut actions);
        self.receive_files(ctx);
        if let Some(doc) = self.docs.get_mut(self.active) {
            doc.apply_delay_hold();
        }
        self.tick(ctx);
        self.docs.iter_mut().for_each(Document::expire_delay_hold);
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
                    let doc = self.docs.get(self.active);
                    let workspace = doc.map(|d| d.circuit.workspace).unwrap_or_default();
                    if let Some(a) = workspace_card(ui, &pal, workspace, self.ribbon_open) {
                        actions.push(a);
                    }
                    let selection = doc.is_some_and(|d| d.selection.is_some() || d.pipe.is_some());
                    let measures = ribbon::MeasuresState {
                        workspace,
                        curves_open: self.curves_open,
                        recorded: doc.and_then(Document::recording).is_some_and(|r| !r.is_empty()),
                    };
                    let before = self.tab;
                    self.ribbon_width = ui.available_width();
                    self.follow_workspace(workspace);
                    if let Some(a) = ribbon::show(
                        ui,
                        &pal,
                        &mut self.tab,
                        &mut self.ribbon_open,
                        &mut self.query,
                        ribbon::SchemaState {
                            workspace,
                            selection,
                            width: self.ribbon_width,
                        },
                        sim,
                        measures,
                    ) {
                        actions.push(a);
                    }
                    // L'onglet Mesures montre les courbes.
                    if self.tab == RibbonTab::Measures && before != RibbonTab::Measures {
                        self.curves_open = true;
                    }
                });
            });

        egui::TopBottomPanel::bottom("hp_etat")
            .exact_height(28.0)
            .frame(Frame::new().fill(pal.app_bar).inner_margin(Margin::symmetric(12, 4)))
            .show(ctx, |ui| self.status_bar(ui, &pal));

        let full = self.curves_open && self.curves_full;
        if full && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            actions.push(Action::ToggleCurvesFull);
        }
        if !full {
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
        }

        let margin = Margin {
            left: 4,
            right: 8,
            top: 0,
            bottom: 8,
        };
        let active = self.active;
        let curves_panel = |ui: &mut egui::Ui, docs: &mut Vec<Document>, actions: &mut Vec<Action>| {
            card(&pal).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let (rec, view) = match docs.get_mut(active) {
                    Some(doc) => {
                        let (rec, view) = doc.curves_parts();
                        (rec, Some(view))
                    }
                    None => (None, None),
                };
                let mut spare = curves::CurvesView::default();
                let view = view.unwrap_or(&mut spare);
                match curves::show(ui, &pal, rec, view, sim.running, full) {
                    Some(curves::PanelAction::Close) => actions.push(Action::ToggleCurves),
                    Some(curves::PanelAction::ExportCsv) => actions.push(Action::ExportCsv),
                    Some(curves::PanelAction::ToggleFull) => actions.push(Action::ToggleCurvesFull),
                    Some(curves::PanelAction::ExportPdf) => actions.push(Action::ExportPdf),
                    None => {}
                }
            });
        };

        if full {
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(pal.app_bar)
                        .inner_margin(Margin { left: 8, ..margin }),
                )
                .show(ctx, |ui| curves_panel(ui, &mut self.docs, &mut actions));
        } else {
            if self.curves_open {
                egui::TopBottomPanel::bottom("hp_courbes")
                    .resizable(true)
                    .default_height(360.0)
                    .height_range(170.0..=900.0)
                    .frame(Frame::new().fill(pal.app_bar).inner_margin(margin))
                    .show(ctx, |ui| curves_panel(ui, &mut self.docs, &mut actions));
            }

            egui::CentralPanel::default()
                .frame(Frame::new().fill(pal.app_bar).inner_margin(margin))
                .show(ctx, |ui| {
                    if let Some(doc) = self.docs.get_mut(self.active) {
                        canvas::show(ui, &pal, doc);
                        if let Some(a) = simulation_overlay(ui, &pal, sim) {
                            actions.push(a);
                        }
                        if let Some(a) = zoom_overlay(ui, &pal, doc.view.zoom) {
                            actions.push(a);
                        }
                        if sim.started {
                            pressure_legend(ui, &pal, simulation::color_scale_bar(&doc.circuit));
                        }
                    } else {
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                RichText::new("Aucun montage ouvert : Fichier → Nouveau montage").color(pal.text_dim),
                            );
                        });
                    }
                });
        }

        self.report_window(ctx, &pal);
        if self.pdf_window(ctx, &pal) {
            self.export_pdf();
        }
        if let Some(doc) = self.docs.get_mut(self.active) {
            settings_window::show(ctx, &pal, doc, &mut self.settings_open);
        }
        if let Some(msg) = self.doc().and_then(|d| d.message.take()) {
            self.status = msg;
        }

        for a in actions {
            self.run(a, ctx);
        }
        if let Some(style) = host_style {
            ctx.set_style(style);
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

    /// Fenêtre du compte rendu PDF ; vrai quand on demande l'export.
    fn pdf_window(&mut self, ctx: &egui::Context, pal: &Palette) -> bool {
        if !self.pdf_open {
            return false;
        }
        let recorded = self
            .docs
            .get(self.active)
            .and_then(Document::recording)
            .is_some_and(|r| !r.is_empty());
        let mut export = false;
        let mut open = true;
        egui::Window::new("Compte rendu PDF")
            .id(egui::Id::new("hp_pdf"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .show(ctx, |ui| {
                let s = &mut self.pdf_sections;
                ui.checkbox(&mut s.schema, "Schéma du montage");
                ui.checkbox(&mut s.settings, "Réglages des composants et du calcul");
                ui.add_enabled(
                    recorded,
                    egui::Checkbox::new(&mut s.values, "Valeurs mesurées, curseurs et calculs"),
                );
                ui.add_enabled(
                    recorded,
                    egui::Checkbox::new(&mut s.curves, "Courbes (telles qu'affichées)"),
                );
                if !recorded {
                    ui.label(
                        RichText::new("Démarrer la simulation pour ajouter les mesures et les courbes.")
                            .size(12.0)
                            .color(pal.text_dim),
                    );
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let any = s.schema || s.settings || (recorded && (s.values || s.curves));
                    if ui.add_enabled(any, egui::Button::new("Exporter…")).clicked() {
                        export = true;
                    }
                });
            });
        if export || !open {
            self.pdf_open = false;
        }
        export
    }

    fn export_pdf(&mut self) {
        let Some(doc) = self.docs.get(self.active) else { return };
        let pdf = match report::build(doc, self.pdf_sections, &report::today()) {
            Ok(pdf) => pdf,
            Err(e) => {
                self.status = format!("Compte rendu impossible : {e}");
                return;
            }
        };
        let file_name = format!("{} - compte rendu.pdf", doc.circuit.name);
        match files::save(None, &file_name, ("Document PDF", "pdf"), &pdf) {
            Ok(Some(path)) => self.status = format!("Compte rendu exporté : {}", path.display()),
            Ok(None) => {}
            Err(e) => self.status = e,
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

    fn export_csv(&mut self) {
        let Some(doc) = self.docs.get(self.active) else { return };
        let Some(rec) = doc.recording().filter(|r| !r.is_empty()) else {
            self.status = "Aucune mesure à exporter : démarrer d'abord la simulation.".to_owned();
            return;
        };
        let file_name = format!("{} - mesures.csv", doc.circuit.name);
        match files::save(None, &file_name, ("Tableau CSV", "csv"), rec.to_csv().as_bytes()) {
            Ok(Some(path)) => {
                self.status = format!(
                    "Mesures exportées ({} échantillons) : {}",
                    rec.times.len(),
                    path.display()
                );
            }
            Ok(None) => {}
            Err(e) => self.status = e,
        }
    }

    /// Ouvre l'onglet qui met les composants de cet espace sous la main.
    fn enter_workspace(&mut self, w: Workspace) {
        self.ribbon_workspace = w;
        self.tab = ribbon::home_tab(w, self.ribbon_width);
    }

    /// Le montage affiché a pu changer d'espace (fichier ouvert, autre onglet,
    /// nouveau montage, annulation) : l'onglet des composants suit en entrant
    /// dans un espace électrique ou en le quittant. Ailleurs, rien ne bouge.
    fn follow_workspace(&mut self, w: Workspace) {
        let electrical = w.is_electrical() || self.ribbon_workspace.is_electrical();
        let components = matches!(self.tab, RibbonTab::Schema | RibbonTab::Electrical);
        if w != self.ribbon_workspace && electrical && components {
            self.enter_workspace(w);
        }
        self.ribbon_workspace = w;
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
        if let Err(e) = run.tick(&mut doc.circuit, frame_s) {
            doc.stop_run();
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
                    doc.last_recording = None;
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
                    doc.last_recording = None;
                }
                doc.apply_delay_hold();
                if let Some(run) = doc.run.as_mut() {
                    run.running = false;
                    if let Err(e) = run.advance(&mut doc.circuit, simulation::STEP_S) {
                        doc.stop_run();
                        self.status = format!("Simulation arrêtée : {e}");
                    }
                }
            }
            Action::SimStop => {
                doc.stop_run();
                self.status =
                    "Simulation arrêtée, circuit remis au repos ; ses mesures restent dans les courbes (onglet Mesures)."
                        .to_owned();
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
            Action::ToggleRibbon => {
                self.ribbon_open = !self.ribbon_open;
                return;
            }
            Action::SetWorkspace(w) => {
                let Some(doc) = self.docs.get_mut(self.active) else {
                    self.status = "Ouvrir ou créer d'abord un montage : l'espace de travail est le sien.".to_owned();
                    return;
                };
                if doc.circuit.workspace != w {
                    // Enregistré avec le montage, comme le reste.
                    doc.checkpoint();
                    doc.circuit.workspace = w;
                }
                self.status = match w {
                    Workspace::Hydraulic => "Espace de travail Hydraulique : composants hydrauliques dans le ruban.",
                    Workspace::Pneumatic => "Espace de travail Pneumatique : composants pneumatiques dans le ruban.",
                    Workspace::ElectroHydraulic => {
                        "Espace de travail Électrohydraulique : composants hydrauliques et électriques, distributeurs à électroaimants."
                    }
                    Workspace::ElectroPneumatic => {
                        "Espace de travail Électropneumatique : composants pneumatiques et électriques, distributeurs à électroaimants."
                    }
                }
                .to_owned();
                self.enter_workspace(w);
                return;
            }
            Action::NewDocument => {
                self.untitled += 1;
                let name = format!("Sans titre {}", self.untitled);
                let mut circuit = Circuit::new(name);
                // On continue dans l'espace de travail du montage affiché.
                if let Some(doc) = self.docs.get(self.active) {
                    circuit.workspace = doc.circuit.workspace;
                }
                self.docs.push(Document::new(circuit));
                self.active = self.docs.len() - 1;
                self.status = "Nouveau montage : insérer des composants depuis le ruban.".to_owned();
                return;
            }
            Action::OpenExample(e) => {
                let circuit = e.build();
                self.enter_workspace(circuit.workspace);
                self.docs.push(Document::new(circuit));
                self.active = self.docs.len() - 1;
                self.status = format!("Exemple ouvert : {}.", e.label());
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
            Action::ToggleCurves => {
                self.curves_open = !self.curves_open;
                self.curves_full = false;
                return;
            }
            Action::ExportPdf => {
                self.pdf_open = true;
                return;
            }
            Action::ToggleCurvesFull => {
                self.curves_full = !self.curves_full;
                self.curves_open = true;
                return;
            }
            Action::ExportCsv => {
                self.export_csv();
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
                let mut params = kind.default_params().placed_in(doc.circuit.workspace);
                // Un tachymètre mesure d'emblée le premier arbre du montage.
                if let hydropneu_core::Params::Tachometer { shaft } = &mut params {
                    *shaft = navigator::shafts(&doc.circuit).first().map(|s| s.0);
                }
                // Une charge va sur le vérin choisi, sinon sur le premier libre.
                if let hydropneu_core::Params::Load { cylinder, .. } = &mut params {
                    let chosen = doc.selection.and_then(|id| doc.circuit.component(id));
                    let chosen = chosen.filter(|c| c.kind().has_rod()).map(|c| c.id);
                    *cylinder = chosen.or_else(|| doc.circuit.free_rod());
                }
                let solenoids = params.controls().is_some() && doc.circuit.workspace.is_electrical();
                let id = doc.circuit.add(params, pos);
                doc.circuit.place_loads();
                doc.selection = Some(id);
                self.status = if solenoids {
                    format!(
                        "{} à électroaimants inséré : le choisir dans les propriétés d'une bobine d'électrovanne.",
                        kind.label()
                    )
                } else if kind == ComponentKind::Load {
                    "Charge insérée : la glisser au bout d'une tige pour l'accrocher, plus loin pour la détacher."
                        .to_owned()
                } else {
                    format!(
                        "{} inséré au centre de la vue : le glisser pour le placer.",
                        kind.label()
                    )
                };
            }
            Action::Rotate => {
                if let Some(id) = doc.selection.filter(|id| !doc.circuit.is_on_a_rod(*id)) {
                    doc.checkpoint();
                    if let Some(c) = doc.circuit.component_mut(id) {
                        c.rotation = c.rotation.next();
                    }
                    doc.circuit.reroute(id);
                }
            }
            Action::Mirror => {
                if let Some(id) = doc.selection.filter(|id| !doc.circuit.is_on_a_rod(*id)) {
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
            Action::ZoomReset => {
                let rect = doc.view.canvas_rect;
                let factor = 1.0 / doc.view.zoom;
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
            | Action::ToggleRibbon
            | Action::NewDocument
            | Action::OpenExample(_)
            | Action::Open
            | Action::Save
            | Action::SaveAs
            | Action::ExportSvg
            | Action::SimStart
            | Action::SimPause
            | Action::SimStep
            | Action::SimStop
            | Action::SimSpeed(_)
            | Action::CalcSettings
            | Action::ToggleCurves
            | Action::ToggleCurvesFull
            | Action::ExportPdf
            | Action::ExportCsv
            | Action::SetWorkspace(_) => {}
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
                if ui.add(egui::Button::new("Ouvrir…").shortcut_text("Ctrl O")).clicked() {
                    actions.push(Action::Open);
                    ui.close();
                }
                ui.menu_button("Ouvrir un exemple", |ui| {
                    for e in examples::Example::ALL {
                        if ui.button(e.label()).clicked() {
                            actions.push(Action::OpenExample(e));
                            ui.close();
                        }
                    }
                });
                for (label, shortcut, action, enabled) in [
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
                    .add_enabled(has_doc, egui::Button::new("Compte rendu PDF…"))
                    .on_hover_text("Schéma, réglages, valeurs mesurées et courbes")
                    .clicked()
                {
                    actions.push(Action::ExportPdf);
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
                // Dans ELEXIA, le thème se change dans le menu du lanceur.
                let tip = match self.theme {
                    ThemeKind::Dark => "Passer au thème clair",
                    ThemeKind::Light => "Passer au thème sombre",
                };
                if !self.embedded && bar_button(ui, pal, "🌗", tip, true).clicked() {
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

/// Carte « espace de travail » à gauche du ruban, comme « Conception » dans
/// SolidCraft : elle choisit le catalogue du ruban pour le montage actif.
fn workspace_card(ui: &mut Ui, pal: &Palette, current: Workspace, open: bool) -> Option<Action> {
    let mut action = None;
    let mut choices = |ui: &mut Ui| {
        for w in Workspace::ALL {
            if ribbon::workspace_menu_item(ui, pal, w, w == current).clicked() {
                action = Some(Action::SetWorkspace(w));
                ui.close();
            }
        }
    };
    // Les noms longs rétrécissent : la carte garde sa largeur.
    let name = |ui: &Ui, text: String, size: f32, room: f32| {
        if !current.is_electrical() {
            return RichText::new(text).strong().size(size);
        }
        let width = ui
            .painter()
            .layout_no_wrap(text.clone(), egui::FontId::proportional(size), pal.text)
            .size()
            .x;
        // 6 % de marge : le gras est un peu plus large.
        let size = size * (room / (width * 1.06)).min(1.0);
        RichText::new(text).strong().size(size)
    };
    if !open {
        // Ruban replié : le nom seul, sur la ligne des onglets.
        card(pal).show(ui, |ui| {
            ui.set_width(120.0);
            ui.set_height(32.0);
            ui.centered_and_justified(|ui| {
                ui.menu_button(name(ui, format!("{} ⏷", current.label()), 14.0, 100.0), choices)
                    .response
                    .on_hover_text("Espace de travail");
            });
        });
        return action;
    }
    card(pal).show(ui, |ui| {
        ui.set_width(120.0);
        ui.set_height(112.0);
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
            ribbon::workspace_icon(ui.painter(), rect, current, pal);
            ui.label(name(ui, current.label().to_owned(), 16.0, 120.0));
            ui.menu_button(
                RichText::new("Espace de travail ⏷").size(12.5).color(pal.text_dim),
                &mut choices,
            );
        });
    });
    action
}

/// Légende des couleurs de pression, en bas à gauche du schéma.
fn pressure_legend(ui: &mut Ui, pal: &Palette, scale: f64) {
    let canvas = ui.min_rect();
    let folded_id = egui::Id::new("hp_legende_repliee");
    let folded = ui.data(|d| d.get_temp::<bool>(folded_id).unwrap_or(false));
    let size = vec2(300.0, if folded { 28.0 } else { 122.0 });
    let rect = egui::Rect::from_min_size(canvas.left_bottom() + vec2(14.0, -size.y - 14.0), size);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        Frame::new()
            .fill(pal.panel.gamma_multiply(0.94))
            .stroke(egui::Stroke::new(1.0_f32, pal.border))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 14.0;
                let arrow = if folded { "▸" } else { "▾" };
                let title = format!("{arrow} Pressions relatives (0 = pression atmosphérique)");
                let title = RichText::new(title).size(11.0).color(pal.text_dim);
                let tip =
                    "Cliquer pour replier ou déplier.\nVide absolu : −1 bar environ. L'huile cavite à son approche.";
                let label = egui::Label::new(title).selectable(false).sense(Sense::click());
                if ui.add(label).on_hover_text(tip).clicked() {
                    ui.data_mut(|d| d.insert_temp(folded_id, !folded));
                }
                if folded {
                    return;
                }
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

/// Zoom, en petit, en bas à droite du schéma.
fn zoom_overlay(ui: &mut Ui, pal: &Palette, zoom: f32) -> Option<Action> {
    let mut action = None;
    let canvas = ui.min_rect();
    let size = vec2(172.0, 36.0);
    let rect = egui::Rect::from_min_size(canvas.right_bottom() - size - vec2(14.0, 14.0), size);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        Frame::new()
            .fill(pal.panel.gamma_multiply(0.94))
            .stroke(egui::Stroke::new(1.0_f32, pal.border))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(Margin::symmetric(6, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if bar_button(ui, pal, "−", "Zoom arrière (molette)", true).clicked() {
                        action = Some(Action::ZoomOut);
                    }
                    let text = RichText::new(format!("{} %", (zoom * 100.0).round())).size(12.5);
                    let reset = egui::Button::new(text.color(pal.text)).frame(false);
                    if ui
                        .add_sized([56.0, 30.0], reset)
                        .on_hover_text("Revenir à 100 %")
                        .clicked()
                    {
                        action = Some(Action::ZoomReset);
                    }
                    if bar_button(ui, pal, "+", "Zoom avant (molette)", true).clicked() {
                        action = Some(Action::ZoomIn);
                    }
                    if bar_button(ui, pal, "⛶", "Voir tout le schéma (F)", true).clicked() {
                        action = Some(Action::Fit);
                    }
                });
            });
    });
    action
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
    use hydropneu_core::{GridPos, Params, PortRef, ValvePosition};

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

    /// Démarre le montage 1 (avec un manomètre), sort la tige pendant
    /// `seconds` secondes simulées.
    fn running_app(seconds: f64) -> HydroPneuApp {
        use hydropneu_core::{Params, ValvePosition};
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        app.docs[0] = Document::new(crate::recording::tests::with_gauge());
        app.run(Action::SimStart, &ctx);
        let doc = &mut app.docs[0];
        if let Some(Params::Valve43 { position, .. }) = doc
            .circuit
            .components
            .iter_mut()
            .find(|c| c.kind() == ComponentKind::Valve43)
            .map(|c| &mut c.params)
        {
            *position = ValvePosition::Left;
        }
        let run = doc.run.as_mut().unwrap();
        run.advance(&mut doc.circuit, seconds).unwrap();
        app
    }

    #[test]
    fn pdf_report_has_every_section() {
        let mut app = running_app(3.0);
        app.docs[0].run.as_mut().unwrap().running = false;
        {
            let (rec, view) = app.docs[0].curves_parts();
            let rec = rec.unwrap();
            let find = |p| rec.channels.iter().position(|c| c.probe == p).unwrap();
            let (pos, speed) = (find(recording::Probe::RodPosition), find(recording::Probe::RodSpeed));
            let target = curves::layout(rec, view)
                .iter()
                .find(|g| g.channels.contains(&pos))
                .unwrap()
                .id;
            view.assign(rec, speed, target);
            view.a = Some(0.5);
            view.b = Some(2.5);
            view.analysed = Some(rec.channels[pos].key());
        }
        let pdf = report::build(&app.docs[0], report::Sections::default(), "16/12/2026").unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        if let Ok(path) = std::env::var("HYDROPNEU_PDF") {
            std::fs::write(path, &pdf).unwrap();
        }
        let text = String::from_utf8_lossy(&pdf);
        let pages = text.matches("/Type /Page").count() + text.matches("/Type/Page").count()
            - text.matches("/Type /Pages").count()
            - text.matches("/Type/Pages").count();
        assert!(pages >= 3, "schéma, réglages, courbes : {pages} pages");
        // Sans mesures : schéma et réglages seulement.
        let bare = Document::new(hydropneu_core::examples::montage1());
        assert!(report::build(&bare, report::Sections::default(), "16/12/2026").is_ok());
    }

    #[test]
    fn pdf_report_of_a_pneumatic_cycle() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        app.docs[0] = Document::new(examples::pneumatique3());
        app.run(Action::SimStart, &ctx);
        let doc = &mut app.docs[0];
        let start = doc
            .circuit
            .components
            .iter()
            .find(|c| c.kind() == ComponentKind::PneuValve32 && c.params.cam().is_none())
            .unwrap()
            .id;
        let run = doc.run.as_mut().unwrap();
        run.advance(&mut doc.circuit, 0.2).unwrap();
        doc.circuit.component_mut(start).unwrap().params.set_cell(0);
        run.advance(&mut doc.circuit, 0.1).unwrap();
        doc.circuit.component_mut(start).unwrap().params.set_cell(1);
        run.advance(&mut doc.circuit, 1.7).unwrap();
        run.running = false;
        let pdf = report::build(&app.docs[0], report::Sections::default(), "17/12/2026").unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        if let Ok(path) = std::env::var("HYDROPNEU_PDF_PNEU") {
            std::fs::write(path, &pdf).unwrap();
        }
    }

    #[test]
    fn curves_zoom_and_cursors_with_the_mouse() {
        let ctx = egui::Context::default();
        let mut app = running_app(3.0);
        app.docs[0].run.as_mut().unwrap().running = false;
        app.run(Action::ToggleCurvesFull, &ctx);
        assert!(app.curves_open && app.curves_full);
        let mut time = 0.0;
        let mut frame = |app: &mut HydroPneuApp, events: Vec<egui::Event>| {
            time += 0.05;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.show(ctx));
        };
        let at = |x, y| egui::Event::PointerMoved(egui::pos2(x, y));
        frame(&mut app, vec![at(600.0, 500.0)]);

        // Rectangle de zoom : le temps, et les valeurs du graphe de départ.
        frame(&mut app, vec![button(egui::pos2(600.0, 500.0), true)]);
        frame(&mut app, vec![at(650.0, 505.0)]);
        frame(&mut app, vec![at(800.0, 530.0)]);
        frame(&mut app, vec![button(egui::pos2(800.0, 530.0), false)]);
        let zoom = app.docs[0].curves.zoom.clone().expect("zoomé");
        assert!(
            zoom.t.0 > 0.5 && zoom.t.1 < 4.5 && zoom.t.1 - zoom.t.0 < 2.0,
            "{zoom:?}"
        );
        assert!(!zoom.y.is_empty(), "rectangle haut de 30 px : valeurs zoomées aussi");

        // Clic : curseur A sur un échantillon, dans la plage zoomée.
        frame(&mut app, vec![at(700.0, 600.0)]);
        frame(&mut app, vec![button(egui::pos2(700.0, 600.0), true)]);
        frame(&mut app, vec![button(egui::pos2(700.0, 600.0), false)]);
        let a = app.docs[0].curves.a.expect("A posé");
        assert!(a > zoom.t.0 && a < zoom.t.1, "{a}");
        let period = recording::PERIOD_S;
        assert!(
            ((a / period).round() * period - a).abs() < 1e-9,
            "sur un échantillon : {a}"
        );

        // Double-clic : zoom complet ; le zoom précédent reste accessible.
        for pressed in [true, false, true, false] {
            frame(&mut app, vec![button(egui::pos2(700.0, 600.0), pressed)]);
        }
        assert_eq!(app.docs[0].curves.zoom, None);
        app.docs[0].curves.zoom_back();
        assert_eq!(app.docs[0].curves.zoom, Some(zoom));

        // Échap : retour au schéma, courbes toujours ouvertes.
        frame(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        frame(&mut app, vec![]);
        assert!(app.curves_open && !app.curves_full);
    }

    #[test]
    fn curves_follow_the_simulation_and_survive_stop() {
        let ctx = egui::Context::default();
        let mut app = running_app(1.0);
        let n = app.docs[0].recording().unwrap().times.len();
        assert_eq!(n, (1.0 / recording::PERIOD_S).round() as usize + 1);
        // L'onglet Mesures ouvre le panneau ; il se dessine en marche.
        app.tab = RibbonTab::Measures;
        app.curves_open = true;
        run_frame(&mut app, &ctx);
        let n = app.docs[0].recording().unwrap().times.len();
        assert!(n > 101, "l'image a fait avancer la simulation");
        app.run(Action::SimStop, &ctx);
        assert!(!app.sim_status().started);
        let kept = app.docs[0].recording().expect("mesures gardées après l'arrêt");
        assert_eq!(kept.times.len(), n);
        run_frame(&mut app, &ctx);
        // Un nouveau départ repart de zéro.
        app.run(Action::SimStart, &ctx);
        assert_eq!(app.docs[0].recording().unwrap().times.len(), 1);
        assert!(app.docs[0].last_recording.is_none());
        app.run(Action::ToggleCurves, &ctx);
        assert!(!app.curves_open);
    }

    /// Image de l'interface en SVG, pour la contrôler à l'œil
    /// (`HYDROPNEU_SNAPSHOT=/chemin/vue.svg cargo test -p hydropneu-app snapshot -- --ignored`,
    /// puis rsvg-convert). Courbes après 3 s de sortie de tige, curseur posé.
    #[test]
    #[ignore = "contrôle visuel à la demande"]
    fn snapshot() {
        let path = std::env::var("HYDROPNEU_SNAPSHOT").expect("HYDROPNEU_SNAPSHOT");
        let ctx = egui::Context::default();
        let mut app = running_app(3.0);
        if std::env::var("HYDROPNEU_THEME").as_deref() == Ok("light") {
            app.theme = ThemeKind::Light;
        }
        app.docs[0].run.as_mut().unwrap().running = false;
        app.tab = RibbonTab::Measures;
        app.curves_open = true;
        // Wattmètre en sortie de pompe et tachymètre sur la pompe.
        if std::env::var("HYDROPNEU_INSTR").is_ok() {
            let mut c = crate::recording::tests::with_gauge();
            let pump = c
                .components
                .iter()
                .find(|x| x.kind() == ComponentKind::FixedPump)
                .unwrap();
            let (pump, at) = (pump.id, pump.pos);
            let out = PortRef::new(pump, "out");
            let k = c.connections.iter().position(|k| k.a == out || k.b == out).unwrap();
            let conn = c.connections.remove(k);
            let other = if conn.a == out { conn.b } else { conn.a };
            let meter = c.add(Params::Wattmeter, GridPos::new(at.x, at.y - 8));
            c.connect(out, PortRef::new(meter, "in"), vec![]).unwrap();
            c.connect(PortRef::new(meter, "out"), other, vec![]).unwrap();
            let tacho = c.add(Params::Tachometer { shaft: Some(pump) }, GridPos::new(at.x - 8, at.y));
            app.docs[0] = Document::new(c);
            app.run(Action::SimStart, &ctx);
            let doc = &mut app.docs[0];
            if let Some(Params::Valve43 { position, .. }) = doc
                .circuit
                .components
                .iter_mut()
                .find(|c| c.kind() == ComponentKind::Valve43)
                .map(|c| &mut c.params)
            {
                *position = ValvePosition::Left;
            }
            let run = doc.run.as_mut().unwrap();
            run.advance(&mut doc.circuit, 3.0).unwrap();
            run.running = false;
            doc.selection = Some(tacho);
        }
        // Montage pneumatique d'exemple n (HYDROPNEU_PNEU=n:t) : 0,5 s de mise
        // en pression, puis t secondes après l'appui sur les boutons.
        if let Ok(spec) = std::env::var("HYDROPNEU_PNEU") {
            let (n, t) = spec.split_once(':').unwrap_or(("1", spec.as_str()));
            let example = match n {
                "2" => examples::Example::Pneumatique2,
                "3" => examples::Example::Pneumatique3,
                "4" => examples::Example::Pneumatique4,
                "5" => examples::Example::Pneumatique5,
                "6" => examples::Example::Pneumatique6,
                _ => examples::Example::Pneumatique1,
            };
            app.docs[0] = Document::new(example.build());
            app.run(Action::SimStart, &ctx);
            let doc = &mut app.docs[0];
            let run = doc.run.as_mut().unwrap();
            run.advance(&mut doc.circuit, 0.5).unwrap();
            for c in &mut doc.circuit.components {
                let button = c
                    .params
                    .controls()
                    .is_some_and(|k| k.left.command == hydropneu_core::Command::PushButton)
                    && c.params.cam().is_none();
                if button {
                    c.params.set_cell(0);
                }
            }
            run.advance(&mut doc.circuit, t.parse().unwrap_or(0.2)).unwrap();
            run.running = false;
            // Propriétés d'un capteur à galet sélectionné, s'il y en a un.
            doc.selection = doc
                .circuit
                .components
                .iter()
                .find(|c| c.params.cam().is_some())
                .map(|c| c.id);
            app.curves_open = false;
        }
        // Montage hydraulique d'exemple n (HYDROPNEU_HYD=n:t) : le premier
        // distributeur manœuvré à la main passe à gauche pendant t secondes.
        if let Ok(spec) = std::env::var("HYDROPNEU_HYD") {
            let (n, t) = spec.split_once(':').unwrap_or(("2", spec.as_str()));
            let example = match n {
                "3" => examples::Example::Hydraulique3,
                "4" => examples::Example::Hydraulique4,
                "5" => examples::Example::Hydraulique5,
                _ => examples::Example::Hydraulique2,
            };
            app.docs[0] = Document::new(example.build());
            app.run(Action::SimStart, &ctx);
            let doc = &mut app.docs[0];
            if let Some(v) = doc
                .circuit
                .components
                .iter_mut()
                .find(|c| c.params.controls().is_some() && !c.params.is_automatic())
            {
                v.params.set_cell(0);
            }
            let run = doc.run.as_mut().unwrap();
            run.advance(&mut doc.circuit, t.parse().unwrap_or(1.0)).unwrap();
            run.running = false;
            app.curves_open = false;
        }
        // Montage électrique d'exemple (HYDROPNEU_ELEC=n:t, n = 1 à 4 pour
        // l'électropneumatique, h, h2 à h5 pour l'électrohydraulique) : le bouton à
        // fermeture le plus à gauche est tenu appuyé pendant t secondes.
        if let Ok(spec) = std::env::var("HYDROPNEU_ELEC") {
            let (n, t) = spec.split_once(':').unwrap_or(("1", spec.as_str()));
            let example = match n {
                "2" => examples::Example::Electropneumatique2,
                "3" => examples::Example::Electropneumatique3,
                "4" => examples::Example::Electropneumatique4,
                "h" => examples::Example::Electrohydraulique1,
                "h2" => examples::Example::Electrohydraulique2,
                "h3" => examples::Example::Electrohydraulique3,
                "h4" => examples::Example::Electrohydraulique4,
                "h5" => examples::Example::Electrohydraulique5,
                _ => examples::Example::Electropneumatique1,
            };
            app.docs[0] = Document::new(example.build());
            app.run(Action::SimStart, &ctx);
            let doc = &mut app.docs[0];
            if let Some(b) = doc
                .circuit
                .components
                .iter_mut()
                .filter(|c| {
                    matches!(
                        c.params,
                        Params::ManualSwitch {
                            normally_open: true,
                            ..
                        }
                    )
                })
                .min_by_key(|c| c.pos.x)
            {
                b.params.set_cell(0);
            }
            let run = doc.run.as_mut().unwrap();
            run.advance(&mut doc.circuit, t.parse().unwrap_or(1.0)).unwrap();
            run.running = false;
            // Relais temporisé sélectionné, s'il y en a un.
            let mut all = doc.circuit.components.iter();
            doc.selection = all.find(|c| c.kind() == ComponentKind::TimerCoil).map(|c| c.id);
            app.curves_open = false;
        }
        // Courbes en plein écran : vitesse avec la position, calculs entre A et B.
        if std::env::var("HYDROPNEU_FULL").is_ok() {
            app.curves_full = true;
            let (rec, view) = app.docs[0].curves_parts();
            let rec = rec.unwrap();
            let find = |p| rec.channels.iter().position(|c| c.probe == p).unwrap();
            let (pos, speed) = (find(recording::Probe::RodPosition), find(recording::Probe::RodSpeed));
            let target = curves::layout(rec, view)
                .iter()
                .find(|g| g.channels.contains(&pos))
                .unwrap()
                .id;
            view.assign(rec, speed, target);
            view.a = Some(0.0);
            view.b = Some(1.0);
            view.analysed = Some(rec.channels[speed].key());
        }
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1440.0, 900.0));
        let mut out = None;
        for _ in 0..4 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events: vec![egui::Event::PointerMoved(egui::pos2(900.0, 760.0))],
                ..Default::default()
            };
            out = Some(ctx.run(input, |ctx| app.show(ctx)));
        }
        let svg = snapshot_svg::render(&out.unwrap().shapes, screen, app.palette().app_bar);
        std::fs::write(path, svg).unwrap();
    }

    /// Image avec un événement de pointeur à l'écran (1400 × 900).
    fn frame_with(app: &mut HydroPneuApp, ctx: &egui::Context, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.show(ctx));
    }

    fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Point écran d'un point du repère local du distributeur 4/3.
    fn valve_point(app: &HydroPneuApp, local: [f32; 2]) -> (hydropneu_core::ComponentId, egui::Pos2) {
        let doc = &app.docs[0];
        let c = doc
            .circuit
            .components
            .iter()
            .find(|c| c.kind() == ComponentKind::Valve43)
            .unwrap();
        let shift = doc.valve_shifts.get(&c.id).copied().unwrap_or(0.0);
        let tf = canvas::Transform::of(doc.view.canvas_rect, &doc.view);
        let at = tf.to_screen(hydropneu_symbols::to_world(c, [local[0] + shift, local[1]]));
        (c.id, at)
    }

    fn valve_cell(app: &HydroPneuApp, id: hydropneu_core::ComponentId) -> Option<usize> {
        app.docs[0].circuit.component(id).and_then(|c| c.params.active_cell())
    }

    /// Bouton-poussoir contre ressort : actif tant qu'on appuie, retour au
    /// repos au relâchement ; bistable : l'impulsion est gardée.
    #[test]
    fn push_buttons_spring_back_and_bistable_holds() {
        use hydropneu_core::ControlPreset;
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        let set_preset = |app: &mut HydroPneuApp, preset: ControlPreset| {
            let doc = &mut app.docs[0];
            let valve = doc
                .circuit
                .components
                .iter_mut()
                .find(|c| c.kind() == ComponentKind::Valve43)
                .unwrap();
            *valve.params.controls_mut().unwrap() = preset.controls(true);
            valve.params.set_cell(1);
        };
        set_preset(&mut app, ControlPreset::PushButtonSpring);
        frame_with(&mut app, &ctx, Vec::new());
        app.run(Action::SimStart, &ctx);
        frame_with(&mut app, &ctx, Vec::new());

        // Appui sur la case de gauche (centre x = -6) : la case est prise
        // tout de suite, sans attendre le clic.
        let (id, at) = valve_point(&app, [-6.0, 0.0]);
        assert_eq!(valve_cell(&app, id), Some(1));
        frame_with(&mut app, &ctx, vec![egui::Event::PointerMoved(at), button(at, true)]);
        assert_eq!(valve_cell(&app, id), Some(0), "case prise à l'appui");
        assert_eq!(app.docs[0].held, Some(id));
        // Le bouton tenu, la simulation avance et le tiroir reste actionné.
        for _ in 0..5 {
            frame_with(&mut app, &ctx, Vec::new());
        }
        assert_eq!(valve_cell(&app, id), Some(0));
        let before = app.docs[0].circuit.component(id).unwrap().pos;
        // Relâché (même un peu plus loin) : le ressort ramène au centre, et
        // le distributeur n'a pas été déplacé.
        let away = at + vec2(30.0, 0.0);
        frame_with(&mut app, &ctx, vec![egui::Event::PointerMoved(away)]);
        frame_with(&mut app, &ctx, vec![button(away, false)]);
        assert_eq!(valve_cell(&app, id), Some(1), "rappel au relâchement");
        assert_eq!(app.docs[0].held, None);
        assert_eq!(app.docs[0].circuit.component(id).unwrap().pos, before);
        assert!(!app.docs[0].dirty, "manœuvre momentanée : montage inchangé");

        // Bistable : appui sur le bouton de droite (x = 10,5, hors des cases).
        set_preset(&mut app, ControlPreset::Bistable);
        for _ in 0..20 {
            frame_with(&mut app, &ctx, Vec::new());
        }
        let (_, right) = valve_point(&app, [10.5, 0.0]);
        frame_with(
            &mut app,
            &ctx,
            vec![egui::Event::PointerMoved(right), button(right, true)],
        );
        frame_with(&mut app, &ctx, vec![button(right, false)]);
        frame_with(&mut app, &ctx, Vec::new());
        assert_eq!(valve_cell(&app, id), Some(2), "impulsion à droite gardée");
        assert_eq!(app.docs[0].held, None);
    }

    /// Dans un hôte : style SolidCraft le temps du module, style de l'hôte
    /// rendu ensuite, thème qui suit l'hôte, polices de l'hôte gardées.
    #[test]
    fn embedded_module_leaves_the_host_style_alone() {
        let ctx = egui::Context::default();
        ctx.set_visuals(egui::Visuals::light());
        let host = ctx.style();
        let mut app = HydroPneuApp::embedded(true);
        assert_eq!(app.theme, ThemeKind::Dark);
        let mut panel_fill_seen = None;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 900.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            app.show(ctx);
            panel_fill_seen = Some(ctx.style().visuals.panel_fill);
        });
        assert_eq!(*ctx.style(), *host, "style de l'hôte rendu");
        assert_eq!(panel_fill_seen, Some(host.visuals.panel_fill));
        app.set_dark_mode(false);
        assert_eq!(app.theme, ThemeKind::Light);
        // L'hôte qui remet son style à chaque image ne fait pas perdre le nôtre :
        // le style SolidCraft est réappliqué au début de chaque image.
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            ctx.set_visuals(egui::Visuals::dark());
            app.show(ctx);
        });
        assert!(ctx.fonts(|f| f.definitions().font_data.keys().all(|k| !k.starts_with("plex"))));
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

    fn ribbon_height(ctx: &egui::Context) -> f32 {
        let state = egui::containers::panel::PanelState::load(ctx, "hp_ruban".into());
        state.expect("ruban dessiné").rect.height()
    }

    /// Aucun onglet n'étire le ruban, et l'électricité a un bouton par
    /// composant (le groupe s'écrivait une lettre par ligne).
    #[test]
    fn electrical_components_have_their_tab() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        for w in Workspace::ALL {
            app.run(Action::SetWorkspace(w), &ctx);
            for tab in [RibbonTab::Schema, RibbonTab::Electrical] {
                app.tab = tab;
                let texts = drawn_texts(&mut app, &ctx);
                assert!(ribbon_height(&ctx) < 185.0, "{tab:?} : {}", ribbon_height(&ctx));
                let lamp = texts.iter().any(|(t, _)| t == "Voyant");
                assert_eq!(lamp, tab == RibbonTab::Electrical, "{w:?} {tab:?}");
            }
        }
    }

    /// Textes d'une image de cette largeur, avec leur place à l'écran, limitée
    /// à ce qui se voit.
    fn placed_texts(app: &mut HydroPneuApp, ctx: &egui::Context, width: f32) -> Vec<(String, egui::Rect, bool)> {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 800.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut texts = Vec::new();
        for _ in 0..3 {
            let out = ctx.run(input.clone(), |ctx| app.show(ctx));
            texts = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => {
                        let r = t.visual_bounding_rect();
                        let seen = screen.contains_rect(r) && c.clip_rect.expand(1.0).contains_rect(r);
                        Some((t.galley.text().to_owned(), r, seen))
                    }
                    _ => None,
                })
                .collect();
        }
        texts
    }

    /// Composants électriques, distributeur, actionneur et bouton de fin du
    /// ruban : tous entiers à l'écran.
    fn assert_seen(texts: &[(String, egui::Rect, bool)], labels: &[&str]) {
        for l in labels {
            let found = texts.iter().find(|(t, _, _)| t == l);
            let (_, r, seen) = found.unwrap_or_else(|| panic!("« {l} » absent"));
            assert!(seen, "« {l} » coupé : {r:?}");
        }
    }

    const ELECTRICAL_LABELS: [&str; 5] = ["Alimentation", "Pressostat", "Voyant", "Bobine", "Supprimer"];

    /// Choisir un espace électrique met la commande et la puissance sous la
    /// main, sans défiler, dès 1 280 px.
    #[test]
    fn electrical_workspaces_show_their_components_at_1280() {
        for (w, valve) in [
            (Workspace::ElectroHydraulic, "Distributeur"),
            (Workspace::ElectroPneumatic, "Distributeur"),
        ] {
            let ctx = egui::Context::default();
            let mut app = HydroPneuApp::new();
            placed_texts(&mut app, &ctx, 1280.0);
            app.run(Action::SetWorkspace(w), &ctx);
            assert_eq!(app.tab, RibbonTab::Electrical);
            let texts = placed_texts(&mut app, &ctx, 1280.0);
            assert_seen(&texts, &ELECTRICAL_LABELS);
            assert!(texts.iter().any(|(t, _, seen)| t.starts_with(valve) && *seen), "{w:?}");
            assert!(texts.iter().any(|(t, _, seen)| t.starts_with("Actionneurs") && *seen));
            // Le nom tient dans sa carte de 120 px.
            let name = texts.iter().find(|(t, _, _)| t == w.label()).unwrap();
            assert!(name.1.width() <= 120.0, "{:?}", name.1);
            app.run(Action::ToggleRibbon, &ctx);
            let texts = placed_texts(&mut app, &ctx, 1280.0);
            let name = texts.iter().find(|(t, _, _)| t.starts_with(w.label())).unwrap();
            assert!(
                name.2 && name.1.width() <= 120.0 && name.1.height() < 20.0,
                "{:?}",
                name.1
            );
        }
    }

    /// Sur un écran large, l'onglet Schéma suffit : le fluide et la commande.
    #[test]
    fn a_wide_schema_tab_shows_the_electrical_group() {
        for w in Workspace::ALL {
            let ctx = egui::Context::default();
            let mut app = HydroPneuApp::new();
            // Juste la largeur qui déclenche l'affichage : tout doit tenir.
            placed_texts(&mut app, &ctx, 2000.0);
            let width = 2000.0 + (ribbon::ELECTRICAL_IN_SCHEMA - app.ribbon_width).ceil();
            placed_texts(&mut app, &ctx, width);
            app.run(Action::SetWorkspace(w), &ctx);
            assert_eq!(app.tab, RibbonTab::Schema, "{w:?}");
            let texts = placed_texts(&mut app, &ctx, width);
            let lamp = texts.iter().any(|(t, _, _)| t == "Voyant");
            assert_eq!(lamp, w.is_electrical(), "{w:?}");
            if lamp {
                assert_seen(&texts, &ELECTRICAL_LABELS);
            }
        }
    }

    /// L'onglet Électricité des espaces Hydraulique et Pneumatique ne montre
    /// que l'électricité, comme avant.
    #[test]
    fn plain_workspaces_keep_their_electrical_tab() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        for w in [Workspace::Hydraulic, Workspace::Pneumatic] {
            app.run(Action::SetWorkspace(w), &ctx);
            assert_eq!(app.tab, RibbonTab::Schema);
            app.tab = RibbonTab::Electrical;
            let texts = drawn_texts(&mut app, &ctx);
            assert!(!texts
                .iter()
                .any(|(t, _)| t.starts_with("Distribution") || t.starts_with("Actionneurs")));
        }
    }

    /// Le temps restant ne bouge pas en pause, avance au pas à pas, et un
    /// arrêt remet la temporisation à zéro.
    #[test]
    fn a_timer_follows_the_simulated_time() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        let mut c = examples::Example::Electrohydraulique5.build();
        let timer = c.components.iter().find(|x| x.kind() == ComponentKind::TimerCoil);
        let timer = timer.unwrap().id;
        // Pressostat et S2 fermés au repos : KT1 est alimenté dès le départ.
        for x in &mut c.components {
            if let Params::PressureSwitch { normally_open, .. } | Params::ManualSwitch { normally_open, .. } =
                &mut x.params
            {
                *normally_open = false;
            }
        }
        app.docs[0] = Document::new(c);
        let left = |app: &HydroPneuApp| app.docs[0].run.as_ref().unwrap().engine.timer_remaining_s(timer);
        app.run(Action::SimStart, &ctx);
        app.run(Action::SimPause, &ctx);
        let start = left(&app).unwrap();
        assert!((start - 3.0).abs() < 1e-9, "{start}");
        let texts = drawn_texts(&mut app, &ctx);
        assert!(texts.iter().any(|(t, _)| t == "reste 3,0 s"));
        for _ in 0..5 {
            app.run(Action::SimStep, &ctx);
        }
        let stepped = left(&app).unwrap();
        assert!((start - stepped - 5.0 * simulation::STEP_S).abs() < 1e-6, "{stepped}");
        // En pause, l'horloge de l'écran avance, pas la temporisation.
        for i in 0..20 {
            let input = egui::RawInput {
                time: Some(f64::from(i)),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.show(ctx));
        }
        assert_eq!(left(&app), Some(stepped));
        app.run(Action::SimStop, &ctx);
        app.run(Action::SimStart, &ctx);
        assert_eq!(left(&app), Some(start));
    }

    /// Le relais temporisé est dans le menu du groupe Électricité et dans la
    /// recherche ; ses propriétés se règlent, un contact le désigne.
    #[test]
    fn a_timer_is_inserted_and_set() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        let found = ribbon::search("temporise");
        assert!(found
            .iter()
            .any(|(_, a)| *a == Action::Insert(ComponentKind::TimerCoil)));
        app.run(Action::Insert(ComponentKind::TimerCoil), &ctx);
        let texts = drawn_texts(&mut app, &ctx);
        for wanted in ["KT1 · 3 s", "Temporisation"] {
            assert!(texts.iter().any(|(t, _)| t == wanted), "{wanted}");
        }
        app.run(Action::Insert(ComponentKind::RelayContact), &ctx);
        let mut all = app.docs[0].circuit.components.iter();
        let timer = all.find(|c| c.kind() == ComponentKind::TimerCoil).unwrap().id;
        let contact = app.docs[0].circuit.components.last_mut().unwrap();
        if let Params::RelayContact { relay, .. } = &mut contact.params {
            *relay = Some(timer);
        }
        let texts = drawn_texts(&mut app, &ctx);
        assert!(texts
            .iter()
            .any(|(t, _)| t.starts_with("Contact à fermeture (NO) temporisé")));
    }

    /// Saisie au clavier en marche : « 10 » passe par « 1 » dans le montage,
    /// pas dans le calcul. À la fin (Entrée, autre composant choisi dans
    /// l'arbre, autre montage), la valeur est au bon endroit et le calcul la
    /// prend.
    #[test]
    fn typing_a_delay_does_not_switch_the_relay() {
        use egui::{Event, Key, Modifiers};
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum End {
            Enter,
            Escape,
            Tree,
            Tab,
            Hidden,
        }
        // Écran haut : tout le panneau de propriétés se voit. Images de temps
        // nul : seul `advance` fait avancer la simulation.
        let frame = |app: &mut HydroPneuApp, ctx: &egui::Context, events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 2000.0))),
                time: Some(0.0),
                events,
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| app.show(ctx));
            let texts = out.shapes.into_iter().filter_map(|c| match c.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect())),
                _ => None,
            });
            texts.collect::<Vec<_>>()
        };
        // KT1 alimenté en permanence par un interrupteur fermé, et KT2 isolé.
        let build = |delay: f64| {
            let mut c = hydropneu_core::Circuit::new("saisie");
            let g0 = c.add(Params::PowerSupply, GridPos::new(0, 0));
            let timer = |delay_s| Params::TimerCoil {
                mode: hydropneu_core::TimerMode::OnDelay,
                delay_s,
            };
            let kt1 = c.add(timer(delay), GridPos::new(12, 0));
            let kt2 = c.add(timer(7.0), GridPos::new(24, 0));
            c.add(ComponentKind::ManualSwitch.default_params(), GridPos::new(36, 0));
            for (a, b) in [("+", "A1"), ("0V", "A2")] {
                c.connect(PortRef::new(g0, a), PortRef::new(kt1, b), vec![]).unwrap();
            }
            (Document::new(c), kt1, kt2)
        };
        let delay = |app: &HydroPneuApp, doc: usize, id| match app.docs[doc].circuit.component(id).unwrap().params {
            Params::TimerCoil { delay_s, .. } => delay_s,
            _ => unreachable!(),
        };
        // Temps restant après `s` secondes de simulation (par images).
        let after = |app: &mut HydroPneuApp, s: f64, id| {
            let doc = &mut app.docs[0];
            doc.apply_delay_hold();
            let run = doc.run.as_mut().unwrap();
            run.advance(&mut doc.circuit, s).unwrap();
            run.engine.timer_remaining_s(id)
        };
        for end in [End::Enter, End::Escape, End::Tree, End::Tab, End::Hidden] {
            let ctx = egui::Context::default();
            let mut app = HydroPneuApp::new();
            let (doc, kt1, kt2) = build(3.0);
            app.docs = vec![doc, build(4.0).0];
            app.active = 0;
            app.docs[0].selection = Some(kt1);
            app.docs[1].selection = Some(kt1);
            app.docs[0].run = Some(simulation::Run::new(&app.docs[0].circuit, 1.0));
            app.docs[0].run.as_mut().unwrap().running = false;
            assert!((after(&mut app, 2.0, kt1).unwrap() - 1.0).abs() < 1e-6);
            for _ in 0..3 {
                frame(&mut app, &ctx, vec![]);
            }
            let texts = frame(&mut app, &ctx, vec![]);
            let place = |wanted: &dyn Fn(&str) -> bool| texts.iter().find(|(t, _)| wanted(t)).map(|t| t.1.center());
            let click = |app: &mut HydroPneuApp, at| {
                frame(app, &ctx, vec![Event::PointerMoved(at)]);
                frame(app, &ctx, vec![button(at, true)]);
                frame(app, &ctx, vec![button(at, false)]);
                frame(app, &ctx, vec![]);
            };
            let note = "Le relais garde 3 s jusqu'à la fin de la saisie.";
            assert!(place(&|t| t == note).is_none());
            let list: Vec<&str> = texts.iter().map(|t| t.0.as_str()).collect();
            let field = place(&|t| t.starts_with("3") && t.ends_with(" s") && !t.contains("KT"));
            click(&mut app, field.unwrap_or_else(|| panic!("champ : {list:?}")));
            for (t, typed) in [("1", 1.0), ("0", 10.0)] {
                frame(&mut app, &ctx, vec![Event::Text(t.to_owned())]);
                let texts = frame(&mut app, &ctx, vec![]);
                assert!(texts.iter().any(|(t, _)| t == note), "{end:?} : note absente");
                // Le montage suit la frappe, le calcul garde 3 s.
                assert_eq!(delay(&app, 0, kt1), typed, "{end:?}");
                let left = after(&mut app, 0.25, kt1).expect("KT1 a basculé pendant la frappe");
                assert!(left <= 0.75 + 1e-6, "{end:?} : reste {left} s");
            }
            match end {
                End::Enter | End::Escape => {
                    // Le calcul peut changer le montage pendant la frappe
                    // (case d'un distributeur) : pas une étape à annuler.
                    app.docs[0].circuit.components.last_mut().unwrap().params.set_cell(0);
                    let enter = Event::Key {
                        key: if end == End::Enter { Key::Enter } else { Key::Escape },
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    };
                    frame(&mut app, &ctx, vec![enter]);
                }
                End::Tree => {
                    let at = place(&|t| t.starts_with("KT2") && !t.contains("·"));
                    click(&mut app, at.unwrap_or_else(|| panic!("arbre : {list:?}")));
                    assert_eq!(app.docs[0].selection, Some(kt2));
                }
                End::Tab => {
                    let tabs: Vec<_> = texts
                        .iter()
                        .filter(|(t, r)| t.starts_with("saisie") && r.top() < 44.0)
                        .collect();
                    click(&mut app, tabs[1].1.center());
                    assert_eq!(app.active, 1);
                }
                End::Hidden => {
                    app.curves_open = true;
                    app.curves_full = true;
                }
            }
            for _ in 0..3 {
                let texts = frame(&mut app, &ctx, vec![]);
                assert!(texts.iter().all(|(t, _)| t != note), "{end:?} : note restée");
            }
            // Échap abandonne la saisie, sans trace.
            let kept = end != End::Escape;
            let expected = if kept { 10.0 } else { 3.0 };
            assert_eq!(delay(&app, 0, kt1), expected, "{end:?}");
            assert_eq!((app.docs[0].can_undo(), app.docs[0].dirty), (kept, kept), "{end:?}");
            assert_eq!(
                (delay(&app, 0, kt2), delay(&app, 1, kt1), delay(&app, 1, kt2)),
                (7.0, 4.0, 7.0),
                "{end:?}"
            );
            // 2,75 s comptées sur 10 (ou 3).
            let left = after(&mut app, 0.25, kt1).unwrap();
            assert!((left - (expected - 2.75)).abs() < 1e-6, "{end:?} : reste {left} s");
        }
    }

    /// Le même distributeur, posé depuis chaque espace.
    #[test]
    fn a_valve_inserted_in_an_electrical_workspace_has_solenoids() {
        use hydropneu_core::Command;
        let ctx = egui::Context::default();
        for (w, kind, left, right) in [
            (
                Workspace::Hydraulic,
                ComponentKind::Valve43,
                Command::Lever,
                Command::Lever,
            ),
            (
                Workspace::ElectroHydraulic,
                ComponentKind::Valve43,
                Command::Solenoid,
                Command::Solenoid,
            ),
            (
                Workspace::ElectroPneumatic,
                ComponentKind::PneuValve52,
                Command::Solenoid,
                Command::None,
            ),
        ] {
            let mut app = HydroPneuApp::new();
            app.run(Action::NewDocument, &ctx);
            app.run(Action::SetWorkspace(w), &ctx);
            app.run(Action::Insert(kind), &ctx);
            let doc = app.doc().unwrap();
            let valve = doc.circuit.component(doc.selection.unwrap()).unwrap();
            let c = valve.params.controls().unwrap();
            assert_eq!((c.left.command, c.right.command), (left, right), "{w:?}");
            assert_eq!(
                app.status.contains("électroaimants"),
                w.is_electrical(),
                "{}",
                app.status
            );
        }
    }

    /// Les exemples électriques s'ouvrent dans leur espace, électricité visible.
    #[test]
    fn electrical_examples_open_in_their_workspace() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        for e in examples::Example::ALL {
            app.run(Action::OpenExample(e), &ctx);
            let w = app.doc().unwrap().circuit.workspace;
            let electrical = e.label().starts_with("Électro");
            assert_eq!(w.is_electrical(), electrical, "{e:?}");
            let tab = if electrical {
                RibbonTab::Electrical
            } else {
                RibbonTab::Schema
            };
            assert_eq!(app.tab, tab, "{e:?}");
        }
    }

    /// Fichier électrique ouvert, autre montage, nouveau montage : l'onglet du
    /// ruban suit ; entre deux espaces sans électricité, il ne bouge pas.
    #[test]
    fn the_ribbon_follows_the_workspace_of_the_document() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        run_frame(&mut app, &ctx);
        let text = hydropneu_format::to_string(&examples::electrohydraulique1()).unwrap();
        app.open_picked(files::Picked {
            name: "presse.hpn".to_owned(),
            bytes: text.into_bytes(),
            path: None,
        });
        run_frame(&mut app, &ctx);
        assert_eq!(app.tab, RibbonTab::Electrical, "fichier électrique");
        app.active = 0;
        run_frame(&mut app, &ctx);
        assert_eq!(app.tab, RibbonTab::Schema, "retour au montage hydraulique");
        app.active = 1;
        run_frame(&mut app, &ctx);
        // Un onglet choisi à la main reste, et les mesures ne sont pas quittées.
        app.tab = RibbonTab::Schema;
        run_frame(&mut app, &ctx);
        assert_eq!(app.tab, RibbonTab::Schema);
        app.tab = RibbonTab::Measures;
        app.active = 0;
        run_frame(&mut app, &ctx);
        assert_eq!(app.tab, RibbonTab::Measures);
        app.active = 1;
        app.tab = RibbonTab::Electrical;
        run_frame(&mut app, &ctx);
        app.run(Action::NewDocument, &ctx);
        run_frame(&mut app, &ctx);
        assert_eq!(app.tab, RibbonTab::Electrical, "nouveau montage, même espace");
        app.active = 0;
        run_frame(&mut app, &ctx);
        app.tab = RibbonTab::Electrical;
        run_frame(&mut app, &ctx);
        app.docs.push(Document::new(examples::pneumatique1()));
        app.active = app.docs.len() - 1;
        run_frame(&mut app, &ctx);
        assert_eq!(app.tab, RibbonTab::Electrical, "hydraulique vers pneumatique");
    }

    /// Un nouveau montage hérite de l'espace du montage affiché.
    #[test]
    fn a_new_document_keeps_the_workspace() {
        let ctx = egui::Context::default();
        for w in Workspace::ALL {
            let mut app = HydroPneuApp::new();
            app.run(Action::SetWorkspace(w), &ctx);
            app.run(Action::NewDocument, &ctx);
            let doc = app.doc().unwrap();
            assert_eq!(doc.circuit.workspace, w);
            assert!(doc.circuit.components.is_empty() && !doc.dirty);
        }
        // Tous les montages fermés : l'espace par défaut.
        let mut app = HydroPneuApp::new();
        app.docs.clear();
        app.run(Action::NewDocument, &ctx);
        assert_eq!(app.doc().unwrap().circuit.workspace, Workspace::Hydraulic);
    }

    /// L'espace est enregistré avec le montage : le changer se voit et s'annule.
    #[test]
    fn changing_the_workspace_can_be_undone() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        app.run(Action::SetWorkspace(Workspace::Hydraulic), &ctx);
        assert!(!app.docs[0].dirty && !app.docs[0].can_undo(), "même espace");
        app.run(Action::SetWorkspace(Workspace::ElectroHydraulic), &ctx);
        assert!(app.docs[0].dirty);
        app.run(Action::Insert(ComponentKind::Valve43), &ctx);
        app.run(Action::Undo, &ctx);
        assert_eq!(app.docs[0].circuit.workspace, Workspace::ElectroHydraulic);
        app.run(Action::Undo, &ctx);
        assert_eq!(app.docs[0].circuit.workspace, Workspace::Hydraulic);
        app.docs.clear();
        app.run(Action::SetWorkspace(Workspace::Pneumatic), &ctx);
        assert!(app.status.contains("montage"), "{}", app.status);
    }

    /// Les propriétés nomment la commande à électroaimants et la bobine.
    #[test]
    fn solenoid_valves_are_described() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        app.run(Action::SetWorkspace(Workspace::ElectroPneumatic), &ctx);
        app.run(Action::Insert(ComponentKind::PneuValve52), &ctx);
        let texts = drawn_texts(&mut app, &ctx);
        let has = |s: &str| texts.iter().any(|(t, _)| t.starts_with(s));
        assert!(has("électroaimant, rappel par ressort"));
        assert!(has("Électroaimant : il suit la bobine"));
        assert!(!has("personnalisée"));
    }

    #[test]
    fn a_file_with_an_unknown_workspace_is_explained() {
        let mut app = HydroPneuApp::new();
        let text = hydropneu_format::to_string(&examples::pneumatique1()).unwrap();
        app.open_picked(files::Picked {
            name: "demain.hpn".to_owned(),
            bytes: text.replace("\"pneumatic\"", "\"servo\"").into_bytes(),
            path: None,
        });
        assert_eq!(app.docs.len(), 1);
        assert!(
            app.status.contains("demain.hpn") && app.status.contains("« servo » inconnu"),
            "{}",
            app.status
        );
    }

    /// Images des espaces électriques, menu ouvert (`HYDROPNEU_PLANCHE` : dossier).
    #[test]
    #[ignore = "outil manuel"]
    fn zz_planche_espaces() {
        let out = std::path::PathBuf::from(std::env::var("HYDROPNEU_PLANCHE").unwrap());
        for (example, name) in [
            (examples::Example::Electrohydraulique1, "electrohydraulique"),
            (examples::Example::Electropneumatique1, "electropneumatique"),
        ] {
            for (dark, theme) in [(false, "clair"), (true, "sombre")] {
                let ctx = egui::Context::default();
                let mut app = HydroPneuApp::new();
                if !dark {
                    app.run(Action::ToggleTheme, &ctx);
                }
                app.run(Action::OpenExample(example), &ctx);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0));
                let mut time = 0.0;
                let mut frame = |app: &mut HydroPneuApp, events: Vec<egui::Event>| {
                    time += 0.1;
                    let input = egui::RawInput {
                        screen_rect: Some(screen),
                        time: Some(time),
                        events,
                        ..Default::default()
                    };
                    ctx.run(input, |ctx| app.show(ctx)).shapes
                };
                for _ in 0..4 {
                    frame(&mut app, vec![]);
                }
                app.run(Action::Fit, &ctx);
                let shapes = frame(&mut app, vec![]);
                let at = shapes
                    .iter()
                    .find_map(|c| match &c.shape {
                        egui::Shape::Text(t) if t.galley.text().starts_with("Espace de travail ⏷") => {
                            Some(t.visual_bounding_rect().center())
                        }
                        _ => None,
                    })
                    .expect("menu des espaces");
                frame(&mut app, vec![egui::Event::PointerMoved(at), button(at, true)]);
                frame(&mut app, vec![button(at, false)]);
                for _ in 0..10 {
                    frame(&mut app, vec![]);
                }
                let shapes = frame(&mut app, vec![]);
                let svg = snapshot_svg::render(&shapes, screen, app.palette().app_bar);
                std::fs::write(out.join(format!("{name}-{theme}.svg")), svg).unwrap();
            }
        }
    }

    /// Replié, le ruban ne garde que ses onglets.
    #[test]
    fn ribbon_folds() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        drawn_texts(&mut app, &ctx);
        let open = ribbon_height(&ctx);
        app.run(Action::ToggleRibbon, &ctx);
        let texts = drawn_texts(&mut app, &ctx);
        assert!(ribbon_height(&ctx) < open - 80.0, "{} / {open}", ribbon_height(&ctx));
        assert!(texts.iter().any(|(t, _)| t == "Simulation"));
        assert!(!texts.iter().any(|(t, _)| t == "Pompe"));
        assert!(texts.iter().any(|(t, _)| t.starts_with("Hydraulique")));
        app.run(Action::ToggleRibbon, &ctx);
        assert!(drawn_texts(&mut app, &ctx).iter().any(|(t, _)| t == "Pompe"));
    }

    /// Boutons de zoom sur le schéma : agrandir, revenir à 100 %, tout voir.
    #[test]
    fn zoom_buttons_on_the_canvas() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        frame_with(&mut app, &ctx, vec![]);
        frame_with(&mut app, &ctx, vec![]);
        app.run(Action::Fit, &ctx);
        frame_with(&mut app, &ctx, vec![]);
        let zoom = |app: &HydroPneuApp| app.docs[app.active].view.zoom;
        let corner = app.docs[app.active].view.canvas_rect.right_bottom();
        // Milieu de chaque bouton, compté depuis le coin.
        let click = |app: &mut HydroPneuApp, dx: f32| {
            let p = corner - vec2(dx, 32.0);
            frame_with(app, &ctx, vec![egui::Event::PointerMoved(p)]);
            frame_with(app, &ctx, vec![button(p, true)]);
            frame_with(app, &ctx, vec![button(p, false)]);
            frame_with(app, &ctx, vec![]);
        };
        let fitted = zoom(&app);
        click(&mut app, 74.0);
        assert!((zoom(&app) / fitted - 1.25).abs() < 1e-3, "+ : {}", zoom(&app));
        click(&mut app, 164.0);
        assert!((zoom(&app) / fitted - 1.0).abs() < 1e-3, "− : {}", zoom(&app));
        click(&mut app, 119.0);
        assert!((zoom(&app) - 1.0).abs() < 1e-3, "100 % : {}", zoom(&app));
        click(&mut app, 42.0);
        assert!((zoom(&app) - fitted).abs() < 1e-3, "tout voir : {}", zoom(&app));
    }

    /// Un clic sur le titre de la légende la replie, un autre la déplie.
    #[test]
    fn the_pressure_legend_folds() {
        let ctx = egui::Context::default();
        let mut app = running_app(0.2);
        app.docs[0].run.as_mut().unwrap().running = false;
        let shown = |app: &mut HydroPneuApp| drawn_texts(app, &ctx).iter().any(|(t, _)| t == "Haute pression");
        assert!(shown(&mut app));
        for (height, visible) in [(122.0, false), (28.0, true)] {
            frame_with(&mut app, &ctx, vec![]);
            let corner = app.docs[app.active].view.canvas_rect.left_bottom();
            let p = corner + vec2(80.0, -14.0 - height + 13.0);
            frame_with(&mut app, &ctx, vec![egui::Event::PointerMoved(p)]);
            frame_with(&mut app, &ctx, vec![button(p, true)]);
            frame_with(&mut app, &ctx, vec![button(p, false)]);
            assert_eq!(shown(&mut app), visible);
        }
    }

    /// Images du ruban, pour la relecture (`HYDROPNEU_PLANCHE` : dossier).
    #[test]
    #[ignore = "outil manuel"]
    fn zz_planche_ruban() {
        let out = std::path::PathBuf::from(std::env::var("HYDROPNEU_PLANCHE").unwrap());
        let size = vec2(1440.0, 900.0);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        use examples::Example as E;
        for (name, tab, open, example, run) in [
            ("schema", RibbonTab::Schema, true, E::ALL[0], true),
            ("electricite", RibbonTab::Electrical, true, E::ALL[0], false),
            ("replie", RibbonTab::Schema, false, *E::ALL.last().unwrap(), false),
        ] {
            let ctx = egui::Context::default();
            let mut app = HydroPneuApp::new();
            app.run(Action::OpenExample(example), &ctx);
            (app.tab, app.ribbon_open) = (tab, open);
            if run {
                app.run(Action::SimStart, &ctx);
                app.tab = tab;
            }
            drawn_texts(&mut app, &ctx);
            for _ in 0..60 {
                run_frame(&mut app, &ctx);
            }
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let shapes = ctx.run(input, |ctx| app.show(ctx)).shapes;
            let svg = snapshot_svg::render(&shapes, screen, app.palette().app_bar);
            std::fs::write(out.join(format!("ruban-{name}.svg")), svg).unwrap();
        }
    }

    /// Une charge insérée va sur le vérin, suit sa tige, se règle en marche
    /// et s'enregistre avec le schéma.
    #[test]
    fn a_load_sits_on_the_rod() {
        let ctx = egui::Context::default();
        let mut app = HydroPneuApp::new();
        app.run(Action::OpenExample(examples::Example::ALL[0]), &ctx);
        run_frame(&mut app, &ctx);
        app.run(Action::Insert(ComponentKind::Load), &ctx);
        let load = app.doc().unwrap().selection.unwrap();
        let on = |app: &mut HydroPneuApp| match app.doc().unwrap().circuit.component(load).unwrap().params {
            hydropneu_core::Params::Load { cylinder, .. } => cylinder,
            _ => None,
        };
        let cylinder = on(&mut app).expect("sur le vérin du montage 1");
        // Tenue par la tige : la tourner seule n'a pas de sens.
        let before = app.doc().unwrap().circuit.clone();
        app.run(Action::Rotate, &ctx);
        app.run(Action::Mirror, &ctx);
        assert_eq!(app.doc().unwrap().circuit, before);
        app.run(Action::SimStart, &ctx);
        for _ in 0..3 {
            run_frame(&mut app, &ctx);
        }
        let texts = drawn_texts(&mut app, &ctx);
        assert!(texts.iter().any(|(t, _)| t == "200 N"), "{texts:?}");
        app.run(Action::SimStop, &ctx);
        let text = hydropneu_format::to_string(&app.doc().unwrap().circuit).unwrap();
        let back = hydropneu_format::from_str(&text).unwrap();
        assert_eq!(&back, &app.doc().unwrap().circuit);
        // Vérin supprimé : la charge reste, libre.
        app.doc().unwrap().selection = Some(cylinder);
        app.run(Action::Delete, &ctx);
        run_frame(&mut app, &ctx);
        assert_eq!(on(&mut app), None);
    }

    /// Images du bloc « Charge » (`HYDROPNEU_PLANCHE` : dossier).
    #[test]
    #[ignore = "outil manuel"]
    fn zz_planche_ruban_charge() {
        let out = std::path::PathBuf::from(std::env::var("HYDROPNEU_PLANCHE").unwrap());
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1440.0, 900.0));
        for (k, law) in hydropneu_core::LoadLaw::defaults().into_iter().enumerate() {
            let ctx = egui::Context::default();
            let mut app = HydroPneuApp::new();
            app.run(Action::OpenExample(examples::Example::ALL[0]), &ctx);
            run_frame(&mut app, &ctx);
            app.run(Action::Insert(ComponentKind::Load), &ctx);
            let doc = app.doc().unwrap();
            let id = doc.selection.unwrap();
            if let Some(hydropneu_core::Params::Load { law: l, .. }) =
                doc.circuit.component_mut(id).map(|c| &mut c.params)
            {
                *l = law;
            }
            for c in &mut doc.circuit.components {
                if let hydropneu_core::Params::Valve43 { position, .. } = &mut c.params {
                    *position = hydropneu_core::ValvePosition::Left;
                }
            }
            app.run(Action::SimStart, &ctx);
            app.tab = RibbonTab::Schema;
            for _ in 0..90 {
                run_frame(&mut app, &ctx);
            }
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let shapes = ctx.run(input, |ctx| app.show(ctx)).shapes;
            let svg = snapshot_svg::render(&shapes, screen, app.palette().app_bar);
            std::fs::write(out.join(format!("charge-{k}.svg")), svg).unwrap();
        }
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

/// Conversion des formes d'une image egui en SVG (contrôle visuel en test).
#[cfg(test)]
mod snapshot_svg {
    use egui::epaint::{ClippedShape, ColorMode, Shape};
    use egui::{Color32, Rect};
    use std::fmt::Write;

    fn color(c: Color32) -> String {
        if c.a() == 0 {
            return "none".to_owned();
        }
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        format!("rgba({r},{g},{b},{:.3})", f32::from(a) / 255.0)
    }

    fn esc(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }

    fn shape(out: &mut String, s: &Shape) {
        match s {
            Shape::Vec(v) => v.iter().for_each(|s| shape(out, s)),
            Shape::LineSegment { points, stroke } => {
                let _ = write!(
                    out,
                    r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="{}"/>"#,
                    points[0].x,
                    points[0].y,
                    points[1].x,
                    points[1].y,
                    color(stroke.color),
                    stroke.width
                );
            }
            Shape::Path(p) => {
                let pts: Vec<String> = p.points.iter().map(|q| format!("{},{}", q.x, q.y)).collect();
                let stroke = match p.stroke.color {
                    ColorMode::Solid(c) => color(c),
                    ColorMode::UV(_) => "none".to_owned(),
                };
                let tag = if p.closed { "polygon" } else { "polyline" };
                let _ = write!(
                    out,
                    r#"<{tag} points="{}" fill="{}" stroke="{stroke}" stroke-width="{}" stroke-linejoin="round"/>"#,
                    pts.join(" "),
                    if p.closed { color(p.fill) } else { "none".to_owned() },
                    p.stroke.width
                );
            }
            Shape::Rect(r) => {
                let _ = write!(
                    out,
                    r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{}" stroke="{}" stroke-width="{}"/>"#,
                    r.rect.left(),
                    r.rect.top(),
                    r.rect.width(),
                    r.rect.height(),
                    r.corner_radius.nw,
                    color(r.fill),
                    color(r.stroke.color),
                    r.stroke.width
                );
            }
            Shape::Circle(c) => {
                let _ = write!(
                    out,
                    r#"<circle cx="{}" cy="{}" r="{}" fill="{}" stroke="{}" stroke-width="{}"/>"#,
                    c.center.x,
                    c.center.y,
                    c.radius,
                    color(c.fill),
                    color(c.stroke.color),
                    c.stroke.width
                );
            }
            Shape::Text(t) => {
                for row in &t.galley.rows {
                    let Some(first) = row.row.glyphs.first() else { continue };
                    let Some(format) = t.galley.job.sections.first().map(|s| &s.format) else {
                        continue;
                    };
                    let c = t
                        .override_text_color
                        .unwrap_or(if format.color == Color32::PLACEHOLDER {
                            t.fallback_color
                        } else {
                            format.color
                        });
                    let text: String = row.row.text();
                    let _ = write!(
                        out,
                        r#"<text x="{}" y="{}" font-size="{}" fill="{}" font-family="IBM Plex Sans, sans-serif" xml:space="preserve">{}</text>"#,
                        t.pos.x + row.pos.x + first.pos.x,
                        t.pos.y + row.pos.y + first.pos.y,
                        format.font_id.size,
                        color(c),
                        esc(&text)
                    );
                }
            }
            _ => {}
        }
    }

    pub fn render(shapes: &[ClippedShape], screen: Rect, background: Color32) -> String {
        let mut out = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="{}"/>"#,
            color(background),
            w = screen.width(),
            h = screen.height()
        );
        for (i, c) in shapes.iter().enumerate() {
            let r = c.clip_rect.intersect(screen);
            if r.width() <= 0.0 || r.height() <= 0.0 {
                continue;
            }
            let _ = write!(
                out,
                r#"<clipPath id="c{i}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath><g clip-path="url(#c{i})">"#,
                r.left(),
                r.top(),
                r.width(),
                r.height()
            );
            shape(&mut out, &c.shape);
            out.push_str("</g>");
        }
        out.push_str("</svg>");
        out
    }
}

#[cfg(test)]
mod glyph_tests {
    /// Tous les symboles de l'interface doivent exister dans les polices
    /// installées (sinon egui affiche un carré vide).
    #[test]
    fn every_ui_glyph_exists() {
        let used = "⏷◎⊞↔⇄◔⚙⟲⟳🗑▶⏸⏭⏹✔📈⛶−+×⚠🌗🔍→•·²³µΔ—↓±–📄";
        let ctx = egui::Context::default();
        hydropneu_ui::fonts::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let font = egui::FontId::proportional(14.0);
        let missing: String = ctx.fonts_mut(|f| used.chars().filter(|c| !f.has_glyph(&font, *c)).collect());
        assert!(missing.is_empty(), "symboles absents des polices : {missing}");
    }
}
