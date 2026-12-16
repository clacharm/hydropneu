//! Application HYDROPNEU : fenêtre au style SolidCraft (onglets de documents,
//! ruban, navigateur, zone de schéma), sur bureau et sur le web.
//!
//! Pour ELEXIA, le lanceur crée un [`HydroPneuApp`] et appelle
//! [`HydroPneuApp::show`] à chaque image quand le module est affiché ; l'exécutable
//! autonome (`src/main.rs`) fait de même par `eframe::App`.

mod canvas;
mod document;
mod navigator;
mod ribbon;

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
    CopyHpn,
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
                    let selection = self.docs.get(self.active).is_some_and(|d| d.selection.is_some());
                    if let Some(a) = ribbon::show(ui, &pal, &mut self.tab, &mut self.query, selection) {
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
                    simulation_overlay(ui, &pal);
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new("Aucun montage ouvert : Fichier → Nouveau montage").color(pal.text_dim));
                    });
                }
            });

        for a in actions {
            self.run(a, ctx);
        }
    }

    fn keyboard(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if ctx.wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
            let cmd = i.modifiers.command;
            if cmd && i.key_pressed(Key::Z) {
                actions.push(if i.modifiers.shift { Action::Redo } else { Action::Undo });
            } else if cmd && i.key_pressed(Key::Y) {
                actions.push(Action::Redo);
            } else if i.key_pressed(Key::R) {
                actions.push(Action::Rotate);
            } else if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                actions.push(Action::Delete);
            } else if i.key_pressed(Key::F) && !cmd {
                actions.push(Action::Fit);
            } else if cmd && i.key_pressed(Key::N) {
                actions.push(Action::NewDocument);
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
            Action::Delete => {
                if let Some(id) = doc.selection.take() {
                    doc.checkpoint();
                    if let Some(c) = doc.circuit.remove(id) {
                        self.status = format!("{} supprimé (Ctrl Z pour annuler).", c.tag);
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
            Action::ToggleTheme | Action::NewDocument | Action::OpenExample => {}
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
                if ui.button("Ouvrir l'exemple : montage 1").clicked() {
                    actions.push(Action::OpenExample);
                    ui.close();
                }
                ui.separator();
                if ui.button("Copier le montage (.hpn)").clicked() {
                    actions.push(Action::CopyHpn);
                    ui.close();
                }
                ui.add_enabled(false, egui::Button::new("Ouvrir…"))
                    .on_disabled_hover_text("Ouverture des fichiers .hpn et .h+p : prochaine étape");
                ui.add_enabled(false, egui::Button::new("Enregistrer"))
                    .on_disabled_hover_text("Enregistrement .hpn : prochaine étape");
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
        ui.set_width(132.0);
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

/// Commandes de simulation flottantes, en haut à droite du schéma.
fn simulation_overlay(ui: &mut Ui, pal: &Palette) {
    let canvas = ui.min_rect();
    let size = vec2(250.0, 40.0);
    let rect = egui::Rect::from_min_size(canvas.right_top() + vec2(-size.x - 14.0, 14.0), size);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        Frame::new()
            .fill(pal.panel)
            .stroke(egui::Stroke::new(1.0_f32, pal.border))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    const SOON: &str = "Le moteur de calcul arrive à l'étape 3";
                    for glyph in ["▶", "⏸", "⏭", "⏹"] {
                        bar_button(ui, pal, glyph, SOON, false);
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new("t = 0,000 s").monospace().color(pal.text_dim));
                });
            });
    });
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
        let used = "⏷◎⊞↔⇄◔⚙⟲⟳🗑▶⏸⏭⏹✔📈⛶−+×⚠🌗🔍→•·²³µ";
        let ctx = egui::Context::default();
        hydropneu_ui::fonts::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let font = egui::FontId::proportional(14.0);
        let missing: String = ctx.fonts_mut(|f| used.chars().filter(|c| !f.has_glyph(&font, *c)).collect());
        assert!(missing.is_empty(), "symboles absents des polices : {missing}");
    }
}
