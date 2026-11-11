//! M0 "feel" spike: a throwaway timeline to judge pan / zoom / smart-zone feel and
//! measure start-up and frame cost against budgets B-1 and B-3 in docs/SPEC.md.
//!
//!   cargo run --release              interactive
//!   MOODY_BENCH=1 cargo run --release   scripted camera, prints timings, exits

mod model;
mod timeline;

use eframe::egui;
use std::time::Instant;

fn main() -> eframe::Result {
    let t0 = Instant::now();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_title("Moody — feel spike"),
        ..Default::default()
    };
    eframe::run_native(
        "moody-feel-spike",
        options,
        Box::new(move |cc| Ok(Box::new(timeline::App::new(cc, t0)))),
    )
}
