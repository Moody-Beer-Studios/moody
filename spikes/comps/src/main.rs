//! Comps spike: a comp is an item that contains a small project. See README.md.
//!
//!   cargo run --release                      synthetic takes
//!   cargo run --release -- ~/takes           every WAV file of a folder as a take
//!   cargo run --release -- --sim             recordings are cut from the takes, as before
//!   cargo run --release -- --mute            never opens an audio device (and so: --sim)

use eframe::egui;
use moody_comps_spike::{audio::Bank, demo, ui::App};
use std::sync::Arc;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mute = args.iter().any(|a| a == "--mute");
    let folder = args.iter().find(|a| !a.starts_with("--"));
    let (bank, own) = match folder.map(|f| Bank::from_folder(std::path::Path::new(f))) {
        Some(Ok(bank)) => (bank, true),
        Some(Err(e)) => {
            eprintln!("{e}: using the synthetic takes");
            (Bank::synthetic(24.0), false)
        }
        None => (Bank::synthetic(24.0), false),
    };
    let mut app = App::new(demo::project(&bank, own), Arc::new(bank));
    app.mute = mute;
    app.live = !mute && !args.iter().any(|a| a == "--sim");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1440.0, 900.0]).with_title("Moody: comps spike"),
        ..Default::default()
    };
    eframe::run_native(
        "moody-comps-spike",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
            Ok(Box::new(app))
        }),
    )
}
