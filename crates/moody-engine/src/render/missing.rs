//! What the files of a job would miss, asked before any of them is written: recordings and
//! other audio that cannot be read, files fx play from that are gone, plug-ins that do not
//! run. Only what reaches a file counts: not what is on a muted track, under a bypass, in a
//! freeze or outside the file's range, and nothing for a `.mid`, which holds no sound.

use super::{Job, Planned, Source};
use moody_dsp::fx::{amp, cab, convolution};
use moody_model::board::BOARD;
use moody_model::{Content, FxKind, FxSlot, Project, SourceId, Track, TrackId};
use std::collections::HashMap;
use std::path::PathBuf;

/// What a job lacks.
#[derive(Clone, Debug, PartialEq)]
pub enum Lacking {
    /// Audio that items play: silence in its place.
    Audio(SourceId),
    /// A file an fx plays from, whole: the fx plays without it.
    File(PathBuf),
    /// A plug-in, or a built-in this Moody does not have: its slot passes the sound.
    Plugin(FxKind),
}

/// One thing a job lacks, and where it would be heard.
#[derive(Clone, Debug, PartialEq)]
pub struct Missing {
    pub what: Lacking,
    /// Why, as a person is told: "“Verb” is not installed".
    pub why: String,
    /// The tracks that use it, in tree order, and whether the master does.
    pub tracks: Vec<TrackId>,
    pub master: bool,
    /// The files of the job it is heard in, by their places in it.
    pub files: Vec<usize>,
}

/// What of the project one file hears.
struct Hears {
    /// The tracks, each with whether what is on it plays.
    tracks: Vec<(TrackId, bool)>,
    /// Of those, the ones without their fx but for their instrument.
    dry: Vec<TrackId>,
    master: bool,
}

impl Job {
    /// What its files would miss, the audio first, then the fx's files, then the plug-ins.
    /// `why` says of a plug-in's slot, or of a built-in's, why it cannot run.
    pub fn missing(&self, why: &dyn Fn(&FxSlot) -> Option<String>) -> Vec<Missing> {
        let project = &*self.heard();
        let sounding = crate::plan::sounding(project);
        let mut out: Vec<Missing> = Vec::new();
        for (n, file) in self.files.iter().enumerate().filter(|(_, f)| !f.is_midi()) {
            let hears = self.hears(file, project, &sounding);
            for &(id, own) in &hears.tracks {
                let Some(track) = project.track(id) else { continue };
                if own {
                    for (source, why) in self.lost_audio(track, file, project) {
                        note(&mut out, Lacking::Audio(source), why, Some(id), n);
                    }
                }
                if !track.props.fx_bypass {
                    for slot in chain(track, hears.dry.contains(&id)) {
                        self.look_at(slot, why, &mut |what, why| note(&mut out, what, why, Some(id), n));
                    }
                }
            }
            if hears.master {
                for slot in &project.props.master.fx {
                    self.look_at(slot, why, &mut |what, why| note(&mut out, what, why, None, n));
                }
            }
        }
        out.sort_by_key(|m| match m.what {
            Lacking::Audio(_) => 0,
            Lacking::File(_) => 1,
            Lacking::Plugin(_) => 2,
        });
        out
    }

    fn hears(&self, file: &Planned, project: &Project, sounding: &HashMap<TrackId, bool>) -> Hears {
        let (reaching, dry, master) = match file.source {
            Source::Master => (None, Vec::new(), true),
            Source::Track(id) => {
                let dry = if self.settings.stem_fx { Vec::new() } else { self.dry_under(id) };
                (Some(self.reaching(vec![id])), dry, self.settings.through_master)
            }
        };
        // A frozen track plays its file, and nothing inside a frozen folder is computed.
        let live = |t: &Track| t.props.freeze.is_none() && project.frozen_above(t.id).is_none();
        let tracks = project.tracks_flat().into_iter().map(|(t, _)| t);
        let tracks = tracks.filter(|t| live(t) && reaching.as_ref().is_none_or(|ids| ids.contains(&t.id)));
        Hears { tracks: tracks.filter_map(|t| Some((t.id, *sounding.get(&t.id)?))).collect(), dry, master }
    }

    /// The audio that `track` plays in the range of `file` and the job does not have.
    fn lost_audio(&self, track: &Track, file: &Planned, project: &Project) -> Vec<(SourceId, String)> {
        let whole = [(file.from, file.to)];
        let stretches = if file.route.is_empty() { &whole[..] } else { &file.route };
        let mut out: Vec<(SourceId, String)> = Vec::new();
        for item in track.played(None).into_iter().map(|p| p.item).filter(|i| !i.mute) {
            let Content::Audio { source, .. } = item.content else { continue };
            let within = stretches.iter().any(|(from, to)| item.start < *to && item.end() > *from);
            if !within || self.media.get(source).is_some() || out.iter().any(|(s, _)| *s == source) {
                continue;
            }
            let path = project.source(source).map(|s| s.path.as_str()).unwrap_or_default();
            out.push((source, format!("“{}” cannot be read", name_of(path))));
        }
        out
    }

    /// Tells `lacks` what `slot`, or what is on its pedal board, does without.
    fn look_at(&self, slot: &FxSlot, why: &dyn Fn(&FxSlot) -> Option<String>, lacks: &mut dyn FnMut(Lacking, String)) {
        if slot.bypass {
            return;
        }
        if slot.kind.name() == BOARD && matches!(slot.kind, FxKind::Builtin { .. }) {
            for node in slot.board().nodes.iter().filter(|n| n.on) {
                // The parts of the board itself (a split, an oscillator) are always there.
                let part = matches!(node.kind, FxKind::Builtin { .. }) && node.file.is_none();
                if !part {
                    self.look_at(&slot.node_slot(node), why, lacks);
                }
            }
            return;
        }
        if let Some(why) = why(slot) {
            lacks(Lacking::Plugin(slot.kind.clone()), why);
            return;
        }
        for file in slot.files(None).iter().filter(|f| f.pad.is_some() || plays_file(slot)) {
            let path = self.media.folder().join(file.path);
            if !path.is_file() {
                let why = format!("“{}” is not there", name_of(file.path));
                lacks(Lacking::File(path), why);
            }
        }
    }
}

/// The slots of `track`'s chain that are heard: with `dry` its instrument alone, the first
/// that takes notes. A plug-in does not say here whether it does, so on a track with notes
/// each before that counts.
fn chain(track: &Track, dry: bool) -> Vec<&FxSlot> {
    if !dry {
        return track.props.fx.iter().collect();
    }
    let notes = track.items().any(|i| matches!(i.content, Content::Midi(_)));
    let mut out = Vec::new();
    for slot in &track.props.fx {
        match slot.kind {
            FxKind::Plugin { .. } if notes => out.push(slot),
            FxKind::Plugin { .. } => {}
            FxKind::Builtin { .. } if crate::rack::make_builtin_slot(slot).is_some_and(|fx| fx.takes_notes()) => {
                out.push(slot);
                break;
            }
            FxKind::Builtin { .. } => {}
        }
    }
    out
}

/// Whether the settings of `slot` have it play from its file: a cab left on one of its own
/// responses does not miss the file it once had.
fn plays_file(slot: &FxSlot) -> bool {
    let FxKind::Builtin { name, params, .. } = &slot.kind else { return false };
    let at = |param: &str, value: usize| params.get(param).is_some_and(|v| *v as usize == value);
    match name.as_str() {
        "convolution" => at("response", convolution::FILE),
        "cab" => at("response_a", cab::FILE) || at("response_b", cab::FILE),
        "amp" => at("model", amp::CAPTURE),
        _ => true,
    }
}

/// The last part of a path, whichever system wrote it.
fn name_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Adds a use to what is missing: one line for each thing, however many use it.
fn note(out: &mut Vec<Missing>, what: Lacking, why: String, track: Option<TrackId>, file: usize) {
    let same = |a: &Lacking| match (a, &what) {
        (Lacking::Plugin(a), Lacking::Plugin(b)) => a.same_processor(b),
        (a, b) => a == b,
    };
    let at = out.iter().position(|m| same(&m.what) && m.why == why).unwrap_or_else(|| {
        out.push(Missing { what: what.clone(), why, tracks: Vec::new(), master: false, files: Vec::new() });
        out.len() - 1
    });
    let missing = &mut out[at];
    match track {
        Some(id) if !missing.tracks.contains(&id) => missing.tracks.push(id),
        Some(_) => {}
        None => missing.master = true,
    }
    if !missing.files.contains(&file) {
        missing.files.push(file);
    }
}
