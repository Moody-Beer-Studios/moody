//! Freezing a track (T-7): its items through its polarity and fx, rendered once to a file
//! that then plays in their place, so its plug-ins can go. The freeze point is before the
//! fader, pan and sends: the mix still works on a frozen track. The file is rendered as a
//! job of its own (`job`), from a project of that track alone at unity, so that it is what
//! the track hands its fader, aligned with the timeline (its fx latency dropped, as a
//! render drops it); played back it needs no compensation, and the rest of the mix is
//! compensated as it would be for a track without latency.
//!
//! Files live in the project's cache (`.moody/freeze/`). A file that is lost, unreadable
//! or no longer fits the track (its `key`) leaves the track playing live: `lost` says
//! which, and `heard` is the project the engine and renders should play then.

use crate::media::{Audio, Media};
use crate::render::{Channels, Depth, Format, Job, Planned, Range, Settings, Source, TAIL_CAP};
use moody_model::{Composition, CompositionId, Content, FxKind, Master, Project, SourceId, Track, TrackId};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// Where the file of freeze `id` is, in the project's freeze folder `dir`
/// (`Store::freeze_dir`).
pub fn path(dir: &Path, id: SourceId) -> PathBuf {
    dir.join(format!("{id}.wav"))
}

/// What a frozen file depends on, as a short text: the track's lanes, comps, polarity,
/// fx and the automation of its fx (plug-ins' settings left out: they cannot change while it is frozen, and a plug-in
/// may write the same settings in other bytes), the files its items play by content, and
/// the tempo when it has clicks or notes. Two keys alike mean the file still fits.
pub fn key(project: &Project, track: &Track) -> String {
    let mut fx = track.props.fx.clone();
    for slot in &mut fx {
        if let FxKind::Plugin { state, .. } = &mut slot.kind {
            *state = None;
        }
    }
    let files: Vec<&str> =
        track.items().filter_map(|i| i.source()).filter_map(|s| project.source(s)).map(|s| s.hash.as_str()).collect();
    // Clicks and notes sit on the tempo map: a tempo change makes another file.
    let clicks = track.items().any(|i| !matches!(i.content, Content::Audio { .. }));
    let tempo = composition_of(project, track.id).filter(|_| clicks).map(|c| &c.props.tempo);
    // The lanes of its fx and of what its instrument is sent are in the file (X-7, I-4); a
    // track without them keys as before.
    let fx_lanes: Vec<_> = track.automation.lanes.iter().filter(|l| l.target.in_chain()).collect();
    let text = match fx_lanes.is_empty() {
        true => serde_json::to_string(&(&track.lanes, &track.comp, &track.comps, track.props.phase, &fx, files, tempo)),
        false => serde_json::to_string(&(
            &track.lanes,
            &track.comp,
            &track.comps,
            track.props.phase,
            &fx,
            files,
            tempo,
            (track.automation.mode, fx_lanes),
        )),
    }
    .unwrap_or_default();
    // FNV-1a: stable across builds and machines, as the key is stored.
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

fn composition_of(project: &Project, track: TrackId) -> Option<&Composition> {
    project.compositions.iter().find(|c| c.tracks_flat().iter().any(|(t, _)| t.id == track))
}

/// Why `track` cannot be frozen, if it cannot: a folder (what its children bring would be
/// frozen into it), a track that sends feed (they would be heard twice), an armed one
/// (a recording would land on a frozen track) or one with nothing on it.
pub fn refusal(project: &Project, track: TrackId) -> Option<String> {
    let Some(t) = project.track(track) else { return Some("the track is gone".into()) };
    let name = &t.props.name;
    let fed = project.all_tracks().iter().any(|o| o.props.sends.iter().any(|s| s.to == track));
    if !t.children.is_empty() {
        Some(format!("“{name}” is a folder: freeze the tracks in it"))
    } else if fed {
        Some(format!("“{name}” is fed by sends, which would be heard twice: it cannot be frozen"))
    } else if let Some(out) = &t.props.midi_out {
        Some(crate::midi_out::no_audio(name, out))
    } else if t.props.armed {
        Some(format!("“{name}” is armed: disarm it to freeze it"))
    } else if t.items().next().is_none() {
        Some(format!("“{name}” has nothing to freeze"))
    } else {
        None
    }
}

/// The render that freezes `track` into the file of freeze `id`, at `rate`: the track
/// alone, at unity, unmuted, through no master, over its items and the tail of its fx,
/// as 32-bit float so that it plays back as it was heard.
pub fn job(project: &Project, track: TrackId, id: SourceId, dir: &Path, rate: u32, media: &Media) -> Result<Job, String> {
    if let Some(why) = refusal(project, track) {
        return Err(why);
    }
    let composition = composition_of(project, track).ok_or("the track is gone")?;
    let mut alone = project.track(track).ok_or("the track is gone")?.clone();
    let props = &mut alone.props;
    (props.gain_db, props.pan, props.mute, props.solo) = (0.0, 0.0, false, false);
    props.sends.clear();
    (props.output, props.freeze, props.input) = (None, None, None);
    // Its fader, pan, mute and sends play after the file, live: only the lanes of its fx
    // and of what its instrument is sent are in it.
    alone.automation.lanes.retain(|l| l.target.in_chain());
    let mut props = composition.props.clone();
    props.master = Master::default();
    let mut solo = project.clone();
    // The tracks it shares warped items with in an edit group come along, silent (D-10).
    let tracks = [vec![alone], crate::warp::guides(composition, track)].concat();
    solo.compositions = vec![Composition { id: composition.id, props, tracks }];
    let to = solo.compositions[0].end();
    let file = path(dir, id);
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let base = file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let settings = Settings {
        format: Format::Wav,
        depth: Depth::Float32,
        rate: Some(rate),
        dither: Some(false),
        // Plug-ins often say they ring for less than they do (an EQ says not at all): the
        // file runs as long as a render's tail may, and `trim` cuts the silence off.
        tail: Some(TAIL_CAP),
        through_master: false,
        channels: Channels::Stereo,
        ..Settings::default()
    };
    let planned = Planned::audio(Source::Master, Range::Song, 0.0, to, name, base, file);
    Ok(Job { project: solo, composition: composition.id, media: media.clone(), settings, rate, files: vec![planned] })
}

/// Below this a frozen file's end is silence, and is cut off when it is read (−140 dB).
const SILENT: f32 = 1e-7;

/// Cuts the silence off the end of a frozen file as it is read, so that a track that
/// rings for a second does not hold ten in memory.
pub fn trim(audio: &mut Audio) {
    let heard = audio.channels.iter().map(|c| c.iter().rposition(|x| x.abs() > SILENT).map_or(0, |i| i + 1)).max();
    let end = heard.unwrap_or(0);
    for channel in &mut audio.channels {
        channel.truncate(end);
        channel.shrink_to_fit();
    }
}

/// The tracks of `project` that play live though frozen, with why: their file is not in
/// `media` (lost, unreadable, still loading is not counted here) or no longer fits them.
pub fn stale(project: &Project) -> Vec<(TrackId, String)> {
    let tracks = project.all_tracks();
    let frozen = tracks.iter().filter_map(|t| Some((t, t.props.freeze.as_ref()?)));
    frozen.filter(|(t, f)| key(project, t) != f.key).map(|(t, _)| (t.id, "it has changed since it was frozen".into())).collect()
}

/// `project` as it is played when the tracks of `live` play live though frozen.
pub fn heard<'a>(project: &'a Project, live: &[TrackId]) -> Cow<'a, Project> {
    if live.is_empty() {
        return Cow::Borrowed(project);
    }
    let mut project = project.clone();
    for composition in &mut project.compositions {
        thaw(&mut composition.tracks, live);
    }
    Cow::Owned(project)
}

fn thaw(tracks: &mut [Track], live: &[TrackId]) {
    for track in tracks {
        if live.contains(&track.id) {
            track.props.freeze = None;
        }
        thaw(&mut track.children, live);
    }
}

/// Reads the file of every frozen track of `project` (in freeze folder `dir`) into `media`, for a
/// render without a window. Returns the tracks that play live instead, with why.
pub fn load(project: &Project, dir: &Path, media: &mut Media) -> Vec<(TrackId, String)> {
    let mut live = stale(project);
    for track in project.all_tracks() {
        let Some(freeze) = &track.props.freeze else { continue };
        if live.iter().any(|(t, _)| *t == track.id) || media.get(freeze.id).is_some() {
            continue;
        }
        match Audio::load_wav(&path(dir, freeze.id)) {
            Ok(mut audio) => {
                trim(&mut audio);
                media.insert(freeze.id, audio);
            }
            Err(e) => live.push((track.id, format!("its frozen audio cannot be read: {e}"))),
        }
    }
    live
}

/// The composition of a project to freeze in, for callers that only have the track.
pub fn composition(project: &Project, track: TrackId) -> Option<CompositionId> {
    composition_of(project, track).map(|c| c.id)
}
