// SPDX-License-Identifier: GPL-3.0-or-later
//! App mínima de diagnóstico: ¿renderiza egui/wgpu en esta VM?
fn main() -> Result<(), eframe::Error> {
    env_logger::init();
    eframe::run_native(
        "minimal test",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(Min))),
    )
}

struct Min;
impl eframe::App for Min {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("HOLA MUNDO — si lees esto, wgpu renderiza");
            ui.label("Texto de prueba 123");
        });
    }
}
