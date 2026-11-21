//! Arrangements (O-3): named, ordered lists of the project's sections, a section as often
//! as wanted. The timeline as it lies is always there and is no arrangement; these are
//! other orders to play, render or apply it in (DESIGN §15).

use crate::{ArrangementId, Error, Section, SectionId};
use serde::{Deserialize, Serialize};

/// Entries that follow each other on the timeline this closely play through with no jump.
const NEAR: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arrangement {
    pub id: ArrangementId,
    pub name: String,
    /// The sections played, in order, by id so that renaming or moving one changes
    /// nothing here. An entry whose section is gone, or has become a marker, is passed
    /// over where the arrangement is used.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<SectionId>,
}

/// A stretch of the timeline an arrangement plays in one go: one entry, or several that
/// follow each other on the timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub start: f64,
    pub end: f64,
    /// The first of its entries, counted from 0 among those that play.
    pub entry: usize,
}

impl Arrangement {
    pub fn new(name: impl Into<String>, entries: Vec<SectionId>) -> Self {
        Self { id: ArrangementId::new(), name: name.into(), entries }
    }

    /// The entries that play: those whose section is a region of `sections`.
    pub fn played<'a>(&self, sections: &'a [Section]) -> Vec<&'a Section> {
        let region = |id: &SectionId| sections.iter().find(|s| s.id == *id && !s.is_marker());
        self.entries.iter().filter_map(region).collect()
    }

    /// What it plays, as stretches of the timeline in order: at the end of one the
    /// playhead jumps to the start of the next. Two entries that follow each other on the
    /// timeline are one stretch.
    pub fn legs(&self, sections: &[Section]) -> Vec<Leg> {
        let mut legs: Vec<Leg> = Vec::new();
        for (entry, s) in self.played(sections).into_iter().enumerate() {
            match legs.last_mut() {
                Some(last) if (last.end - s.start).abs() <= NEAR => last.end = s.end(),
                _ => legs.push(Leg { start: s.start, end: s.end(), entry }),
            }
        }
        legs
    }

    /// How long it plays, seconds.
    pub fn secs(&self, sections: &[Section]) -> f64 {
        self.played(sections).iter().map(|s| s.len).sum()
    }
}

/// Says why the arrangements cannot be kept: a name that is empty or used twice, an id
/// used twice. Entries are not checked: a section may go and come back within one edit,
/// and whoever edits takes the entries of those that are gone out after it.
pub(crate) fn check(arrangements: &[Arrangement]) -> Result<(), Error> {
    for (n, a) in arrangements.iter().enumerate() {
        if a.name.trim().is_empty() {
            return Err(Error::Invalid("an arrangement needs a name".into()));
        }
        let earlier = &arrangements[..n];
        if earlier.iter().any(|e| e.name.eq_ignore_ascii_case(&a.name)) {
            return Err(Error::Invalid(format!("there is already an arrangement named \"{}\"", a.name)));
        }
        if earlier.iter().any(|e| e.id == a.id) {
            return Err(Error::Invalid(format!("arrangement {} is there twice", a.id)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Vec<Section> {
        vec![
            Section::new("Intro", 0.0, 4.0),
            Section::new("Verse", 4.0, 8.0),
            Section::new("Chorus", 12.0, 8.0),
            Section::new("Mark", 5.0, 0.0),
        ]
    }

    #[test]
    fn entries_that_follow_each_other_on_the_timeline_are_one_leg() {
        let s = song();
        let a = Arrangement::new("Live", vec![s[0].id, s[1].id, s[2].id, s[2].id, s[1].id, s[2].id]);
        let legs: Vec<(f64, f64, usize)> = a.legs(&s).iter().map(|l| (l.start, l.end, l.entry)).collect();
        assert_eq!(legs, [(0.0, 20.0, 0), (12.0, 20.0, 3), (4.0, 20.0, 4)]);
        assert_eq!(a.secs(&s), 4.0 + 8.0 + 8.0 + 8.0 + 8.0 + 8.0);
    }

    #[test]
    fn an_entry_of_a_marker_or_of_a_section_that_is_gone_is_passed_over() {
        let s = song();
        let a = Arrangement::new("Live", vec![s[2].id, s[3].id, SectionId::new(), s[0].id]);
        let names: Vec<&str> = a.played(&s).iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Chorus", "Intro"]);
        assert_eq!(a.legs(&s).len(), 2);
    }

    #[test]
    fn names_and_ids_are_used_once() {
        let a = Arrangement::new("Live", vec![]);
        assert!(check(&[a.clone(), Arrangement::new("live", vec![])]).is_err());
        assert!(check(&[a.clone(), a.clone()]).is_err());
        assert!(check(&[a.clone(), Arrangement::new(" ", vec![])]).is_err());
        assert!(check(&[a, Arrangement::new("Short", vec![])]).is_ok());
    }
}
