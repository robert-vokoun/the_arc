//! `arc-app-web` — WebAssembly browser target for self-hosted Nginx/Caddy & containerized hosting.

#[cfg(target_arch = "wasm32")]
fn main() {
    use arc_ui::ArcApp;
    use wasm_bindgen::JsCast;

    let web_options = eframe::WebOptions::default();
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("no window")
            .document()
            .expect("no document");
        let canvas = document
            .get_element_by_id("the_arc_canvas")
            .expect("missing #the_arc_canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("element is not HtmlCanvasElement");

        let _ = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|_cc| Ok(Box::new(ArcApp::default()))),
            )
            .await;
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("Build arc-app-web with: trunk build --release (target wasm32-unknown-unknown)");
}
