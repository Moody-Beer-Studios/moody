//! The sung notes of an audio item as actions (16a, "What a note carries"): their values
//! set, shifted, put back as sung and corrected, each one undo step. A note is named by a
//! time on the timeline inside it, and its edit is kept by the source second in its middle
//! (`moody_model::PitchEdits`), so it stays on the note when the item moves.
//!
//! The notes are those the frontend found (`Session::set_pitch`); until they are, the
//! actions refuse. Pitch edits are the item's alone: an edit group does not share them, as
//! it does not share its gain line (`groups::FREE`).

use crate::Error;
use crate::actions::{ActionDef, TIMELINE, edit};
use crate::args::{Args, Param};
use crate::session::{Session, Txn};
use moody_analysis::Note;
use moody_analysis::Sung;
use moody_analysis::tune::corrected;
use moody_model::{End, Item, ItemId, Key, NoteValues, Op, key_at_bar};
use std::sync::Arc;

/// The other names of the pitch actions (see `ActionDef::also`).
pub(crate) const ALSO: &[(&str, &str)] = &[
    ("pitch.set_notes", "vibrato, drift, scoop, pitch transition, note values, melodyne, variaudio"),
    ("pitch.shift_notes", "transpose a sung note, move pitch, pitch shift, melodyne, variaudio"),
    ("pitch.as_sung", "reset pitch, undo tuning, original pitch"),
    ("pitch.correct", "auto-tune, autotune, tune vocals, pitch correction, quantize pitch, in tune, melodyne, variaudio"),
];

const ITEM: Param = Param::text("item", "An audio item's id; empty is the selected audio item", Some(""));
const NOTES: Param = Param::text(
    "notes",
    "Which sung notes, each by a time on the timeline inside it, seconds, by commas; empty is every note of the item",
    Some(""),
);

pub(crate) fn actions() -> Vec<ActionDef> {
    const SET: &[Param] = &[
        ITEM,
        NOTES,
        Param::num("shift", "Semitones the whole note moves, -24 to 24, to the cent; absent keeps it", Some(f64::NAN)),
        Param::num(
            "centre",
            "How far its centre is pulled onto the semitone it is shifted to, percent; absent keeps it",
            Some(f64::NAN),
        ),
        Param::num("vibrato", "Its vibrato, percent of as sung, 0 to 200; absent keeps it", Some(f64::NAN)),
        Param::num("drift", "The slow wander of its centre, percent of as sung, 0 to 100; absent keeps it", Some(f64::NAN)),
        Param::num("in_amount", "How far its start strays, percent of as sung, 0 to 200; absent keeps it", Some(f64::NAN)),
        Param::num("in_length", "How long its start takes, ms, 0 to 300; negative is as sung; absent keeps it", Some(f64::NAN)),
        Param::num("out_amount", "How far its end strays, percent of as sung, 0 to 200; absent keeps it", Some(f64::NAN)),
        Param::num("out_length", "How long its end takes, ms, 0 to 300; negative is as sung; absent keeps it", Some(f64::NAN)),
    ];
    const SHIFT: &[Param] = &[Param::num("by", "Semitones; negative is lower, 0.05 five cents", None), ITEM, NOTES];
    const WHICH: &[Param] = &[ITEM, NOTES];
    const CORRECT: &[Param] = &[
        ITEM,
        NOTES,
        Param::num("strength", "How far onto the semitone, percent: 100, 75 or 50 as the head's buttons", Some(100.0)),
    ];
    vec![
        edit("pitch.set_notes", "Set the values of sung notes", TIMELINE, SET, always, |t, a| {
            let set = |was: f64, given: f64, scale: f64| if given.is_nan() { was } else { given * scale };
            let end = |was: End, amount: f64, length: f64| End {
                amount: set(was.amount, amount, 0.01),
                len: if length.is_nan() { was.len } else { (length >= 0.0).then_some(length * 0.001) },
            };
            change(t, a, |_, v| NoteValues {
                shift: set(v.shift, a.num("shift"), 1.0),
                centre: set(v.centre, a.num("centre"), 0.01),
                vibrato: set(v.vibrato, a.num("vibrato"), 0.01),
                drift: set(v.drift, a.num("drift"), 0.01),
                into: end(v.into, a.num("in_amount"), a.num("in_length")),
                out: end(v.out, a.num("out_amount"), a.num("out_length")),
            })
        }),
        edit("pitch.shift_notes", "Shift sung notes", TIMELINE, SHIFT, always, |t, a| {
            let by = a.num("by");
            if !by.is_finite() {
                return Err(refused("a shift is a number of semitones"));
            }
            change(t, a, |_, v| NoteValues { shift: v.shift + by, ..v })
        }),
        edit("pitch.as_sung", "Put sung notes back as sung", TIMELINE, WHICH, always, |t, a| {
            change(t, a, |_, _| NoteValues::AS_SUNG)
        }),
        edit("pitch.correct", "Correct sung notes", TIMELINE, CORRECT, always, |t, a| {
            let strength = a.num("strength");
            if !(strength > 0.0 && strength <= 100.0) {
                return Err(refused("a strength is a percentage, more than 0 and at most 100"));
            }
            let keys = t.project().props.keys.clone();
            let tempo = t.project().props.tempo.clone();
            change(t, a, |(item, note), v| {
                // The key in force where the note is heard; none without a key lane.
                let at = item.time_of_source(0.5 * (note.from + note.to)).unwrap_or(item.start);
                let key: Option<Key> = key_at_bar(&keys, tempo.bar_at_secs(at).floor().max(0.0) as u32).map(|c| c.key);
                corrected(note.centre, v, key, strength / 100.0).0
            })
        }),
    ]
}

fn always(_: &Session) -> bool {
    true
}

fn refused(why: &str) -> Error {
    Error::Refused(why.into())
}

/// Sets the values of the notes the arguments name to what `f` makes of each one's.
fn change(t: &mut Txn, a: &Args, f: impl Fn((&Item, &Note), NoteValues) -> NoteValues) -> Result<(), Error> {
    let (item, sung, notes) = target(t, a)?;
    let mut edits = item.pitch.clone();
    for note in notes.iter().map(|n| &sung.notes[*n]) {
        let v = f((&item, note), edits.values_in(note.from, note.to));
        edits = edits.with(note.from, note.to, v);
    }
    if edits == item.pitch {
        return Err(refused("the notes are like that already"));
    }
    t.apply(Op::SetItem(Item { pitch: edits, ..item }))?;
    Ok(())
}

/// The audio item the arguments name, what is sung in its source, and the notes named.
fn target(t: &Txn, a: &Args) -> Result<(Item, Arc<Sung>, Vec<usize>), Error> {
    let item = match a.text("item").trim() {
        "" => {
            let audio: Vec<Item> = t.selected_items().into_iter().map(|p| p.item).filter(|i| i.source().is_some()).collect();
            match &audio[..] {
                [one] => one.clone(),
                [] => return Err(refused("select an audio item, or name one")),
                _ => return Err(refused("more than one audio item is selected: name the item")),
            }
        }
        text => {
            let id: ItemId = text.parse().map_err(|_| Error::Refused(format!("\"{text}\" is not an item id")))?;
            t.project().item(id).ok_or_else(|| refused("there is no such item"))?.item.clone()
        }
    };
    let Some(source) = item.source() else { return Err(refused("only audio items have sung notes")) };
    let Some(sung) = t.sung.get(&source).cloned() else {
        return Err(refused("the notes of this item are not found yet: show it in the Editor's Pitch view"));
    };
    let notes: Vec<usize> = match a.text("notes").trim() {
        "" => {
            let ends = [item.start, item.end()].map(|at| item.source_at(at).unwrap_or(0.0));
            let (from, to) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
            (0..sung.notes.len()).filter(|n| sung.notes[*n].to > from && sung.notes[*n].from < to).collect()
        }
        text => {
            let mut out = Vec::new();
            for word in text.split(',').map(str::trim) {
                let at = word.parse::<f64>().ok().filter(|t| t.is_finite());
                let Some(at) = at.filter(|at| (item.start..=item.end()).contains(at)) else {
                    return Err(Error::Refused(format!("\"{word}\" is not a time inside the item, in seconds")));
                };
                let s = item.source_at(at).unwrap_or(0.0);
                let Some(n) = sung.notes.iter().position(|n| n.from <= s && s < n.to) else {
                    return Err(Error::Refused(format!("no note is sung at {at:.3} s")));
                };
                if !out.contains(&n) {
                    out.push(n);
                }
            }
            out
        }
    };
    if notes.is_empty() {
        return Err(refused("no note is sung in the item"));
    }
    Ok((item, sung, notes))
}
