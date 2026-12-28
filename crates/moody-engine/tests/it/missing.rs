//! What the files of a job would miss (`Job::missing`): only what is heard in them.

use moody_engine::Media;
use moody_engine::render::{Job, Lacking, MidiFiles, Missing, Range, Scope, Settings, Source as From, prepare};
use moody_model::*;
use std::path::Path;

/// A project of three tracks, "Bass" and "Keys" with a recording each that is not there
/// (Bass's in the first second, Keys's in the second), and "Verb", which Bass sends to.
struct Song {
    project: Project,
    bass: TrackId,
    keys: TrackId,
    verb: TrackId,
}

fn song() -> Song {
    let mut project = Project::new();
    let mut add = |name: &str, at: Option<f64>| {
        let track = Track::new(name);
        let (id, lane, index) = (track.id, track.lanes[0].id, project.tracks.len());
        Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index }, track }.apply(&mut project).unwrap();
        if let Some(at) = at {
            let path = format!("audio/{}.wav", name.to_lowercase());
            let source = Source { id: SourceId::new(), path, hash: String::new(), rate: 48_000, channels: 1, frames: 48_000 };
            let item = Item::new(source.id, at, 1.0, 0.0);
            Op::AddSource(source).apply(&mut project).unwrap();
            Op::InsertItem { lane, item }.apply(&mut project).unwrap();
        }
        id
    };
    let (bass, keys, verb) = (add("Bass", Some(0.0)), add("Keys", Some(1.0)), add("Verb", None));
    project.props.sections.push(Section::new("Verse", 0.0, 1.0));
    change(&mut project, bass, |p| p.sends.push(Send::new(verb, 0.0)));
    Song { project, bass, keys, verb }
}

fn change(project: &mut Project, id: TrackId, f: impl FnOnce(&mut TrackProps)) {
    let mut props = project.track(id).unwrap().props.clone();
    f(&mut props);
    Op::SetTrack { id, props }.apply(project).unwrap();
}

fn plugin(name: &str) -> FxSlot {
    FxSlot::new(FxKind::plugin(PluginFormat::Clap, name, name))
}

fn builtin(name: &str, params: &[(&str, f64)], file: Option<&str>) -> FxSlot {
    let params = params.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    FxSlot { file: file.map(Into::into), ..FxSlot::new(FxKind::Builtin { name: name.into(), version: 1, params }) }
}

fn missing_with(project: &Project, settings: Settings, cells: &[(From, Range)]) -> Vec<Missing> {
    let scope = Scope { project, selection: None, name: "Song", date: "today", rate: 48_000 };
    let mut media = Media::new();
    media.set_folder(Path::new("/nowhere"));
    let (job, refused): (Job, _) = prepare(&scope, settings, cells, Path::new("/out"), project.clone(), media);
    assert!(refused.is_empty(), "{refused:?}");
    // No plug-in is installed.
    job.missing(&|slot| match &slot.kind {
        FxKind::Plugin { name, .. } => Some(format!("no {name}")),
        FxKind::Builtin { .. } => None,
    })
}

/// Why each thing is missing, in the order it is told.
fn whys(project: &Project, cells: &[(From, Range)]) -> Vec<String> {
    missing_with(project, Settings::default(), cells).into_iter().map(|m| m.why).collect()
}

const MASTER: &[(From, Range)] = &[(From::Master, Range::Song)];
const BASS: &str = "“bass.wav” cannot be read";
const KEYS: &str = "“keys.wav” cannot be read";

#[test]
fn a_file_misses_what_its_source_and_its_range_hear_and_says_where() {
    let mut s = song();
    let verse = s.project.props.sections[0].id;
    change(&mut s.project, s.verb, |p| p.fx.push(plugin("Hall")));
    change(&mut s.project, s.keys, |p| p.fx.push(plugin("Organ")));
    s.project.props.master.fx.push(plugin("Hall"));
    assert_eq!(whys(&s.project, MASTER), [BASS, KEYS, "no Organ", "no Hall"]);
    assert_eq!(whys(&s.project, &[(From::Master, Range::Section(verse))]), [BASS, "no Organ", "no Hall"], "keys play later");
    // A stem is before the master, and hears what sends to it.
    assert_eq!(whys(&s.project, &[(From::Track(s.keys), Range::Song)]), [KEYS, "no Organ"]);
    assert_eq!(whys(&s.project, &[(From::Track(s.verb), Range::Song)]), [BASS, "no Hall"]);

    // One line for each thing, with every place it is heard.
    let cells = [(From::Track(s.keys), Range::Song), (From::Track(s.verb), Range::Song), (From::Master, Range::Song)];
    let all = missing_with(&s.project, Settings::default(), &cells);
    let hall = all.iter().find(|m| m.why == "no Hall").unwrap();
    assert_eq!((hall.tracks.as_slice(), hall.master, hall.files.as_slice()), (&[s.verb][..], true, &[1, 2][..]));
    let keys = all.iter().find(|m| m.why == KEYS).unwrap();
    assert_eq!((keys.tracks.as_slice(), keys.master, keys.files.as_slice()), (&[s.keys][..], false, &[0, 2][..]));
}

#[test]
fn what_is_muted_bypassed_frozen_or_left_out_by_a_solo_is_not_missed() {
    let mut s = song();
    change(&mut s.project, s.keys, |p| p.fx = vec![plugin("Organ"), plugin("Wide")]);
    let with = |f: &dyn Fn(&mut Project)| {
        let mut project = s.project.clone();
        f(&mut project);
        whys(&project, MASTER)
    };
    assert_eq!(with(&|_| {}), [BASS, KEYS, "no Organ", "no Wide"]);
    assert_eq!(with(&|p| change(p, s.keys, |k| k.mute = true)), [BASS]);
    assert_eq!(with(&|p| change(p, s.keys, |k| k.solo = true)), [KEYS, "no Organ", "no Wide"]);
    // What a soloed track sends to is heard too.
    assert_eq!(with(&|p| change(p, s.bass, |b| b.solo = true)), [BASS]);
    assert_eq!(with(&|p| change(p, s.keys, |k| k.fx[0].bypass = true)), [BASS, KEYS, "no Wide"]);
    assert_eq!(with(&|p| change(p, s.keys, |k| k.fx_bypass = true)), [BASS, KEYS]);
    let frozen = Freeze::new(SourceId::new(), String::new());
    assert_eq!(with(&|p| change(p, s.keys, |k| k.freeze = Some(frozen.clone()))), [BASS]);
}

#[test]
fn a_mid_file_misses_nothing_and_its_audio_beside_it_does() {
    let mut s = song();
    let mut lane = s.project.track(s.keys).unwrap().lanes[0].clone();
    lane.items[0].content = Content::Midi(Midi::new(Clip::default()));
    let mut keys = s.project.track(s.keys).unwrap().clone();
    keys.lanes = vec![lane];
    let index = s.project.tracks.iter().position(|t| t.id == s.keys).unwrap();
    s.project.tracks[index] = keys;
    change(&mut s.project, s.keys, |p| p.fx = vec![plugin("Organ"), builtin("compressor", &[], None)]);
    let cells = [(From::Track(s.keys), Range::Song)];
    let only = Settings { midi: MidiFiles::Only, ..Settings::default() };
    assert_eq!(missing_with(&s.project, only, &cells), []);
    let also = Settings { midi: MidiFiles::Also, ..Settings::default() };
    let missing = missing_with(&s.project, also, &cells);
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert_eq!(missing[0].files.len(), 1, "the audio alone");
}

#[test]
fn a_stem_without_its_fx_misses_only_what_may_be_its_instrument() {
    let mut s = song();
    change(&mut s.project, s.bass, |p| p.fx.push(plugin("Amp")));
    let dry = Settings { stem_fx: false, ..Settings::default() };
    let cells = [(From::Track(s.bass), Range::Song)];
    let whys: Vec<_> = missing_with(&s.project, dry, &cells).into_iter().map(|m| m.why).collect();
    assert_eq!(whys, [BASS]);
}

#[test]
fn an_fx_misses_the_file_it_plays_from_and_not_one_its_settings_do_not_use() {
    let mut s = song();
    let hall = moody_dsp::fx::convolution::FILE as f64;
    change(&mut s.project, s.bass, |p| p.mute = true);
    let mut with = |fx: FxSlot| {
        change(&mut s.project, s.keys, |p| p.fx = vec![fx]);
        missing_with(&s.project, Settings::default(), MASTER)
    };
    let missing = with(builtin("convolution", &[("response", hall)], Some("files/hall.wav")));
    assert_eq!(missing[1].what, Lacking::File("/nowhere/files/hall.wav".into()));
    assert_eq!(missing[1].why, "“hall.wav” is not there");
    assert_eq!(with(builtin("convolution", &[("response", 0.0)], Some("files/hall.wav"))).len(), 1, "one of its own");
    assert_eq!(with(builtin("sampler", &[], Some("/far/snare.wav"))).len(), 2);

    // On a pedal board: a node that is on, and the plug-ins there.
    let node = |id, kind: FxSlot, on| Node { id, kind: kind.kind, on, x: 0.0, y: 0.0, file: kind.file };
    let nodes = |on| {
        let cab = builtin("cab", &[("response_b", moody_dsp::fx::cab::FILE as f64)], Some("files/cab.wav"));
        let nodes = vec![node(2, cab, on), node(3, plugin("Fuzz"), on)];
        FxSlot { board: Some(Box::new(Board { nodes, ..Board::default() })), ..builtin("board", &[], None) }
    };
    let whys: Vec<_> = with(nodes(true)).into_iter().map(|m| m.why).collect();
    assert_eq!(whys, [KEYS, "“cab.wav” is not there", "no Fuzz"]);
    assert_eq!(with(nodes(false)).len(), 1);
}
