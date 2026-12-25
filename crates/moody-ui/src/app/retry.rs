//! Dropping a take that went wrong and recording it again (`⌘.`), and bringing the dropped
//! try back.

use super::*;
use moody_core::RecordedMidi;

pub(crate) const RETRY: &str = "transport.retry";
pub(crate) const BRING_BACK: &str = "transport.bring_back";

/// What a recording made, before it is on any track.
pub(super) struct Ended {
    pub recorded: Vec<Recorded>,
    pub midi: Vec<RecordedMidi>,
    pub short: CutShort,
    pub waves: Vec<LiveWave>,
    /// The files, for the loader: the source, where it is and its hash.
    pub files: Vec<(SourceId, PathBuf, String)>,
    pub notes: Vec<String>,
    /// The loop went round, so that all but the pass that was stopped is complete.
    pub went_round: bool,
    pub at: f64,
    pub tried: u32,
}

impl Ended {
    fn is_empty(&self) -> bool {
        self.recorded.is_empty() && self.midi.is_empty() && self.short.takes.is_empty() && self.short.midi.is_empty()
    }
}

/// The recording that landed last: its step, where the playhead was when it was asked for,
/// and which try it was.
pub(super) struct Landed {
    pub step: u64,
    pub at: f64,
    pub tried: u32,
}

/// A try that was dropped and can come back.
pub(super) enum Dropped {
    /// It never landed. Its files go when the next recording is kept.
    Try(Box<Ended>),
    /// It had landed, and was undone: this many steps to redo, the last of them this one.
    Undone { steps: usize, last: u64 },
}

impl App {
    /// `⌘.`: while recording, drops what this recording made, with no undo step, and records
    /// again from where it was started, pre-roll and all; round a loop the passes that were
    /// played to the end stay. Just after a recording, takes it back and records it again.
    pub(super) fn retry(&mut self) {
        if self.measuring.is_some() {
            return;
        }
        let (at, tried) = if self.recording.is_some() {
            let Some(mut ended) = self.end_recording() else { return };
            let from = (ended.at, ended.tried);
            if ended.went_round {
                let short = std::mem::take(&mut ended.short);
                let (at, tried) = from;
                let pass = Ended {
                    recorded: short.takes,
                    midi: short.midi,
                    short: CutShort::default(),
                    waves: Vec::new(),
                    // The passes that stay are in the same file.
                    files: Vec::new(),
                    notes: Vec::new(),
                    went_round: false,
                    at,
                    tried,
                };
                self.land(ended);
                self.drop_try(pass);
            } else {
                self.drop_try(ended);
            }
            from
        } else {
            let landed = self.landed.as_ref().and_then(|l| Some((l.at, l.tried, self.session.undos_to(l.step)?)));
            let Some((at, tried, steps)) = landed else {
                return self.message = "nothing was recorded since".into();
            };
            let last = self.session.last_step().unwrap_or_default();
            self.stop(false);
            for _ in 0..steps {
                self.act("edit.undo", Value::Null);
            }
            self.landed = None;
            self.forget_dropped();
            self.dropped = Some(Dropped::Undone { steps, last });
            (at, tried)
        };
        self.live.clear();
        self.act("cursor.set", json!({ "seconds": at }));
        self.toggle_record();
        if let Some(recording) = &mut self.recording {
            recording.tried = tried + 1;
        }
    }

    /// Puts the try that was dropped last on its track after all. While the next one is being
    /// recorded that one stops and is dropped in its place, so that nothing is lost.
    pub(super) fn bring_back(&mut self) {
        let Some(dropped) = self.dropped.take() else {
            return self.message = "no try was dropped since the last take that was kept".into();
        };
        let running = self.end_recording();
        self.live.clear();
        let at = running.as_ref().map(|r| r.at);
        match dropped {
            Dropped::Try(ended) => self.land(*ended),
            Dropped::Undone { steps, last } if self.session.redos_to(last) == Some(steps) => {
                for _ in 0..steps {
                    self.act("edit.redo", Value::Null);
                }
            }
            Dropped::Undone { .. } => self.message = "the take that was taken back is gone: something else was done since".into(),
        }
        if let Some(running) = running {
            self.drop_try(running);
        }
        if let Some(at) = at {
            self.act("cursor.set", json!({ "seconds": at }));
        }
    }

    /// Keeps `ended` to be brought back, in place of the try dropped before it; one that was
    /// stopped before the take began has nothing, and leaves that one.
    fn drop_try(&mut self, ended: Ended) {
        if !ended.is_empty() {
            self.forget_dropped();
            self.dropped = Some(Dropped::Try(Box::new(ended)));
        }
    }

    /// The dropped try can no longer come back: its files go, which nothing refers to.
    pub(super) fn forget_dropped(&mut self) {
        if let Some(Dropped::Try(ended)) = self.dropped.take() {
            for (_, path, _) in &ended.files {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    /// Which tracks are being recorded, which try it is and the key that starts it again.
    pub(super) fn recording_says(&self) -> Option<String> {
        let r = self.recording.as_ref()?;
        let names: Vec<String> = r.tracks.iter().chain(&r.midi).map(|t| self.track_name_of(*t)).collect();
        let tried = if r.tried > 1 { format!("Try {} · recording", r.tried) } else { "Recording".into() };
        let key = self.key_label(RETRY).map(|k| format!(" · {k} drops it and starts again")).unwrap_or_default();
        Some(format!("{tried} {}{key}", names.join(", ")))
    }
}
