//! One of a few (the design page's `fxpanels`): a choice in a parameter's row. Few and
//! short ones stand side by side, each a button of its own; more are a button saying what is
//! chosen, which opens a list under it. The lengths of notes are a grid: a row a length,
//! columns straight, triplet and dotted.
//!
//! This has where everything is, given the names, so that a press and the drawing agree; the
//! zone holds which line is lit and what is chosen (`moody-ui/src/choicelist.rs`).

use super::state::State;
use super::{Icon, button, menu, param};
use crate::theme::Theme;
use egui::{Align2, FontId, Key, Painter, Pos2, Rect, pos2, vec2};

/// At most this many choices, of so many letters together, stand side by side.
const SIDE_MOST: usize = 4;
const SIDE_LETTERS: usize = 24;
pub(super) const SIDE_H: f32 = 17.0;
const SIDE_GAP: f32 = 2.0;
/// The room about a word in its button, and for the arrow of one that opens a list.
const WORD_PAD: f32 = 12.0;
const ARROW_W: f32 = 12.0;
/// The least between a row's name and its buttons.
const NAME_GAP: f32 = 6.0;
/// A cell of the grid of notes.
const CELL_W: f32 = 62.0;
/// A list is no narrower than this.
const LEAST_W: f32 = 132.0;
/// Between the button and the list under it.
const DROP: f32 = 3.0;

/// About how wide `text` is at `size` points: where a press lands is told without a painter.
pub fn about_width(text: &str, size: f32) -> f32 {
    let em = |c: char| match c {
        'i' | 'l' | 'j' | '.' | ',' | ':' => 0.27,
        ' ' | 'f' | 't' | 'r' | 'I' | '-' | '/' => 0.36,
        'm' | 'w' | 'M' | 'W' | '¼' | '½' => 0.85,
        'A'..='Z' => 0.68,
        _ => 0.56,
    };
    text.chars().map(em).sum::<f32>() * size
}

fn letters(names: &[&str]) -> usize {
    names.iter().map(|n| n.chars().count()).sum()
}

pub(super) fn side_width(name: &str) -> f32 {
    (about_width(name, button::TEXT_BUTTON_FONT) + WORD_PAD).ceil()
}

/// The buttons of `names` side by side at the right of `row`, whose name is `title` with
/// `after` it (a tag); none where they are too many or do not fit, and a list has them.
pub fn sides(row: Rect, title: &str, after: f32, names: &[&str]) -> Option<Vec<Rect>> {
    if names.len() > SIDE_MOST || letters(names) > SIDE_LETTERS {
        return None;
    }
    let whole = names.iter().map(|n| side_width(n) + SIDE_GAP).sum::<f32>() - SIDE_GAP;
    if whole + NAME_GAP + about_width(title, param::NAME_FONT) + after > row.width() {
        return None;
    }
    let mut x = row.right() - whole;
    let place = |name: &&str| {
        let w = side_width(name);
        let rect = Rect::from_min_size(pos2(x, row.top() + param::LINE - SIDE_H * 0.5), vec2(w, SIDE_H));
        x += w + SIDE_GAP;
        rect
    };
    Some(names.iter().map(place).collect())
}

/// The button at the right of `row` that says `chosen` and opens a list.
pub fn drop_rect(row: Rect, chosen: &str) -> Rect {
    let w = (about_width(chosen, button::TEXT_BUTTON_FONT) + WORD_PAD + ARROW_W).min(row.width() * 0.75).ceil();
    let mid = row.top() + param::LINE;
    Rect::from_min_max(pos2(row.right() - w, mid - SIDE_H * 0.5), pos2(row.right(), mid + SIDE_H * 0.5))
}

/// A choice's row in `row`: its name, then its buttons side by side with the one chosen lit,
/// or the button that opens its list, lit while it is `open`. `hover` is where the pointer is.
#[allow(clippy::too_many_arguments)]
pub fn row(
    painter: &Painter,
    t: &Theme,
    row: Rect,
    (title, after): (&str, f32),
    names: &[&str],
    chosen: usize,
    hover: Option<Pos2>,
    open: bool,
) {
    let hover = hover.filter(|p| row.contains(*p));
    let ink = if hover.is_some() || open { t.text } else { t.dim };
    if let Some(buttons) = sides(row, title, after, names) {
        param::name(painter, row, title, buttons[0].left(), ink);
        for (n, (rect, name)) in buttons.iter().zip(names).enumerate() {
            button::text(painter, t, *rect, name, State::hovered(*rect, hover), n == chosen);
        }
        return;
    }
    let text = names.get(chosen).copied().unwrap_or("?");
    let rect = drop_rect(row, text);
    param::name(painter, row, title, rect.left(), ink);
    let state = if hover.is_some() || open { State::Hover } else { State::Rest };
    drop_button(painter, t, rect, text, state, open);
}

/// A row of switches in `row`: its name, then a button for each, lit where it is on, so that
/// any of them may be.
pub fn several(painter: &Painter, t: &Theme, row: Rect, title: &str, names: &[&str], lit: &[bool], hover: Option<Pos2>) {
    let hover = hover.filter(|p| row.contains(*p));
    let buttons = sides(row, title, 0.0, names).unwrap_or_default();
    let left = buttons.first().map_or(row.right(), |r| r.left());
    param::name(painter, row, title, left, if hover.is_some() { t.text } else { t.dim });
    for ((rect, name), on) in buttons.iter().zip(names).zip(lit) {
        button::text(painter, t, *rect, name, State::hovered(*rect, hover), *on);
    }
}

/// Whether choosing `name` asks for a file: its line in the list says so.
pub fn asks(name: &str) -> bool {
    matches!(name, "File" | "Capture")
}

/// A button that says `text` and opens a list: an arrow at its end.
pub fn drop_button(painter: &Painter, t: &Theme, rect: Rect, text: &str, state: State, open: bool) {
    painter.rect_filled(rect, button::TEXT_BUTTON_R, t.text_button(state, None).fill);
    let room = rect.width() - WORD_PAD - ARROW_W + 6.0;
    let word = crate::scroll::fitted(painter, text.to_string(), FontId::proportional(button::TEXT_BUTTON_FONT), t.text, room);
    let at = pos2(rect.left() + WORD_PAD * 0.5, rect.center().y - word.size().y * 0.5);
    painter.galley(at, word, t.text);
    Icon::Down.draw(painter, pos2(rect.right() - 8.0, rect.center().y), 10.0, if open { t.accent } else { t.dim });
}

/// Which of a grid's columns a note is in, and its length: `1/8 T` is a triplet of `1/8`.
fn note(name: &str) -> Option<(&str, usize)> {
    let (length, column) = match name.split_once(' ') {
        None => (name, 0),
        Some((length, "T")) => (length, 1),
        Some((length, "D")) => (length, 2),
        Some(_) => return None,
    };
    let whole = length.strip_prefix("1/")?;
    whole.parse::<u32>().ok().map(|_| (length, column))
}

/// The lengths of notes in `names`, the longest first; none where they are not notes, or few.
fn lengths<'a>(names: &[&'a str]) -> Option<Vec<&'a str>> {
    let notes: Vec<_> = names.iter().filter_map(|n| note(n)).collect();
    // One of them may be a word: Off, or Same.
    if notes.len() < 8 || notes.len() + 1 < names.len() {
        return None;
    }
    let mut lengths: Vec<&str> = Vec::new();
    for (length, _) in notes {
        if !lengths.contains(&length) {
            lengths.push(length);
        }
    }
    lengths.sort_by_key(|l| l[2..].parse::<u32>().unwrap_or(0));
    Some(lengths)
}

/// Where an open list is: its lines by their place in the names, and what stands about them.
#[derive(Clone, Debug, PartialEq)]
pub struct List {
    pub rect: Rect,
    /// What it is of, over the lines, where it is said.
    pub title: Option<Rect>,
    /// Those past the names are what the list does besides (`extra` of `list`).
    pub lines: Vec<(usize, Rect)>,
    /// The headings of the grid's columns.
    heads: Vec<(&'static str, Rect)>,
    rule: Option<Rect>,
    grid: bool,
}

/// What is in a list: the names to choose from, what else it does under them, what it is of,
/// and whether each has a curve before its name (an EQ's types).
#[derive(Clone, Copy, Debug, Default)]
pub struct Items<'a> {
    pub names: &'a [&'a str],
    pub extra: &'a [&'a str],
    pub title: Option<&'a str>,
    pub curves: bool,
    /// How many of the first names are left out: a time's Off, which has a button of its own.
    pub skip: usize,
}

/// The list of `items` under `anchor`, or over it where there is no room, within `screen`.
pub fn list(items: &Items, anchor: Rect, screen: Rect) -> List {
    let line = menu::LINE_H;
    let notes = lengths(items.names);
    let words = items.names.iter().skip(items.skip).filter(|n| notes.is_none() || note(n).is_none());
    let mut w = items.extra.iter().chain(words).map(|n| about_width(n, menu::TITLE_FONT)).fold(0.0, f32::max);
    w += 2.0 * menu::TEXT_PAD + menu::TICK_W + if items.curves { menu::CURVE_W + menu::CURVE_GAP } else { 0.0 };
    w = w.ceil().max(LEAST_W);
    let grid = notes.is_some();
    if grid {
        w = w.max(3.0 * CELL_W + 2.0 * menu::PAD);
    }
    let mut out = List { rect: Rect::NOTHING, title: None, lines: Vec::new(), heads: Vec::new(), rule: None, grid };
    let mut y = menu::PAD;
    let mut down = |h: f32| {
        let rect = Rect::from_min_size(pos2(0.0, y), vec2(w, h));
        y += h;
        rect
    };
    if items.title.is_some() {
        out.title = Some(down(menu::HEADING_H));
    }
    match notes {
        Some(lengths) => {
            if let Some(word) = items.names.iter().position(|n| note(n).is_none()).filter(|n| *n >= items.skip) {
                out.lines.push((word, down(line)));
            }
            let cell = |row: Rect, column: usize| {
                Rect::from_min_size(row.min + vec2(menu::PAD + column as f32 * CELL_W, 0.0), vec2(CELL_W, row.height()))
            };
            let head = down(menu::HEADING_H);
            out.heads = ["straight", "triplet", "dotted"].into_iter().enumerate().map(|(n, h)| (h, cell(head, n))).collect();
            for length in lengths {
                let row = down(line);
                for (n, name) in items.names.iter().enumerate() {
                    if let Some((_, column)) = note(name).filter(|(l, _)| *l == length) {
                        out.lines.push((n, cell(row, column)));
                    }
                }
            }
        }
        None => (items.skip..items.names.len()).for_each(|n| out.lines.push((n, down(line)))),
    }
    if !items.extra.is_empty() {
        out.rule = Some(down(menu::SEPARATOR_H));
        (0..items.extra.len()).for_each(|n| out.lines.push((items.names.len() + n, down(line))));
    }
    let size = vec2(w, y + menu::PAD);
    let below = anchor.bottom() + DROP;
    let top = if below + size.y <= screen.bottom() { below } else { anchor.top() - DROP - size.y };
    // Where there is room neither under nor over it, beside it as far as it fits.
    let top = top.max(screen.top()).min((screen.bottom() - size.y).max(screen.top()));
    let left = anchor.left().min(screen.right() - size.x - 4.0).max(screen.left());
    let to = vec2(left, top);
    out.rect = Rect::from_min_size(to.to_pos2(), size);
    out.title = out.title.map(|r| r.translate(to));
    out.rule = out.rule.map(|r| r.translate(to));
    out.lines.iter_mut().for_each(|(_, r)| *r = r.translate(to));
    out.heads.iter_mut().for_each(|(_, r)| *r = r.translate(to));
    out
}

impl List {
    /// The line under `p`.
    pub fn at(&self, p: Pos2) -> Option<usize> {
        self.lines.iter().find(|(_, r)| r.contains(p)).map(|(n, _)| *n)
    }

    /// The line an arrow goes to from line `from`: up and down the lines, or in the grid of
    /// notes to the nearest cell that way. Where there is none, it stays.
    pub fn step(&self, from: usize, key: Key) -> usize {
        let Some((_, here)) = self.lines.iter().find(|(n, _)| *n == from) else {
            return self.lines.first().map_or(from, |(n, _)| *n);
        };
        let here = here.center();
        let ahead = |r: &Rect| {
            let d = r.center() - here;
            let (along, across) = match key {
                Key::ArrowUp => (-d.y, d.x),
                Key::ArrowDown => (d.y, d.x),
                Key::ArrowLeft => (-d.x, d.y),
                _ => (d.x, d.y),
            };
            // Up and down the next row counts most; sideways the row it is in.
            let weight = if matches!(key, Key::ArrowUp | Key::ArrowDown) { 0.04 } else { 40.0 };
            (along > 1.0).then_some(along + weight * across.abs())
        };
        let near = self.lines.iter().filter_map(|(n, r)| ahead(r).map(|d| (*n, d)));
        near.min_by(|a, b| a.1.total_cmp(&b.1)).map_or(from, |(n, _)| n)
    }

    /// Whether ← and → go anywhere in it.
    pub fn sideways(&self) -> bool {
        self.grid
    }
}

/// Draws an open list: the choice `was` ticked, and the line `lit` lit. `curve` gives a
/// name's curve, its level from 0 to 1 along its way.
pub fn draw(
    painter: &Painter,
    t: &Theme,
    at: &List,
    items: &Items,
    was: usize,
    lit: Option<usize>,
    curve: Option<&dyn Fn(usize, f64) -> f32>,
) {
    menu::frame(painter, t, at.rect);
    if let (Some(row), Some(title)) = (at.title, items.title) {
        menu::heading(painter, t, row, title);
    }
    for (head, rect) in &at.heads {
        painter.text(rect.center(), Align2::CENTER_CENTER, *head, FontId::proportional(menu::HEADING_FONT), t.faint);
    }
    if let Some(rule) = at.rule {
        menu::separator(painter, t, rule);
    }
    for (n, rect) in &at.lines {
        let title = items.names.iter().chain(items.extra).nth(*n).copied().unwrap_or_default();
        let lit = lit == Some(*n);
        if at.grid && note(title).is_some() {
            if lit {
                painter.rect_filled(rect.shrink(1.0), menu::LIT_R, t.button);
            }
            let ink = if *n == was { t.accent } else { t.text };
            painter.text(rect.center(), Align2::CENTER_CENTER, title, FontId::monospace(menu::KEY_FONT), ink);
            continue;
        }
        let line = menu::Line { title, key: None, enabled: true, tick: Some(*n == was) };
        match curve.filter(|_| *n < items.names.len()) {
            Some(curve) => menu::curved(painter, t, *rect, line, lit, &|u| curve(*n, u)),
            None => menu::line(painter, t, *rect, line, lit),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moody_dsp::fx::{delay, eq, stutter, tremolo};

    const SCREEN: Rect = Rect { min: Pos2::ZERO, max: Pos2::new(800.0, 600.0) };

    fn row(w: f32) -> Rect {
        Rect::from_min_size(pos2(100.0, 100.0), vec2(w, param::HEIGHT))
    }

    #[test]
    fn few_short_choices_stand_side_by_side_and_the_rest_open_a_list() {
        let modes = sides(row(205.0), "Mode", 0.0, tremolo::MODES).expect("three words fit");
        assert_eq!(modes.len(), 3);
        assert!(modes.windows(2).all(|p| p[0].right() < p[1].left()) && modes[2].right() == row(205.0).right());
        assert!(sides(row(205.0), "Type", 0.0, eq::TYPES).is_none());
        assert!(sides(row(90.0), "Mode", 0.0, tremolo::MODES).is_none(), "where they do not fit they are a list");
        assert!(sides(row(205.0), "Mode", 40.0, tremolo::MODES).is_none(), "nor with a tag after the name");
    }

    #[test]
    fn notes_are_a_grid_of_lengths_by_straight_triplet_and_dotted() {
        for names in [delay::NOTES, delay::RIGHTS, stutter::NOTES] {
            let at = list(&Items { names, ..Items::default() }, row(205.0), SCREEN);
            assert_eq!(at.lines.len(), names.len(), "every one is there");
            assert!(at.lines.iter().all(|(_, r)| at.rect.contains_rect(*r)));
            assert!(at.sideways());
            let of = |name: &str| names.iter().position(|n| *n == name).unwrap();
            assert_eq!(at.step(of("1/8"), Key::ArrowRight), of("1/8 T"));
            assert_eq!(at.step(of("1/8 T"), Key::ArrowDown), of("1/16 T"));
            assert_eq!(at.step(of("1/8"), Key::ArrowUp), of("1/4"));
            assert_eq!(at.step(of("1/8"), Key::ArrowLeft), of("1/8"), "it stays at an end");
        }
    }

    #[test]
    fn a_list_goes_over_its_button_where_there_is_no_room_under_it() {
        let items = Items { names: eq::TYPES, extra: &["Back to flat"], title: Some("Band 2"), curves: true, skip: 0 };
        let low = Rect::from_min_size(pos2(700.0, 560.0), vec2(90.0, 18.0));
        let at = list(&items, low, SCREEN);
        assert!(at.rect.bottom() <= low.top() && SCREEN.contains_rect(at.rect), "{:?}", at.rect);
        assert_eq!(at.lines.len(), eq::TYPES.len() + 1);
        let mut n = 0;
        for _ in 0..20 {
            n = at.step(n, Key::ArrowDown);
        }
        assert_eq!(n, eq::TYPES.len(), "the arrows reach what stands under the names, and stop there");
    }
}
