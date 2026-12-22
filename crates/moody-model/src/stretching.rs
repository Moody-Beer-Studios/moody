//! The versions of the stretching (design page `#soundversions`): an item keeps the version it
//! was first stretched, transposed or pitch-edited with, so that it sounds the same after an
//! update, until another is chosen in its menu.
//!
//! A change of the stretching that can be heard is a new version: the old code stays, chosen
//! by the item's `stretch_version` in `moody-engine`'s `warp.rs` (and `tune.rs` for the notes),
//! a line is added here, and with the first of them `FORMAT` is raised, so that an older Moody
//! refuses a song it would play with the wrong version. What `StretchMode::Auto` finds
//! (`moody_dsp::suits`) is part of a version too.

/// One version of the stretching.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StretchVersion {
    /// From 1, which is how it sounded in 0.1.0-alpha.3.
    pub number: u32,
    /// The Moody it came with.
    pub moody: &'static str,
}

const VERSIONS: &[StretchVersion] = &[StretchVersion { number: 1, moody: "0.1.0-alpha.3" }];

/// Every version of the stretching, the newest first.
pub fn versions() -> &'static [StretchVersion] {
    #[cfg(feature = "testing")]
    if testing::TWO.get() {
        return testing::VERSIONS;
    }
    VERSIONS
}

/// The version an item is stretched with from now on.
pub fn newest() -> u32 {
    versions()[0].number
}

/// A second version, for the tests while there is no real one: on for the thread that asks.
#[cfg(feature = "testing")]
pub mod testing {
    use super::StretchVersion;
    use std::cell::Cell;

    thread_local!(pub(super) static TWO: Cell<bool> = const { Cell::new(false) });

    pub(super) const VERSIONS: &[StretchVersion] =
        &[StretchVersion { number: 2, moody: "0.2.0" }, StretchVersion { number: 1, moody: "0.1.0-alpha.3" }];

    /// Whether the stretching has a second version, on this thread from now on.
    pub fn two_versions(on: bool) {
        TWO.set(on);
    }
}
