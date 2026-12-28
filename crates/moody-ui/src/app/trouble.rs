//! What went wrong while recording, said once the take has landed: where it clipped, where the
//! input or the playback dropped out, and what the take was placed with.

use super::Recording;
use crate::App;
use moody_core::Pass;

/// How often something happened, and where first: `did` with "at bar 12" or "3 times, first at
/// bar 12". Nothing where it never did.
fn said(did: &str, bars: &[u32]) -> Option<String> {
    let first = bars.iter().min()?;
    Some(match bars.len() {
        1 => format!("{did} at bar {first}"),
        n => format!("{did} {n} times, first at bar {first}"),
    })
}

/// Where these stretches of a file at `rate` begin to be heard: the pre-roll and the post-roll
/// are not, and one that goes on into another pass of a loop is heard in both.
fn heard(stretches: impl IntoIterator<Item = (u64, u64)>, rate: u32, passes: &[Pass]) -> Vec<f64> {
    let secs = |frame: u64| frame as f64 / rate.max(1) as f64;
    let within = |(from, to): (u64, u64)| {
        let place = move |p: &Pass| {
            let (from, to) = ((p.file_start + secs(from)).max(p.from), (p.file_start + secs(to)).min(p.until));
            (from < to).then_some(from)
        };
        passes.iter().filter_map(place)
    };
    stretches.into_iter().flat_map(within).collect()
}

/// The round trip a take was moved back by, and how it is known.
pub(super) fn round_trip(secs: f64, measured: bool) -> String {
    match measured {
        true => format!("round trip {:.1} ms, measured", secs * 1e3),
        // Nothing was heard of the transport's place, or the devices say nothing.
        false if secs <= 0.0 => "round trip not known: the take may lie late".into(),
        false => format!("round trip {:.1} ms, as the devices report", secs * 1e3),
    }
}

impl Recording {
    /// Keeps where the playback dropped out: `count` is how often it has since the device was
    /// opened, `pos` where the transport is now.
    pub(super) fn hear_dropouts(&mut self, count: u32, pos: f64) {
        // A device opened again counts from 0.
        let new = count.saturating_sub(self.dropouts);
        self.dropouts = count;
        if self.tail.is_none() {
            self.gaps.extend(std::iter::repeat_n(pos, new as usize));
        }
    }
}

impl App {
    fn bars(&self, secs: &[f64]) -> Vec<u32> {
        let tempo = &self.session.project().props.tempo;
        secs.iter().map(|at| tempo.bar_at_secs(at.max(0.0)).floor() as u32 + 1).collect()
    }

    /// What is said of one take: `name` where more than one track recorded.
    pub(super) fn take_trouble(&self, take: &moody_engine::Take, passes: &[Pass], name: Option<&str>) -> Vec<String> {
        let clipped = name.map_or("clipped".into(), |name| format!("{name} clipped"));
        let clips = heard(take.clips.iter().copied(), take.rate, passes);
        let dropouts = heard(take.dropouts.iter().map(|at| (*at, at + 1)), take.rate, passes);
        // One input feeds every take, so its dropouts have no track's name and are said once.
        [said(&clipped, &self.bars(&clips)), said("the input dropped out", &self.bars(&dropouts))].into_iter().flatten().collect()
    }

    pub(super) fn playback_trouble(&self, recording: &Recording, until: f64) -> Option<String> {
        let from = if recording.wrapped { f64::NEG_INFINITY } else { recording.punch.from };
        let gaps: Vec<f64> = recording.gaps.iter().copied().filter(|at| (from..=until.max(from)).contains(at)).collect();
        said("playback dropped out", &self.bars(&gaps))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trouble_says_how_often_and_where_first() {
        assert_eq!(said("clipped", &[]), None);
        assert_eq!(said("clipped", &[12]).unwrap(), "clipped at bar 12");
        assert_eq!(said("clipped", &[12, 12, 14]).unwrap(), "clipped 3 times, first at bar 12");
    }

    #[test]
    fn what_happened_in_the_pre_roll_is_not_said_and_a_loop_s_pass_places_its_own() {
        let pass = |file_start, from, until| Pass { file_start, from, until, complete: true };
        let one = [pass(8.0, 10.0, 12.0)];
        assert_eq!(heard([(1000, 1001), (3000, 3001), (5000, 5001)], 1000, &one), [11.0]);
        assert_eq!(heard([(1000, 2500)], 1000, &one), [10.0], "it goes on into the take");
        // Round a loop of 10 to 12: the second pass begins at frame 4000.
        let two = [pass(8.0, 10.0, 12.0), pass(6.0, 10.0, 12.0)];
        assert_eq!(heard([(3000, 3001), (5000, 5001)], 1000, &two), [11.0, 11.0]);
    }

    #[test]
    fn a_round_trip_says_whether_it_was_measured() {
        assert_eq!(round_trip(0.0123, true), "round trip 12.3 ms, measured");
        assert_eq!(round_trip(0.0123, false), "round trip 12.3 ms, as the devices report");
        assert!(round_trip(0.0, false).contains("not known"));
    }
}
