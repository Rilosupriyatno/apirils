#![cfg_attr(not(test), allow(dead_code))]
mod http;
mod interpolate;
mod model;
mod postman;
mod store;

struct Shell;

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        ui.label("Apirils");
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Apirils")
            .with_inner_size([1200.0, 780.0]),
        ..Default::default()
    };
    eframe::run_native("Apirils", options, Box::new(|_cc| Ok(Box::new(Shell))))
}
