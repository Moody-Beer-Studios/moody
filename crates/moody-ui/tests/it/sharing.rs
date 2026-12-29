//! Prepare for sharing (`#sharing`): what the window says goes in, the file it makes, the copy
//! opened without the project it came from, and what is left when it is stopped.

use crate::rig::*;
use eframe::egui::{Key, pos2};
use moody_engine::render::Source;
use moody_model::{FxKind, FxSlot, Op, PluginFormat};
use moody_ui::{PrintState, ShareButton, ShareLayout};
use std::path::PathBuf;

/// A song whose "Bass" has a plug-in nobody has; with `lose`, the recording of "Kick" is gone.
fn song(test: &str, lose: bool) -> Rig {
    let rig = Rig::for_render(test);
    let Source::Track(bass) = rig.id_of("Bass") else { unreachable!() };
    let mut project = rig.app.session().project().clone();
    let mut props = project.track(bass).unwrap().props.clone();
    props.fx = vec![FxSlot::new(FxKind::plugin(PluginFormat::Clap, "com.nowhere.verb", "Nowhere Verb"))];
    Op::SetTrack { id: bass, props }.apply(&mut project).unwrap();
    if lose {
        let kick = project.sources.iter_mut().find(|s| s.path.contains("kick")).expect("the kick's file");
        kick.path = "audio/lost kick.wav".into();
    }
    let store = rig.app.store().unwrap().clone();
    drop(rig);
    store.save(&project).unwrap();
    let mut rig = Rig::reopen(&format!("{test}-reopened"), &store.document());
    rig.media_done();
    // What an earlier run of the test made.
    files(&rig).iter().for_each(|f| std::fs::remove_file(f).unwrap());
    rig.app.run_menu("project.share");
    rig.settle();
    rig
}

fn layout(rig: &Rig) -> ShareLayout {
    rig.app.share_layout().expect("the window is open").clone()
}

fn said(rig: &Rig) -> String {
    rig.texts_in(layout(rig).frame).join(" | ")
}

fn push(rig: &mut Rig, button: ShareButton) {
    let at = layout(rig).button(button).unwrap_or_else(|| panic!("no {button:?} in {}", said(rig))).center();
    rig.click(at, NONE);
    rig.quiet_frame();
}

fn made(rig: &mut Rig) {
    for _ in 0..2000 {
        if !rig.app.sharing_busy() {
            return rig.settle();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.quiet_frame();
    }
    panic!("the file was never made");
}

/// The files to share beside the project, hidden ones too.
fn files(rig: &Rig) -> Vec<PathBuf> {
    let beside = rig.app.store().unwrap().dir().parent().unwrap().to_path_buf();
    let all = std::fs::read_dir(beside).unwrap().map(|e| e.unwrap().path());
    all.filter(|p| p.to_string_lossy().contains(".zip")).collect()
}

#[test]
fn it_says_what_goes_in_and_makes_a_file_that_opens_elsewhere() {
    let mut rig = song("share-whole", false);
    let text = said(&rig);
    for what in ["Prepare for sharing", "What goes in", "The song", "Nowhere Verb", "CLAP", "Bass", "Make it"] {
        assert!(text.contains(what), "{what} in {text}");
    }
    assert!(!text.contains("missing"), "{text}");
    assert!(text.contains("Not printed: Bass") && layout(&rig).print.is_none(), "its plug-in is not here either: {text}");
    rig.look_at("ask", layout(&rig).frame.expand(12.0));
    let before = std::fs::read(rig.app.store().unwrap().document()).unwrap();
    push(&mut rig, ShareButton::Make);
    made(&mut rig);
    let text = said(&rig);
    assert!(text.contains("is ready") && text.contains("everything the song plays is in it"), "{text}");
    rig.look_at("ready", layout(&rig).frame.expand(12.0));
    assert_eq!(std::fs::read(rig.app.store().unwrap().document()).unwrap(), before, "the project is as it was");
    let document = theirs(&rig, "share-whole-unpacked");
    push(&mut rig, ShareButton::Done);
    assert!(rig.app.share_layout().is_none());
    let names: Vec<String> = rig.track_names();
    drop(rig);
    let theirs = Rig::reopen("share-whole-theirs", &document);
    assert_eq!(theirs.track_names(), names);
}

/// The one file made, unpacked in a folder of `test`'s: its document.
fn theirs(rig: &Rig, test: &str) -> PathBuf {
    let [zip] = &files(rig)[..] else { panic!("one file: {:?}", files(rig)) };
    let into = scratch(test);
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir_all(&into).unwrap();
    moody_core::zip::unpack(zip, &into, &mut |_| true).unwrap();
    let inside = |dir: PathBuf| std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    let folder = inside(into).next().unwrap();
    inside(folder).find(|p| p.extension().is_some_and(|e| e == "moody")).expect("a document")
}

fn loudest(rig: &mut Rig) -> f32 {
    rig.playhead_to(0.0);
    rig.key(Key::Space, NONE);
    let heard = rig.listen(0.5);
    rig.key(Key::Space, NONE);
    heard.iter().fold(0f32, |m, x| m.max(x.abs()))
}

#[test]
fn a_track_is_printed_for_someone_without_its_plugin_and_they_choose_what_it_plays() {
    let mut rig = Rig::with_plugins("share-print", true, None);
    rig.click(rig.header(0, 0.5), NONE);
    rig.key(Key::K, CMD);
    rig.text("test gain");
    rig.key(Key::Enter, NONE);
    rig.wait(0.05);
    rig.loaded();
    let fx = rig.tracks()[0].props.fx[0].id;
    rig.app.plugins_mut().set_param(fx, 0, 0.25);
    rig.wait(0.05);
    let mine = loudest(&mut rig);
    assert!(mine > 0.01, "{mine}");
    files(&rig).iter().for_each(|f| std::fs::remove_file(f).unwrap());
    rig.app.run_menu("project.share");
    rig.settle();
    assert!(layout(&rig).print.is_some(), "{}", said(&rig));
    assert!(said(&rig).contains("Print these tracks to audio too"), "{}", said(&rig));
    rig.look_at("ask", layout(&rig).frame.expand(12.0));
    push(&mut rig, ShareButton::Make);
    assert!(said(&rig).contains("Printing 1 track to audio"), "{}", said(&rig));
    rig.look_at("printing", layout(&rig).frame.expand(12.0));
    made(&mut rig);
    assert!(said(&rig).contains("To hear the song they need only Moody"), "{}", said(&rig));
    rig.look_at("ready", layout(&rig).frame.expand(12.0));
    assert!(rig.tracks()[0].props.print.is_none(), "the project itself is not touched");
    let document = theirs(&rig, "share-print-unpacked");
    let track = rig.tracks()[0].id;
    drop(rig);

    // Without the plug-in: its print plays, as loud as it was, and says so.
    let mut rig = Rig::simulated("share-print-theirs", vec![document.clone()]);
    let FxKind::Plugin { name, .. } = rig.tracks()[0].props.fx[0].kind.clone() else { unreachable!() };
    rig.media_done();
    rig.settle();
    assert_eq!(rig.app.print_state(track), Some(PrintState::Plays));
    let heard = loudest(&mut rig);
    assert!((heard - mine).abs() < 1e-3, "{heard} for {mine}");
    let sign = rig.head(0).print.expect("the sign before its name");
    rig.look_at("plays", rig.head(0).rect);
    assert!(rig.tip_at(sign.center()).concat().contains("Plays its printed audio"), "{:?}", rig.tip_at(sign.center()));
    rig.click(sign.center(), NONE);
    rig.look_at("menu", rig.head(0).rect.expand2(eframe::egui::vec2(200.0, 160.0)));
    rig.choose(&format!("Live, without {name}"));
    rig.wait(0.05);
    assert_eq!(rig.app.print_state(track), Some(PrintState::Waits));
    let live = loudest(&mut rig);
    assert!(live > heard * 1.5, "live it has no gain at all: {live}");
    rig.click(sign.center(), NONE);
    rig.choose("Its printed audio");
    rig.wait(0.05);
    assert_eq!(rig.app.print_state(track), Some(PrintState::Plays));

    // It can be edited, and then says that its print is an old one.
    rig.app.session_mut().run("select.all_items", serde_json::Value::Null).unwrap();
    rig.app.session_mut().run("item.move_by", serde_json::json!({ "seconds": 0.5 })).unwrap();
    rig.wait(0.05);
    assert_eq!(rig.app.print_state(track), Some(PrintState::PlaysOld));
    rig.look_at("old", rig.head(0).rect);
    rig.key(Key::Z, CMD);
    rig.app.write();
    drop(rig);

    // With the plug-in there the track plays live, once.
    let mut rig = Rig::with_plugins_opening("share-print-back", &document);
    rig.loaded();
    rig.settle();
    assert!(rig.app.plugins().is_running(fx));
    assert_eq!(rig.app.print_state(track), Some(PrintState::Waits));
    let live = loudest(&mut rig);
    assert!((live - mine).abs() < 1e-3, "{live} for {mine}");
    let sign = rig.head(0).print.unwrap();
    rig.click(sign.center(), NONE);
    rig.choose("Its printed audio");
    rig.wait(0.05);
    assert_eq!(rig.app.print_state(track), Some(PrintState::Plays));
    // Its file is read once it is asked for.
    while rig.app.loading() > 0 {
        std::thread::sleep(std::time::Duration::from_millis(2));
        rig.quiet_frame();
    }
    rig.quiet_frame();
    let heard = loudest(&mut rig);
    assert!((heard - mine).abs() < 1e-3, "not both: {heard} for {mine}");
    // Printed again after a change, the print has it. Its plug-in is out while the print plays.
    assert!(!rig.app.plugins().is_running(fx));
    let sign = rig.head(0).print.unwrap();
    rig.click(sign.center(), NONE);
    rig.choose("Live");
    rig.wait(0.05);
    rig.loaded();
    rig.app.plugins_mut().set_param(fx, 0, 0.5);
    rig.wait(0.05);
    let before = rig.tracks()[0].props.print.clone();
    rig.app.run_menu("track.print_again");
    for _ in 0..2000 {
        if rig.tracks()[0].props.print != before {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.wait(0.02);
    }
    assert_ne!(rig.tracks()[0].props.print, before, "{}", rig.app.message());
    let sign = rig.head(0).print.unwrap();
    rig.click(sign.center(), NONE);
    rig.choose("Its printed audio");
    rig.wait(0.05);
    rig.quiet_frame();
    assert_eq!(rig.app.print_state(track), Some(PrintState::Plays));
    let heard = loudest(&mut rig);
    assert!((heard - 2.0 * mine).abs() < 2e-3, "{heard} for twice {mine}");
    let sign = rig.head(0).print.unwrap();
    rig.click(sign.center(), NONE);
    rig.choose("Remove the printed audio");
    rig.wait(0.05);
    assert_eq!((rig.app.print_state(track), rig.head(0).print), (None, None));
}

#[test]
fn a_missing_file_is_named_before_and_after_and_find_goes_to_look_for_it() {
    let mut rig = song("share-lost", true);
    assert!(said(&rig).contains("lost kick.wav is missing"), "{}", said(&rig));
    rig.look_at("ask", layout(&rig).frame.expand(12.0));
    push(&mut rig, ShareButton::Make);
    made(&mut rig);
    assert!(said(&rig).contains("one file is missing, the rest is in it"), "{}", said(&rig));
    rig.look_at("ready", layout(&rig).frame.expand(12.0));
    rig.key(Key::Enter, NONE);
    assert!(rig.app.share_layout().is_none(), "Return is Done");
    rig.app.run_menu("project.share");
    rig.settle();
    let find = layout(&rig).find[0].1.center();
    rig.click(find, NONE);
    rig.quiet_frame();
    assert!(rig.app.share_layout().is_none(), "the window makes way for Media files");
}

#[test]
fn stopped_or_closed_it_leaves_no_file() {
    let mut rig = song("share-stopped", false);
    // A press beside it is a slip.
    let beside = layout(&rig).frame.left_top() - eframe::egui::vec2(10.0, 10.0);
    rig.click(beside, NONE);
    assert!(rig.app.share_layout().is_some());
    push(&mut rig, ShareButton::Cancel);
    assert!(rig.app.share_layout().is_none());
    assert_eq!(files(&rig), Vec::<PathBuf>::new());
}

#[test]
fn recordings_nothing_plays_stay_home_until_they_are_ticked() {
    let mut rig = song("share-spare", false);
    assert!(layout(&rig).spare.is_none(), "it plays every recording");
    rig.key(Key::Escape, NONE);
    rig.app.run_menu("select.all_items");
    rig.key(Key::Delete, NONE);
    rig.settle();
    assert!((0..rig.tracks().len()).all(|row| rig.items(row).is_empty()), "nothing left to play");
    rig.app.run_menu("project.share");
    rig.settle();
    let row = layout(&rig).spare.expect("a line for them");
    let before = said(&rig);
    assert!(before.contains("nothing plays"), "{before}");
    rig.click(pos2(row.left() + 60.0, row.center().y), NONE);
    rig.quiet_frame();
    let after = said(&rig);
    assert_ne!(before, after, "the file grows by them");
    rig.look_at("ticked", layout(&rig).frame.expand(12.0));
}
