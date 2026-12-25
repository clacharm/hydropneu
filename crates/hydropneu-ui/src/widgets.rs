//! Éléments d'interface dessinés à la main : onglets, boutons du ruban, cartes.

use egui::{pos2, vec2, Align2, CornerRadius, FontId, Frame, Margin, Painter, Rect, Response, Sense, Stroke, Ui};

use crate::theme::Palette;

/// Carte arrondie (navigateur, ruban, propriétés).
pub fn card(pal: &Palette) -> Frame {
    Frame::new()
        .fill(pal.panel)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
}

/// Ce que l'utilisateur a fait sur un onglet de document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAction {
    None,
    Select,
    Close,
}

/// Onglet de document dans la barre d'application.
pub fn doc_tab(ui: &mut Ui, pal: &Palette, title: &str, active: bool, dirty: bool) -> TabAction {
    let font = FontId::proportional(14.5);
    let text = if dirty {
        format!("{title} •")
    } else {
        title.to_owned()
    };
    let galley = ui.painter().layout_no_wrap(text, font, pal.text);
    let size = vec2(galley.size().x + 14.0 + 26.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let close_rect = Rect::from_center_size(pos2(rect.right() - 15.0, rect.center().y), vec2(18.0, 18.0));
    let close = ui.interact(close_rect, resp.id.with("fermer"), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if active {
            p.rect_filled(rect, CornerRadius::same(7), pal.control);
        } else if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(7), pal.hover);
        }
        let text_color = if active { pal.text } else { pal.text_dim };
        p.galley(
            pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0),
            galley,
            text_color,
        );
        if close.hovered() {
            p.rect_filled(close_rect, CornerRadius::same(4), pal.hover);
        }
        p.text(
            close_rect.center(),
            Align2::CENTER_CENTER,
            "×",
            FontId::proportional(15.0),
            pal.text_dim,
        );
    }
    if close.clicked() {
        TabAction::Close
    } else if resp.clicked() {
        TabAction::Select
    } else {
        TabAction::None
    }
}

/// Bouton plat d'une barre (icône texte), avec bulle d'aide.
pub fn bar_button(ui: &mut Ui, pal: &Palette, glyph: &str, tip: &str, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if enabled && resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(6), pal.hover);
        }
        let color = if enabled { pal.text } else { pal.border };
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(17.0),
            color,
        );
    }
    let resp = resp.on_hover_text(tip);
    if enabled {
        resp
    } else {
        // Un bouton inactif ne doit pas déclencher d'action.
        ui.interact(rect, resp.id.with("inactif"), Sense::hover())
    }
}

/// Onglet du ruban (« Schéma », « Simulation »…).
pub fn ribbon_tab(ui: &mut Ui, pal: &Palette, label: &str, selected: bool) -> Response {
    let font = FontId::proportional(15.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, if selected { pal.accent } else { pal.text });
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(24.0, 12.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, CornerRadius::same(6), pal.accent_soft);
        } else if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(6), pal.hover);
        }
        p.galley(rect.min + vec2(12.0, 6.0), galley, pal.text);
    }
    resp
}

/// Gros bouton du ruban : icône dessinée par l'appelant, libellé dessous.
pub fn ribbon_button(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    enabled: bool,
    paint_icon: impl FnOnce(&Painter, Rect),
) -> Response {
    // Au plus juste, sans couper le libellé.
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(12.5), pal.text);
    let size = vec2((text.size().x + 6.0).max(70.0), 70.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let p = ui.painter().with_clip_rect(rect);
        if enabled && resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(7), pal.hover);
        }
        // Large : les symboles en longueur (distributeurs) restent lisibles.
        let icon = Rect::from_center_size(pos2(rect.center().x, rect.top() + 21.0), vec2(64.0, 30.0));
        paint_icon(&p, icon);
        let color = if enabled { pal.text } else { pal.text_dim };
        for (i, line) in label.lines().enumerate() {
            p.text(
                pos2(rect.center().x, rect.top() + 41.0 + 13.0 * i as f32),
                Align2::CENTER_TOP,
                line,
                FontId::proportional(12.5),
                color,
            );
        }
    }
    resp
}

/// Libellé de groupe du ruban, sous les boutons.
pub fn group_label(ui: &mut Ui, pal: &Palette, label: &str) {
    ui.label(egui::RichText::new(label).size(12.5).color(pal.text_dim));
}

/// Séparateur vertical entre groupes du ruban.
pub fn vertical_rule(ui: &mut Ui, pal: &Palette, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, height), Sense::hover());
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        Stroke::new(1.0_f32, pal.border),
    );
}

/// En-tête d'une carte (« Navigateur », « Propriétés »).
pub fn card_header(ui: &mut Ui, pal: &Palette, title: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
        for dy in [-5.0, 0.0, 5.0] {
            for dx in [-2.5, 2.5] {
                ui.painter()
                    .circle_filled(rect.center() + vec2(dx, dy), 1.3, pal.text_dim);
            }
        }
        ui.label(egui::RichText::new(title).size(16.0).strong().color(pal.text));
    });
}
