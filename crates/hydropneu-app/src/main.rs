//! Exécutable autonome d'HYDROPNEU : fenêtre native (macOS, Linux, Windows)
//! ou page web (wasm32, construite par Trunk).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("HYDROPNEU")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "HYDROPNEU",
        options,
        Box::new(|_cc| Ok(Box::new(hydropneu_app::HydroPneuApp::new()))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;

    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("hydropneu_canvas"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("la page doit contenir <canvas id=\"hydropneu_canvas\">");
        let result = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|_cc| Ok(Box::new(hydropneu_app::HydroPneuApp::new()))),
            )
            .await;
        if let Err(e) = result {
            log::error!("démarrage d'HYDROPNEU impossible : {e:?}");
        }
    });
}
