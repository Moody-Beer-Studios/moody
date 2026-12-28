//! How the controller's window looks: its bar, the controls on their board, its foot.

use super::drawing::{Asking, Kind};
use super::panel::{ControlAt, ControllerLayout, Does, FOOT_H, Held};
use super::*;
use crate::kit::control::{self, Frame, Label, Turn};
use crate::kit::{Icon, State, button, font};
use crate::mixer::Plays;
use crate::scroll::fitted;
use crate::theme::Theme;
use eframe::egui::{Align2, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, epaint::CubicBezierShape, pos2, vec2};

/// The real one is drawn with a ring where it stands this far from the value.
const APART: f64 = 0.012;
const SMALL: f32 = 11.0;

/// The line from a control's name to the pointer that drags it.
pub(super) fn name_line(painter: &Painter, t: &Theme, from: Pos2, to: Pos2) {
    let points = [from, from - vec2(0.0, 60.0), to - vec2(70.0, 0.0), to];
    painter.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
        points,
        false,
        eframe::egui::Color32::TRANSPARENT,
        Stroke::new(2.0, t.accent),
    )));
}

impl App {
    pub(super) fn draw_controller(&self, painter: &Painter, layout: &ControllerLayout, hover: Option<Pos2>) {
        let t = &self.theme;
        painter.rect_filled(layout.zone, 0.0, t.panel);
        self.draw_controller_bar(painter, layout, hover);
        if self.controllers.laying.is_some() {
            control::grid(painter, t, layout.board, layout.step);
        }
        let drawing = self.drawing();
        let pointed = match self.controllers.laying {
            None => self.control_of_pointed().map(|tie| Source::of(tie.control, tie.channel)),
            Some(_) => None,
        };
        // Those chosen are drawn last, over what they pass and with their corner whole.
        let last = |n: usize| self.controllers.laying.as_ref().is_some_and(|l| l.chosen.contains(&n));
        for over in [false, true] {
            for (n, (at, piece)) in layout.controls.iter().zip(&drawing.pieces).enumerate().filter(|(n, _)| last(*n) == over) {
                self.draw_control(painter, layout, n, at, piece, hover, pointed);
            }
        }
        match &self.controllers.held {
            Held::Around { press, at, .. } => {
                let around = Rect::from_two_pos(*press, *at);
                painter.rect_filled(around, 0.0, t.accent.gamma_multiply(0.12));
                painter.rect_stroke(around, 0.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
            }
            // Over the main window the line is drawn there (`name_line_ui`).
            Held::Name { n, at, dragged: true, .. } if self.out.windows => {
                name_line(painter, t, layout.controls[*n].label.center_top(), *at);
            }
            _ => {}
        }
        if drawing.pieces.is_empty() {
            let c = layout.board.center();
            let small = FontId::proportional(12.0);
            painter.text(
                c - vec2(0.0, 18.0),
                Align2::CENTER_CENTER,
                "Touch every control once, row by row",
                font::bold(15.0),
                t.text,
            );
            let lines = ["Turn a knob, press a pad: each is drawn as you touch it.", "Enter starts a new row."];
            for (n, line) in lines.iter().enumerate() {
                painter.text(c + vec2(0.0, 6.0 + 17.0 * n as f32), Align2::CENTER_CENTER, line, small.clone(), t.dim);
            }
        }
        self.draw_controller_foot(painter, layout, hover);
    }

    fn draw_controller_bar(&self, painter: &Painter, layout: &ControllerLayout, hover: Option<Pos2>) {
        let t = &self.theme;
        let drawing = self.drawing();
        let line =
            |y: f32| painter.line_segment([pos2(layout.zone.left(), y), pos2(layout.zone.right(), y)], Stroke::new(1.0, t.line));
        line(layout.state.bottom() - 0.5);
        line(layout.foot.top() + 0.5);
        let there = self.is_connected(&drawing.port);
        let mid = layout.state.center().y;
        control::connected(painter, t, pos2(layout.state.left() + 4.0, mid), there);
        let says = match (there, drawing.port.is_empty()) {
            (true, _) => "connected",
            (false, true) => "nothing heard yet",
            (false, false) => "not connected: play it here",
        };
        let from = layout.state.left() + 14.0;
        let galley = fitted(painter, says, FontId::proportional(SMALL), t.dim, layout.state.right() - from);
        painter.galley(pos2(from, mid - galley.size().y / 2.0), galley, t.dim);
        for (does, label, rect) in &layout.buttons {
            let state = State::hovered(*rect, hover);
            if *does != Does::Names {
                // Laying out is a state of the window: its button is filled while it lasts.
                match *does == Does::Lay && self.controllers.laying.is_some() {
                    true => crate::kit::form::primary(painter, t, *rect, label, true),
                    false => button::text(painter, t, *rect, label, state, self.controller_lit(*does)),
                }
                continue;
            }
            if state != State::Rest {
                painter.rect_filled(*rect, 4.0, t.button_hover);
            }
            let name = fitted(painter, label.as_str(), font::bold(12.0), t.text, rect.width() - 24.0);
            let end = rect.left() + 6.0 + name.size().x;
            painter.galley(pos2(rect.left() + 6.0, mid - name.size().y / 2.0), name, t.text);
            Icon::Down.draw(painter, pos2(end + 9.0, mid), 11.0, t.dim);
        }
    }

    fn draw_controller_foot(&self, painter: &Painter, layout: &ControllerLayout, _hover: Option<Pos2>) {
        let t = &self.theme;
        let (words, ..) = self.controller_foot();
        let tells = self.controllers.waits.is_some()
            || self.controllers.laying.as_ref().is_some_and(|l| !l.chosen.is_empty() || l.asking != Asking::Nothing);
        let ink = if tells { t.text } else { t.dim };
        let galley = fitted(painter, words, FontId::proportional(SMALL), ink, layout.says.width());
        let y = layout.foot.top() + FOOT_H / 2.0 - galley.size().y / 2.0;
        painter.galley(pos2(layout.says.left(), y), galley, ink);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_control(
        &self,
        painter: &Painter,
        layout: &ControllerLayout,
        n: usize,
        at: &ControlAt,
        piece: &Piece,
        hover: Option<Pos2>,
        pointed: Option<Source>,
    ) {
        let t = &self.theme;
        let c = &self.controllers;
        let s = layout.scale();
        let laying = c.laying.as_ref();
        let chosen = laying.is_some_and(|l| l.chosen.contains(&n));
        // Where it is being dragged to.
        let (moved, at, clash) = match &c.held {
            Held::Carry { by, clash, moved: true, .. } if chosen => {
                let by = vec2(by.0 as f32, by.1 as f32) * layout.step;
                (true, moved_by(at, by), *clash)
            }
            Held::Size { n: sized, size, fits, .. } if *sized == n => {
                let rect = Rect::from_min_size(at.rect.min, vec2(size.0 as f32, size.1 as f32) * layout.step);
                (true, ControlAt { rect, ..at.clone() }, !fits)
            }
            _ => (false, at.clone(), false),
        };
        let plays = piece.sends.and_then(|source| self.tied(source)).and_then(|tied| self.control_plays(&tied));
        let waits = piece.sends.is_some() && piece.sends == c.waits.as_ref().map(|w| w.source);
        let under = laying.is_none() && c.over == Some(n) && plays.is_some();
        let lit = under || pointed.is_some_and(|p| piece.kind != Kind::Keys && piece.is(p));
        let frame = match () {
            _ if clash => Some(Frame::Clash),
            _ if chosen => Some(Frame::Chosen),
            _ if laying.is_some() => Some(Frame::Loose),
            _ if waits => Some(Frame::Waits),
            _ if lit => Some(Frame::Lit),
            _ => None,
        };
        if let Some(frame) = frame {
            control::frame(painter, t, at.rect, frame);
        }
        let hover = hover.filter(|_| laying.is_none());
        let state = match &c.held {
            Held::Turn { n: held, .. } if *held == n => State::Press,
            _ => State::hovered(at.control, hover.filter(|p| !at.label.contains(*p))),
        };
        let down = piece.sends.is_some_and(|source| c.down.contains(&source));
        let turn = self.turn_of(piece, plays.as_ref());
        match piece.kind {
            Kind::Knob => control::dial(painter, t, at.control, &turn, state, s),
            Kind::Fader | Kind::Strip => control::groove(painter, t, at.control, &turn, state, s),
            Kind::Pad | Kind::Button => {
                let lit = plays.as_ref().is_some_and(|p| p.on);
                control::pad_ground(painter, t, at.control, &turn, (lit, down), state, s);
            }
            Kind::Keys => self.draw_keys(painter, at.rect, piece, hover, s),
        }
        if at.label.is_positive() {
            let struck = !piece.kind.turns();
            self.draw_control_label(painter, &at, piece, plays.as_ref(), (waits, struck && down), hover, s);
        } else if laying.is_some() {
            // Keys and the pitch bend have no lines: laid out they say what they are.
            if piece.kind != Kind::Keys {
                let foot = pos2(at.rect.center().x, at.rect.bottom() - 10.0 * s);
                painter.text(foot, Align2::CENTER_CENTER, "Bend", FontId::proportional(9.5 * s), t.dim);
            }
        }
        if chosen && laying.is_some_and(|l| l.one() == Some(n)) && !(moved && matches!(c.held, Held::Carry { .. })) {
            control::size_corner(painter, t, at.rect);
        }
    }

    /// Where a control stands, the ring of the real one, and its colour.
    fn turn_of(&self, piece: &Piece, plays: Option<&Plays>) -> Turn {
        let at = self.stands_drawn(piece);
        let real = piece.sends.and_then(|source| self.tied(source)).and_then(|tied| self.control_stands(&tied));
        let waits = plays.is_some_and(|p| p.bar) && self.controllers.laying.is_none();
        Turn {
            at: at as f32,
            ring: real.filter(|real| waits && (real - at).abs() > APART).map(|real| real as f32),
            colour: plays.map(|p| p.colour.unwrap_or(self.theme.accent)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_control_label(
        &self,
        painter: &Painter,
        at: &ControlAt,
        piece: &Piece,
        plays: Option<&Plays>,
        (waits, down): (bool, bool),
        hover: Option<Pos2>,
        s: f32,
    ) {
        let t = &self.theme;
        let hot = self.controllers.hot.is_some_and(|(source, _)| piece.sends == Some(source));
        let over = hover.is_some_and(|p| at.rect.contains(p));
        let effect;
        let runs = piece.sends.filter(|_| plays.is_none()).and_then(|source| self.action_drawn(source));
        let runs = runs.map(|bind| self.runs_text(&bind.action, &bind.args));
        let label = match plays {
            Some(plays) => {
                effect = match (hot && !down, plays.more) {
                    (true, _) => plays.value.clone(),
                    (_, 0) => plays.effect.clone(),
                    (_, more) => format!("{} +{more}", plays.effect),
                };
                Label { name: &plays.name, under: &effect, moves: hot && !down, free: false }
            }
            None if self.controllers.laying.is_some() => {
                effect = if piece.sends.is_none() { "?".into() } else { at.says.clone() };
                Label { under: &effect, ..Label::default() }
            }
            None if waits => Label { name: "waits", free: true, ..Label::default() },
            // An action, not a value of an effect.
            None if runs.is_some() => Label { name: runs.as_deref().unwrap_or_default(), under: "Moody", ..Label::default() },
            // Free ones say so under the pointer, and all of them while one waits.
            None if over || self.controllers.waits.is_some() => Label { name: "tie…", free: true, ..Label::default() },
            None if at.says == "CC 1" => Label { name: "Mod", free: true, ..Label::default() },
            None => return,
        };
        control::label(painter, t, at.label, &label, (down, State::hovered(at.label, hover)), s);
    }

    fn draw_keys(&self, painter: &Painter, rect: Rect, piece: &Piece, hover: Option<Pos2>, s: f32) {
        let t = &self.theme;
        let channel = piece.sends.map_or(1, |source| source.channel);
        let keys = control::keys(rect, keys_from(piece, self.controllers.octave), piece.keys, s);
        let over = hover.and_then(|p| control::key_at(&keys, p));
        for (note, at) in &keys {
            let down = self.controllers.down.contains(&Source { sends: Sends::Note(*note), channel });
            let name = if note % 12 == 0 { crate::editor::pitch_name(*note) } else { String::new() };
            control::key(painter, t, *at, control::is_black(*note), down, &name, s);
            if over == Some(*note) && !down {
                painter.rect_filled(*at, 0.0, t.accent.gamma_multiply(0.16));
            }
        }
    }
}

fn moved_by(at: &ControlAt, by: eframe::egui::Vec2) -> ControlAt {
    let label = if at.label.is_positive() { at.label.translate(by) } else { at.label };
    ControlAt { rect: at.rect.translate(by), control: at.control.translate(by), label, ..at.clone() }
}
