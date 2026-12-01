//! Crash reports a crash left: the status line says so at the next start, and Help sends them
//! or throws them away. Nothing reaches Sentry here: the rig's sending only takes a report as sent.

use super::*;
use std::path::{Path, PathBuf};

fn help(rig: &Rig) -> Vec<&'static str> {
    let menus = rig.app.menus();
    let help = menus.iter().find(|menu| menu.title == moody_ui::HELP).expect("a Help menu");
    help.lines()
        .into_iter()
        .filter_map(|item| match item {
            moody_ui::MenuItem::Action { id, .. } => Some(*id),
            _ => None,
        })
        .collect()
}

/// A window started after a crash that left a report.
fn after_a_crash(test: &str) -> (Rig, PathBuf) {
    let rig = Rig::new(test);
    assert!(!help(&rig).contains(&"reports.send"), "nothing waits, so Help does not offer to send");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{test}-home")).join("Reports");
    let report = moody_report::keep_message(&dir, "a test's crash").unwrap();
    drop(rig);
    (Rig::restart(test, vec![]), report.path)
}

#[test]
fn a_report_a_crash_left_is_sent_only_when_asked() {
    let (mut rig, report) = after_a_crash("reports-send");
    assert!(rig.app.message().starts_with("Moody quit unexpectedly last time"), "{}", rig.app.message());
    assert!(report.exists(), "nothing goes before the person says so");
    assert!(help(&rig).ends_with(&["logs.show", "reports.send", "reports.discard"]));
    rig.app.run_menu("reports.send");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while rig.app.message().starts_with("sending") {
        assert!(std::time::Instant::now() < deadline, "the sending never ended");
        rig.frame(vec![], NONE);
    }
    assert_eq!(rig.app.message(), "the crash report was sent: thank you");
    assert!(!report.exists());
    assert!(!help(&rig).contains(&"reports.send"));
}

#[test]
fn a_report_a_crash_left_can_be_thrown_away() {
    let (mut rig, report) = after_a_crash("reports-discard");
    rig.app.run_menu("reports.discard");
    assert_eq!(rig.app.message(), "the crash report was thrown away");
    assert!(!report.exists());
    assert!(!help(&rig).contains(&"reports.discard"));
}
