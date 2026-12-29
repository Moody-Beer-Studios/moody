//! Headphone mixes: what each musician hears on outputs of their own. A mix is the main mix
//! but for the tracks given a level of their own in it, so that a new track is in it too and
//! nothing here moves the main mix. Kept beside the tracks, not as tracks: it is never in a
//! render, has no strip and holds no items.

use crate::mix::{check_gain, check_output};
use crate::{CueId, Error, Output, TrackId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    pub id: CueId,
    /// Whose it is: "Drummer".
    pub name: String,
    /// Where the headphones are plugged in. A device without them leaves the mix silent; it
    /// never plays through the master instead.
    pub output: Output,
    #[serde(default)]
    pub gain_db: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute: bool,
    /// The tracks that are not as in the main mix. One that is gone is passed over, so that
    /// undoing its removal brings its level back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<CueLevel>,
}

/// A track in a headphone mix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CueLevel {
    pub track: TrackId,
    /// Its level in place of its fader, which then no longer moves it here. Inside a folder it
    /// is added to what the folder brings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain_db: Option<f64>,
    /// Left out of the mix; its level is kept for when it is back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

impl Cue {
    pub fn new(name: impl Into<String>, output: Output) -> Self {
        Self { id: CueId::new(), name: name.into(), output, gain_db: 0.0, mute: false, levels: Vec::new() }
    }

    pub fn level(&self, track: TrackId) -> Option<&CueLevel> {
        self.levels.iter().find(|l| l.track == track)
    }

    /// Changes how `track` is in the mix; one that is as in the main mix again is not kept.
    pub fn set_level(&mut self, track: TrackId, change: impl FnOnce(&mut CueLevel)) {
        let mut level = self.level(track).cloned().unwrap_or(CueLevel { track, gain_db: None, off: false });
        change(&mut level);
        let at = self.levels.iter().position(|l| l.track == track);
        match (at, level.gain_db.is_some() || level.off) {
            (Some(at), true) => self.levels[at] = level,
            (None, true) => self.levels.push(level),
            (Some(at), false) => _ = self.levels.remove(at),
            (None, false) => {}
        }
    }
}

/// Says why the mixes cannot be kept: one without a name, a level or outputs out of range, or
/// an id used twice.
pub(crate) fn check(cues: &[Cue]) -> Result<(), Error> {
    for (n, cue) in cues.iter().enumerate() {
        if cue.name.trim().is_empty() {
            return Err(Error::Invalid("a headphone mix needs a name".into()));
        }
        if cues[..n].iter().any(|c| c.id == cue.id) {
            return Err(Error::Invalid(format!("headphone mix {} is there twice", cue.id)));
        }
        check_output(Some(cue.output))?;
        check_gain(cue.gain_db, "headphone mix level")?;
        for (k, level) in cue.levels.iter().enumerate() {
            if cue.levels[..k].iter().any(|l| l.track == level.track) {
                return Err(Error::Invalid(format!("track {} is in \"{}\" twice", level.track, cue.name)));
            }
            check_gain(level.gain_db.unwrap_or(0.0), "level in a headphone mix")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Op, Project};

    #[test]
    fn a_level_as_in_the_main_mix_again_is_not_kept() {
        let (mut cue, track) = (Cue::new("Drummer", Output::pair(3)), TrackId::new());
        cue.set_level(track, |l| l.gain_db = Some(-3.0));
        cue.set_level(track, |l| l.off = true);
        assert_eq!(cue.levels, [CueLevel { track, gain_db: Some(-3.0), off: true }]);
        cue.set_level(track, |l| (l.gain_db, l.off) = (None, false));
        assert!(cue.levels.is_empty());
    }

    #[test]
    fn a_project_keeps_its_mixes_and_writes_nothing_without_any() {
        let mut project = Project::new();
        assert!(!serde_json::to_string(&project).unwrap().contains("cues"));
        let mut props = project.props.clone();
        props.cues.push(Cue::new("Drummer", Output::pair(3)));
        let back = Op::SetProject { props }.apply(&mut project).unwrap();
        let read: Project = serde_json::from_str(&serde_json::to_string(&project).unwrap()).unwrap();
        assert_eq!(read.props.cues, project.props.cues);
        back.apply(&mut project).unwrap();
        assert!(project.props.cues.is_empty());
    }

    #[test]
    fn a_mix_without_a_name_or_with_a_track_twice_is_refused() {
        let level = CueLevel { track: TrackId::new(), gain_db: Some(0.0), off: false };
        let twice = Cue { levels: vec![level.clone(), level], ..Cue::new("Drummer", Output::pair(3)) };
        assert!(check(&[twice]).is_err());
        assert!(check(&[Cue::new(" ", Output::pair(3))]).is_err());
        let one = Cue::new("Singer", Output::pair(3));
        assert!(check(&[one.clone(), one.clone()]).is_err() && check(&[one]).is_ok());
    }
}
