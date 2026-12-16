//! Panneau des courbes : une bande par unité (pression, débit, position,
//! vitesse…) sur un axe du temps commun, une case par voie, curseur de
//! lecture au survol, export CSV.

use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui};
use hydropneu_ui::widgets::bar_button;
use hydropneu_ui::{Palette, ThemeKind};

use crate::recording::{Recording, Unit, Window};
use crate::simulation::fr;

/// Demande du panneau à l'application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    ExportCsv,
    Close,
}

/// Couleurs des voies, dans un ordre fixe (rang de la voie dans son unité) :
/// palette catégorielle validée pour le daltonisme, réglée pour chaque thème.
const SERIES_LIGHT: [u32; 8] = [
    0x257de0, 0xf47230, 0x00b894, 0xf2a600, 0xee7fac, 0x008a17, 0x6a4ce2, 0xec4647,
];
const SERIES_DARK: [u32; 8] = [
    0x338ced, 0xe76624, 0x00a888, 0xd28e05, 0xe24d8b, 0x0aac23, 0x9887ef, 0xeb6263,
];

pub fn series_color(pal: &Palette, slot: usize) -> Color32 {
    let table = match pal.kind {
        ThemeKind::Dark => SERIES_DARK,
        ThemeKind::Light => SERIES_LIGHT,
    };
    let rgb = table[slot % table.len()];
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Marges de la zone tracée (px).
const AXIS_LEFT: f32 = 58.0;
const AXIS_BOTTOM: f32 = 22.0;
const STRIP_GAP: f32 = 14.0;
const LIST_WIDTH: f32 = 220.0;

pub fn show(ui: &mut Ui, pal: &Palette, rec: Option<&mut Recording>, running: bool) -> Option<PanelAction> {
    let mut action = None;
    let has_data = rec.as_ref().is_some_and(|r| !r.is_empty() && !r.channels.is_empty());
    let mut rec = rec;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Courbes").strong().size(14.0));
        if let Some(r) = rec.as_deref() {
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
            if ui
                .add_enabled(has_data, egui::Button::new("Exporter en CSV…"))
                .on_hover_text("Toutes les voies, une ligne par échantillon : à ouvrir dans un tableur")
                .clicked()
            {
                action = Some(PanelAction::ExportCsv);
            }
            if let Some(r) = rec.as_deref_mut() {
                ui.add_space(8.0);
                for w in Window::ALL.iter().rev() {
                    if ui.selectable_label(r.window == *w, w.label()).clicked() {
                        r.window = *w;
                    }
                }
                ui.label(RichText::new("Durée affichée").size(12.5).color(pal.text_dim));
            }
        });
    });
    ui.add_space(4.0);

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

    ui.horizontal_top(|ui| {
        let height = ui.available_height();
        ui.allocate_ui_with_layout(
            vec2(LIST_WIDTH, height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("hp_voies")
                    .auto_shrink([false, false])
                    .show(ui, |ui| channel_list(ui, pal, rec));
            },
        );
        ui.add_space(6.0);
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        plot(ui, pal, rec, rect, resp.hover_pos());
    });
    action
}

fn hint(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.centered_and_justified(|ui| {
        ui.label(RichText::new(text).color(pal.text_dim));
    });
}

/// Liste des voies par unité : case à cocher, trait de couleur, valeur actuelle.
fn channel_list(ui: &mut Ui, pal: &Palette, rec: &mut Recording) {
    for unit in Unit::ALL {
        if !rec.channels.iter().any(|c| c.unit() == unit) {
            continue;
        }
        ui.label(
            RichText::new(format!("{} ({})", unit.quantity(), unit.symbol()))
                .size(12.0)
                .strong()
                .color(pal.text_dim),
        );
        for i in 0..rec.channels.len() {
            if rec.channels[i].unit() != unit {
                continue;
            }
            let last = rec.last(i);
            let ch = &mut rec.channels[i];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.checkbox(&mut ch.shown, "");
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 12.0), Sense::hover());
                ui.painter().line_segment(
                    [r.left_center(), r.right_center()],
                    Stroke::new(2.5_f32, series_color(pal, ch.slot)),
                );
                ui.label(RichText::new(ch.label()).size(12.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let text = last.map_or("—".to_owned(), |v| fr(v, unit.decimals()));
                    ui.label(RichText::new(text).monospace().size(12.0).color(pal.text_dim));
                });
            });
        }
        ui.add_space(4.0);
    }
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

/// Plage de temps affichée.
fn time_range(rec: &Recording) -> (f64, f64) {
    let d = rec.duration();
    match rec.window {
        Window::All => (0.0, d.max(5.0)),
        Window::Last(w) => {
            let t1 = d.max(w);
            (t1 - w, t1)
        }
    }
}

/// Plage verticale d'une bande : les valeurs visibles et zéro, arrondies à
/// la graduation.
fn value_range(rec: &Recording, unit: Unit, from: usize, intervals: f64) -> (f64, f64, f64) {
    let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
    for (ch, series) in rec.channels.iter().zip(&rec.values) {
        if ch.shown && ch.unit() == unit {
            for v in series[from..].iter().filter(|v| v.is_finite()) {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
        }
    }
    if hi - lo < 1e-6 {
        hi = lo + 1.0;
    }
    let step = nice_step(hi - lo, intervals);
    ((lo / step).floor() * step, (hi / step).ceil() * step, step)
}

fn plot(ui: &Ui, pal: &Palette, rec: &Recording, rect: Rect, hover: Option<Pos2>) {
    let painter = ui.painter_at(rect);
    let units: Vec<Unit> = Unit::ALL
        .into_iter()
        .filter(|u| rec.channels.iter().any(|c| c.shown && c.unit() == *u))
        .collect();
    if units.is_empty() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Cocher une voie pour tracer sa courbe.",
            FontId::proportional(13.0),
            pal.text_dim,
        );
        return;
    }
    let (t0, t1) = time_range(rec);
    let from = rec.times.partition_point(|t| *t < t0);
    let left = rect.left() + AXIS_LEFT;
    let right = rect.right() - 10.0;
    let x_of = |t: f64| left + ((t - t0) / (t1 - t0)) as f32 * (right - left);
    let n = units.len() as f32;
    let strip_h = ((rect.height() - AXIS_BOTTOM - STRIP_GAP * (n - 1.0)) / n).max(30.0);
    let small = FontId::proportional(11.0);

    // Instant lu par le curseur : l'échantillon le plus proche.
    let cursor = hover
        .filter(|p| p.x >= left && p.x <= right && p.y <= rect.bottom() - AXIS_BOTTOM)
        .and_then(|p| rec.index_at(t0 + f64::from((p.x - left) / (right - left)) * (t1 - t0)))
        .filter(|i| *i >= from);

    let t_step = nice_step(t1 - t0, ((right - left) / 90.0).max(2.0) as f64);
    let mut strips = Vec::new();
    for (k, unit) in units.iter().enumerate() {
        let top = rect.top() + k as f32 * (strip_h + STRIP_GAP);
        let area = Rect::from_min_max(pos2(left, top), pos2(right, top + strip_h));
        // Une graduation pour 26 px de hauteur au plus, quatre au plus.
        let (lo, hi, step) = value_range(rec, *unit, from, f64::from((strip_h / 26.0).clamp(1.0, 4.0)));
        let y_of = move |v: f64| area.bottom() - ((v - lo) / (hi - lo)) as f32 * area.height();
        painter.rect_filled(area, CornerRadius::same(4), pal.canvas);

        // Grille et graduations.
        let decimals = step_decimals(step);
        let mut v = lo;
        while v <= hi + step * 0.5 {
            let y = y_of(v);
            let color = if v.abs() < step * 1e-6 {
                pal.grid_major
            } else {
                pal.grid
            };
            painter.line_segment(
                [pos2(area.left(), y), pos2(area.right(), y)],
                Stroke::new(1.0_f32, color),
            );
            // Dans la hauteur de la bande : pas de chevauchement avec la voisine.
            painter.text(
                pos2(left - 6.0, y.clamp(area.top() + 6.0, area.bottom() - 6.0)),
                Align2::RIGHT_CENTER,
                fr(v, decimals),
                small.clone(),
                pal.text_dim,
            );
            v += step;
        }
        let mut t = (t0 / t_step).ceil() * t_step;
        while t <= t1 + 1e-9 {
            let x = x_of(t);
            painter.line_segment(
                [pos2(x, area.top()), pos2(x, area.bottom())],
                Stroke::new(1.0_f32, pal.grid),
            );
            t += t_step;
        }

        // Courbes, découpées à la bande.
        let clip = painter.with_clip_rect(area.expand(1.0));
        for (ch, series) in rec.channels.iter().zip(&rec.values) {
            if ch.shown && ch.unit() == *unit {
                let color = series_color(pal, ch.slot);
                for line in polylines(&rec.times[from..], &series[from..], &x_of, &y_of) {
                    clip.add(Shape::line(line, Stroke::new(2.0_f32, color)));
                }
            }
        }
        painter.rect_stroke(
            area,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, pal.border),
            egui::StrokeKind::Inside,
        );

        // Titre de la bande, dans l'angle.
        let title = painter.layout_no_wrap(
            format!("{} ({})", unit.quantity(), unit.symbol()),
            FontId::proportional(11.5),
            pal.text_dim,
        );
        let at = area.left_top() + vec2(6.0, 4.0);
        painter.rect_filled(
            Rect::from_min_size(at - vec2(3.0, 1.0), title.size() + vec2(6.0, 2.0)),
            CornerRadius::same(3),
            pal.canvas.gamma_multiply(0.9),
        );
        painter.galley(at, title, pal.text_dim);
        strips.push((*unit, area, y_of));
    }

    // Axe du temps, sous la dernière bande.
    let axis_y = rect.top() + n * strip_h + (n - 1.0) * STRIP_GAP + 4.0;
    let decimals = step_decimals(t_step);
    let mut t = (t0 / t_step).ceil() * t_step;
    // La dernière graduation laisse la place à « t (s) ».
    while t <= t1 + 1e-9 && x_of(t) < right - 40.0 {
        painter.text(
            pos2(x_of(t), axis_y),
            Align2::CENTER_TOP,
            fr(t, decimals),
            small.clone(),
            pal.text_dim,
        );
        t += t_step;
    }
    painter.text(
        pos2(right, axis_y),
        Align2::RIGHT_TOP,
        "t (s)",
        small.clone(),
        pal.text_dim,
    );

    // Curseur de lecture : trait vertical commun, valeurs de chaque bande.
    let Some(i) = cursor else { return };
    let x = x_of(rec.times[i]);
    let bottom = strips.last().map_or(rect.bottom(), |s| s.1.bottom());
    painter.line_segment(
        [pos2(x, rect.top()), pos2(x, bottom)],
        Stroke::new(1.0_f32, pal.text_dim),
    );
    let label = painter.layout_no_wrap(format!("t = {} s", fr(rec.times[i], 2)), small.clone(), pal.text);
    let r = Rect::from_center_size(
        pos2(x.clamp(left + 30.0, right - 30.0), axis_y + label.size().y / 2.0),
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

    for (unit, area, y_of) in strips {
        let mut rows = Vec::new();
        for (ch, series) in rec.channels.iter().zip(&rec.values) {
            if !(ch.shown && ch.unit() == unit) {
                continue;
            }
            let v = series[i];
            if !v.is_finite() {
                continue;
            }
            let color = series_color(pal, ch.slot);
            let at = pos2(x, y_of(v).clamp(area.top(), area.bottom()));
            painter.circle(at, 4.0, color, Stroke::new(2.0_f32, pal.canvas));
            rows.push((
                color,
                format!("{}  {} {}", ch.label(), fr(v, unit.decimals()), unit.symbol()),
            ));
        }
        bubble(&painter, pal, area, x, &rows);
    }
}

/// Bulle des valeurs lues par le curseur, à côté du trait.
fn bubble(painter: &egui::Painter, pal: &Palette, area: Rect, x: f32, rows: &[(Color32, String)]) {
    if rows.is_empty() {
        return;
    }
    let font = FontId::proportional(12.0);
    let galleys: Vec<_> = rows
        .iter()
        .map(|(_, t)| painter.layout_no_wrap(t.clone(), font.clone(), pal.text))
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
    for (k, ((color, _), g)) in rows.iter().zip(galleys).enumerate() {
        let y = r.top() + 4.0 + line_h * k as f32 + line_h / 2.0;
        painter.line_segment(
            [pos2(r.left() + 8.0, y), pos2(r.left() + 20.0, y)],
            Stroke::new(2.5_f32, *color),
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
}
