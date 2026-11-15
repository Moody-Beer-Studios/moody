//! Both spike: a comp is an item, and inside it are lanes of items that play or do not. See README.md.
//!
//!   cargo run --release                the session after G1 and V1 of spikes/SCENARIOS.md
//!   cargo run --release -- --empty     nothing recorded yet
//!   cargo run --release -- --sim       recordings are cut from the built-in performances
//!   cargo run --release -- --mute      never opens an audio device (and so: --sim)

use eframe::egui;
use moody_both_spike::{audio::Bank, demo, ui::App};
use std::sync::Arc;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bank = Bank::synthetic(52.0);
    let proj = if args.iter().any(|a| a == "--empty") { demo::empty(&bank) } else { demo::session(&bank) };
    let mut app = App::new(proj, Arc::new(bank));
    app.mute = args.iter().any(|a| a == "--mute");
    app.live = !app.mute && !args.iter().any(|a| a == "--sim");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1440.0, 900.0]).with_title("Moody: both spike"),
        ..Default::default()
    };
    eframe::run_native(
        "moody-both-spike",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
            Ok(Box::new(app))
        }),
    )
}
