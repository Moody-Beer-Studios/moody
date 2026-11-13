//! The system's chooser for a file or a folder, on macOS: modeless, so the window goes on
//! drawing and playing while it is open. What is chosen is handed over through `into` and
//! taken on the next frame. Tests never get here: they run with `Options::finder` off.

use eframe::egui;
use objc2::MainThreadMarker;
use objc2::rc::Weak;
use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel};
use objc2_foundation::NSString;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// Opens the chooser with `message` over it. False when it cannot be opened here.
pub(crate) fn choose(ctx: &egui::Context, message: &str, into: Rc<RefCell<Option<PathBuf>>>) -> bool {
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(true);
    panel.setAllowsMultipleSelection(false);
    panel.setMessage(Some(&NSString::from_str(message)));
    panel.setPrompt(Some(&NSString::from_str("Relink")));
    // Weak: the panel keeps the block, so the block must not keep the panel.
    let weak = Weak::from_retained(&panel);
    let ctx = ctx.clone();
    let handler = block2::RcBlock::new(move |response: NSModalResponse| {
        if response == NSModalResponseOK
            && let Some(panel) = weak.load()
            && let Some(url) = panel.URLs().firstObject()
            && let Some(path) = url.path()
        {
            *into.borrow_mut() = Some(PathBuf::from(path.to_string()));
        }
        ctx.request_repaint();
    });
    panel.beginWithCompletionHandler(&handler);
    true
}
