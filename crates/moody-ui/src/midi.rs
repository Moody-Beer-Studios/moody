//! MIDI in the window (I-1): the tracks that take MIDI record it rather than audio, its
//! ports are opened once a track takes MIDI, and capture keeps what armed ones hear.

use crate::app::App;
use moody_core::RecordedMidi;
use moody_engine::MidiTake;
use moody_model::{MidiIn, TrackId};

/// How far past its last message a stretch of captured MIDI reaches, seconds, so that its
/// last note-off is inside the item.
const CAPTURE_TAIL: f64 = 0.05;

impl App {
    /// The armed tracks that take MIDI, with what they hear.
    pub(crate) fn armed_midi(&self) -> Vec<(TrackId, MidiIn)> {
        let tracks = self.session.project().all_tracks();
        let armed = tracks.into_iter().filter(|t| t.props.armed && !t.is_click());
        armed.filter_map(|t| Some((t.id, t.props.midi_in.clone()?))).collect()
    }

    /// Each frame: the MIDI ports open while a track takes MIDI (and stay open after), and
    /// capture keeping what the armed ones hear.
    pub(crate) fn sync_midi(&mut self) {
        if !self.audio {
            return;
        }
        let takes = self.session.project().all_tracks().iter().any(|t| t.takes_midi() || t.props.midi_out.is_some());
        if takes && !self.midi_open {
            self.engine.open_midi();
            self.midi_open = true;
        }
        let secs = self.settings.num("capture_minutes") * 60.0;
        self.engine.set_midi_capture(secs, self.armed_midi());
    }

    /// Starts recording the armed tracks that take MIDI; which they are.
    pub(crate) fn start_midi_recording(&mut self) -> Vec<TrackId> {
        let tracks = self.armed_midi();
        if tracks.is_empty() {
            return Vec::new();
        }
        self.engine.open_midi();
        self.midi_open = true;
        let ids = tracks.iter().map(|(id, _)| *id).collect();
        self.engine.record_midi(tracks);
        ids
    }

    /// Ends the MIDI recording: a take per track from `from` to `until`, what was played
    /// in the pre-roll behind its left edge. Tracks that heard nothing are said. Round a
    /// loop (`looped`, R-6) a take per pass in which something was played, and second the
    /// takes of the pass that was stopped where an earlier one was played to its end:
    /// those are kept but do not play.
    pub(crate) fn finish_midi_recording(
        &mut self,
        start: f64,
        from: f64,
        until: f64,
        looped: Option<(f64, f64)>,
        notes: &mut Vec<String>,
    ) -> (Vec<RecordedMidi>, Vec<RecordedMidi>) {
        if !self.engine.recording_midi() {
            return (Vec::new(), Vec::new());
        }
        let takes = self.engine.finish_midi(start, until);
        let (mut out, mut short) = (Vec::new(), Vec::new());
        let mut tracks: Vec<TrackId> = Vec::new();
        for take in &takes {
            if !tracks.contains(&take.track) {
                tracks.push(take.track);
            }
        }
        for track in tracks {
            let played = |t: &&MidiTake| t.track == track && !(t.notes.is_empty() && t.controls.is_empty());
            let passes: Vec<&MidiTake> = takes.iter().filter(played).collect();
            if passes.is_empty() {
                notes.push(format!("no MIDI came in on “{}”", self.track_name_of(track)));
            }
            let complete = passes.iter().any(|t| t.ended.is_some());
            for take in passes {
                let begins = looped.filter(|_| take.pass > 0).map_or(from, |(start, _)| start);
                let ends = take.ended.map_or(until, |at| looped.map_or(at, |(_, end)| end));
                match take.ended.is_some() || !complete {
                    true => out.push(recorded(take.clone(), begins, ends)),
                    false => short.push(recorded(take.clone(), begins, ends)),
                }
            }
        }
        (out, short)
    }

    /// What capture held of MIDI, as takes: each stretch from its first message to just
    /// past its last.
    pub(crate) fn capture_midi(&mut self) -> Vec<RecordedMidi> {
        let takes = self.engine.capture_midi();
        takes
            .into_iter()
            .map(|take| {
                let (from, until) = (take.from, take.until + CAPTURE_TAIL);
                recorded(take, from, until)
            })
            .collect()
    }
}

fn recorded(take: MidiTake, from: f64, until: f64) -> RecordedMidi {
    RecordedMidi { track: take.track, notes: take.notes, controls: take.controls, from, until }
}

impl App {
    /// What a track that takes MIDI can hear: every port, then each port there is.
    pub(crate) fn midi_choices(&self) -> Vec<MidiIn> {
        let ports = self.engine.midi_ports().inputs.iter().map(|p| MidiIn { port: Some(p.clone()), channel: None });
        std::iter::once(MidiIn::default()).chain(ports).collect()
    }
}

impl App {
    /// The tracks that take MIDI and have no instrument that plays (none in the chain, or
    /// one that is missing or bypassed): what the status line says, as they are silent.
    /// One used as a bus is left out.
    pub(crate) fn silent_midi_notices(&self) -> Vec<String> {
        let installed = self.session.installed();
        let plays = |slot: &moody_model::FxSlot| match &slot.kind {
            moody_model::FxKind::Plugin { format, id, .. } => {
                !slot.bypass
                    && installed.iter().any(|p| p.format == *format && p.id == *id && p.instrument)
                    && self.plugins.why_missing(slot).is_none()
            }
            moody_model::FxKind::Builtin { .. } => false,
        };
        let tracks = self.session.project().all_tracks();
        // A track that other tracks send to, or that holds tracks, and has no MIDI of its
        // own is used as a bus (a return with a reverb): its silence is meant.
        let bus = |t: &moody_model::Track| {
            let fed = !t.children.is_empty() || tracks.iter().any(|o| o.props.sends.iter().any(|s| s.to == t.id));
            fed && !t.items().any(|i| i.is_midi())
        };
        let silent: Vec<&str> = tracks
            .iter()
            .filter(|t| t.takes_midi() && t.props.midi_out.is_none() && t.props.freeze.is_none() && !t.props.fx.iter().any(plays))
            .filter(|t| !bus(t))
            .map(|t| t.props.name.as_str())
            .collect();
        // One notice for each kind, however many tracks: the status line has to keep room
        // for what was just done (as with outputs the device does not have).
        let mut out = Vec::new();
        match silent[..] {
            [] => {}
            [name] => out.push(format!("“{name}” has no instrument: its MIDI is silent")),
            _ => out.push(format!("{} tracks have no instrument: their MIDI is silent", silent.len())),
        }
        // A port unplugged: the track's MIDI goes nowhere until it is back.
        let gone: Vec<(&str, &str)> = tracks
            .iter()
            .filter(|_| self.midi_open)
            .filter_map(|t| Some((t.props.name.as_str(), t.props.midi_out.as_ref()?.port.as_str())))
            .filter(|(_, port)| !self.midi_port_there(port))
            .collect();
        match gone[..] {
            [] => {}
            [(name, port)] => out.push(format!("“{name}” plays to {port}, which is not there")),
            _ => out.push(format!("{} tracks play to MIDI ports that are not there", gone.len())),
        }
        out
    }

    /// Whether the MIDI output port `name` is there, as last listed.
    pub(crate) fn midi_port_there(&self, name: &str) -> bool {
        self.engine.midi_ports().outputs.iter().any(|p| p == name)
    }
}

impl App {
    /// On the simulated devices: plays `bytes` on the simulated MIDI input port `port`,
    /// `after` seconds of the device's clock from now. Whether there is such a port open.
    pub fn simulate_midi(&mut self, port: &str, after: f64, bytes: [u8; 3]) -> bool {
        self.engine.sim_midi(port, after, bytes)
    }
}
