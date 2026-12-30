//! A show's files (#426): a count-in in all of them alike, the programs and controllers by
//! where they are in the song, what is wrong with the routing, and the files read back.

use crate::render::{Song, float, fx, noise, read};
use moody_engine::render::smf::Song as Smf;
use moody_engine::render::{
    Depth, FileKind, FileResult, Format, Job, MidiFiles, NoteKind, Outcome, Preset, Range, Scope, Settings, Source as From,
    file_names,
};
use moody_model::*;
use std::path::Path;

const RATE: u32 = 48_000;

struct Show {
    song: Song,
    band: TrackId,
    click: TrackId,
    pedal: TrackId,
}

/// Eight bars at 120 of a band and a click, an intro of two bars, a verse and a chorus at 90
/// from bar 5, and a pedal on channel 3 with a program on the first beat, one at the chorus
/// and a sweep in the verse.
fn show() -> Show {
    let mut song = Song::new();
    song.project.props.tempo.set_point(TempoPoint::new(16.0, 90.0, false)).unwrap();
    let end = song.project.props.tempo.secs_at(32.0);
    let audio = song.source(RATE, vec![noise(end, 7)]);
    let band = song.track("Band", None, Some((audio, end)), |_| {});
    let click = song.track("Click", None, None, |p| (p.gain_db, p.pan) = (-6.0, 0.0));
    let lane = song.project.track(click).unwrap().lanes[0].id;
    Op::InsertItem { lane, item: Item::click(ClickPattern::default(), 0.0, end) }.apply(&mut song.project).unwrap();
    let pedal = song.track("Pedal", None, None, |p| p.midi_out = Some(MidiOut { port: "Helix".into(), channel: 2 }));
    let program = |beat: i64, value| Control { at: beat * PPQ, ch: 0, kind: ControlKind::Program { bank: None }, value };
    let sweep = (0..8).map(|n| Control { at: 10 * PPQ + n * PPQ / 8, ch: 0, kind: ControlKind::Cc(4), value: n as u16 * 10 });
    let clip = Clip::new(vec![], [program(0, 5), program(16, 9)].into_iter().chain(sweep).collect());
    let lane = song.project.track(pedal).unwrap().lanes[0].id;
    Op::InsertItem { lane, item: Item::new_midi(clip, 0.0, end) }.apply(&mut song.project).unwrap();
    song.section("Intro", 0.0, 4.0);
    song.section("Verse", 4.0, 4.0);
    song.section("Chorus", 8.0, end - 8.0);
    Show { song, band, click, pedal }
}

impl Show {
    fn cells(&self, range: Range) -> Vec<(From, Range)> {
        [self.band, self.click, self.pedal].map(|t| (From::Track(t), range)).to_vec()
    }

    fn done(&self, job: &Job) -> Vec<Option<FileResult>> {
        let results = self.song.render(job);
        assert!(results.iter().all(|r| r.outcome == Outcome::Wrote), "{results:?}");
        // As the job has them: a `.mid` is told where it is, a pass at its first file.
        let of = |f: &moody_engine::render::Planned| results.iter().find(|r| r.path == f.path).cloned();
        job.files.iter().map(of).collect()
    }
}

fn counted(count_in: u32) -> Settings {
    Settings { count_in, ..float(0.5) }
}

/// The frames where a click begins: the first of each stretch louder than a hundredth.
fn clicks(x: &[f32]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for (i, _) in x.iter().enumerate().filter(|(_, x)| x.abs() > 0.01) {
        if out.last().is_none_or(|last| i - last > 4000) {
            out.push(i);
        }
    }
    out
}

#[test]
fn a_count_in_goes_before_every_file_and_leaves_the_rest_as_it_is_without_one() {
    let show = show();
    let Range::Section(_) = show.song.scope(None).ranges()[4] else { panic!("the chorus") };
    // The chorus: it counts in at its own tempo, 90, whatever is played before it.
    for (range, bpm) in [(Range::Song, 120.0), (show.song.scope(None).ranges()[4], 90.0)] {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut cells = show.cells(range);
        cells.push((From::Master, range));
        let plain = show.song.job(&counted(0), &cells, a.path(), None);
        let count = show.song.job(&counted(2), &cells, b.path(), None);
        let (plain, count) = (show.done(&plain), show.done(&count));
        let beat = (60.0 / bpm * RATE as f64).round() as usize;
        for n in [0, 1, 3] {
            let (was, _, _) = read(&plain[n].as_ref().unwrap().path);
            let (is, _, _) = read(&count[n].as_ref().unwrap().path);
            assert_eq!(is.len(), was.len() + 8 * beat, "file {n}");
            assert!(is[8 * beat..] == was[..], "file {n} is the same to the bit after its count-in");
            match n {
                0 => assert!(is[..8 * beat].iter().all(|x| *x == 0.0), "the band waits"),
                _ => {
                    let at = clicks(&is[..8 * beat]);
                    assert_eq!(at.len(), 8, "two bars of four: {at:?}");
                    assert!(at.iter().enumerate().all(|(k, at)| at.abs_diff(k * beat) < 48), "file {n}: {at:?}");
                }
            }
        }
        // As loud as the click's own: its first beat, an accent, is that of the song.
        let (own, _, _) = read(&count[1].as_ref().unwrap().path);
        assert!(own[..1400].iter().zip(&own[8 * beat..]).all(|(a, b)| (a - b).abs() < 1e-6));
    }
}

#[test]
fn a_mid_starts_with_the_count_in_and_has_the_pedal_ready_as_it_begins() {
    let show = show();
    let dir = tempfile::tempdir().unwrap();
    let chorus = show.song.scope(None).ranges()[4];
    let job = show.song.job(&counted(1), &[(From::Track(show.pedal), chorus)], dir.path(), None);
    let done = show.done(&job);
    let mid = Smf::from_bytes(&std::fs::read(&done[0].as_ref().unwrap().path).unwrap()).unwrap();
    assert_eq!(mid.markers, [(0, "Count-in".to_string()), (4 * PPQ, "Chorus".to_string())]);
    assert_eq!((mid.len, mid.tempo[0].1.round()), (20 * PPQ, 90.0));
    let got: Vec<_> = mid.tracks[0].clip.controls.iter().map(|c| (c.at, c.ch, c.value)).collect();
    // The pedal's value from before the chorus, and the program on its first beat: by then it is there.
    assert_eq!(got.iter().filter(|c| c.0 == 0).count(), 2, "{got:?}");
    assert!(got.contains(&(0, 2, 70)) && got.contains(&(0, 2, 9)) && got.len() == 2, "{got:?}");
}

#[test]
fn an_arrangement_counts_in_once_as_its_first_section_begins() {
    let mut show = show();
    let of = |n: usize| show.song.project.props.sections[n].id;
    let live = Arrangement::new("Live", vec![of(2), of(0)]);
    let range = Range::Arrangement(live.id);
    show.song.project.props.arrangements.push(live);
    let dir = tempfile::tempdir().unwrap();
    let job = show.song.job(&counted(1), &show.cells(range), dir.path(), None);
    let done = show.done(&job);
    let checked = job.check(&done);
    assert_eq!(checked.faults, [], "{checked:?}");
    let (click, _, _) = read(&done[1].as_ref().unwrap().path);
    let at = clicks(&click);
    // Four and sixteen at 90, eight at 120.
    assert_eq!(at.len(), 28);
    assert!(at[4].abs_diff(4 * 32_000) < 48 && at[20].abs_diff(20 * 32_000) < 48 && at[21].abs_diff(20 * 32_000 + 24_000) < 48);
    let mid = Smf::from_bytes(&std::fs::read(&done[2].as_ref().unwrap().path).unwrap()).unwrap();
    let marks: Vec<_> = mid.markers.iter().map(|m| (m.0 / PPQ, m.1.as_str())).collect();
    assert_eq!(marks, [(0, "Count-in"), (4, "Chorus"), (20, "Intro")]);
}

#[test]
fn cues_are_listed_by_bar_and_section_and_a_sweep_is_one() {
    let show = show();
    let job = show.song.job(&counted(1), &show.cells(Range::Song), Path::new("/nowhere"), None);
    let cues = job.cues(2);
    let said: Vec<_> = cues.iter().map(|c| (c.bar.map(|b| b.0 + 1), c.section.as_deref(), c.kind, c.value, c.last)).collect();
    let program = ControlKind::Program { bank: None };
    assert_eq!(
        said,
        [
            (None, None, program, 5, 5),
            (Some(3), Some("Verse"), ControlKind::Cc(4), 0, 70),
            (Some(5), Some("Chorus"), program, 9, 9)
        ]
    );
    assert_eq!((cues[1].events, cues[1].ch, cues[1].bar.unwrap().1), (8, 2, 2.0));
    assert!(cues[0].at == 0.0 && (cues[2].at - 10.0).abs() < 1e-9, "after a bar at 120");
    // From the verse on, the program of before is sent in the count-in, which is nowhere in the song.
    let verse = show.song.scope(None).ranges()[3];
    let job = show.song.job(&counted(1), &show.cells(verse), Path::new("/nowhere"), None);
    let first = &job.cues(2)[0];
    assert_eq!((first.at, first.song, first.value), (0.0, None, 5));
}

#[test]
fn routing_that_spoils_a_shows_files_is_told() {
    let kinds = |show: &Show, settings: &Settings, cells: &[(From, Range)]| -> Vec<(NoteKind, Option<TrackId>)> {
        let job = show.song.job(settings, cells, Path::new("/nowhere"), None);
        job.notes().iter().map(|n| (n.kind, n.track)).collect()
    };
    let good = show();
    let all = good.cells(Range::Song);
    assert_eq!(kinds(&good, &counted(1), &all), []);
    // Without the click's file nothing counts, and the click is nowhere.
    let without = [all[0], all[2]];
    assert_eq!(kinds(&good, &counted(1), &without), [(NoteKind::NoCount, None), (NoteKind::LeftOut, Some(good.click))]);
    let with_master = [all[0], all[1], (From::Master, Range::Song)];
    assert_eq!(kinds(&good, &counted(1), &with_master), [(NoteKind::ClickInside, Some(good.click))]);

    // Muted, the click's file beside others is silent.
    let mut muted = show();
    let props = TrackProps { mute: true, ..muted.song.project.track(muted.click).unwrap().props.clone() };
    Op::SetTrack { id: muted.click, props }.apply(&mut muted.song.project).unwrap();
    assert_eq!(kinds(&muted, &counted(1), &all_of(&muted)), [(NoteKind::Silent, Some(muted.click)), (NoteKind::NoCount, None)]);

    // Sent into the band's room, and a track of the band's in a file of its own.
    let mut sent = show();
    let audio = sent.song.source(RATE, vec![noise(1.0, 3)]);
    let kick = sent.song.track("Kick", Some(sent.band), Some((audio, 1.0)), |_| {});
    let props = sent.song.project.track(sent.click).unwrap().props.clone();
    let props = TrackProps { sends: vec![Send::new(sent.band, 0.0)], ..props };
    Op::SetTrack { id: sent.click, props }.apply(&mut sent.song.project).unwrap();
    let mut cells = all_of(&sent);
    cells.push((From::Track(kick), Range::Song));
    assert_eq!(kinds(&sent, &counted(0), &cells), [(NoteKind::ClickInside, Some(sent.click)), (NoteKind::Twice, Some(kick))]);

    // From the start of a song whose first program is at its chorus.
    let mut late = show();
    let project = &mut late.song.project;
    let mut item = project.track(late.pedal).unwrap().items().next().unwrap().clone();
    let Content::Midi(midi) = &mut item.content else { unreachable!() };
    midi.clip_mut().controls.remove(0);
    Op::SetItem(item).apply(project).unwrap();
    assert_eq!(kinds(&late, &counted(1), &all_of(&late)), [(NoteKind::NoFirstProgram, Some(late.pedal))]);
}

fn all_of(show: &Show) -> Vec<(From, Range)> {
    show.cells(Range::Song)
}

#[test]
fn files_read_back_are_right_as_written_and_a_wrong_one_is_named() {
    let show = show();
    for (format, depth) in [(Format::Wav, Depth::Int16), (Format::Flac, Depth::Int24), (Format::Mp3, Depth::Int16)] {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings { format, depth, ..counted(2) };
        let job = show.song.job(&settings, &show.cells(Range::Song), dir.path(), None);
        let checked = job.check(&show.done(&job));
        assert_eq!(checked.faults, [], "{format:?}");
        // The count-in, the start (the intro's too), the verse, the chorus; three sections and a cue.
        assert_eq!((checked.files, checked.clicks, checked.marks), (3, if format == Format::Wav { 4 } else { 0 }, 4));
    }

    let dir = tempfile::tempdir().unwrap();
    let job = show.song.job(&counted(1), &show.cells(Range::Song), dir.path(), None);
    let done = show.done(&job);
    let path = |n: usize| done[n].as_ref().unwrap().path.clone();
    // The click 10 ms late and so longer, and a `.mid` whose first cue and chorus moved.
    let (l, _, _) = read(&path(1));
    let late: Vec<f32> = std::iter::repeat_n(0.0, 480).chain(l).flat_map(|x| [x, x]).collect();
    moody_engine::save_wav(&path(1), RATE, &late).unwrap();
    let mut mid = Smf::from_bytes(&std::fs::read(path(2)).unwrap()).unwrap();
    mid.markers[3].0 += PPQ;
    mid.tracks[0].clip.controls[0].at += PPQ;
    std::fs::write(path(2), mid.to_bytes()).unwrap();
    let checked = job.check(&done);
    let of = |n: usize| checked.faults.iter().filter(|f| f.file == n).map(|f| f.why.as_str()).collect::<Vec<_>>();
    assert!(of(0).is_empty());
    assert!(of(1)[0].contains("long, and"), "{checked:?}");
    assert_eq!(of(1)[1..].iter().filter(|w| w.contains("off by 10 ms")).count(), 4, "{checked:?}");
    assert_eq!(of(2).len(), 2, "{checked:?}");
}

#[test]
fn the_count_in_is_kept_in_a_preset() {
    let mut preset = Preset::builtins().remove(1);
    preset.settings = Settings { count_in: 2, midi: MidiFiles::Also, ..Settings::default() };
    let text = preset.to_toml();
    assert_eq!(Preset::parse("Stems", preset.place, &text).unwrap(), preset);
    assert!(!Preset::builtins()[0].to_toml().contains("\ncount_in"), "said only where there is one");
    assert!(Preset::parse("Stems", preset.place, &text.replace("count_in = 2", "count_in = 9")).unwrap_err().contains("4 bars"));
}

#[test]
fn a_track_of_moodys_own_instrument_has_a_stem_with_sound() {
    let mut song = Song::new();
    let keys = song.track("Keys", None, None, |p| p.fx = vec![fx("piano", &[])]);
    let lane = song.project.track(keys).unwrap().lanes[0].id;
    let clip = Clip::new(vec![Note::new(0, PPQ, 60, 100)], vec![]);
    Op::InsertItem { lane, item: Item::new_midi(clip, 0.0, 1.0) }.apply(&mut song.project).unwrap();
    let scope: Scope = song.scope(None);
    assert_eq!(scope.no_audio(From::Track(keys)), None);
    let files = file_names(&scope, &Settings::default(), &[(From::Track(keys), Range::Song)], Path::new("/nowhere"));
    assert!(files.len() == 1 && !files[0].as_ref().unwrap().is_midi());
}

/// Two more devices in a folder: a delay on channel 7 with a program and a lane, on `port`, and a
/// light on channel `light`.
fn with_devices(show: &mut Show, port: &str, light: u8) -> TrackId {
    let out = |port: &str, channel| Some(MidiOut { port: port.into(), channel });
    let folder = show.song.track("Devices", None, None, |_| {});
    let program = |beat: i64, value| Control { at: beat * PPQ, ch: 0, kind: ControlKind::Program { bank: Some(129) }, value };
    for (name, out, clip) in [
        ("Delay", out(port, 6), Clip::new(vec![], vec![program(0, 1), program(16, 2)])),
        ("Light", out(port, light), Clip::new(vec![Note::new(16 * PPQ, PPQ, 60, 100)], vec![program(0, 3)])),
    ] {
        let id = show.song.track(name, Some(folder), None, |p| p.midi_out = out);
        let lane = show.song.project.track(id).unwrap().lanes[0].id;
        Op::InsertItem { lane, item: Item::new_midi(clip, 0.0, 14.0) }.apply(&mut show.song.project).unwrap();
    }
    folder
}

#[test]
fn every_device_goes_in_one_mid_of_one_chunk_each_on_its_channel() {
    let mut show = show();
    let folder = with_devices(&mut show, "Helix", 9);
    let mut cells = show.cells(Range::Song);
    cells.push((From::Track(folder), Range::Song));
    let dir = tempfile::tempdir().unwrap();
    // One each, and the folder's has both of its own.
    let job = show.song.job(&counted(1), &cells, dir.path(), None);
    assert_eq!(job.files.iter().filter(|f| f.is_midi()).count(), 2);
    assert_eq!(job.files.len(), 4, "a folder of devices has no file of silence");

    let job = show.song.job(&Settings { one_mid: true, ..counted(1) }, &cells, dir.path(), None);
    let names: Vec<_> = job.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names.len(), 3, "{names:?}");
    assert!(names[2].contains("MIDI") && names[2].ends_with(".mid"), "{names:?}");
    assert!(matches!(&job.files[2].kind, FileKind::Devices { tracks, .. } if tracks.len() == 3));
    assert_eq!(job.notes(), []);
    let done = show.done(&job);
    let bytes = std::fs::read(&done[2].as_ref().unwrap().path).unwrap();
    let smf = smf::Smf::read(&bytes).unwrap();
    assert_eq!((smf.format, smf.tracks.len()), (0, 1));
    let mid = Smf::from_bytes(&bytes).unwrap();
    let programs = |ch: u8| -> Vec<_> {
        let of = mid.tracks[0].clip.controls.iter().filter(|c| c.ch == ch);
        of.filter(|c| matches!(c.kind, ControlKind::Program { .. })).map(|c| (c.at / PPQ, c.kind, c.value)).collect()
    };
    let bank = |bank| ControlKind::Program { bank };
    // All are ready as the count-in begins; a bank stays with its program between the others'.
    assert_eq!(programs(2), [(0, bank(None), 5), (20, bank(None), 9)]);
    assert_eq!(programs(6), [(0, bank(Some(129)), 1), (20, bank(Some(129)), 2)]);
    assert_eq!(programs(9), [(0, bank(Some(129)), 3)]);
    assert_eq!(mid.tracks[0].clip.notes.iter().map(|n| (n.at / PPQ, n.ch)).collect::<Vec<_>>(), [(20, 9)]);
    assert_eq!(mid.markers.len(), 4);
    assert!(mid.tempo.len() == 2 && mid.tempo[1].0 == 20 * PPQ);
    let checked = job.check(&done);
    assert_eq!((checked.faults.as_slice(), checked.files, checked.marks), ([].as_slice(), 3, 4));
    assert_eq!(job.cues(2).len(), 6);

    // The master stands for all of them, and a preset keeps it.
    let of_master = show.song.job(&Settings { one_mid: true, ..counted(1) }, &[(From::Master, Range::Song)], dir.path(), None);
    assert_eq!(of_master.files.iter().map(|f| f.is_midi()).collect::<Vec<_>>(), [false, true]);
    let mut preset = Preset::builtins().remove(1);
    preset.settings.one_mid = true;
    assert_eq!(Preset::parse("Stems", preset.place, &preset.to_toml()).unwrap(), preset);
}

#[test]
fn two_devices_on_one_channel_are_told_where_they_share_a_file() {
    for (port, light) in [("Strymon", 2), ("Helix", 2), ("Helix", 9)] {
        let mut show = show();
        let folder = with_devices(&mut show, port, light);
        let mut cells = show.cells(Range::Song);
        cells.push((From::Track(folder), Range::Song));
        let kinds = |one_mid| {
            let job = show.song.job(&Settings { one_mid, ..counted(1) }, &cells, Path::new("/nowhere"), None);
            job.notes().iter().map(|n| n.kind).collect::<Vec<_>>()
        };
        assert_eq!(kinds(false), []);
        assert_eq!(kinds(true), vec![NoteKind::SameChannel; if light == 2 { 1 } else { 0 }], "{port} {light}");
    }
}

#[test]
fn a_stem_with_nothing_to_play_in_a_section_is_silent_there_and_right() {
    let mut show = show();
    let audio = show.song.source(RATE, vec![noise(2.0, 3)]);
    let solo = show.song.track("Solo", None, Some((audio, 2.0)), |_| {});
    let dir = tempfile::tempdir().unwrap();
    let ranges = show.song.scope(None).ranges();
    // It plays in the intro alone.
    let cells = [ranges[2], ranges[4]].map(|r| (From::Track(solo), r));
    let job = show.song.job(&counted(0), &cells, dir.path(), None);
    let done = show.done(&job);
    assert_eq!(job.check(&done).faults, []);
    let nothing = vec![0.0; 2 * read(&done[0].as_ref().unwrap().path).0.len()];
    moody_engine::save_wav(&done[0].as_ref().unwrap().path, RATE, &nothing).unwrap();
    assert_eq!(job.check(&done).faults.iter().map(|f| (f.file, f.why.as_str())).collect::<Vec<_>>(), [(0, "is silent")]);
}
