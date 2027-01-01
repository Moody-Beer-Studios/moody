//! Items on their way from one song to another (`#projects`): what is copied in one window
//! and pasted in the next, which may be another process, so it goes through a file. It says
//! beats beside seconds, and where the recordings are, so that pasting needs nothing of the
//! song it came from but those files.
//!
//! Pasting brings the recordings into the project's own `audio/` (a hard link where the disk
//! has them, as importing tracks does): the song keeps playing when the other is moved.

use crate::{Error, Session, Store, Txn};
use moody_model::{
    Clip, Content, Control, Flaws, Item, ItemId, MIN_ITEM_LEN, Midi, MidiIn, Note, Op, Project, Source, SourceId, TempoMap,
    Timebase, Track, TrackId, TrackSlot,
};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// What was copied last, for every window to paste: the clipboard is a file they share.
#[derive(Clone, Debug, PartialEq)]
pub enum Clipboard {
    Items(ItemClip),
    /// Notes of the Editor, counted from the first.
    Notes(Vec<Note>),
    Controls(Vec<Control>),
}

impl Clipboard {
    pub fn write(&self, path: &Path) -> io::Result<()> {
        match self {
            Clipboard::Items(items) => items.write(path),
            Clipboard::Notes(notes) => put(path, &json!({ "midi": Midi::new(Clip::new(notes.clone(), Vec::new())) })),
            Clipboard::Controls(controls) => put(path, &json!({ "midi": Midi::new(Clip::new(Vec::new(), controls.clone())) })),
        }
    }

    /// The clip at `path`; none when there is none, or none this Moody can read.
    pub fn read(path: &Path) -> Option<Clipboard> {
        let whole: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
        let Some(midi) = whole.get("midi") else { return ItemClip::parse(&whole).map(Clipboard::Items) };
        let midi: Midi = serde_json::from_value(midi.clone()).ok()?;
        let Clip { notes, controls } = midi.clip.as_ref().clone();
        Some(if notes.is_empty() { Clipboard::Controls(controls) } else { Clipboard::Notes(notes) })
    }
}

/// Writes `value` at `path` in one step, so that another window never reads half of one.
fn put(path: &Path, value: &Value) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let beside = path.with_extension(format!("{}.tmp", moody_model::system::process_id()));
    fs::write(&beside, value.to_string())?;
    fs::rename(&beside, path)
}

/// Copied items, the first of them at beat and second 0.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemClip {
    /// The tracks they were on, from the top, those between them left out.
    pub tracks: Vec<ClipTrack>,
    /// What they play, each with the whole path of its file.
    pub sources: Vec<(Source, PathBuf)>,
    /// What is marked as gone wrong in those.
    pub flaws: Flaws,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipTrack {
    /// In the song it came from.
    pub id: TrackId,
    pub name: String,
    pub items: Vec<ClipItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipItem {
    /// As it was, but starting this many seconds after the first.
    pub item: Item,
    /// Its start and end in beats after the first item's start, and for notes the beat they
    /// are counted from.
    pub start: f64,
    pub end: f64,
    pub origin: f64,
}

impl ItemClip {
    /// The items of `chosen` in `project`, whose folder is `store`'s; none when nothing in it
    /// can be copied. A click stays: it is the song's own, made of its bars.
    pub fn of(project: &Project, store: Option<&Store>, chosen: &BTreeSet<ItemId>) -> Option<ItemClip> {
        let tempo = &project.props.tempo;
        let taken = |i: &&Item| chosen.contains(&i.id) && !matches!(i.content, Content::Click(_));
        let from = project.all_tracks().iter().flat_map(|t| t.items()).filter(taken).map(|i| i.start).reduce(f64::min)?;
        let zero = tempo.beat_at(from);
        let mut used = BTreeSet::new();
        let mut tracks = Vec::new();
        for track in project.all_tracks() {
            let items: Vec<ClipItem> = track
                .items()
                .filter(taken)
                .map(|i| {
                    used.extend(i.source());
                    let beat = |secs: f64| tempo.beat_at(secs) - zero;
                    let origin = i.midi().map_or(0.0, |m| m.origin_beat(i.start, tempo) - zero);
                    // A part that follows a track, and a copy linked to another, leave what they
                    // go by behind: they come across as what they hold now.
                    let item = Item { start: i.start - from, link: None, follow: None, ..i.clone() };
                    ClipItem { item, start: beat(i.start), end: beat(i.end()), origin }
                })
                .collect();
            if !items.is_empty() {
                tracks.push(ClipTrack { id: track.id, name: track.props.name.clone(), items });
            }
        }
        let file = |s: &Source| store.map_or_else(|| PathBuf::from(&s.path), |store| store.resolve(&s.path));
        let sources = project.sources.iter().filter(|s| used.contains(&s.id)).map(|s| (s.clone(), file(s))).collect();
        let flaws = project.flaws.iter().filter(|(id, _)| used.contains(id)).map(|(id, f)| (*id, f.clone())).collect();
        Some(ItemClip { tracks, sources, flaws })
    }

    /// Writes it at `path` in one step, so that another window never reads half of one.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        put(path, &self.value())
    }

    fn value(&self) -> Value {
        let items = |t: &ClipTrack| -> Vec<Value> {
            let one = |i: &ClipItem| json!({ "item": i.item, "start": i.start, "end": i.end, "origin": i.origin });
            t.items.iter().map(one).collect()
        };
        let tracks: Vec<Value> =
            self.tracks.iter().map(|t| json!({ "track": t.id, "name": t.name, "items": items(t) })).collect();
        let sources: Vec<Value> = self.sources.iter().map(|(s, file)| json!({ "source": s, "file": file })).collect();
        json!({ "tracks": tracks, "sources": sources, "flaws": self.flaws })
    }

    /// The clip at `path`; none when there is none, or none this Moody can read.
    pub fn read(path: &Path) -> Option<ItemClip> {
        Self::parse(&serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?)
    }

    fn parse(whole: &Value) -> Option<ItemClip> {
        let track = |t: &Value| {
            let one = |i: &Value| {
                let beat = |key: &str| i.get(key)?.as_f64();
                let item = serde_json::from_value(i.get("item")?.clone()).ok()?;
                Some(ClipItem { item, start: beat("start")?, end: beat("end")?, origin: beat("origin")? })
            };
            let items: Option<Vec<ClipItem>> = t.get("items")?.as_array()?.iter().map(one).collect();
            let id = serde_json::from_value(t.get("track")?.clone()).ok()?;
            Some(ClipTrack { id, name: t.get("name")?.as_str()?.to_string(), items: items? })
        };
        let source =
            |s: &Value| Some((serde_json::from_value(s.get("source")?.clone()).ok()?, PathBuf::from(s.get("file")?.as_str()?)));
        let tracks: Option<Vec<ClipTrack>> = whole.get("tracks")?.as_array()?.iter().map(track).collect();
        let sources: Option<Vec<_>> = whole.get("sources")?.as_array()?.iter().map(source).collect();
        // None of a Moody from before the marks.
        let flaws = whole.get("flaws").and_then(|f| serde_json::from_value(f.clone()).ok()).unwrap_or_default();
        Some(ItemClip { tracks: tracks?, sources: sources?, flaws })
    }

    /// Whether it holds recordings, which need a project folder to go to.
    pub fn has_audio(&self) -> bool {
        !self.sources.is_empty()
    }

    /// `i` in a song with `tempo`, the first item starting at `at`. What is musical starts on
    /// the beat it had, notes keep all their beats, and a recording keeps its speed.
    fn placed(i: &ClipItem, at: f64, tempo: &TempoMap) -> Item {
        let zero = tempo.beat_at(at);
        let secs = |beat: f64| tempo.secs_at(zero + beat);
        let mut item = Item { id: ItemId::new(), ..i.item.clone() };
        let was = item.len;
        item.start = match item.is_midi() || item.timebase == Timebase::Musical {
            true => secs(i.start).max(0.0),
            false => at + item.start,
        };
        if let Content::Midi(midi) = &mut item.content {
            midi.offset = item.start - secs(i.origin);
            item.len = (secs(i.end) - item.start).max(MIN_ITEM_LEN);
            // What is said in seconds of the item goes with its length.
            let by = item.len / was;
            item.fade_in.len *= by;
            item.fade_out.len *= by;
            item.anchor = item.anchor.map(|a| a * by);
        }
        item
    }

    /// Pastes it into `session`, whose folder is `store`'s, the first item at `at`, on the
    /// tracks shown from the highest selected one down (`rows`; with none selected on those
    /// they came from, or in another song on new ones), and selects what it pasted:
    /// one undo step. A recording that cannot be brought along refuses the whole paste, and
    /// nothing is left of it.
    pub fn paste(&self, session: &mut Session, store: Option<&Store>, at: f64) -> Result<Vec<ItemId>, Error> {
        let mut made = Vec::new();
        let done = self.bring(session.project(), store, &mut made).and_then(|brought| {
            let title = if self.tracks.iter().map(|t| t.items.len()).sum::<usize>() == 1 { "Paste item" } else { "Paste items" };
            session.edit(title, |t| self.put(t, &brought, at))
        });
        if done.is_err() {
            for file in made {
                let _ = fs::remove_file(file);
            }
        }
        done
    }

    /// The source each of its own is in `project`: one that is there already by its sound, or
    /// a new one whose file is now in the folder, named in `made`.
    fn bring(&self, project: &Project, store: Option<&Store>, made: &mut Vec<PathBuf>) -> Result<Vec<(SourceId, Source)>, Error> {
        let refused = |why: String| Error::Refused(why);
        let mut out = Vec::new();
        for (source, file) in &self.sources {
            let store = store.ok_or_else(|| refused("a song needs a folder before a recording is pasted in it".into()))?;
            // Not one whose file is lost: what is pasted would be silent.
            let same = |s: &&Source| !s.hash.is_empty() && s.hash == source.hash && store.resolve(&s.path).is_file();
            if let Some(here) = project.sources.iter().find(same) {
                out.push((source.id, here.clone()));
                continue;
            }
            if !file.is_file() {
                return Err(refused(format!("{} is not there any more: copy the items again", file.display())));
            }
            let to = crate::store::bring(&store.audio_dir(), file)
                .map_err(|e| refused(format!("cannot copy {}: {e}", file.display())))?;
            made.push(to.clone());
            let id = if project.source(source.id).is_some() { SourceId::new() } else { source.id };
            out.push((source.id, Source { id, path: store.source_path(&to), ..source.clone() }));
        }
        Ok(out)
    }

    fn put(&self, t: &mut Txn, brought: &[(SourceId, Source)], at: f64) -> Result<Vec<ItemId>, Error> {
        for (was, source) in brought {
            if t.project().source(source.id).is_none() {
                t.apply(Op::AddSource(source.clone()))?;
                if let Some(flaws) = self.flaws.get(was) {
                    t.apply(Op::SetFlaws { source: source.id, flaws: flaws.clone() })?;
                }
            }
        }
        let ids: HashMap<SourceId, SourceId> = brought.iter().map(|(was, s)| (*was, s.id)).collect();
        let tempo = t.project().props.tempo.clone();
        let mut below = rows(t).into_iter();
        // With no track selected, in the song they came from: where they were.
        let own = |t: &Txn, id| t.view.selection.tracks.is_empty() && t.project().track(id).is_some();
        let mut last = None;
        let mut pasted = Vec::new();
        for from in &self.tracks {
            let track = match below.next().or_else(|| own(t, from.id).then_some(from.id)) {
                Some(track) => track,
                None => new_track(t, from, last)?,
            };
            last = Some(track);
            // What plays first: the muted pieces find their lanes under it.
            let mut items: Vec<Item> = from.items.iter().map(|i| Self::placed(i, at, &tempo)).collect();
            items.sort_by_key(|i| i.mute);
            for mut item in items {
                if let Content::Audio { source, .. } = &mut item.content {
                    *source = *ids.get(source).ok_or_else(|| Error::Refused("the copied items miss a recording".into()))?;
                }
                let lane = match item.mute {
                    true => crate::takes::free_lane(t, track, item.start, item.end())?,
                    false => t.project().track(track).expect("the track is in the project").lanes[0].id,
                };
                pasted.push(item.id);
                t.apply(Op::InsertItem { lane, item })?;
            }
        }
        let max = t.view.crossfade_max;
        crate::crossfade::settle_move(t, &pasted.iter().map(|id| (*id, None)).collect::<Vec<_>>(), max)?;
        t.view.selection.items = pasted.iter().copied().collect();
        Ok(pasted)
    }
}

/// The tracks a paste goes to, from the top: the highest selected one, then those shown below
/// it that take a recording or notes as they are. With none selected there are none.
fn rows(t: &Txn) -> Vec<TrackId> {
    fn shown<'a>(tracks: &'a [Track], view: &crate::View, out: &mut Vec<&'a Track>) {
        for track in tracks.iter().filter(|t| !view.hidden.contains(&t.id)) {
            out.push(track);
            if !view.folded.contains(&track.id) {
                shown(&track.children, view, out);
            }
        }
    }
    let mut all = Vec::new();
    shown(&t.project().tracks, t.view, &mut all);
    let chosen = |track: &&Track| t.view.selection.tracks.contains(&track.id);
    let below = all.into_iter().skip_while(|track| !chosen(track)).enumerate();
    // The selected one is the user's word: a frozen one then says why it cannot.
    let takes = |track: &Track| {
        track.children.is_empty()
            && !track.is_click()
            && track.props.freeze.is_none()
            && t.project().frozen_above(track.id).is_none()
    };
    below.filter(|(n, track)| *n == 0 || takes(track)).map(|(_, track)| track.id).collect()
}

/// A track for what was on `from`, below `last` or where a new track goes.
fn new_track(t: &mut Txn, from: &ClipTrack, last: Option<TrackId>) -> Result<TrackId, Error> {
    let mut track = Track::new(from.name.clone());
    if from.items.iter().any(|i| i.item.is_midi()) {
        track.props.midi_in = Some(MidiIn::default());
    }
    let id = track.id;
    let slot = match last.and_then(|last| t.project().slot_of(last)) {
        Some(slot) => TrackSlot { index: slot.index + 1, ..slot },
        None => crate::actions::new_track_slot(t),
    };
    t.apply(Op::InsertTrack { slot, track })?;
    Ok(id)
}
