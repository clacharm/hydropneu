//! Ruban : onglets, groupes de commandes, recherche de commandes.

use egui::{vec2, Align, Align2, FontId, Id, Key, Layout, Painter, Rect, RichText, Stroke, Ui};
use hydropneu_core::{ComponentKind, Family, WorkFluid, Workspace};
use hydropneu_ui::widgets::{card, group_label, ribbon_button, ribbon_tab, vertical_rule};
use hydropneu_ui::Palette;

use crate::canvas::{paint_params_icon, paint_symbol_icon};
use crate::simulation::{self, Status};
use crate::Action;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RibbonTab {
    #[default]
    Schema,
    Electrical,
    Simulation,
    Measures,
    View,
}

impl RibbonTab {
    const ALL: [RibbonTab; 5] = [
        RibbonTab::Schema,
        RibbonTab::Electrical,
        RibbonTab::Simulation,
        RibbonTab::Measures,
        RibbonTab::View,
    ];

    fn label(self) -> &'static str {
        match self {
            RibbonTab::Schema => "Schéma",
            RibbonTab::Electrical => "Électricité",
            RibbonTab::Simulation => "Simulation",
            RibbonTab::Measures => "Mesures",
            RibbonTab::View => "Vue",
        }
    }
}

/// État de l'onglet Schéma.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SchemaState {
    /// Catalogue proposé.
    pub workspace: Workspace,
    /// Un composant ou une conduite est sélectionné.
    pub selection: bool,
    /// Largeur du ruban.
    pub width: f32,
}

/// Largeur de ruban à partir de laquelle l'onglet Schéma d'un espace
/// électrique montre aussi le groupe Électricité sans défiler.
pub const ELECTRICAL_IN_SCHEMA: f32 = 1900.0;

/// L'onglet Schéma montre-t-il aussi la commande électrique ?
fn schema_shows_electrical(workspace: Workspace, width: f32) -> bool {
    workspace.is_electrical() && width >= ELECTRICAL_IN_SCHEMA
}

/// Onglet à ouvrir en entrant dans un espace de travail, selon la largeur du
/// ruban : une commande électrique est toujours sous la main.
pub fn home_tab(workspace: Workspace, width: f32) -> RibbonTab {
    if workspace.is_electrical() && !schema_shows_electrical(workspace, width) {
        RibbonTab::Electrical
    } else {
        RibbonTab::Schema
    }
}

/// État de l'onglet Mesures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeasuresState {
    pub workspace: Workspace,
    pub curves_open: bool,
    /// Des mesures sont enregistrées (simulation en cours ou dernière arrêtée).
    pub recorded: bool,
}

/// Toutes les commandes, pour la recherche.
pub fn commands() -> Vec<(String, Action)> {
    let mut list: Vec<(String, Action)> = ComponentKind::ALL
        .iter()
        .map(|k| (format!("Insérer : {}", k.label()), Action::Insert(*k)))
        .collect();
    list.extend(Workspace::ALL.map(|w| (format!("Espace de travail : {}", w.label()), Action::SetWorkspace(w))));
    list.extend(
        hydropneu_core::examples::Example::ALL
            .map(|e| (format!("Ouvrir l'exemple : {}", e.label()), Action::OpenExample(e))),
    );
    list.extend(
        [
            ("Rotation du composant (R)", Action::Rotate),
            ("Retourner le composant (M)", Action::Mirror),
            ("Supprimer le composant (Suppr)", Action::Delete),
            ("Annuler (Ctrl Z)", Action::Undo),
            ("Rétablir (Ctrl Y)", Action::Redo),
            ("Ajuster la vue (F)", Action::Fit),
            ("Zoom avant", Action::ZoomIn),
            ("Zoom arrière", Action::ZoomOut),
            ("Thème clair / sombre", Action::ToggleTheme),
            ("Replier ou déplier le ruban", Action::ToggleRibbon),
            ("Vérifier le schéma", Action::Check),
            ("Nouveau montage", Action::NewDocument),
            ("Ouvrir un montage (.hpn, .h+p)", Action::Open),
            ("Enregistrer (Ctrl S)", Action::Save),
            ("Enregistrer sous…", Action::SaveAs),
            ("Exporter le schéma en SVG", Action::ExportSvg),
            ("Copier le montage (.hpn)", Action::CopyHpn),
            ("Démarrer la simulation (Espace)", Action::SimStart),
            ("Pause de la simulation (Espace)", Action::SimPause),
            ("Simulation pas à pas", Action::SimStep),
            ("Arrêter la simulation", Action::SimStop),
            (
                "Paramètres du calcul (fluide, clapets, frottements)",
                Action::CalcSettings,
            ),
            ("Courbes des mesures (tracé temporel)", Action::ToggleCurves),
            ("Courbes en plein écran", Action::ToggleCurvesFull),
            ("Exporter les mesures en CSV", Action::ExportCsv),
            (
                "Compte rendu PDF (schéma, réglages, valeurs, courbes)",
                Action::ExportPdf,
            ),
        ]
        .map(|(l, a)| (l.to_owned(), a)),
    );
    list
}

fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' => 'a',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'û' | 'ù' => 'u',
            'ç' => 'c',
            other => other,
        })
        // « électro-hydraulique » trouve « Électrohydraulique ».
        .filter(|c| *c != '-')
        .collect()
}

/// Commandes dont le libellé contient tous les mots tapés (sans accents, casse
/// ni traits d'union).
pub fn search(query: &str) -> Vec<(String, Action)> {
    let words: Vec<String> = fold(query).split_whitespace().map(str::to_owned).collect();
    if words.is_empty() {
        return Vec::new();
    }
    commands()
        .into_iter()
        .filter(|(label, _)| {
            let l = fold(label);
            words.iter().all(|w| l.contains(w.as_str()))
        })
        .collect()
}

fn glyph_icon(glyph: &'static str, color: egui::Color32) -> impl FnOnce(&Painter, Rect) {
    move |p, r| {
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(24.0),
            color,
        );
    }
}

/// Un groupe du ruban : boutons sur une ligne, libellé centré dessous.
fn group(ui: &mut Ui, pal: &Palette, label: &str, add: impl FnOnce(&mut Ui)) {
    group_with_menu(ui, pal, label, add, None::<fn(&mut Ui)>);
}

/// Groupe du ruban. Avec `menu`, le libellé porte une flèche et ouvre un
/// menu (variantes moins courantes de la famille).
fn group_with_menu(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    add: impl FnOnce(&mut Ui),
    menu: Option<impl FnOnce(&mut Ui)>,
) {
    ui.vertical(|ui| {
        let row = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            add(ui);
        });
        // Au moins la largeur du libellé : un groupe sans bouton l'écrirait une
        // lettre par ligne, et étirerait tout le ruban.
        let text = if menu.is_some() {
            format!("{label} ⏷")
        } else {
            label.to_owned()
        };
        let text = ui
            .painter()
            .layout_no_wrap(text, FontId::proportional(12.5), pal.text_dim);
        let w = row.response.rect.width().max(text.size().x + 12.0);
        ui.allocate_ui_with_layout(vec2(w, 18.0), Layout::top_down(Align::Center), |ui| match menu {
            Some(menu) => {
                let text = RichText::new(format!("{label} ⏷")).size(12.5).color(pal.text_dim);
                let button = egui::Button::new(text).frame(false).min_size(vec2(0.0, 16.0));
                let (resp, _) = egui::containers::menu::MenuButton::from_button(button).ui(ui, menu);
                resp.on_hover_text("Autres composants de la famille");
            }
            None => group_label(ui, pal, label),
        });
    });
    vertical_rule(ui, pal, 92.0);
}

/// Composants en bouton dans le ruban ; les autres sont dans le menu de leur
/// groupe (le ruban garde la largeur d'un écran portable).
// Le raccord en T n'y est pas : il se pose en piquant une conduite.
const IN_RIBBON: [ComponentKind; 22] = [
    ComponentKind::ElectricMotor,
    ComponentKind::FixedPump,
    ComponentKind::Valve43,
    ComponentKind::CheckValve,
    ComponentKind::ReliefValve,
    ComponentKind::FlowRestrictor,
    ComponentKind::DoubleActingCylinder,
    ComponentKind::Load,
    ComponentKind::Tank,
    ComponentKind::Filter,
    ComponentKind::PressureGauge,
    ComponentKind::FlowMeter,
    ComponentKind::AirSource,
    ComponentKind::PneuValve32,
    ComponentKind::PneuValve52,
    ComponentKind::PneuFlowRestrictor,
    ComponentKind::ShuttleValve,
    ComponentKind::TwoPressureValve,
    ComponentKind::PneuDoubleActingCylinder,
    ComponentKind::PneuSingleActingCylinder,
    ComponentKind::AirServiceUnit,
    ComponentKind::Silencer,
];

/// Partie puissance que commandent les bobines, à côté d'elles dans l'onglet
/// Électricité des espaces électriques (les autres variantes en menu).
const WITH_ELECTRICAL: [ComponentKind; 4] = [
    ComponentKind::Valve43,
    ComponentKind::DoubleActingCylinder,
    ComponentKind::PneuValve52,
    ComponentKind::PneuDoubleActingCylinder,
];

/// Icône d'un espace de travail : la source de son fluide, avec un éclair si
/// la commande est électrique.
pub fn workspace_icon(painter: &Painter, rect: Rect, workspace: Workspace, pal: &Palette) {
    let source = match workspace.fluid() {
        WorkFluid::Oil => ComponentKind::FixedPump,
        WorkFluid::Air => ComponentKind::AirSource,
    };
    if !workspace.is_electrical() {
        paint_symbol_icon(painter, rect, source, pal);
        return;
    }
    let (fluid, bolt) = rect.split_left_right_at_fraction(0.64);
    paint_symbol_icon(painter, fluid, source, pal);
    let h = rect.height() * 0.72;
    let at = |x: f32, y: f32| bolt.center() + vec2(x, y) * h;
    // Deux triangles : un polygone creux ne se remplit pas d'un bloc.
    for t in [
        [at(0.12, -0.5), at(-0.2, 0.08), at(0.06, 0.08)],
        [at(-0.12, 0.5), at(0.2, -0.08), at(-0.06, -0.08)],
    ] {
        painter.add(egui::Shape::convex_polygon(t.to_vec(), pal.wire, Stroke::NONE));
    }
}

/// Ligne de menu : icône du symbole et nom complet.
fn component_menu_item(ui: &mut Ui, pal: &Palette, kind: ComponentKind, workspace: Workspace) -> egui::Response {
    let width = ui.available_width().max(260.0);
    menu_item(ui, pal, kind.label(), width, false, |painter, rect| {
        paint_params_icon(painter, rect, &kind.default_params().placed_in(workspace), pal);
    })
}

/// Ligne de menu d'un espace de travail ; celui du montage est marqué.
pub fn workspace_menu_item(ui: &mut Ui, pal: &Palette, workspace: Workspace, current: bool) -> egui::Response {
    menu_item(ui, pal, workspace.label(), 200.0, current, |painter, rect| {
        workspace_icon(painter, rect, workspace, pal);
    })
}

fn menu_item(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    width: f32,
    current: bool,
    icon: impl FnOnce(&Painter, Rect),
) -> egui::Response {
    let height = 30.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() || current {
            let fill = if resp.hovered() { pal.hover } else { pal.accent_soft };
            ui.painter().rect_filled(rect, egui::CornerRadius::same(5), fill);
        }
        let place = egui::Rect::from_min_size(rect.min + vec2(6.0, 4.0), vec2(40.0, height - 8.0));
        icon(ui.painter(), place);
        ui.painter().text(
            egui::pos2(place.right() + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.5),
            if current { pal.accent } else { pal.text },
        );
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, current, label));
    resp
}

/// Familles de composants, puis « Disposer ». Les composants électriques ont
/// leur onglet (`electrical`), avec un bouton chacun ; dans un espace de
/// travail électrique, les distributeurs et les actionneurs les y suivent, et
/// ils rejoignent l'onglet Schéma si la fenêtre est assez large.
fn schema_tab(ui: &mut Ui, pal: &Palette, schema: SchemaState, electrical: bool, action: &mut Option<Action>) {
    let SchemaState {
        workspace,
        selection,
        width,
    } = schema;
    let families: Vec<Family> = if electrical && workspace.is_electrical() {
        vec![Family::Electrical, Family::Distribution, Family::Actuators]
    } else {
        let both = !electrical && schema_shows_electrical(workspace, width);
        let keep = |f: &Family| both || (*f == Family::Electrical) == electrical;
        Family::ALL.into_iter().filter(keep).collect()
    };
    let in_ribbon: &[ComponentKind] = if electrical { &WITH_ELECTRICAL } else { &IN_RIBBON };
    let shown = |k: ComponentKind| match k.family() {
        // Le relais temporisé est dans le menu du groupe.
        Family::Electrical => k != ComponentKind::TimerCoil,
        _ => in_ribbon.contains(&k),
    };
    for family in families {
        let kinds: Vec<ComponentKind> = ComponentKind::ALL
            .into_iter()
            // Le raccord en T se pose en piquant une conduite.
            .filter(|k| k.family() == family && k.in_workspace(workspace) && *k != ComponentKind::Tee)
            .collect();
        if kinds.is_empty() {
            continue;
        }
        let mut chosen = None;
        let buttons = |ui: &mut Ui| {
            for kind in kinds.iter().filter(|k| shown(**k)) {
                let p = *pal;
                let resp = ribbon_button(ui, pal, kind.short_label(), true, |painter, rect| {
                    paint_params_icon(painter, rect, &kind.default_params().placed_in(workspace), &p);
                });
                if resp.on_hover_text(format!("Insérer : {}", kind.label())).clicked() {
                    *action = Some(Action::Insert(*kind));
                }
            }
        };
        let menu = kinds.iter().any(|k| !shown(*k)).then_some(|ui: &mut Ui| {
            for kind in &kinds {
                if component_menu_item(ui, pal, *kind, workspace).clicked() {
                    chosen = Some(*kind);
                    ui.close();
                }
            }
        });
        group_with_menu(ui, pal, family.label(), buttons, menu);
        if let Some(kind) = chosen {
            *action = Some(Action::Insert(kind));
        }
    }
    group(ui, pal, "Disposer", |ui| {
        if ribbon_button(ui, pal, "Rotation", selection, glyph_icon("⟳", pal.text))
            .on_hover_text("Tourner d'un quart de tour (R)")
            .clicked()
        {
            *action = Some(Action::Rotate);
        }
        if ribbon_button(ui, pal, "Retourner", selection, glyph_icon("⇄", pal.text))
            .on_hover_text("Retourner gauche-droite (M)")
            .clicked()
        {
            *action = Some(Action::Mirror);
        }
        if ribbon_button(ui, pal, "Supprimer", selection, glyph_icon("🗑", pal.text))
            .on_hover_text("Supprimer le composant ou la conduite sélectionnés (Suppr)")
            .clicked()
        {
            *action = Some(Action::Delete);
        }
    });
}

fn simulation_tab(ui: &mut Ui, pal: &Palette, sim: Status, action: &mut Option<Action>) {
    group(ui, pal, "Exécuter", |ui| {
        let buttons = [
            (
                "Démarrer",
                "▶",
                !sim.running,
                Action::SimStart,
                "Lancer ou reprendre la simulation (Espace)",
            ),
            ("Pause", "⏸", sim.running, Action::SimPause, "Figer le temps (Espace)"),
            ("Pas à pas", "⏭", !sim.running, Action::SimStep, "Avancer de 0,1 s"),
            (
                "Arrêt",
                "⏹",
                sim.started,
                Action::SimStop,
                "Remettre le circuit au repos",
            ),
        ];
        for (label, glyph, enabled, a, tip) in buttons {
            let color = if enabled { pal.text } else { pal.text_dim };
            if ribbon_button(ui, pal, label, enabled, glyph_icon(glyph, color))
                .on_hover_text(tip)
                .clicked()
            {
                *action = Some(a);
            }
        }
    });
    group(ui, pal, "Temps", |ui| {
        ui.vertical(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new(simulation::format_time(sim.time)).monospace().size(15.0));
            ui.add_space(4.0);
            egui::ComboBox::from_id_salt("hp_vitesse")
                .selected_text(simulation::speed_label(sim.speed))
                .width(90.0)
                .show_ui(ui, |ui| {
                    for (i, s) in simulation::SPEEDS.iter().enumerate() {
                        if ui
                            .selectable_label(*s == sim.speed, simulation::speed_label(*s))
                            .clicked()
                        {
                            *action = Some(Action::SimSpeed(i));
                        }
                    }
                })
                .response
                .on_hover_text("Vitesse du temps simulé par rapport au temps réel");
        });
    });
    group(ui, pal, "Contrôle", |ui| {
        if ribbon_button(ui, pal, "Paramètres\ndu calcul", true, glyph_icon("⚙", pal.text))
            .on_hover_text("Fluide, sections internes des clapets, frottements, pas de calcul…")
            .clicked()
        {
            *action = Some(Action::CalcSettings);
        }
        if ribbon_button(ui, pal, "Vérifier\nle schéma", true, glyph_icon("✔", pal.ok))
            .on_hover_text("Orifices libres, réservoir manquant…")
            .clicked()
        {
            *action = Some(Action::Check);
        }
    });
}

fn measures_tab(ui: &mut Ui, pal: &Palette, state: MeasuresState, action: &mut Option<Action>) {
    group(ui, pal, "Instruments", |ui| {
        for (kind, tip) in [
            (
                ComponentKind::PressureGauge,
                "Insérer un manomètre, puis le piquer sur une conduite : sa pression est enregistrée",
            ),
            (
                ComponentKind::FlowMeter,
                "Insérer un débitmètre, à placer en ligne sur une conduite : son débit est enregistré",
            ),
            (
                ComponentKind::Wattmeter,
                "Insérer un wattmètre, à placer en ligne : puissance hydraulique p · Q qui le traverse",
            ),
            (
                ComponentKind::Tachometer,
                "Insérer un tachymètre : il mesure l'arbre choisi dans ses propriétés (pompe, moteur)",
            ),
        ]
        .into_iter()
        .filter(|(k, _)| k.in_workspace(state.workspace))
        {
            let resp = ribbon_button(ui, pal, kind.short_label(), true, |painter, rect| {
                paint_symbol_icon(painter, rect, kind, pal);
            });
            if resp.on_hover_text(tip).clicked() {
                *action = Some(Action::Insert(kind));
            }
        }
    });
    group(ui, pal, "Courbes", |ui| {
        let (label, tip) = if state.curves_open {
            ("Masquer\nles courbes", "Fermer le panneau sous le schéma")
        } else {
            (
                "Tracé\ntemporel",
                "Courbes des manomètres, débitmètres et vérins sous le schéma",
            )
        };
        if ribbon_button(ui, pal, label, true, glyph_icon("📈", pal.accent))
            .on_hover_text(tip)
            .clicked()
        {
            *action = Some(Action::ToggleCurves);
        }
        if ribbon_button(ui, pal, "Plein\nécran", true, glyph_icon("⛶", pal.text))
            .on_hover_text("Courbes et calculs sur toute la fenêtre (Échap pour revenir)")
            .clicked()
        {
            *action = Some(Action::ToggleCurvesFull);
        }
        let color = if state.recorded { pal.text } else { pal.text_dim };
        if ribbon_button(ui, pal, "Exporter\nen CSV", state.recorded, glyph_icon("↓", color))
            .on_hover_text("Toutes les mesures enregistrées, pour un tableur (compte rendu)")
            .clicked()
        {
            *action = Some(Action::ExportCsv);
        }
        if ribbon_button(ui, pal, "Compte\nrendu PDF", true, glyph_icon("📄", pal.text))
            .on_hover_text("Schéma, réglages, valeurs mesurées, calculs et courbes, prêts à imprimer")
            .clicked()
        {
            *action = Some(Action::ExportPdf);
        }
    });
}

fn view_tab(ui: &mut Ui, pal: &Palette, action: &mut Option<Action>) {
    group(ui, pal, "Cadrage", |ui| {
        for (label, glyph, a) in [
            ("Ajuster", "⛶", Action::Fit),
            ("Zoom avant", "+", Action::ZoomIn),
            ("Zoom arrière", "−", Action::ZoomOut),
        ] {
            if ribbon_button(ui, pal, label, true, glyph_icon(glyph, pal.text)).clicked() {
                *action = Some(a);
            }
        }
    });
    group(ui, pal, "Apparence", |ui| {
        if ribbon_button(ui, pal, "Thème\nclair / sombre", true, glyph_icon("🌗", pal.text)).clicked() {
            *action = Some(Action::ToggleTheme);
        }
    });
}

/// Flèche au bout des onglets : replie ou déplie le ruban.
fn fold_button(ui: &mut Ui, pal: &Palette, open: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(rect, egui::CornerRadius::same(6), pal.hover);
        }
        let dy = if open { 3.0 } else { -3.0 };
        let c = rect.center();
        let line = vec![c + vec2(-6.0, dy), c + vec2(0.0, -dy), c + vec2(6.0, dy)];
        p.line(line, Stroke::new(2.0_f32, pal.text));
    }
    let tip = if open {
        "Replier le ruban : plus de place pour le schéma"
    } else {
        "Déplier le ruban"
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    resp.on_hover_text(tip)
}

/// Carte du ruban : onglets et recherche, puis groupes de l'onglet actif si
/// le ruban est déplié (`open`). Cliquer un onglet le déplie.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    pal: &Palette,
    tab: &mut RibbonTab,
    open: &mut bool,
    query: &mut String,
    schema: SchemaState,
    sim: Status,
    measures: MeasuresState,
) -> Option<Action> {
    let mut action = None;
    // La carte hérite de la disposition horizontale du parent : on empile ici.
    card(pal).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                for t in RibbonTab::ALL {
                    if ribbon_tab(ui, pal, t.label(), *tab == t).clicked() {
                        *tab = t;
                        *open = true;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if fold_button(ui, pal, *open).clicked() {
                        *open = !*open;
                    }
                    let edit = egui::TextEdit::singleline(query)
                        .hint_text("🔍  Rechercher des commandes")
                        .desired_width(260.0)
                        .margin(vec2(10.0, 6.0));
                    let resp = ui.add(edit);
                    let matches = search(query);
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        if let Some((_, a)) = matches.first() {
                            action = Some(*a);
                            query.clear();
                        }
                    }
                    if resp.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                        query.clear();
                    }
                    if !matches.is_empty() && (resp.has_focus() || resp.lost_focus()) {
                        egui::Area::new(Id::new("hp_recherche"))
                            .fixed_pos(resp.rect.left_bottom() + vec2(0.0, 6.0))
                            .order(egui::Order::Foreground)
                            .show(ui.ctx(), |ui| {
                                card(pal).stroke(Stroke::new(1.0_f32, pal.border)).show(ui, |ui| {
                                    ui.set_width(resp.rect.width() + 60.0);
                                    for (label, a) in matches.iter().take(8) {
                                        let b = egui::Button::new(RichText::new(label).color(pal.text))
                                            .frame(false)
                                            .min_size(vec2(ui.available_width(), 24.0));
                                        if ui.add(b).clicked() {
                                            action = Some(*a);
                                            query.clear();
                                        }
                                    }
                                });
                            });
                    }
                });
            });
            if !*open {
                return;
            }
            ui.add_space(6.0);
            // Fenêtre étroite (ou panneau d'ELEXIA) : les groupes défilent.
            egui::ScrollArea::horizontal()
                .id_salt("hp_ruban_groupes")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        match tab {
                            RibbonTab::Schema => schema_tab(ui, pal, schema, false, &mut action),
                            RibbonTab::Electrical => schema_tab(ui, pal, schema, true, &mut action),
                            RibbonTab::Simulation => simulation_tab(ui, pal, sim, &mut action),
                            RibbonTab::Measures => measures_tab(ui, pal, measures, &mut action),
                            RibbonTab::View => view_tab(ui, pal, &mut action),
                        }
                    });
                });
        })
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_ignores_accents_and_case() {
        let found = search("verin");
        assert!(found
            .iter()
            .any(|(_, a)| *a == Action::Insert(ComponentKind::DoubleActingCylinder)));
        assert!(search("THEME").iter().any(|(_, a)| *a == Action::ToggleTheme));
    }

    #[test]
    fn search_finds_every_workspace() {
        for (query, w) in [
            ("espace electrohydraulique", Workspace::ElectroHydraulic),
            ("espace électro-hydraulique", Workspace::ElectroHydraulic),
            ("espace électropneumatique", Workspace::ElectroPneumatic),
            ("espace electro pneumatique", Workspace::ElectroPneumatic),
        ] {
            let found: Vec<Action> = search(query).into_iter().map(|(_, a)| a).collect();
            assert_eq!(found, [Action::SetWorkspace(w)], "{query}");
        }
    }

    #[test]
    fn search_needs_every_word() {
        // Pompe à cylindrée fixe et pompe à cylindrée variable.
        assert_eq!(search("insérer pompe").len(), 2);
        assert_eq!(search("insérer pompe variable").len(), 1);
        assert!(search("pompe zzz").is_empty());
        assert!(search("   ").is_empty());
    }
}
