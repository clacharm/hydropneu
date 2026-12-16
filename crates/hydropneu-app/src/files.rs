//! Fichiers : ouvrir (.hpn, .h+p), enregistrer (.hpn), exporter (.svg).
//!
//! Même principe que `common-files` d'ELEXIA, qui le remplacera à
//! l'intégration : sélecteurs du système en natif (rfd 0.15) ; dans le
//! navigateur, ouvrir c'est téléverser (lecture asynchrone, résultat déposé
//! dans une [`Inbox`] relevée à chaque image) et enregistrer c'est télécharger.

use std::path::Path;
use std::sync::{Arc, Mutex};

use hydropneu_core::Circuit;
use hydropneu_format::hplus;

/// Fichier choisi ou déposé : nom (sans dossier) et contenu.
pub struct Picked {
    pub name: String,
    pub bytes: Vec<u8>,
    /// Chemin complet, en natif seulement.
    pub path: Option<std::path::PathBuf>,
}

/// Fichiers arrivés en tâche de fond (navigateur), relevés à chaque image.
#[derive(Clone, Default)]
pub struct Inbox(Arc<Mutex<Vec<Result<Picked, String>>>>);

impl Inbox {
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn put(&self, item: Result<Picked, String>) {
        if let Ok(mut v) = self.0.lock() {
            v.push(item);
        }
    }

    pub fn take(&self) -> Vec<Result<Picked, String>> {
        self.0.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
    }
}

/// Montage lu, et ce que l'import n'a pas pu reprendre.
pub struct Loaded {
    pub circuit: Circuit,
    pub notes: Vec<String>,
    /// Vrai pour un montage Hydro+Pneu : à enregistrer en .hpn.
    pub imported: bool,
}

fn stem(name: &str) -> String {
    Path::new(name)
        .file_stem()
        .map_or_else(|| "Montage".to_owned(), |s| s.to_string_lossy().into_owned())
}

/// Lit un montage d'après son contenu : HYDROPNEU (.hpn) ou Hydro+Pneu (.h+p).
pub fn load(name: &str, bytes: &[u8]) -> Result<Loaded, String> {
    if bytes.starts_with(b"Hydro+Pneu") {
        let imp = hplus::import(&hplus::decode(bytes), &stem(name)).map_err(|e| e.to_string())?;
        return Ok(Loaded {
            circuit: imp.circuit,
            notes: imp.notes,
            imported: true,
        });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{name} : ni un montage HYDROPNEU ni un Hydro+Pneu"))?;
    if !text.trim_start().starts_with('{') {
        return Err(format!("{name} : ni un montage HYDROPNEU ni un Hydro+Pneu"));
    }
    let circuit = hydropneu_format::from_str(text).map_err(|e| format!("{name} : {e}"))?;
    Ok(Loaded {
        circuit,
        notes: Vec::new(),
        imported: false,
    })
}

/// Extension reconnue à l'ouverture.
pub fn is_montage(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".hpn") || lower.ends_with(".h+p")
}

#[cfg(target_arch = "wasm32")]
const ACCEPT: &str = ".hpn,.h+p";

/// « Ouvrir… ». En natif, rend le fichier choisi ; dans le navigateur, il
/// arrive plus tard dans `inbox`.
#[cfg(not(target_arch = "wasm32"))]
pub fn pick_open(_inbox: &Inbox) -> Option<Result<Picked, String>> {
    let path = rfd::FileDialog::new()
        .add_filter("Montages (.hpn, .h+p)", &["hpn", "h+p"])
        .add_filter("HYDROPNEU (.hpn)", &["hpn"])
        .add_filter("Hydro+Pneu (.h+p)", &["h+p"])
        .pick_file()?;
    Some(read_path(&path))
}

#[cfg(target_arch = "wasm32")]
pub fn pick_open(inbox: &Inbox) -> Option<Result<Picked, String>> {
    web::pick(ACCEPT, inbox.clone()).err().map(Err)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn read_path(path: &Path) -> Result<Picked, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{} : {e}", path.display()))?;
    Ok(Picked {
        name: path
            .file_name()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
        bytes,
        path: Some(path.to_path_buf()),
    })
}

/// Écrit `bytes` : au chemin connu, ou à celui choisi (natif) ; téléchargement
/// sous `file_name` (navigateur). Rend le chemin écrit, `None` si annulé.
#[cfg(not(target_arch = "wasm32"))]
pub fn save(
    known: Option<&Path>,
    file_name: &str,
    filter: (&str, &str),
    bytes: &[u8],
) -> Result<Option<std::path::PathBuf>, String> {
    let path = match known {
        Some(p) => p.to_path_buf(),
        None => {
            let Some(mut p) = rfd::FileDialog::new()
                .set_file_name(file_name)
                .add_filter(filter.0, &[filter.1])
                .save_file()
            else {
                return Ok(None);
            };
            if p.extension().is_none_or(|e| e != filter.1) {
                p.set_extension(filter.1);
            }
            p
        }
    };
    std::fs::write(&path, bytes).map_err(|e| format!("{} : {e}", path.display()))?;
    Ok(Some(path))
}

#[cfg(target_arch = "wasm32")]
pub fn save(
    _known: Option<&Path>,
    file_name: &str,
    filter: (&str, &str),
    bytes: &[u8],
) -> Result<Option<std::path::PathBuf>, String> {
    let mime = match filter.1 {
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "csv" => "text/csv",
        _ => "application/json",
    };
    web::download(file_name, bytes, mime)?;
    Ok(Some(std::path::PathBuf::from(file_name)))
}

#[cfg(target_arch = "wasm32")]
mod web {
    //! Navigateur : téléchargement (`Blob` + `<a download>`) et
    //! téléversement (`<input type=file>` caché, lu en tâche de fond).

    use wasm_bindgen::{JsCast, JsValue};

    use super::{Inbox, Picked};

    fn js_err(what: &str) -> impl Fn(JsValue) -> String + '_ {
        move |e| format!("{what} : {e:?}")
    }

    fn document() -> Result<web_sys::Document, String> {
        web_sys::window()
            .and_then(|w| w.document())
            .ok_or_else(|| "Page web introuvable".to_owned())
    }

    pub fn download(name: &str, bytes: &[u8], mime: &str) -> Result<(), String> {
        let err = js_err("Téléchargement impossible");
        let window = web_sys::window().ok_or("Téléchargement impossible : pas de fenêtre")?;
        let document = document()?;
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
        let opts = web_sys::BlobPropertyBag::new();
        opts.set_type(mime);
        let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &opts).map_err(&err)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(&err)?;
        let a: web_sys::HtmlAnchorElement = document.create_element("a").map_err(&err)?.unchecked_into();
        a.set_href(&url);
        a.set_download(name);
        let _ = a.set_attribute("style", "display:none");
        let body = document.body().ok_or("Téléchargement impossible : page sans corps")?;
        body.append_child(&a).map_err(&err)?;
        a.click();
        a.remove();
        // Le navigateur lit le Blob après le clic : libéré une minute plus tard.
        let revoke = wasm_bindgen::closure::Closure::once_into_js(move || {
            let _ = web_sys::Url::revoke_object_url(&url);
        });
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), 60_000);
        Ok(())
    }

    pub fn pick(accept: &str, inbox: Inbox) -> Result<(), String> {
        let err = js_err("Sélecteur de fichiers indisponible");
        let document = document()?;
        let input: web_sys::HtmlInputElement = document.create_element("input").map_err(&err)?.unchecked_into();
        input.set_type("file");
        input.set_accept(accept);
        let _ = input.set_attribute("style", "display:none");
        let body = document.body().ok_or("Sélecteur de fichiers indisponible")?;
        body.append_child(&input).map_err(&err)?;
        let on_change = {
            let input = input.clone();
            wasm_bindgen::closure::Closure::once_into_js(move |_: web_sys::Event| {
                let file = input.files().and_then(|list| list.get(0));
                input.remove();
                let Some(file) = file else { return };
                let name = file.name();
                wasm_bindgen_futures::spawn_local(async move {
                    let read = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await;
                    inbox.put(
                        read.map(|buf| Picked {
                            name,
                            bytes: js_sys::Uint8Array::new(&buf).to_vec(),
                            path: None,
                        })
                        .map_err(|e| format!("Lecture impossible : {e:?}")),
                    );
                });
            })
        };
        input.set_onchange(Some(on_change.unchecked_ref()));
        input.click();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_hpn_by_content() {
        let c = hydropneu_core::examples::montage1();
        let text = hydropneu_format::to_string(&c).unwrap();
        let l = load("montage.hpn", text.as_bytes()).unwrap();
        assert_eq!(l.circuit, c);
        assert!(!l.imported);
    }

    #[test]
    fn rejects_other_content() {
        assert!(load("photo.png", &[0x89, b'P', b'N', b'G']).is_err());
        assert!(load("notes.txt", b"bonjour").is_err());
    }

    #[test]
    fn recognises_extensions() {
        assert!(is_montage("TP/1_Circuit.H+P"));
        assert!(is_montage("a.hpn"));
        assert!(!is_montage("a.json"));
        assert_eq!(stem("dossier/1_circuit de base.h+p"), "1_circuit de base");
    }
}
