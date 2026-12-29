//! `moody setlist` as a user runs it: two songs prepared, laid out as one show and played on the
//! simulated device, and what becomes of a song that was changed or is gone.

use moody_core::Store;
use moody_core::setlist::{SetFile, Standing};
use moody_engine::{Audio, Choice, Drive, Engine, Media, SimSpec, save_wav};
use moody_model::*;
use std::path::{Path, PathBuf};
use std::process::{Command, Output as Ran};

const RATE: u32 = 48_000;

struct Band {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

fn band() -> Band {
    let dir = tempfile::tempdir().unwrap();
    let root = moody_core::canonical(dir.path()).unwrap();
    std::fs::create_dir_all(root.join("plug-ins")).unwrap();
    Band { _dir: dir, root }
}

impl Band {
    /// A saved song of 8 bars in 4/4 at `bpm`: a sine of `hz` that is only in the verse (bars 1 to 4)
    /// at 0.2 and in the chorus at 0.4, a click on outputs 3 and 4, and a pedal with a program
    /// for each. The arrangement "Live" is the chorus, then the verse.
    fn song(&self, name: &str, bpm: f64, hz: f64) -> (Store, Project) {
        let store = Store::create(&self.root.join(name)).unwrap();
        let mut project = Project::new();
        project.props.tempo = TempoMap::constant(bpm, 4, 4).unwrap();
        let (half, end) = (project.props.tempo.secs_at(16.0), project.props.tempo.secs_at(32.0));
        let sine = |i: usize| {
            let at = i as f64 / RATE as f64;
            (if at < half { 0.2 } else { 0.4 } * (std::f64::consts::TAU * hz * at).sin()) as f32
        };
        let samples: Vec<f32> = (0..(end * RATE as f64) as usize).flat_map(|i| [sine(i); 2]).collect();
        let path = store.audio_dir().join("band.wav");
        save_wav(&path, RATE, &samples).unwrap();
        let (id, frames) = (SourceId::new(), samples.len() as u64 / 2);
        let source = Source { id, path: store.source_path(&path), hash: String::new(), rate: RATE, channels: 2, frames };
        Op::AddSource(source).apply(&mut project).unwrap();
        let program = |beat: i64, value| Control { at: beat * PPQ, ch: 0, kind: ControlKind::Program { bank: None }, value };
        let clip = Clip::new(vec![], vec![program(0, 5), program(16, 9)]);
        type Setup = fn(&mut TrackProps);
        let tracks: [(&str, Item, Setup); 3] = [
            ("Band", Item::new(id, 0.0, end, 0.0), |_| {}),
            ("Click", Item::click(ClickPattern::default(), 0.0, end), |p| p.output = Some(Output::pair(3))),
            ("Pedal", Item::new_midi(clip, 0.0, end), |p| p.midi_out = Some(MidiOut { port: "Helix".into(), channel: 2 })),
        ];
        for (index, (name, item, props)) in tracks.into_iter().enumerate() {
            let mut track = Track::new(name);
            props(&mut track.props);
            track.lanes[0].items.push(item);
            Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index }, track }.apply(&mut project).unwrap();
        }
        let sections = [Section::new("Verse", 0.0, half), Section::new("Chorus", half, end - half)];
        project.props.arrangements = vec![Arrangement::new("Live", vec![sections[1].id, sections[0].id])];
        project.props.sections = sections.to_vec();
        store.save(&project).unwrap();
        (store, project)
    }

    fn setlist(&self, args: &[&str]) -> Ran {
        Command::new(env!("CARGO_BIN_EXE_moody"))
            .args(["setlist", "Friday"])
            .args(args)
            .arg("--plugin-dir")
            .arg(self.root.join("plug-ins"))
            .arg("--cache-dir")
            .arg(self.root.join("cache"))
            .env("HOME", &self.root)
            .current_dir(&self.root)
            .output()
            .unwrap()
    }

    fn done(&self, args: &[&str]) -> String {
        let ran = self.setlist(args);
        assert!(ran.status.success(), "{args:?}: {}", String::from_utf8_lossy(&ran.stderr));
        String::from_utf8_lossy(&ran.stdout).into_owned()
    }

    fn file(&self) -> SetFile {
        SetFile::at(&self.root.join("Friday")).unwrap()
    }
}

/// The show at `dir`, open on a device of four outputs.
fn played(dir: &Path) -> (Project, Engine) {
    let (store, project) = Store::open(dir).unwrap();
    let mut media = Media::new();
    for source in &project.sources {
        media.insert(source.id, Audio::load_wav(&store.resolve(&source.path)).unwrap());
    }
    let mut engine = Engine::simulated_with(Drive::Stepped, vec![SimSpec::new("Desk", 4, 2)]);
    engine.set_project(&project, &media);
    engine.choose(Choice { output: Some("Desk".into()), ..Default::default() }).unwrap();
    engine.open().unwrap();
    (project, engine)
}

fn peak(heard: &[f32], channel: usize) -> f32 {
    heard.as_chunks::<4>().0.iter().map(|f| f[channel].abs()).fold(0.0, f32::max)
}

#[test]
fn two_songs_are_prepared_and_played_as_a_show_that_waits_between_them() {
    let band = band();
    band.song("Night Bus", 120.0, 440.0);
    band.song("Cold Harbour", 90.0, 660.0);
    band.done(&["--add", "Night Bus", "--arrangement", "live", "--note", "Drop D"]);
    let listed = band.done(&["--add", "Cold Harbour"]);
    assert_eq!(listed, " 1  Night Bus  -:--  not prepared  (Drop D)\n 2  Cold Harbour  -:--  not prepared\n");
    let early = band.setlist(&["--project", "Show"]);
    assert!(!early.status.success());
    assert!(String::from_utf8_lossy(&early.stderr).contains("not prepared: “Night Bus”, “Cold Harbour”"));

    let listed = band.done(&["--prepare", "--project", "Show"]);
    assert!(listed.starts_with(" 1  Night Bus  0:16  ready  (Drop D)\n 2  Cold Harbour  0:21  ready\n"), "{listed}");
    let (project, mut engine) = played(&band.root.join("Show"));
    let show = band.file().show(&band.file().read().unwrap()).unwrap();
    let (one, two) = (show.songs[0], show.songs[1]);
    assert!((one.music - 2.0).abs() < 1e-6, "a bar at 120 is counted in");

    // The first song, as its arrangement has it: the chorus, which is the louder, comes first.
    let run = |n: usize| {
        let props = &project.props;
        props.arrangements[n].legs(&props.sections).iter().map(|l| (l.start, l.end)).collect::<Vec<_>>()
    };
    engine.set_route(Some(run(0)));
    engine.seek(one.start);
    engine.play();
    let counted = engine.advance_heard_all(1.9);
    assert!(peak(&counted, 0) < 1e-4, "the band waits for the count-in");
    assert!(peak(&counted, 2) > 0.05, "which is on the click's own outputs");
    engine.advance(0.5);
    let chorus = engine.advance_heard_all(1.0);
    assert!((peak(&chorus, 0) - 0.4).abs() < 0.01, "{}", peak(&chorus, 0));
    engine.advance(one.music + 9.0 - engine.pos());
    let verse = engine.advance_heard_all(1.0);
    assert!((peak(&verse, 0) - 0.2).abs() < 0.01, "{}", peak(&verse, 0));
    engine.advance(20.0);
    engine.tick();
    assert!(!engine.playing(), "it stops after the song and waits");
    assert!(engine.pos() < two.start, "{} is in the next song", engine.pos());

    engine.set_route(Some(run(1)));
    engine.seek(two.music + 1.0);
    engine.play();
    engine.advance(0.1);
    assert!((peak(&engine.advance_heard_all(1.0), 0) - 0.2).abs() < 0.01, "the second plays as it lies: the verse first");

    // What the stage reads, and what the pedal gets, by the show's own clock.
    let first = band.file().prepared(band.file().read().unwrap().songs[0].id).unwrap();
    let names: Vec<&str> = first.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!((names, first.arrangement.as_str()), (vec!["Chorus", "Verse"], "Live"));
    assert_eq!(first.at(one.music + 0.1 - one.origin).map(|p| (p.part, p.bars_left)), Some((Some(0), 4)));
    let pedal = project.tracks.iter().find(|t| t.props.name == "Night Bus · Pedal").unwrap();
    let sent = pedal.played_midi(None, &project.props.tempo);
    let sent: Vec<(f64, u16)> = sent.controls.iter().map(|c| (c.at, c.control.value)).collect();
    assert_eq!(sent.iter().map(|s| s.1).collect::<Vec<_>>(), [9, 5], "the chorus' program before it is counted in: {sent:?}");
    assert!(sent[0].0 < 1e-3 && (sent[1].0 - one.music - 8.0).abs() < 1e-3, "{sent:?}");
}

#[test]
fn another_order_keeps_what_is_prepared_and_a_changed_song_alone_is_prepared_again() {
    let band = band();
    let (bus, mut changed) = band.song("Night Bus", 120.0, 440.0);
    let (harbour, _) = band.song("Cold Harbour", 90.0, 660.0);
    band.done(&["--add", "Night Bus"]);
    band.done(&["--add", "Cold Harbour", "--prepare"]);
    let file = band.file();
    let set = file.read().unwrap();
    let wrote =
        |n: usize| std::fs::metadata(file.prepared_dir(set.songs[n].id).join("prepared.json")).unwrap().modified().unwrap();
    let (first, second) = (wrote(0), wrote(1));

    let listed = band.done(&["--move", "2", "1", "--count-in", "2", "--prepare"]);
    assert!(listed.starts_with(" 1  Cold Harbour") && !listed.contains("not prepared"), "{listed}");
    assert_eq!((wrote(0), wrote(1)), (first, second), "nothing was prepared again");
    // Armed for a rehearsal is not another song; a fader moved is.
    changed.tracks[0].props.armed = true;
    bus.save(&changed).unwrap();
    assert_eq!(file.standing(&set.songs[0]), Standing::Ready);
    changed.tracks[0].props.gain_db = -3.0;
    bus.save(&changed).unwrap();
    assert_eq!(file.standing(&set.songs[0]), Standing::Changed);
    assert!(file.show(&set).is_ok(), "it plays as it was");
    band.done(&["--prepare"]);
    assert!(wrote(0) > first && wrote(1) == second);
    assert_eq!(file.standing(&set.songs[0]), Standing::Ready);

    // A project that is gone plays from what was prepared, and is found beside the setlist.
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::rename(harbour.dir(), elsewhere.path().join("away")).unwrap();
    assert!(matches!(file.standing(&set.songs[1]), Standing::Gone { prepared: true, .. }));
    assert!(band.done(&["--project", "Show"]).contains("Cold Harbour  0:21  ready, but there is no project at"));
    std::fs::remove_dir_all(file.prepared_dir(set.songs[1].id)).unwrap();
    assert!(!file.standing(&set.songs[1]).plays());
    let mut far = set.songs[0].clone();
    far.project = "/Users/someone/Music/Night Bus".into();
    assert_eq!(file.standing(&far), Standing::Ready, "carried to another computer");
}

#[test]
fn a_song_that_misses_a_plug_in_is_not_prepared_unless_told_to_and_keeps_what_it_had() {
    let band = band();
    let (store, mut project) = band.song("Night Bus", 120.0, 440.0);
    band.done(&["--add", "Night Bus", "--prepare"]);
    let kind = FxKind::Plugin { format: PluginFormat::Clap, id: "none.such".into(), name: "None Such".into(), state: None };
    project.tracks[0].props.fx.push(FxSlot::new(kind));
    store.save(&project).unwrap();
    let ran = band.setlist(&["--prepare"]);
    assert_eq!(ran.status.code(), Some(1));
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(said.contains("“Night Bus” is not prepared") && said.contains("None Such"), "{said}");
    let song = &band.file().read().unwrap().songs[0];
    assert_eq!(band.file().standing(song), Standing::Changed, "the old one still plays");
    let left = std::fs::read_dir(band.root.join("Friday prepared")).unwrap().count();
    assert_eq!(left, 1, "nothing half made stays");
    band.done(&["--prepare", "--anyway"]);
    assert_eq!(band.file().standing(song), Standing::Ready);
}
