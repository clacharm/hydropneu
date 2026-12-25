//! Palettes et application au style egui.

use egui::{Color32, CornerRadius, FontId, Stroke, TextStyle, Visuals};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeKind {
    #[default]
    Dark,
    Light,
}

impl ThemeKind {
    pub fn toggled(self) -> Self {
        match self {
            ThemeKind::Dark => ThemeKind::Light,
            ThemeKind::Light => ThemeKind::Dark,
        }
    }
}

/// Couleurs de l'interface et du schéma.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub kind: ThemeKind,
    /// Fond de la barre d'application et des marges entre cartes.
    pub app_bar: Color32,
    /// Fond des cartes (ruban, navigateur).
    pub panel: Color32,
    /// Fond des contrôles et de l'onglet actif.
    pub control: Color32,
    pub canvas: Color32,
    pub grid: Color32,
    pub grid_major: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub hover: Color32,
    pub field: Color32,
    /// Trait des symboles.
    pub ink: Color32,
    /// Fil hors tension pendant la simulation.
    pub pipe: Color32,
    /// Liaisons à l'arrêt : huile, air, électricité.
    pub oil: Color32,
    pub air: Color32,
    pub wire: Color32,
    /// Liaisons mécaniques (arbres).
    pub shaft: Color32,
    pub error: Color32,
    pub ok: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

impl Palette {
    /// Sombre, d'après le thème « graphite » de SolidCraft.
    pub const fn dark() -> Self {
        Self {
            kind: ThemeKind::Dark,
            app_bar: hex(0x1c1e21),
            panel: hex(0x25272b),
            control: hex(0x303338),
            canvas: hex(0x202226),
            grid: hex(0x292b30),
            grid_major: hex(0x393c42),
            border: hex(0x484d55),
            text: hex(0xe0e2e5),
            text_dim: hex(0xa0a6b0),
            accent: hex(0x4aa3d8),
            accent_soft: hex(0x293c49),
            hover: hex(0x2d3f4c),
            field: hex(0x1c1e21),
            ink: hex(0xe0e2e5),
            pipe: hex(0xa0a6b0),
            oil: hex(0xe0876a),
            air: hex(0x5cc8b8),
            wire: hex(0xb79ae6),
            shaft: hex(0xdbb879),
            error: hex(0xed7777),
            ok: hex(0x83c69b),
        }
    }

    /// Clair, pour la projection en salle et l'impression.
    pub const fn light() -> Self {
        Self {
            kind: ThemeKind::Light,
            app_bar: hex(0xe4e7eb),
            panel: hex(0xf6f7f9),
            control: hex(0xffffff),
            canvas: hex(0xffffff),
            grid: hex(0xeef0f3),
            grid_major: hex(0xdde1e6),
            border: hex(0xc9ced6),
            text: hex(0x1d2025),
            text_dim: hex(0x5d6470),
            accent: hex(0x1f78b4),
            accent_soft: hex(0xd6e8f5),
            hover: hex(0xe3eef8),
            field: hex(0xffffff),
            ink: hex(0x1d2025),
            pipe: hex(0x4a5260),
            oil: hex(0xa8452f),
            air: hex(0x0f7f76),
            wire: hex(0x7a4fc0),
            shaft: hex(0xa8741a),
            error: hex(0xc0392b),
            ok: hex(0x2e8b57),
        }
    }

    pub const fn of(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Dark => Self::dark(),
            ThemeKind::Light => Self::light(),
        }
    }

    /// Applique la palette, les arrondis, les espacements et les tailles de texte.
    pub fn apply(&self, ctx: &egui::Context) {
        let mut v = match self.kind {
            ThemeKind::Dark => Visuals::dark(),
            ThemeKind::Light => Visuals::light(),
        };
        v.panel_fill = self.panel;
        v.window_fill = self.panel;
        v.window_stroke = Stroke::new(1.0_f32, self.border);
        v.extreme_bg_color = self.field;
        v.faint_bg_color = self.control;
        v.hyperlink_color = self.accent;
        v.selection.bg_fill = self.accent_soft;
        v.selection.stroke = Stroke::new(1.0_f32, self.accent);
        v.window_corner_radius = CornerRadius::same(8);
        v.menu_corner_radius = CornerRadius::same(8);

        let w = &mut v.widgets;
        w.noninteractive.bg_fill = self.panel;
        w.noninteractive.weak_bg_fill = self.panel;
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        w.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text);
        w.inactive.bg_fill = self.control;
        w.inactive.weak_bg_fill = self.control;
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.fg_stroke = Stroke::new(1.0_f32, self.text);
        w.hovered.bg_fill = self.hover;
        w.hovered.weak_bg_fill = self.hover;
        w.hovered.bg_stroke = Stroke::new(1.0_f32, self.border);
        w.hovered.fg_stroke = Stroke::new(1.5_f32, self.text);
        w.active.bg_fill = self.accent_soft;
        w.active.weak_bg_fill = self.accent_soft;
        w.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        w.active.fg_stroke = Stroke::new(1.5_f32, self.text);
        w.open.bg_fill = self.control;
        w.open.weak_bg_fill = self.control;
        for state in [
            &mut w.noninteractive,
            &mut w.inactive,
            &mut w.hovered,
            &mut w.active,
            &mut w.open,
        ] {
            state.corner_radius = CornerRadius::same(6);
        }
        ctx.set_visuals(v);

        ctx.style_mut(|style| {
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(10.0, 5.0);
            style.spacing.interact_size.y = 26.0;
            style.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
            style.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
            style.text_styles.insert(TextStyle::Heading, FontId::proportional(17.0));
            style.text_styles.insert(TextStyle::Small, FontId::proportional(11.5));
            style.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));
        });
    }
}
