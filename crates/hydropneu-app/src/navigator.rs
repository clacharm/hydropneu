//! Navigateur (arbre du document) et panneau de propriétés.

use egui::{CollapsingHeader, RichText, Ui};
use hydropneu_core::{calc, Circuit, ComponentId, ComponentKind, Params, PortRef, ValvePosition};
use hydropneu_ui::widgets::{card, card_header};
use hydropneu_ui::Palette;

use crate::document::Document;
use crate::Action;

/// Nombre à la française (virgule décimale).
pub fn fr(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}").replace('.', ",")
}

fn dim(pal: &Palette, text: impl Into<String>) -> RichText {
    RichText::new(text.into()).color(pal.text_dim)
}

pub fn show_tree(ui: &mut Ui, pal: &Palette, doc: &mut Document) {
    card(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        card_header(ui, pal, "Navigateur");
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("hp_arbre")
            .max_height(ui.available_height() * 0.55)
            .auto_shrink([false, true])
            .show(ui, |ui| tree(ui, pal, doc));
    });
}

fn tree(ui: &mut Ui, pal: &Palette, doc: &mut Document) {
    ui.label(RichText::new(format!("◎  {}", doc.circuit.name)).strong());
    CollapsingHeader::new("⚙  Réglages du document")
        .id_salt("hp_reglages")
        .default_open(true)
        .show(ui, |ui| {
            ui.label("Fluide : huile hydraulique HLP 46");
            ui.label("Unités : bar, L/min, mm");
        });
    CollapsingHeader::new(format!("⊞  Composants ({})", doc.circuit.components.len()))
        .id_salt("hp_composants")
        .default_open(true)
        .show(ui, |ui| {
            let mut clicked = None;
            for c in &doc.circuit.components {
                let selected = doc.selection == Some(c.id);
                let text = format!("{}   {}", c.tag, c.kind().label());
                if ui.selectable_label(selected, text).clicked() {
                    clicked = Some(c.id);
                }
            }
            if clicked.is_some() {
                doc.selection = clicked;
            }
        });
    CollapsingHeader::new(format!("↔  Conduites ({})", doc.circuit.connections.len()))
        .id_salt("hp_conduites")
        .show(ui, |ui| {
            for conn in &doc.circuit.connections {
                ui.label(dim(
                    pal,
                    format!(
                        "{} → {}",
                        port_name(&doc.circuit, &conn.a),
                        port_name(&doc.circuit, &conn.b)
                    ),
                ));
            }
        });
    CollapsingHeader::new("◔  Mesures (0)")
        .id_salt("hp_mesures")
        .show(ui, |ui| {
            ui.label(dim(pal, "Aucun instrument pour l'instant."));
        });
    CollapsingHeader::new(format!("⇄  Couplages ({})", doc.circuit.couplings.len()))
        .id_salt("hp_couplages")
        .show(ui, |ui| {
            ui.label(dim(pal, "Liaisons vers ELEN et ENER (montages mixtes)."));
        });
}

fn port_name(circuit: &Circuit, r: &PortRef) -> String {
    let tag = circuit.component(r.component).map_or("?", |c| c.tag.as_str());
    format!("{tag}.{}", r.port)
}

/// Vitesse du moteur qui entraîne une pompe (par l'arbre), ou 1500 tr/min.
fn driving_speed(circuit: &Circuit, pump: ComponentId) -> f64 {
    let shaft = PortRef::new(pump, "shaft");
    circuit
        .connections
        .iter()
        .find_map(|c| {
            let other = if c.a == shaft {
                &c.b
            } else if c.b == shaft {
                &c.a
            } else {
                return None;
            };
            match circuit.component(other.component)?.params {
                Params::ElectricMotor { rated_speed_rpm, .. } => Some(rated_speed_rpm),
                _ => None,
            }
        })
        .unwrap_or(1500.0)
}

/// Grandeurs calculées à la main, affichées sous les paramètres.
fn derived(circuit: &Circuit, id: ComponentId) -> Vec<String> {
    let Some(c) = circuit.component(id) else {
        return Vec::new();
    };
    match c.params {
        Params::FixedPump {
            displacement_cm3,
            volumetric_efficiency_pct,
            ..
        } => {
            let n = driving_speed(circuit, id);
            let q = calc::pump_flow_lpm(displacement_cm3, n, volumetric_efficiency_pct);
            vec![format!("Débit réel : {} L/min à {} tr/min", fr(q, 2), fr(n, 0))]
        }
        Params::DoubleActingCylinder {
            piston_diameter_mm,
            rod_diameter_mm,
            load_mass_kg,
            ..
        } => {
            let s = calc::disc_area_cm2(piston_diameter_mm);
            let a = calc::annulus_area_cm2(piston_diameter_mm, rod_diameter_mm);
            let mut lines = vec![format!(
                "Sections : piston {} cm², annulaire {} cm²",
                fr(s, 1),
                fr(a, 1)
            )];
            if load_mass_kg > 0.0 {
                lines.push(format!(
                    "Pression pour soulever la masse : {} bar",
                    fr(calc::pressure_to_lift_bar(load_mass_kg, s), 1)
                ));
            }
            lines
        }
        _ => Vec::new(),
    }
}

pub fn show_properties(ui: &mut Ui, pal: &Palette, doc: &mut Document) -> Option<Action> {
    let mut action = None;
    card(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        card_header(ui, pal, "Propriétés");
        ui.separator();
        let Some(id) = doc.selection else {
            ui.label(dim(pal, "Cliquer un composant pour voir et régler ses paramètres."));
            return;
        };
        let lines = derived(&doc.circuit, id);
        let Some(comp) = doc.circuit.component(id) else { return };
        let (tag, kind) = (comp.tag.clone(), comp.kind());
        ui.label(RichText::new(format!("{tag}  ·  {}", kind.label())).strong());
        ui.add_space(4.0);

        let before = doc.circuit.clone();
        let mut changed = false;
        let mut started = false;
        if let Some(comp) = doc.circuit.component_mut(id) {
            if let Params::Valve43ClosedCenter { position } = &mut comp.params {
                ui.label("Position (ou clic sur une case du symbole) :");
                for p in [ValvePosition::Left, ValvePosition::Center, ValvePosition::Right] {
                    changed |= ui.radio_value(position, p, p.label()).changed();
                }
            }
            egui::Grid::new("hp_proprietes")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    for f in comp.params.fields_mut() {
                        ui.label(f.label);
                        let r = ui.add(
                            egui::DragValue::new(f.value)
                                .range(f.min..=f.max)
                                .speed((f.max - f.min) / 2000.0)
                                .suffix(format!(" {}", f.unit)),
                        );
                        started |= r.drag_started() || r.gained_focus();
                        changed |= r.changed();
                        ui.end_row();
                    }
                });
        }
        if started {
            doc.checkpoint_from(before);
        }
        if changed {
            doc.dirty = true;
        }
        if !lines.is_empty() {
            ui.add_space(4.0);
            for l in lines {
                ui.label(RichText::new(l).color(pal.accent));
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if kind != ComponentKind::Tee && ui.button("⟳  Rotation").clicked() {
                action = Some(Action::Rotate);
            }
            if ui.button("🗑  Supprimer").clicked() {
                action = Some(Action::Delete);
            }
        });
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydropneu_core::examples::montage1;

    #[test]
    fn french_numbers() {
        assert_eq!(fr(6.9, 2), "6,90");
        assert_eq!(fr(1500.0, 0), "1500");
    }

    #[test]
    fn pump_flow_uses_the_motor_speed() {
        let c = montage1();
        let pump = c
            .components
            .iter()
            .find(|c| c.kind() == ComponentKind::FixedPump)
            .unwrap()
            .id;
        assert_eq!(derived(&c, pump), ["Débit réel : 6,90 L/min à 1500 tr/min"]);
    }
}
