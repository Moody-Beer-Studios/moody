//! Plays the piece of `site/last-orders` through the Piano: MIDI messages, one `seconds status a b` a
//! line (written by `tools/last-orders.py`), into raw 32-bit stereo at 48 kHz. `tools/last-orders.sh`
//! runs it. The page plays this recording because the whole piece live asks for about a core.

use moody_dsp::fx::{Fx, piano::Piano};
use moody_dsp::midi::MidiEvent;
use std::io::Write;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 256;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [events, out, secs] = &args[..] else { return Err("last_orders EVENTS OUT SECONDS".into()) };
    let mut events = std::fs::read_to_string(events)?
        .lines()
        .map(|line| {
            let n = line.split_whitespace().map(str::parse).collect::<Result<Vec<f64>, _>>()?;
            let [at, status, a, b] = n[..] else { return Err(format!("not a message: {line}").into()) };
            Ok(((at * RATE) as usize, [status as u8, a as u8, b as u8]))
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    events.sort_by_key(|e| e.0);
    let mut events = events.into_iter().peekable();

    let mut piano = Piano::default();
    piano.prepare(RATE, BLOCK);
    let mut out = std::io::BufWriter::new(std::fs::File::create(out)?);
    let (mut left, mut right) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
    let frames = (secs.parse::<f64>()? * RATE) as usize;
    for at in (0..frames).step_by(BLOCK) {
        let mut now = Vec::new();
        while let Some((frame, bytes)) = events.next_if(|e| e.0 < at + BLOCK) {
            now.push(MidiEvent { frame: (frame - at) as u32, bytes });
        }
        piano.notes(&now, 0);
        piano.process(&mut left, &mut right);
        for (l, r) in left.iter().zip(&right) {
            out.write_all(&l.to_le_bytes())?;
            out.write_all(&r.to_le_bytes())?;
        }
    }
    Ok(())
}
