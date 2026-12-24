//! A controller as it is drawn (design page `#controller`): its controls on a grid of
//! 48 × 27 steps, each with what it sends, and what laying it out does to them. It knows
//! nothing of the window or of what the controls play: a tie names a control by what it
//! sends, never by its place here.
//!
//! Kept as a file a controller in `controllers/` in the config folder:
//!
//! ```toml
//! name = "MiniLab II"
//! port = "Arturia MiniLab mkII"   # the MIDI input it is found by
//!
//! [[control]]
//! kind = "knob"                   # knob, fader, strip, pad, button or keys
//! sends = "cc 74"                 # or "note 36", "bend"; left out until it is touched
//! channel = 1                     # 1-16
//! x = 8                           # its place and size, in steps
//! y = 0
//! width = 5
//! height = 6
//! # steps = true                  # a knob that turns on and on
//! # press = "note 30"             # what pressing a knob sends, with press_channel
//! # keys = 25                     # how many keys, from the one it sends
//! ```

use moody_model::board::{Control, Steps, Told};
use std::collections::BTreeSet;
use toml_edit::{DocumentMut, Item, Table, value};

/// The grid, in steps.
pub(crate) const W: i32 = 48;
pub(crate) const H: i32 = 27;
/// The least width of keys, and what they are drawn at when nothing else is.
const KEYS_LEAST: i32 = 14;
const KEYS_W: i32 = 20;
const KEYS_H: i32 = 7;
/// The least any control is, each way.
const LEAST: i32 = 3;

/// What a control sends when it is moved or struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Sends {
    Cc(u8),
    Note(u8),
    Bend,
}

/// A control of a controller: what it sends, and on which channel, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Source {
    pub sends: Sends,
    pub channel: u8,
}

impl Source {
    /// As a tie names it; nothing for the pitch bend, which plays no value.
    pub(crate) fn control(self) -> Option<Control> {
        match self.sends {
            Sends::Cc(n) => Some(Control::Cc(n)),
            Sends::Note(n) => Some(Control::Note(n)),
            Sends::Bend => None,
        }
    }

    pub(crate) fn of(control: Control, channel: u8) -> Self {
        let sends = match control {
            Control::Cc(n) => Sends::Cc(n),
            Control::Note(n) => Sends::Note(n),
        };
        Source { sends, channel }
    }

    /// "CC 21", "Note 36", "Pitch bend".
    pub(crate) fn text(self) -> String {
        self.control().map_or_else(|| "Pitch bend".into(), Control::text)
    }

    fn turns(self) -> bool {
        !matches!(self.sends, Sends::Note(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Knob,
    Fader,
    Strip,
    Pad,
    Button,
    Keys,
}

impl Kind {
    pub(crate) const ALL: [Kind; 6] = [Kind::Knob, Kind::Fader, Kind::Strip, Kind::Pad, Kind::Button, Kind::Keys];
    /// Those that are added by hand; keys are drawn from their lowest and highest.
    pub(crate) const BY_HAND: [Kind; 5] = [Kind::Knob, Kind::Fader, Kind::Pad, Kind::Button, Kind::Strip];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Kind::Knob => "Knob",
            Kind::Fader => "Fader",
            Kind::Strip => "Strip",
            Kind::Pad => "Pad",
            Kind::Button => "Button",
            Kind::Keys => "Keys",
        }
    }

    /// Its size as it is first drawn, in steps.
    pub(crate) fn size(self) -> (i32, i32) {
        match self {
            Kind::Knob => (5, 6),
            Kind::Fader => (4, 11),
            Kind::Strip => (4, 12),
            Kind::Pad => (5, 4),
            Kind::Button => (4, 3),
            Kind::Keys => (W, KEYS_H),
        }
    }

    /// Whether it is turned or slid, not struck.
    pub(crate) fn turns(self) -> bool {
        matches!(self, Kind::Knob | Kind::Fader | Kind::Strip)
    }

    /// The least it is made, for its drawing to fit.
    fn least(self) -> (i32, i32) {
        match self {
            Kind::Keys => (KEYS_LEAST, LEAST),
            Kind::Knob => (LEAST, 6),
            _ => (LEAST, LEAST),
        }
    }
}

/// A control as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub kind: Kind,
    /// None for one drawn by hand, until the real one is touched. Of keys the lowest.
    pub sends: Option<Source>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// A knob without ends: it sends steps, not places.
    pub steps: bool,
    /// What pressing a knob sends.
    pub press: Option<Source>,
    /// How many keys.
    pub keys: u8,
}

impl Piece {
    pub(crate) fn new(kind: Kind, sends: Option<Source>, x: i32, y: i32) -> Self {
        let (w, h) = kind.size();
        Piece { kind, sends, x, y, w, h, steps: false, press: None, keys: 0 }
    }

    fn hits(&self, other: &Piece) -> bool {
        self.touches(other.x as f32, other.y as f32, other.w as f32, other.h as f32)
    }

    /// Whether it lies partly in the rect, in steps.
    pub(crate) fn touches(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let (left, top) = (self.x as f32, self.y as f32);
        left < x + w && x < left + self.w as f32 && top < y + h && y < top + self.h as f32
    }

    fn inside(&self) -> bool {
        self.x >= 0 && self.y >= 0 && self.x + self.w <= W && self.y + self.h <= H
    }

    /// Whether it is the control `source`: one of the keys, for keys.
    pub(crate) fn is(&self, source: Source) -> bool {
        match (self.kind, self.sends) {
            (Kind::Keys, Some(low)) => self.key_of(low, source).is_some(),
            (_, sends) => sends == Some(source),
        }
    }

    fn key_of(&self, low: Source, source: Source) -> Option<u8> {
        let (Sends::Note(low_note), Sends::Note(note)) = (low.sends, source.sends) else { return None };
        (low.channel == source.channel && note >= low_note && note - low_note < self.keys).then(|| note - low_note)
    }

    /// What it sends, in words: the first and last of keys.
    pub(crate) fn says(&self) -> String {
        match (self.kind, self.sends) {
            (_, None) => format!("Touch the real {}", self.kind.title().to_lowercase()),
            (Kind::Keys, Some(Source { sends: Sends::Note(low), .. })) => {
                let high = low.saturating_add(self.keys.saturating_sub(1)).min(127);
                format!("{} to {}", crate::editor::pitch_name(low), crate::editor::pitch_name(high))
            }
            (_, Some(source)) => source.text(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    pub name: String,
    /// The MIDI input it is found by; empty until something was heard.
    pub port: String,
    pub pieces: Vec<Piece>,
}

/// Which keys are asked for, while keys are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Asking {
    #[default]
    Nothing,
    Lowest,
    Highest(Source),
    /// What pressing the chosen knob sends.
    Press,
}

/// A drawing that is being laid out: what is chosen, where the next goes, and the steps back.
#[derive(Clone, Debug, Default)]
pub(crate) struct Laying {
    pub chosen: BTreeSet<usize>,
    /// The control put last by touching it, after which the next is put.
    pub last: Option<Source>,
    /// The next one starts a row.
    pub row: bool,
    pub asking: Asking,
    /// What the control drawn last has sent, until that tells whether it has ends.
    pub telling: Option<(Source, Vec<u8>)>,
    undo: Vec<Vec<Piece>>,
    redo: Vec<Vec<Piece>>,
}

impl Laying {
    /// The one control chosen.
    pub(crate) fn one(&self) -> Option<usize> {
        self.chosen.first().copied().filter(|_| self.chosen.len() == 1)
    }

    fn choose_one(&mut self, n: usize) {
        self.chosen = BTreeSet::from([n]);
    }
}

const NO_ROOM: &str = "No room for it: take something away, or make it smaller";
/// How many steps back laying out keeps.
const STEPS: usize = 200;

impl Drawing {
    pub(crate) fn find(&self, source: Source) -> Option<usize> {
        // A pad among the keys' notes is the pad.
        let exact = self.pieces.iter().position(|p| p.kind != Kind::Keys && p.is(source));
        exact.or_else(|| self.pieces.iter().position(|p| p.is(source)))
    }

    /// The knob whose press `source` is.
    pub(crate) fn pressed(&self, source: Source) -> Option<usize> {
        self.pieces.iter().position(|p| p.press == Some(source))
    }

    /// Whether anything outside `not` lies under any of `pieces`.
    fn under(&self, pieces: &[Piece], not: &BTreeSet<usize>) -> Vec<usize> {
        let others = self.pieces.iter().enumerate().filter(|(n, _)| !not.contains(n));
        others.filter(|(_, o)| pieces.iter().any(|p| p.hits(o))).map(|(n, _)| n).collect()
    }

    fn free(&self, piece: &Piece) -> bool {
        piece.inside() && self.under(std::slice::from_ref(piece), &BTreeSet::new()).is_empty()
    }

    /// The foot of the controls that stand in rows: neither strips nor keys.
    fn foot(&self) -> i32 {
        let rows = self.pieces.iter().filter(|p| !matches!(p.kind, Kind::Keys | Kind::Strip));
        rows.map(|p| p.y + p.h).max().unwrap_or(0)
    }

    fn keep(&self, laying: &mut Laying) {
        laying.undo.push(self.pieces.clone());
        if laying.undo.len() > STEPS {
            laying.undo.remove(0);
        }
        laying.redo.clear();
    }

    /// Goes one step of laying out back, or forward again; whether there was one.
    pub(crate) fn step_back(&mut self, laying: &mut Laying, forward: bool) -> bool {
        let (from, to) = match forward {
            false => (&mut laying.undo, &mut laying.redo),
            true => (&mut laying.redo, &mut laying.undo),
        };
        let Some(pieces) = from.pop() else { return false };
        to.push(std::mem::replace(&mut self.pieces, pieces));
        (laying.chosen, laying.last, laying.asking) = (BTreeSet::new(), None, Asking::Nothing);
        true
    }

    /// `pieces` take the place of what is drawn, a step that can be taken back.
    pub(crate) fn set(&mut self, laying: &mut Laying, pieces: Vec<Piece>) {
        if pieces != self.pieces {
            self.keep(laying);
            self.pieces = pieces;
        }
    }

    /// The real control `source` was touched: drawn after the last one, or chosen when it is
    /// drawn already. What to say of it.
    pub(crate) fn touch(&mut self, laying: &mut Laying, source: Source) -> Option<String> {
        match laying.asking {
            Asking::Lowest | Asking::Highest(_) => return self.touch_key(laying, source),
            Asking::Press => return self.touch_press(laying, source),
            Asking::Nothing => {}
        }
        if let Some(n) = self.pressed(source) {
            laying.choose_one(n);
            return None;
        }
        if let Some(n) = self.find(source) {
            // One still being turned is not chosen: the next is put after it.
            if laying.last != Some(source) {
                laying.choose_one(n);
            }
            return None;
        }
        // Drawn by hand, and it waited for this.
        if let Some(n) = laying.one()
            && self.pieces[n].sends.is_none()
            && (source.turns() || !self.pieces[n].kind.turns())
        {
            self.keep(laying);
            self.pieces[n].sends = Some(source);
            laying.last = Some(source);
            return Some(format!("{} is this {}", source.text(), self.pieces[n].kind.title().to_lowercase()));
        }
        let kind = match source.sends {
            Sends::Bend | Sends::Cc(1) => Kind::Strip,
            Sends::Cc(_) => Kind::Knob,
            Sends::Note(_) => Kind::Pad,
        };
        let put = if kind == Kind::Strip { self.with_strip(source) } else { self.with_next(laying, kind, source) };
        let Some(pieces) = put else { return Some(NO_ROOM.into()) };
        self.set(laying, pieces);
        (laying.last, laying.row, laying.chosen) = (Some(source), false, BTreeSet::new());
        Some(match kind {
            Kind::Strip => format!("{}: a strip, at the left", source.text()),
            _ => format!("{}: a {}", source.text(), kind.title().to_lowercase()),
        })
    }

    /// `source`, drawn just now, sent `v`: a knob is found to have no ends by the steps it sends.
    pub(crate) fn tell(&mut self, laying: &mut Laying, source: Source, v: u8) -> Option<String> {
        let (of, mut sent) = laying.telling.take()?;
        if of != source {
            return None;
        }
        sent.push(v);
        match Steps::told(&sent) {
            Told::Unsure => laying.telling = Some((of, sent)),
            Told::Place => {}
            Told::Steps(_) => {
                let n = self.find(source).filter(|n| self.pieces[*n].kind == Kind::Knob)?;
                self.pieces[n].steps = true;
                return Some(format!("{}: a knob that turns on and on", source.text()));
            }
        }
        None
    }

    /// With `source` after the last one put, or at the start of a row under the others.
    fn with_next(&self, laying: &Laying, kind: Kind, source: Source) -> Option<Vec<Piece>> {
        let (w, _) = kind.size();
        let last = laying.last.and_then(|s| self.find(s)).map(|n| &self.pieces[n]);
        let after = last.filter(|l| !laying.row && l.kind == kind && l.x + l.w + w <= W);
        let rows = self.pieces.iter().filter(|p| !matches!(p.kind, Kind::Keys | Kind::Strip));
        let strips = self.pieces.iter().filter(|p| p.kind == Kind::Strip).map(|p| p.x + p.w).max();
        let left = rows.map(|p| p.x).min().or(strips).unwrap_or(0);
        let (x, y) = after.map_or((left, self.foot()), |l| (l.x + l.w, l.y));
        let piece = Piece::new(kind, Some(source), x, y);
        let under = self.under(std::slice::from_ref(&piece), &BTreeSet::new());
        if !piece.inside() || under.iter().any(|n| self.pieces[*n].kind != Kind::Keys) {
            return None;
        }
        let mut pieces = self.pieces.clone();
        pieces.push(piece);
        with_keys_under(pieces)
    }

    /// With a strip at the left, as tall as what stands beside it, which makes room for it.
    fn with_strip(&self, source: Source) -> Option<Vec<Piece>> {
        let (w, h) = Kind::Strip.size();
        let strips = self.pieces.iter().filter(|p| p.kind == Kind::Strip);
        let x = strips.map(|p| p.x + p.w).max().unwrap_or(0);
        let mut pieces = self.pieces.clone();
        // Those that stand where it goes, or after, go on by its width; keys lie under it.
        for piece in pieces.iter_mut().filter(|p| !matches!(p.kind, Kind::Keys | Kind::Strip)) {
            piece.x += w;
        }
        let strip = Piece { h: h.max(self.foot()), ..Piece::new(Kind::Strip, Some(source), x, 0) };
        let beside = pieces.iter().filter(|p| p.kind != Kind::Keys);
        let fits = strip.inside() && beside.clone().all(Piece::inside) && !beside.clone().any(|p| p.hits(&strip));
        pieces.push(strip);
        fits.then(|| with_keys_under(pieces)).flatten()
    }

    fn touch_key(&mut self, laying: &mut Laying, source: Source) -> Option<String> {
        let Sends::Note(note) = source.sends else { return None };
        let Asking::Highest(first) = laying.asking else {
            laying.asking = Asking::Highest(source);
            return Some("Now the highest key".into());
        };
        let Sends::Note(low) = first.sends else { return None };
        if note == low || first.channel != source.channel {
            return None;
        }
        laying.asking = Asking::Nothing;
        let (low, keys) = (low.min(note), low.abs_diff(note) + 1);
        let low = Source { sends: Sends::Note(low), channel: source.channel };
        let mut piece = Piece { keys, ..Piece::new(Kind::Keys, Some(low), 0, 0) };
        let mut pieces = self.pieces.clone();
        // A key touched before it was known to be one was drawn as a pad.
        pieces.retain(|p| p.kind != Kind::Keys && !p.sends.is_some_and(|s| piece.is(s)));
        piece.w = pieces.iter().map(|p| p.x + p.w).max().unwrap_or(0).clamp(KEYS_W, W);
        let says = piece.says();
        pieces.push(piece);
        let Some(pieces) = with_keys_under(pieces) else { return Some(NO_ROOM.into()) };
        self.set(laying, pieces);
        (laying.last, laying.chosen) = (None, BTreeSet::new());
        Some(format!("{keys} keys, {says}"))
    }

    fn touch_press(&mut self, laying: &mut Laying, source: Source) -> Option<String> {
        let n = laying.one()?;
        // The knob itself, turned a little by the press, is not the press.
        if self.pieces.get(n)?.sends == Some(source) || source.sends == Sends::Bend {
            return None;
        }
        self.keep(laying);
        let knob = self.pieces[n].clone();
        // Touched before, it was drawn as a control of its own.
        self.pieces.retain(|p| p.kind == Kind::Keys || p.sends != Some(source));
        let n = self.pieces.iter().position(|p| *p == knob)?;
        self.pieces[n].press = Some(source);
        laying.choose_one(n);
        laying.asking = Asking::Nothing;
        Some(format!("Pressing this knob is {}", source.text()))
    }

    /// Adds a `kind` by hand in the first room there is; it waits for the real one.
    pub(crate) fn add(&mut self, laying: &mut Laying, kind: Kind) -> String {
        let (w, h) = kind.size();
        let places = (0..=H - h).flat_map(|y| (0..=W - w).map(move |x| (x, y)));
        let mut free = places.map(|(x, y)| Piece::new(kind, None, x, y)).filter(|p| self.free(p));
        let Some(piece) = free.next() else { return NO_ROOM.into() };
        drop(free);
        self.keep(laying);
        self.pieces.push(piece);
        laying.choose_one(self.pieces.len() - 1);
        laying.last = None;
        let name = kind.title().to_lowercase();
        format!("Touch the real {name}, and this is it")
    }

    /// The chosen ones, moved by whole steps as far as the grid goes: how far, and whether
    /// something else is there.
    pub(crate) fn carried(&self, chosen: &BTreeSet<usize>, dx: i32, dy: i32) -> (i32, i32, bool) {
        let those: Vec<&Piece> = chosen.iter().filter_map(|n| self.pieces.get(*n)).collect();
        let most = |side: fn(&Piece) -> i32| those.iter().map(|p| side(p)).max().unwrap_or(0);
        let least = |side: fn(&Piece) -> i32| those.iter().map(|p| side(p)).min().unwrap_or(0);
        let dx = dx.clamp(-least(|p| p.x), W - most(|p| p.x + p.w));
        let dy = dy.clamp(-least(|p| p.y), H - most(|p| p.y + p.h));
        let there: Vec<Piece> = those.iter().map(|p| Piece { x: p.x + dx, y: p.y + dy, ..(*p).clone() }).collect();
        (dx, dy, !self.under(&there, chosen).is_empty())
    }

    /// Lets the chosen ones go, moved by as much. One let go on another of its size changes
    /// places with it; on anything else they stay where they were. What to say of it.
    pub(crate) fn drop_at(&mut self, laying: &mut Laying, dx: i32, dy: i32) -> Option<&'static str> {
        let (dx, dy, _) = self.carried(&laying.chosen, dx, dy);
        let mut pieces = self.pieces.clone();
        for n in &laying.chosen {
            (pieces[*n].x, pieces[*n].y) = (pieces[*n].x + dx, pieces[*n].y + dy);
        }
        let there: Vec<Piece> = laying.chosen.iter().map(|n| pieces[*n].clone()).collect();
        let under = self.under(&there, &laying.chosen);
        if under.is_empty() {
            self.set(laying, pieces);
            return None;
        }
        let n = laying.one().ok_or("There is something there already").ok();
        let near = n.and_then(|n| {
            let far = |o: &&usize| (self.pieces[**o].x - pieces[n].x).abs() + (self.pieces[**o].y - pieces[n].y).abs();
            under.iter().min_by_key(far).map(|o| (n, *o))
        });
        if let Some((n, o)) = near
            && (self.pieces[n].w, self.pieces[n].h) == (self.pieces[o].w, self.pieces[o].h)
        {
            let mut pieces = self.pieces.clone();
            (pieces[n].x, pieces[n].y) = (self.pieces[o].x, self.pieces[o].y);
            (pieces[o].x, pieces[o].y) = (self.pieces[n].x, self.pieces[n].y);
            self.set(laying, pieces);
            return Some("They changed places");
        }
        Some("There is something there already")
    }

    /// The piece `n`, `w` by `h` as far as it can be, and whether it lies on nothing then.
    pub(crate) fn sized(&self, n: usize, w: i32, h: i32) -> (i32, i32, bool) {
        let piece = &self.pieces[n];
        let (lw, lh) = piece.kind.least();
        let (w, h) = (w.clamp(lw, W - piece.x), h.clamp(lh, H - piece.y));
        let there = Piece { w, h, ..piece.clone() };
        (w, h, self.under(&[there], &BTreeSet::from([n])).is_empty())
    }

    pub(crate) fn resize(&mut self, laying: &mut Laying, n: usize, (w, h): (i32, i32)) {
        let mut pieces = self.pieces.clone();
        (pieces[n].w, pieces[n].h) = (w, h);
        self.set(laying, pieces);
    }

    /// The one chosen becomes a `kind`, at that kind's size where there is room.
    pub(crate) fn make(&mut self, laying: &mut Laying, kind: Kind) {
        let Some(n) = laying.one() else { return };
        let mut pieces = self.pieces.clone();
        let (w, h) = kind.size();
        let fresh = Piece { kind, w, h, y: pieces[n].y.min(H - h), x: pieces[n].x.min(W - w), ..pieces[n].clone() };
        let fits = self.under(std::slice::from_ref(&fresh), &laying.chosen).is_empty();
        pieces[n] = if fits { fresh } else { Piece { kind, ..pieces[n].clone() } };
        if kind != Kind::Knob {
            (pieces[n].steps, pieces[n].press) = (false, None);
        }
        self.set(laying, pieces);
    }

    pub(crate) fn change(&mut self, laying: &mut Laying, n: usize, f: impl FnOnce(&mut Piece)) {
        let mut pieces = self.pieces.clone();
        f(&mut pieces[n]);
        self.set(laying, pieces);
    }

    /// The chosen ones side by side, from the leftmost, at the height of the highest;
    /// whether there was room.
    pub(crate) fn in_a_row(&mut self, laying: &mut Laying) -> bool {
        let mut order: Vec<usize> = laying.chosen.iter().copied().collect();
        order.sort_by_key(|n| (self.pieces[*n].x, self.pieces[*n].y));
        let Some(first) = order.first() else { return false };
        let mut x = self.pieces[*first].x;
        let y = order.iter().map(|n| self.pieces[*n].y).min().unwrap_or(0);
        let mut pieces = self.pieces.clone();
        for n in &order {
            (pieces[*n].x, pieces[*n].y) = (x, y);
            x += pieces[*n].w;
        }
        let there: Vec<Piece> = order.iter().map(|n| pieces[*n].clone()).collect();
        let fits = there.iter().all(Piece::inside) && self.under(&there, &laying.chosen).is_empty();
        if fits {
            self.set(laying, pieces);
        }
        fits
    }

    pub(crate) fn remove(&mut self, laying: &mut Laying) {
        let kept = self.pieces.iter().enumerate().filter(|(n, _)| !laying.chosen.contains(n));
        let kept = kept.map(|(_, p)| p.clone()).collect();
        self.set(laying, kept);
        (laying.chosen, laying.last, laying.asking) = (BTreeSet::new(), None, Asking::Nothing);
    }

    /// The pieces from left to right, row by row: the order *Tie knobs* goes in.
    pub(crate) fn in_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.pieces.len()).collect();
        order.sort_by_key(|n| (self.pieces[*n].y, self.pieces[*n].x));
        order
    }

    // ---------- the file ----------

    /// The drawing in `text`, and what in it could not be used, each with its line.
    pub(crate) fn read(text: &str) -> (Drawing, Vec<String>) {
        let doc = match toml_edit::Document::parse(text) {
            Ok(doc) => doc,
            Err(e) => return (Drawing::default(), vec![e.message().trim().to_string()]),
        };
        let word = |key: &str| doc.get(key).and_then(Item::as_str).unwrap_or_default().trim().to_string();
        let mut drawing = Drawing { name: word("name"), port: word("port"), pieces: Vec::new() };
        let mut problems = Vec::new();
        let tables = doc.get("control").and_then(Item::as_array_of_tables);
        for table in tables.into_iter().flatten() {
            let line = table.span().map_or(1, |s| text[..s.start.min(text.len())].matches('\n').count() + 1);
            match read_piece(table) {
                Ok(piece) if drawing.free(&piece) => drawing.pieces.push(piece),
                Ok(_) => problems.push(format!("line {line}: it lies outside the grid or on another control")),
                Err(why) => problems.push(format!("line {line}: {why}")),
            }
        }
        (drawing, problems)
    }

    pub(crate) fn write(&self) -> String {
        let mut doc = DocumentMut::new();
        doc["name"] = value(&self.name);
        doc["port"] = value(&self.port);
        let mut tables = toml_edit::ArrayOfTables::new();
        for piece in &self.pieces {
            let mut table = Table::new();
            let mut put = |key: &str, item: Item| _ = table.insert(key, item);
            put("kind", value(piece.kind.title().to_lowercase()));
            if let Some(source) = piece.sends {
                put("sends", value(sends_text(source.sends)));
                put("channel", value(source.channel as i64));
            }
            for (key, n) in [("x", piece.x), ("y", piece.y), ("width", piece.w), ("height", piece.h)] {
                put(key, value(n as i64));
            }
            if piece.steps {
                put("steps", value(true));
            }
            if let Some(press) = piece.press {
                put("press", value(sends_text(press.sends)));
                put("press_channel", value(press.channel as i64));
            }
            if piece.kind == Kind::Keys {
                put("keys", value(piece.keys as i64));
            }
            tables.push(table);
        }
        doc["control"] = Item::ArrayOfTables(tables);
        let head = "# A controller as Moody draws it: the palette's \"MIDI controller\", then Lay out.\n";
        format!("{head}{doc}")
    }
}

/// The keys go under everything that lies on them, lower or less tall; None where there is
/// no room for that.
fn with_keys_under(mut pieces: Vec<Piece>) -> Option<Vec<Piece>> {
    let Some(n) = pieces.iter().position(|p| p.kind == Kind::Keys) else { return Some(pieces) };
    let on = |pieces: &[Piece]| pieces.iter().enumerate().any(|(o, p)| o != n && p.hits(&pieces[n]));
    let foot = pieces.iter().filter(|p| p.kind != Kind::Keys).map(|p| p.y + p.h).max().unwrap_or(0);
    // Freshly drawn they stand under the rest; otherwise they move only when they must.
    if on(&pieces) {
        pieces[n].y = foot;
        pieces[n].h = pieces[n].h.min(H - foot);
    }
    (pieces[n].h >= LEAST && pieces[n].inside() && !on(&pieces)).then_some(pieces)
}

fn sends_text(sends: Sends) -> String {
    match sends {
        Sends::Cc(n) => format!("cc {n}"),
        Sends::Note(n) => format!("note {n}"),
        Sends::Bend => "bend".into(),
    }
}

fn read_source(table: &Table, sends: &str, channel: &str) -> Result<Option<Source>, String> {
    let Some(item) = table.get(sends) else { return Ok(None) };
    let text = item.as_str().map(str::trim).unwrap_or_default();
    let what = match text {
        "bend" => Sends::Bend,
        text => match Control::parse(text) {
            Some(Control::Cc(n)) => Sends::Cc(n),
            Some(Control::Note(n)) => Sends::Note(n),
            None => return Err(format!("{sends} is \"cc 21\", \"note 36\" or \"bend\", not \"{text}\"")),
        },
    };
    let channel = whole(table, channel, 1, 16)?.unwrap_or(1) as u8;
    Ok(Some(Source { sends: what, channel }))
}

fn whole(table: &Table, key: &str, lo: i64, hi: i64) -> Result<Option<i64>, String> {
    match table.get(key).map(Item::as_integer) {
        None => Ok(None),
        Some(Some(n)) if (lo..=hi).contains(&n) => Ok(Some(n)),
        Some(_) => Err(format!("{key} is a whole number from {lo} to {hi}")),
    }
}

fn read_piece(table: &Table) -> Result<Piece, String> {
    let word = table.get("kind").and_then(Item::as_str).unwrap_or_default().trim();
    let kind = Kind::ALL.into_iter().find(|k| k.title().eq_ignore_ascii_case(word));
    let kind = kind.ok_or(format!("kind is knob, fader, strip, pad, button or keys, not \"{word}\""))?;
    let (w, h) = kind.size();
    let number = |key: &str, least: i32, most: i32, usual: i32| -> Result<i32, String> {
        Ok(whole(table, key, least as i64, most as i64)?.map_or(usual, |n| n as i32))
    };
    let (lw, lh) = kind.least();
    let piece = Piece {
        kind,
        sends: read_source(table, "sends", "channel")?,
        x: number("x", 0, W - 1, 0)?,
        y: number("y", 0, H - 1, 0)?,
        w: number("width", lw, W, w)?,
        h: number("height", lh, H, h)?,
        steps: kind == Kind::Knob && table.get("steps").and_then(Item::as_bool) == Some(true),
        press: read_source(table, "press", "press_channel")?.filter(|_| kind == Kind::Knob),
        keys: number("keys", 1, 128, 25)? as u8,
    };
    match kind {
        Kind::Keys if !matches!(piece.sends, Some(Source { sends: Sends::Note(_), .. })) => {
            Err("keys send the note of their lowest".into())
        }
        Kind::Keys => Ok(piece),
        _ => Ok(Piece { keys: 0, ..piece }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cc(n: u8) -> Source {
        Source { sends: Sends::Cc(n), channel: 1 }
    }

    fn note(n: u8, channel: u8) -> Source {
        Source { sends: Sends::Note(n), channel }
    }

    /// Two rows of eight knobs, two banks of eight pads, two strips and 25 keys, touched in
    /// that order.
    fn whole_one() -> (Drawing, Laying) {
        let (mut d, mut l) = (Drawing::default(), Laying::default());
        for n in 0..16 {
            l.row |= n == 8;
            d.touch(&mut l, cc(20 + n));
        }
        for n in 0..16 {
            l.row |= n == 8;
            d.touch(&mut l, note(36 + n, 10));
        }
        d.touch(&mut l, Source { sends: Sends::Bend, channel: 1 });
        d.touch(&mut l, cc(1));
        l.asking = Asking::Lowest;
        d.touch(&mut l, note(72, 1));
        d.touch(&mut l, note(48, 1));
        (d, l)
    }

    fn at(d: &Drawing, source: Source) -> (i32, i32, i32, i32) {
        let p = &d.pieces[d.find(source).unwrap()];
        (p.x, p.y, p.w, p.h)
    }

    #[test]
    fn touched_row_by_row_a_whole_controller_stands_as_it_does_on_the_desk() {
        let (d, _) = whole_one();
        assert_eq!(d.pieces.len(), 35);
        assert_eq!((at(&d, cc(20)), at(&d, cc(27)), at(&d, cc(28))), ((8, 0, 5, 6), (43, 0, 5, 6), (8, 6, 5, 6)));
        assert_eq!((at(&d, note(36, 10)), at(&d, note(44, 10))), ((8, 12, 5, 4), (8, 16, 5, 4)));
        // The strips at the left, as tall as the rows beside them; the keys under all of it.
        assert_eq!((at(&d, Source { sends: Sends::Bend, channel: 1 }), at(&d, cc(1))), ((0, 0, 4, 20), (4, 0, 4, 20)));
        assert_eq!(at(&d, note(60, 1)), (0, 20, 48, 7));
        assert_eq!(d.pieces[d.find(note(48, 1)).unwrap()].says(), "C3 to C5");
    }

    #[test]
    fn a_control_touched_again_is_chosen_and_one_still_turned_is_not() {
        let (mut d, mut l) = whole_one();
        let before = d.clone();
        d.touch(&mut l, cc(22));
        assert_eq!((l.one(), &d), (d.find(cc(22)), &before));
        let (mut d, mut l) = (Drawing::default(), Laying::default());
        d.touch(&mut l, cc(5));
        d.touch(&mut l, cc(5));
        assert_eq!((d.pieces.len(), l.one()), (1, None));
    }

    #[test]
    fn a_key_and_a_pad_of_one_number_are_told_apart_by_their_channel() {
        let (mut d, _) = whole_one();
        assert_ne!(d.find(note(48, 10)), d.find(note(48, 1)));
        // A key touched before the keys were asked for was drawn as a pad, which goes.
        let mut l = Laying::default();
        d.pieces.clear();
        d.touch(&mut l, note(50, 1));
        assert_eq!(d.pieces[0].kind, Kind::Pad);
        l.asking = Asking::Lowest;
        d.touch(&mut l, note(48, 1));
        d.touch(&mut l, note(60, 1));
        assert_eq!(d.pieces.iter().map(|p| p.kind).collect::<Vec<_>>(), [Kind::Keys]);
    }

    #[test]
    fn let_go_on_one_of_its_size_they_change_places_and_on_another_it_goes_back() {
        let (mut d, mut l) = whole_one();
        let (a, b) = (at(&d, cc(20)), at(&d, cc(21)));
        l.choose_one(d.find(cc(20)).unwrap());
        assert_eq!(d.drop_at(&mut l, 5, 0), Some("They changed places"));
        assert_eq!((at(&d, cc(20)), at(&d, cc(21))), (b, a));
        assert_eq!(d.drop_at(&mut l, 0, 12), Some("There is something there already"));
        assert_eq!(at(&d, cc(20)), b);
        // Back, and forward again.
        assert!(d.step_back(&mut l, false));
        assert_eq!(at(&d, cc(20)), a);
        assert!(d.step_back(&mut l, true) && !d.step_back(&mut l, true));
        assert_eq!(at(&d, cc(20)), b);
    }

    #[test]
    fn a_knob_s_press_is_its_own_and_no_control_beside_it() {
        let (mut d, mut l) = (Drawing::default(), Laying::default());
        d.touch(&mut l, cc(5));
        d.touch(&mut l, cc(113));
        l.choose_one(0);
        l.asking = Asking::Press;
        d.touch(&mut l, cc(5));
        assert_eq!(l.asking, Asking::Press, "the knob itself is not its press");
        d.touch(&mut l, cc(113));
        assert_eq!((d.pieces.len(), d.pieces[0].press), (1, Some(cc(113))));
    }

    #[test]
    fn one_added_by_hand_waits_for_the_real_one() {
        let (mut d, mut l) = (Drawing::default(), Laying::default());
        d.add(&mut l, Kind::Fader);
        d.touch(&mut l, note(40, 1));
        assert_eq!((d.pieces.len(), d.pieces[0].sends), (2, None), "a note is no fader's");
        l.choose_one(0);
        d.touch(&mut l, cc(7));
        assert_eq!((d.pieces[0].kind, d.pieces[0].sends), (Kind::Fader, Some(cc(7))));
    }

    #[test]
    fn the_file_written_reads_back_as_it_was_and_says_what_it_cannot_use() {
        let (mut d, _) = whole_one();
        (d.name, d.port) = ("My \"Lab\"".into(), "MiniLab".into());
        d.pieces[0].steps = true;
        d.pieces[0].press = Some(note(30, 1));
        assert_eq!(Drawing::read(&d.write()), (d.clone(), Vec::new()));
        let (read, problems) =
            Drawing::read("name = \"x\"\n[[control]]\nkind = \"wheel\"\n[[control]]\nkind = \"pad\"\nx = 47\n");
        assert_eq!(read.pieces, []);
        assert!(problems[0].starts_with("line 2: kind is knob"), "{problems:?}");
        assert!(problems[1].starts_with("line 4: it lies outside"), "{problems:?}");
    }

    #[test]
    fn no_control_ever_lies_on_another_however_much_is_touched() {
        let (mut d, mut l) = (Drawing::default(), Laying::default());
        for n in 0..120 {
            d.touch(&mut l, if n % 7 < 4 { cc(n) } else { note(n, 1) });
            for (a, piece) in d.pieces.iter().enumerate() {
                assert!(piece.inside());
                assert!(d.pieces.iter().skip(a + 1).all(|o| !o.hits(piece)), "after {n}");
            }
        }
    }
}
