//! `arc-app-desktop` — Self-contained native Linux desktop binary (Wayland/X11 via `eframe 0.37`).

use arc_ui::ArcApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("The Arc — Azure & Cloud Architecture Studio")
            .with_inner_size([1440.0, 900.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "The Arc",
        options,
        Box::new(|_cc| Ok(Box::new(ArcApp::default()))),
    )
}
