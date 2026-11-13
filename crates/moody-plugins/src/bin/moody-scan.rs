//! `moody-scan <bundle>`: opens one CLAP bundle, lists its plug-ins and prints the result as one
//! line of JSON. The scanner runs it in its own process so a bundle that crashes or hangs takes
//! only this down.

use std::io::Write;

use moody_plugins::{Outcome, describe_bundle};

fn main() {
    let Some(path) = std::env::args_os().nth(1) else {
        eprintln!("usage: moody-scan <path to .clap>");
        std::process::exit(2);
    };
    let outcome = match describe_bundle(path.as_ref()) {
        Ok(plugins) => Outcome::Plugins(plugins),
        Err(e) => Outcome::Bad(e.0),
    };
    let line = serde_json::to_string(&outcome).expect("plug-in info is always JSON");
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
    // Exit without unloading: some plug-ins crash in their teardown, which is no reason to call
    // a bundle that listed fine bad.
    std::process::exit(if matches!(outcome, Outcome::Bad(_)) { 1 } else { 0 });
}
