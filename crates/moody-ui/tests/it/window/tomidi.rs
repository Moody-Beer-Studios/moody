//! *Notes to MIDI…* on an audio item (the design page's `#tomidi`): the sheet, what it says it
//! found, and the MIDI item it makes.

use super::*;
use moody_model::Content;
use moody_ui::SheetButton;
use std::f64::consts::TAU;
use std::path::PathBuf;

const RATE: u32 = 48_000;

/// 6 s of notes, seconds and MIDI pitch and level, plucked, as a file of the test `name`.
fn played(name: &str, notes: &[(f64, f64, f64, f64)]) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.wav"));
    let mut sound = vec![0.0f32; 6 * RATE as usize * 2];
    for (on, off, midi, level) in notes {
        let w = TAU * 440.0 * 2f64.powf((midi - 69.0) / 12.0);
        for i in (on * RATE as f64) as usize..(off * RATE as f64) as usize {
            let u = i as f64 / RATE as f64 - on;
            let fade = (u / 0.004).min((off - on - u) / 0.01).clamp(0.0, 1.0) * (-1.2 * u).exp();
            let x = (1..=8).map(|h| (w * h as f64 * u).sin() / h as f64).sum::<f64>() * fade * level;
            (0..2).for_each(|c| sound[2 * i + c] += x as f32);
        }
    }
    moody_engine::save_wav(&path, RATE, &sound).unwrap();
    path
}

/// A line of five notes, the second softer.
fn line(name: &str) -> PathBuf {
    let of = |(n, (midi, level)): (usize, (f64, f64))| (0.5 + n as f64, 1.3 + n as f64, midi, level);
    played(
        name,
        &[(57.0, 0.3), (60.0, 0.06), (64.0, 0.3), (62.0, 0.3), (55.0, 0.3)].into_iter().enumerate().map(of).collect::<Vec<_>>(),
    )
}

/// Three chords of three notes each.
fn chords(name: &str) -> PathBuf {
    let chords = [[45.0, 52.0, 57.0], [50.0, 57.0, 62.0], [43.0, 50.0, 59.0]];
    let notes = chords
        .iter()
        .enumerate()
        .flat_map(|(n, c)| c.iter().map(move |m| (0.5 + 1.8 * n as f64, 2.1 + 1.8 * n as f64, *m, 0.12)));
    played(name, &notes.collect::<Vec<_>>())
}

/// The sheet on the item of `row`, once it has listened.
fn sheet(rig: &mut Rig, row: usize) {
    rig.right_click(rig.at(1.0, row, 0.5), NONE);
    rig.choose("Notes to MIDI…");
    rig.frame(vec![], NONE);
    assert!(rig.app.notes_to_midi_shown(), "{}", rig.app.message());
    rig.analysed();
    rig.frame(vec![], NONE);
}

fn said(rig: &Rig) -> Vec<String> {
    rig.texts_in(rig.app.notes_to_midi_layout().expect("the sheet is not shown").rect)
}

fn push(rig: &mut Rig, button: SheetButton) {
    let layout = rig.app.notes_to_midi_layout().unwrap();
    let r = layout.buttons.iter().find(|(b, _)| *b == button).unwrap_or_else(|| panic!("no {button:?}")).1;
    rig.click(r.center(), NONE);
    rig.frame(vec![], NONE);
}

fn pitches(rig: &Rig, row: usize) -> Vec<u8> {
    let Content::Midi(midi) = &rig.items(row)[0].content else { panic!("the item is not MIDI") };
    let mut pitches: Vec<(i64, u8)> = midi.clip.notes.iter().map(|n| (n.at, n.pitch)).collect();
    pitches.sort();
    pitches.into_iter().map(|p| p.1).collect()
}

#[test]
fn notes_to_midi_of_a_line_makes_the_notes_the_sheet_counts_on_a_track_under_it_in_one_undo_step() {
    let mut rig = Rig::open("tomidi-line", vec![line("tomidi-line"), wav("tomidi-line-two.wav")]);
    sheet(&mut rig, 0);
    let texts = said(&rig);
    assert!(texts.contains(&" · 5 notes, G3 to E4".to_string()), "{texts:?}");
    assert!(texts.contains(&"Bends".to_string()) && !texts.contains(&"Keep".to_string()), "a line has bends to ask: {texts:?}");
    rig.look_at("line", rig.app.notes_to_midi_layout().unwrap().rect.expand(30.0));
    push(&mut rig, SheetButton::Make);
    assert!(!rig.app.notes_to_midi_shown());
    let audio = rig.items(0)[0].clone();
    assert_eq!(rig.tracks().len(), 3);
    assert_eq!(rig.track_names()[1], "tomidi-line notes");
    assert_eq!(pitches(&rig, 1), [57, 60, 64, 62, 55]);
    let made = rig.items(1)[0].clone();
    assert!((made.start - audio.start).abs() < 1e-6 && (made.end() - audio.end()).abs() < 1e-3, "the same bars");
    rig.look("made");
    rig.key(Key::Z, CMD);
    assert_eq!(rig.tracks().len(), 2, "one step takes the track and its item away");
}

#[test]
fn notes_to_midi_tells_chords_and_each_choice_shows_what_it_makes() {
    let mut rig = Rig::open("tomidi-chords", vec![chords("tomidi-chords")]);
    sheet(&mut rig, 0);
    let count = |rig: &Rig| -> usize {
        let said = said(rig).into_iter().find(|t| t.contains(" notes, ")).expect("no count");
        said.split_whitespace().nth(1).unwrap().parse().unwrap()
    };
    assert!(said(&rig).contains(&"Keep".to_string()), "chords have what to keep to ask: {:?}", said(&rig));
    let normal = count(&rig);
    assert!(normal >= 8, "{normal} notes of nine");
    rig.look_at("chords", rig.app.notes_to_midi_layout().unwrap().rect.expand(30.0));
    push(&mut rig, SheetButton::Keep(moody_analysis::Keep::More));
    let more = count(&rig);
    assert!(more >= normal);
    push(&mut rig, SheetButton::Even(true));
    rig.look_at("more-even", rig.app.notes_to_midi_layout().unwrap().rect.expand(30.0));
    push(&mut rig, SheetButton::Make);
    assert_eq!(pitches(&rig, 1).len(), more, "what the sheet counted is what is made");
    let Content::Midi(midi) = &rig.items(1)[0].content else { unreachable!() };
    assert!(midi.clip.notes.iter().all(|n| n.vel == 96));
}

#[test]
fn cancel_escape_and_the_cross_close_notes_to_midi_with_nothing_made() {
    let mut rig = Rig::open("tomidi-cancel", vec![line("tomidi-cancel")]);
    let undo = rig.undo_title();
    sheet(&mut rig, 0);
    push(&mut rig, SheetButton::Cancel);
    assert!(!rig.app.notes_to_midi_shown());
    sheet(&mut rig, 0);
    let rect = rig.app.notes_to_midi_layout().unwrap().rect;
    // Beside its buttons a press is the sheet's, not the timeline's under it.
    rig.click(rect.center_top() + egui::vec2(0.0, 60.0), NONE);
    assert_eq!((rig.app.notes_to_midi_shown(), rig.selected()), (true, 1));
    rig.key(Key::Escape, NONE);
    assert!(!rig.app.notes_to_midi_shown());
    assert_eq!(rig.selected(), 1, "Escape closes the sheet first");
    sheet(&mut rig, 0);
    rig.click(egui::pos2(rect.right() - 15.0, rect.top() - 12.0), NONE);
    assert!(!rig.app.notes_to_midi_shown());
    // On macOS it is at the left.
    rig.app.set_title_bar(true);
    sheet(&mut rig, 0);
    let rect = rig.app.notes_to_midi_layout().unwrap().rect;
    rig.look_at("cross-left", rect.with_min_y(rect.top() - 24.0).with_max_y(rect.top() + 30.0));
    rig.click(egui::pos2(rect.left() + 13.0, rect.top() - 12.0), NONE);
    assert!(!rig.app.notes_to_midi_shown());
    assert_eq!((rig.tracks().len(), rig.undo_title()), (1, undo));
}

#[test]
fn notes_to_midi_has_a_window_of_its_own_where_the_system_gives_one() {
    let mut rig = Rig::open("tomidi-window", vec![line("tomidi-window")]);
    rig.own_windows();
    rig.right_click(rig.at(1.0, 0, 0.5), NONE);
    rig.choose("Notes to MIDI…");
    rig.frame(vec![], NONE);
    rig.enter("Notes to MIDI");
    assert!(said(&rig).iter().any(|t| t.starts_with(" · listening")) || rig.app.analysing() == 0, "{:?}", said(&rig));
    rig.analysed();
    rig.frame(vec![], NONE);
    rig.look("window");
    push(&mut rig, SheetButton::Make);
    rig.frame(vec![], NONE);
    assert!(rig.windows().is_empty(), "making the item closes the window");
    rig.leave();
    assert_eq!(pitches(&rig, 1), [57, 60, 64, 62, 55]);
}

#[test]
fn notes_to_midi_says_when_nothing_is_heard_and_makes_nothing() {
    let mut rig = Rig::open("tomidi-silent", vec![played("tomidi-silent", &[])]);
    sheet(&mut rig, 0);
    assert!(said(&rig).contains(&" · no notes found".to_string()), "{:?}", said(&rig));
    push(&mut rig, SheetButton::Make);
    assert_eq!((rig.tracks().len(), rig.app.notes_to_midi_shown()), (1, true));
}
