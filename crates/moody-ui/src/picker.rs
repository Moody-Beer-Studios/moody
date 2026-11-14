//! The system's chooser for a file or a folder, on macOS: modeless, so the window goes on
//! drawing and playing while it is open. What is chosen is handed over through `into` and
//! taken on the next frame. Tests never get here: they run with `Options::finder` off.

use eframe::egui;
use objc2::MainThreadMarker;
use objc2::rc::Weak;
use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel};
use objc2_foundation::{NSString, NSURL};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// Opens the chooser for a file or a folder to relink with, `message` over it. False when
/// it cannot be opened here.
pub(crate) fn choose(ctx: &egui::Context, message: &str, into: Rc<RefCell<Option<PathBuf>>>) -> bool {
    open(ctx, message, "Relink", true, None, into)
}

/// Opens the chooser for a folder, in `start` when it is there, `message` over it and
/// `prompt` on its button. False when it cannot be opened here.
pub(crate) fn choose_folder(
    ctx: &egui::Context,
    message: &str,
    prompt: &str,
    start: &std::path::Path,
    into: Rc<RefCell<Option<PathBuf>>>,
) -> bool {
    open(ctx, message, prompt, false, Some(start), into)
}

fn open(
    ctx: &egui::Context,
    message: &str,
    prompt: &str,
    files: bool,
    start: Option<&std::path::Path>,
    into: Rc<RefCell<Option<PathBuf>>>,
) -> bool {
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let panel = NSOpenPanel::openPanel(mtm);
    if let Some(start) = start.filter(|s| s.is_dir()) {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&start.to_string_lossy()));
        panel.setDirectoryURL(Some(&url));
    }
    panel.setCanChooseFiles(files);
    panel.setCanChooseDirectories(true);
    panel.setCanCreateDirectories(true);
    panel.setAllowsMultipleSelection(false);
    panel.setMessage(Some(&NSString::from_str(message)));
    panel.setPrompt(Some(&NSString::from_str(prompt)));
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
