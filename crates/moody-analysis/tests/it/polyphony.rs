//! Notes played together, found by the network: a chord comes out as its notes, where they
//! start, whatever the file's rate, and silence as none.

use moody_analysis::{PlayedNote, played};
use std::f64::consts::TAU;

/// Strings let go at `(second, MIDI pitch)`, each ten harmonics that die away.
fn strings(rate: u32, secs: f64, notes: &[(f64, u8)]) -> Vec<f32> {
    let rate = rate as f64;
    (0..(secs * rate) as usize)
        .map(|i| {
            let t = i as f64 / rate;
            notes
                .iter()
                .filter(|(on, _)| t >= *on)
                .map(|(on, pitch)| {
                    let hz = 440.0 * 2f64.powf((*pitch as f64 - 69.0) / 12.0);
                    let u = t - on;
                    (1..=10).map(|h| (TAU * hz * h as f64 * u).sin() / h as f64).sum::<f64>() * 0.1 * (-1.5 * u).exp()
                })
                .sum::<f64>() as f32
        })
        .collect()
}

fn found(rate: u32, channels: &[Vec<f32>]) -> Vec<PlayedNote> {
    played(rate, channels, &mut |_| {})
}

#[test]
fn a_chord_is_found_as_its_notes_where_each_starts() {
    // An A major chord, then a D major one: long enough for the windows to be joined.
    let notes = [(0.5, 45), (0.5, 52), (0.5, 57), (0.5, 61), (2.5, 50), (2.5, 57), (2.5, 62), (2.5, 66)];
    for rate in [44_100, 48_000] {
        let x = strings(rate, 4.5, &notes);
        let heard = found(rate, &[x.clone(), x]);
        for (on, pitch) in notes {
            assert!(
                heard.iter().any(|n| n.pitch == pitch && (n.from - on).abs() < 0.05 && n.to > on + 0.3),
                "{pitch} at {on} s is not in {heard:?}"
            );
        }
        let extra = heard.iter().filter(|n| !notes.iter().any(|(on, p)| *p == n.pitch && (n.from - on).abs() < 0.05)).count();
        assert!(extra <= 1, "{extra} notes that were not played: {heard:?}");
        assert!(heard.is_sorted_by(|a, b| a.from <= b.from));
    }
}

#[test]
fn silence_and_an_empty_file_have_no_notes() {
    assert_eq!(found(48_000, &[vec![0.0; 96_000]]), []);
    assert_eq!(found(48_000, &[vec![]]), []);
}

#[test]
fn progress_goes_up_to_the_end() {
    let mut said = Vec::new();
    played(48_000, &[strings(48_000, 4.0, &[(0.0, 60)])], &mut |p| said.push(p));
    assert!(said.is_sorted() && said.last() == Some(&1.0), "{said:?}");
}
