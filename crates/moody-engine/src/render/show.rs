//! What a live player's files hold and how they are routed (#426): the program changes and
//! controllers of a `.mid` by where in the song they are, and what in the project keeps the
//! files of a job from being the show's: a muted click, a track in no file or in two.

use super::{Job, Planned, Source};
use moody_model::{Control, ControlKind, Output, Project, Track, TrackId};

/// Controller events nearer to each other than this, seconds, are one movement: a pedal
/// swept, a lane's curve.
const SWEEP: f64 = 0.25;

/// A program or a controller a file sends, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    /// Seconds from the start of the file.
    pub at: f64,
    /// Where in the song that is, seconds; none during the count-in.
    pub song: Option<f64>,
    /// The bar and the beat in it, both counted from 0; none during the count-in.
    pub bar: Option<(u32, f64)>,
    /// The section it is in.
    pub section: Option<String>,
    pub track: TrackId,
    pub kind: ControlKind,
    /// The channel, 0–15.
    pub ch: u8,
    pub value: u16,
    /// A movement: how many events, the last value, and when it is reached. One event is
    /// 1, its value and its time.
    pub events: usize,
    pub last: u16,
    pub until: f64,
}

/// What about the routing of a job is worth telling before its files are handed over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    /// A file of silence: its track is muted, or another is soloed.
    Silent,
    /// Bars are counted in and nothing that is rendered counts them.
    NoCount,
    /// The click is heard in a file that is not its own.
    ClickInside,
    /// A track is heard in none of the files.
    LeftOut,
    /// A track is in two of the files: played together, it is there twice.
    Twice,
    /// A track sends programs, but none by its first bar: the pedal starts on whatever it had.
    NoFirstProgram,
    /// Two devices in one `.mid` are on one channel: each gets what is for the other.
    SameChannel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    /// The track it is about, where it is about one.
    pub track: Option<TrackId>,
    /// As a person is told.
    pub text: String,
}

/// What a project sends to each output it plays to: the master, then every track with outputs of
/// its own that can be heard. Together they are all it sounds like (#425).
pub fn outputs_of(project: &Project) -> Vec<(Source, Option<Output>)> {
    let sounding = crate::plan::sounding(project);
    let own = project.tracks.iter().filter(|t| t.props.output.is_some() && sounding.contains_key(&t.id));
    let own = own.filter(|t| !super::midifile::no_audio(project, t)).map(|t| (Source::Track(t.id), t.props.output));
    std::iter::once((Source::Master, project.props.master.output)).chain(own).collect()
}

/// The tracks that play to a MIDI port, in the order of the tree: not those that are muted.
pub fn ports_of(project: &Project) -> Vec<&Track> {
    let sounding = crate::plan::sounding(project);
    let tracks = super::midifile::tracks_under(&project.tracks).into_iter();
    tracks.filter(|t| t.props.midi_out.is_some() && sounding.contains_key(&t.id)).collect()
}

impl Planned {
    /// Where in the song the file is at `secs` from its start; none in its count-in and tail.
    pub fn song_at(&self, secs: f64, lead: f64) -> Option<f64> {
        let mut left = secs - lead;
        if left < -NEAR {
            return None;
        }
        left = left.max(0.0);
        let whole = [(self.from, self.to)];
        let route = if self.route.is_empty() { &whole[..] } else { &self.route };
        for (from, to) in route {
            // An event a rounding before a jump is the next stretch's.
            if left < to - from - NEAR {
                return Some(from + left);
            }
            left = (left - (to - from)).max(0.0);
        }
        None
    }
}

/// Half a millisecond: under a tick at any tempo there is.
pub(super) const NEAR: f64 = 5e-4;

impl Job {
    /// The programs and controllers the file at `n` sends or, for an audio file, would send as
    /// a `.mid`, in order of time.
    pub fn cues(&self, n: usize) -> Vec<Cue> {
        let Some(file) = self.files.get(n) else { return Vec::new() };
        let project = &self.project;
        let tempo = &project.props.tempo;
        let song = super::midifile::song_of(project, file);
        let lead = file.lead_secs(tempo);
        let mut out: Vec<Cue> = Vec::new();
        for (track, part) in super::midifile::tracks_in(project, file).iter().zip(&song.tracks) {
            let mut own: Vec<Cue> = Vec::new();
            for c in &part.clip.controls {
                let at = song.secs_at(c.at);
                let same = |k: &&mut Cue| slot(k.kind) == slot(c.kind) && k.ch == c.ch;
                let sweeps = !matches!(c.kind, ControlKind::Program { .. });
                if let Some(cue) = own.iter_mut().rev().find(same).filter(|k| sweeps && at - k.until < SWEEP) {
                    (cue.events, cue.last, cue.until) = (cue.events + 1, c.value, at);
                    continue;
                }
                own.push(self.cue(file, lead, track.id, c, at));
            }
            out.extend(own);
        }
        out.sort_by(|a, b| a.at.total_cmp(&b.at));
        out
    }

    fn cue(&self, file: &Planned, lead: f64, track: TrackId, c: &Control, at: f64) -> Cue {
        let props = &self.project.props;
        let song = file.song_at(at, lead);
        // The innermost of the sections there: the one that began last.
        let inside = |s: f64| {
            let there = props.sections.iter().filter(|x| !x.is_marker() && x.start <= s + NEAR && x.end() > s + NEAR);
            there.max_by(|a, b| a.start.total_cmp(&b.start)).map(|x| x.name.clone())
        };
        let bar = |s: f64| {
            // On the tick, so that a rounding does not put a downbeat in the bar before.
            let ticks = (props.tempo.beat_at(s) * moody_model::PPQ as f64).round();
            props.tempo.bar_at(ticks / moody_model::PPQ as f64)
        };
        Cue {
            at,
            song,
            bar: song.map(bar),
            section: song.and_then(inside),
            track,
            kind: c.kind,
            ch: c.ch,
            value: c.value,
            events: 1,
            last: c.value,
            until: at,
        }
    }

    /// What of the routing keeps the files from being what a show needs. Not what is missing:
    /// that is `missing`.
    pub fn notes(&self) -> Vec<Note> {
        let project = &*self.heard();
        let sounding = crate::plan::sounding(project);
        let flat = project.tracks_flat();
        let name = |id: TrackId| project.track(id).map_or(String::new(), |t| t.props.name.clone());
        let mut out: Vec<Note> = Vec::new();
        let mut note = |kind, track, text: String| {
            let note = Note { kind, track, text };
            if !out.contains(&note) {
                out.push(note);
            }
        };
        let audio = || self.files.iter().filter(|f| !f.is_midi());
        let master = audio().any(|f| f.source == Source::Master);
        // Each once, whatever the ranges.
        let mut stems: Vec<TrackId> = Vec::new();
        for file in audio() {
            if let Source::Track(id) = file.source
                && !stems.contains(&id)
            {
                stems.push(id);
            }
        }
        let silent = |id: TrackId| !sounding.contains_key(&id);
        for &id in stems.iter().filter(|id| silent(**id)) {
            let why = match project.track(id).is_some_and(|t| t.props.mute) {
                true => "is muted",
                false => "is not heard: a track over it is muted, or another is soloed",
            };
            note(NoteKind::Silent, Some(id), format!("“{}” {why}: its file is silent", name(id)));
        }

        let clicks: Vec<TrackId> = flat.iter().filter(|(t, _)| t.is_click()).map(|(t, _)| t.id).collect();
        let heard = |id: &TrackId| !silent(*id);
        if self.settings.count_in > 0 && audio().next().is_some() {
            let counts = clicks
                .iter()
                .filter(|id| heard(id))
                .any(|id| master || stems.iter().any(|s| self.reaching(vec![*s]).contains(id)));
            if !counts {
                note(NoteKind::NoCount, None, "no click is in the files: the count-in is silent".into());
            }
        }
        // The click where the band's sound is: in the mix beside its own file, or through a folder or a send.
        for &click in clicks.iter().filter(|id| heard(id)) {
            let own = stems.contains(&click);
            if own && master && project.track(click).is_some_and(|t| t.props.output.is_none()) {
                note(NoteKind::ClickInside, Some(click), format!("“{}” is in the master too", name(click)));
            }
            for &stem in stems.iter().filter(|s| **s != click && !clicks.contains(s)) {
                if self.reaching(vec![stem]).contains(&click) {
                    note(
                        NoteKind::ClickInside,
                        Some(click),
                        format!("“{}” is heard in the file of “{}” too", name(click), name(stem)),
                    );
                }
            }
        }

        if !stems.is_empty() {
            let under = |id: TrackId| self.dry_under(id);
            let covered: Vec<TrackId> = stems.iter().flat_map(|s| under(*s)).collect();
            if !master {
                for (track, _) in &flat {
                    let plays = track.items().any(|i| !i.mute) && !super::midifile::no_audio(project, track);
                    let id = track.id;
                    // A folder's own tracks are told one by one, only where they play.
                    if plays && heard(&id) && !covered.contains(&id) {
                        note(NoteKind::LeftOut, Some(id), format!("“{}” is in none of the files", name(id)));
                    }
                }
            }
            for &stem in &stems {
                for &other in stems.iter().filter(|o| **o != stem) {
                    if under(stem).contains(&other) {
                        let text = format!("“{}” is in the file of “{}” and in one of its own", name(other), name(stem));
                        note(NoteKind::Twice, Some(other), text);
                    }
                }
            }
        }

        for (n, file) in self.files.iter().enumerate().filter(|(_, f)| f.is_midi()) {
            let cues = self.cues(n);
            let lead = file.lead_secs(&project.props.tempo);
            let tracks = super::midifile::tracks_in(project, file);
            if let super::FileKind::Devices { .. } = file.kind {
                let sent = |t: &Track, ch: u8| cues.iter().any(|c| c.track == t.id && c.ch == ch && is_program(c.kind));
                let out = |t: &Track| t.props.midi_out.clone();
                for (k, a) in tracks.iter().enumerate() {
                    for b in &tracks[k + 1..] {
                        // Two tracks of one device share its channel, but only one of them picks its sounds.
                        let apart = matches!((out(a), out(b)), (Some(a), Some(b)) if a.port != b.port && a.channel == b.channel);
                        let on = |ch: &u8| sent(a, *ch) && sent(b, *ch);
                        let shared = out(a).filter(|_| apart).map(|o| o.channel & 15).or_else(|| (0..16).find(on));
                        if let Some(ch) = shared {
                            let (a, b) = (&a.props.name, &b.props.name);
                            let text = format!(
                                "“{a}” and “{b}” are both on channel {}: in one file each gets what is for the other",
                                ch + 1
                            );
                            note(NoteKind::SameChannel, Some(tracks[k].id), text);
                        }
                    }
                }
            }
            for track in tracks {
                let mut programs = cues.iter().filter(|c| c.track == track.id && is_program(c.kind));
                if programs.next().is_some_and(|first| first.at > lead + NEAR) {
                    let text = format!(
                        "“{}” sends no program at the start of {}: until its first one the device stays on what it had",
                        track.props.name, file.name
                    );
                    note(NoteKind::NoFirstProgram, Some(track.id), text);
                }
            }
        }
        out
    }
}

fn is_program(kind: ControlKind) -> bool {
    matches!(kind, ControlKind::Program { .. })
}

/// The controller an event sets, whatever it sets it to.
fn slot(kind: ControlKind) -> ControlKind {
    match kind {
        ControlKind::Program { .. } => ControlKind::Program { bank: None },
        kind => kind,
    }
}
