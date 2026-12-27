// Release builds on Windows start without a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod http;
mod interpolate;
mod model;
mod postman;
mod store;
mod ui;

/// The app icon, embedded from packaging/icon.png (the same image the .app bundle uses).
fn app_icon() -> eframe::egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../packaging/icon.png")).expect("packaging/icon.png is a valid PNG")
}

fn main() -> eframe::Result {
    let ws = store::load(&store::default_root());
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Apirils")
            // Matches the Linux .desktop file (StartupWMClass) so the menu entry's icon is used.
            .with_app_id("apirils")
            .with_inner_size([1200.0, 780.0])
            // Set at runtime so the Dock shows the Apirils icon however the app is started
            // (bundle, bare binary, `cargo run`) and never eframe's egui logo or a stale cache.
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native("Apirils", options, Box::new(|cc| {
        ui::configure(&cc.egui_ctx);
        Ok(Box::new(ui::ApirilsApp::new(ws)))
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_icon_decodes() {
        let icon = super::app_icon();
        assert_eq!((icon.width, icon.height), (1024, 1024));
        assert_eq!(icon.rgba.len(), 1024 * 1024 * 4);
    }
}
