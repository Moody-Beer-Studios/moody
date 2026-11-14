//! What an instrument is given besides audio: MIDI messages placed within a block, and
//! where the transport is, which hosted plug-ins also hand on (tempo-synced delays).

/// A MIDI message of up to three bytes (`bytes[0]` the status), `frame` frames into the
/// block it is given with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiEvent {
    pub frame: u32,
    pub bytes: [u8; 3],
}

impl MidiEvent {
    pub fn note_on(frame: u32, ch: u8, pitch: u8, vel: u8) -> Self {
        Self { frame, bytes: [0x90 | (ch & 15), pitch & 127, vel & 127] }
    }

    pub fn note_off(frame: u32, ch: u8, pitch: u8, vel: u8) -> Self {
        Self { frame, bytes: [0x80 | (ch & 15), pitch & 127, vel & 127] }
    }

    pub fn channel(&self) -> u8 {
        self.bytes[0] & 15
    }

    /// A note-on with a velocity (a note-on of velocity 0 is a note-off, as MIDI has it).
    pub fn is_note_on(&self) -> bool {
        self.bytes[0] & 0xf0 == 0x90 && self.bytes[2] > 0
    }

    pub fn is_note_off(&self) -> bool {
        self.bytes[0] & 0xf0 == 0x80 || (self.bytes[0] & 0xf0 == 0x90 && self.bytes[2] == 0)
    }
}

/// The transport at the start of a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transport {
    pub playing: bool,
    /// Quarter notes per minute here.
    pub bpm: f64,
    /// Quarter notes from the start of the song.
    pub beat: f64,
    pub secs: f64,
    /// The quarter note the bar here starts on, and the bar, counted from 0.
    pub bar_beat: f64,
    pub bar: u32,
    /// The signature: beats in a bar and the note that is one.
    pub signature: (u32, u32),
    /// The loop, in quarter notes, while one is on.
    pub looping: Option<(f64, f64)>,
}

impl Default for Transport {
    fn default() -> Self {
        Self { playing: false, bpm: 120.0, beat: 0.0, secs: 0.0, bar_beat: 0.0, bar: 0, signature: (4, 4), looping: None }
    }
}
