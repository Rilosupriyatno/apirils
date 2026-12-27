mod http;
mod interpolate;
mod model;
mod postman;
mod store;
mod ui;

fn main() -> eframe::Result {
    let ws = store::load(&store::default_root());
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Apirils")
            .with_inner_size([1200.0, 780.0]),
        ..Default::default()
    };
    eframe::run_native("Apirils", options, Box::new(|_cc| Ok(Box::new(ui::ApirilsApp::new(ws)))))
}
