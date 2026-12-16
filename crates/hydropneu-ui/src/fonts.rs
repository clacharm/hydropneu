//! Polices IBM Plex Sans et Plex Mono (SIL OFL 1.1, textes de licence dans
//! `fonts/*/OFL.txt`), placées devant les polices d'egui, qui restent en
//! secours pour les symboles et émojis.
//!
//! Les polices d'un contexte egui sont communes à toute l'application : dans
//! ELEXIA, le lanceur garde les siennes (`common-fonts`) et n'appelle pas
//! [`install`].

use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

pub const PLEX_SANS: &[u8] = include_bytes!("../fonts/ibm-plex-sans/IBMPlexSans-Variable.ttf");
pub const PLEX_MONO: &[u8] = include_bytes!("../fonts/ibm-plex-mono/IBMPlexMono-Regular.ttf");

/// Définitions : Plex d'abord, polices par défaut d'egui ensuite.
pub fn definitions() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    defs.font_data
        .insert("plex-sans".to_owned(), Arc::new(FontData::from_static(PLEX_SANS)));
    defs.font_data
        .insert("plex-mono".to_owned(), Arc::new(FontData::from_static(PLEX_MONO)));
    for (family, name) in [
        (FontFamily::Proportional, "plex-sans"),
        (FontFamily::Monospace, "plex-mono"),
    ] {
        defs.families.entry(family).or_default().insert(0, name.to_owned());
    }
    defs
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(definitions());
}
