//! Channel formats in the window (E-8): the word at the right of a strip's output row
//! says and switches a track's format, as one undo step; a mono track's meter has one bar;
//! the palette offers the two formats. No window is opened and no audio device is used.

use eframe::egui::{Key, Modifiers};
use moody_model::ChannelFormat;

mod rig;
use rig::*;

const NONE: Modifiers = Modifiers::NONE;

#[test]
fn the_format_word_on_a_strip_switches_its_track_and_the_mono_meter_has_one_bar() {
    let paths = vec![flat("formats-strip-one.wav", 0.5), flat("formats-strip-two.wav", 0.5)];
    let mut rig = Rig::simulated("formats-strip", paths);
    rig.open_mixer();
    let (a, b) = (rig.strip(0), rig.strip(1));
    assert_eq!(rig.texts_in(a.format.unwrap()), ["stereo"]);
    rig.click(a.format.unwrap().center(), NONE);
    assert_eq!(rig.tracks()[0].props.format, ChannelFormat::Mono);
    assert_eq!(rig.tracks()[1].props.format, ChannelFormat::Stereo);
    assert_eq!(rig.undo_title(), Some("Set track channel format".into()));
    // The word says it, and the output beside it is still there to read.
    assert_eq!(rig.texts_in(a.format.unwrap()), ["mono"]);
    assert_eq!(rig.texts_in(a.output), ["→ Master"]);
    assert_eq!(rig.texts_in(b.format.unwrap()), ["stereo"]);

    rig.key(Key::Space, NONE);
    rig.wait(0.3);
    rig.wait(0.3);
    let (mono, stereo) = (rig.meter(0), rig.meter(1));
    assert_eq!((mono.channels, stereo.channels), (1, 2));
    // Both sides of the file are at half: the one bar reads what each side of the other does.
    assert!((mono.db[0] - stereo.db[0]).abs() < 0.1, "{:?} {:?}", mono.db, stereo.db);
    rig.key(Key::Space, NONE);

    // And back; undo and redo go through it too.
    rig.click(a.format.unwrap().center(), NONE);
    assert_eq!(rig.tracks()[0].props.format, ChannelFormat::Stereo);
    rig.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(rig.tracks()[0].props.format, ChannelFormat::Mono);
}

#[test]
fn the_palette_offers_mono_and_stereo_for_the_selected_tracks() {
    let mut rig = Rig::with_tracks("formats-palette", &["Kick", "Bass"]);
    let ids = rig.track_ids();
    rig.app.session_mut().view_mut().selection.tracks = ids.iter().copied().collect();
    rig.app.run_menu("track.set_format");
    rig.frame(vec![], NONE);
    assert!(rig.shows("Mono") && rig.shows("Stereo"));
    rig.text("mono");
    rig.key(Key::Enter, NONE);
    assert!(rig.tracks().iter().all(|t| t.props.format == ChannelFormat::Mono));
    assert_eq!(rig.undo_title(), Some("Set track channel format".into()));
}

#[test]
fn the_format_word_in_a_header_switches_its_track_as_one_undo_step() {
    let mut rig = Rig::with_tracks("formats-header", &["Kick", "Bass"]);
    let format = rig.head(0).format.expect("a header of the default height has its second line");
    assert_eq!(rig.texts_in(format), ["stereo"]);
    rig.click(format.center(), NONE);
    assert_eq!(rig.tracks()[0].props.format, ChannelFormat::Mono);
    assert_eq!(rig.tracks()[1].props.format, ChannelFormat::Stereo, "only the track clicked");
    assert_eq!(rig.undo_title(), Some("Set track channel format".into()));
    assert_eq!(rig.texts_in(format), ["mono"]);
    rig.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(rig.tracks()[0].props.format, ChannelFormat::Stereo, "one undo step puts it back");
    assert_eq!(rig.texts_in(rig.head(0).format.unwrap()), ["stereo"]);
}
