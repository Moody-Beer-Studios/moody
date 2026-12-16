//! Moody's own instruments in the window (design page `#sampler`): the Drum machine's pads
//! and the Sampler's sound in the detail column.

use crate::rig::*;
use eframe::egui::{Key, Modifiers};
use moody_model::PadSound;
use serde_json::json;

const NONE: Modifiers = Modifiers::NONE;

/// A rig with an audio track and an instrument track of `kind` under it, its fx open in the
/// mixer's detail column.
fn with_instrument(test: &str, kind: &str) -> Rig {
    let mut rig = Rig::simulated(test, vec![wav(&format!("{test}-one.wav"))]);
    rig.app.session_mut().run("track.add_instrument", json!({ "kind": kind })).unwrap();
    rig.frame(vec![], NONE);
    rig.open_mixer();
    rig.click(rig.strip(1).fx[0].1.center(), NONE);
    rig.wait(0.3);
    rig
}

fn pads(rig: &Rig) -> Vec<moody_model::Pad> {
    rig.tracks()[1].props.fx[0].pads.clone()
}

#[test]
fn a_drum_machine_shows_its_pads_and_a_click_selects_one_and_plays_its_key() {
    let mut rig = with_instrument("instruments-pads", "drums");
    let fx = rig.tracks()[1].props.fx[0].id;
    let params = rig.mixer().params.unwrap();
    let texts = rig.texts_in(params.rect);
    for want in ["Kick", "Snare", "Closed hat", "Shaker", "Pad 16", "Kick · C2", "Tune"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
    assert!(!texts.iter().any(|t| t == "Snares"), "only the selected pad's rows: {texts:?}");
    rig.look_at("kit", params.rect);
    // Pad 3, the snare, is the third of the bottom row.
    let snare = rig.app.pad_rect(2).unwrap();
    rig.click(snare.center(), NONE);
    assert_eq!(rig.app.pad_shown(fx), 2);
    assert_eq!(rig.app.pads_played(), [38], "the snare's key is played");
    let heard = rig.app.hear_device(0.2);
    assert!(heard.iter().any(|x| x.abs() > 0.01), "the snare sounds through the track");
    let texts = rig.texts_in(rig.mixer().params.unwrap().rect);
    for want in ["Snare · D2", "Tune"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
    rig.look_at("snare", rig.mixer().params.unwrap().rect);
}

#[test]
fn files_dropped_on_a_pad_are_its_sound_and_fill_the_empty_pads_after_it() {
    let mut rig = with_instrument("instruments-drop", "drums");
    let tracks = rig.tracks().len();
    let one = wav("Snap.wav");
    rig.drop_file(&one, rig.app.pad_rect(0).unwrap().center());
    assert_eq!(rig.tracks().len(), tracks, "the file is not a track");
    assert_eq!(pads(&rig)[0].sound, Some(PadSound::File(one.to_string_lossy().into_owned())));
    assert_eq!(pads(&rig)[0].name, "Snap");
    let texts = rig.texts_in(rig.mixer().params.unwrap().rect);
    assert!(!texts.iter().any(|t| t == "Drive"), "a sampled pad has no Character row: {texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("waveform · ")), "the pad's picture: {texts:?}");
    rig.look_at("sample", rig.mixer().params.unwrap().rect);
    rig.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(pads(&rig)[0].name, "Kick", "one undo step");
}

#[test]
fn a_pads_menu_renames_it_and_its_drum_grid_row_follows() {
    let mut rig = with_instrument("instruments-menu", "drums");
    let fx = rig.tracks()[1].props.fx[0].id;
    let pad = rig.app.pad_rect(12).unwrap();
    rig.right_click(pad.center(), NONE);
    assert_eq!(rig.app.pad_shown(fx), 12, "the pad is selected");
    let ids = rig.menu_ids();
    for want in ["drums.set_pad_sound", "drums.rename_pad", "drums.set_pad_key", "drums.set_pad_choke", "drums.clear_pad"] {
        assert!(ids.contains(&want), "{want} in {ids:?}");
    }
    rig.choose("Rename a pad…");
    rig.text("Shaker 2");
    rig.key(Key::Enter, NONE);
    assert_eq!(pads(&rig)[12].name, "Shaker 2");
    let map = rig.app.drum_map_of_track(rig.tracks()[1].id).unwrap();
    assert!(map.iter().any(|name| name == "Shaker 2"), "{map:?}");
    rig.right_click(rig.app.pad_rect(12).unwrap().center(), NONE);
    rig.choose("Empty a pad");
    assert_eq!(pads(&rig)[12].sound, None);
}

#[test]
fn a_sound_dropped_on_the_samplers_picture_is_what_it_plays_over_the_keys() {
    let mut rig = with_instrument("instruments-sampler", "sampler");
    let params = rig.mixer().params.unwrap();
    let texts = rig.texts_in(params.rect);
    assert!(texts.iter().any(|t| t == "drop a sound here, or click to choose one"), "{texts:?}");
    rig.look_at("empty", params.rect);
    let file = wav("Rhodes C3.wav");
    rig.drop_file(&file, params.view.unwrap().center());
    assert_eq!(rig.tracks().len(), 2, "the file is not a track");
    assert_eq!(rig.tracks()[1].props.fx[0].file.as_deref(), Some(file.to_string_lossy().as_ref()));
    rig.wait(0.5);
    let params = rig.mixer().params.unwrap();
    let texts = rig.texts_in(params.rect);
    assert!(texts.iter().any(|t| t.contains("Rhodes C3.wav · 4.00 s · root C4")), "{texts:?}");
    for want in ["Root", "Plays", "While held", "Attack", "start", "end"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
    rig.look_at("sound", params.rect);
}

#[test]
fn an_item_sliced_from_its_menu_fills_a_drum_machine_whose_part_plays_the_slices() {
    let file = crate::window::transients::hits_wav("instruments-slice.wav", 0.6, 0.25);
    let mut rig = Rig::open("instruments-slice", vec![file.clone()]);
    rig.analysed();
    rig.click(rig.at(1.0, 0, 0.6), NONE);
    rig.right_click(rig.at(1.0, 0, 0.6), NONE);
    rig.choose("Slice to a drum machine");
    let tracks = rig.tracks();
    assert_eq!(tracks.len(), 2, "a track of its own");
    let pads = &tracks[1].props.fx[0].pads;
    let sliced = pads.iter().filter(|p| matches!(&p.sound, Some(PadSound::Slice { .. }))).count();
    assert_eq!(sliced, 14, "a pad a hit: {pads:?}");
    let Some(PadSound::Slice { file: path, .. }) = &pads[0].sound else { panic!() };
    assert_eq!(std::fs::canonicalize(path).unwrap(), std::fs::canonicalize(&file).unwrap(), "found from the project's folder");
    assert!(rig.items(0)[0].mute);
    assert_eq!(rig.undo_title().as_deref(), Some("Slice to a drum machine"));
    rig.look("sliced");
    rig.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(rig.tracks().len(), 1);
}

/// The rect of the selected pad's button `n`: Sound…, Sample…, Record…, Own track.
fn pad_tool(rig: &Rig, n: usize) -> eframe::egui::Rect {
    rig.mixer().params.unwrap().pad_tools[n].1
}

#[test]
fn a_drum_machines_window_shows_its_pads_beside_the_selected_pads_values_and_its_buttons() {
    let mut rig = with_instrument("instruments-window", "drums");
    let fx = rig.tracks()[1].props.fx[0].id;
    rig.click(rig.mixer().params.unwrap().to_window.unwrap().center(), NONE);
    let window = rig.app.fx_window(fx).unwrap();
    let (view, list) = (window.params.view.unwrap(), window.params.list);
    assert!(view.right() < list.left(), "the pads beside the values: {view:?} {list:?}");
    assert!(window.params.pad_tools.iter().all(|(_, r)| r.left() >= view.right()), "the buttons over the values");
    let texts = rig.texts_in(window.rect);
    assert!(texts.iter().any(|t| t.starts_with("level · ")), "the kick's picture: {texts:?}");
    for want in ["Sound…", "Sample…", "Record…", "Own track", "Kick · C2", "Tune"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
    rig.look_at("window", window.rect.expand(6.0));
}

#[test]
fn own_track_plays_the_selected_pad_on_a_new_track_and_back_to_kit_takes_it_away() {
    let mut rig = with_instrument("instruments-out", "drums");
    let kit = rig.tracks()[1].id;
    rig.click(rig.app.pad_rect(2).unwrap().center(), NONE);
    rig.click(pad_tool(&rig, 3).center(), NONE);
    let tracks = rig.tracks();
    assert_eq!(tracks.len(), 3, "a track for the pad");
    assert_eq!(tracks[2].props.name, "Snare");
    assert_eq!(tracks[2].props.midi_in.as_ref().and_then(|m| m.track), Some(kit), "it hears the kit's MIDI");
    assert_eq!(pads(&rig)[2].out, Some(tracks[2].id));
    let texts = rig.texts_in(rig.mixer().params.unwrap().rect);
    assert!(texts.iter().any(|t| t == "Back to kit"), "{texts:?}");
    rig.look_at("out", rig.mixer().params.unwrap().rect);
    rig.click(pad_tool(&rig, 3).center(), NONE);
    assert_eq!(rig.tracks().len(), 2, "the pad's track is gone");
    assert_eq!(pads(&rig)[2].out, None);
}

#[test]
fn record_on_a_pad_records_the_inputs_until_stop_and_puts_the_take_on_the_pad() {
    let mut rig = with_instrument("instruments-record", "drums");
    rig.click(rig.app.pad_rect(5).unwrap().center(), NONE);
    rig.click(pad_tool(&rig, 2).center(), NONE);
    assert!(rig.texts_in(pad_tool(&rig, 2)).iter().any(|t| t == "Stop"), "{}", rig.app.message());
    rig.wait(0.5);
    rig.click(pad_tool(&rig, 2).center(), NONE);
    let Some(PadSound::File(path)) = pads(&rig)[5].sound.clone() else { panic!("{:?} {}", pads(&rig)[5], rig.app.message()) };
    assert!(std::path::Path::new(&path).exists(), "{path}");
    assert!(rig.texts_in(pad_tool(&rig, 2)).iter().any(|t| t == "Record…"));
}

#[test]
fn a_click_on_the_samplers_keys_plays_that_key_on_its_track() {
    let mut rig = with_instrument("instruments-keys", "sampler");
    rig.drop_file(&wav("Rhodes C3.wav"), rig.mixer().params.unwrap().view.unwrap().center());
    rig.wait(0.5);
    let view = rig.mixer().params.unwrap().view.unwrap();
    // The keys span the view's width under the sound: the fifteen white keys from C3, the
    // octave under the root's; G4 is the twelfth.
    let white = (view.width() - 4.0) / 15.0;
    rig.click(eframe::egui::pos2(view.left() + 2.0 + white * 11.5, view.bottom() - 8.0), NONE);
    assert_eq!(rig.app.pads_played().last(), Some(&67));
    let heard = rig.app.hear_device(0.3);
    assert!(heard.iter().any(|x| x.abs() > 0.01), "it sounds through the track");
    rig.look_at("keys", rig.mixer().params.unwrap().rect);
}

#[test]
fn a_piano_track_shows_the_pianos_settings_as_rows() {
    let mut rig = with_instrument("instruments-piano", "piano");
    assert_eq!(rig.tracks()[1].props.name, "Piano");
    let params = rig.mixer().params.unwrap();
    let texts = rig.texts_in(params.rect);
    for want in ["Hardness", "Room", "Sympathetic", "Phantoms", "Stretch", "Variation", "Action noise", "Level"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
    rig.look_at("rows", params.rect);
}
