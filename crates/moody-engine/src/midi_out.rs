//! MIDI to hardware (I-5): a track whose MIDI goes to a port and channel (`midi_out`).
//!
//! `midir` 0.11 sends at once: its CoreMIDI output stamps a packet "now" (0, or the host
//! time with `coremidi_send_timestamped`), never a time ahead. So the audio thread does not
//! send: it puts each message on a ring (`OutMsg`) with the host time it is to leave, and a
//! thread of its own (`OutThread`) holds them until then. That time is where the listener
//! hears the message's place in the song: the buffer's host time, the output's latency, the
//! plan's latency (what the fx delay the mix by) and the message's frame, as a recording
//! places what was played (`midi.rs`). So a pedal switches on the bar line the listener
//! hears, not a buffer or two early. Thru (what an armed track hears, played to its port)
//! leaves at once: the player hears the pedal itself, not the mix.
//!
//! The thread sleeps until the next message is due, at most a millisecond at a time, at the
//! user-interactive class: what it adds is the system's wake-up time, expected well under a
//! millisecond on an idle Mac, then CoreMIDI's and the cable's (a USB MIDI frame is 1 ms).
//! Only macOS shares the clock: elsewhere a message leaves when it reaches the thread, up to
//! a buffer early.
//!
//! The simulated output port (`SIM_OUTPUT`) keeps what reached it with its time
//! (`SentMidi`), on the simulated device's clock, for tests.

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

/// A message for a port, to leave at `at_ns` on the clock the audio device stamps buffers
/// with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutMsg {
    pub at_ns: u64,
    /// `port_key` of the port's name.
    pub port: u64,
    pub bytes: [u8; 3],
}

/// What a message to the simulated output port was, and when it was to leave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SentMidi {
    pub at_ns: u64,
    pub bytes: [u8; 3],
}

/// Room on the ring from the audio thread: a dense controller lane on every channel of a
/// port for a buffer is far less.
pub(crate) const RING: usize = 8192;

/// A port's name as the audio thread knows it: FNV-1a, never 0.
pub fn port_key(name: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in name.bytes() {
        hash = (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3);
    }
    hash.max(1)
}

/// Why a track that plays to a port cannot be frozen or rendered: there is no audio.
pub(crate) fn no_audio(name: &str, out: &moody_model::MidiOut) -> String {
    format!(
        "“{name}” plays to {} ch {}: its MIDI leaves Moody, so there is no audio to render (record what the device plays back on an audio track)",
        out.port,
        out.channel + 1
    )
}

/// How many bytes a message has, by its status.
pub(crate) fn len_of(status: u8) -> usize {
    match status & 0xf0 {
        0xc0 | 0xd0 => 2,
        _ => 3,
    }
}

/// The host clock, nanoseconds: CoreAudio's and CoreMIDI's (`mach_absolute_time`).
#[cfg(target_os = "macos")]
fn host_ns() -> Option<u64> {
    // The same clock as `mach_absolute_time`, in nanoseconds.
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: a plain clock read into a timespec of ours.
    let ok = unsafe { libc::clock_gettime(libc::CLOCK_UPTIME_RAW, &mut ts) } == 0;
    ok.then(|| ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64)
}

#[cfg(not(target_os = "macos"))]
fn host_ns() -> Option<u64> {
    None
}

/// The thread that sends to the real ports, each message at its time.
pub(crate) struct OutThread {
    ports: mpsc::Sender<Vec<String>>,
}

impl OutThread {
    pub(crate) fn spawn(ring: rtrb::Consumer<OutMsg>) -> Option<Self> {
        let (ports, wanted) = mpsc::channel();
        std::thread::Builder::new().name("moody-midi-out".into()).spawn(move || run(ring, wanted)).ok()?;
        Some(Self { ports })
    }

    /// Opens these ports by name, and again those already open (one unplugged and plugged
    /// in again is another endpoint); the rest are closed.
    pub(crate) fn open(&self, names: Vec<String>) {
        let _ = self.ports.send(names);
    }
}

fn run(mut ring: rtrb::Consumer<OutMsg>, wanted: mpsc::Receiver<Vec<String>>) {
    #[cfg(target_os = "macos")]
    // SAFETY: sets this thread's own class.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
    }
    let mut open: HashMap<u64, midir::MidiOutputConnection> = HashMap::new();
    let mut pending: Vec<OutMsg> = Vec::with_capacity(RING);
    loop {
        loop {
            match wanted.try_recv() {
                Ok(names) => open = connect(&names),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }
        while let Ok(m) = ring.pop() {
            // Mostly in order already; thru may come before what waits.
            let at = pending.partition_point(|p| p.at_ns <= m.at_ns);
            pending.insert(at, m);
        }
        let now = host_ns();
        let due = match now {
            Some(now) => pending.partition_point(|p| p.at_ns <= now + 50_000),
            None => pending.len(),
        };
        for m in pending.drain(..due) {
            if let Some(out) = open.get_mut(&m.port) {
                let _ = out.send(&m.bytes[..len_of(m.bytes[0])]);
            }
        }
        let wait = match (now, pending.first()) {
            (Some(now), Some(next)) => Duration::from_nanos(next.at_ns.saturating_sub(now)).min(Duration::from_millis(1)),
            _ => Duration::from_millis(1),
        };
        std::thread::sleep(wait.max(Duration::from_micros(50)));
    }
}

/// A connection to each port named that is there now.
fn connect(names: &[String]) -> HashMap<u64, midir::MidiOutputConnection> {
    let mut open = HashMap::new();
    for name in names {
        let Ok(output) = midir::MidiOutput::new("Moody") else { continue };
        let Some(port) = output.ports().into_iter().find(|p| output.port_name(p).ok().as_deref() == Some(name)) else { continue };
        if let Ok(connection) = output.connect(&port, "Moody") {
            open.insert(port_key(name), connection);
        }
    }
    open
}
