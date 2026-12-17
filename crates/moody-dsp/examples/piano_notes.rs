//! Scratch: renders single piano notes to 32-bit float WAVs, for scoring against recordings.
//! `piano_notes <out dir> <secs> <vel> <key>...` writes `m<key>v<vel>.f32` (raw stereo); PIANO_ROOM etc. set the rows.
use moody_dsp::fx::{Fx, piano};
use moody_dsp::midi::MidiEvent;
use std::io::Write;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 512;

fn rows(fx: &mut piano::Piano) {
    let env = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f64>().ok());
    for (name, id) in [("PIANO_ROOM", piano::ROOM), ("PIANO_NOISE", piano::NOISE), ("PIANO_SYMPATHETIC", piano::SYMPATHETIC)] {
        if let Some(v) = env(name) {
            fx.set_param(id, v);
        }
    }
}

/// `piano_notes <out file> seq <file of lines "seconds key velocity length">`: a phrase, raw stereo f32.
fn seq(out: &str, file: &str) {
    let mut events: Vec<(usize, [u8; 3])> = vec![];
    let mut end = 0.0f64;
    for l in std::fs::read_to_string(file).unwrap().lines() {
        let v: Vec<f64> = l.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if v.len() < 4 {
            continue;
        }
        events.push(((v[0] * RATE) as usize, [0x90, v[1] as u8, v[2] as u8]));
        events.push((((v[0] + v[3]) * RATE) as usize, [0x80, v[1] as u8, 0]));
        end = end.max(v[0] + v[3] + 2.5);
    }
    events.sort_by_key(|e| e.0);
    let mut fx = piano::Piano::default();
    fx.prepare(RATE, BLOCK);
    rows(&mut fx);
    let n = (end * RATE) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut at = 0;
    while at < n {
        let len = BLOCK.min(n - at);
        let block: Vec<MidiEvent> =
            events.iter().filter(|e| e.0 >= at && e.0 < at + len).map(|e| MidiEvent { frame: (e.0 - at) as u32, bytes: e.1 }).collect();
        fx.notes(&block, 0);
        fx.process(&mut l[at..at + len], &mut r[at..at + len]);
        at += len;
    }
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).unwrap());
    for (a, b) in l.iter().zip(&r) {
        f.write_all(&a.to_le_bytes()).unwrap();
        f.write_all(&b.to_le_bytes()).unwrap();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = &args[1];
    if args[2] == "seq" {
        return seq(out, &args[3]);
    }
    let secs: f64 = args[2].parse().unwrap();
    std::fs::create_dir_all(out).unwrap();
    let vel: u8 = args[3].parse().unwrap();
    let env = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f64>().ok());
    for key in args[4..].iter().map(|k| k.parse::<u8>().unwrap()) {
        let mut fx = piano::Piano::default();
        fx.prepare(RATE, BLOCK);
        for (name, id) in [
            ("PIANO_ROOM", piano::ROOM),
            ("PIANO_HARDNESS", piano::HARDNESS),
            ("PIANO_PHANTOMS", piano::PHANTOMS),
            ("PIANO_VARIATION", piano::VARIATION),
            ("PIANO_NOISE", piano::NOISE),
            ("PIANO_STRETCH", piano::STRETCH),
            ("PIANO_SYMPATHETIC", piano::SYMPATHETIC),
        ] {
            if let Some(v) = env(name) {
                fx.set_param(id, v);
            }
        }
        let n = (secs * RATE) as usize;
        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
        let mut at = 0;
        while at < n {
            let len = BLOCK.min(n - at);
            let block: Vec<MidiEvent> = if at == 0 { vec![MidiEvent { frame: 0, bytes: [0x90, key, vel] }] } else { vec![] };
            fx.notes(&block, 0);
            fx.process(&mut l[at..at + len], &mut r[at..at + len]);
            at += len;
        }
        let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{out}/m{key}v{vel}.f32")).unwrap());
        for (a, b) in l.iter().zip(&r) {
            f.write_all(&a.to_le_bytes()).unwrap();
            f.write_all(&b.to_le_bytes()).unwrap();
        }
    }
}
