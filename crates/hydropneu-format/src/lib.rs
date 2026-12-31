//! Fichiers de circuit d'HYDROPNEU.
//!
//! Format `.hpn` : JSON lisible et comparable sous git, avec un en-tête
//! `module` / `version` comme les fichiers `.elx-*` d'ELEXIA. Le module
//! [`hplus`] importe les montages `.h+p` du logiciel d'origine.

pub mod hplus;

use std::fmt;

use hydropneu_core::{Circuit, Workspace};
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
    /// Montage HYDROPNEU bien formé, mais avec un élément que ce logiciel ne
    /// connaît pas.
    Unknown(serde_json::Error),
    /// Espace de travail que ce logiciel ne connaît pas.
    UnknownWorkspace(String),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::Json(e) => write!(f, "fichier abîmé, ou qui n'est pas un montage HYDROPNEU ({e})"),
            FormatError::WrongModule(m) => write!(f, "ce fichier est un document du module « {m} »"),
            FormatError::TooRecent(v) => write!(
                f,
                "fichier en version {v}, plus récente que ce logiciel (version {VERSION}) : mettre à jour HYDROPNEU"
            ),
            FormatError::Unknown(e) => write!(
                f,
                "montage qui contient un élément inconnu de ce logiciel, sans doute d'une version plus récente : mettre à jour HYDROPNEU ({e})"
            ),
            FormatError::UnknownWorkspace(w) => write!(
                f,
                "espace de travail « {w} » inconnu : le fichier vient sans doute d'une version plus récente, mettre à jour HYDROPNEU"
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
    let mut file: HpnFile = serde_json::from_str(text).map_err(|e| explain(text, e))?;
    if file.module != MODULE {
        return Err(FormatError::WrongModule(file.module));
    }
    if file.version > VERSION {
        return Err(FormatError::TooRecent(file.version));
    }
    file.circuit.sort_load_curves();
    Ok(file.circuit)
}

/// Cause d'un refus : un autre module ou une version plus récente n'ont pas la
/// même structure, et l'erreur de lecture ne le dirait pas.
fn explain(text: &str, error: serde_json::Error) -> FormatError {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return error.into();
    };
    if let Some(m) = v["module"].as_str().filter(|m| *m != MODULE) {
        return FormatError::WrongModule(m.to_owned());
    }
    if let Some(n) = v["version"].as_u64().filter(|n| *n > u64::from(VERSION)) {
        return FormatError::TooRecent(u32::try_from(n).unwrap_or(u32::MAX));
    }
    let workspace = &v["circuit"]["workspace"];
    match workspace.as_str() {
        Some(w) if Workspace::deserialize(workspace).is_err() => FormatError::UnknownWorkspace(w.to_owned()),
        _ if v["module"] == MODULE => FormatError::Unknown(error),
        _ => error.into(),
    }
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

    /// Un fichier d'avant les relais temporisés : même contenu, et le même
    /// texte une fois réécrit.
    #[test]
    fn older_relays_reopen_unchanged() {
        use hydropneu_core::{ComponentId, Params};
        let text = r#"{
  "module": "hydropneu",
  "version": 1,
  "circuit": {
    "name": "Relais",
    "components": [
      {
        "id": 1,
        "tag": "K1",
        "pos": {
          "x": 0,
          "y": 0
        },
        "params": {
          "type": "relay_coil"
        }
      },
      {
        "id": 2,
        "tag": "K1.1",
        "pos": {
          "x": 8,
          "y": 0
        },
        "params": {
          "type": "relay_contact",
          "relay": 1,
          "normally_open": true
        }
      }
    ],
    "connections": []
  }
}"#;
        let c = from_str(text).unwrap();
        assert_eq!(c.components[0].params, Params::RelayCoil);
        assert_eq!(
            c.components[1].params,
            Params::RelayContact {
                relay: Some(ComponentId(1)),
                normally_open: true
            }
        );
        let value = |t: &str| serde_json::from_str::<serde_json::Value>(t).unwrap();
        let (old, new) = (value(text), value(&to_string(&c).unwrap()));
        assert_eq!(
            new["circuit"]["components"][0]["params"],
            old["circuit"]["components"][0]["params"]
        );
        assert_eq!(
            new["circuit"]["components"][1]["params"],
            old["circuit"]["components"][1]["params"]
        );
        assert_eq!(new["version"], old["version"]);
    }

    #[test]
    fn timers_are_saved() {
        use hydropneu_core::{GridPos, Params, TimerMode};
        let mut c = hydropneu_core::examples::electrohydraulique5();
        c.add(
            Params::TimerCoil {
                mode: TimerMode::OffDelay,
                delay_s: 0.75,
            },
            GridPos::new(0, 0),
        );
        let text = to_string(&c).unwrap();
        assert!(text.contains("\"type\": \"timer_coil\""));
        assert!(text.contains("\"mode\": \"on_delay\"") && text.contains("\"mode\": \"off_delay\""));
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

    /// Chaque espace de travail revient du fichier ; l'hydraulique en est omis,
    /// comme avant, et un ancien fichier garde le sien.
    #[test]
    fn workspaces_survive_the_file() {
        for w in Workspace::ALL {
            let mut c = montage1();
            c.workspace = w;
            let text = to_string(&c).unwrap();
            assert_eq!(text.contains("\"workspace\""), w != Workspace::Hydraulic, "{w:?}");
            assert_eq!(from_str(&text).unwrap(), c, "{w:?}");
        }
        let old = |field: &str| {
            let text = format!(
                r#"{{"module":"hydropneu","version":1,"circuit":{{"name":"ancien","components":[],"connections":[]{field}}}}}"#
            );
            from_str(&text).unwrap().workspace
        };
        assert_eq!(old(""), Workspace::Hydraulic);
        assert_eq!(old(r#","workspace":"pneumatic""#), Workspace::Pneumatic);
    }

    #[test]
    fn an_unknown_workspace_is_named() {
        let mut c = montage1();
        c.workspace = Workspace::ElectroHydraulic;
        let text = to_string(&c).unwrap().replace("electro_hydraulic", "thermal");
        let e = from_str(&text).unwrap_err();
        assert!(matches!(&e, FormatError::UnknownWorkspace(w) if w == "thermal"), "{e}");
        assert!(e.to_string().contains("mettre à jour HYDROPNEU"), "{e}");
        // Une version plus récente se dit telle, même si sa structure a changé.
        let newer = text.replace("\"version\": 1", "\"version\": 2");
        assert!(matches!(from_str(&newer), Err(FormatError::TooRecent(2))));
        let other = text.replace("\"hydropneu\"", "\"elen\"");
        assert!(matches!(from_str(&other), Err(FormatError::WrongModule(m)) if m == "elen"));
    }

    #[test]
    fn an_unknown_component_is_not_called_damaged() {
        let text = to_string(&montage1()).unwrap().replace("fixed_pump", "servo_pump");
        let e = from_str(&text).unwrap_err();
        assert!(matches!(e, FormatError::Unknown(_)), "{e}");
        assert!(e.to_string().contains("servo_pump"), "{e}");
    }

    #[test]
    fn rejects_garbage() {
        assert!(matches!(from_str("pas du json"), Err(FormatError::Json(_))));
    }
}
