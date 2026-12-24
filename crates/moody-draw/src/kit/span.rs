//! Rows of two values (the design page's `fxpanels`): a bar with an end for each, the cuts
//! about what is let through, and a time that is a note of the tempo or its own, with a
//! button for either after its name. What the values are is the zone's to say
//! (`fxview/pair.rs` for a built-in's).

use super::param::{self, BAR_H, BAR_TOP, LINE};
use super::state::State;
use super::{Icon, button, pick};
use crate::theme::Theme;
use egui::{Align2, FontId, Painter, Pos2, Rect, Stroke, pos2, vec2};

/// An end's dot, and the edge of the panel's colour that parts it from the bar.
const DOT_R: f32 = 4.5;
const DOT_EDGE: f32 = 1.5;
/// The two buttons after a time's name.
const NOTE_W: f32 = 18.0;
const OWN_W: f32 = 24.0;
const SWITCH_H: f32 = 17.0;

/// What a bar with two ends shows; its places run from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Span<'a> {
    pub name: &'a str,
    /// Its values in words, or `None` while one is typed.
    pub value: Option<&'a str>,
    pub from: f32,
    /// None where only the low end can be moved.
    pub to: Option<f32>,
    pub home: (f32, Option<f32>),
    /// Which ends the pointer takes, or holds.
    pub lit: (bool, bool),
}

/// A bar with two ends in `rect`, `param::HEIGHT` high: filled between them.
pub fn row(painter: &Painter, t: &Theme, rect: Rect, span: &Span, state: State) {
    let ink = param::head(painter, t, rect, span.name, span.value, state);
    let bar = Rect::from_min_size(pos2(rect.left(), rect.top() + BAR_TOP), vec2(rect.width(), BAR_H));
    painter.rect_filled(bar, BAR_H * 0.5, t.groove);
    let x = |at: f32| bar.left() + bar.width() * at.clamp(0.0, 1.0);
    let (from, to) = (x(span.from), x(span.to.unwrap_or(1.0)));
    let let_through = Rect::from_min_max(pos2(from, bar.top()), pos2(to, bar.bottom()));
    painter.with_clip_rect(let_through.intersect(painter.clip_rect())).rect_filled(bar, BAR_H * 0.5, ink);
    for home in [Some(span.home.0), span.home.1].into_iter().flatten().map(x) {
        painter.line_segment([pos2(home, bar.top() - 2.0), pos2(home, bar.bottom() + 2.0)], Stroke::new(1.0, t.faint));
    }
    for (end, lit) in [(Some(from), span.lit.0), (span.to.map(x), span.lit.1)] {
        let Some(end) = end else { continue };
        let at = pos2(end, bar.center().y);
        painter.circle_filled(at, DOT_R + DOT_EDGE, if state == State::Rest { t.panel } else { t.button_hover });
        painter.circle_filled(at, DOT_R, if lit { t.accent } else { t.text });
    }
}

/// Where the parts of a time's row are: the two buttons, and what is right of them, where a
/// note opens its list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeParts {
    pub note: Rect,
    pub own: Rect,
    pub rest: Rect,
}

pub fn time_parts(row: Rect, title: &str) -> TimeParts {
    let left = row.left() + pick::about_width(title, param::NAME_FONT) + 8.0;
    let button = |x: f32, w: f32| Rect::from_min_size(pos2(x, row.top() + LINE - SWITCH_H * 0.5), vec2(w, SWITCH_H));
    let (note, own) = (button(left, NOTE_W), button(left + NOTE_W + 1.0, OWN_W));
    TimeParts { note, own, rest: Rect::from_min_max(pos2(own.right() + 2.0, row.top()), row.max) }
}

/// What a time's row shows.
#[derive(Clone, Copy, Debug)]
pub struct Time<'a> {
    pub name: &'a str,
    /// What its own is in: "ms", or "Hz" for a rate.
    pub unit: &'a str,
    pub shows: Shows<'a>,
}

#[derive(Clone, Copy, Debug)]
pub enum Shows<'a> {
    /// A note, how long it is at the tempo there, and whether its list is open.
    Note { note: &'a str, is: &'a str, open: bool },
    /// Its own, as any value's row.
    Own { value: Option<&'a str>, at: f32, home: f32 },
}

/// A time in `rect`, `param::HEIGHT` high. `hover` is where the pointer is.
pub fn time(painter: &Painter, t: &Theme, rect: Rect, time: &Time, state: State, hover: Option<Pos2>) {
    let parts = time_parts(rect, time.name);
    let hover = hover.filter(|p| rect.contains(*p));
    let synced = match time.shows {
        Shows::Own { value, at, home } => {
            param::row(painter, t, rect, &param::Param { name: time.name, value, at, home, steps: None }, state);
            false
        }
        Shows::Note { note, is, open } => {
            let ink = if hover.is_some() || open { t.text } else { t.dim };
            param::name(painter, rect, time.name, parts.note.left(), ink);
            let drop = pick::drop_rect(rect, note);
            let over = hover.is_some_and(|p| parts.rest.contains(p)) || open;
            pick::drop_button(painter, t, drop, note, if over { State::Hover } else { State::Rest }, open);
            let font = FontId::monospace(9.5);
            let said = painter.layout_no_wrap(is.to_string(), font, t.dim);
            if drop.left() - 5.0 - said.size().x > parts.own.right() + 3.0 {
                let at = pos2(drop.left() - 5.0 - said.size().x, rect.top() + LINE - said.size().y * 0.5);
                painter.galley(at, said, t.dim);
            }
            true
        }
    };
    let look = |r: Rect, on: bool| t.text_button(State::hovered(r, hover), on.then_some(t.accent));
    let note = look(parts.note, synced);
    painter.rect_filled(parts.note, button::TEXT_BUTTON_R, note.fill);
    Icon::Note.draw(painter, parts.note.center(), 11.0, note.ink);
    let own = look(parts.own, !synced);
    painter.rect_filled(parts.own, button::TEXT_BUTTON_R, own.fill);
    painter.text(parts.own.center(), Align2::CENTER_CENTER, time.unit, FontId::proportional(9.5), own.ink);
}
