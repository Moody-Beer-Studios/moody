//! What a `.mid` of a track or of the project holds (I-7, N-6): what plays, as playback
//! has it (`crate::midi::plan`), in the model's ticks counted from the range's start.
//!
//! - A track plays its comp: the lanes and takes its comp picks, lanes muted left out, the
//!   pieces cut where the comp cuts them, and the main lane's items inside a comp through
//!   it (its gain too); within a piece, the notes that start in its window, each ended at
//!   the piece's end at the latest. Muted items are left out; overlapping items both play,
//!   as they do (MIDI does not crossfade). An item's gain is heard as velocity, scaled as
//!   playback scales it.
//! - Where the comp changes lane, a note belongs to the lane that plays at its start. Audio
//!   pieces run half a crossfade (10 ms) past a comp's boundary to fade there, and playback
//!   gives MIDI pieces the same margin, so a note on either side of the boundary within it
//!   sounds from both lanes; the file cuts at the boundary itself instead.
//! - Ticks come from beats, never from seconds: what follows the tempo is where it is.
//! - A range is cut and counted from its start: a note starting before it is not heard (it
//!   is not chased, as playback does not), one running past its end ends there. The
//!   controllers, pitch bend, pressure and program (with its bank) last set before the start
//!   are written at tick 0, as playback chases them on a seek; one the range itself sets
//!   at its start is written instead.
//! - Track mute and solo are the mix's, not the part's: a track's `.mid` has its notes
//!   whether or not the track is muted.
//! - The conductor has the tempo in force at the range's start and the changes in it (a
//!   ramp as steps a 32nd note apart, each at the average tempo of its stretch, so every
//!   step lands at its time), the signature in force and those in it, and the sections and
//!   markers that begin in it, by name.

use moody_model::smf::{Part, Song};
use moody_model::{Clip, Composition, Content, Control, ControlKind, Midi, Note, PPQ, TempoMap, Track};

/// The ticks of a ramp's steps: a 32nd note.
const RAMP_STEP: f64 = PPQ as f64 / 8.0;

/// The tick of a time on the timeline, from the song's start.
fn tick_of(tempo: &TempoMap, secs: f64) -> i64 {
    (tempo.beat_at(secs) * PPQ as f64).round() as i64
}

/// Whether a track has MIDI to export: a MIDI item on any lane.
pub fn has_midi(track: &Track) -> bool {
    track.items().any(|i| i.is_midi())
}

/// Where a controller event's value is kept in a chase: by channel and what it sets.
fn slot(c: &Control) -> (u8, u8, u8) {
    match c.kind {
        ControlKind::Cc(n) => (c.ch, 0, n),
        ControlKind::PitchBend => (c.ch, 1, 0),
        ControlKind::Pressure => (c.ch, 2, 0),
        ControlKind::Program { .. } => (c.ch, 3, 0),
    }
}

/// What `track` plays from `from` to `to` seconds, in ticks from `from`'s.
pub fn played(track: &Track, tempo: &TempoMap, from: f64, to: f64) -> Clip {
    let (lo, hi) = (tick_of(tempo, from), tick_of(tempo, to));
    let mut notes: Vec<Note> = Vec::new();
    let mut controls: Vec<(i64, Control)> = Vec::new();
    let regions = track.regions();
    for piece in track.pieces(None).iter().filter(|p| !p.item.mute) {
        let item = &piece.item;
        let Content::Midi(midi) = &item.content else { continue };
        // The piece within the comp's region it is of, without the crossfade's margin.
        let overlap = |r: &&moody_model::Region| item.end().min(r.end) - item.start.max(r.start);
        let region = regions.iter().filter(|r| r.lane == piece.lane).max_by(|a, b| overlap(a).total_cmp(&overlap(b)));
        let (start, stop) = region.map_or((item.start, item.end()), |r| (item.start.max(r.start), item.end().min(r.end)));
        if stop <= start {
            continue;
        }
        let origin = midi.origin_beat(item.start, tempo) * PPQ as f64;
        let window = (midi.tick_at(item.start, start, tempo), midi.tick_at(item.start, stop, tempo));
        let end = tick_of(tempo, stop);
        let gain = moody_dsp::db_to_gain(item.gain_db);
        for n in midi.clip.notes.iter().filter(|n| Midi::starts_in(n.at, window)) {
            let on = (origin + n.at as f64).round() as i64;
            let off = ((origin + n.end() as f64).round() as i64).min(end).min(hi);
            if on < lo || on >= hi {
                continue;
            }
            let vel = ((n.vel as f32 * gain).round() as i32).clamp(1, 127) as u8;
            notes.push(Note { at: on - lo, len: (off - on).max(1), vel, ..*n });
        }
        for c in midi.clip.controls.iter().filter(|c| Midi::starts_in(c.at, window)) {
            let at = (origin + c.at as f64).round() as i64;
            if at < hi {
                controls.push((at, *c));
            }
        }
    }
    // The last value of each before the range, by time; in one tick, the later item's.
    controls.sort_by_key(|(at, _)| *at);
    let mut chased: Vec<Control> = Vec::new();
    for (_, c) in controls.iter().filter(|(at, _)| *at < lo) {
        match chased.iter_mut().find(|k| slot(k) == slot(c)) {
            Some(k) => *k = Control { at: 0, ..*c },
            None => chased.push(Control { at: 0, ..*c }),
        }
    }
    let inside: Vec<Control> = controls.iter().filter(|(at, _)| *at >= lo).map(|(at, c)| Control { at: at - lo, ..*c }).collect();
    chased.retain(|k| !inside.iter().any(|c| c.at == 0 && slot(c) == slot(k)));
    Clip::new(notes, chased.into_iter().chain(inside).collect())
}

/// The tempo as a list of steps, beat and bpm: a step point as it is, a ramp cut into steps
/// a 32nd note apart, each at the tempo that takes it from its start to its end in the time
/// the ramp does.
fn steps(tempo: &TempoMap) -> Vec<(f64, f64)> {
    let points = tempo.points();
    let mut out = Vec::new();
    for (n, p) in points.iter().enumerate() {
        match points.get(n + 1).filter(|_| p.ramp) {
            Some(next) => {
                let span = next.beat - p.beat;
                let count = ((span * PPQ as f64) / RAMP_STEP).ceil().max(1.0) as usize;
                for k in 0..count {
                    let (b0, b1) = (p.beat + span * k as f64 / count as f64, p.beat + span * (k + 1) as f64 / count as f64);
                    let secs = tempo.secs_at(b1) - tempo.secs_at(b0);
                    out.push((b0, if secs > 0.0 { 60.0 * (b1 - b0) / secs } else { p.bpm }));
                }
            }
            None => out.push((p.beat, p.bpm)),
        }
    }
    out
}

/// What a `.mid` of `tracks` of `composition` from `from` to `to` seconds holds, under the
/// title `title`.
pub fn song(composition: &Composition, tracks: &[&Track], title: &str, from: f64, to: f64) -> Song {
    let tempo = &composition.props.tempo;
    let (b0, b1) = (tempo.beat_at(from), tempo.beat_at(to));
    let lo = (b0 * PPQ as f64).round() as i64;
    let tick = |beat: f64| (beat * PPQ as f64).round() as i64 - lo;
    let near = 1e-9;

    let mut out = Song { title: title.to_string(), len: tick(b1), ..Song::default() };
    for (beat, bpm) in steps(tempo) {
        if beat <= b0 + near {
            out.tempo = vec![(0, bpm)];
        } else if beat < b1 - near && out.tempo.last().is_none_or(|t| t.1 != bpm) {
            out.tempo.push((tick(beat), bpm));
        }
    }
    for sig in tempo.signatures() {
        let beat = tempo.beat_of_bar(sig.bar);
        if beat <= b0 + near {
            out.signatures = vec![(0, sig.beats_per_bar, sig.beat_unit)];
        } else if beat < b1 - near {
            out.signatures.push((tick(beat), sig.beats_per_bar, sig.beat_unit));
        }
    }
    for s in composition.props.sections.iter().filter(|s| s.start >= from - near && s.start < to - near) {
        out.markers.push((tick(tempo.beat_at(s.start)).max(0), s.name.clone()));
    }
    out.tracks = tracks.iter().map(|t| Part { name: t.props.name.clone(), clip: played(t, tempo, from, to) }).collect();
    out
}

/// The tracks a source's `.mid` holds: those with MIDI among `root` and all under it, in
/// the order of the tree.
pub fn tracks_under(root: &[Track]) -> Vec<&Track> {
    let mut out = Vec::new();
    fn walk<'a>(tracks: &'a [Track], out: &mut Vec<&'a Track>) {
        for t in tracks {
            if has_midi(t) {
                out.push(t);
            }
            walk(&t.children, out);
        }
    }
    walk(root, &mut out);
    out
}

/// Whether a track has no sound of its own to render: it has MIDI but nothing here to play
/// it (no plug-in in its chain that is not bypassed: there is no built-in instrument, so it
/// plays to hardware or nowhere), and no audio, click, children or sends into it that could
/// sound instead. Its cell writes a `.mid` and no audio, rather than a file of silence.
pub fn no_audio(composition: &Composition, track: &Track) -> bool {
    let plugin = track.props.fx.iter().any(|s| !s.bypass && matches!(s.kind, moody_model::FxKind::Plugin { .. }));
    let sound = track.items().any(|i| !i.is_midi());
    let fed = composition.tracks_flat().iter().any(|(t, _)| t.props.sends.iter().any(|s| s.to == track.id));
    has_midi(track) && !plugin && !sound && track.children.is_empty() && !fed && track.props.freeze.is_none()
}

/// The tracks the `.mid` of `source` holds (`tracks_under`): every track with MIDI for the
/// master, the track and those under it for a track.
pub fn tracks_of(composition: &Composition, source: super::Source) -> Vec<&Track> {
    match source {
        super::Source::Master => tracks_under(&composition.tracks),
        super::Source::Track(id) => {
            let flat = composition.tracks_flat();
            flat.into_iter().find(|(t, _)| t.id == id).map_or_else(Vec::new, |(t, _)| tracks_under(std::slice::from_ref(t)))
        }
    }
}
