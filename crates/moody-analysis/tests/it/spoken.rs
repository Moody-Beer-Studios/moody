//! Voice commands heard in sound: the clips in `tests/files/voice` are spoken by a computer in
//! voices the network was not taught with (Piper's VCTK voices, CC BY 4.0). How often real
//! people are heard is measured by `tools/voice/`, not here.

use moody_analysis::voice::{Command, Heard, Listener};

const RATE: u32 = 16_000;

fn clip(name: &str) -> Vec<f32> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files/voice").join(format!("{name}.wav"));
    let bytes = std::fs::read(path).expect("the clip is there");
    bytes[44..].as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b) as f32 / 32_768.0).collect()
}

/// The clips a second and a half apart, after a second of a quiet room.
fn said(names: &[&str]) -> Vec<f32> {
    let mut sound = vec![0.0; RATE as usize];
    for name in names {
        sound.extend(clip(name));
        sound.extend(vec![0.0; RATE as usize * 3 / 2]);
    }
    // A room is never quite silent.
    let mut noise = 1u32;
    for x in &mut sound {
        noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *x += (noise >> 16) as f32 / 32_768.0 * 0.002 - 0.002;
    }
    sound
}

fn heard(sound: &[f32], rate: f64, buffer: usize) -> Vec<Heard> {
    let mut listener = Listener::new(rate);
    sound.chunks(buffer).flat_map(|b| listener.hear(b)).collect()
}

#[test]
fn every_command_is_heard_as_it_is_said() {
    let all = [
        ("stop", Command::Stop),
        ("pause", Command::Pause),
        ("play", Command::Play),
        ("record", Command::Record),
        ("again", Command::Again),
        ("another-take", Command::AnotherTake),
        ("take-it-back", Command::TakeItBack),
        ("next-track", Command::NextTrack),
        ("go-back", Command::GoBack),
        ("no-range", Command::NoRange),
        ("from-nine-to-seventeen", Command::Range(9, 17)),
        ("listen", Command::Listen),
        ("next-one", Command::NextOne),
        ("keep-it", Command::KeepIt),
        ("drop-it", Command::DropIt),
    ];
    for (name, command) in all {
        let heard = heard(&said(&[name]), RATE as f64, 320);
        assert_eq!(heard.iter().map(|h| h.command).collect::<Vec<_>>(), [command], "{name}: {heard:?}");
        assert!(heard[0].sure && !heard[0].named, "{name}: {heard:?}");
    }
}

#[test]
fn a_command_says_how_long_ago_it_began() {
    let sound = said(&["another-take"]);
    let mut listener = Listener::new(RATE as f64);
    let mut given = 0;
    for buffer in sound.chunks(320) {
        given += buffer.len();
        if let Some(heard) = listener.hear(buffer).first() {
            let began = given as f64 / RATE as f64 - heard.ago;
            // The clip has 50 ms of quiet before the voice, a second in.
            assert!((0.7..1.15).contains(&began), "the word began at 1.05 s, and it says {began:.2}");
            return;
        }
    }
    panic!("nothing was heard");
}

#[test]
fn a_command_inside_a_sentence_is_not_one() {
    assert_eq!(heard(&said(&["we-could-stop-here-for-today"]), RATE as f64, 320), []);
}

#[test]
fn moody_before_a_command_is_told() {
    let heard = heard(&said(&["moody-stop"]), RATE as f64, 320);
    assert_eq!(heard.iter().map(|h| (h.command, h.named)).collect::<Vec<_>>(), [(Command::Stop, true)]);
}

#[test]
fn a_microphone_at_another_rate_and_with_other_buffers_hears_the_same() {
    let sound = said(&["another-take", "next-track"]);
    // Between the samples in a straight line: enough for speech.
    let up: Vec<f32> =
        (0..(sound.len() - 1) * 3).map(|i| sound[i / 3] + (sound[i / 3 + 1] - sound[i / 3]) * (i % 3) as f32 / 3.0).collect();
    for buffer in [64, 1024, 9000] {
        let heard: Vec<Command> = heard(&up, 48_000.0, buffer).iter().map(|h| h.command).collect();
        assert_eq!(heard, [Command::AnotherTake, Command::NextTrack], "in buffers of {buffer}");
    }
}
