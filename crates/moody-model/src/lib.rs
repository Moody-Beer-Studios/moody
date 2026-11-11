//! Moody's document model: the types a project is made of, their ids, the primitive edits
//! that change them, and the text format they are stored in. No audio, no UI, no I/O.

mod id;
mod op;
mod project;

pub use id::{CompositionId, ItemId, LaneId, SourceId, TrackId};
pub use op::Op;
pub use project::{
    Colour, Composition, CompositionProps, FORMAT, Fade, FadeShape, Input, Item, ItemRef, Lane, MIN_ITEM_LEN, Parent, Project,
    Source, Tempo, Track, TrackProps, TrackSlot,
};

use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// Something referred to by id is not in the project.
    Missing { what: &'static str, id: String },
    /// The edit would leave the project in a state that makes no sense.
    Invalid(String),
    /// The text is not a project this build can read.
    Format(String),
}

impl Error {
    pub(crate) fn missing(what: &'static str, id: impl fmt::Display) -> Self {
        Error::Missing { what, id: id.to_string() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Missing { what, id } => write!(f, "there is no {what} {id}"),
            Error::Invalid(why) => f.write_str(why),
            Error::Format(why) => write!(f, "cannot read the project: {why}"),
        }
    }
}

impl std::error::Error for Error {}
