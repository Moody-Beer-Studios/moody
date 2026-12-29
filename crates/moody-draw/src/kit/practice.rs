//! Practising a section (the design page, section `practice`): the card its settings are on,
//! under the loop's button, and the bar over the foot of the lanes while it goes on.

use super::font::bold;
use super::state::{Look, State};
use super::{button, menu};
use crate::theme::Theme;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

const FONT: f32 = 12.0;
const MONO: f32 = 11.0;

/// The card's width, the room inside its edge, and its lines.
pub const CARD_W: f32 = 292.0;
const PAD: f32 = 14.0;
const TITLE_H: f32 = 26.0;
const TITLE_FONT: f32 = 13.0;
const ROW_H: f32 = 32.0;
/// Where a line's control begins.
const CONTROL_X: f32 = 80.0;
const CONTROL_H: f32 = 24.0;
const CONTROL_R: f32 = 5.0;
const STEP_BUTTON: f32 = 22.0;
const STEP_VALUE: f32 = 46.0;
/// Room for the summary: two lines, or three of a long one.
const SUM_H: f32 = 52.0;
const SUM_GAP: f32 = 8.0;
const GO_H: f32 = 30.0;
const GO_R: f32 = 6.0;
/// What is left of a line that has nothing to say now.
const OFF: f32 = 0.4;

/// The bars that can be counted in on the card, and their words.
pub const COUNTS: [&str; 3] = ["Off", "1 bar", "2 bars"];
const COUNT_W: [f32; 3] = [38.0, 46.0, 52.0];

/// A line with a value that goes up and down.
pub struct StepRow<'a> {
    pub title: &'a str,
    pub value: &'a str,
    pub note: &'a str,
    /// Whether it has anything to do now.
    pub works: bool,
}

/// What the card says.
pub struct Card<'a> {
    pub title: &'a str,
    pub what: &'a str,
    /// Which of `COUNTS` is chosen, when it is one of them.
    pub count_in: Option<usize>,
    pub steps: [StepRow<'a>; 4],
    pub sum: &'a str,
    pub go: &'a str,
    pub can: bool,
}

/// Where the parts of the card are.
#[derive(Clone, Debug, PartialEq)]
pub struct CardLayout {
    pub rect: Rect,
    pub counts: [Rect; 3],
    /// The − and the + of each line.
    pub steps: [[Rect; 2]; 4],
    pub go: Rect,
}

/// How high the card is.
pub const CARD_H: f32 = PAD * 2.0 - 2.0 + TITLE_H + 5.0 * ROW_H + SUM_GAP + SUM_H + GO_H;

fn row(card: Rect, n: usize) -> Rect {
    let top = card.top() + PAD - 2.0 + TITLE_H + n as f32 * ROW_H;
    Rect::from_min_size(pos2(card.left() + PAD, top), vec2(card.width() - 2.0 * PAD, ROW_H))
}

fn step_box(row: Rect) -> Rect {
    let size = vec2(2.0 * STEP_BUTTON + STEP_VALUE, CONTROL_H);
    Rect::from_min_size(pos2(row.left() + CONTROL_X, row.center().y - CONTROL_H * 0.5), size)
}

/// The card laid out from its top left corner.
pub fn lay_card(at: Pos2) -> CardLayout {
    let rect = Rect::from_min_size(at, vec2(CARD_W, CARD_H));
    let first = row(rect, 0);
    let mut x = first.left() + CONTROL_X + 2.0;
    let counts = COUNT_W.map(|w| {
        let r = Rect::from_min_size(pos2(x, first.center().y - 10.0), vec2(w, 20.0));
        x = r.right();
        r
    });
    let steps = [1, 2, 3, 4].map(|n| {
        let r = step_box(row(rect, n));
        [r.with_max_x(r.left() + STEP_BUTTON), r.with_min_x(r.right() - STEP_BUTTON)]
    });
    let go = Rect::from_min_max(pos2(rect.left() + PAD, rect.bottom() - PAD - GO_H), rect.max - Vec2::splat(PAD));
    CardLayout { rect, counts, steps, go }
}

/// The − or the + of a value: drawn, so that both are as heavy as each other.
fn sign(painter: &Painter, at: Pos2, plus: bool, ink: Color32) {
    let stroke = Stroke::new(1.4, ink);
    painter.line_segment([at - vec2(4.0, 0.0), at + vec2(4.0, 0.0)], stroke);
    if plus {
        painter.line_segment([at - vec2(0.0, 4.0), at + vec2(0.0, 4.0)], stroke);
    }
}

pub fn card(painter: &Painter, t: &Theme, at: &CardLayout, card: &Card, over: Option<Pos2>) {
    menu::frame(painter, t, at.rect);
    let title = pos2(at.rect.left() + PAD, at.rect.top() + PAD - 2.0 + 8.0);
    painter.text(title, Align2::LEFT_CENTER, card.title, bold(TITLE_FONT), t.text);
    let right = pos2(at.rect.right() - PAD, title.y);
    painter.text(right, Align2::RIGHT_CENTER, card.what, FontId::monospace(MONO), t.dim);

    let name = |painter: &Painter, n: usize, text: &str| {
        let row = row(at.rect, n);
        painter.text(row.left_center(), Align2::LEFT_CENTER, text, FontId::proportional(FONT), t.dim);
    };
    name(painter, 0, "Count in");
    painter.rect_filled(at.counts[0].union(at.counts[2]).expand(2.0), CONTROL_R, t.groove);
    for (n, (r, word)) in at.counts.iter().zip(COUNTS).enumerate() {
        let (on, lifted) = (card.count_in == Some(n), over.is_some_and(|p| r.contains(p)));
        if on {
            painter.rect_filled(*r, 4.0, t.button);
        }
        let font = if on { bold(FONT) } else { FontId::proportional(FONT) };
        painter.text(r.center(), Align2::CENTER_CENTER, word, font, if on || lifted { t.text } else { t.dim });
    }
    for (n, (step, buttons)) in card.steps.iter().zip(&at.steps).enumerate() {
        let mut painter = painter.clone();
        if !step.works {
            painter.multiply_opacity(OFF);
        }
        name(&painter, n + 1, step.title);
        let r = buttons[0].union(buttons[1]);
        painter.rect_filled(r, CONTROL_R, t.groove);
        for (plus, b) in [(false, buttons[0]), (true, buttons[1])] {
            let lifted = step.works && over.is_some_and(|p| b.contains(p));
            if lifted {
                painter.rect_filled(b, CONTROL_R, t.button);
            }
            sign(&painter, b.center(), plus, if lifted { t.text } else { t.dim });
        }
        painter.text(r.center(), Align2::CENTER_CENTER, step.value, FontId::monospace(FONT), t.text);
        painter.text(pos2(r.right() + 10.0, r.center().y), Align2::LEFT_CENTER, step.note, FontId::monospace(MONO), t.dim);
    }
    let sum = painter.layout(card.sum.to_owned(), FontId::proportional(FONT), t.dim, at.go.width());
    painter.galley(pos2(at.go.left(), row(at.rect, 4).bottom() + SUM_GAP), sum, t.dim);
    let (fill, ink) = if card.can { (t.accent, t.bg) } else { (t.line, t.faint) };
    painter.rect_filled(at.go, GO_R, fill);
    painter.text(at.go.center(), Align2::CENTER_CENTER, card.go, bold(FONT), ink);
}

/// The bar's height, its distance from the foot of the lanes, and its corner.
pub const BAR_H: f32 = 40.0;
pub const BAR_MARGIN: f32 = 12.0;
const BAR_R: f32 = 9.0;
const BAR_LEAD: f32 = 14.0;
const BAR_END: f32 = 7.0;
const BAR_GAP: f32 = 14.0;
const SPEED_FONT: f32 = 15.0;
const BUTTON_H: f32 = 26.0;
const BUTTON_PAD: f32 = 9.0;
const BUTTON_R: f32 = 6.0;
const BUTTON_GAP: f32 = 5.0;
/// A pass's dot, the gap to the next, and the most that are drawn.
const PIP: f32 = 7.0;
const PIP_GAP: f32 = 4.0;
pub const PIPS: u32 = 8;

/// What the bar says.
pub struct Bar<'a> {
    pub what: &'a str,
    pub speed: &'a str,
    pub bpm: &'a str,
    /// Which pass it is of how many before the next speed.
    pub passes: Option<(u32, u32)>,
    /// What comes next, or how many times it went round.
    pub next: &'a str,
    pub held: bool,
}

/// Where the parts of the bar are.
#[derive(Clone, Debug, PartialEq)]
pub struct BarLayout {
    pub rect: Rect,
    /// What it says, in turn: the bars, the speed, its tempo, the passes, what is next.
    says: [Rect; 5],
    pub slower: Rect,
    pub faster: Rect,
    pub hold: Rect,
    pub stop: Rect,
}

impl BarLayout {
    /// The dots of the passes, and what comes after them.
    pub fn passes(&self) -> Rect {
        self.says[3].union(self.says[4])
    }
}

fn width(painter: &Painter, text: &str, font: FontId) -> f32 {
    painter.layout_no_wrap(text.to_owned(), font, Color32::WHITE).size().x
}

/// The bar laid out with its middle at `x` and its foot at `bottom`.
pub fn lay_bar(painter: &Painter, bar: &Bar, x: f32, bottom: f32) -> BarLayout {
    let mono = |text: &str| width(painter, text, FontId::monospace(MONO));
    let pips = bar.passes.map_or(0.0, |(_, of)| of.min(PIPS) as f32 * (PIP + PIP_GAP) - PIP_GAP);
    // The room of 100% and of a wide "then", so that the buttons stay under the pointer.
    let speed = width(painter, "100%", bold(SPEED_FONT)).max(width(painter, bar.speed, bold(SPEED_FONT)));
    let next = mono("then 100%").max(mono(bar.next));
    let says = [mono(bar.what), speed, mono("100 bpm").max(mono(bar.bpm)), pips, next];
    let word = |w: &str| width(painter, w, bold(FONT)) + 2.0 * BUTTON_PAD;
    let buttons = [BUTTON_H, BUTTON_H, word("Hold"), word("Stop")];
    let shown = says.iter().filter(|w| **w > 0.0).count() as f32;
    let whole = BAR_LEAD + says.iter().sum::<f32>() + shown * BAR_GAP + buttons.iter().sum::<f32>() + 3.0 * BUTTON_GAP + BAR_END;
    let rect = Rect::from_min_size(pos2((x - whole * 0.5).round(), bottom - BAR_H), vec2(whole.ceil(), BAR_H));
    let mut x = rect.left() + BAR_LEAD;
    let says = says.map(|w| {
        let r = Rect::from_min_size(pos2(x, rect.top()), vec2(w, BAR_H));
        x += if w > 0.0 { w + BAR_GAP } else { 0.0 };
        r
    });
    let [slower, faster, hold, stop] = buttons.map(|w| {
        let r = Rect::from_min_size(pos2(x, rect.center().y - BUTTON_H * 0.5), vec2(w, BUTTON_H));
        x = r.right() + BUTTON_GAP;
        r
    });
    BarLayout { rect, says, slower, faster, hold, stop }
}

pub fn bar(painter: &Painter, t: &Theme, at: &BarLayout, bar: &Bar, over: Option<Pos2>) {
    painter.add(menu::SHADOW.as_shape(at.rect, BAR_R));
    painter.rect(at.rect, BAR_R, t.panel, Stroke::new(1.0, t.accent), StrokeKind::Inside);
    let [what, speed, bpm, pips, next] = at.says;
    let small = |r: Rect, text: &str| painter.text(r.left_center(), Align2::LEFT_CENTER, text, FontId::monospace(MONO), t.dim);
    small(what, bar.what);
    painter.text(speed.left_center(), Align2::LEFT_CENTER, bar.speed, bold(SPEED_FONT), t.text);
    small(bpm, bar.bpm);
    if let Some((pass, of)) = bar.passes {
        for n in 0..of.min(PIPS) {
            let c = pos2(pips.left() + PIP * 0.5 + n as f32 * (PIP + PIP_GAP), pips.center().y);
            painter.add(match n <= pass {
                true => Shape::circle_filled(c, PIP * 0.5, t.accent),
                false => Shape::circle_stroke(c, PIP * 0.5 - 0.75, Stroke::new(1.5, t.dim)),
            });
        }
    }
    small(next, bar.next);
    let look = |r: Rect, on: bool| {
        let state = State::hovered(r, over);
        match (on, state) {
            (true, _) => Look::new(t.accent, t.bg),
            (false, State::Hover | State::Press) => Look::new(t.line, t.text),
            _ => Look::new(t.button, t.text),
        }
    };
    for (plus, r) in [(false, at.slower), (true, at.faster)] {
        let look = look(r, false);
        painter.rect_filled(r, BUTTON_R, look.fill);
        sign(painter, r.center(), plus, look.ink);
    }
    for (r, word, on) in [(at.hold, "Hold", bar.held), (at.stop, "Stop", false)] {
        let look = look(r, on);
        painter.rect_filled(r, BUTTON_R, look.fill);
        let font = if on { bold(FONT) } else { FontId::proportional(FONT) };
        painter.text(r.center(), Align2::CENTER_CENTER, word, font, look.ink);
    }
}

/// The edge of the loop's button while a section is practised, over its icon in the accent.
pub fn loop_edge(painter: &Painter, t: &Theme, rect: Rect) {
    button::edge(painter, rect, button::ICON_BUTTON_R, t.accent);
}
