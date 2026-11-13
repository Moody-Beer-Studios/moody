//! The window around a plug-in's editor, which only the platform can make. On macOS it is
//! an AppKit panel; elsewhere editors are not available yet (and `clap.posix-fd-support`,
//! which Linux editors need beside timers, is not hosted).

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub(crate) use mac::*;

#[cfg(not(target_os = "macos"))]
mod none;
#[cfg(not(target_os = "macos"))]
pub(crate) use none::*;

/// Keeps editor windows off the screen: they are made and hold the plug-in's view, but are
/// never shown. For tests, which must not flash windows at whoever sits at the machine.
pub fn keep_editors_off_screen(off: bool) {
    OFF_SCREEN.store(off, std::sync::atomic::Ordering::Relaxed);
}

static OFF_SCREEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn off_screen() -> bool {
    OFF_SCREEN.load(std::sync::atomic::Ordering::Relaxed)
}
