//! Style d'HYDROPNEU sur egui, inspiré de SolidCraft : barre d'application à
//! onglets de documents, ruban à onglets et grosses icônes, panneaux en cartes
//! arrondies, thèmes sombre et clair.
//!
//! On reprend l'organisation de l'écran et les couleurs du thème « graphite »
//! de SolidCraft (MIT OR Apache-2.0), pas ses icônes (licence de marque) :
//! docs/CADRAGE.md §4.4. Le style ne s'applique qu'au contexte qu'on lui
//! donne : dans ELEXIA, il se limitera au module.

pub mod fonts;
pub mod theme;
pub mod widgets;

pub use theme::{Palette, ThemeKind};
