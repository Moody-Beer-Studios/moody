//! Sections (M-3): the named stretches of a song, and plain markers.

use crate::{Colour, Error, SectionId};
use serde::{Deserialize, Serialize};

/// Positions closer than this are the same place.
const NEAR: f64 = 1e-9;

/// A named stretch of the timeline from `start`, `len` seconds long. A `len` of 0 is a
/// marker. Sections sit on beats: tempo edits move them with the musical items.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub id: SectionId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    pub start: f64,
    pub len: f64,
}

impl Section {
    pub fn new(name: impl Into<String>, start: f64, len: f64) -> Self {
        Self { id: SectionId::new(), name: name.into(), colour: None, start, len }
    }

    pub fn end(&self) -> f64 {
        self.start + self.len
    }

    pub fn is_marker(&self) -> bool {
        self.len == 0.0
    }
}

/// Puts the sections in order, and says why they cannot be kept: a time that is negative
/// or not a number, or two regions that overlap. Markers may sit anywhere.
pub(crate) fn tidy(sections: &mut [Section]) -> Result<(), Error> {
    for s in sections.iter() {
        if ![s.start, s.len].iter().all(|n| n.is_finite() && *n >= 0.0) {
            return Err(Error::Invalid(format!("section {} has a time that is negative or not a number", s.id)));
        }
    }
    sections.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
    let mut regions = sections.iter().filter(|s| !s.is_marker());
    let mut last = regions.next();
    for next in regions {
        if let Some(last) = last
            && next.start < last.end() - NEAR
        {
            return Err(Error::Invalid(format!("the sections \"{}\" and \"{}\" overlap", last.name, next.name)));
        }
        last = Some(next);
    }
    Ok(())
}
