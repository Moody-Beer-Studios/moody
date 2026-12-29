//! The files fx play from: a convolution's or a cab's response, an amp's capture, a
//! Sampler's sound, a Drum machine's pads and slices, and those of the nodes on a pedal
//! board. Each is a path in the slot, written as a source's is: relative to the project's
//! folder with forward slashes when it is inside it, whole otherwise.

use crate::{Board, FxId, FxSlot, Op, Pad, PadSound, Project, SourceId, TrackId};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;

/// One use of a file by an fx.
#[derive(Clone, Debug, PartialEq)]
pub struct FxFile<'a> {
    /// As the slot has it.
    pub path: &'a str,
    /// The track whose chain it is in; none on the master.
    pub track: Option<TrackId>,
    pub fx: FxId,
    /// The node on a pedal board, or the pad of a Drum machine, from 0.
    pub node: Option<u32>,
    pub pad: Option<usize>,
    /// Up to which frame of the file it plays, for a slice: a shorter file is not the same.
    pub until: u64,
}

impl PadSound {
    /// The file it plays, if it plays one.
    pub fn file(&self) -> Option<&str> {
        match self {
            PadSound::Voice(_) => None,
            PadSound::File(file) | PadSound::Slice { file, .. } => Some(file),
        }
    }

    fn file_mut(&mut self) -> Option<&mut String> {
        match self {
            PadSound::Voice(_) => None,
            PadSound::File(file) | PadSound::Slice { file, .. } => Some(file),
        }
    }
}

/// The files of one setting of an fx, its nodes' and pads' too; `one` makes the use of a path.
fn files<'a>(
    file: &'a Option<String>,
    board: &'a Option<Box<Board>>,
    pads: &'a [Pad],
    one: impl Fn(&'a str) -> FxFile<'a>,
) -> Vec<FxFile<'a>> {
    let own = file.iter().map(|f| one(f.as_str()));
    let nodes = board.iter().flat_map(|b| &b.nodes);
    let nodes = nodes.filter_map(|n| Some(FxFile { node: Some(n.id), ..one(n.file.as_deref()?) }));
    let pads = pads.iter().enumerate().filter_map(|(n, p)| {
        let sound = p.sound.as_ref()?;
        let until = if let PadSound::Slice { to, .. } = sound { *to } else { 0 };
        Some(FxFile { pad: Some(n), until, ..one(sound.file()?) })
    });
    own.chain(nodes).chain(pads).collect()
}

fn each_file(
    (file, board, pads): (&mut Option<String>, &mut Option<Box<Board>>, &mut [Pad]),
    visit: &mut impl FnMut(&mut String),
) {
    file.iter_mut().for_each(&mut *visit);
    if let Some(board) = board {
        board.nodes.iter_mut().filter_map(|n| n.file.as_mut()).for_each(&mut *visit);
    }
    pads.iter_mut().filter_map(|p| p.sound.as_mut()?.file_mut()).for_each(visit);
}

impl FxSlot {
    /// Every file it plays from, its nodes' and pads' too: those of the setting heard.
    pub fn files(&self, track: Option<TrackId>) -> Vec<FxFile<'_>> {
        let one = |path| FxFile { path, track, fx: self.id, node: None, pad: None, until: 0 };
        files(&self.file, &self.board, &self.pads, one)
    }

    /// As `files`, with those of its other setting.
    pub fn all_files(&self, track: Option<TrackId>) -> Vec<FxFile<'_>> {
        let one = |path| FxFile { path, track, fx: self.id, node: None, pad: None, until: 0 };
        let other = self.other.iter().flat_map(|o| files(&o.file, &o.board, &o.pads, one));
        self.files(track).into_iter().chain(other).collect()
    }

    /// Visits every path either of its settings plays from.
    pub fn each_file_mut(&mut self, visit: &mut impl FnMut(&mut String)) {
        each_file((&mut self.file, &mut self.board, &mut self.pads), visit);
        if let Some(o) = &mut self.other {
            each_file((&mut o.file, &mut o.board, &mut o.pads), visit);
        }
    }

    /// With the paths inside the project made whole, `folder` being the project's: as what
    /// reads the files needs them.
    pub fn whole_paths(&self, folder: &Path) -> Cow<'_, FxSlot> {
        let inside = |path: &str| !Path::new(path).is_absolute();
        if folder.as_os_str().is_empty() || !self.files(None).iter().any(|f| inside(f.path)) {
            return Cow::Borrowed(self);
        }
        let mut slot = self.clone();
        slot.each_file_mut(&mut |path| {
            if inside(path) {
                *path = folder.join(&*path).to_string_lossy().into_owned();
            }
        });
        Cow::Owned(slot)
    }
}

impl Project {
    /// Every use of a file by an fx, the tracks' in the order of the document, then the
    /// master's.
    pub fn fx_files(&self) -> Vec<FxFile<'_>> {
        let tracks = self.all_tracks().into_iter().flat_map(|t| t.props.fx.iter().flat_map(|s| s.all_files(Some(t.id))));
        tracks.chain(self.props.master.fx.iter().flat_map(|s| s.all_files(None))).collect()
    }

    /// The edits that put the paths `moved` has in place of the fx's: every use of each.
    pub fn move_fx_files(&self, moved: &BTreeMap<String, String>) -> Vec<Op> {
        let change = |fx: &[FxSlot]| {
            let mut now = fx.to_vec();
            now.iter_mut().for_each(|s| {
                s.each_file_mut(&mut |path| {
                    if let Some(to) = moved.get(path) {
                        path.clone_from(to);
                    }
                })
            });
            (now != fx).then_some(now)
        };
        let mut ops = Vec::new();
        for track in self.all_tracks() {
            if let Some(fx) = change(&track.props.fx) {
                ops.push(Op::SetTrack { id: track.id, props: crate::TrackProps { fx, ..track.props.clone() } });
            }
        }
        if let Some(fx) = change(&self.props.master.fx) {
            let mut props = self.props.clone();
            props.master.fx = fx;
            ops.push(Op::SetProject { props });
        }
        ops
    }
}

impl SourceId {
    /// The id a file that is no source of the document goes by, from its path: the same
    /// every time.
    pub fn of_path(path: &str) -> SourceId {
        // FNV-1a, 128 bits.
        let hash = path.bytes().fold(0x6c62_272e_07bb_0142_62b8_2175_6295_c58du128, |h, b| {
            (h ^ b as u128).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b)
        });
        SourceId::fixed(hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FxKind, Node, Track};

    fn builtin(name: &str) -> FxKind {
        FxKind::Builtin { name: name.into(), version: 1, params: Default::default() }
    }

    #[test]
    fn every_use_of_a_file_is_found_and_moved_and_a_slice_keeps_its_ends() {
        let pad = |sound| Pad { key: 36, name: "Pad".into(), sound: Some(sound), choke: 0, out: None };
        let slice = PadSound::Slice { file: "/far/beat.wav".into(), from: 100, to: 900 };
        let drums = FxSlot {
            pads: vec![pad(PadSound::Voice("kick".into())), pad(PadSound::File("/far/beat.wav".into())), pad(slice)],
            ..FxSlot::new(builtin("drums"))
        };
        let node = Node { id: 2, kind: builtin("amp"), on: true, x: 0.0, y: 0.0, file: Some("/far/amp.nam".into()) };
        let board =
            FxSlot { board: Some(Box::new(Board { nodes: vec![node], ..Board::default() })), ..FxSlot::new(builtin("board")) };
        let hall = FxSlot { file: Some("files/hall.wav".into()), ..FxSlot::new(builtin("convolution")) };
        let mut project = Project::new();
        let mut track = Track::new("Beat");
        track.props.fx = vec![drums, board];
        project.tracks.push(track);
        project.props.master.fx.push(hall);

        let paths = |p: &Project| p.fx_files().iter().map(|f| f.path.to_string()).collect::<Vec<_>>();
        assert_eq!(paths(&project), ["/far/beat.wav", "/far/beat.wav", "/far/amp.nam", "files/hall.wav"]);
        assert_eq!(project.fx_files()[1].until, 900);

        let moved = [("/far/beat.wav", "files/beat.wav"), ("/far/amp.nam", "files/amp.nam")];
        let moved = moved.into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        for op in project.move_fx_files(&moved) {
            op.apply(&mut project).unwrap();
        }
        assert_eq!(paths(&project), ["files/beat.wav", "files/beat.wav", "files/amp.nam", "files/hall.wav"]);
        let kept = PadSound::Slice { file: "files/beat.wav".into(), from: 100, to: 900 };
        assert_eq!(project.tracks[0].props.fx[0].pads[2].sound, Some(kept));
        assert!(project.move_fx_files(&moved).is_empty(), "nothing left to move");
    }
}
