//! The Headphone mixes window (the design page's `cues`), a task's window of its own: what
//! each musician hears. A column for the main mix, which is the tracks' own faders, and one a
//! mix: where its headphones are, how loud it is, and a level a track. A level in a mix is the
//! main mix's, grey, until it is moved there; then it is the mix's own, in the accent. In a
//! folder a track is heard through the folder, so there a mix can only add to it.
//!
//! What plays is the engine's (`moody_engine::plan::PlanCue`), and every change a step of the
//! session (`moody_core`'s `cue.*`). Which mix is listened to is neither the project's nor
//! this machine's: it is over when Moody closes.

use crate::app::App;
use crate::context::{TICK, Target};
use crate::field::{TextField, Typed};
use crate::finer::Finer;
use crate::gestures::cues as places;
use crate::gestures::{Kind, Place, SHIFT};
use crate::kit::level::{self, Stands};
use crate::kit::{State, button, pick};
use crate::menu::MenuItem;
use crate::panel::{DoubleClick, Lower};
use crate::pointer::Pointer;
use eframe::egui::{self, Align2, CursorIcon, FontId, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use moody_model::{AutoOwner, AutoTarget, Cue, CueId, Output, Parent, Track, TrackId};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Shows and hides the window.
pub(crate) const TOGGLE: &str = "view.headphone_mixes";
/// Hears a mix in the main mix's place, or with no mix the main mix again.
pub(crate) const HEAR: &str = "monitor.hear_cue";
/// The menu's Rename: typed where the name stands.
pub(crate) const NAME: &str = "cue.type_name";

const TITLES_W: f32 = 158.0;
const MAIN_W: f32 = 128.0;
const MIX_W: f32 = 172.0;
const ADD_W: f32 = 112.0;
const PAD: f32 = 10.0;
const GAP: f32 = 6.0;
const NAME_H: f32 = 20.0;
const LINE_H: f32 = 22.0;
const LEVEL_H: f32 = 18.0;
const HEAD_H: f32 = 2.0 * PAD + NAME_H + 2.0 * LINE_H + LEVEL_H + 3.0 * GAP;
const ROW_H: f32 = 28.0;
const FOOT_H: f32 = 32.0;
const DOT_W: f32 = 12.0;
/// How far a track in a folder stands in.
const INDENT: f32 = 17.0;
/// Two mixes and the room to add one; the least shows one.
pub(crate) const SIZE: Vec2 = vec2(TITLES_W + MAIN_W + 2.0 * MIX_W + ADD_W, 436.0);
pub(crate) const LEAST: Vec2 = vec2(TITLES_W + MAIN_W + MIX_W, 260.0);

/// A level of the window: a track's in the main mix (no mix), a mix's own (no track), or a
/// track's in a mix.
type Which = (Option<CueId>, Option<TrackId>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    which: Which,
    at: Pos2,
    orig: f64,
    span: f32,
}

#[derive(Default)]
pub(crate) struct CueWindow {
    /// Sideways over the mixes and down the tracks.
    scroll: Vec2,
    /// The folders opened or closed by hand.
    open: HashMap<TrackId, bool>,
    held: Option<Held>,
    finer: Finer,
    click: DoubleClick<Which>,
    name_click: DoubleClick<CueId>,
    /// The mix whose name is being typed.
    pub(crate) naming: Option<(CueId, TextField)>,
}

/// The head of a mix's column.
#[derive(Clone, Debug)]
pub struct CueHead {
    pub cue: CueId,
    pub rect: Rect,
    pub name: Rect,
    pub output: Rect,
    pub level: Rect,
    pub listen: Rect,
    pub mute: Rect,
}

/// A track's level in a mix: its dot, nowhere where it has nothing to leave out, and the level.
#[derive(Clone, Debug)]
pub struct CueCell {
    pub cue: CueId,
    pub dot: Option<Rect>,
    pub level: Rect,
}

#[derive(Clone, Debug)]
pub struct CueRow {
    pub track: TrackId,
    pub depth: usize,
    pub rect: Rect,
    /// A folder's triangle.
    pub fold: Option<Rect>,
    pub main: Rect,
    pub cells: Vec<CueCell>,
}

/// Where the window's parts are, for drawing, the pointer, and tests.
#[derive(Clone, Debug)]
pub struct CueLayout {
    pub zone: Rect,
    /// Where the mixes' columns are seen, and the tracks' rows.
    pub mixes: Rect,
    pub body: Rect,
    pub heads: Vec<CueHead>,
    /// Those in sight, top to bottom, the first and the last maybe in part.
    pub rows: Vec<CueRow>,
    pub add: Rect,
    pub foot: Rect,
    /// How wide all mixes are and how high all tracks.
    all: Vec2,
}

impl CueLayout {
    pub fn head(&self, cue: CueId) -> Option<&CueHead> {
        self.heads.iter().find(|head| head.cue == cue)
    }

    pub fn row(&self, track: TrackId) -> Option<&CueRow> {
        self.rows.iter().find(|row| row.track == track)
    }

    pub fn cell(&self, cue: CueId, track: TrackId) -> Option<&CueCell> {
        self.row(track)?.cells.iter().find(|cell| cell.cue == cue)
    }

    /// What is at `p`: the place of the table and the mix and track it is of.
    fn at(&self, p: Pos2) -> (Place, Which) {
        let rest = (places::CUE_REST, (None, None));
        if self.body.contains(p) {
            let Some(row) = self.rows.iter().find(|row| row.rect.contains(p)) else { return rest };
            let track = Some(row.track);
            if row.fold.is_some_and(|r| r.contains(p)) {
                return (places::CUE_FOLD, (None, track));
            }
            if row.main.contains(p) {
                return (places::CUE_MAIN, (None, track));
            }
            for cell in row.cells.iter().filter(|_| self.mixes.contains(p)) {
                if cell.dot.is_some_and(|r| r.contains(p)) {
                    return (places::CUE_DOT, (Some(cell.cue), track));
                }
                if cell.level.contains(p) {
                    return (places::CUE_LEVEL, (Some(cell.cue), track));
                }
            }
            return rest;
        }
        if !self.mixes.contains(p) {
            return rest;
        }
        if self.add.contains(p) {
            return (places::CUE_ADD, (None, None));
        }
        let Some(head) = self.heads.iter().find(|head| head.rect.contains(p)) else { return rest };
        let place = match () {
            _ if head.name.contains(p) => places::CUE_NAME,
            _ if head.output.contains(p) => places::CUE_OUTPUT,
            _ if head.level.contains(p) => places::CUE_GAIN,
            _ if head.listen.contains(p) => places::CUE_LISTEN,
            _ if head.mute.contains(p) => places::CUE_MUTE,
            _ => places::CUE_HEAD,
        };
        (place, (Some(head.cue), None))
    }
}

/// A mix as a sentence names it: "Drummer’s mix", but "Mix 2".
fn whose(cue: &Cue) -> String {
    if cue.name.starts_with("Mix ") { cue.name.clone() } else { format!("{}’s mix", cue.name) }
}

fn outputs(output: Output) -> String {
    format!("{} {}", if output.count == 1 { "Output" } else { "Outputs" }, output.label())
}

impl App {
    /// Where the window's parts are, while it is shown.
    pub fn cue_layout(&self) -> Option<CueLayout> {
        self.shown_zone(Lower::Cues).map(|zone| self.cue_layout_in(zone))
    }

    /// The mix heard in the main mix's place.
    pub fn heard_cue(&self) -> Option<CueId> {
        self.engine.heard_cue()
    }

    fn cues(&self) -> &[Cue] {
        &self.session.project().props.cues
    }

    fn cue(&self, id: CueId) -> Option<&Cue> {
        self.cues().iter().find(|cue| cue.id == id)
    }

    /// The tracks as the window lists them, each with how deep it is, whether it is a folder,
    /// and whether that is open: the one opened by hand, or one with a level inside it.
    fn cue_tracks(&self) -> Vec<(&Track, usize, Option<bool>)> {
        fn own(track: &Track, cues: &[Cue]) -> bool {
            track.children.iter().any(|t| cues.iter().any(|cue| cue.level(t.id).is_some()) || own(t, cues))
        }
        fn list<'a>(app: &'a App, tracks: &'a [Track], depth: usize, into: &mut Vec<(&'a Track, usize, Option<bool>)>) {
            for track in tracks {
                let folder = !track.children.is_empty();
                let open = folder && app.cue_window.open.get(&track.id).copied().unwrap_or_else(|| own(track, app.cues()));
                into.push((track, depth, folder.then_some(open)));
                if open {
                    list(app, &track.children, depth + 1, into);
                }
            }
        }
        let mut tracks = Vec::new();
        list(self, &self.session.project().tracks, 0, &mut tracks);
        tracks
    }

    fn cue_layout_in(&self, zone: Rect) -> CueLayout {
        let foot = Rect::from_min_max(pos2(zone.left(), zone.bottom() - FOOT_H), zone.max);
        let body =
            Rect::from_min_max(pos2(zone.left(), zone.top() + HEAD_H), pos2(zone.right(), foot.top().max(zone.top() + HEAD_H)));
        let mixes = Rect::from_min_max(pos2(zone.left() + TITLES_W + MAIN_W, zone.top()), pos2(zone.right(), body.bottom()));
        let scroll = self.cue_window.scroll;
        let column = |n: usize| mixes.left() + n as f32 * MIX_W - scroll.x;
        let heads = (self.cues().iter().enumerate())
            .map(|(n, cue)| {
                let rect = Rect::from_min_size(pos2(column(n), zone.top()), vec2(MIX_W, HEAD_H));
                let mut y = rect.top() + PAD;
                let mut line = |h: f32| {
                    y += h + GAP;
                    Rect::from_min_max(pos2(rect.left() + PAD, y - h - GAP), pos2(rect.right() - 8.0, y - GAP))
                };
                let (name, output, level, buttons) = (line(NAME_H), line(LINE_H), line(LEVEL_H), line(LINE_H));
                let middle = buttons.center().x;
                let (listen, mute) = (buttons.with_max_x(middle - 2.0), buttons.with_min_x(middle + 2.0));
                CueHead { cue: cue.id, rect, name, output, level, listen, mute }
            })
            .collect::<Vec<_>>();
        let add = Rect::from_min_size(pos2(column(heads.len()) + PAD, zone.top() + PAD), vec2(ADD_W - 2.0 * PAD, LINE_H));
        let tracks = self.cue_tracks();
        let all = vec2(heads.len() as f32 * MIX_W + ADD_W, tracks.len() as f32 * ROW_H + 10.0);
        let rows = (tracks.into_iter().enumerate())
            .map(|(n, (track, depth, folder))| {
                let top = body.top() + 4.0 + n as f32 * ROW_H - scroll.y;
                let rect = Rect::from_min_size(pos2(zone.left(), top), vec2(zone.width(), ROW_H));
                let level = |left: f32, right: f32| {
                    Rect::from_center_size(pos2((left + right) / 2.0, rect.center().y), vec2(right - left, LEVEL_H))
                };
                let fold = folder.map(|_| level(zone.left() + TITLES_W - 24.0, zone.left() + TITLES_W - 6.0));
                let main = level(zone.left() + TITLES_W + PAD, mixes.left() - 8.0);
                let cells = (self.cues().iter().enumerate())
                    .map(|(n, cue)| {
                        let left = column(n) + PAD;
                        let dot = self.stands(cue, track.id).0 != Stands::Nothing;
                        let dot = dot.then(|| level(left - 2.0, left + DOT_W));
                        CueCell { cue: cue.id, dot, level: level(left + DOT_W + 5.0, column(n) + MIX_W - 8.0) }
                    })
                    .collect();
                CueRow { track: track.id, depth, rect, fold, main, cells }
            })
            .filter(|row| row.rect.intersects(body))
            .collect();
        CueLayout { zone, mixes, body, heads, rows, add, foot, all }
    }

    /// The track's own volume, as its header has it now.
    fn main_level(&self, track: TrackId) -> f64 {
        self.shown_value(AutoOwner::Track(track), &AutoTarget::Gain).unwrap_or(0.0)
    }

    /// Where `track`'s level in `cue` comes from, and what it is.
    fn stands(&self, cue: &Cue, track: TrackId) -> (Stands, f64) {
        let project = self.session.project();
        let inside = matches!(project.slot_of(track).map(|slot| slot.parent), Some(Parent::Track(_)));
        let aside = project.track(track).is_some_and(|t| t.props.output.is_some());
        let own = cue.level(track);
        match (own.and_then(|l| l.gain_db), own.is_some_and(|l| l.off)) {
            // One with outputs of its own is not in the main mix: there is nothing to follow.
            (None, _) if inside || aside => (Stands::Nothing, level::db_at(0.0)),
            (db, true) => (Stands::Out, db.unwrap_or_else(|| self.main_level(track))),
            (Some(db), _) => (if inside { Stands::Added } else { Stands::Own }, db),
            (None, _) => (Stands::Follows, self.main_level(track)),
        }
    }

    /// Whether the device has the outputs of `cue`; so it is held to while there is none.
    fn cue_is_there(&self, cue: &Cue) -> bool {
        moody_engine::has_output(cue.output, self.engine.channels())
    }

    /// The mixes that are silent because the device does not have their outputs, in one line.
    pub fn cues_not_there(&self) -> Option<String> {
        let (channels, device) = (self.engine.channels()?, self.engine.device()?);
        let gone: Vec<&Cue> = self.cues().iter().filter(|cue| !cue.mute && !self.cue_is_there(cue)).collect();
        match gone[..] {
            [] => None,
            [cue] => Some(format!(
                "{} is silent: {} are not on {device}, which has {channels}",
                whose(cue),
                outputs(cue.output).to_lowercase()
            )),
            _ => Some(format!("{} headphone mixes are silent: {device} has {channels} outputs", gone.len())),
        }
    }

    /// *Phones* among the monitor's buttons: whether a mix is listened to, whether one is
    /// silent for want of its outputs, and what its tip says.
    pub(crate) fn phones_button(&self) -> (bool, bool, String) {
        let gone = self.cues_not_there();
        let says = match (self.heard_cue().and_then(|id| self.cue(id)), &gone) {
            (Some(cue), _) => format!("You hear {}", whose(cue)),
            (None, Some(why)) => why.clone(),
            (None, None) => "What each musician hears in their headphones".into(),
        };
        (self.heard_cue().is_some(), gone.is_some(), says)
    }

    /// Ends the listening to a mix that is gone, by its removal or an undo.
    pub(crate) fn follow_heard_cue(&mut self) {
        if self.heard_cue().is_some_and(|id| self.cue(id).is_none()) {
            self.engine.hear_cue(None);
        }
    }

    /// `monitor.hear_cue`: the mix by its id or name, none for the main mix.
    pub(crate) fn hear_cue(&mut self, mix: &str) {
        let mix = mix.trim();
        let found = self.cues().iter().find(|cue| cue.id.to_string() == mix || cue.name.eq_ignore_ascii_case(mix));
        let (id, says) = match found {
            Some(cue) => (Some(cue.id), format!("You hear {}; the others hear what they heard", whose(cue))),
            None if mix.is_empty() => (None, "You hear the main mix".into()),
            None => return self.message = format!("there is no headphone mix \"{mix}\""),
        };
        self.engine.hear_cue(id);
        self.message = says;
    }

    /// What the palette offers for the arguments of the mixes' actions.
    pub(crate) fn cue_choices(&self, id: &str, param: &str) -> Option<Vec<crate::palette::Choice>> {
        use crate::palette::Choice;
        if !(id.starts_with("cue.") || id == HEAR) {
            return None;
        }
        match param {
            "mix" => {
                let main = (id == HEAR).then(|| Choice::new("Main mix", ""));
                let mixes = self.cues().iter().map(|cue| Choice::new(&cue.name, cue.id.to_string()).noted(&outputs(cue.output)));
                Some(main.into_iter().chain(mixes).collect())
            }
            "track" => {
                let tracks = self.session.project().tracks_flat().into_iter();
                Some(tracks.map(|(t, _)| Choice::new(&t.props.name, t.id.to_string())).collect())
            }
            "to" if id == "cue.set_output" => {
                Some(self.cue_pairs(None).map(|(to, by)| Choice::new(outputs(to), to.label()).noted(&by)).collect())
            }
            _ => None,
        }
    }

    /// The device's pairs of outputs, each with who is on it besides the mix `but`.
    fn cue_pairs(&self, but: Option<CueId>) -> impl Iterator<Item = (Output, String)> {
        let channels = self.engine.channels().unwrap_or(8).max(2);
        let main = self.session.project().props.master.output.unwrap_or(Output::MAIN);
        (1..channels).step_by(2).map(Output::pair).map(move |pair| {
            let on = self.cues().iter().filter(|cue| cue.output == pair && Some(cue.id) != but).map(|cue| cue.name.clone());
            let main = (pair == main).then(|| "the main mix".to_string());
            (pair, main.into_iter().chain(on).collect::<Vec<_>>().join(", "))
        })
    }

    /// The menu of a mix's outputs, a pair a line, the one it has ticked.
    pub(crate) fn cue_output_lines(&self, id: CueId) -> Vec<(MenuItem, Value)> {
        let Some(cue) = self.cue(id) else { return Vec::new() };
        let line = |(to, by): (Output, String)| {
            let title = format!("{}{}", if to == cue.output { TICK } else { "" }, outputs(to));
            let shortcut = (!by.is_empty()).then_some(by);
            let args = json!({ "mix": id.to_string(), "to": to.label().replace('–', "-") });
            (MenuItem::Action { id: "cue.set_output", title, shortcut, enabled: true }, args)
        };
        self.cue_pairs(Some(id)).map(line).collect()
    }

    /// The menu of a mix's head.
    pub(crate) fn cue_lines(&self, id: CueId) -> Vec<(MenuItem, Value)> {
        let own = self.cue(id).is_some_and(|cue| !cue.levels.is_empty());
        let line = |action, title: &str, enabled| {
            (MenuItem::Action { id: action, title: title.into(), shortcut: None, enabled }, json!({ "mix": id.to_string() }))
        };
        vec![
            line(NAME, "Rename", true),
            line("cue.duplicate", "Duplicate", true),
            line("cue.reset", "Every level as in the main mix", own),
            (MenuItem::Separator, Value::Null),
            line("cue.remove", "Remove", true),
        ]
    }

    pub(crate) fn cue_heading(&self, id: CueId) -> Option<String> {
        self.cue(id).map(|cue| cue.name.clone())
    }

    /// Types the name of a mix where it stands, all of it selected.
    pub(crate) fn name_cue(&mut self, mix: &str) {
        let Some(cue) = self.cues().iter().find(|cue| cue.id.to_string() == mix) else { return };
        self.cue_window.naming = Some((cue.id, TextField::selected(cue.name.clone())));
    }

    pub(crate) fn finish_cue_name(&mut self, keep: bool) {
        let Some((id, field)) = self.cue_window.naming.take() else { return };
        let name = field.text().trim();
        if keep && !name.is_empty() && self.cue(id).is_some_and(|cue| cue.name != name) {
            self.act("cue.rename", json!({ "mix": id.to_string(), "name": name }));
        }
    }

    /// While a mix's name is typed, all typing goes to it.
    pub(crate) fn cue_name_input(&mut self, events: &[egui::Event]) {
        for event in events {
            let Some((_, field)) = &mut self.cue_window.naming else { return };
            match field.feed(event) {
                Typed::Enter => self.finish_cue_name(true),
                Typed::Escape => self.finish_cue_name(false),
                Typed::Edited | Typed::Nothing => {}
            }
        }
    }

    /// Adds a mix with its name ready to be typed, in sight.
    fn add_cue(&mut self) {
        let before = self.cues().len();
        self.act("cue.add", Value::Null);
        if self.cues().len() > before
            && let Some(id) = self.cues().last().map(|cue| cue.id.to_string())
        {
            self.name_cue(&id);
            self.cue_window.scroll.x = f32::MAX;
            self.message = "A new mix is the main mix until you move something".into();
        }
    }

    /// Escape: a level that is held goes back to where it was. Whether one was.
    pub(crate) fn cue_escape(&mut self) -> bool {
        let Some(held) = self.cue_window.held.take() else { return false };
        self.session.cancel_preview();
        if let (None, Some(track)) = held.which {
            self.let_go(AutoOwner::Track(track), &AutoTarget::Gain);
        }
        self.cue_window.click.forget();
        true
    }

    /// The window's zone: takes the pointer, then draws.
    pub(crate) fn cue_panel(&mut self, ui: &mut egui::Ui, painter: &Painter, zone: Rect) {
        let pointer = self.pointer_in(self.part_of(Lower::Cues), zone);
        let events = self.turned(&pointer);
        let layout = self.cue_layout_in(zone);
        if let Some((id, _)) = &self.cue_window.naming {
            // Gone while it was named, by an undo; or a press beside the name ends it.
            let name = layout.head(*id).map(|head| head.name);
            let beside = self.hand.went_down() && !pointer.hover.is_some_and(|p| name.is_some_and(|r| r.contains(p)));
            if name.is_none() || beside {
                self.finish_cue_name(true);
            }
        }
        if let Some(held) = self.cue_window.held {
            self.hold_cue_level(held, &pointer);
        } else if let Some(p) = pointer.press() {
            self.press_cues(&layout, p, &pointer);
        }
        if let Some(p) = pointer.over.filter(|_| pointer.secondary) {
            let (place, which) = layout.at(p);
            if let (Some(cue), None) = which {
                self.did(place, Kind::Right);
                self.open_context_on(p, Target::Cue(cue));
            }
        }
        let d = crate::scroll::wheel(&events);
        if d != Vec2::ZERO && pointer.over.is_some() {
            self.did(places::CUE_LIST, Kind::Wheel);
            self.cue_window.scroll -= d;
        }
        // The changes of the press are in it already.
        let layout = self.cue_layout_in(zone);
        let most = (layout.all - vec2(layout.mixes.width(), layout.body.height())).max(Vec2::ZERO);
        let scroll = self.cue_window.scroll.clamp(Vec2::ZERO, most);
        let layout = if scroll == self.cue_window.scroll {
            layout
        } else {
            self.cue_window.scroll = scroll;
            self.cue_layout_in(zone)
        };
        let over = pointer.over.filter(|_| self.cue_window.held.is_none());
        if let Some(p) = over {
            self.cue_tips(ui, &layout, p, &pointer);
        }
        self.draw_cues(painter, &layout, over, pointer.down);
        if self.cue_window.held.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
    }

    fn press_cues(&mut self, layout: &CueLayout, p: Pos2, pointer: &Pointer) {
        let (place, (cue, track)) = layout.at(p);
        self.press_on(place);
        let mix = cue.map(|id| id.to_string()).unwrap_or_default();
        if place == places::CUE_NAME {
            if let Some(cue) = cue
                && self.cue_window.naming.is_none()
                && self.cue_window.name_click.second(cue, pointer.now)
            {
                self.does(Kind::Double);
                self.name_cue(&mix);
            }
        } else if place == places::CUE_OUTPUT {
            self.does(Kind::Click);
            let at = cue.and_then(|id| layout.head(id)).map(|head| head.output.left_bottom());
            if let (Some(cue), Some(at)) = (cue, at) {
                self.open_context_on(at, Target::CueOutput(cue));
            }
        } else if place == places::CUE_LISTEN {
            self.does(Kind::Click);
            let heard = self.heard_cue() == cue;
            self.hear_cue(if heard { "" } else { &mix });
        } else if place == places::CUE_MUTE {
            self.does(Kind::Click);
            self.act("cue.toggle_mute", json!({ "mix": mix }));
        } else if place == places::CUE_ADD {
            self.does(Kind::Click);
            self.add_cue();
        } else if let (places::CUE_DOT, Some(track)) = (place, track) {
            self.does(Kind::Click);
            self.act("cue.toggle_track", json!({ "mix": mix, "track": track.to_string() }));
            self.say_left_out(cue, track);
        } else if let (places::CUE_FOLD, Some(track)) = (place, track) {
            self.does(Kind::Click);
            let open = self.cue_tracks().iter().any(|(t, _, open)| t.id == track && *open == Some(true));
            self.cue_window.open.insert(track, !open);
        } else if [places::CUE_LEVEL, places::CUE_MAIN, places::CUE_GAIN].contains(&place) {
            let rect = match (cue, track) {
                (Some(cue), Some(track)) => layout.cell(cue, track).map(|cell| cell.level),
                (None, Some(track)) => layout.row(track).map(|row| row.main),
                _ => cue.and_then(|id| layout.head(id)).map(|head| head.level),
            };
            let span = rect.map_or(level::LEAST_SPAN, |r| level::mix_groove(r).width());
            self.press_cue_level((cue, track), p, span, pointer);
        }
    }

    fn say_left_out(&mut self, cue: Option<CueId>, track: TrackId) {
        let Some(cue) = cue.and_then(|id| self.cue(id)) else { return };
        if let Some(track) = self.session.project().track(track).filter(|t| cue.level(t.id).is_some_and(|l| l.off)) {
            self.message = format!("{} is out of {}", track.props.name, whose(cue));
        }
    }

    /// The level `which` as it is now; where a drag begins.
    fn cue_level(&self, which: Which) -> f64 {
        match which {
            (None, Some(track)) => self.main_level(track),
            (Some(cue), None) => self.cue(cue).map_or(0.0, |cue| cue.gain_db),
            (Some(cue), Some(track)) => self.cue(cue).map_or(0.0, |cue| self.stands(cue, track).1),
            (None, None) => 0.0,
        }
    }

    fn press_cue_level(&mut self, which: Which, p: Pos2, span: f32, pointer: &Pointer) {
        // Inside a frozen folder its volume is in the folder's files.
        if let (None, Some(track)) = which
            && let Some(why) = self.frozen_with(track)
        {
            self.message = why;
            return;
        }
        if self.cue_window.click.second(which, pointer.now) {
            self.does(Kind::Double);
            match which {
                (None, Some(track)) => {
                    self.only_track(track);
                    if !self.automate_once(AutoOwner::Track(track), &AutoTarget::Gain, 0.0) {
                        self.act("track.set_gain", json!({ "db": 0.0 }));
                    }
                }
                (Some(cue), None) => self.act("cue.set_gain", json!({ "mix": cue.to_string(), "db": 0.0 })),
                (Some(cue), Some(track)) => {
                    self.act("cue.reset", json!({ "mix": cue.to_string(), "track": track.to_string() }));
                    let project = self.session.project();
                    if project.tracks.iter().any(|t| t.id == track)
                        && let Some(track) = project.track(track)
                    {
                        self.message = format!("{} is as in the main mix again", track.props.name);
                    }
                }
                (None, None) => {}
            }
            return;
        }
        let orig = self.cue_level(which);
        self.cue_window.finer = Finer::new(p, pointer.mods.shift);
        self.cue_window.held = Some(Held { which, at: p, orig, span });
    }

    /// Follows a held level: one undo step, finer while ⇧ is held.
    fn hold_cue_level(&mut self, held: Held, pointer: &Pointer) {
        let gain = AutoTarget::Gain;
        if !(pointer.down || pointer.released) {
            // Let go where no release was seen: what was dragged stays.
            self.end_cue_level(held);
            return;
        }
        let p = pointer.hover.unwrap_or(held.at);
        let d = self.cue_window.finer.moved(p, pointer.mods.shift, crate::finer::FINE);
        if (p - held.at).length() > 2.0 {
            self.cue_window.click.forget();
        }
        // Back where it was pressed is no edit: a click leaves no undo step, and a hand that
        // shakes in a click gives a level that follows no level of its own.
        if (p - held.at).length() > 2.0 || self.session.previewing() {
            self.does_live(Kind::Drag, SHIFT);
            let db = level::dragged(held.orig, d.x, held.span);
            match held.which {
                (None, Some(track)) => {
                    self.only_track(track);
                    if !self.automate(AutoOwner::Track(track), &gain, db) {
                        self.preview("track.set_gain", json!({ "db": db }));
                    }
                }
                (Some(cue), None) => self.preview("cue.set_gain", json!({ "mix": cue.to_string(), "db": db })),
                (Some(cue), Some(track)) => {
                    let args = json!({ "mix": cue.to_string(), "track": track.to_string(), "db": db });
                    self.preview("cue.set_level", args);
                }
                (None, None) => {}
            }
        }
        if pointer.released {
            self.end_cue_level(held);
        }
    }

    fn end_cue_level(&mut self, held: Held) {
        self.cue_window.held = None;
        if let (None, Some(track)) = held.which {
            self.let_go(AutoOwner::Track(track), &AutoTarget::Gain);
        }
        self.session.commit_preview();
    }

    fn cue_tips(&self, ui: &egui::Ui, layout: &CueLayout, p: Pos2, pointer: &Pointer) {
        let (place, (cue, track)) = layout.at(p);
        let head = cue.and_then(|id| layout.head(id));
        let cue = cue.and_then(|id| self.cue(id));
        let row = track.and_then(|id| layout.row(id));
        let track = track.and_then(|id| self.session.project().track(id));
        let levels = [places::CUE_LEVEL, places::CUE_MAIN, places::CUE_GAIN];
        if levels.contains(&place) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if let (Some(cue), Some(head)) = (cue, head)
            && track.is_none()
        {
            let device = self.engine.device().unwrap_or("this device");
            let (rect, says) = match place {
                places::CUE_NAME => (head.name, "Double click to rename; right click for more".into()),
                places::CUE_OUTPUT if !self.cue_is_there(cue) => {
                    let channels = self.engine.channels().unwrap_or(0);
                    let to = outputs(cue.output);
                    (head.output, format!("{to} are not on {device}, which has {channels}: silent until they are there"))
                }
                places::CUE_OUTPUT => (head.output, format!("Where the headphones of {} are plugged in", cue.name)),
                places::CUE_GAIN => (head.level, "How loud the whole mix is".into()),
                places::CUE_LISTEN if self.heard_cue() == Some(cue.id) => (head.listen, "Back to the main mix".into()),
                places::CUE_LISTEN => (head.listen, format!("Hear {} on your own monitors", whose(cue))),
                places::CUE_MUTE => (head.mute, "Silence this mix".into()),
                _ => return,
            };
            return self.tip(pointer, rect.intersect(layout.mixes), says, "");
        }
        if place == places::CUE_ADD {
            return self.tip(pointer, layout.add.intersect(layout.mixes), "A new mix starts as the main mix", "");
        }
        let (Some(track), Some(row)) = (track, row) else { return };
        let name = &track.props.name;
        let Some(cue) = cue else {
            return match place {
                places::CUE_FOLD => {
                    self.tip(pointer, row.fold.unwrap_or(Rect::NOTHING), "The tracks inside: add more of one to a mix", "")
                }
                places::CUE_MAIN => {
                    self.tip(pointer, row.main, format!("{name} in the main mix: the same level as in its header"), "")
                }
                _ => {}
            };
        };
        let Some(cell) = row.cells.iter().find(|cell| cell.cue == cue.id) else { return };
        let (stands, _) = self.stands(cue, track.id);
        let folder = match self.session.project().slot_of(track.id).map(|slot| slot.parent) {
            Some(Parent::Track(id)) => self.session.project().track(id).map(|t| t.props.name.as_str()),
            _ => None,
        };
        let muted = if track.props.mute { format!("{name} is muted, for everyone. ") } else { String::new() };
        if let (places::CUE_DOT, Some(dot)) = (place, cell.dot) {
            let says = match stands {
                Stands::Out => "Bring it back into this mix".to_string(),
                Stands::Added => format!("Take away what was added of it: it stays in {}", folder.unwrap_or("its folder")),
                _ => "Leave it out of this mix".to_string(),
            };
            return self.tip(pointer, dot, says, "");
        }
        let says = match (stands, folder) {
            (Stands::Out, _) => format!("{name} is not in {}", whose(cue)),
            (Stands::Nothing, Some(folder)) => {
                format!("Heard as part of {folder}. Drag to add more of it for {}", cue.name)
            }
            (Stands::Nothing, None) => {
                format!("{name} plays to outputs of its own, not in the main mix. Drag to bring it into {}", whose(cue))
            }
            (Stands::Added, folder) => {
                let folder = folder.unwrap_or("its folder");
                format!("Added for {}, on top of {folder}. Double click takes it away", cue.name)
            }
            (Stands::Own, _) => {
                format!("{}’s own level: the main mix no longer moves it. Double click for the main mix’s", cue.name)
            }
            _ => "As in the main mix, and moves with it. Drag for a level of its own".into(),
        };
        self.tip(pointer, cell.level.intersect(layout.mixes), format!("{muted}{says}"), "");
    }

    fn draw_cues(&self, painter: &Painter, layout: &CueLayout, over: Option<Pos2>, down: bool) {
        let t = &self.theme;
        let (zone, body) = (layout.zone, layout.body);
        let line = Stroke::new(1.0, t.line);
        painter.rect_filled(zone, 0.0, t.panel);
        let held = self.cue_window.held.map(|held| held.which);
        let state = |rect: Rect, clip: Rect| match held {
            None => State::at(rect.intersect(clip), over, down),
            Some(_) => State::Rest,
        };
        let level_state = |which: Which, rect: Rect, clip: Rect| match held == Some(which) {
            true => State::Press,
            false => state(rect, clip),
        };
        let bold = crate::kit::font::bold(13.0);
        let main_x = zone.left() + TITLES_W + PAD;
        painter.text(pos2(main_x, zone.top() + PAD + NAME_H / 2.0), Align2::LEFT_CENTER, "Main mix", bold.clone(), t.text);
        let main = self.session.project().props.master.output.unwrap_or(Output::MAIN);
        let at = pos2(main_x, zone.top() + PAD + NAME_H + GAP + LINE_H / 2.0);
        painter.text(at, Align2::LEFT_CENTER, outputs(main), FontId::proportional(11.0), t.dim);

        let heads = painter.with_clip_rect(Rect::from_min_max(layout.mixes.min, pos2(zone.right(), body.top())));
        for head in &layout.heads {
            let Some(cue) = self.cue(head.cue) else { continue };
            let ink = if cue.mute { t.dim } else { t.text };
            match self.cue_window.naming.as_ref().filter(|(id, _)| *id == cue.id) {
                Some((_, field)) => {
                    let at = pos2(head.name.left() + 4.0, head.name.center().y);
                    crate::kit::value::typing(&heads, t, head.name, field, at, bold.clone());
                }
                None => {
                    let name = crate::scroll::fitted(&heads, cue.name.clone(), bold.clone(), ink, head.name.width());
                    heads.galley(pos2(head.name.left(), head.name.center().y - name.size().y / 2.0), name, ink);
                }
            }
            let to = outputs(cue.output);
            let pressed = state(head.output, layout.mixes);
            if self.cue_is_there(cue) {
                pick::drop_button(&heads, t, head.output, &to, pressed, self.cue_output_open(cue.id));
            } else {
                button::dashed(&heads, head.output.shrink(0.5), button::TEXT_BUTTON_R, Stroke::new(1.0, t.armed), (3.0, 3.0));
                let at = pos2(head.output.left() + 8.0, head.output.center().y);
                let says = format!("{to} · not there");
                heads.text(at, Align2::LEFT_CENTER, says, FontId::proportional(button::TEXT_BUTTON_FONT), t.armed);
            }
            let pressed = level_state((Some(cue.id), None), head.level, layout.mixes);
            level::mix(&heads, t, head.level, Stands::Own, cue.gain_db, pressed);
            let heard = self.heard_cue() == Some(cue.id);
            let says = if heard { "Listening" } else { "Listen" };
            button::text(&heads, t, head.listen, says, state(head.listen, layout.mixes), heard);
            button::text_in(&heads, t, head.mute, "Mute", state(head.mute, layout.mixes), cue.mute.then_some(t.armed));
        }
        button::text(&heads, t, layout.add, "+ Add a mix", state(layout.add, layout.mixes), false);

        let rows = painter.with_clip_rect(body);
        let cells = painter.with_clip_rect(body.intersect(layout.mixes));
        let flat = self.session.project().tracks_flat();
        for row in &layout.rows {
            let Some(track) = self.session.project().track(row.track) else { continue };
            let left = zone.left() + PAD + row.depth as f32 * INDENT;
            let y = row.rect.center().y;
            let [r, g, b] = self.track_colour(&flat, track);
            let swatch = Rect::from_center_size(pos2(left + 1.5, y), vec2(3.0, 16.0));
            rows.rect_filled(swatch, 1.5, egui::Color32::from_rgb(r, g, b));
            // A muted track is out of every mix.
            let ink = match (track.props.mute, row.depth) {
                (true, _) => t.faint,
                (_, 0) => t.text,
                _ => t.dim,
            };
            let left = left + 10.0;
            let room = row.fold.map_or(zone.left() + TITLES_W - 6.0, |r| r.left()) - left;
            let name = crate::scroll::fitted(&rows, track.props.name.clone(), FontId::proportional(12.0), ink, room);
            let (w, h) = (name.size().x, name.size().y);
            rows.galley(pos2(left, y - h / 2.0), name, ink);
            if track.props.mute {
                let y = y.round() + 0.5;
                rows.line_segment([pos2(left, y), pos2(left + w, y)], Stroke::new(1.0, ink));
            }
            if let Some(fold) = row.fold {
                let ink = if state(fold, body) == State::Rest { t.dim } else { t.text };
                let open = self.cue_tracks().iter().any(|(t, _, open)| t.id == row.track && *open == Some(true));
                button::disclosure(&rows, fold.center(), open, ink);
            }
            let pressed = level_state((None, Some(row.track)), row.main, body);
            level::mix(&rows, t, row.main, Stands::Main, self.main_level(row.track), pressed);
            for cell in &row.cells {
                let Some(cue) = self.cue(cell.cue) else { continue };
                let mut cells = cells.clone();
                if cue.mute {
                    cells.multiply_opacity(0.55);
                }
                let (stands, db) = self.stands(cue, row.track);
                if let Some(dot) = cell.dot {
                    if state(dot, layout.mixes) != State::Rest {
                        cells.circle_filled(dot.center(), 6.0, t.button_hover);
                    }
                    button::bypass(&cells, t, dot.center(), button::Bypass::Strip, stands != Stands::Out);
                }
                let pressed = level_state((Some(cell.cue), Some(row.track)), cell.level, layout.mixes);
                level::mix(&cells, t, cell.level, stands, db, pressed);
            }
        }
        // Between the columns, and over and under the tracks.
        for (n, head) in layout.heads.iter().enumerate() {
            let x = head.rect.left().round() + 0.5;
            if n == 0 || x > layout.mixes.left() {
                let x = x.max(layout.mixes.left() + 0.5);
                painter.line_segment([pos2(x, zone.top()), pos2(x, body.bottom())], line);
            }
        }
        for y in [body.top(), body.bottom()] {
            painter.line_segment([pos2(zone.left(), y - 0.5), pos2(zone.right(), y - 0.5)], line);
        }
        let scroll = self.cue_window.scroll;
        let bar = Rect::from_min_max(pos2(zone.right() - 4.0, body.top()), pos2(zone.right() - 1.5, body.bottom()));
        crate::scroll::draw_bar(painter, t, bar, body.height(), layout.all.y, scroll.y);
        let bar = Rect::from_min_max(pos2(layout.mixes.left(), body.bottom() - 4.0), pos2(zone.right(), body.bottom() - 1.5));
        crate::scroll::draw_bar(painter, t, bar, layout.mixes.width(), layout.all.x, scroll.x);
        let says = match layout.heads.is_empty() {
            true => "Add a mix for each musician. It starts as the main mix, on the next free outputs.",
            false => "Grey follows the main mix. A level you move here is that mix’s own, and the main mix stays as it is.",
        };
        let at = pos2(layout.foot.left() + PAD, layout.foot.center().y);
        let foot = crate::scroll::fitted(painter, says.to_string(), FontId::proportional(11.0), t.dim, zone.width() - 2.0 * PAD);
        painter.galley(pos2(at.x, at.y - foot.size().y / 2.0), foot, t.dim);
    }
}
