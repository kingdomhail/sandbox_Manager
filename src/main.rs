#![windows_subsystem = "windows"]

mod db;
mod models;
mod system;
mod theme;
mod ui;

use eframe::egui;

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        rfd::MessageDialog::new()
            .set_title("Sandbox Manager")
            .set_level(rfd::MessageLevel::Error)
            .set_description(err.to_string())
            .show();
    }
}

fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([760.0, 560.0])
            .with_title("Sandbox Manager")
            .with_icon(window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "sandbox-manager",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            theme::apply(&cc.egui_ctx, false);
            Ok(Box::new(ui::SandboxApp::new()))
        }),
    )
}

fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../assets/icon-256.rgba").to_vec(),
        width: 256,
        height: 256,
    }
}

