//! Navigateur (arbre du document) et panneau de propriétés.

use egui::{CollapsingHeader, RichText, Ui};
use hydropneu_core::{
    calc, Circuit, Command, ComponentId, ComponentKind, ControlPreset, LoadLaw, Params, PneuCenter, PortRef, TimerMode,
    ValveCenter, ValvePosition,
};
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
            .max_height(ui.available_height() * 0.4)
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
            match doc.circuit.workspace.fluid() {
                hydropneu_core::WorkFluid::Oil => {
                    ui.label("Fluide : huile hydraulique HLP 46");
                    ui.label("Unités : bar, L/min, mm");
                }
                hydropneu_core::WorkFluid::Air => {
                    ui.label("Fluide : air comprimé (20 °C)");
                    ui.label("Unités : bar relatifs, L/min normaux, mm");
                }
            }
            if doc.circuit.workspace.is_electrical() {
                ui.label("Commande : 24 V continu");
            }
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
    let instruments: Vec<&hydropneu_core::Component> = doc
        .circuit
        .components
        .iter()
        .filter(|c| c.kind().family() == hydropneu_core::Family::Measurement)
        .collect();
    CollapsingHeader::new(format!("◔  Mesures ({})", instruments.len()))
        .id_salt("hp_mesures")
        .show(ui, |ui| {
            if instruments.is_empty() {
                ui.label(dim(
                    pal,
                    "Aucun appareil : manomètre, débitmètre, wattmètre, tachymètre dans l'onglet Mesures.",
                ));
            }
            for c in instruments {
                ui.label(dim(pal, format!("{}  {}", c.tag, c.kind().label())));
            }
            ui.label(dim(pal, "Vérins et moteurs sont aussi enregistrés (courbes)."));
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

/// Composants à arbre qu'un tachymètre peut mesurer : repère et nom.
pub(crate) fn shafts(circuit: &Circuit) -> Vec<(ComponentId, String)> {
    circuit
        .components
        .iter()
        .filter(|c| {
            matches!(
                c.kind(),
                ComponentKind::HydraulicMotor
                    | ComponentKind::FixedPump
                    | ComponentKind::VariablePump
                    | ComponentKind::ElectricMotor
                    | ComponentKind::ThermalEngine
            )
        })
        .map(|c| (c.id, format!("{} — {}", c.tag, c.kind().label())))
        .collect()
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
                Params::ElectricMotor { rated_speed_rpm, .. } | Params::ThermalEngine { rated_speed_rpm, .. } => {
                    Some(rated_speed_rpm)
                }
                _ => None,
            }
        })
        .unwrap_or(1500.0)
}

/// Grandeurs calculées à la main, affichées sous les paramètres.
pub(crate) fn derived(circuit: &Circuit, id: ComponentId) -> Vec<String> {
    let Some(c) = circuit.component(id) else {
        return Vec::new();
    };
    match c.params {
        Params::Load { cylinder, ref law } => {
            let rod = cylinder.and_then(|id| circuit.component(id));
            let mut lines = vec![match rod {
                Some(r) => format!("Au bout de la tige de {}", r.tag),
                None => "Sur aucun vérin : la glisser au bout d'une tige".to_owned(),
            }];
            match law {
                LoadLaw::Mass { mass_kg } => lines.push(format!(
                    "Poids : {} N, selon l'orientation du vérin",
                    fr(mass_kg * hydropneu_core::units::GRAVITY, 0)
                )),
                LoadLaw::Spring { .. } => {
                    lines.push(format!("À 100 mm : {} N", fr(law.force_n(100.0), 0)));
                }
                _ => {}
            }
            lines
        }
        Params::ElectricMotor {
            rated_power_kw,
            efficiency_pct,
            ..
        } => vec![format!(
            "Puissance électrique absorbée à pleine charge : {} kW",
            fr(calc::absorbed_power(rated_power_kw, efficiency_pct), 2)
        )],
        Params::FixedPump {
            displacement_cm3,
            volumetric_efficiency_pct,
            ..
        } => {
            let n = driving_speed(circuit, id);
            let q = calc::pump_flow_lpm(displacement_cm3, n, volumetric_efficiency_pct);
            vec![format!("Débit réel : {} L/min à {} tr/min", fr(q, 2), fr(n, 0))]
        }
        Params::VariablePump {
            displacement_cm3,
            setting_pct,
            compensated,
            compensator_bar,
            volumetric_efficiency_pct,
            ..
        } => {
            let n = driving_speed(circuit, id);
            let q = calc::pump_flow_lpm(displacement_cm3 * setting_pct / 100.0, n, volumetric_efficiency_pct);
            let mut lines = vec![format!(
                "Cylindrée réglée : {} cm³/tr ; débit réel : {} L/min à {} tr/min",
                fr(displacement_cm3 * setting_pct / 100.0, 2),
                fr(q, 2),
                fr(n, 0)
            )];
            if compensated {
                lines.push(format!(
                    "Débit annulé vers {} bar : la pompe ne débite que ce que le circuit consomme",
                    fr(compensator_bar, 0)
                ));
            }
            lines
        }
        Params::CounterbalanceValve {
            set_pressure_bar,
            pilot_ratio,
        } => vec![
            format!(
                "S'ouvre quand p(vérin) + {} × p(X) atteint {} bar",
                fr(pilot_ratio, 1),
                fr(set_pressure_bar, 0)
            ),
            format!(
                "Charge seule : {} bar ; pilotage seul : {} bar",
                fr(set_pressure_bar, 0),
                fr(set_pressure_bar / pilot_ratio.max(1.0), 1)
            ),
        ],
        Params::FlowDivider { split_pct } => vec![format!(
            "Q(A) = {} % de Q(P), Q(B) = {} %, quelles que soient les charges",
            fr(split_pct, 0),
            fr(100.0 - split_pct, 0)
        )],
        Params::RotaryActuator {
            displacement_cm3,
            angle_deg,
            ..
        } => {
            let per_bar = calc::motor_torque_nm(displacement_cm3, 1.0);
            vec![
                format!(
                    "Couple théorique : {} N·m sous 100 bar (C = Δp · V / 2π)",
                    fr(per_bar * 100.0, 1)
                ),
                format!(
                    "Volume pour {} ° : {} cm³",
                    fr(angle_deg, 0),
                    fr(displacement_cm3 * angle_deg / 360.0, 1)
                ),
            ]
        }
        Params::ShutoffValve {
            section_mm2,
            opening_pct,
        } => vec![if opening_pct <= 0.0 {
            "Fermé : plus aucun passage".to_owned()
        } else {
            format!("Section ouverte : {} mm²", fr(section_mm2 * opening_pct / 100.0, 2))
        }],
        Params::DoubleActingCylinder {
            piston_diameter_mm,
            rod_diameter_mm,
            load_mass_kg,
            driving_load,
            ..
        } => {
            let s = calc::disc_area_cm2(piston_diameter_mm);
            let a = calc::annulus_area_cm2(piston_diameter_mm, rod_diameter_mm);
            let mut lines = vec![format!(
                "Sections : piston {} cm², annulaire {} cm²",
                fr(s, 1),
                fr(a, 1)
            )];
            if driving_load {
                lines.push("Charge motrice : elle entraîne la tige".to_owned());
            } else if load_mass_kg > 0.0 {
                lines.push(format!(
                    "Pression pour soulever la masse : {} bar",
                    fr(calc::pressure_to_lift_bar(load_mass_kg, s), 1)
                ));
            }
            lines
        }
        Params::PneuDoubleActingCylinder {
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
            if let Some(p) = network_pressure_bar(circuit) {
                lines.push(format!(
                    "Efforts théoriques sous {} bar : sortie {} N, rentrée {} N",
                    fr(p, 1),
                    fr(calc::thrust_n(p, s), 0),
                    fr(calc::thrust_n(p, a), 0)
                ));
            }
            if load_mass_kg > 0.0 {
                lines.push(format!(
                    "Pression pour soulever la masse : {} bar",
                    fr(calc::pressure_to_lift_bar(load_mass_kg, s), 2)
                ));
            }
            lines
        }
        Params::PneuSingleActingCylinder {
            piston_diameter_mm,
            spring_force_n,
            ..
        } => {
            let s = calc::disc_area_cm2(piston_diameter_mm);
            let mut lines = vec![format!("Section du piston : {} cm²", fr(s, 1))];
            if let Some(p) = network_pressure_bar(circuit) {
                lines.push(format!(
                    "Effort théorique sous {} bar, ressort déduit : {} N",
                    fr(p, 1),
                    fr(calc::thrust_n(p, s) - spring_force_n, 0)
                ));
            }
            lines
        }
        Params::PneuFlowRestrictor { section_mm2 } => {
            let mut lines = vec![format!("Conductance sonique : {} L/(s·bar)", fr(section_mm2 / 5.0, 2))];
            if let Some(p) = network_pressure_bar(circuit) {
                lines.push(format!(
                    "Débit étranglé sous {} bar : {} L/min normaux",
                    fr(p, 1),
                    fr(calc::sonic_flow_nlpm(section_mm2, p), 1)
                ));
            }
            lines
        }
        Params::SuctionCup {
            diameter_mm,
            load_mass_kg,
        } => {
            let area = calc::disc_area_cm2(diameter_mm);
            vec![
                format!(
                    "Effort de maintien sous -0,88 bar (vide d'un venturi) : {} N",
                    fr(calc::thrust_n(0.88, area), 0)
                ),
                format!(
                    "Poids de la pièce : {} N",
                    fr(load_mass_kg * hydropneu_core::units::GRAVITY, 1)
                ),
            ]
        }
        Params::PneuValve53 { center, .. } => vec![format!("Case centrale : {}", center.label())],
        Params::Tachometer { shaft } => vec![match shaft.and_then(|s| circuit.component(s)) {
            Some(s) => format!("Mesure l'arbre de {} ({})", s.tag, s.kind().label().to_lowercase()),
            None => "Aucun arbre mesuré : le choisir ci-dessous".to_owned(),
        }],
        Params::TimerCoil { mode, delay_s } => {
            let delay = hydropneu_symbols::delay_text(delay_s);
            vec![match mode {
                TimerMode::OnDelay => format!(
                    "Ses contacts basculent {delay} s après la mise sous tension, et reviennent aussitôt à la coupure"
                ),
                TimerMode::OffDelay => {
                    format!("Ses contacts basculent dès la mise sous tension, et reviennent {delay} s après la coupure")
                }
            }]
        }
        Params::RelayContact { relay, normally_open } => vec![match relay.and_then(|k| circuit.component(k)) {
            Some(k) if matches!(k.params, Params::TimerCoil { .. }) => format!(
                "Contact {} temporisé de {}",
                if normally_open {
                    "à fermeture (NO)"
                } else {
                    "à ouverture (NF)"
                },
                hydropneu_symbols::shown_tag(circuit, k)
            ),
            Some(k) => format!(
                "Contact {} de {} : {} quand sa bobine est alimentée",
                if normally_open {
                    "à fermeture (NO)"
                } else {
                    "à ouverture (NF)"
                },
                k.tag,
                if normally_open { "se ferme" } else { "s'ouvre" }
            ),
            None => "Aucun relais : choisir sa bobine ci-dessous".to_owned(),
        }],
        Params::SolenoidCoil { valve, side } => vec![match valve.and_then(|v| circuit.component(v)) {
            Some(v) => format!(
                "Alimentée, amène la case de {} de {}",
                if side == hydropneu_core::CoilSide::Left {
                    "gauche"
                } else {
                    "droite"
                },
                v.tag
            ),
            None => "Aucun distributeur : le choisir ci-dessous".to_owned(),
        }],
        Params::PressureSwitch {
            set_pressure_bar,
            normally_open,
        } => vec![format!(
            "Contact {} au-dessus de {} bar, retombe à {} bar",
            if normally_open { "fermé" } else { "ouvert" },
            fr(set_pressure_bar, 1),
            fr(set_pressure_bar - (set_pressure_bar * 0.05).max(0.2), 1)
        )],
        Params::PneuValve32 { .. } | Params::PneuValve52 { .. } | Params::LimitSwitch { .. } => c
            .params
            .cam()
            .map(|cam| {
                let tag = circuit.component(cam.cylinder).map_or("?", |x| x.tag.as_str());
                let end = if cam.extended {
                    "tige sortie (a1)"
                } else {
                    "tige rentrée (a0)"
                };
                let kind = match (c.kind(), cam.one_way) {
                    (ComponentKind::LimitSwitch, false) => "Fin de course",
                    (ComponentKind::LimitSwitch, true) => "Fin de course escamotable",
                    (_, true) => "Galet escamotable",
                    _ => "Galet",
                };
                vec![format!("{kind} actionné par {tag}, {end}")]
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Pression du réseau d'air : le plus bas réglage des FRL, sinon la plus
/// haute pression des sources.
fn network_pressure_bar(circuit: &Circuit) -> Option<f64> {
    let frl = circuit
        .components
        .iter()
        .filter_map(|c| match c.params {
            Params::AirServiceUnit { set_pressure_bar } => Some(set_pressure_bar),
            _ => None,
        })
        .reduce(f64::min);
    frl.or_else(|| {
        circuit
            .components
            .iter()
            .filter_map(|c| match c.params {
                Params::AirSource { pressure_bar } => Some(pressure_bar),
                _ => None,
            })
            .reduce(f64::max)
    })
}

pub fn show_properties(ui: &mut Ui, pal: &Palette, doc: &mut Document) -> Option<Action> {
    let mut action = None;
    card(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        card_header(ui, pal, "Propriétés");
        ui.separator();
        // Le panneau prend toute la hauteur restante et défile au besoin.
        egui::ScrollArea::vertical()
            .id_salt("hp_proprietes_defil")
            .auto_shrink([false, false])
            .show(ui, |ui| action = properties(ui, pal, doc));
    });
    action
}

fn properties(ui: &mut Ui, pal: &Palette, doc: &mut Document) -> Option<Action> {
    let Some(id) = doc.selection else {
        if let Some(i) = doc.pipe {
            return pipe_properties(ui, pal, doc, i);
        }
        ui.label(dim(pal, "Cliquer un composant pour voir et régler ses paramètres."));
        ui.add_space(6.0);
        ui.label(dim(
            pal,
            "Tracer une conduite : glisser d'un orifice libre (cercle) vers un autre, \
             ou vers une conduite pour la piquer avec un T.",
        ));
        return None;
    };
    let lines = derived(&doc.circuit, id);
    let comp = doc.circuit.component(id)?;
    let (tag, kind) = (comp.tag.clone(), comp.kind());
    ui.label(RichText::new(format!("{tag}  ·  {}", kind.label())).strong());
    ui.add_space(4.0);
    measures(ui, pal, doc, id);

    let before = doc.circuit.clone();
    // `edited` : réglage discret (point d'annulation tout de suite) ;
    // `changed` : manœuvre d'un distributeur ou valeur en cours de saisie
    // (point d'annulation au début de la saisie, `started`).
    let mut edited = false;
    let mut changed = false;
    let mut started = false;
    // Vérins qui peuvent actionner un galet.
    let cylinders: Vec<(ComponentId, String)> = doc
        .circuit
        .components
        .iter()
        .filter(|c| {
            matches!(
                c.kind(),
                ComponentKind::PneuDoubleActingCylinder
                    | ComponentKind::PneuSingleActingCylinder
                    | ComponentKind::DoubleActingCylinder
                    | ComponentKind::SingleActingCylinder
                    | ComponentKind::DoubleRodCylinder
            )
        })
        .map(|c| (c.id, c.tag.clone()))
        .collect();
    let shafts = shafts(&doc.circuit);
    let rods: Vec<(ComponentId, String)> = doc
        .circuit
        .components
        .iter()
        .filter(|c| c.kind().has_rod())
        .map(|c| (c.id, format!("{} — {}", c.tag, c.kind().label())))
        .collect();
    let relays: Vec<(ComponentId, String)> = doc
        .circuit
        .components
        .iter()
        .filter(|c| matches!(c.kind(), ComponentKind::RelayCoil | ComponentKind::TimerCoil))
        .map(|c| (c.id, hydropneu_symbols::shown_tag(&doc.circuit, c)))
        .collect();
    let valves: Vec<(ComponentId, String)> = doc
        .circuit
        .components
        .iter()
        .filter(|c| c.params.controls().is_some())
        .map(|c| (c.id, format!("{} — {}", c.tag, c.kind().label())))
        .collect();
    // Bobine affectée à un distributeur : sa commande de ce côté devient un
    // électroaimant.
    let mut coil_on: Option<(ComponentId, hydropneu_core::CoilSide)> = None;
    let electrical = doc.circuit.workspace.is_electrical();
    // Champs propres à chaque composant : un texte en cours de saisie ne passe
    // pas à celui qu'on sélectionne ensuite.
    let fields_id = ("hp_champs", id.0);
    if let Some(comp) = doc.circuit.component_mut(id) {
        valve_ui(
            ui,
            pal,
            &mut comp.params,
            &cylinders,
            electrical,
            &mut edited,
            &mut changed,
        );
        elec_ui(
            ui,
            pal,
            &mut comp.params,
            &relays,
            &valves,
            &mut edited,
            &mut changed,
            &mut coil_on,
        );
        if let Params::Tachometer { shaft } = &mut comp.params {
            section(ui, pal, "Arbre mesuré");
            let name = |s: Option<ComponentId>| {
                s.and_then(|s| shafts.iter().find(|x| x.0 == s))
                    .map_or("aucun".to_owned(), |x| x.1.clone())
            };
            egui::ComboBox::from_id_salt("hp_tachymetre")
                .width(200.0)
                .selected_text(name(*shaft))
                .show_ui(ui, |ui| {
                    edited |= ui.selectable_value(shaft, None, "aucun").changed();
                    for (sid, label) in &shafts {
                        edited |= ui.selectable_value(shaft, Some(*sid), label).changed();
                    }
                });
            if shafts.is_empty() {
                ui.label(dim(
                    pal,
                    "Aucun composant tournant : pompe, moteur électrique ou hydraulique.",
                ));
            }
        }
        if let Params::Load { cylinder, law } = &mut comp.params {
            let load = ui.push_id(fields_id, |ui| {
                load_ui(ui, pal, cylinder, law, &rods, &mut started, &mut changed)
            });
            edited |= load.inner;
        }
        let is_load = comp.kind() == hydropneu_core::ComponentKind::Load;
        let fields = comp.params.fields_mut();
        if !fields.is_empty() {
            section(ui, pal, "Paramètres");
            egui::Grid::new("hp_proprietes")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    for f in fields {
                        ui.label(f.label);
                        // Une charge va de quelques newtons à des tonnes, une
                        // durée du dixième de seconde à l'heure.
                        let speed = match (is_load, f.unit) {
                            (true, _) => (0.01 * f.value.abs()).max(1.0),
                            (_, "s") => (0.01 * f.value.abs()).max(0.05),
                            _ => (f.max - f.min) / 2000.0,
                        };
                        let field = egui::DragValue::new(f.value)
                            .range(f.min..=f.max)
                            .speed(speed)
                            // En marche, « 10 » ne doit pas passer par « 1 » :
                            // un relais ou un capteur en garderait la trace.
                            .update_while_editing(false)
                            .suffix(format!(" {}", f.unit));
                        let r = ui.push_id((fields_id, f.label), |ui| ui.add(field)).inner;
                        started |= r.drag_started() || r.gained_focus();
                        changed |= r.changed();
                        ui.end_row();
                    }
                });
        }
        if let Params::VariablePump { compensated, .. } = &mut comp.params {
            edited |= ui
                .checkbox(compensated, "Compensateur de pression")
                .on_hover_text("La cylindrée s'annule quand le refoulement atteint le tarage du compensateur")
                .changed();
        }
        if let Params::DoubleActingCylinder {
            driving_load,
            cushioned,
            ..
        } = &mut comp.params
        {
            edited |= ui
                .checkbox(driving_load, "Charge motrice")
                .on_hover_text("La charge entraîne la tige au lieu de s'opposer à son mouvement")
                .changed();
            edited |= ui.checkbox(cushioned, "Amortisseurs de fin de course").changed();
        }
    }
    if let Some((valve, side)) = coil_on {
        if let Some(c) = doc.circuit.component_mut(valve).and_then(|v| v.params.controls_mut()) {
            let s = if side == hydropneu_core::CoilSide::Left {
                &mut c.left
            } else {
                &mut c.right
            };
            s.command = Command::Solenoid;
        }
    }
    if started || edited {
        doc.checkpoint_from(before);
    }
    if edited || changed {
        doc.dirty = true;
    }
    if !lines.is_empty() {
        ui.add_space(4.0);
        for l in lines {
            ui.label(RichText::new(l).color(pal.accent));
        }
    }
    ui.add_space(8.0);
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        if kind != ComponentKind::Tee && ui.button("⟳  Rotation").clicked() {
            action = Some(Action::Rotate);
        }
        if kind != ComponentKind::Tee && ui.button("⇄  Retourner").clicked() {
            action = Some(Action::Mirror);
        }
        if ui.button("🗑  Supprimer").clicked() {
            action = Some(Action::Delete);
        }
    });
    action
}

/// Partie électrique : contact NO ou NF, relais d'un contact, distributeur
/// et côté d'une bobine, bouton ou interrupteur.
#[allow(clippy::too_many_arguments)]
fn elec_ui(
    ui: &mut Ui,
    pal: &Palette,
    params: &mut Params,
    relays: &[(ComponentId, String)],
    valves: &[(ComponentId, String)],
    edited: &mut bool,
    moved: &mut bool,
    coil_on: &mut Option<(ComponentId, hydropneu_core::CoilSide)>,
) {
    let pick =
        |ui: &mut Ui, salt: &str, current: &mut Option<ComponentId>, list: &[(ComponentId, String)], none: &str| {
            let name = current
                .and_then(|id| list.iter().find(|x| x.0 == id))
                .map_or(none.to_owned(), |x| x.1.clone());
            let mut changed = false;
            egui::ComboBox::from_id_salt(salt)
                .width(200.0)
                .selected_text(name)
                .show_ui(ui, |ui| {
                    changed |= ui.selectable_value(current, None, none).changed();
                    for (id, label) in list {
                        changed |= ui.selectable_value(current, Some(*id), label).changed();
                    }
                });
            changed
        };
    let contact_kind = |ui: &mut Ui, normally_open: &mut bool| {
        ui.radio_value(normally_open, true, "à fermeture (NO) : ouvert au repos")
            .changed()
            | ui.radio_value(normally_open, false, "à ouverture (NF) : fermé au repos")
                .changed()
    };
    match params {
        Params::ManualSwitch {
            normally_open,
            latching,
            actuated,
        } => {
            section(ui, pal, "Contact");
            *edited |= contact_kind(ui, normally_open);
            *edited |= ui
                .checkbox(latching, "interrupteur (reste où on le met)")
                .on_hover_text("Sinon bouton-poussoir : revient au repos quand on le lâche")
                .changed();
            if *latching {
                *moved |= ui.checkbox(actuated, "actionné").changed();
            }
            ui.label(dim(
                pal,
                "En simulation : cliquer le symbole (appui maintenu pour un bouton-poussoir).",
            ));
        }
        Params::TimerCoil { mode, .. } => {
            section(ui, pal, "Temporisation");
            for m in TimerMode::ALL {
                *edited |= ui.radio_value(mode, m, m.label()).changed();
            }
            ui.label(dim(
                pal,
                "Tous les contacts qui désignent ce relais sont temporisés. La durée suit le temps simulé ; \
                 l'arrêt de la simulation la remet à zéro.",
            ));
        }
        Params::RelayContact { relay, normally_open } => {
            section(ui, pal, "Relais");
            *edited |= pick(ui, "hp_contact_relais", relay, relays, "aucun relais");
            if relays.is_empty() {
                ui.label(dim(
                    pal,
                    "Poser d'abord une bobine de relais (K) ou de relais temporisé (KT).",
                ));
            }
            section(ui, pal, "Contact");
            *edited |= contact_kind(ui, normally_open);
        }
        Params::LimitSwitch { normally_open, .. } | Params::PressureSwitch { normally_open, .. } => {
            section(ui, pal, "Contact");
            *edited |= contact_kind(ui, normally_open);
        }
        Params::SolenoidCoil { valve, side } => {
            section(ui, pal, "Distributeur manœuvré");
            let mut assigned = pick(ui, "hp_bobine_distributeur", valve, valves, "aucun distributeur");
            ui.add_enabled_ui(valve.is_some(), |ui| {
                use hydropneu_core::CoilSide;
                assigned |= ui
                    .radio_value(side, CoilSide::Left, "côté gauche (amène la case de gauche)")
                    .changed();
                assigned |= ui
                    .radio_value(side, CoilSide::Right, "côté droit (amène la case de droite)")
                    .changed();
            });
            if assigned {
                *edited = true;
                *coil_on = valve.map(|v| (v, *side));
            }
        }
        _ => {}
    }
}

/// Extrémité d'une conduite : « P1 · refoulement ».
fn port_label(circuit: &Circuit, port: &PortRef) -> String {
    circuit.component(port.component).map_or_else(String::new, |c| {
        let label = c.kind().port(&port.port).map_or(port.port.as_str(), |p| p.label);
        format!("{} · {label}", c.tag)
    })
}

/// Conduite sélectionnée : extrémités, mesures, suppression.
fn pipe_properties(ui: &mut Ui, pal: &Palette, doc: &Document, index: usize) -> Option<Action> {
    let conn = doc.circuit.connections.get(index)?;
    ui.label(RichText::new("Conduite").strong());
    ui.add_space(4.0);
    egui::Grid::new("hp_conduite")
        .num_columns(2)
        .spacing([12.0, 3.0])
        .show(ui, |ui| {
            ui.label(dim(pal, "De"));
            ui.label(port_label(&doc.circuit, &conn.a));
            ui.end_row();
            ui.label(dim(pal, "Vers"));
            ui.label(port_label(&doc.circuit, &conn.b));
            ui.end_row();
            if let Some(run) = &doc.run {
                if let Some(bar) = run.engine.pressure_bar(&doc.circuit, &conn.a) {
                    ui.label(dim(pal, "Pression"));
                    ui.label(
                        RichText::new(format!("{} bar", crate::simulation::fr(bar, 2)))
                            .monospace()
                            .color(pal.accent),
                    );
                    ui.end_row();
                    // Une conduite sous pression, pas un arbre ni un fil.
                    ui.label(dim(pal, "Débit"));
                    ui.label(
                        RichText::new(run.pipe_flow_text(&doc.circuit, index))
                            .monospace()
                            .color(pal.accent),
                    );
                    ui.end_row();
                }
            }
        });
    ui.add_space(8.0);
    let mut action = None;
    if ui.button("🗑  Supprimer la conduite").clicked() {
        action = Some(Action::Delete);
    }
    action
}

/// Grandeurs calculées par la simulation pour le composant sélectionné.
fn measures(ui: &mut Ui, pal: &Palette, doc: &Document, id: ComponentId) {
    let (Some(run), Some(comp)) = (&doc.run, doc.circuit.component(id)) else {
        return;
    };
    let rows = measure_rows(&doc.circuit, &run.engine, comp);
    if rows.is_empty() {
        return;
    }
    section(ui, pal, "Mesures");
    egui::Grid::new("hp_mesures")
        .num_columns(2)
        .spacing([12.0, 3.0])
        .show(ui, |ui| {
            for (name, value) in rows {
                ui.label(dim(pal, name));
                ui.label(RichText::new(value).monospace().color(pal.accent));
                ui.end_row();
            }
        });
    ui.add_space(4.0);
}

/// Lignes (grandeur, valeur) des mesures d'un composant.
fn measure_rows(
    circuit: &Circuit,
    engine: &hydropneu_core::sim::Simulation,
    comp: &hydropneu_core::Component,
) -> Vec<(String, String)> {
    use crate::simulation::fr;
    let mut rows = Vec::new();
    if let Some(rod) = engine.rod(comp.id) {
        rows.push(("Position tige".to_owned(), format!("{} mm", fr(rod.position_mm, 1))));
        rows.push((
            "Vitesse tige".to_owned(),
            format!("{} cm/s", fr(rod.velocity_mm_s / 10.0, 3)),
        ));
    }
    if comp.kind() == ComponentKind::TimerCoil {
        let left = engine.timer_remaining_s(comp.id);
        rows.push((
            "Temps restant".to_owned(),
            left.map_or("—".to_owned(), |s| format!("{} s", fr(s, 1))),
        ));
    }
    if let Some(rpm) = engine.motor_speed_rpm(comp.id) {
        rows.push(("Vitesse".to_owned(), format!("{} tr/min", fr(rpm, 0))));
    }
    if comp.kind() == ComponentKind::Tee {
        return rows;
    }
    for p in comp.params.ports() {
        let port = PortRef::new(comp.id, p.id);
        if let Some(bar) = engine.pressure_bar(circuit, &port) {
            rows.push((format!("Pression {}", p.label), format!("{} bar", fr(bar, 2))));
        }
        if let Some(q) = engine.flow_lpm(circuit, &port) {
            rows.push((format!("Débit entrant {}", p.label), format!("{} L/min", fr(q, 2))));
        }
    }
    rows
}

/// Vérin porteur et type d'une charge ; points d'une courbe.
fn load_ui(
    ui: &mut Ui,
    pal: &Palette,
    cylinder: &mut Option<ComponentId>,
    law: &mut LoadLaw,
    rods: &[(ComponentId, String)],
    started: &mut bool,
    changed: &mut bool,
) -> bool {
    let mut edited = false;
    section(ui, pal, "Vérin");
    let name = rods.iter().find(|r| Some(r.0) == *cylinder);
    egui::ComboBox::from_id_salt("hp_charge_verin")
        .width(200.0)
        .selected_text(name.map_or("aucun", |r| r.1.as_str()))
        .show_ui(ui, |ui| {
            edited |= ui.selectable_value(cylinder, None, "aucun").changed();
            for (id, label) in rods {
                edited |= ui.selectable_value(cylinder, Some(*id), label).changed();
            }
        });
    section(ui, pal, "Type de charge");
    egui::ComboBox::from_id_salt("hp_charge_type")
        .width(200.0)
        .selected_text(law.label())
        .show_ui(ui, |ui| {
            for other in LoadLaw::defaults() {
                let same = other.label() == law.label();
                if ui.selectable_label(same, other.label()).clicked() && !same {
                    *law = other;
                    edited = true;
                }
            }
        });
    match law {
        LoadLaw::Constant { .. } => {
            ui.label(dim(pal, "Positif : s'oppose à la sortie. Négatif : tire la tige."));
        }
        LoadLaw::Curve { points } => {
            section(ui, pal, "Position et effort résistant");
            let mut removed = None;
            let several = points.len() > 1;
            egui::Grid::new("hp_charge_points").num_columns(3).show(ui, |ui| {
                for i in 0..points.len() {
                    // Chaque position reste entre ses voisines.
                    let low = if i == 0 { 0.0 } else { points[i - 1][0] };
                    let high = points.get(i + 1).map_or(3000.0, |p| p[0]);
                    let [x, f] = &mut points[i];
                    let x = egui::DragValue::new(x)
                        .range(low..=high)
                        .update_while_editing(false)
                        .suffix(" mm");
                    let f = egui::DragValue::new(f)
                        .range(-1.0e6..=1.0e6)
                        .speed(5.0)
                        .update_while_editing(false)
                        .suffix(" N");
                    for r in [ui.add(x), ui.add(f)] {
                        *started |= r.drag_started() || r.gained_focus();
                        *changed |= r.changed();
                    }
                    if ui.add_enabled(several, egui::Button::new("×")).clicked() {
                        removed = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = removed {
                points.remove(i);
                edited = true;
            }
            if ui.button("Ajouter un point").clicked() {
                let [x, f] = points.last().copied().unwrap_or_default();
                points.push([(x + 50.0).min(3000.0), f]);
                edited = true;
            }
        }
        _ => {}
    }
    edited
}

fn section(ui: &mut Ui, pal: &Palette, title: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).size(12.5).strong().color(pal.text_dim));
}

/// Réglages d'un distributeur : position, état de repos, centre, commandes.
/// Bouton radio d'une position ; grisé si la case n'est tenue qu'en appuyant.
fn position_radio<T: PartialEq>(ui: &mut Ui, current: &mut T, value: T, label: &str, momentary: bool) -> bool {
    ui.add_enabled_ui(!momentary, |ui| ui.radio_value(current, value, label))
        .inner
        .on_disabled_hover_text("Rappel par ressort : maintenir le clic sur la case ou le bouton du symbole")
        .changed()
}

fn valve_ui(
    ui: &mut Ui,
    pal: &Palette,
    params: &mut Params,
    cylinders: &[(ComponentId, String)],
    electrical: bool,
    edited: &mut bool,
    moved: &mut bool,
) {
    let momentary: Vec<bool> = (0..3).map(|c| params.is_momentary(c)).collect();
    let three = params.cell_count() == Some(3);
    let preset = params.control_preset();
    let presets = ControlPreset::for_kind(params.kind());
    match params {
        Params::Valve43 { center, position, .. } => {
            section(ui, pal, "Position (ou clic sur une case du symbole)");
            for (i, p) in ValvePosition::ALL.into_iter().enumerate() {
                *moved |= position_radio(ui, position, p, p.label(), momentary[i]);
            }
            section(ui, pal, "Case centrale");
            egui::ComboBox::from_id_salt("hp_centre")
                .width(ui.available_width().min(260.0))
                .selected_text(center.label())
                .show_ui(ui, |ui| {
                    for c in ValveCenter::ALL {
                        *edited |= ui.selectable_value(center, c, c.label()).changed();
                    }
                });
        }
        Params::Valve22 {
            normally_open,
            actuated,
            ..
        }
        | Params::Valve32 {
            normally_open,
            actuated,
            ..
        } => {
            section(ui, pal, "Position (ou clic sur une case du symbole)");
            *moved |= position_radio(ui, actuated, false, "repos (case de droite)", momentary[1]);
            *moved |= position_radio(ui, actuated, true, "actionné (case de gauche)", momentary[0]);
            section(ui, pal, "Au repos");
            *edited |= ui.radio_value(normally_open, false, "normalement fermé").changed();
            *edited |= ui.radio_value(normally_open, true, "normalement ouvert").changed();
        }
        Params::Valve42 { actuated, .. } => {
            section(ui, pal, "Position (ou clic sur une case du symbole)");
            *moved |= position_radio(ui, actuated, false, "repos (P→B, A→T)", momentary[1]);
            *moved |= position_radio(ui, actuated, true, "actionné (P→A, B→T)", momentary[0]);
        }
        Params::PneuValve32 {
            normally_open,
            actuated,
            ..
        } => {
            let (rest, work) = if *normally_open {
                ("repos (1→2, 3 obturé)", "actionné (2→3, 1 obturé)")
            } else {
                ("repos (2→3, 1 obturé)", "actionné (1→2, 3 obturé)")
            };
            section(ui, pal, "Position (ou clic sur une case du symbole)");
            *moved |= position_radio(ui, actuated, false, rest, momentary[1]);
            *moved |= position_radio(ui, actuated, true, work, momentary[0]);
            section(ui, pal, "Au repos");
            *edited |= ui.radio_value(normally_open, false, "normalement fermé").changed();
            *edited |= ui.radio_value(normally_open, true, "normalement ouvert").changed();
        }
        Params::PneuValve52 { actuated, .. } => {
            section(ui, pal, "Position (ou clic sur une case du symbole)");
            *moved |= position_radio(ui, actuated, false, "repos (1→2, 4→5)", momentary[1]);
            *moved |= position_radio(ui, actuated, true, "actionné (1→4, 2→3)", momentary[0]);
        }
        Params::PneuValve53 { center, position, .. } => {
            section(ui, pal, "Position (ou clic sur une case du symbole)");
            for (i, (p, label)) in [
                (ValvePosition::Left, "gauche (1→4, 2→3)"),
                (ValvePosition::Center, "centre"),
                (ValvePosition::Right, "droite (1→2, 4→5)"),
            ]
            .into_iter()
            .enumerate()
            {
                *moved |= position_radio(ui, position, p, label, momentary[i]);
            }
            section(ui, pal, "Case centrale");
            for c in PneuCenter::ALL {
                *edited |= ui.radio_value(center, c, c.label()).changed();
            }
        }
        _ => return,
    }
    section(ui, pal, "Commande type");
    // Électroaimants : proposés dans un espace électrique, nommés partout.
    let solenoids = hydropneu_core::Controls::solenoids(three);
    let has_solenoids = params.controls() == Some(&solenoids);
    let solenoid_label = if three {
        "électroaimants, centrage par ressorts"
    } else {
        "électroaimant, rappel par ressort"
    };
    let mut chosen = None;
    egui::ComboBox::from_id_salt("hp_commande_type")
        .width(ui.available_width().min(280.0))
        .selected_text(match preset {
            Some(p) => p.label(three),
            None if has_solenoids => solenoid_label,
            None => "personnalisée",
        })
        .show_ui(ui, |ui| {
            if (electrical || has_solenoids) && ui.selectable_label(has_solenoids, solenoid_label).clicked() {
                chosen = Some(solenoids);
            }
            for &p in presets {
                if ui.selectable_label(preset == Some(p), p.label(three)).clicked() {
                    chosen = Some(p.controls(three));
                }
            }
        });
    if let Some(c) = chosen {
        if let Some(controls) = params.controls_mut() {
            *controls = c;
            *edited = true;
        }
        // Un tiroir à ressort part de sa case de repos.
        if let Some(rest) = params.rest_cell() {
            *moved |= params.set_cell(rest);
        }
    }
    if params
        .controls()
        .is_some_and(|c| [c.left, c.right].iter().any(|s| s.command == Command::Solenoid))
    {
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Électroaimant : il suit la bobine d'électrovanne qui désigne ce distributeur \
                 (propriétés de la bobine).",
            )
            .size(12.0)
            .color(pal.text_dim),
        );
    }
    if params.is_automatic() {
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Électroaimant, pilotage ou galet : pendant la simulation, le calcul manœuvre ce distributeur \
                 d'après ses signaux. Sans signal ni ressort, il garde sa position (mémoire) : \
                 un clic sur une case la change alors (commande manuelle auxiliaire).",
            )
            .size(12.0)
            .color(pal.text_dim),
        );
    }
    let roller = params.kind() == ComponentKind::LimitSwitch
        || params
            .controls()
            .is_some_and(|c| c.left.command == Command::Roller || c.right.command == Command::Roller);
    if let (true, Some(cam)) = (roller, params.cam_mut()) {
        section(ui, pal, "Galet (capteur de fin de course)");
        let name = |id: Option<ComponentId>| {
            id.and_then(|id| cylinders.iter().find(|c| c.0 == id))
                .map_or("aucun vérin".to_owned(), |c| c.1.clone())
        };
        let mut cylinder = cam.map(|c| c.cylinder);
        let mut extended = cam.is_some_and(|c| c.extended);
        let mut one_way = cam.is_some_and(|c| c.one_way);
        ui.horizontal(|ui| {
            ui.label("Actionné par");
            egui::ComboBox::from_id_salt("hp_came_verin")
                .width(120.0)
                .selected_text(name(cylinder))
                .show_ui(ui, |ui| {
                    *edited |= ui.selectable_value(&mut cylinder, None, "aucun vérin").changed();
                    for (id, tag) in cylinders {
                        *edited |= ui.selectable_value(&mut cylinder, Some(*id), tag).changed();
                    }
                });
        });
        ui.add_enabled_ui(cylinder.is_some(), |ui| {
            *edited |= ui.radio_value(&mut extended, false, "tige rentrée (a0)").changed();
            *edited |= ui.radio_value(&mut extended, true, "tige sortie (a1)").changed();
            *edited |= ui
                .checkbox(&mut one_way, "escamotable")
                .on_hover_text(
                    "Actionné seulement au passage de la tige qui va vers lui (impulsion), \
                     ni quand elle repart, ni à l'arrêt : lève un signal bloquant",
                )
                .changed();
        });
        *cam = cylinder.map(|cylinder| hydropneu_core::Cam {
            cylinder,
            extended,
            one_way,
        });
    }
    let Some(controls) = params.controls_mut() else { return };
    section(ui, pal, "Commandes");
    egui::Grid::new("hp_commandes")
        .num_columns(3)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            for (label, side) in [("Gauche", &mut controls.left), ("Droite", &mut controls.right)] {
                ui.label(label);
                egui::ComboBox::from_id_salt(("hp_commande", label))
                    .width(150.0)
                    .selected_text(side.command.label())
                    .show_ui(ui, |ui| {
                        for c in Command::ALL {
                            *edited |= ui.selectable_value(&mut side.command, c, c.label()).changed();
                        }
                    });
                *edited |= ui
                    .checkbox(&mut side.spring, "ressort")
                    .on_hover_text("Rappel par ressort vers la case de ce côté")
                    .changed();
                ui.end_row();
            }
        });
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

    #[test]
    fn pneumatic_values_use_the_service_unit_pressure() {
        let c = hydropneu_core::examples::pneumatique1();
        let id = |k| c.components.iter().find(|x| x.kind() == k).unwrap().id;
        let cylinder = derived(&c, id(ComponentKind::PneuDoubleActingCylinder));
        assert_eq!(
            cylinder[1],
            "Efforts théoriques sous 6,0 bar : sortie 483 N, rentrée 415 N"
        );
        let restrictor = derived(&c, id(ComponentKind::PneuFlowRestrictor));
        assert_eq!(restrictor[1], "Débit étranglé sous 6,0 bar : 84,2 L/min normaux");
        let c = hydropneu_core::examples::pneumatique3();
        let rollers: Vec<_> = c
            .components
            .iter()
            .filter(|x| x.params.cam().is_some())
            .map(|x| derived(&c, x.id).join(""))
            .collect();
        assert_eq!(
            rollers,
            [
                "Galet actionné par VDE1, tige rentrée (a0)",
                "Galet actionné par VDE1, tige sortie (a1)"
            ]
        );
    }
}
