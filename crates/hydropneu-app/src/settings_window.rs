//! Fenêtre « Paramètres du calcul » : grandeurs du moteur qui ne se règlent
//! pas sur les composants. Elles sont enregistrées avec le montage.

use egui::{vec2, RichText};
use hydropneu_core::Settings;
use hydropneu_ui::Palette;

use crate::document::Document;
use crate::simulation::fr;

/// Dessine la fenêtre si `open` ; la ferme quand l'utilisateur la ferme.
pub fn show(ctx: &egui::Context, pal: &Palette, doc: &mut Document, open: &mut bool) {
    if !*open {
        return;
    }
    let defaults = Settings::default();
    let workspace = doc.circuit.workspace;
    let mut default_values: Vec<f64> = Vec::new();
    {
        let mut d = defaults.clone();
        for g in d.groups_mut(workspace) {
            default_values.extend(g.fields.into_iter().map(|f| *f.value));
        }
    }
    let before = doc.circuit.clone();
    let (mut started, mut changed, mut reset) = (false, false, false);
    egui::Window::new("Paramètres du calcul")
        .id(egui::Id::new("hp_parametres_calcul"))
        .open(open)
        .collapsible(false)
        .resizable(true)
        .default_width(430.0)
        .default_height(520.0)
        .anchor(egui::Align2::RIGHT_TOP, vec2(-16.0, 150.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(
                    "Grandeurs du moteur de calcul communes à tout le montage. \
                     Enregistrées avec le montage (.hpn) ; une valeur modifiée est en couleur.",
                )
                .color(pal.text_dim),
            );
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("hp_parametres_defil")
                .auto_shrink([false, true])
                .max_height(ui.available_height() - 40.0)
                .show(ui, |ui| {
                    let mut k = 0;
                    for group in doc.circuit.settings.groups_mut(workspace) {
                        ui.add_space(6.0);
                        ui.label(RichText::new(group.title).size(12.5).strong().color(pal.text_dim));
                        egui::Grid::new(("hp_parametres", group.title))
                            .num_columns(2)
                            .spacing([12.0, 5.0])
                            .show(ui, |ui| {
                                for f in group.fields {
                                    let default = default_values.get(k).copied().unwrap_or(*f.value);
                                    k += 1;
                                    let modified = (*f.value - default).abs() > 1e-12 * default.abs().max(1.0);
                                    let label = RichText::new(f.label);
                                    ui.label(if modified { label.color(pal.accent) } else { label });
                                    let suffix = if f.unit.is_empty() {
                                        String::new()
                                    } else {
                                        format!(" {}", f.unit)
                                    };
                                    let r = ui
                                        .add(
                                            egui::DragValue::new(f.value)
                                                .range(f.min..=f.max)
                                                .speed((f.max - f.min) / 2000.0)
                                                .suffix(suffix.clone()),
                                        )
                                        .on_hover_text(format!(
                                            "Défaut : {}{suffix}",
                                            fr(default, if default.fract() == 0.0 { 0 } else { 2 })
                                        ));
                                    started |= r.drag_started() || r.gained_focus();
                                    changed |= r.changed();
                                    ui.end_row();
                                }
                            });
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                let custom = !doc.circuit.settings.is_default();
                if ui
                    .add_enabled(custom, egui::Button::new("Valeurs par défaut"))
                    .on_hover_text("Revenir aux valeurs d'origine (Ctrl Z pour annuler)")
                    .clicked()
                {
                    reset = true;
                }
            });
        });
    if reset {
        doc.circuit.settings = defaults;
    }
    // Comme le panneau Propriétés : point d'annulation au début de la saisie.
    if started || reset {
        doc.checkpoint_from(before);
    }
    if changed || reset {
        doc.dirty = true;
    }
}
