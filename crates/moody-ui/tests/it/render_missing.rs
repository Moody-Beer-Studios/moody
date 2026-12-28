//! What a render would be without, in the Render panel (`#rendermissing`): the list of what
//! is ticked, the question before a file is written, and the settings that refuse.

use crate::render::set;
use crate::rig::*;
use eframe::egui::{self, Pos2};
use moody_engine::render::{MidiFiles, Range, Source, WhenMissing};
use moody_model::{FxKind, FxSlot, Op, PluginFormat};
use moody_ui::{Control, MissingLayout};
use serde_json::json;
use std::path::PathBuf;

/// "Kick" (in "Drums") lost its recording, "Bass" has a plug-in nobody has and a reverb whose
/// response is gone. The Render panel is open, the master over the song ticked.
fn lost(test: &str) -> Rig {
    let rig = Rig::for_render(test);
    let Source::Track(bass) = rig.id_of("Bass") else { unreachable!() };
    let mut project = rig.app.session().project().clone();
    let mut props = project.track(bass).unwrap().props.clone();
    let mut hall =
        FxSlot::new(FxKind::Builtin { name: "convolution".into(), version: 1, params: [("response".into(), 5.0)].into() });
    hall.file = Some("files/Big hall.wav".into());
    props.fx = vec![FxSlot::new(FxKind::plugin(PluginFormat::Clap, "com.nowhere.verb", "Nowhere Verb")), hall];
    Op::SetTrack { id: bass, props }.apply(&mut project).unwrap();
    let kick = project.sources.iter_mut().find(|s| s.path.contains("kick")).expect("the kick's file");
    kick.path = "audio/lost kick.wav".into();
    let store = rig.app.store().unwrap().clone();
    drop(rig);
    store.save(&project).unwrap();
    let mut rig = Rig::reopen(&format!("{test}-reopened"), &store.document());
    // The look for missing files on opening has its say in the status line first.
    rig.media_done();
    rig.app.run_menu("render.panel");
    rig.settle();
    rig
}

fn shown(rig: &Rig) -> Option<MissingLayout> {
    rig.panel().missing
}

fn said(rig: &Rig) -> Vec<String> {
    shown(rig).map(|m| rig.texts_in(m.rect)).unwrap_or_default()
}

fn wheel(rig: &mut Rig, at: Pos2, down: f32) {
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, down),
        modifiers: NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    rig.frame(vec![egui::Event::PointerMoved(at), wheel], NONE);
    rig.wait(0.3);
}

fn written(rig: &Rig) -> Vec<PathBuf> {
    let dir = rig.app.store().unwrap().dir().join("Renders");
    std::fs::read_dir(dir).map(|d| d.map(|e| e.unwrap().path()).collect()).unwrap_or_default()
}

#[test]
fn what_the_ticked_files_miss_is_listed_and_render_writes_nothing_until_it_is_told_to() {
    let mut rig = lost("missing-ask");
    assert_eq!(rig.app.render_missing(), ["lost kick.wav", "Big hall.wav", "Nowhere Verb"]);
    let texts = said(&rig);
    assert_eq!(texts[0], "3 things are missing");
    assert!(texts.iter().any(|t| t == "A plug-in that is not installed: left out"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Kick · in the file"), "{texts:?}");
    assert!(shown(&rig).unwrap().ask.is_none(), "it asks once Render is pressed");

    // Only what a file hears: the kick alone misses its recording, and in one of two files.
    let kick = rig.id_of("Kick");
    rig.click(rig.cell(kick, Range::Song), NONE);
    assert!(said(&rig).iter().any(|t| t == "Kick · in both files"), "{:?}", said(&rig));
    assert!(said(&rig).iter().any(|t| t.starts_with("Bass · in 1 of 2 files")), "{:?}", said(&rig));
    rig.click(rig.cell(Source::Master, Range::Song), NONE);
    assert_eq!(rig.app.render_missing(), ["lost kick.wav"]);
    assert_eq!(said(&rig)[0], "One thing is missing");

    rig.click(rig.panel().render.center(), NONE);
    assert!(!rig.app.rendering() && written(&rig).is_empty(), "nothing is written before the answer");
    assert!(rig.app.message().starts_with("nothing is written yet, lost kick.wav missing"), "{}", rig.app.message());
    rig.look_at("ask", rig.panel().output);
    let (_, no) = shown(&rig).unwrap().ask.expect("it asks");
    rig.click(no.center(), NONE);
    assert!(shown(&rig).unwrap().ask.is_none() && written(&rig).is_empty());

    rig.click(rig.panel().render.center(), NONE);
    let (go, _) = shown(&rig).unwrap().ask.expect("it asks again");
    rig.click(go.center(), NONE);
    rig.rendered();
    assert_eq!(written(&rig).len(), 1);
    assert!(shown(&rig).unwrap().ask.is_none());

    // A `.mid` holds no sound to miss.
    rig.click(rig.cell(Source::Master, Range::Song), NONE);
    assert!(shown(&rig).is_some());
    rig.look_at("list", rig.panel().output);
    set(&mut rig, Control::Midi(MidiFiles::Only));
    assert!(shown(&rig).is_none(), "{:?}", said(&rig));
}

#[test]
fn a_command_for_other_files_asks_in_the_panel_too_and_its_question_goes_when_the_ticks_change() {
    let mut rig = lost("missing-command");
    let bass = rig.id_of("Bass");
    rig.click(rig.cell(bass, Range::Song), NONE);
    rig.click(rig.cell(Source::Master, Range::Song), NONE);
    rig.app.run_menu("render.panel");
    rig.settle();
    assert!(!rig.app.render_shown());
    rig.app.run_menu("render.master");
    rig.settle();
    assert!(rig.app.render_shown() && !rig.app.rendering());
    assert_eq!(said(&rig)[0], "Master: 3 things are missing");
    rig.click(rig.cell(bass, Range::Song), NONE);
    assert!(shown(&rig).is_none(), "nothing is ticked now, and nothing asked");
    rig.app.run_menu("render.master");
    rig.app.run_menu("render.anyway");
    rig.rendered();
    assert_eq!(written(&rig).len(), 1);
}

#[test]
fn set_not_to_render_nothing_is_written_while_something_is_missing_from_the_panel_or_a_preset() {
    let mut rig = lost("missing-stop");
    set(&mut rig, Control::Missing(WhenMissing::Stop));
    let panel = rig.panel();
    assert_eq!(rig.texts_in(panel.render), ["Not while something is missing"]);
    rig.look_at("stop", panel.output.union(panel.settings));
    rig.click(panel.render.center(), NONE);
    assert!(!rig.app.rendering() && shown(&rig).unwrap().ask.is_none());
    assert!(rig.app.message().starts_with("not rendered, lost kick.wav"), "{}", rig.app.message());
    rig.app.run_menu_with("render.save_preset", json!({ "name": "Deliver" }));

    set(&mut rig, Control::Missing(WhenMissing::Ask));
    rig.app.run_menu_with("render.preset", json!({ "preset": "Deliver" }));
    rig.settle();
    assert_eq!(said(&rig)[0], "Deliver: 3 things are missing");
    assert!(said(&rig).iter().any(|t| t == "Not rendered while something is missing"), "{:?}", said(&rig));
    assert!(!rig.app.rendering() && shown(&rig).unwrap().ask.is_none() && written(&rig).is_empty());
    rig.app.run_menu_with("render.anyway", json!({}));
    assert!(!rig.app.rendering(), "a preset that refuses is not talked round");
}

#[test]
fn each_missing_thing_has_what_helps_a_look_for_its_file_or_its_track() {
    let mut rig = lost("missing-help");
    // The third may be scrolled out of sight.
    let at = shown(&rig).unwrap();
    if at.things.iter().all(|(n, _, help)| *n != 2 || !at.list.contains(help.center())) {
        wheel(&mut rig, at.list.center(), -200.0);
    }
    let verb = *shown(&rig).unwrap().things.iter().find(|t| t.0 == 2).unwrap();
    rig.click(verb.2.center(), NONE);
    let Source::Track(bass) = rig.id_of("Bass") else { unreachable!() };
    assert_eq!(rig.app.session().view().selection.tracks, [bass].into());
    assert!(rig.app.message().starts_with("Nowhere Verb, on Bass: install it"), "{}", rig.app.message());

    // The reverb's file lies near the project now: Find… looks, as Media files does.
    let at = shown(&rig).unwrap();
    wheel(&mut rig, at.list.center(), 400.0);
    let hall = *shown(&rig).unwrap().things.iter().find(|t| t.0 == 1).unwrap();
    rig.click(hall.2.center(), NONE);
    assert!(rig.app.media_shown(), "{}", rig.app.message());
}
