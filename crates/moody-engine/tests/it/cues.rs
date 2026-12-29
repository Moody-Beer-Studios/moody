//! Headphone mixes on simulated devices: a level of its own for a track in one musician's mix,
//! which leaves the main mix, the others' and a render as they were.

use crate::outputs::{Doc, near, peaks};
use moody_engine::Engine;
use moody_model::*;

fn cue(doc: &mut Doc, name: &str, first: u16, change: impl FnOnce(&mut Cue)) -> CueId {
    let mut cue = Cue::new(name, Output::pair(first));
    change(&mut cue);
    let id = cue.id;
    let mut props = doc.project.props.clone();
    props.cues.push(cue);
    Op::SetProject { props }.apply(&mut doc.project).unwrap();
    id
}

fn edit(doc: &mut Doc, engine: &mut Engine, change: impl FnOnce(&mut Project)) {
    change(&mut doc.project);
    engine.set_project(&doc.project, &doc.media);
    engine.advance(0.1);
}

fn heard(engine: &mut Engine, channels: usize) -> Vec<f32> {
    peaks(&engine.advance_heard_all(0.1), channels)
}

fn is(heard: &[f32], left: [f32; 4]) {
    let got: Vec<f32> = heard.chunks(2).map(|c| c[0]).collect();
    assert!(got.iter().zip(left).all(|(a, b)| near(*a, b)), "left of each pair: {got:?}, not {left:?}");
}

/// Moves `track` (and those in it) into `folder`.
fn put_in(doc: &mut Doc, folder: TrackId, track: TrackId) {
    let at = doc.project.tracks.iter().position(|t| t.id == track).unwrap();
    let t = doc.project.tracks.remove(at);
    doc.project.tracks.iter_mut().find(|t| t.id == folder).unwrap().children.push(t);
}

#[test]
fn a_mix_is_the_main_mix_until_a_track_has_a_level_of_its_own_in_it() {
    let mut doc = Doc::new();
    let click = doc.track(0.1, |_| {});
    doc.track(0.2, |p| p.gain_db = -6.0206);
    cue(&mut doc, "Drummer", 3, |c| c.set_level(click, |l| l.gain_db = Some(6.0206)));
    cue(&mut doc, "Guitarist", 5, |c| c.gain_db = -6.0206);
    let mut engine = doc.engine("Helix");
    engine.play();
    is(&heard(&mut engine, 8), [0.2, 0.3, 0.1, 0.0]);

    // The click's fader moves the main mix and the mix that follows it, not the drummer's.
    edit(&mut doc, &mut engine, |p| p.tracks[0].props.gain_db = -150.0);
    is(&heard(&mut engine, 8), [0.1, 0.3, 0.05, 0.0]);
    // Left out of one mix, it is still in the others.
    edit(&mut doc, &mut engine, |p| p.props.cues[0].set_level(click, |l| l.off = true));
    is(&heard(&mut engine, 8), [0.1, 0.1, 0.05, 0.0]);
    // A muted mix is silent, a muted track is out of all of them.
    edit(&mut doc, &mut engine, |p| p.props.cues[0].mute = true);
    is(&heard(&mut engine, 8), [0.1, 0.0, 0.05, 0.0]);
    edit(&mut doc, &mut engine, |p| p.tracks[1].props.mute = true);
    is(&heard(&mut engine, 8), [0.0; 4]);
}

#[test]
fn a_level_of_its_own_keeps_the_tracks_place_between_left_and_right() {
    let mut doc = Doc::new();
    let guitar = doc.track(0.25, |p| p.pan = -1.0);
    cue(&mut doc, "Singer", 3, |c| c.set_level(guitar, |l| l.gain_db = Some(6.0206)));
    let mut engine = doc.engine("Quad");
    engine.play();
    let heard = heard(&mut engine, 4);
    assert!(near(heard[0], 0.25) && near(heard[2], 0.5) && heard[1] == 0.0 && heard[3] == 0.0, "{heard:?}");
}

#[test]
fn a_solo_the_master_and_the_monitor_section_leave_the_headphones_alone() {
    let mut doc = Doc::new();
    doc.track(0.1, |_| {});
    doc.track(0.2, |_| {});
    let (folder, inside) = (doc.track(0.0, |_| {}), doc.track(0.3, |_| {}));
    put_in(&mut doc, folder, inside);
    cue(&mut doc, "Drummer", 3, |_| {});
    let mut engine = doc.engine("Helix");
    engine.play();
    is(&heard(&mut engine, 8), [0.6, 0.6, 0.0, 0.0]);
    edit(&mut doc, &mut engine, |p| p.tracks[0].props.solo = true);
    is(&heard(&mut engine, 8), [0.1, 0.6, 0.0, 0.0]);
    edit(&mut doc, &mut engine, |p| p.props.master.gain_db = -6.0206);
    is(&heard(&mut engine, 8), [0.05, 0.6, 0.0, 0.0]);
    engine.set_listen(moody_engine::Listen { gain: 0.0, mono: true, swap: false });
    engine.advance(0.1);
    is(&heard(&mut engine, 8), [0.0, 0.6, 0.0, 0.0]);
}

#[test]
fn under_a_solo_a_reverb_still_gets_in_the_main_mix_only_what_is_soloed() {
    let mut doc = Doc::new();
    doc.track(0.1, |_| {});
    doc.track(0.2, |_| {});
    let room = doc.track(0.0, |_| {});
    for track in &mut doc.project.tracks[..2] {
        track.props.sends.push(Send::new(room, 0.0));
    }
    cue(&mut doc, "Singer", 3, |_| {});
    let mut engine = doc.engine("Quad");
    engine.play();
    is(&heard(&mut engine, 4), [0.6, 0.6, 0.0, 0.0]);
    edit(&mut doc, &mut engine, |p| p.tracks[0].props.solo = true);
    // The reverb is one sum: the headphones hear it with what is soloed alone.
    is(&heard(&mut engine, 4), [0.2, 0.4, 0.0, 0.0]);
}

#[test]
fn a_solo_fades_a_track_out_of_the_main_mix_and_not_out_of_the_headphones() {
    let mut doc = Doc::new();
    doc.track(0.0, |_| {});
    doc.track(0.5, |_| {});
    cue(&mut doc, "Drummer", 3, |_| {});
    let mut engine = doc.engine("Quad");
    engine.play();
    engine.advance(0.1);
    doc.project.tracks[0].props.solo = true;
    engine.set_project(&doc.project, &doc.media);
    let sound = engine.advance_heard_all(0.1);
    let step = |c: usize| sound.chunks(4).zip(sound.chunks(4).skip(1)).map(|(a, b)| (a[c] - b[c]).abs()).fold(0.0, f32::max);
    assert!(step(0) > 0.0 && step(0) < 0.01, "the main mix glides: {}", step(0));
    assert!(step(2) < 1e-6, "the headphones hear nothing of it: {}", step(2));
    assert!(near(sound[sound.len() - 4], 0.0));
}

#[test]
fn a_level_taken_over_from_the_main_mix_begins_where_it_was() {
    let mut doc = Doc::new();
    let track = doc.track(0.5, |p| p.gain_db = -12.0412);
    cue(&mut doc, "Drummer", 3, |_| {});
    let mut engine = doc.engine("Quad");
    engine.play();
    engine.advance(0.1);
    doc.project.props.cues[0].set_level(track, |l| l.gain_db = Some(-12.0412));
    engine.set_project(&doc.project, &doc.media);
    let sound = engine.advance_heard_all(0.1);
    assert!(sound.chunks(4).all(|f| near(f[2], 0.125)), "the same level all the way from one to the other");
}

#[test]
fn a_track_in_a_folder_is_heard_through_it_and_can_have_more_of_it_added() {
    let mut doc = Doc::new();
    let (folder, kick) = (doc.track(0.0, |_| {}), doc.track(0.1, |_| {}));
    let snare = doc.track(0.2, |_| {});
    put_in(&mut doc, folder, kick);
    put_in(&mut doc, folder, snare);
    cue(&mut doc, "Drummer", 3, |c| c.set_level(kick, |l| l.gain_db = Some(6.0206)));
    let mut engine = doc.engine("Quad");
    engine.play();
    is(&heard(&mut engine, 4), [0.3, 0.5, 0.0, 0.0]);
}

#[test]
fn a_mix_whose_outputs_are_not_there_is_silent_and_never_in_the_main_mix() {
    let mut doc = Doc::new();
    doc.track(0.1, |_| {});
    // A track with outputs of its own is not in the main mix, so not in one that follows it.
    let click = doc.track(0.2, |p| p.output = Some(Output::pair(7)));
    cue(&mut doc, "Drummer", 5, |_| {});
    cue(&mut doc, "Singer", 3, |c| c.set_level(click, |l| l.gain_db = Some(0.0)));
    let mut engine = doc.engine("Helix");
    engine.play();
    is(&heard(&mut engine, 8), [0.1, 0.3, 0.1, 0.2]);
    engine.choose(moody_engine::Choice { output: Some("Quad".into()), ..Default::default() }).unwrap();
    engine.advance(0.1);
    // Outputs 7–8 are gone too: the click plays through the master, as it always has.
    is(&heard(&mut engine, 4), [0.3, 0.3, 0.0, 0.0]);
}

#[test]
fn a_mix_can_be_heard_in_the_main_mixs_place_even_without_its_outputs() {
    let mut doc = Doc::new();
    let track = doc.track(0.1, |_| {});
    let near_by = cue(&mut doc, "Drummer", 3, |c| c.set_level(track, |l| l.gain_db = Some(6.0206)));
    let far = cue(&mut doc, "Singer", 7, |c| c.gain_db = 12.0412);
    let mut engine = doc.engine("Quad");
    engine.play();
    engine.hear_cue(Some(near_by));
    engine.advance(0.2);
    is(&heard(&mut engine, 4), [0.2, 0.2, 0.0, 0.0]);
    engine.take_peak();
    engine.advance(0.1);
    assert!(near(engine.take_peak()[0], 0.1), "the master's meter stays the main mix's");
    engine.hear_cue(Some(far));
    engine.advance(0.2);
    is(&heard(&mut engine, 4), [0.4, 0.2, 0.0, 0.0]);
    assert_eq!(engine.heard_cue(), Some(far));
    engine.hear_cue(None);
    engine.advance(0.2);
    is(&heard(&mut engine, 4), [0.1, 0.2, 0.0, 0.0]);
}

#[test]
fn a_mix_plays_in_time_with_the_main_mix_past_the_delay_of_the_effects() {
    let mut doc = Doc::new();
    // A limiter looks ahead, so what goes through it comes out later.
    let late = || FxSlot::new(FxKind::Builtin { name: "limiter".into(), version: 1, params: Default::default() });
    doc.track(0.1, |p| p.fx.push(late()));
    let dry = doc.track(0.2, |_| {});
    doc.master(|m| m.fx.push(late()));
    cue(&mut doc, "Drummer", 3, |c| c.set_level(dry, |l| l.gain_db = Some(0.0)));
    let mut engine = doc.engine("Quad");
    engine.play();
    let sound = engine.advance_heard_all(0.2);
    let begins = |c: usize, over: f32| sound.chunks(4).position(|f| f[c].abs() > over).expect("it sounds");
    assert!(begins(0, 0.001) > 100, "the effects have a delay to begin with");
    // Both tracks begin at once in the headphones, when the main mix does.
    assert!(begins(0, 0.001).abs_diff(begins(2, 0.001)) <= 2, "{} {}", begins(0, 0.001), begins(2, 0.001));
    assert!(begins(2, 0.25).abs_diff(begins(2, 0.001)) < 200);
}

#[test]
fn a_render_is_the_same_to_the_bit_with_headphone_mixes_and_without() {
    let mut doc = Doc::new();
    let track = doc.track(0.1, |_| {});
    doc.track(0.2, |_| {});
    let render = |doc: &Doc| {
        let (mut rack, mut kernels) = (moody_engine::Rack::default(), moody_engine::KernelCache::default());
        let rate = moody_engine::sim::RATE as f64;
        let plan =
            moody_engine::compile_in(&doc.project, &doc.media, rate, moody_engine::Quality::Offline, &mut kernels, &mut rack);
        moody_engine::render(std::sync::Arc::new(plan), 0.0, 0.5)
    };
    doc.project.tracks[1].props.solo = true;
    let without = render(&doc);
    cue(&mut doc, "Drummer", 1, |c| c.set_level(track, |l| l.gain_db = Some(6.0)));
    assert!(render(&doc).iter().zip(&without).all(|(a, b)| a.to_bits() == b.to_bits()));
    assert!(without.iter().any(|x| *x != 0.0));
}

#[test]
fn a_mute_lane_mutes_a_track_with_a_level_of_its_own_too() {
    let mut doc = Doc::new();
    let track = doc.track(0.1, |_| {});
    let mut lane = AutoLane::new(AutoTarget::Mute, "Mute", Law::Step, 0.0, 1.0);
    lane.points = vec![AutoPoint::new(0.0, 0.0), AutoPoint::new(0.5, 1.0)];
    doc.project.tracks[0].automation.lanes.push(lane);
    doc.project.tracks[0].automation.mode = AutoMode::Read;
    cue(&mut doc, "Drummer", 3, |c| c.set_level(track, |l| l.gain_db = Some(6.0206)));
    let mut engine = doc.engine("Quad");
    engine.play();
    is(&heard(&mut engine, 4), [0.1, 0.2, 0.0, 0.0]);
    engine.advance(0.6);
    is(&heard(&mut engine, 4), [0.0; 4]);
}
