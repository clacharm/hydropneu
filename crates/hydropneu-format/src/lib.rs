//! Fichiers de circuit d'HYDROPNEU.
//!
//! Format `.hpn` : JSON lisible et comparable sous git, avec un en-tête
//! `module` / `version` comme les fichiers `.elx-*` d'ELEXIA. Le module
//! [`hplus`] importe les montages `.h+p` du logiciel d'origine.

pub mod hplus;

use std::fmt;

use hydropneu_core::Circuit;
use serde::{Deserialize, Serialize};

pub const MODULE: &str = "hydropneu";
pub const VERSION: u32 = 1;
pub const EXTENSION: &str = "hpn";

#[derive(Serialize, Deserialize)]
struct HpnFile {
    module: String,
    version: u32,
    circuit: Circuit,
}

#[derive(Debug)]
pub enum FormatError {
    Json(serde_json::Error),
    WrongModule(String),
    TooRecent(u32),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::Json(e) => write!(f, "fichier illisible : {e}"),
            FormatError::WrongModule(m) => write!(f, "ce fichier est un document du module « {m} »"),
            FormatError::TooRecent(v) => write!(
                f,
                "fichier en version {v}, plus récente que ce logiciel (version {VERSION}) : mettre à jour HYDROPNEU"
            ),
        }
    }
}

impl std::error::Error for FormatError {}

impl From<serde_json::Error> for FormatError {
    fn from(e: serde_json::Error) -> Self {
        FormatError::Json(e)
    }
}

/// Écrit un circuit au format `.hpn`.
pub fn to_string(circuit: &Circuit) -> Result<String, FormatError> {
    let file = HpnFile {
        module: MODULE.to_owned(),
        version: VERSION,
        circuit: circuit.clone(),
    };
    Ok(serde_json::to_string_pretty(&file)?)
}

/// Lit un circuit au format `.hpn`.
pub fn from_str(text: &str) -> Result<Circuit, FormatError> {
    let mut file: HpnFile = serde_json::from_str(text)?;
    if file.module != MODULE {
        return Err(FormatError::WrongModule(file.module));
    }
    if file.version > VERSION {
        return Err(FormatError::TooRecent(file.version));
    }
    file.circuit.sort_load_curves();
    Ok(file.circuit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydropneu_core::examples::montage1;

    #[test]
    fn round_trip_montage1() {
        let c = montage1();
        let text = to_string(&c).unwrap();
        assert!(text.contains("\"module\": \"hydropneu\""));
        assert!(text.contains("\"type\": \"fixed_pump\""));
        assert_eq!(from_str(&text).unwrap(), c);
    }

    #[test]
    fn load_curves_are_sorted() {
        use hydropneu_core::{GridPos, LoadLaw, Params};
        let mut c = montage1();
        let id = c.add(
            Params::Load {
                cylinder: None,
                law: LoadLaw::Curve {
                    points: vec![[100.0, 3.0], [-5.0, 1.0], [50.0, 2.0]],
                },
            },
            GridPos::new(0, 0),
        );
        let back = from_str(&to_string(&c).unwrap()).unwrap();
        let Params::Load { law, .. } = &back.component(id).unwrap().params else {
            panic!("charge");
        };
        let points = vec![[0.0, 1.0], [50.0, 2.0], [100.0, 3.0]];
        assert_eq!(law, &LoadLaw::Curve { points });
    }

    #[test]
    fn calculation_settings_are_saved_only_when_changed() {
        let mut c = montage1();
        assert!(!to_string(&c).unwrap().contains("settings"));
        c.settings.valve_section_mm2 = 35.0;
        let text = to_string(&c).unwrap();
        assert!(text.contains("\"valve_section_mm2\": 35.0"));
        assert_eq!(from_str(&text).unwrap(), c);
    }

    #[test]
    fn rejects_other_modules_and_newer_versions() {
        let text = to_string(&montage1()).unwrap();
        let other = text.replace("\"hydropneu\"", "\"elen\"");
        assert!(matches!(from_str(&other), Err(FormatError::WrongModule(m)) if m == "elen"));
        let newer = text.replace("\"version\": 1", "\"version\": 99");
        assert!(matches!(from_str(&newer), Err(FormatError::TooRecent(99))));
    }

    #[test]
    fn rejects_garbage() {
        assert!(matches!(from_str("pas du json"), Err(FormatError::Json(_))));
    }
}
