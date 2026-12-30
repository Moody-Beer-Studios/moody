//! Moody's built-in processors in the mixer: added from a strip, their pictures worked by
//! hand (an EQ's handles, its thumbnail), values typed in their rows, and what they
//! measure moving while the simulated device plays. No audio device is opened.

use crate::rig::*;
use eframe::egui::{self, Key, Modifiers, Pos2, Rect, vec2};
use moody_model::{FxId, FxKind};

const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };

/// The value a built-in on track `row`, place `n`, stores for `name`.
fn param(rig: &Rig, row: usize, n: usize, name: &str) -> Option<f64> {
    let FxKind::Builtin { params, .. } = &rig.tracks()[row].props.fx[n].kind else { panic!("not a built-in") };
    params.get(name).copied()
}

/// Opens the panel of the fx at place `n` on the strip of track `row`.
fn open(rig: &mut Rig, row: usize, n: usize) -> FxId {
    let (id, rect) = rig.strip(row).fx[n];
    rig.click(rect.center(), NONE);
    assert_eq!(rig.app.open_fx(), Some(id));
    id
}

/// A rig whose first track has these built-ins, with the mixer open.
fn with(test: &str, kinds: &[&str]) -> Rig {
    let mut rig = Rig::new(test);
    for kind in kinds {
        rig.on_track(0, "fx.add", serde_json::json!({ "kind": kind }));
    }
    rig.open_mixer();
    rig
}

fn wheel(rig: &mut Rig, at: Pos2, dy: f32) {
    rig.move_to(at, NONE);
    let event = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, dy),
        modifiers: NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    rig.frame(vec![egui::Event::PointerMoved(at), event], NONE);
}

#[test]
fn each_built_in_is_added_from_the_plus_row_and_opens_its_own_panel() {
    let mut rig = Rig::new("builtins-add");
    rig.open_mixer();
    let kinds = [
        ("EQ", "eq", "Frequency"),
        ("Compressor", "compressor", "Threshold"),
        ("Limiter", "limiter", "Ceiling"),
        ("Reverb", "reverb", "Decay"),
        ("Analyser", "analyser", "Slope"),
        ("Loudness", "loudness", "Integrated"),
        ("Gate", "gate", "Hysteresis"),
        ("Saturator", "saturator", "Drive"),
        ("Delay", "delay", "Feedback"),
        ("Tuner", "tuner", "Reference"),
        ("Shimmer", "shimmer", "Pitch"),
        ("Plate", "plate", "Cuts"),
        ("Spring", "spring", "Drip"),
        ("Gated reverb", "gated", "Threshold"),
        ("Reverse reverb", "reverse", "Curve"),
        ("Convolution", "convolution", "Stretch"),
        ("Cloud", "cloud", "Density"),
        ("Tape echo", "tape", "Flutter"),
        ("Pitch delay", "pitch_delay", "Pitch"),
        ("Reverse delay", "reverse_delay", "Smooth"),
        ("Multi-tap", "multi_tap", "Swing"),
        ("Granular delay", "granular_delay", "Scatter"),
        ("Stutter", "stutter", "Gate"),
        ("Overdrive", "overdrive", "Tight"),
        ("Distortion", "distortion", "Clip"),
        ("Fuzz", "fuzz", "Bias"),
        ("Chorus", "chorus", "Voices"),
        ("Flanger", "flanger", "Delay"),
        ("Phaser", "phaser", "Stages"),
        ("Vibrato", "vibrato", "Rise"),
        ("Tremolo", "tremolo", "Mode"),
        ("Amp", "amp", "Presence"),
        ("Cab", "cab", "Blend"),
        ("Wah", "wah", "Pedal"),
        ("Octaver", "octaver", "Sub 1"),
        ("Synth", "synth", "Cutoff"),
        ("Pedal board", "board", "Width"),
    ];
    for (n, (title, kind, shown)) in kinds.into_iter().enumerate() {
        rig.click(rig.strip(1).fx_add.center(), NONE);
        rig.text(title);
        rig.key(Key::Enter, NONE);
        let chain = &rig.tracks()[1].props.fx;
        assert_eq!(chain.len(), n + 1);
        assert_eq!(chain[n].kind, FxKind::builtin(kind));
        let id = chain[n].id;
        // Opened from its row, scrolled into sight first where the list is full.
        rig.app.session_mut().view_mut().selection.tracks.clear();
        let strip = rig.strip(1);
        let Some((_, row)) = strip.fx.iter().find(|(f, _)| *f == id).copied() else {
            continue;
        };
        rig.click(row.center(), NONE);
        let params = rig.mixer().params.expect("its panel is open");
        let texts = rig.texts_in(params.rect);
        assert!(texts.contains(&title.to_string()) && texts.contains(&shown.to_string()), "{title}: {texts:?}");
        assert!(params.view.is_some(), "{title} has a picture of its own");
        rig.key(Key::Escape, NONE);
    }
}

#[test]
fn dragging_an_eq_handle_sets_frequency_and_gain_as_one_undo_step() {
    let mut rig = with("builtins-eq-drag", &["eq"]);
    open(&mut rig, 0, 0);
    let handle = rig.app.eq_handle(1).expect("band 2 has a handle");
    rig.drag(handle, handle + vec2(40.0, -30.0), NONE);
    let (freq, gain) = (param(&rig, 0, 0, "freq_2").unwrap(), param(&rig, 0, 0, "gain_2").unwrap());
    assert!(freq > 300.0 && gain > 6.0, "{freq} Hz, {gain} dB");
    assert!((rig.app.eq_handle(1).unwrap() - (handle + vec2(40.0, -30.0))).length() < 1.0, "the handle follows the pointer");
    assert_eq!(rig.undo_title(), Some("Set fx parameters".into()));
    rig.key(Key::Z, CMD);
    assert_eq!((param(&rig, 0, 0, "freq_2"), param(&rig, 0, 0, "gain_2")), (None, None), "one step takes both back");

    // With ⌥ up and down is its Q, narrower upwards.
    rig.drag(handle, handle - vec2(0.0, 40.0), ALT);
    assert!(param(&rig, 0, 0, "q_2").unwrap() > 1.5, "{:?}", param(&rig, 0, 0, "q_2"));
    assert_eq!(param(&rig, 0, 0, "freq_2"), None);
    // The wheel over a handle sets its Q too, one step once the wheel rests.
    rig.key(Key::Z, CMD);
    for _ in 0..3 {
        wheel(&mut rig, handle, 40.0);
    }
    assert!(param(&rig, 0, 0, "q_2").unwrap() > 1.0);
    rig.wait(1.0);
    assert_eq!(rig.undo_title(), Some("Set fx parameter".into()));
    rig.key(Key::Z, CMD);
    assert_eq!(param(&rig, 0, 0, "q_2"), None, "three turns of the wheel are one step");

    // A double click puts the band back as it came.
    rig.drag(handle, handle + vec2(-20.0, 20.0), NONE);
    rig.wait(1.0);
    let moved = rig.app.eq_handle(1).unwrap();
    rig.double_click(moved);
    assert_eq!((param(&rig, 0, 0, "freq_2"), param(&rig, 0, 0, "gain_2")), (Some(200.0), Some(0.0)));
}

#[test]
fn shift_pressed_and_let_go_while_dragging_an_eq_handle_makes_it_finer_from_there_without_a_jump() {
    let mut rig = with("builtins-eq-shift-mid-drag", &["eq"]);
    open(&mut rig, 0, 0);
    let handle = rig.app.eq_handle(1).expect("band 2 has a handle");
    // 10 right and 5 up plain, twice that with ⇧, and again plain: as 22 and 11 plain.
    let at = |rig: &Rig| rig.app.eq_handle(1).unwrap();
    let [down_was, down_is, up_was, up_is] = rig.drag_shift_mid_way(handle, vec2(10.0, -5.0), at);
    assert!((down_was - down_is).length() < 0.1 && (up_was - up_is).length() < 0.1, "⇧ pressed or let go moves nothing");
    assert!((down_was - (handle + vec2(10.0, -5.0))).length() < 1.0, "the plain part counted in full: {down_was:?}");
    assert!((at(&rig) - (handle + vec2(22.0, -11.0))).length() < 1.0, "{:?} from {handle:?}", at(&rig));
    assert_eq!(rig.undo_title(), Some("Set fx parameters".into()));
}

/// The line of the open list that says `text`.
fn line(rig: &Rig, text: &str) -> Rect {
    let list = rig.app.choice_list_layout().expect("a list is open");
    let line = list.lines.iter().find(|(t, _)| t == text);
    line.unwrap_or_else(|| panic!("no {text} in {:?}", list.lines)).1
}

/// Where the panel says `text`.
fn said(rig: &Rig, text: &str) -> Pos2 {
    let panel = rig.mixer().params.unwrap().rect;
    let found = rig.texts().into_iter().find(|(r, t)| t == text && panel.contains(r.center()));
    found.unwrap_or_else(|| panic!("no {text} in the panel")).0.center()
}

fn row(rig: &Rig, name: &str) -> Rect {
    let rows = rig.mixer().params.unwrap().rows;
    rows.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no row {name} in {rows:?}")).1
}

#[test]
fn an_eq_shows_the_values_of_the_band_held_and_its_buttons_hold_another() {
    let mut rig = with("builtins-eq-held", &["eq"]);
    let fx = open(&mut rig, 0, 0);
    let names = |rig: &Rig| rig.mixer().params.unwrap().rows.iter().map(|(n, _)| *n).collect::<Vec<_>>();
    assert_eq!(names(&rig), ["freq_1", "gain_1", "q_1"]);
    let face = |rig: &Rig| rig.mixer().params.unwrap().eq.unwrap();
    rig.click(face(&rig).bands[3].center(), NONE);
    assert_eq!((rig.app.held_band(fx), names(&rig)), (3, vec!["freq_4", "gain_4", "q_4"]));
    // A handle pressed holds its band too, and it stays held.
    let handle = rig.app.eq_handle(5).unwrap();
    rig.click(handle, NONE);
    rig.move_to(rig.head(0).name.center(), NONE);
    assert_eq!((rig.app.held_band(fx), names(&rig)), (5, vec!["freq_6", "gain_6", "q_6"]));
    // Its switch bypasses that band alone.
    rig.click(face(&rig).works.center(), NONE);
    assert_eq!((param(&rig, 0, 0, "on_6"), param(&rig, 0, 0, "on_1")), (Some(0.0), None));
    rig.click(face(&rig).works.center(), NONE);
    assert_eq!(param(&rig, 0, 0, "on_6"), Some(1.0));
}

#[test]
fn what_a_band_is_is_chosen_in_the_curve_heard_before_it_is_kept_and_one_undo_step() {
    let mut rig = with("builtins-eq-type", &["eq"]);
    let fx = open(&mut rig, 0, 0);
    let steps = rig.app.session().undo_len();
    let handle = rig.app.eq_handle(1).unwrap();
    rig.right_click(handle, NONE);
    assert_eq!(rig.app.held_band(fx), 1, "the band is held");
    let area = rig.app.choice_list_layout().unwrap().rect;
    assert!(rig.texts_in(area).iter().any(|t| t == "BAND 2"), "{:?}", rig.texts_in(area));
    // Each line rested on is played, and Escape gives back what was there.
    for kind in ["Low cut 12", "High shelf", "Notch"] {
        rig.move_to(line(&rig, kind).center(), NONE);
    }
    assert_eq!(param(&rig, 0, 0, "type_2"), Some(7.0), "it is heard");
    rig.key(Key::Escape, NONE);
    assert!(rig.app.choice_list_layout().is_none());
    assert_eq!((param(&rig, 0, 0, "type_2"), rig.app.session().undo_len()), (None, steps));
    assert_eq!(rig.app.open_fx(), Some(fx), "Escape closed the list only");
    // A click keeps one, however many were rested on.
    rig.right_click(handle, NONE);
    rig.move_to(line(&rig, "Notch").center(), NONE);
    rig.click(line(&rig, "High shelf").center(), NONE);
    assert_eq!((param(&rig, 0, 0, "type_2"), rig.app.session().undo_len()), (Some(4.0), steps + 1));
    // The name by the handle opens the same list, and the arrows go along it.
    let tag = rig.mixer().params.unwrap().eq.unwrap().tag;
    assert_eq!(rig.texts_in(tag), ["High shelf"]);
    rig.click(tag.center(), NONE);
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(param(&rig, 0, 0, "type_2"), Some(5.0));
    rig.key(Key::Enter, NONE);
    assert!(rig.app.choice_list_layout().is_none());
    assert_eq!((param(&rig, 0, 0, "type_2"), rig.app.session().undo_len()), (Some(5.0), steps + 2));
    rig.key(Key::Z, CMD);
    assert_eq!(param(&rig, 0, 0, "type_2"), Some(4.0));
}

#[test]
fn under_a_bands_types_it_is_bypassed_or_put_back_to_flat() {
    let mut rig = with("builtins-eq-flat", &["eq"]);
    open(&mut rig, 0, 0);
    let handle = rig.app.eq_handle(1).unwrap();
    rig.drag(handle, handle + vec2(20.0, -30.0), NONE);
    let freq = param(&rig, 0, 0, "freq_2");
    let at = rig.app.eq_handle(1).unwrap();
    rig.right_click(at, NONE);
    rig.click(line(&rig, "Back to flat").center(), NONE);
    assert_eq!((param(&rig, 0, 0, "gain_2"), param(&rig, 0, 0, "freq_2")), (Some(0.0), freq), "where it was, and flat");
    let at = rig.app.eq_handle(1).unwrap();
    rig.right_click(at, NONE);
    rig.click(line(&rig, "Bypass this band").center(), NONE);
    assert_eq!(param(&rig, 0, 0, "on_2"), Some(0.0));
    rig.right_click(at, NONE);
    rig.click(line(&rig, "Turn this band on").center(), NONE);
    assert_eq!(param(&rig, 0, 0, "on_2"), Some(1.0));
}

#[test]
fn a_cuts_handle_goes_up_and_down_by_its_q_and_it_has_no_gain() {
    let mut rig = with("builtins-eq-cut", &["eq"]);
    let fx = open(&mut rig, 0, 0);
    rig.app.session_mut().run("fx.set_param", serde_json::json!({ "fx": fx, "param": "type_1", "value": 1.0 })).unwrap();
    rig.settle();
    let names = rig.mixer().params.unwrap().rows.iter().map(|(n, _)| *n).collect::<Vec<_>>();
    assert_eq!(names, ["freq_1", "q_1"], "a gain it does not use is not shown");
    let handle = rig.app.eq_handle(0).unwrap();
    rig.drag(handle, handle + vec2(30.0, -30.0), NONE);
    assert!(param(&rig, 0, 0, "freq_1").unwrap() > 80.0 && param(&rig, 0, 0, "q_1").unwrap() > 1.5);
    assert!((rig.app.eq_handle(0).unwrap() - (handle + vec2(30.0, -30.0))).length() < 1.0, "the handle follows the pointer");
    assert_eq!(param(&rig, 0, 0, "gain_1").unwrap_or(0.0), 0.0, "a cut has no gain to drag");
}

#[test]
fn a_choice_opens_a_list_on_the_press_and_the_button_let_go_on_a_line_takes_it() {
    let mut rig = with("builtins-choice", &["pitch_delay"]);
    open(&mut rig, 0, 0);
    let steps = rig.app.session().undo_len();
    let pitch = row(&rig, "pitch");
    rig.click(pitch.center(), NONE);
    assert_eq!(rig.app.choice_list_layout().unwrap().lines.len(), 6);
    // Its row again closes it, as it was.
    rig.click(pitch.center(), NONE);
    assert!(rig.app.choice_list_layout().is_none());
    // Held, slid to a line and let go there.
    rig.press(pitch.center(), NONE);
    let to = line(&rig, "+5 st").center();
    rig.wait(0.3);
    rig.move_to(to, NONE);
    assert_eq!(param(&rig, 0, 0, "pitch"), Some(3.0), "heard while it is held");
    rig.release(to, NONE);
    assert!(rig.app.choice_list_layout().is_none());
    assert_eq!((param(&rig, 0, 0, "pitch"), rig.app.session().undo_len()), (Some(3.0), steps + 1));
    // Let go beside the list, or a press beside it: as it was.
    rig.press(pitch.center(), NONE);
    rig.wait(0.3);
    rig.move_to(line(&rig, "−5 st").center(), NONE);
    let beside = rig.head(0).name.center();
    rig.move_to(beside, NONE);
    rig.release(beside, NONE);
    assert!(rig.app.choice_list_layout().is_none());
    assert_eq!((param(&rig, 0, 0, "pitch"), rig.app.session().undo_len()), (Some(3.0), steps + 1));
}

#[test]
fn a_note_is_picked_from_a_grid_and_a_few_choices_stand_side_by_side() {
    let mut rig = with("builtins-notes", &["delay"]);
    open(&mut rig, 0, 0);
    let time = moody_ui::time_parts(row(&rig, "time"), "Time");
    rig.click(time.rest.center(), NONE);
    let list = rig.app.choice_list_layout().unwrap();
    assert!(rig.texts_in(list.rect).iter().any(|t| t == "dotted"));
    // From 1/8 D up is 1/4 D, and to its left the triplet.
    rig.key(Key::ArrowUp, NONE);
    rig.key(Key::ArrowLeft, NONE);
    rig.key(Key::Enter, NONE);
    let note = param(&rig, 0, 0, "note").unwrap() as usize;
    assert_eq!(moody_dsp::fx::delay::NOTES[note], "1/4 T");
    let mode = row(&rig, "mode");
    let buttons = moody_ui::choice_sides(mode, "Mode", 0.0, moody_dsp::fx::delay::MODES).expect("three short words");
    rig.click(buttons[2].center(), NONE);
    assert_eq!(param(&rig, 0, 0, "mode"), Some(2.0));
    rig.click(buttons[1].center(), NONE);
    assert_eq!(param(&rig, 0, 0, "mode"), Some(1.0));
    let steps = rig.app.session().undo_len();
    rig.click(buttons[1].center(), NONE);
    assert_eq!(rig.app.session().undo_len(), steps, "the one chosen already is no step");
}

#[test]
fn a_time_goes_from_a_note_to_its_own_and_back_without_a_jump_one_undo_step_each() {
    let mut rig = with("builtins-time", &["delay"]);
    open(&mut rig, 0, 0);
    let steps = rig.app.session().undo_len();
    let time = row(&rig, "time");
    let parts = moody_ui::time_parts(time, "Time");
    // 1/8 D at the song's 120.
    let said = rig.texts_in(time);
    assert!(said.contains(&"1/8 D".to_string()) && said.contains(&"375 ms".to_string()), "{said:?}");
    rig.click(parts.note.center(), NONE);
    assert_eq!(rig.app.session().undo_len(), steps, "lit already");
    rig.click(parts.own.center(), NONE);
    assert_eq!((param(&rig, 0, 0, "note"), param(&rig, 0, 0, "time")), (Some(0.0), Some(375.0)));
    assert_eq!(rig.app.session().undo_len(), steps + 1);
    let from = time.center();
    rig.drag(from, from + vec2(30.0, 0.0), NONE);
    assert!(param(&rig, 0, 0, "time").unwrap() > 600.0);
    rig.key(Key::Z, CMD);
    // A value is typed as any other's is.
    rig.wait(1.0);
    rig.click(moody_ui::value_rect(time).center(), NONE);
    rig.text("260");
    rig.key(Key::Enter, NONE);
    assert_eq!(param(&rig, 0, 0, "time"), Some(260.0));
    rig.click(parts.note.center(), NONE);
    assert_eq!(moody_dsp::fx::delay::NOTES[param(&rig, 0, 0, "note").unwrap() as usize], "1/8", "the nearest");
    assert_eq!(param(&rig, 0, 0, "time"), Some(260.0), "its own is kept");
    // Off is not in the list: it is the button beside the note.
    rig.click(parts.rest.center(), NONE);
    assert!(rig.app.choice_list_layout().unwrap().lines.iter().all(|(name, _)| name != "Off"));
}

#[test]
fn the_cuts_are_one_bar_whose_ends_move_alone_or_both_from_between_them() {
    let mut rig = with("builtins-cuts", &["reverb"]);
    open(&mut rig, 0, 0);
    let steps = rig.app.session().undo_len();
    let cuts = row(&rig, "low_cut");
    assert!(!rig.mixer().params.unwrap().rows.iter().any(|(n, _)| *n == "high_cut"), "they share it");
    let x = |hz: f64| cuts.left() + cuts.width() * moody_ui::cuts_at(hz) as f32;
    let at = |x: f32| egui::pos2(x, cuts.bottom() - 7.0);
    let both = |rig: &Rig| (param(rig, 0, 0, "low_cut").unwrap_or(100.0), param(rig, 0, 0, "high_cut").unwrap_or(8000.0));
    assert!(rig.texts_in(cuts).contains(&"100 – 8.0k Hz".to_string()), "{:?}", rig.texts_in(cuts));
    // From between them both go, as wide as they were, one undo step.
    rig.drag(at(x(1000.0)), at(x(1000.0) + 12.0), NONE);
    let (low, high) = both(&rig);
    assert!(low > 120.0 && (high / low - 80.0).abs() < 0.1, "{low} – {high}");
    assert_eq!(rig.app.session().undo_len(), steps + 1);
    rig.key(Key::Z, CMD);
    assert_eq!(both(&rig), (100.0, 8000.0));
    // An end alone, to where it cuts nothing.
    rig.wait(1.0);
    rig.drag(at(x(100.0)), at(x(100.0) - 80.0), NONE);
    assert_eq!(both(&rig), (20.0, 8000.0));
    assert!(rig.texts_in(cuts).contains(&"up to 8.00 kHz".to_string()), "{:?}", rig.texts_in(cuts));
    // The words are typed: what is said there is the high end now.
    rig.wait(1.0);
    rig.click(moody_ui::value_rect(cuts).center(), NONE);
    rig.text("5k");
    rig.key(Key::Enter, NONE);
    assert_eq!(both(&rig), (20.0, 5000.0));
    // A double click puts both back, one undo step.
    rig.wait(1.0);
    let steps = rig.app.session().undo_len();
    rig.double_click(at(x(1000.0)));
    assert_eq!((both(&rig), rig.app.session().undo_len()), ((100.0, 8000.0), steps + 1));
}

#[test]
fn the_eq_thumbnail_opens_the_strips_first_eq_or_adds_one() {
    let mut rig = with("builtins-thumb", &["utility"]);
    let thumb = rig.strip(0).eq;
    assert_eq!(rig.texts_in(thumb), ["+ EQ"]);
    rig.click(thumb.center(), NONE);
    let chain = &rig.tracks()[0].props.fx;
    assert_eq!(chain.len(), 2);
    assert_eq!(chain[0].kind, FxKind::builtin("eq"), "at the head of the chain");
    let eq = chain[0].id;
    assert_eq!(rig.app.open_fx(), Some(eq), "and open");
    assert!(rig.texts_in(rig.strip(0).eq).is_empty(), "the thumbnail draws the curve now");
    rig.click(thumb.center(), NONE);
    assert_eq!(rig.app.open_fx(), None, "a second click closes it");
    rig.click(thumb.center(), NONE);
    assert_eq!(rig.app.open_fx(), Some(eq));
    assert_eq!(rig.tracks()[0].props.fx.len(), 2, "it opens the EQ there is, and adds no other");
    // The master's too.
    rig.click(rig.master().eq.center(), NONE);
    let master = &rig.app.session().project().props.master.fx;
    assert_eq!(master[0].kind, FxKind::builtin("eq"));
}

#[test]
fn a_value_is_typed_in_its_row() {
    let mut rig = with("builtins-type", &["eq"]);
    open(&mut rig, 0, 0);
    let rows = rig.mixer().params.unwrap().rows;
    let (_, freq) = rows.iter().find(|(name, _)| *name == "freq_1").copied().unwrap();
    let value = moody_ui::value_rect(freq).center();
    rig.click(value, NONE);
    assert_eq!(rig.app.level_typed(), Some("80.0 Hz"));
    rig.text("1.5k");
    rig.key(Key::Enter, NONE);
    assert_eq!(param(&rig, 0, 0, "freq_1"), Some(1500.0));
    assert!(rig.texts_in(freq).contains(&"1.50 kHz".to_string()));
    // Escape leaves it as it was; what cannot be read is said.
    rig.click(value, NONE);
    rig.text("200");
    rig.key(Key::Escape, NONE);
    assert_eq!(param(&rig, 0, 0, "freq_1"), Some(1500.0));
    rig.click(value, NONE);
    rig.text("loud");
    rig.key(Key::Enter, NONE);
    assert!(rig.app.message().contains("not a value"), "{}", rig.app.message());
    assert_eq!(param(&rig, 0, 0, "freq_1"), Some(1500.0));
    // A drag along the row is on octaves: as far again doubles it again.
    let span = freq.width();
    let start = egui::pos2(freq.left() + 20.0, freq.top() + 24.0);
    rig.drag(start, start + vec2(span / 10.0, 0.0), NONE);
    let once = param(&rig, 0, 0, "freq_1").unwrap();
    assert!((once / 1500.0 - 2f64.powf(1000f64.log2() / 10.0)).abs() < 0.01, "{once}");
}

/// The text of the open panel's picture.
fn view_texts(rig: &Rig) -> Vec<String> {
    let params = rig.mixer().params.unwrap();
    rig.texts_in(params.view.unwrap())
}

/// The gain reduction a panel's picture shows, dB.
fn reduction(rig: &Rig) -> f64 {
    let texts = view_texts(rig);
    let text = texts.iter().find(|t| t.ends_with(" dB") && t.chars().next().is_some_and(|c| c == '−' || c == '0')).unwrap();
    text.trim_end_matches(" dB").replace('−', "-").parse().unwrap()
}

#[test]
fn what_built_ins_measure_moves_while_the_simulated_device_plays_and_stands_still_when_stopped() {
    let mut rig = Rig::simulated("builtins-readouts", vec![wav("builtins-readouts.wav")]);
    for kind in ["compressor", "analyser", "loudness"] {
        rig.on_track(0, "fx.add", serde_json::json!({ "kind": kind }));
    }
    let comp = rig.tracks()[0].props.fx[0].id.to_string();
    rig.app.session_mut().run("fx.set_param", serde_json::json!({ "fx": comp, "param": "threshold", "value": -40.0 })).unwrap();
    rig.open_mixer();

    // The compressor's gain reduction.
    open(&mut rig, 0, 0);
    assert_eq!(reduction(&rig), 0.0);
    rig.key(Key::Space, NONE);
    rig.wait(0.3);
    let first = reduction(&rig);
    assert!(first < -10.0, "{first}");
    rig.key(Key::Space, NONE);
    // Stopped, the chain rings out: the compressor lets go as it does of any silence.
    rig.wait(1.0);
    assert_eq!(reduction(&rig), 0.0, "nothing is reduced while nothing plays");
    rig.wait(0.5);
    assert_eq!(reduction(&rig), 0.0);

    // The analyser's spectrum.
    open(&mut rig, 0, 1);
    rig.key(Key::Space, NONE);
    rig.wait(0.2);
    let (level, takes) = rig.app.open_spectrum().expect("the analyser shows a spectrum");
    rig.wait(0.2);
    let (_, later) = rig.app.open_spectrum().unwrap();
    assert!(level > -40.0 && later > takes, "{level} dB, {takes} then {later}");
    rig.key(Key::Space, NONE);
    rig.wait(0.1);
    let stopped = rig.app.open_spectrum().unwrap();
    rig.wait(0.5);
    rig.wait(0.5);
    assert_eq!(rig.app.open_spectrum().unwrap(), stopped, "a stopped spectrum stands still");

    // The loudness meter measured what played so far; its Reset starts it again, and it
    // reads anew as it plays, and stays when stopped.
    open(&mut rig, 0, 2);
    let view = rig.mixer().params.unwrap().view.unwrap();
    let button = moody_ui::loudness_reset(view);
    assert!(rig.texts_in(button).contains(&"Reset".to_string()));
    assert!(!view_texts(&rig).contains(&"—".to_string()), "{:?}", view_texts(&rig));
    rig.click(button.center(), NONE);
    rig.wait(0.1);
    assert_eq!(view_texts(&rig).iter().filter(|t| *t == "—").count(), 5, "{:?}", view_texts(&rig));
    rig.key(Key::Space, NONE);
    rig.wait(0.5);
    rig.wait(0.5);
    let playing = view_texts(&rig);
    let integrated = playing[playing.iter().position(|t| t == "Integrated").unwrap() + 2].clone();
    assert!(integrated.starts_with('−'), "{playing:?}");
    rig.key(Key::Space, NONE);
    rig.wait(0.1);
    let stopped = view_texts(&rig);
    rig.wait(0.5);
    assert_eq!(view_texts(&rig), stopped);
}

#[test]
fn a_multi_taps_pattern_is_made_in_its_picture() {
    let mut rig = with("builtins-multi-tap", &["multi_tap"]);
    open(&mut rig, 0, 0);
    let params = rig.mixer().params.unwrap();
    let texts = rig.texts_in(params.rect);
    assert!(texts.contains(&"7 taps · 1/16".to_string()), "{texts:?}");
    assert!(!texts.iter().any(|t| t.starts_with("Step ") || t.starts_with("Side ")), "the steps are not rows: {texts:?}");

    // A click on an empty step puts a tap there, in the middle.
    let (cell, bar) = rig.app.tap_cell(1).unwrap();
    assert_eq!(bar, Rect::NOTHING);
    rig.click(cell.center(), NONE);
    assert_eq!((param(&rig, 0, 0, "step_2"), param(&rig, 0, 0, "side_2")), (Some(70.0), Some(0.0)));
    assert!(rig.texts_in(params.rect).contains(&"8 taps · 1/16".to_string()));

    // Dragged up, it is louder, as one undo step; let go where it was pressed, it is the same.
    let (_, bar) = rig.app.tap_cell(1).unwrap();
    let reach = rig.app.tap_cell(0).unwrap().1.height() / 0.9;
    rig.drag(bar.center(), bar.center() - vec2(0.0, 0.1 * reach), NONE);
    let level = param(&rig, 0, 0, "step_2").unwrap();
    assert!((level - 80.0).abs() < 1.0, "{level}");
    assert_eq!(rig.undo_title(), Some("Set fx parameter".into()));
    rig.key(Key::Z, CMD);
    assert_eq!(param(&rig, 0, 0, "step_2"), Some(70.0));

    // ⇧-click: to the left, then the right, and its bar hangs down from the line.
    rig.click(bar.center(), SHIFT);
    assert_eq!(param(&rig, 0, 0, "side_2"), Some(1.0));
    rig.click(bar.center(), SHIFT);
    assert_eq!(param(&rig, 0, 0, "side_2"), Some(2.0));
    let (_, hung) = rig.app.tap_cell(1).unwrap();
    assert!(hung.top() >= bar.center().y - 1.0, "below the line: {hung:?} against {bar:?}");
    rig.look_at("pattern", rig.mixer().params.unwrap().view.unwrap());

    // A click on a tap takes it away.
    rig.click(hung.center(), NONE);
    assert_eq!(param(&rig, 0, 0, "step_2"), Some(0.0));
}

#[test]
fn a_row_that_does_nothing_in_the_mode_chosen_is_not_there_and_keeps_its_value() {
    let mut rig = with("builtins-mode-rows", &["wah"]);
    open(&mut rig, 0, 0);
    let rows = |rig: &Rig| rig.mixer().params.unwrap().rows.iter().map(|(n, _)| *n).collect::<Vec<_>>();
    assert_eq!(rows(&rig), ["mode", "pedal", "range", "peak", "mix"]);
    let pedal = row(&rig, "pedal");
    rig.drag(pedal.center() + vec2(0.0, 6.0), pedal.center() + vec2(30.0, 6.0), NONE);
    let set = param(&rig, 0, 0, "pedal").unwrap();
    let auto = said(&rig, "Auto");
    rig.click(auto, NONE);
    assert_eq!(rows(&rig), ["mode", "sense", "speed", "range", "peak", "mix"]);
    assert_eq!(param(&rig, 0, 0, "pedal"), Some(set), "its value waits");
}

#[test]
fn every_effect_fits_its_window_without_scrolling() {
    let own = ["drums", "sampler", "piano", "board"];
    for kind in moody_dsp::fx::BUILTINS.iter().map(|b| b.name).filter(|n| !own.contains(n)) {
        let mut rig = with("builtins-fit", &[kind]);
        let id = open(&mut rig, 0, 0);
        rig.click(rig.mixer().params.unwrap().to_window.unwrap().center(), NONE);
        let params = rig.app.fx_window(id).unwrap().params;
        assert!(
            params.rows.is_empty() || params.list_h <= params.list.height() + 0.5,
            "{kind}: {} in {}",
            params.list_h,
            params.list.height()
        );
    }
}

#[test]
fn freeze_is_a_big_button_under_the_picture_and_match_a_switch_beside_its_bar() {
    let mut rig = with("builtins-big", &["reverb", "compressor", "tape", "utility"]);
    open(&mut rig, 0, 0);
    let params = rig.mixer().params.unwrap();
    let (name, big) = params.big.unwrap();
    assert!(name == "freeze" && big.top() > params.view.unwrap().bottom() && big.bottom() < params.list.top());
    rig.click(big.center(), NONE);
    assert_eq!(param(&rig, 0, 0, "freeze"), Some(1.0));
    assert!(rig.texts_in(big).contains(&"Frozen".to_string()));
    rig.click(big.center(), NONE);
    assert_eq!(param(&rig, 0, 0, "freeze"), Some(0.0));

    open(&mut rig, 0, 1);
    let on = said(&rig, "Match");
    rig.click(on, NONE);
    assert_eq!(rig.tracks()[0].props.fx[1].matched, moody_model::Match::Due);
    assert_eq!((param(&rig, 0, 1, "auto_makeup"), param(&rig, 0, 1, "makeup")), (None, None));

    // Each head by itself, and one plays at least.
    open(&mut rig, 0, 2);
    let heads = |rig: &Rig, n: &str| {
        let row = row(rig, "heads");
        rig.texts().into_iter().find(|(r, t)| t == n && row.contains(r.center())).unwrap().0.center()
    };
    for (head, set) in [("2", 6.0), ("1", 5.0), ("3", 1.0), ("2", 1.0)] {
        rig.click(heads(&rig, head), NONE);
        assert_eq!(param(&rig, 0, 2, "heads"), Some(set), "after head {head}");
    }

    open(&mut rig, 0, 3);
    let right = said(&rig, "Right");
    rig.click(right, NONE);
    assert_eq!((param(&rig, 0, 3, "phase_left"), param(&rig, 0, 3, "phase_right")), (None, Some(1.0)));
}

#[test]
fn a_file_in_a_list_asks_for_it_and_until_there_is_one_plays_what_it_did() {
    let mut rig = with("builtins-file-line", &["convolution"]);
    open(&mut rig, 0, 0);
    let at = row(&rig, "response").center();
    rig.click(at, NONE);
    let list = rig.app.choice_list_layout().unwrap();
    let (said, file) = list.lines.last().unwrap().clone();
    assert_eq!(said, "File…");
    rig.click(file.center(), NONE);
    assert_eq!(param(&rig, 0, 0, "response"), None);
    assert!(rig.app.message().contains("drop a WAV file"), "{}", rig.app.message());
}

#[test]
fn a_compressors_threshold_and_ratio_an_octavers_levels_and_a_wahs_pedal_are_dragged_in_their_pictures() {
    let mut rig = with("builtins-pictures", &["compressor", "gate", "octaver", "wah"]);
    let steps = rig.app.session().undo_len();
    let mut drag = |n: usize, name: &str, across: f32, down: f32, by: eframe::egui::Vec2| {
        open(&mut rig, 0, n);
        let view = rig.mixer().params.unwrap().view.unwrap();
        let from = view.min + vec2(view.width() * across, view.height() * down);
        rig.drag(from, from + by, NONE);
        (param(&rig, 0, n, name), rig.app.session().undo_len())
    };
    let (gate, after) = drag(1, "threshold", 0.5, 0.49, vec2(0.0, -12.0));
    assert!(gate.unwrap() > -39.0 && after == steps + 1, "{gate:?}, {after}");
    let (dry, _) = drag(2, "dry", 0.6, 0.5, vec2(0.0, 10.0));
    assert!(dry.unwrap() < 95.0, "{dry:?}");
    let (pedal, _) = drag(3, "pedal", 0.5, 0.5, vec2(15.0, 0.0));
    assert!(pedal.unwrap() > 65.0, "{pedal:?}");
}
