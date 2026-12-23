#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod charts;
mod dashboard;
mod io_dialogs;
mod panels;
mod reports;
mod sld_canvas;
mod splash;
mod theme;
mod updater;

use app::RustyPsaApp;

const ICON_PNG: &[u8] = include_bytes!("../../../assets/icon.png");

fn load_app_icon() -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn main() -> eframe::Result<()> {
    let icon_data = load_app_icon();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RustyPSA — Power System Analysis Suite")
        .with_inner_size([1440.0, 880.0])
        .with_min_inner_size([1024.0, 640.0]);

    if let Some((ref rgba, w, h)) = icon_data {
        viewport = viewport.with_icon(std::sync::Arc::new(egui::IconData {
            rgba: rgba.clone(),
            width: w,
            height: h,
        }));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "RustyPSA",
        options,
        Box::new(move |cc| Ok(Box::new(RustyPsaApp::new(cc, icon_data)))),
    )
}
