//! A show's files in the Render panel (`#show`): the Show preset, what the pedals get by bar,
//! what would spoil the set and what helps with it, and the files read back.

use crate::render::set;
use crate::rig::*;
use moody_engine::render::{Depth, Range, Source, WhenMissing};
use moody_model::{
    ClickPattern, Clip, Control as Event, ControlKind, Item, MidiOut, Note, Op, PPQ, Parent, Track, TrackId, TrackSlot,
};
use moody_ui::{Control, RenderTab};
use serde_json::json;
use std::time::Instant;

/// "Drums" (a folder holding "Kick") and "Bass", a click of four seconds, and the pedals
/// "Helix" on channel 1, with a map that names nothing it sends, and "TimeLine" on channel 2.
fn show(test: &str) -> Rig {
    let mut rig = Rig::for_render(test);
    let mut add = |name: &str, out: Option<u8>, item: Item| {
        let mut track = Track::new(name);
        track.props.midi_out = out.map(|channel| MidiOut { port: name.into(), channel });
        track.lanes[0].items.push(item);
        let index = rig.app.session().project().tracks.len();
        let slot = TrackSlot { parent: Parent::Root, index };
        rig.app.session_mut().edit("Add", |t| t.apply(Op::InsertTrack { slot, track })).unwrap();
    };
    let program = |beat: i64, value| Event { at: beat * PPQ, ch: 0, kind: ControlKind::Program { bank: None }, value };
    let wah = (0..8).map(|n| Event { at: 5 * PPQ + n * PPQ / 8, ch: 0, kind: ControlKind::Cc(4), value: n as u16 * 18 });
    let clip = |events: Vec<Event>| Item::new_midi(Clip::new(vec![Note::new(0, PPQ, 60, 100)], events), 0.0, 4.0);
    add("Click", None, Item::click(ClickPattern::default(), 0.0, 4.0));
    add("Helix", Some(0), clip([program(0, 5), program(4, 12)].into_iter().chain(wah).collect()));
    add("TimeLine", Some(1), clip(vec![program(0, 1), program(6, 9)]));
    rig.app.run_menu_with("render.load_preset", json!({ "preset": "Show" }));
    rig.settle();
    rig
}

fn id(source: Source) -> TrackId {
    let Source::Track(id) = source else { panic!("not a track") };
    id
}

/// Renders what is ticked, and waits for its files to be read back.
fn checked(rig: &mut Rig) {
    rig.click(rig.panel().render.center(), NONE);
    rig.rendered();
    let deadline = Instant::now() + HUNG;
    while rig.app.checking_renders() {
        assert!(Instant::now() < deadline, "the files were never read back");
        rig.wait(0.01);
    }
    rig.settle();
}

fn output(rig: &Rig) -> Vec<String> {
    rig.texts_in(rig.panel().output)
}

/// Presses the button of the note that says `text`.
fn help(rig: &mut Rig, text: &str) {
    let n =
        rig.app.render_notes().iter().position(|t| t.contains(text)).unwrap_or_else(|| panic!("{:?}", rig.app.render_notes()));
    let panel = rig.panel();
    let (_, _, button) = panel.show.notes.iter().find(|(k, ..)| *k == n).expect("the note is out of sight");
    rig.click(button.expect("nothing helps").center(), NONE);
    rig.settle();
}

#[test]
fn the_show_preset_ticks_the_stems_the_click_and_one_mid_that_names_its_pedals() {
    let mut rig = show("show-preset");
    let s = rig.app.render_settings().clone();
    assert_eq!((s.depth, s.rate, s.count_in, s.one_mid, s.missing), (Depth::Int16, Some(44_100), 1, true, WhenMissing::Stop));
    assert_eq!(rig.app.render_ticks().len(), 5, "every track at the top, over the song");
    // Names without a space or a dot, as an Idoru reads them.
    let plain = rig.app.store().unwrap().name().replace(' ', "_").replace('.', "-");
    let names: Vec<String> = rig.app.render_preview().into_iter().map(|n| n.unwrap().name).collect();
    let want = ["Drums_Song.wav", "Bass_Song.wav", "Click_Song.wav", "MIDI_Song.mid"].map(|n| format!("{plain}_{n}"));
    assert_eq!(names, want);
    assert_eq!(rig.app.render_notes(), [] as [String; 0]);
    let texts = output(&rig);
    assert!(texts.iter().any(|t| t == "Helix on channel 1 · TimeLine on channel 2"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Files · 4"), "{texts:?}");
    rig.look("preset");

    // The rows are kept: in a preset of one's own, and with the project.
    set(&mut rig, Control::CountIn(2));
    rig.look_at("rows", rig.panel().settings);
    rig.app.run_menu_with("render.save_preset", json!({ "name": "Two bars" }));
    set(&mut rig, Control::CountIn(0));
    set(&mut rig, Control::OneMid(false));
    let mids = rig.app.render_preview().into_iter().filter(|n| n.as_ref().unwrap().name.ends_with(".mid")).count();
    assert_eq!(mids, 2, "a file each");
    rig.app.run_menu_with("render.load_preset", json!({ "preset": "Two bars" }));
    assert_eq!((rig.app.render_settings().count_in, rig.app.render_settings().one_mid), (2, true));
}

#[test]
fn a_song_without_a_click_or_pedals_has_a_show_too_and_no_tabs() {
    let mut rig = Rig::for_render("show-plain");
    assert!(rig.panel().show.tabs.is_none());
    rig.app.run_menu_with("render.load_preset", json!({ "preset": "Show" }));
    rig.settle();
    assert_eq!(rig.app.render_ticks().len(), 2);
    assert_eq!(rig.app.render_notes(), ["No click is in the files: the count-in is silent"]);
    assert!(rig.panel().show.notes[0].2.is_none(), "there is no click to tick");
    // One stem for a mix leaves the rest out on purpose: that is not told.
    set(&mut rig, Control::CountIn(0));
    rig.click(rig.cell(rig.id_of("Bass"), Range::Song), NONE);
    rig.settle();
    assert_eq!(rig.app.render_notes(), [] as [String; 0]);
}

#[test]
fn pedal_changes_are_listed_by_bar_and_a_click_on_one_goes_there() {
    let mut rig = show("show-cues");
    let tabs = rig.panel().show.tabs.unwrap();
    assert_eq!(tabs[1].0, RenderTab::Cues);
    assert_eq!(rig.texts_in(tabs[1].1), ["Pedal changes · 5"]);
    rig.click(tabs[1].1.center(), NONE);
    rig.settle();
    rig.look_at("cues", rig.panel().output);
    let rows: Vec<Vec<String>> = rig.panel().show.cues.iter().map(|(_, r)| rig.texts_in(*r)).collect();
    let row = |n: usize| rows[n].join(" ");
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert!(row(0).starts_with("count-in 0:00.0 Helix Program 5"), "{rows:?}");
    assert!(row(1).starts_with("count-in 0:00.0 TimeLine Program 1"), "{rows:?}");
    assert!(row(2).starts_with("2.1 0:04.0 Helix Program 12") && row(2).ends_with("Chorus"), "{rows:?}");
    assert!(row(3).starts_with("2.2 0:04.5 Helix CC 4 · 0 to 126 in 0.4 s"), "{rows:?}");
    assert!(row(4).starts_with("2.3 0:05.0 TimeLine Program 9"), "{rows:?}");

    rig.click(rig.panel().show.cues[4].1.center(), NONE);
    assert!((rig.app.session().view().cursor - 3.0).abs() < 1e-6, "{}", rig.app.session().view().cursor);
    // One in the count-in is where the music starts.
    rig.click(rig.panel().show.cues[0].1.center(), NONE);
    assert_eq!(rig.app.session().view().cursor, 0.0);
    // Rendering shows the files again.
    rig.click(rig.panel().render.center(), NONE);
    assert!(rig.panel().show.cues.is_empty());
    rig.rendered();
}

#[test]
fn what_would_spoil_the_set_is_told_with_what_helps() {
    let mut rig = show("show-notes");
    let (click, bass, kick) = (rig.id_of("Click"), rig.id_of("Bass"), rig.id_of("Kick"));
    rig.app.session_mut().run("track.set_mute", json!({ "on": true, "tracks": id(click).to_string() })).unwrap();
    rig.click(rig.cell(bass, Range::Song), NONE);
    rig.click(rig.cell(kick, Range::Song), NONE);
    rig.settle();
    let notes = rig.app.render_notes();
    assert_eq!(
        notes,
        [
            "“Click” is muted: its file is silent",
            "“Kick” is in the file of “Drums” and in one of its own",
            "“Bass” is in none of the files",
        ]
    );
    rig.look_at("notes", rig.panel().output);
    help(&mut rig, "is muted");
    assert!(!rig.app.session().project().track(id(click)).unwrap().props.mute);
    assert_eq!(rig.app.render_notes(), notes[1..]);
    help(&mut rig, "one of its own");
    assert!(!rig.app.render_ticks().contains(&(kick, Range::Song)));
    help(&mut rig, "“Bass”");
    assert!(rig.app.render_ticks().contains(&(bass, Range::Song)));
    assert_eq!(rig.app.render_notes(), [] as [String; 0]);

    // A folder nothing is ticked of is told as one; the click that is not ticked, ticked.
    let drums = rig.id_of("Drums");
    rig.click(rig.cell(drums, Range::Song), NONE);
    rig.click(rig.cell(click, Range::Song), NONE);
    rig.settle();
    assert!(rig.app.render_notes().iter().any(|n| n.starts_with("“Drums”")), "{:?}", rig.app.render_notes());
    help(&mut rig, "none of the files");
    help(&mut rig, "No click");
    assert_eq!(rig.app.render_notes(), [] as [String; 0]);
}

#[test]
fn the_files_are_read_back_and_one_that_is_not_right_is_red_with_why() {
    let mut rig = show("show-check");
    checked(&mut rig);
    let read = rig.app.render_checks().pop().flatten().expect("four files are read back");
    assert_eq!((read.files, read.faults.len()), (4, 0), "{read:?}");
    let texts = output(&rig);
    let line = "Checked: all equally long, the click in place at every section, the sections and the first pedal change in time";
    assert!(texts.iter().any(|t| t == line), "{texts:?}");
    rig.look("right");

    let click = rig.id_of("Click");
    rig.app.session_mut().run("track.set_mute", json!({ "on": true, "tracks": id(click).to_string() })).unwrap();
    rig.settle();
    checked(&mut rig);
    let read = rig.app.render_checks().pop().flatten().unwrap();
    assert_eq!(read.faults.iter().map(|f| (f.file, f.why.as_str())).collect::<Vec<_>>(), [(2, "is silent")]);
    assert!(rig.app.message().ends_with("rendered, and 1 file is not right"), "{}", rig.app.message());
    let texts = output(&rig);
    assert!(texts.iter().any(|t| t == "Checked: the file of “Click” is silent. The others are right"), "{texts:?}");
    rig.look("wrong");

    // Nothing is said of one file.
    let bass = rig.id_of("Bass");
    for source in rig.app.render_ticks().into_iter().map(|t| t.0).filter(|s| *s != bass).collect::<Vec<_>>() {
        rig.click(rig.cell(source, Range::Song), NONE);
    }
    checked(&mut rig);
    assert_eq!(rig.app.render_checks().pop(), Some(None));
}
