//! The versions of the built-ins (design page `#soundversions`): a song keeps the version it
//! was made with, so that it sounds the same after an update, until another is chosen in the
//! fx's own window.
//!
//! A change that can be heard is a new version, never a change of the old one: another
//! default is one too, as a value at its default is not stored. `moody-engine`'s test
//! `versions` holds each version to how it sounded when it was released. To make one:
//!
//! 1. Keep the old code as a module of its own beside the new one, with its `PARAMS`. (The Piano
//!    is one code that takes its version instead: its versions differ in a few places of 2 600 lines.)
//! 2. Give the built-in a line in `VERSIONS`: the new version, with no `before`, and the old one
//!    with the `Builtin` it was. `BUILTINS` has the newest. A Drum machine, a board and a
//!    board's own nodes are made by `moody-engine`'s `rack.rs`, which then takes the version too.
//! 3. With the first of all: raise `moody_model::FORMAT`, so that an older Moody refuses a song
//!    it would play with the wrong version.

use super::Builtin;

/// One version of a built-in that has several.
#[derive(Clone, Copy, Debug)]
pub struct Version {
    /// From 1, which is how it sounded in 0.1.0-alpha.3.
    pub number: u32,
    /// The Moody it came with.
    pub moody: &'static str,
    /// What is different to hear, in a line.
    pub news: &'static str,
    /// An older version as it was; none for the newest, which `BUILTINS` has.
    pub before: Option<Builtin>,
}

/// The built-ins with more than one version, by name, each with all of them, the newest first.
const VERSIONS: &[(&str, &[Version])] = &[(
    "piano",
    &[
        Version { number: 3, moody: "0.1.0-alpha.7", news: "Clearer quiet notes and steadier tuning", before: None },
        Version {
            number: 2,
            moody: "0.1.0-alpha.6",
            news: "Each key's tone from a recorded grand",
            before: Some(Builtin {
                name: "piano",
                title: "Piano",
                params: super::piano::PARAMS,
                make: || Box::new(super::piano::Piano::second()),
            }),
        },
        Version {
            number: 1,
            moody: "0.1.0-alpha.3",
            news: "The first",
            before: Some(Builtin {
                name: "piano",
                title: "Piano",
                params: super::piano::PARAMS,
                make: || Box::new(super::piano::Piano::first()),
            }),
        },
    ],
)];

/// The versions of the built-in called `name`, the newest first; empty when it has only one.
pub fn versions(name: &str) -> &'static [Version] {
    #[cfg(feature = "testing")]
    if name == super::testing::TWO {
        return super::testing::VERSIONS;
    }
    VERSIONS.iter().find(|(n, _)| *n == name).map_or(&[], |(_, all)| all)
}

/// The version a new one of `name` starts at.
pub fn newest(name: &str) -> u32 {
    versions(name).first().map_or(1, |v| v.number)
}

#[cfg(test)]
mod tests {
    use super::super::{BUILTINS, builtin_or_node_at};
    use super::*;

    #[test]
    fn the_versions_of_a_built_in_go_down_to_the_first_and_only_the_newest_is_the_one_in_the_list() {
        for (name, all) in VERSIONS {
            let numbers: Vec<u32> = all.iter().map(|v| v.number).collect();
            assert!(all.len() > 1, "{name} has one version: it needs no line");
            assert_eq!(numbers, (1..=all.len() as u32).rev().collect::<Vec<_>>(), "{name}");
            assert!(all[0].before.is_none() && all[1..].iter().all(|v| v.before.is_some()), "{name}");
            for v in *all {
                assert_eq!(builtin_or_node_at(name, v.number).map(|b| b.name), Some(*name));
                assert!(v.news.len() < 48, "{name}: \"{}\" is too long for its line", v.news);
            }
        }
        assert!(BUILTINS.iter().all(|b| newest(b.name) == versions(b.name).len().max(1) as u32));
    }
}
