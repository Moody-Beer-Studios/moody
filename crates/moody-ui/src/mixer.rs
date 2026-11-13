//! The mixer (X-1, DESIGN §11), in the lower zone under the timeline: a strip for every
//! track in the order of the track tree, children beside their folder inside a tinted
//! group, and the master pinned at the right edge. Every control runs an action, so undo,
//! the palette and the context menus stay true; a drag is a preview, one undo step when
//! it is let go.

use crate::app::App;
use crate::context::Target;
use crate::field::TextField;
use crate::fxview;
use crate::palette::Choice;
use crate::theme::tint;
use crate::timeline::draw_meter_on;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use moody_dsp::fx::{ParamDesc, Unit, analyser, builtin, eq};
use moody_dsp::spectrum::Spectrum;
use moody_model::{ChannelFormat, FxId, FxKind, FxSlot, SendId, Track, TrackId};
use moody_plugins::ParamInfo;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

/// What the lower zone shows: one panel at a time (DESIGN §3). The Editor will be one more
/// of these, taking the same place, height and toggle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lower {
    Mixer,
    /// The Render panel (`render.rs`).
    Render,
    /// The devices (`audio.rs`).
    Audio,
    /// The Click panel (`clickedit.rs`).
    Click,
    /// The Media panel (`mediapanel.rs`).
    Media,
}

impl Lower {
    /// As the view file keeps it.
    pub fn name(self) -> &'static str {
        match self {
            Lower::Mixer => "mixer",
            Lower::Render => "render",
            Lower::Audio => "audio",
            Lower::Click => "click",
            Lower::Media => "media",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        [Lower::Mixer, Lower::Render, Lower::Audio, Lower::Click, Lower::Media].into_iter().find(|lower| lower.name() == name)
    }
}

/// The lower zone's height until it is dragged, and the least it can be: what the
/// shortest strip needs (`SHORTEST`) with the zone's margins, so that no fader is shorter
/// than `MIN_FADER` and nothing of a strip is cut.
pub(crate) const LOWER_H: f32 = 360.0;
pub(crate) const MIN_LOWER_H: f32 = ABOVE + SHORTEST + BELOW;
/// What the timeline keeps of the window however tall the lower zone is dragged.
const KEEP_TIMELINE: f32 = 300.0;

pub(crate) const STRIP_W: f32 = 88.0;
const GAP: f32 = 4.0;
/// How far a folder's group reaches out around its strips, per level of nesting.
const PAD: f32 = 4.0;
/// The band at the zone's top edge that is dragged to resize it.
const GRIP_H: f32 = 5.0;
const ROW_H: f32 = 18.0;
const PAN_H: f32 = 14.0;
/// The channel format at the right of the output row: room for "stereo".
const FORMAT_W: f32 = 32.0;
const BUTTON_H: f32 = 16.0;
const LEVEL_H: f32 = 16.0;
const NAME_H: f32 = 22.0;
pub(crate) const MIN_FADER: f32 = 70.0;
const CAP_H: f32 = 12.0;
/// What a strip keeps however short the zone is, its fader at `MIN_FADER`: the margins,
/// output, pan, buttons, level and name; not its EQ thumbnail and lists.
const KEEP: f32 = 6.0 + 4.0 + 6.0 + ROW_H + 4.0 + PAN_H + 6.0 + BUTTON_H + 6.0 + MIN_FADER + 6.0 + LEVEL_H + 2.0 + NAME_H;
/// The shortest a strip is: what it keeps, two rows of fx and one of sends.
const SHORTEST: f32 = KEEP + 3.0 * ROW_H;
/// The zone above the strips (its top edge) and below them (the bar of their scroll).
const ABOVE: f32 = GRIP_H + 8.0;
const BELOW: f32 = 10.0;
/// The detail column, right of the strips: as wide as a parameter list, wider for a
/// built-in whose picture wants the room (`fxview::panel_width`).
const PARAMS_W: f32 = 196.0;
const PARAMS_HEAD: f32 = 26.0;
const PARAM_H: f32 = 34.0;
/// A plug-in's panel: the row of its tools under the head, a parameter's row, and the
/// heading of a module of parameters.
const TOOLS_H: f32 = 26.0;
const PLUGIN_ROW_H: f32 = 28.0;
const HEADING_H: f32 = 20.0;
/// How long between two presses still makes a double click.
const DOUBLE_CLICK: f64 = 0.5;
/// How long the wheel rests before a Q it set is one step.
const WHEEL_REST: f64 = 0.4;

/// The level a fader at its foot sets: silence, shown as −∞. An action takes only finite
/// numbers, and below the noise of any converter this is nothing.
pub(crate) const FLOOR_DB: f64 = -150.0;
pub(crate) const TOP_DB: f64 = 12.0;
/// The fader's law: position from 0 at the foot to 1 at the top, against dB, straight in
/// dB between these points. Most of the travel goes to −24…+6 dB, where mixing happens.
const LAW: [(f64, f64); 5] = [(0.0, FLOOR_DB), (0.05, -60.0), (0.2, -24.0), (0.92, 6.0), (1.0, TOP_DB)];

/// The actions the mixer runs from a gesture rather than from a menu line: with
/// `menu::IN_PLACE`, how it is known that nothing is out of reach.
#[cfg(test)]
pub(crate) const GESTURES: &[&str] = &["fx.move", "fx.set_param", "fx.set_params", "send.set_level"];

/// The level of a fader at `pos` (0 at the foot, 1 at the top).
pub fn fader_db(pos: f64) -> f64 {
    let pos = pos.clamp(0.0, 1.0);
    for w in LAW.windows(2) {
        let ((p0, d0), (p1, d1)) = (w[0], w[1]);
        if pos <= p1 {
            return d0 + (pos - p0) / (p1 - p0) * (d1 - d0);
        }
    }
    TOP_DB
}

/// Where a fader at `db` stands, from 0 to 1.
pub fn fader_pos(db: f64) -> f64 {
    if db <= FLOOR_DB {
        return 0.0;
    }
    for w in LAW.windows(2) {
        let ((p0, d0), (p1, d1)) = (w[0], w[1]);
        if db <= d1 {
            return p0 + (db - d0) / (d1 - d0) * (p1 - p0);
        }
    }
    1.0
}

/// A level as the strips show it.
pub(crate) fn db_text(db: f64) -> String {
    if db <= FLOOR_DB + 1e-6 {
        "−∞".into()
    } else if db.abs() < 0.05 {
        "0.0".into()
    } else {
        format!("{db:+.1}").replace('-', "−")
    }
}

/// A level as typed: a number of dB ("-3", "−3,5 dB"), or "-inf" / "−∞" for silence.
pub(crate) fn parse_level(text: &str) -> Option<f64> {
    let text = text.trim().trim_end_matches("dB").trim_end_matches("db").trim().replace('−', "-").replace(',', ".");
    if text == "-∞" || text.eq_ignore_ascii_case("-inf") {
        return Some(FLOOR_DB);
    }
    let db: f64 = text.parse().ok()?;
    db.is_finite().then(|| db.clamp(FLOOR_DB, 24.0))
}

fn pan_text(pan: f64) -> String {
    match (pan * 100.0).round() as i64 {
        0 => "C".into(),
        n if n < 0 => format!("L{}", -n),
        n => format!("R{n}"),
    }
}

/// What a slot is called on its strip. The one place that looks at what kind of fx it is,
/// with `slot_params`, so that another kind is added here.
pub(crate) fn slot_title(slot: &FxSlot) -> String {
    match &slot.kind {
        FxKind::Builtin { name, .. } => builtin(name).map_or_else(|| name.clone(), |b| b.title.to_string()),
        FxKind::Plugin { name, .. } => name.clone(),
    }
}

/// The title of the fx of that id, wherever it is in the composition shown.
pub(crate) fn fx_title(app: &App, fx: FxId) -> Option<String> {
    app.find_fx(fx).map(|(_, slot)| slot_title(&slot))
}

fn is_plugin(slot: &FxSlot) -> bool {
    matches!(slot.kind, FxKind::Plugin { .. })
}

/// Whether every word of `filter` begins a word of the parameter's module or name, as a
/// setting is found by its explanation: "band 12 q" is the Q of band 12 and not its
/// frequency.
fn param_matches(param: &ParamInfo, filter: &str) -> bool {
    crate::commands::words(&filter.to_lowercase(), &format!("{} {}", param.module, param.name)).is_some()
}

/// A line of a plug-in's panel: the heading of a module, or a parameter.
enum PanelLine<'a> {
    Heading(&'a str),
    Param(&'a ParamInfo),
}

impl PanelLine<'_> {
    fn height(&self) -> f32 {
        match self {
            PanelLine::Heading(_) => HEADING_H,
            PanelLine::Param(_) => PLUGIN_ROW_H,
        }
    }
}

/// The parameters in the plug-in's own order, with a heading wherever the module changes:
/// a plug-in orders them as its own panel does, so they are not sorted.
fn panel_lines<'a>(params: impl Iterator<Item = &'a ParamInfo>) -> Vec<PanelLine<'a>> {
    let mut lines = Vec::new();
    let mut module: Option<&str> = None;
    for param in params {
        if module != Some(param.module.as_str()) && (module.is_some() || !param.module.is_empty()) {
            lines.push(PanelLine::Heading(&param.module));
        }
        module = Some(&param.module);
        lines.push(PanelLine::Param(param));
    }
    lines
}

/// The parameters a slot has, with the values it stores: those of a built-in Moody knows.
fn slot_params(slot: &FxSlot) -> Option<(&'static [ParamDesc], &BTreeMap<String, f64>)> {
    match &slot.kind {
        FxKind::Builtin { name, params } => builtin(name).map(|b| (b.params, params)),
        FxKind::Plugin { .. } => None,
    }
}

/// A built-in's name, when the slot holds one Moody knows.
fn builtin_name(slot: &FxSlot) -> Option<&'static str> {
    match &slot.kind {
        FxKind::Builtin { name, .. } => builtin(name).map(|b| b.name),
        FxKind::Plugin { .. } => None,
    }
}

/// The value of each parameter of a built-in by its id, as the slot stores it or its default.
fn value_of<'a>(descs: &'a [ParamDesc], values: &'a BTreeMap<String, f64>) -> impl Fn(u32) -> f64 + 'a {
    move |id| descs.iter().find(|d| d.id == id).map_or(0.0, |d| values.get(d.name).copied().unwrap_or(d.default))
}

/// The bands of the EQ in `slot`, as it is set.
fn eq_bands(slot: &FxSlot) -> Option<[eq::BandSettings; eq::BANDS]> {
    match builtin_name(slot) {
        Some("eq") => slot_params(slot).map(|(descs, values)| eq::settings(value_of(descs, values))),
        _ => None,
    }
}

/// A strip: a track's, or the master's (`track` is None).
#[derive(Clone, Debug)]
pub struct StripLayout {
    pub track: Option<TrackId>,
    pub rect: Rect,
    /// The thumbnail of its first EQ, at the top: a click opens it, or adds one. Nothing
    /// (`Rect::NOTHING`) when the zone is too short for it.
    pub eq: Rect,
    /// The rows of the fx list, a row per slot shown, the "+" row after them, and where
    /// they all are (an fx is dropped there).
    pub fx: Vec<(FxId, Rect)>,
    pub fx_add: Rect,
    pub fx_area: Rect,
    /// Where the list is scrolled to when the chain has more slots than fit: the place in
    /// the chain of the first slot shown, and how many are not shown.
    pub fx_first: usize,
    pub fx_hidden: usize,
    /// The rows of the sends and their "+" row; the master has none. When the zone is too
    /// short for them all, one line says how many there are (`sends_summary`) with the "+"
    /// at its end, and `sends` is empty.
    pub sends: Vec<(SendId, Rect)>,
    pub send_add: Option<Rect>,
    pub sends_summary: Option<Rect>,
    /// Where it goes: the master, its folder, or device outputs (T-5); a click on it
    /// chooses outputs.
    pub output: Rect,
    /// A track's channel format, at the right of the output's row (E-8); a click switches it.
    pub format: Option<Rect>,
    pub pan: Option<Rect>,
    /// ø, M, S and R.
    pub buttons: Option<[Rect; 4]>,
    /// Where the fader is dragged: its scale and its groove.
    pub fader: Rect,
    pub meter: Rect,
    pub level: Rect,
    pub name: Rect,
    /// Whether it is wholly in sight: a track's strip partly scrolled out of the area is
    /// neither drawn nor pressed.
    pub shown: bool,
}

impl StripLayout {
    /// The fader's travel: the height of the cap's centre at the foot and at the top.
    fn travel(&self) -> (f32, f32) {
        (self.fader.bottom() - CAP_H * 0.5 - 2.0, self.fader.top() + CAP_H * 0.5 + 2.0)
    }

    /// The x of the fader's groove.
    fn groove_x(&self) -> f32 {
        self.fader.left() + 44.0
    }
}

/// Where a row's value is written: a click there lets it be typed.
fn value_rect(row: Rect) -> Rect {
    Rect::from_min_max(pos2(row.right() - 72.0, row.top()), pos2(row.right(), row.top() + 20.0))
}

/// The switch at the left of an fx row, which bypasses it.
pub fn bypass_switch(row: Rect) -> Rect {
    Rect::from_min_size(row.min, vec2(14.0, row.height()))
}

/// The inline parameters of the fx being worked on.
#[derive(Clone, Debug)]
pub struct ParamsLayout {
    pub fx: FxId,
    pub rect: Rect,
    /// A built-in's picture of itself, above its rows.
    pub view: Option<Rect>,
    /// A built-in's: a row per parameter in sight, by the name it is stored under, within
    /// `list`, with the headings of its groups.
    pub rows: Vec<(&'static str, Rect)>,
    /// A running plug-in's: a row per parameter in sight (by its id) and the headings of
    /// its modules, both within `list`, where they scroll; `list_h` is how tall they are
    /// all together. Above them its tools: the button that opens its editor, and the
    /// filter when there are more parameters than fit.
    pub plugin_rows: Vec<(u32, Rect)>,
    pub headings: Vec<(String, Rect)>,
    pub list: Rect,
    pub list_h: f32,
    pub editor: Option<Rect>,
    pub filter: Option<Rect>,
}

/// Where everything in the mixer is.
#[derive(Clone, Debug)]
pub struct MixerLayout {
    pub zone: Rect,
    /// Where the strips of the tracks scroll; the master is right of it.
    pub area: Rect,
    /// The tracks' strips in track order, then the master's.
    pub strips: Vec<StripLayout>,
    /// The tinted groups of the folders: the folder, and the rect around it and its tracks.
    pub groups: Vec<(TrackId, Rect)>,
    /// The detail column, between the strips and the master, while an fx is open in it.
    pub params: Option<ParamsLayout>,
    /// The monitor section, right of the master (X-8).
    pub monitor: crate::audio::MonitorLayout,
    /// How wide all the tracks' strips are together, and how far they are scrolled (as
    /// asked; they are drawn from the start of the strip nearest).
    pub content_w: f32,
    pub scroll_x: f32,
    /// Where each track's strip starts and ends along what scrolls, for `scroll::Spans`.
    pub(crate) spans: Vec<(f32, f32)>,
}

impl MixerLayout {
    pub fn strip(&self, track: Option<TrackId>) -> Option<&StripLayout> {
        self.strips.iter().find(|s| s.track == track)
    }

    /// The strip under `p`: the master's, or a track's that is in sight.
    fn strip_at(&self, p: Pos2) -> Option<&StripLayout> {
        self.strips.iter().find(|s| s.rect.contains(p) && s.shown)
    }

    /// The top edge of the zone, which is dragged to resize it.
    pub fn grip(&self) -> Rect {
        Rect::from_min_max(self.zone.min, pos2(self.zone.right(), self.zone.top() + GRIP_H))
    }
}

/// A control clicked, to tell a second click soon after: a double click resets it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Clicked {
    Fader(Option<TrackId>),
    Pan(TrackId),
    Send(SendId),
    Param(FxId, &'static str),
    PluginParam(FxId, u32),
    EqBand(FxId, usize),
    Fx(FxId),
    Grip,
    Monitor,
}

/// A press in the mixer, followed until it is let go.
pub(crate) enum MixPress {
    None,
    /// The top edge: `base` is how tall the zone was.
    Grip {
        at: f32,
        base: f32,
    },
    Fader {
        track: Option<TrackId>,
        at: f32,
        orig: f64,
        span: f32,
    },
    /// The monitor level: this machine's, not the document's, so no undo step.
    Monitor {
        at: f32,
        orig: f64,
        span: f32,
    },
    Pan {
        track: TrackId,
        at: f32,
        orig: f64,
        span: f32,
    },
    Send {
        send: SendId,
        at: f32,
        orig: f64,
        span: f32,
    },
    /// A built-in's parameter, dragged on its unit's law; `on_value` when pressed on
    /// its value, which a click then lets be typed.
    Param {
        fx: FxId,
        desc: ParamDesc,
        at: f32,
        orig: f64,
        span: f32,
        on_value: bool,
    },
    /// An EQ band's handle: dragged it sets frequency and gain, or with ⌥ its Q up and
    /// down, as one step. `orig` is its frequency, gain and Q when pressed.
    EqBand {
        fx: FxId,
        band: usize,
        at: Pos2,
        orig: (f64, f64, f64),
        plot: fxview::Plot,
    },
    /// A plug-in's parameter, set on the plug-in as it is dragged: no undo step, as a
    /// plug-in's own panel is not one either. `value` is what it was last set to.
    PluginParam {
        fx: FxId,
        id: u32,
        at: f32,
        orig: f64,
        value: f64,
        range: (f64, f64),
        stepped: bool,
        span: f32,
    },
    /// A "+" row, which runs `action` with `given` when it is let go over it: the palette
    /// it opens to choose from must not take this press as one outside it.
    Plus {
        action: &'static str,
        given: Value,
        rect: Rect,
    },
    /// An fx row: let go where it was it opens the parameters; dragged it goes to `drop`.
    Fx {
        fx: FxId,
        at: Pos2,
        moved: bool,
        drop: Option<FxDrop>,
    },
}

/// Where a dragged fx would go: the chain (a track's, or the master's) and the place in it
/// as it is now, from 0 to its length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FxDrop {
    chain: Option<TrackId>,
    place: usize,
}

/// A level being typed in place, under a fader.
pub(crate) struct LevelEdit {
    pub track: Option<TrackId>,
    pub text: TextField,
    /// When it is a built-in's parameter being typed in its row, not a level.
    pub param: Option<(FxId, ParamDesc)>,
}

/// The mixer's own state: view state, not the document.
pub(crate) struct Mixer {
    pub scroll_x: f32,
    pub press: MixPress,
    /// The fx whose parameters are open beside its strip.
    pub open_fx: Option<FxId>,
    pub edit: Option<LevelEdit>,
    clicked: Option<(Clicked, f64)>,
    /// How far the fx list of a strip is scrolled, in points, where it has more than fit.
    fx_scroll: HashMap<Option<TrackId>, f32>,
    /// The parameters of the open fx when it is a running plug-in, as it described them
    /// this frame; how far they are scrolled; what they are filtered by, and whether
    /// typing goes to that filter.
    plugin_params: Vec<ParamInfo>,
    param_scroll: f32,
    pub filter: TextField,
    pub filtering: bool,
    /// Where the zone was drawn last frame (nothing while it is closed), and the window's
    /// height, which bounds how tall it can be dragged.
    pub zone: Rect,
    window_h: f32,
    /// The spectra of the open built-ins that show one, kept for their averages and peaks.
    spectra: HashMap<FxId, Spectrum>,
    /// A Q being set by the wheel over an EQ's handle: the band, its Q before, and when
    /// the wheel last moved; it is one step once the wheel rests.
    wheel_q: Option<(FxId, usize, f64, f64)>,
    /// An fx just opened in the detail column: its strip is scrolled into sight, as the
    /// column takes width from the strips.
    reveal: bool,
    /// How far the monitor's fx list is scrolled, in points.
    monitor_scroll: f32,
}

impl Default for Mixer {
    fn default() -> Self {
        Self {
            scroll_x: 0.0,
            press: MixPress::None,
            open_fx: None,
            edit: None,
            clicked: None,
            fx_scroll: HashMap::new(),
            plugin_params: Vec::new(),
            param_scroll: 0.0,
            filter: TextField::default(),
            filtering: false,
            zone: Rect::NOTHING,
            window_h: 900.0,
            spectra: HashMap::new(),
            wheel_q: None,
            reveal: false,
            monitor_scroll: 0.0,
        }
    }
}

/// The fx chain of a strip.
fn chain_of(app: &App, track: Option<TrackId>) -> &[FxSlot] {
    let project = app.session.project();
    match track {
        Some(id) => project.track(id).map_or(&[][..], |t| &t.props.fx),
        None => project.composition(app.session.view().composition).map_or(&[][..], |c| &c.props.master.fx),
    }
}

/// How a strip's height is shared out: the same in every strip, so that they line up.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Budget {
    eq: bool,
    /// The rows of the fx list, its "+" row among them.
    fx_rows: usize,
    /// The rows of the sends, the "+" row among them; `folded` when they are one line
    /// that counts them.
    send_rows: usize,
    folded: bool,
}

/// What strips `height` tall show when the most fx on one is `most_fx` and the most sends
/// `most_sends`: all of it while there is room; else room is given up in this order: the
/// sends fold to a line that counts them, the EQ thumbnail goes, the fx list shrinks to
/// two rows (it scrolls). The fader has what is left, and never less than `MIN_FADER`
/// in a zone as tall as `MIN_LOWER_H`.
fn strip_budget(height: f32, most_fx: usize, most_sends: usize) -> Budget {
    let room = height - KEEP;
    let need = |b: &Budget| if b.eq { fxview::THUMB_H + 4.0 } else { 0.0 } + (b.fx_rows + b.send_rows) as f32 * ROW_H;
    let mut b = Budget { eq: true, fx_rows: (most_fx + 1).max(2), send_rows: most_sends + 1, folded: false };
    if need(&b) > room && b.send_rows > 1 {
        b.send_rows = 1;
        b.folded = true;
    }
    if need(&b) > room {
        b.eq = false;
    }
    if need(&b) > room {
        let fit = ((room - b.send_rows as f32 * ROW_H) / ROW_H).floor().max(0.0) as usize;
        b.fx_rows = fit.max(2);
    }
    b
}

/// How an action names a chain.
fn chain_arg(track: Option<TrackId>) -> String {
    track.map_or_else(|| "master".into(), |id| id.to_string())
}

impl App {
    /// The lower zone's height as it is drawn in a window `window_h` high.
    pub(crate) fn lower_height(&self, window_h: f32) -> f32 {
        self.lower_h.clamp(MIN_LOWER_H, (window_h - KEEP_TIMELINE).max(MIN_LOWER_H))
    }

    /// `⌘1`: shows the mixer in the lower zone, or closes the zone.
    pub(crate) fn toggle_lower(&mut self, lower: Lower) {
        self.lower = if self.lower == Some(lower) { None } else { Some(lower) };
        self.finish_level_edit(true);
        self.finish_render_edit(true);
        // A filter out of sight takes no more typing.
        self.mixer.filtering = false;
        self.mixer.press = MixPress::None;
    }

    /// Where the mixer is, while it is shown.
    pub fn mixer_layout(&self) -> Option<MixerLayout> {
        (self.lower == Some(Lower::Mixer) && self.mixer.zone.is_positive()).then(|| self.mixer_layout_in(self.mixer.zone))
    }

    /// Where the lower zone was drawn last frame, whichever panel it shows.
    pub fn lower_zone(&self) -> Option<Rect> {
        let zone = match self.lower? {
            Lower::Mixer => self.mixer.zone,
            Lower::Render => self.render.zone,
            Lower::Audio => self.devices_panel.zone,
            Lower::Click => self.click.zone,
            Lower::Media => self.files.zone,
        };
        zone.is_positive().then_some(zone)
    }

    /// Whether the lower zone shows the mixer.
    pub fn mixer_shown(&self) -> bool {
        self.lower == Some(Lower::Mixer)
    }

    /// The master's level meter.
    pub fn master_meter(&self) -> crate::MeterReading {
        self.master_meter.reading(self.meter_at)
    }

    /// The fx whose parameters are open in the mixer.
    pub fn open_fx(&self) -> Option<FxId> {
        self.mixer.open_fx
    }

    /// The level being typed under a fader.
    pub fn level_typed(&self) -> Option<&str> {
        self.mixer.edit.as_ref().map(|e| e.text.text())
    }

    fn mixer_layout_in(&self, zone: Rect) -> MixerLayout {
        let project = self.session.project();
        let composition = project.composition(self.session.view().composition);
        let flat: Vec<(&Track, usize)> = composition.map(|c| c.tracks_flat()).unwrap_or_default();
        let master_fx = composition.map_or(0, |c| c.props.master.fx.len());

        // The sections are as tall in every strip, so that the strips line up.
        let top = zone.top() + ABOVE;
        let bottom = zone.bottom() - BELOW;
        let most_fx = flat.iter().map(|(t, _)| t.props.fx.len()).chain([master_fx]).max().unwrap_or(0);
        let most_sends = flat.iter().map(|(t, _)| t.props.sends.len()).max().unwrap_or(0);
        let budget = strip_budget(bottom - top, most_fx, most_sends);

        let monitor_rect =
            Rect::from_min_max(pos2(zone.right() - GAP - crate::audio::MONITOR_W, top), pos2(zone.right() - GAP, bottom));
        let master_right = monitor_rect.left() - GAP;
        let master_rect = Rect::from_min_max(pos2(master_right - STRIP_W, top), pos2(master_right, bottom));
        // The detail column stands between the strips and the master: whatever is open in
        // it, the master and the monitor stay beside it, and the strips give up the width.
        let open = self.mixer.open_fx.filter(|fx| self.find_fx(*fx).is_some());
        let column = open.map(|fx| {
            Rect::from_min_max(pos2(master_rect.left() - GAP - self.panel_w(fx), top), pos2(master_rect.left() - GAP, bottom))
        });
        let params = open.zip(column).map(|(fx, rect)| self.params_layout(fx, rect));
        // What scrolls stands apart from what does not, past a line.
        let apart = 3.0 * GAP;
        let area_right = column.map_or(master_rect.left(), |c| c.left()) - apart;
        let area = Rect::from_min_max(zone.min, pos2(area_right, zone.bottom()));

        // A folder's group runs from its strip over all of its tracks', and reaches out
        // further the more groups it holds, so that nested ones show inside each other.
        let groups: Vec<(usize, usize, f32)> = flat
            .iter()
            .enumerate()
            .filter(|(_, (t, _))| !t.children.is_empty())
            .map(|(i, (_, depth))| {
                let end = (i + 1..flat.len()).take_while(|j| flat[*j].1 > *depth).last().unwrap_or(i);
                let deepest =
                    flat[i..=end].iter().filter(|(t, _)| !t.children.is_empty()).map(|(_, d)| *d).max().unwrap_or(*depth);
                (i, end, PAD * (deepest - depth + 1) as f32)
            })
            .collect();
        let reach_out =
            |pick: &dyn Fn(&(usize, usize, f32)) -> bool| groups.iter().filter(|g| pick(g)).map(|g| g.2).fold(0.0, f32::max);
        // Where each strip is along what scrolls, from the area's left edge: a strip's span
        // starts where the one before it ends, so that scrolled to it, it is the first whole.
        let mut lefts = Vec::new();
        let mut spans = Vec::new();
        let mut x = GAP;
        for i in 0..flat.len() {
            let start = if i == 0 { 0.0 } else { x };
            x += reach_out(&|g| g.0 == i);
            if i > 0 {
                x += GAP + reach_out(&|g| g.1 == i - 1);
            }
            lefts.push(x);
            spans.push((start, x + STRIP_W));
            x += STRIP_W;
        }
        if let Some(last) = flat.len().checked_sub(1) {
            x += reach_out(&|g| g.1 == last);
        }
        let content_w = x + GAP;
        let spans = crate::scroll::Spans { spans, total: content_w };
        let offset = spans.offset(area.width(), self.mixer.scroll_x);
        let mut strips = Vec::new();
        for ((track, _), left) in flat.iter().zip(&lefts) {
            let x = area.left() + left - offset;
            let rect = Rect::from_min_max(pos2(x, top), pos2(x + STRIP_W, bottom));
            let shown = rect.left() >= area.left() - 0.01 && rect.right() <= area.right() + 0.01;
            strips.push(self.strip_layout(rect, Some(track), budget, shown));
        }
        let groups = groups
            .iter()
            .map(|(start, end, out)| {
                let rect = Rect::from_min_max(
                    pos2(strips[*start].rect.left() - out, zone.top() + GRIP_H + 3.0),
                    pos2(strips[*end].rect.right() + out, zone.bottom() - 6.0),
                );
                (flat[*start].0.id, rect)
            })
            .collect();
        strips.push(self.strip_layout(master_rect, None, budget, true));
        let master_fader = strips.last().map_or(monitor_rect, |m| m.fader);
        let monitor_fx: Vec<FxId> = self.monitor_fx().iter().map(|s| s.id).collect();
        let monitor = crate::audio::MonitorLayout::new(
            monitor_rect,
            master_fader,
            (LEVEL_H, NAME_H, MIN_FADER),
            &monitor_fx,
            self.mixer.monitor_scroll,
        );
        MixerLayout { zone, area, strips, groups, params, monitor, content_w, scroll_x: self.mixer.scroll_x, spans: spans.spans }
    }

    fn strip_layout(&self, rect: Rect, track: Option<&Track>, budget: Budget, shown: bool) -> StripLayout {
        let (left, right) = (rect.left() + 4.0, rect.right() - 4.0);
        let row = |y: f32| Rect::from_min_max(pos2(left, y), pos2(right, y + ROW_H));
        let mut y = rect.top() + 6.0;
        let eq = match budget.eq {
            true => {
                let eq = Rect::from_min_max(pos2(left, y), pos2(right, y + fxview::THUMB_H));
                y = eq.bottom() + 4.0;
                eq
            }
            false => Rect::NOTHING,
        };
        let fx_rows = budget.fx_rows;
        let chain = chain_of(self, track.map(|t| t.id));
        let shown_fx = chain.len().min(fx_rows - 1);
        let scrolled = self.mixer.fx_scroll.get(&track.map(|t| t.id)).copied().unwrap_or(0.0);
        let fx_first = ((scrolled / ROW_H).round().max(0.0) as usize).min(chain.len() - shown_fx);
        let slots = chain[fx_first..fx_first + shown_fx].iter().enumerate();
        let fx = slots.map(|(n, slot)| (slot.id, row(y + n as f32 * ROW_H))).collect();
        let fx_hidden = chain.len() - shown_fx;
        let fx_add = row(y + shown_fx as f32 * ROW_H);
        let fx_area = Rect::from_min_max(pos2(left, y), pos2(right, y + fx_rows as f32 * ROW_H));
        y = fx_area.bottom() + 4.0;
        let (sends, send_add, sends_summary) = match track {
            // Folded: a line that counts them, with its "+" at the end.
            Some(track) if budget.folded && !track.props.sends.is_empty() => {
                let line = row(y);
                let add = Rect::from_min_max(pos2(line.right() - 16.0, line.top()), line.max);
                (Vec::new(), Some(add), Some(line.with_max_x(add.left())))
            }
            Some(track) => {
                let shown = track.props.sends.len().min(budget.send_rows - 1);
                let sends = track.props.sends[..shown].iter().enumerate().map(|(n, s)| (s.id, row(y + n as f32 * ROW_H)));
                (sends.collect(), Some(row(y + shown as f32 * ROW_H)), None)
            }
            None => (Vec::new(), None, None),
        };
        y += budget.send_rows as f32 * ROW_H + 6.0;
        // A track's row ends in its format; the master's is all output.
        let format = track.map(|_| Rect::from_min_max(pos2(right - FORMAT_W, y), pos2(right, y + ROW_H)));
        let output = format.map_or(row(y), |f| Rect::from_min_max(pos2(left, y), pos2(f.left() - 2.0, f.bottom())));
        y += ROW_H + 4.0;
        let pan = track.map(|_| Rect::from_min_max(pos2(left, y), pos2(right, y + PAN_H)));
        y += PAN_H + 6.0;
        let buttons = track.map(|_| {
            let w = (right - left - 9.0) / 4.0;
            [0.0, 1.0, 2.0, 3.0].map(|n: f32| Rect::from_min_size(pos2(left + n * (w + 3.0), y), vec2(w, BUTTON_H)))
        });
        y += BUTTON_H + 6.0;
        let name = Rect::from_min_max(pos2(rect.left(), rect.bottom() - NAME_H), rect.max);
        let level = Rect::from_min_max(pos2(left, name.top() - 2.0 - LEVEL_H), pos2(right, name.top() - 2.0));
        let area = Rect::from_min_max(pos2(left, y), pos2(right, level.top() - 6.0));
        // The meter's scale is the fader's, beside it: its clip mark is above the travel.
        let travel = (area.top() + CAP_H * 0.5 + 2.0, area.bottom() - CAP_H * 0.5 - 2.0);
        let meter = Rect::from_min_max(pos2(area.right() - 9.0, travel.0 - 4.0), pos2(area.right() - 2.0, travel.1));
        let fader = Rect::from_min_max(area.min, pos2(meter.left() - 3.0, area.bottom()));
        StripLayout {
            track: track.map(|t| t.id),
            rect,
            eq,
            fx,
            fx_add,
            fx_area,
            fx_first,
            fx_hidden,
            sends,
            send_add,
            sends_summary,
            output,
            format,
            pan,
            buttons,
            fader,
            meter,
            level,
            name,
            shown,
        }
    }

    /// How wide the panel of `fx` is: a built-in with a picture of frequencies wants room.
    fn panel_w(&self, fx: FxId) -> f32 {
        match self.find_fx(fx).and_then(|(_, slot)| builtin_name(&slot)) {
            Some(name) => fxview::panel_width(name),
            None => PARAMS_W,
        }
    }

    fn params_layout(&self, fx: FxId, rect: Rect) -> ParamsLayout {
        let slot = self.find_fx(fx).map(|(_, slot)| slot);
        let mut layout = ParamsLayout {
            fx,
            rect,
            view: None,
            rows: Vec::new(),
            plugin_rows: Vec::new(),
            headings: Vec::new(),
            list: Rect::NOTHING,
            list_h: 0.0,
            editor: None,
            filter: None,
        };
        if slot.as_ref().is_some_and(is_plugin) && self.plugins.is_running(fx) {
            self.plugin_layout(&mut layout);
        } else if let Some(slot) = &slot {
            self.builtin_layout(&mut layout, slot);
        }
        layout
    }

    /// A built-in's picture under the head, and its rows below it, with a heading where
    /// a group of them starts; the rows scroll under the wheel when they do not all fit.
    fn builtin_layout(&self, layout: &mut ParamsLayout, slot: &FxSlot) {
        let Some((descs, _)) = slot_params(slot) else { return };
        let rect = layout.rect;
        let mut top = rect.top() + PARAMS_HEAD;
        let view_h = builtin_name(slot).map_or(0.0, |name| fxview::view_height(name, rect.bottom() - top));
        if view_h > 0.0 {
            let view = Rect::from_min_max(pos2(rect.left() + 8.0, top + 2.0), pos2(rect.right() - 8.0, top + 2.0 + view_h));
            layout.view = Some(view);
            top = view.bottom() + 4.0;
        }
        let list = Rect::from_min_max(pos2(rect.left() + 1.0, top), pos2(rect.right() - 1.0, rect.bottom() - 4.0));
        let mut lines: Vec<(Option<&'static str>, &'static str, f32)> = Vec::new();
        let mut group = "";
        for desc in descs {
            if desc.group != group {
                lines.push((None, desc.group, HEADING_H));
                group = desc.group;
            }
            lines.push((Some(desc.name), "", PARAM_H));
        }
        let spans = crate::scroll::Spans::stacked(lines.iter().map(|l| l.2), 2.0, 0.0);
        layout.list_h = spans.total;
        for ((name, heading, h), at) in lines.iter().zip(spans.place(list.height(), self.mixer.param_scroll)) {
            let Some(at) = at else { continue };
            let row = Rect::from_min_max(pos2(rect.left() + 8.0, list.top() + at), pos2(rect.right() - 8.0, list.top() + at + h));
            match name {
                Some(name) => layout.rows.push((name, row)),
                None => layout.headings.push((heading.to_string(), row)),
            }
        }
        layout.list = list;
    }

    /// The tools and the rows of a running plug-in's panel.
    fn plugin_layout(&self, layout: &mut ParamsLayout) {
        let rect = layout.rect;
        let top = rect.top() + PARAMS_HEAD;
        let editor = Rect::from_min_size(pos2(rect.left() + 8.0, top + 2.0), vec2(74.0, 18.0));
        let list = Rect::from_min_max(pos2(rect.left() + 1.0, top + TOOLS_H), pos2(rect.right() - 1.0, rect.bottom() - 4.0));
        let height = |lines: &[PanelLine]| lines.iter().map(PanelLine::height).sum::<f32>() + 4.0;
        let shown = || self.mixer.plugin_params.iter().filter(|p| !p.hidden);
        let all = panel_lines(shown());
        let filter = self.mixer.filter.text().trim();
        // The filter is there when it is needed, and stays while it is used.
        let filtered = height(&all) > list.height() || !filter.is_empty() || self.mixer.filtering;
        let lines = if filter.is_empty() { all } else { panel_lines(shown().filter(|p| param_matches(p, filter))) };
        let spans = crate::scroll::Spans::stacked(lines.iter().map(PanelLine::height), 2.0, 0.0);
        layout.list_h = spans.total;
        for (line, at) in lines.iter().zip(spans.place(list.height(), self.mixer.param_scroll)) {
            let Some(at) = at else { continue };
            let y = list.top() + at;
            let row = Rect::from_min_max(pos2(rect.left() + 8.0, y), pos2(rect.right() - 8.0, y + line.height()));
            match line {
                PanelLine::Heading(module) => layout.headings.push((module.to_string(), row)),
                PanelLine::Param(param) => layout.plugin_rows.push((param.id, row)),
            }
        }
        layout.editor = Some(editor);
        layout.filter = filtered
            .then(|| Rect::from_min_max(pos2(editor.right() + 6.0, editor.top()), pos2(rect.right() - 8.0, editor.bottom())));
        layout.list = list;
    }

    /// Why the fx in `slot` does nothing, if that is so: a plug-in that is not installed or
    /// failed to load, a built-in this Moody does not have.
    pub(crate) fn why_missing(&self, slot: &FxSlot) -> Option<String> {
        match &slot.kind {
            FxKind::Builtin { name, .. } => builtin(name).is_none().then(|| format!("this Moody has no built-in “{name}”")),
            FxKind::Plugin { .. } => self.plugins.why_missing(slot),
        }
    }

    /// Opens the parameters of `fx` in the detail column, in place of what was open there,
    /// or closes it: a panel opened anew starts at its top, unfiltered, and its strip is
    /// brought into sight beside the column.
    pub(crate) fn open_params(&mut self, fx: Option<FxId>) {
        if self.mixer.open_fx != fx {
            self.mixer.param_scroll = 0.0;
            self.mixer.filter = TextField::default();
            self.mixer.filtering = false;
            self.mixer.reveal = fx.is_some();
        }
        self.mixer.open_fx = fx;
    }

    /// Takes in what the open built-in measures: the spectrum of an EQ or an analyser, so
    /// that its averaging and peaks run in the window's time; and redraws often while the
    /// sound runs, so that meters move. Ends a Q set by the wheel once the wheel rests.
    fn read_open_fx(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if self.mixer.wheel_q.is_some_and(|(.., at)| now - at > WHEEL_REST) {
            self.mixer.wheel_q = None;
            self.session.commit_preview();
        }
        if self.mixer.wheel_q.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(WHEEL_REST));
        }
        let open = self.mixer.open_fx;
        self.mixer.spectra.retain(|id, _| Some(*id) == open);
        let Some((fx, slot)) = open.and_then(|fx| self.find_fx(fx).map(|(_, slot)| (fx, slot))) else { return };
        let Some(readout) = self.engine.fx_readout(fx) else { return };
        let average = match (builtin_name(&slot), slot_params(&slot)) {
            (Some("eq"), _) => Some(analyser::average_secs(2.0)),
            (Some("analyser"), Some((descs, values))) => {
                Some(analyser::average_secs(value_of(descs, values)(analyser::AVERAGING)))
            }
            _ => None,
        };
        if let Some(average) = average {
            self.mixer.spectra.entry(fx).or_default().update(&readout, average, now);
        }
        if self.engine.playing() {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    }

    /// Where the handle of band `band` (from 0) of the open EQ is drawn.
    pub fn eq_handle(&self, band: usize) -> Option<Pos2> {
        let params = self.mixer_layout()?.params?;
        let bands = self.find_fx(params.fx).and_then(|(_, slot)| eq_bands(&slot))?;
        fxview::eq_handles(&fxview::eq_plot(params.view?), &bands).get(band).copied()
    }

    /// The loudest level in the spectrum the open built-in shows, dB, and how many times
    /// it has taken in new sound: what a test can tell of a picture that moves.
    pub fn open_spectrum(&self) -> Option<(f32, u64)> {
        let spectrum = self.mixer.spectra.get(&self.mixer.open_fx?)?;
        Some((spectrum.db.iter().copied().fold(f32::MIN, f32::max), spectrum.takes()))
    }

    /// The spectrum of the open built-in, if it shows one.
    pub(crate) fn spectrum_of(&self, fx: FxId) -> Option<&Spectrum> {
        self.mixer.spectra.get(&fx)
    }

    /// Forgets the peaks the open analyser holds.
    fn clear_peaks(&mut self, fx: FxId) {
        if let Some(spectrum) = self.mixer.spectra.get_mut(&fx) {
            spectrum.clear_peaks();
        }
    }

    /// While the filter of a plug-in's parameters is being typed into, all typing goes to
    /// it; Enter or Escape leaves it, keeping what was typed.
    pub(crate) fn filter_input(&mut self, events: &[egui::Event]) {
        for event in events {
            match event {
                egui::Event::Text(text) | egui::Event::Paste(text) => {
                    self.mixer.filter.insert(text);
                    self.mixer.param_scroll = 0.0;
                }
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => match physical_key.unwrap_or(*key) {
                    egui::Key::Enter | egui::Key::Escape => self.mixer.filtering = false,
                    key => {
                        if self.mixer.filter.key(key, *modifiers) {
                            self.mixer.param_scroll = 0.0;
                        }
                    }
                },
                _ => {}
            }
        }
    }

    /// What the parameters of the open plug-in are filtered by, while its filter is shown.
    pub fn param_filter(&self) -> Option<&str> {
        self.mixer.filtering.then(|| self.mixer.filter.text())
    }

    /// The fx of that id, with the strip it is on.
    /// The slot `fx` and the strip whose chain holds it (none for the master's, and for
    /// the monitor's, whose panel opens beside the master's too).
    pub(crate) fn find_fx(&self, fx: FxId) -> Option<(Option<TrackId>, FxSlot)> {
        let composition = self.session.project().composition(self.session.view().composition)?;
        let tracks = composition.tracks_flat().into_iter().map(|(t, _)| Some(t.id));
        let found =
            tracks.chain([None]).find_map(|track| chain_of(self, track).iter().find(|s| s.id == fx).map(|s| (track, s.clone())));
        found.or_else(|| self.monitor_slot(fx).map(|s| (None, s.clone())))
    }

    /// What an argument of an action can be, where the window knows: the palette offers
    /// these to choose from. The kinds of fx, and the tracks the selected ones can send to.
    pub(crate) fn choices(&self, id: &str, param: &str) -> Option<Vec<Choice>> {
        match (id, param) {
            // Moody's own first, then the plug-ins by name with their vendors and formats.
            ("fx.add", "kind") => Some(
                self.plugins
                    .effects()
                    .into_iter()
                    .map(|e| Choice {
                        title: e.name,
                        // The same plug-in is often installed in two formats: the note tells
                        // them apart.
                        note: e.format.map_or(String::new(), |f| format!("{} · {}", e.vendor, f.title())),
                        value: e.key,
                    })
                    .collect(),
            ),
            ("track.set_format", "format") => Some(vec![
                Choice { title: "Mono".into(), note: "one channel, placed by the pan".into(), value: "mono".into() },
                Choice { title: "Stereo".into(), note: "left and right".into(), value: "stereo".into() },
            ]),
            ("send.add", "to") => {
                let composition = self.session.project().composition(self.session.view().composition)?;
                let from = &self.session.view().selection.tracks;
                let tracks = composition.tracks_flat().into_iter().map(|(t, _)| t);
                // Not a track itself, nor one whose signal comes back to it.
                let can = |to: TrackId| from.iter().all(|f| *f != to && !composition.reaches(to, *f));
                Some(tracks.filter(|t| can(t.id)).map(|t| Choice::new(t.props.name.clone(), t.id.to_string())).collect())
            }
            _ => None,
        }
    }

    fn select_only(&mut self, track: TrackId) {
        self.session.view_mut().selection.tracks = [track].into();
        self.track_anchor = Some(track);
    }

    /// Whether this press is the second of a double click on `what`; else it is the first.
    fn double(&mut self, what: Clicked, now: f64) -> bool {
        match self.mixer.clicked.take() {
            Some((last, at)) if last == what && now - at < DOUBLE_CLICK => true,
            _ => {
                self.mixer.clicked = Some((what, now));
                false
            }
        }
    }

    /// Sets the level of a strip, as one step.
    fn set_level(&mut self, track: Option<TrackId>, db: f64, drag: bool) {
        let (id, args) = match track {
            Some(id) => {
                self.select_only(id);
                ("track.set_gain", json!({ "db": db }))
            }
            None => ("master.set_gain", json!({ "db": db })),
        };
        if drag { self.preview(id, args) } else { self.act(id, args) }
    }

    fn level_of(&self, track: Option<TrackId>) -> f64 {
        let project = self.session.project();
        match track {
            Some(id) => project.track(id).map_or(0.0, |t| t.props.gain_db),
            None => project.composition(self.session.view().composition).map_or(0.0, |c| c.props.master.gain_db),
        }
    }

    /// Ends the typing of a level, setting what was typed when `keep`.
    pub(crate) fn finish_level_edit(&mut self, keep: bool) {
        let Some(edit) = self.mixer.edit.take() else { return };
        if edit.param.is_some() {
            // A click after typing is a click of its own, not the second of a double.
            self.mixer.clicked = None;
        }
        if !keep {
            return;
        }
        if let Some((fx, desc)) = edit.param {
            match fxview::parse_value(&desc, edit.text.text()) {
                Some(value) => self.act("fx.set_param", json!({ "fx": fx.to_string(), "param": desc.name, "value": value })),
                None => self.message = format!("not a value for {}: \"{}\"", desc.title, edit.text.text()),
            }
            return;
        }
        match parse_level(edit.text.text()) {
            Some(db) if db != self.level_of(edit.track) => self.set_level(edit.track, db, false),
            Some(_) => {}
            None => self.message = format!("not a level: \"{}\" (a number of dB, or -inf)", edit.text.text()),
        }
    }

    /// While a level is typed, all typing goes to it.
    pub(crate) fn level_input(&mut self, events: &[egui::Event]) {
        for event in events {
            let Some(edit) = &mut self.mixer.edit else { return };
            match event {
                egui::Event::Text(text) | egui::Event::Paste(text) => edit.text.insert(text),
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => match physical_key.unwrap_or(*key) {
                    egui::Key::Enter => self.finish_level_edit(true),
                    egui::Key::Escape => self.finish_level_edit(false),
                    key => {
                        edit.text.key(key, *modifiers);
                    }
                },
                _ => {}
            }
        }
    }

    /// Escape: ends a drag in the mixer as it began, or closes the open parameters.
    /// Returns whether it did either.
    pub(crate) fn mixer_escape(&mut self) -> bool {
        match std::mem::replace(&mut self.mixer.press, MixPress::None) {
            MixPress::None => {
                let open = self.mixer.open_fx.is_some();
                self.open_params(None);
                open
            }
            MixPress::Grip { base, .. } => {
                self.lower_h = base;
                true
            }
            MixPress::PluginParam { fx, id, orig, value, .. } => {
                if value != orig {
                    self.plugins.set_param(fx, id, orig);
                }
                true
            }
            _ => {
                self.session.cancel_preview();
                true
            }
        }
    }

    /// The lower zone, when it shows the mixer: takes the pointer, then draws.
    pub(crate) fn mixer(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::hover());
        let zone = resp.rect;
        self.mixer.zone = zone;
        self.mixer.window_h = ui.ctx().content_rect().height();
        self.mixer_pointer(ui, zone);
        self.mixer.plugin_params = match self.mixer.open_fx {
            Some(fx) if self.plugins.is_running(fx) => self.plugins.params(fx),
            _ => Vec::new(),
        };
        if !self.mixer.plugin_params.is_empty() {
            // What the plug-in changes itself (its automation, a preset) shows up unasked.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.read_open_fx(ui.ctx());
        if std::mem::take(&mut self.mixer.reveal) {
            self.reveal_open_strip(zone);
        }
        let layout = self.mixer_layout_in(zone);
        self.draw_mixer(&painter, &layout);
    }

    /// Scrolls the strips so that the one whose fx is open is wholly in sight, the least
    /// way, when the column has taken its place.
    fn reveal_open_strip(&mut self, zone: Rect) {
        let Some((Some(track), _)) = self.mixer.open_fx.and_then(|fx| self.find_fx(fx)) else { return };
        let layout = self.mixer_layout_in(zone);
        let Some(n) = layout.strips.iter().position(|s| s.track == Some(track)) else { return };
        if layout.strips[n].shown {
            return;
        }
        let spans = crate::scroll::Spans { spans: layout.spans.clone(), total: layout.content_w };
        let room = layout.area.width();
        let (start, end) = layout.spans[n];
        // Each place a scroll stops at, nearest first, until one shows the strip whole.
        let mut stops: Vec<f32> = layout.spans.iter().map(|s| s.0).chain([0.0, spans.most(room)]).collect();
        let now = spans.offset(room, self.mixer.scroll_x);
        stops.sort_by(|a, b| (a - now).abs().total_cmp(&(b - now).abs()));
        if let Some(stop) = stops.into_iter().find(|s| *s <= start + 0.01 && s + room >= end - 0.01 && *s <= spans.most(room)) {
            self.mixer.scroll_x = stop;
        }
    }

    fn mixer_pointer(&mut self, ui: &mut egui::Ui, zone: Rect) {
        let (hover, pressed, down, released, secondary, mods, now, events) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.button_pressed(egui::PointerButton::Secondary),
                i.modifiers,
                i.time,
                i.events.clone(),
            )
        });
        // The palette, a menu or the input menu lie over everything and take the pointer.
        let blocked = self.palette.is_some() || self.context.is_some() || self.input_menu.is_some();
        let (pressed, secondary) = if blocked { (false, false) } else { (pressed, secondary) };
        let over = hover.filter(|p| zone.contains(*p) && !blocked);

        let layout = self.mixer_layout_in(zone);
        // A press anywhere but in the level being typed sets it.
        if pressed && let Some(edit) = &self.mixer.edit {
            let field = match edit.param {
                Some((_, desc)) => layout
                    .params
                    .as_ref()
                    .and_then(|ps| ps.rows.iter().find(|(n, _)| *n == desc.name))
                    .map(|(_, r)| value_rect(*r)),
                None => layout.strip(edit.track).map(|s| s.level),
            };
            if !hover.is_some_and(|p| field.is_some_and(|f| f.contains(p))) {
                self.finish_level_edit(true);
            }
        }
        // A press anywhere but in the filter leaves it.
        if pressed && self.mixer.filtering {
            let field = layout.params.as_ref().and_then(|ps| ps.filter);
            if !hover.is_some_and(|p| field.is_some_and(|f| f.contains(p))) {
                self.mixer.filtering = false;
            }
        }
        if let Some(p) = over.filter(|_| pressed) {
            self.mixer_press(p, &layout, mods, now);
        }
        if let (true, Some(p)) = (down, hover) {
            self.mixer_drag(p, &layout, mods);
        }
        if released {
            self.mixer_release(hover);
        }
        if let Some(p) = over.filter(|_| secondary) {
            self.mixer_context(p, &layout);
        }
        // The wheel scrolls a plug-in's parameters under it, or a strip's fx list that has
        // more than fit; elsewhere the strips go sideways, by a trackpad or by the wheel.
        for event in &events {
            let (egui::Event::MouseWheel { .. }, Some(p)) = (event, over) else { continue };
            let d = crate::scroll::wheel(std::slice::from_ref(event));
            if let Some((fx, band)) = self.eq_handle_at(&layout, p) {
                self.wheel_q(fx, band, d.y, now);
                continue;
            }
            let params = layout.params.as_ref().filter(|ps| ps.list.contains(p));
            let fx_list = layout.strip_at(p).filter(|s| s.fx_hidden > 0 && s.fx_area.contains(p) && d.y.abs() > d.x.abs());
            let monitor = &layout.monitor;
            if let Some(params) = params {
                let most = (params.list_h - params.list.height()).max(0.0);
                self.mixer.param_scroll = (self.mixer.param_scroll - d.y).clamp(0.0, most);
            } else if monitor.fx_hidden > 0 && monitor.fx_area.contains(p) {
                // A row at a time, as a strip's fx list scrolls.
                let most = monitor.fx_hidden as f32 * BUTTON_H;
                self.mixer.monitor_scroll = (self.mixer.monitor_scroll - d.y).clamp(0.0, most);
            } else if let Some(strip) = fx_list {
                let most = strip.fx_hidden as f32 * ROW_H;
                let scroll = self.mixer.fx_scroll.entry(strip.track).or_default();
                *scroll = (*scroll - d.y).clamp(0.0, most);
            } else if layout.area.contains(p) {
                self.mixer.scroll_x -= if d.x != 0.0 { d.x } else { d.y };
            }
        }
        let most = (layout.content_w - layout.area.width()).max(0.0);
        self.mixer.scroll_x = self.mixer.scroll_x.clamp(0.0, most);
        if let Some(params) = &layout.params {
            self.mixer.param_scroll = self.mixer.param_scroll.clamp(0.0, (params.list_h - params.list.height()).max(0.0));
        }

        let icon = match &self.mixer.press {
            MixPress::Grip { .. } | MixPress::Fader { .. } => Some(CursorIcon::ResizeVertical),
            MixPress::Pan { .. } | MixPress::Send { .. } | MixPress::Param { .. } | MixPress::PluginParam { .. } => {
                Some(CursorIcon::ResizeHorizontal)
            }
            MixPress::Fx { moved: true, .. } | MixPress::EqBand { .. } => Some(CursorIcon::Grabbing),
            _ => over.and_then(|p| {
                let strip = layout.strip_at(p);
                if self.eq_handle_at(&layout, p).is_some() {
                    Some(CursorIcon::Grab)
                } else if layout.grip().contains(p) || strip.is_some_and(|s| s.fader.contains(p)) {
                    Some(CursorIcon::ResizeVertical)
                } else if strip
                    .is_some_and(|s| s.pan.is_some_and(|r| r.contains(p)) || s.sends.iter().any(|(_, r)| r.contains(p)))
                    || layout.params.as_ref().is_some_and(|ps| ps.rows.iter().any(|(_, r)| r.contains(p)))
                    || layout.params.as_ref().is_some_and(|ps| self.settable_param_at(ps, p).is_some())
                {
                    Some(CursorIcon::ResizeHorizontal)
                } else if layout.params.as_ref().is_some_and(|ps| ps.filter.is_some_and(|r| r.contains(p))) {
                    Some(CursorIcon::Text)
                } else {
                    None
                }
            }),
        };
        if let Some(icon) = icon {
            ui.ctx().set_cursor_icon(icon);
        }
    }

    fn mixer_press(&mut self, p: Pos2, layout: &MixerLayout, mods: egui::Modifiers, now: f64) {
        self.mixer.press = MixPress::None;
        if self.mixer.wheel_q.take().is_some() {
            self.session.commit_preview();
        }
        if layout.grip().contains(p) {
            if self.double(Clicked::Grip, now) {
                self.lower_h = LOWER_H;
            } else {
                self.mixer.press = MixPress::Grip { at: p.y, base: self.lower_height(self.mixer.window_h) };
            }
            return;
        }
        if let Some(params) = layout.params.as_ref().filter(|ps| ps.rect.contains(p)) {
            return self.press_param(p, params, now);
        }
        let monitor = &layout.monitor;
        if monitor.rect.contains(p) {
            const TOGGLES: [&str; 4] =
                ["monitor.toggle_dim", "monitor.toggle_mono", "monitor.toggle_swap", "monitor.toggle_mute"];
            if let Some(n) = monitor.buttons.iter().position(|b| b.contains(p)) {
                self.audio_command(TOGGLES[n], &Value::Null);
            } else if let Some((fx, row)) = monitor.fx.iter().find(|(_, r)| r.contains(p)) {
                if bypass_switch(*row).contains(p) {
                    self.act("fx.toggle_bypass", json!({ "fx": fx.to_string() }));
                } else {
                    self.open_params(if self.mixer.open_fx == Some(*fx) { None } else { Some(*fx) });
                }
            } else if monitor.fx_add.contains(p) {
                self.mixer.press = MixPress::Plus { action: "monitor.add_fx", given: Value::Null, rect: monitor.fx_add };
            } else if monitor.fader.contains(p) {
                if self.double(Clicked::Monitor, now) {
                    self.set_monitor(|m| m.level_db = 0.0, true);
                } else {
                    let (foot, top) = monitor.travel();
                    let orig = self.monitor_section().level_db;
                    self.mixer.press = MixPress::Monitor { at: p.y, orig, span: foot - top };
                }
            }
            return;
        }
        let Some(strip) = layout.strip_at(p).cloned() else { return };
        let track = strip.track;
        if strip.eq.contains(p) {
            return self.press_thumbnail(track);
        }
        if let Some((fx, row)) = strip.fx.iter().find(|(_, r)| r.contains(p)) {
            let plugin = chain_of(self, track).iter().any(|s| s.id == *fx && is_plugin(s));
            if bypass_switch(*row).contains(p) {
                self.act("fx.toggle_bypass", json!({ "fx": fx.to_string() }));
            } else if plugin && self.double(Clicked::Fx(*fx), now) {
                // A double click on a plug-in's name opens its own editor; its panel stays.
                let fx = *fx;
                self.open_params(Some(fx));
                self.open_editor_of(fx);
            } else {
                self.mixer.press = MixPress::Fx { fx: *fx, at: p, moved: false, drop: None };
            }
        } else if strip.fx_add.contains(p) {
            self.mixer.press =
                MixPress::Plus { action: "fx.add", given: json!({ "track": chain_arg(track) }), rect: strip.fx_add };
        } else if let (Some(format), Some(id)) = (strip.format, track)
            && format.contains(p)
        {
            // As the buttons: on all the selected tracks when its track is one.
            if !self.session.view().selection.tracks.contains(&id) {
                self.select_only(id);
            }
            let mono = self.session.project().track(id).is_some_and(|t| t.props.format == ChannelFormat::Mono);
            self.act("track.set_format", json!({ "format": if mono { "stereo" } else { "mono" } }));
        } else if strip.output.contains(p) {
            // A track in a folder plays through it: there is nothing to choose.
            let slot = track.and_then(|id| self.session.project().slot_of(id));
            let in_folder = slot.is_some_and(|s| matches!(s.parent, moody_model::Parent::Track(_)));
            if !in_folder {
                let given = json!({ "track": chain_arg(track) });
                self.mixer.press = MixPress::Plus { action: "track.set_output", given, rect: strip.output };
            }
        } else if let Some((send, row)) = strip.sends.iter().find(|(_, r)| r.contains(p)) {
            let send = *send;
            if self.double(Clicked::Send(send), now) {
                self.act("send.set_level", json!({ "send": send.to_string(), "db": 0.0 }));
            } else if let Some(found) = self.find_send(send) {
                self.mixer.press = MixPress::Send { send, at: p.x, orig: found.gain_db, span: row.width() };
            }
        } else if let (Some(add), Some(id)) = (strip.send_add, track)
            && add.contains(p)
        {
            self.select_only(id);
            self.mixer.press = MixPress::Plus { action: "send.add", given: Value::Null, rect: add };
        } else if let (Some(pan), Some(id)) = (strip.pan, track)
            && pan.contains(p)
        {
            if self.double(Clicked::Pan(id), now) {
                self.select_only(id);
                self.act("track.set_pan", json!({ "pan": 0.0 }));
            } else {
                let orig = self.session.project().track(id).map_or(0.0, |t| t.props.pan);
                self.mixer.press = MixPress::Pan { track: id, at: p.x, orig, span: pan.width() - 28.0 };
            }
        } else if let (Some(buttons), Some(id)) = (strip.buttons, track)
            && let Some(n) = buttons.iter().position(|b| b.contains(p))
            // A click track has no arm button, as on its header.
            && !(n == 3 && self.session.project().track(id).is_some_and(|t| t.is_click()))
        {
            // As on a header: a button works on all the selected tracks when its track is one.
            if !self.session.view().selection.tracks.contains(&id) {
                self.select_only(id);
            }
            let actions = ["track.toggle_phase", "track.toggle_mute", "track.toggle_solo", "track.toggle_arm"];
            self.act(actions[n], Value::Null);
        } else if strip.fader.contains(p) {
            if self.double(Clicked::Fader(track), now) {
                self.set_level(track, 0.0, false);
            } else {
                let (foot, top) = strip.travel();
                self.mixer.press = MixPress::Fader { track, at: p.y, orig: self.level_of(track), span: foot - top };
            }
        } else if strip.level.contains(p) {
            self.mixer.edit = Some(LevelEdit {
                track,
                text: TextField::selected(db_text(self.level_of(track)).replace('−', "-")),
                param: None,
            });
        } else if let Some(id) = track {
            // The name, or anywhere else on the strip: the track is selected as by its header.
            if mods.command {
                let tracks = &mut self.session.view_mut().selection.tracks;
                if !tracks.remove(&id) {
                    tracks.insert(id);
                }
                self.track_anchor = Some(id);
            } else {
                self.select_only(id);
            }
        }
    }

    fn press_param(&mut self, p: Pos2, params: &ParamsLayout, now: f64) {
        let Some((_, slot)) = self.find_fx(params.fx) else { return };
        if is_plugin(&slot) {
            return self.press_plugin_param(p, params, now);
        }
        let Some((descs, values)) = slot_params(&slot) else { return };
        if let Some(view) = params.view.filter(|v| v.contains(p)) {
            return self.press_view(p, view, params.fx, &slot, now);
        }
        if !params.list.contains(p) {
            return;
        }
        let Some((name, row)) = params.rows.iter().find(|(_, r)| r.contains(p)) else { return };
        let Some(desc) = descs.iter().find(|d| d.name == *name).copied() else { return };
        let value = values.get(desc.name).copied().unwrap_or(desc.default);
        let set = |app: &mut App, value: f64| {
            app.act("fx.set_param", json!({ "fx": params.fx.to_string(), "param": desc.name, "value": value }))
        };
        match desc.unit {
            Unit::Toggle => set(self, if value >= 0.5 { 0.0 } else { 1.0 }),
            // A choice steps on to the next with each click, round to the first.
            Unit::Choice(names) => set(self, ((value.round() as usize + 1) % names.len()) as f64),
            _ if self.double(Clicked::Param(params.fx, desc.name), now) => {
                self.finish_level_edit(false);
                set(self, desc.default);
            }
            _ => {
                let on_value = value_rect(*row).contains(p);
                self.mixer.press = MixPress::Param { fx: params.fx, desc, at: p.x, orig: value, span: row.width(), on_value };
            }
        }
    }

    /// A press on a built-in's picture: an EQ band's handle to drag (twice resets the
    /// band), a loudness meter's Reset, an analyser's held peaks let go.
    fn press_view(&mut self, p: Pos2, view: Rect, fx: FxId, slot: &FxSlot, now: f64) {
        match builtin_name(slot) {
            Some("eq") => {
                let Some(bands) = eq_bands(slot) else { return };
                let plot = fxview::eq_plot(view);
                let Some(band) = fxview::eq_band_at(&plot, &bands, p) else { return };
                if self.double(Clicked::EqBand(fx, band), now) {
                    let defaults = eq::PARAMS[band * eq::PER_BAND as usize..(band + 1) * eq::PER_BAND as usize]
                        .iter()
                        .map(|d| format!("{}={}", d.name, d.default))
                        .collect::<Vec<_>>()
                        .join(" ");
                    self.act("fx.set_params", json!({ "fx": fx.to_string(), "values": defaults }));
                    return;
                }
                let b = bands[band];
                self.mixer.press = MixPress::EqBand { fx, band, at: p, orig: (b.freq, b.gain, b.q), plot };
                self.scroll_to_group(fx, band);
            }
            Some("loudness") if fxview::loudness_reset(view).contains(p) => {
                if let Some(readout) = self.engine.fx_readout(fx) {
                    readout.request_reset();
                }
            }
            Some("analyser") => self.clear_peaks(fx),
            _ => {}
        }
    }

    /// The EQ band whose handle is under `p` in the open panel.
    fn eq_handle_at(&self, layout: &MixerLayout, p: Pos2) -> Option<(FxId, usize)> {
        let params = layout.params.as_ref()?;
        let view = params.view.filter(|v| v.contains(p))?;
        let bands = self.find_fx(params.fx).and_then(|(_, slot)| eq_bands(&slot))?;
        fxview::eq_band_at(&fxview::eq_plot(view), &bands, p).map(|band| (params.fx, band))
    }

    /// Scrolls the open panel's rows to the group of band `band`, as its handle is taken.
    fn scroll_to_group(&mut self, fx: FxId, band: usize) {
        let Some(slot) = self.find_fx(fx).map(|(_, slot)| slot) else { return };
        let Some((descs, _)) = slot_params(&slot) else { return };
        let mut y = 0.0;
        let mut group = "";
        for desc in descs {
            if desc.group != group {
                if desc.id / eq::PER_BAND == band as u32 {
                    self.mixer.param_scroll = y;
                    return;
                }
                group = desc.group;
                y += HEADING_H;
            }
            y += PARAM_H;
        }
    }

    /// A click on the EQ thumbnail of a strip opens its first EQ, or adds one at the head
    /// of its chain and opens that.
    fn press_thumbnail(&mut self, track: Option<TrackId>) {
        if let Some(slot) = chain_of(self, track).iter().find(|s| builtin_name(s) == Some("eq")) {
            let fx = slot.id;
            self.open_params(if self.mixer.open_fx == Some(fx) { None } else { Some(fx) });
            return;
        }
        if let Some(id) = track {
            self.select_only(id);
        }
        self.act("fx.add", json!({ "kind": "eq", "track": chain_arg(track), "index": 0 }));
        if let Some(slot) = chain_of(self, track).iter().find(|s| builtin_name(s) == Some("eq")) {
            let fx = slot.id;
            self.open_params(Some(fx));
        }
    }

    /// Sets the Q of the EQ band under `p` by the wheel, as one step once it rests.
    fn wheel_q(&mut self, fx: FxId, band: usize, dy: f32, now: f64) {
        let Some(slot) = self.find_fx(fx).map(|(_, slot)| slot) else { return };
        let Some(bands) = eq_bands(&slot) else { return };
        let orig = match self.mixer.wheel_q {
            Some((f, b, orig, _)) if f == fx && b == band => orig,
            _ => {
                if self.mixer.wheel_q.take().is_some() {
                    self.session.commit_preview();
                }
                bands[band].q
            }
        };
        let desc = eq::PARAMS[band * eq::PER_BAND as usize + eq::Q as usize];
        let q = desc.value_at(desc.position(bands[band].q) + (dy / 600.0) as f64);
        self.mixer.wheel_q = Some((fx, band, orig, now));
        self.preview("fx.set_param", json!({ "fx": fx.to_string(), "param": desc.name, "value": q }));
    }

    /// The parameter of the open plug-in under `p` that can be set: not one it only reports.
    fn settable_param_at(&self, params: &ParamsLayout, p: Pos2) -> Option<(u32, Rect)> {
        if !params.list.contains(p) {
            return None;
        }
        let (id, row) = params.plugin_rows.iter().find(|(_, r)| r.contains(p))?;
        let info = self.mixer.plugin_params.iter().find(|i| i.id == *id)?;
        (!info.read_only).then_some((*id, *row))
    }

    fn press_plugin_param(&mut self, p: Pos2, params: &ParamsLayout, now: f64) {
        let fx = params.fx;
        if params.editor.is_some_and(|r| r.contains(p)) {
            return self.open_editor_of(fx);
        }
        if params.filter.is_some_and(|r| r.contains(p)) {
            self.mixer.filtering = true;
            return;
        }
        let Some((id, row)) = self.settable_param_at(params, p) else { return };
        let Some(info) = self.mixer.plugin_params.iter().find(|i| i.id == id).cloned() else { return };
        if self.double(Clicked::PluginParam(fx, id), now) {
            self.plugins.set_param(fx, id, info.default);
            return;
        }
        let value = self.plugins.param_value(fx, id).unwrap_or(info.default);
        let (range, stepped, span) = ((info.min, info.max), info.stepped, row.width());
        self.mixer.press = MixPress::PluginParam { fx, id, at: p.x, orig: value, value, range, stepped, span };
    }

    fn find_send(&self, send: SendId) -> Option<moody_model::Send> {
        let composition = self.session.project().composition(self.session.view().composition)?;
        composition.tracks_flat().into_iter().find_map(|(t, _)| t.props.sends.iter().find(|s| s.id == send).cloned())
    }

    fn mixer_drag(&mut self, p: Pos2, layout: &MixerLayout, mods: egui::Modifiers) {
        // ⇧ makes a drag finer, as it does everywhere a value is dragged.
        let scale = if mods.shift { 0.1 } else { 1.0 };
        // A press that has become a drag is not the first of a double click.
        let far = match self.mixer.press {
            MixPress::Fader { at, .. } | MixPress::Monitor { at, .. } => (p.y - at).abs() > 2.0,
            MixPress::Pan { at, .. } | MixPress::Send { at, .. } | MixPress::Param { at, .. } => (p.x - at).abs() > 2.0,
            MixPress::PluginParam { at, .. } => (p.x - at).abs() > 2.0,
            MixPress::Fx { moved, .. } => moved,
            MixPress::EqBand { at, .. } => (p - at).length() > 2.0,
            _ => false,
        };
        if far {
            self.mixer.clicked = None;
        }
        match self.mixer.press {
            MixPress::None | MixPress::Plus { .. } => {}
            MixPress::Grip { at, base } => {
                let most = (self.mixer.window_h - KEEP_TIMELINE).max(MIN_LOWER_H);
                self.lower_h = (base + at - p.y).clamp(MIN_LOWER_H, most);
            }
            // Where the pointer is back where it was pressed, the value is what it was:
            // a click is not an edit, and the law's round trip does not creep.
            MixPress::Monitor { at, orig, span } => {
                let db = if p.y == at { orig } else { fader_db(fader_pos(orig) + ((at - p.y) / span * scale) as f64) };
                self.set_monitor(|m| m.level_db = db, false);
            }
            MixPress::Fader { track, at, orig, span } => {
                let db = if p.y == at { orig } else { fader_db(fader_pos(orig) + ((at - p.y) / span * scale) as f64) };
                if p.y != at || self.session.previewing() {
                    self.set_level(track, db, true);
                }
            }
            MixPress::Pan { track, at, orig, span } => {
                if p.x == at && !self.session.previewing() {
                    return;
                }
                let pan = (orig + ((p.x - at) / span * 2.0 * scale) as f64).clamp(-1.0, 1.0);
                self.select_only(track);
                self.preview("track.set_pan", json!({ "pan": pan }));
            }
            MixPress::Send { send, at, orig, span } => {
                if p.x == at && !self.session.previewing() {
                    return;
                }
                let db = if p.x == at { orig } else { fader_db(fader_pos(orig) + ((p.x - at) / span * scale) as f64) };
                self.preview("send.set_level", json!({ "send": send.to_string(), "db": db }));
            }
            MixPress::Param { fx, desc, at, orig, span, .. } => {
                if p.x == at && !self.session.previewing() {
                    return;
                }
                // Along the unit's law: a frequency moves by octaves, a time by doublings.
                let value =
                    if p.x == at { orig } else { desc.value_at(desc.position(orig) + ((p.x - at) / span * scale) as f64) };
                self.preview("fx.set_param", json!({ "fx": fx.to_string(), "param": desc.name, "value": value }));
            }
            MixPress::EqBand { fx, band, at, orig: (freq, gain, q), plot } => {
                if p == at && !self.session.previewing() {
                    return;
                }
                let n = band + 1;
                let values = if mods.alt {
                    // ⌥: up and down is the Q, narrower upwards.
                    let desc = eq::PARAMS[band * eq::PER_BAND as usize + eq::Q as usize];
                    let q = desc.value_at(desc.position(q) + ((at.y - p.y) / 150.0 * scale) as f64);
                    format!("q_{n}={q}")
                } else {
                    let x = plot.x(freq) + (p.x - at.x) * scale;
                    let y = plot.y(gain) + (p.y - at.y) * scale;
                    let freq = plot.freq(x).clamp(20.0, 20_000.0);
                    let Some(bands) = self.find_fx(fx).and_then(|(_, slot)| eq_bands(&slot)) else { return };
                    let kind = bands[band].kind;
                    // A type with no gain moves sideways only.
                    let gain = if eq::has_gain(kind) { plot.db(y).clamp(-24.0, 24.0) } else { gain };
                    format!("freq_{n}={freq} gain_{n}={gain}")
                };
                self.preview("fx.set_params", json!({ "fx": fx.to_string(), "values": values }));
            }
            MixPress::PluginParam { fx, id, at, orig, value, range: (min, max), stepped, span } => {
                let mut next = (orig + ((p.x - at) / span * scale) as f64 * (max - min)).clamp(min, max);
                if stepped {
                    next = next.round();
                }
                if p.x == at {
                    next = orig;
                }
                if next != value {
                    self.plugins.set_param(fx, id, next);
                    if let MixPress::PluginParam { value, .. } = &mut self.mixer.press {
                        *value = next;
                    }
                }
            }
            MixPress::Fx { fx, at, moved, .. } => {
                if !moved && (p - at).length() < 4.0 {
                    return;
                }
                let drop = self.fx_drop(fx, p, layout);
                self.mixer.press = MixPress::Fx { fx, at, moved: true, drop };
            }
        }
    }

    /// Where a dragged fx would go if let go at `p`: into the fx list of the strip under it.
    /// None where it would stay as it is.
    fn fx_drop(&self, fx: FxId, p: Pos2, layout: &MixerLayout) -> Option<FxDrop> {
        let strip = layout.strip_at(p).filter(|s| s.fx_area.expand2(vec2(0.0, 6.0)).contains(p))?;
        let place = (((p.y - strip.fx_area.top()) / ROW_H).round().max(0.0) as usize).min(strip.fx.len()) + strip.fx_first;
        let from = chain_of(self, strip.track).iter().position(|s| s.id == fx);
        if from.is_some_and(|from| place == from || place == from + 1) {
            return None;
        }
        Some(FxDrop { chain: strip.track, place })
    }

    fn mixer_release(&mut self, at: Option<Pos2>) {
        match std::mem::replace(&mut self.mixer.press, MixPress::None) {
            MixPress::Plus { action, given, rect } => {
                if at.is_some_and(|p| rect.contains(p)) {
                    self.run_menu_with(action, given);
                }
            }
            MixPress::Fx { fx, moved: false, .. } => {
                // A click on the name opens its parameters, or closes them.
                self.open_params(if self.mixer.open_fx == Some(fx) { None } else { Some(fx) });
            }
            MixPress::Fx { fx, drop: Some(drop), .. } => {
                let same = chain_of(self, drop.chain).iter().position(|s| s.id == fx);
                // Counted in the chain without the fx, as `fx.move` places it.
                let index = match same {
                    Some(from) if drop.place > from => drop.place - 1,
                    _ => drop.place,
                };
                let mut args = json!({ "fx": fx.to_string(), "index": index });
                if same.is_none() {
                    args["track"] = json!(chain_arg(drop.chain));
                }
                self.act("fx.move", args);
            }
            // A click on a value, not a drag: it is typed in place.
            MixPress::Param { fx, desc, on_value: true, .. } if !self.session.previewing() => {
                let value = self.find_fx(fx).and_then(|(_, slot)| {
                    let name = builtin_name(&slot)?;
                    slot_params(&slot).map(|(descs, values)| (name, value_of(descs, values)(desc.id)))
                });
                if let Some((name, value)) = value {
                    let text = fxview::param_text(name, &desc, value).replace('−', "-");
                    let track = self.find_fx(fx).and_then(|(track, _)| track);
                    self.mixer.edit = Some(LevelEdit { track, text: TextField::selected(text), param: Some((fx, desc)) });
                }
            }
            // Kept once let go, not at every step of the drag.
            MixPress::Monitor { .. } => self.set_monitor(|_| {}, true),
            MixPress::None | MixPress::Grip { .. } | MixPress::Fx { .. } | MixPress::PluginParam { .. } => {}
            _ => self.session.commit_preview(),
        }
    }

    fn mixer_context(&mut self, p: Pos2, layout: &MixerLayout) {
        self.mixer.press = MixPress::None;
        self.finish_level_edit(true);
        let Some(strip) = layout.strip_at(p).cloned() else { return };
        let target = if let Some((fx, _)) = strip.fx.iter().find(|(_, r)| r.contains(p)) {
            match chain_of(self, strip.track).iter().any(|s| s.id == *fx && is_plugin(s)) {
                true => Target::Plugin(*fx),
                false => Target::Fx(*fx),
            }
        } else if let Some((send, _)) = strip.sends.iter().find(|(_, r)| r.contains(p)) {
            Target::Send(*send)
        } else if let Some(id) = strip.track {
            if !self.session.view().selection.tracks.contains(&id) {
                self.select_only(id);
            }
            Target::Strip
        } else {
            Target::Master
        };
        self.open_context_on(p, target);
    }

    // ---- drawing: nothing below changes any state ----------------------------------

    fn draw_mixer(&self, painter: &Painter, layout: &MixerLayout) {
        let t = &self.theme;
        let zone = layout.zone;
        painter.rect_filled(zone, 0.0, t.bg);
        // The top edge, which is dragged; lit while it is.
        let grip = matches!(self.mixer.press, MixPress::Grip { .. });
        painter.line_segment(
            [pos2(zone.left(), zone.top() + 0.5), pos2(zone.right(), zone.top() + 0.5)],
            Stroke::new(1.0, if grip { t.accent } else { t.line }),
        );
        let area = painter.with_clip_rect(layout.area.intersect(zone));
        let project = self.session.project();
        let flat: Vec<(&Track, usize)> =
            project.composition(self.session.view().composition).map(|c| c.tracks_flat()).unwrap_or_default();
        let colour_of = |n: usize, track: &Track| track.props.colour.map_or(t.tracks[n % t.tracks.len()], |c| [c.0, c.1, c.2]);
        for (folder, rect) in &layout.groups {
            let Some(n) = flat.iter().position(|(track, _)| track.id == *folder) else { continue };
            let colour = colour_of(n, flat[n].0);
            area.rect_filled(*rect, 6.0, tint(colour, 0.12, t.bg));
            area.rect_stroke(*rect, 6.0, Stroke::new(1.0, tint(colour, 0.35, t.bg)), StrokeKind::Inside);
        }
        for strip in &layout.strips {
            match strip.track {
                // A strip partly out of sight is left out, not cut.
                Some(_) if !strip.shown => {}
                Some(id) => {
                    let Some(n) = flat.iter().position(|(track, _)| track.id == id) else { continue };
                    self.draw_strip(&area, strip, Some(flat[n].0), colour_of(n, flat[n].0));
                }
                None => {
                    // What scrolls ends at a line; the column and the master stand past it.
                    let edge = layout.area.right() + GAP * 1.5;
                    painter.line_segment(
                        [pos2(edge, zone.top() + GRIP_H + 4.0), pos2(edge, zone.bottom() - 6.0)],
                        Stroke::new(1.0, t.line),
                    );
                    let accent = [t.text.r(), t.text.g(), t.text.b()];
                    self.draw_strip(painter, strip, None, accent);
                }
            }
        }
        self.draw_monitor(painter, &layout.monitor, matches!(self.mixer.press, MixPress::Monitor { .. }));
        if let Some(params) = &layout.params {
            self.draw_params(painter, params);
        }
        if let MixPress::Fx { moved: true, drop: Some(drop), .. } = &self.mixer.press
            && let Some(strip) = layout.strip(drop.chain)
        {
            let y = strip.fx_area.top() + drop.place.saturating_sub(strip.fx_first) as f32 * ROW_H;
            let line = [pos2(strip.fx_area.left(), y), pos2(strip.fx_area.right(), y)];
            let target = if strip.track.is_some() { &area } else { painter };
            target.line_segment(line, Stroke::new(2.0, t.accent));
        }
        // How far along the strips are, when they do not all fit.
        let bar = Rect::from_min_max(
            pos2(layout.area.left() + 4.0, zone.bottom() - 4.0),
            pos2(layout.area.right() - 4.0, zone.bottom() - 2.0),
        );
        crate::scroll::draw_bar(painter, t, bar, layout.area.width(), layout.content_w, layout.scroll_x);
    }

    fn draw_strip(&self, painter: &Painter, strip: &StripLayout, track: Option<&Track>, colour: [u8; 3]) {
        let t = &self.theme;
        let small = FontId::proportional(10.0);
        let body = FontId::proportional(11.0);
        let selected = track.is_some_and(|tr| self.session.view().selection.tracks.contains(&tr.id));
        // Marked by an outline: the header's fill would hide the buttons, drawn in `line`.
        painter.rect_filled(strip.rect, 4.0, t.strip);
        if selected {
            painter.rect_stroke(strip.rect, 4.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
        }
        // The thumbnail of its first EQ, outlined while that EQ is open.
        let first_eq = chain_of(self, strip.track).iter().find(|s| builtin_name(s) == Some("eq"));
        let bands = first_eq.and_then(|s| eq_bands(s).map(|b| (b, s.bypass)));
        if strip.eq.is_positive() {
            fxview::draw_eq_thumbnail(painter, t, strip.eq, bands.as_ref().map(|(b, bypass)| (&b[..], *bypass)));
        }
        if strip.eq.is_positive() && first_eq.is_some_and(|s| self.mixer.open_fx == Some(s.id)) {
            painter.rect_stroke(strip.eq, 3.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
        }
        let text_in = |r: Rect, x: f32, text: &str, font: &FontId, colour: Color32, align: Align2| {
            let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font.clone(), colour);
            job.wrap = egui::text::TextWrapping::truncate_at_width((r.right() - x - 2.0).max(0.0));
            let galley = painter.layout_job(job);
            let at = match align {
                Align2::CENTER_CENTER => pos2(r.center().x - galley.size().x * 0.5, r.center().y - galley.size().y * 0.5),
                _ => pos2(x, r.center().y - galley.size().y * 0.5),
            };
            painter.galley(at, galley, colour);
        };

        // The fx list: a switch that bypasses, and the name, dimmed when bypassed.
        let chain = chain_of(self, strip.track);
        for (id, row) in &strip.fx {
            let Some(slot) = chain.iter().find(|s| s.id == *id) else { continue };
            let open = self.mixer.open_fx == Some(*id);
            let dragged = matches!(&self.mixer.press, MixPress::Fx { fx, moved: true, .. } if fx == id);
            if open || dragged {
                painter.rect_filled(*row, 3.0, t.line);
            }
            let dot = pos2(row.left() + 6.0, row.center().y);
            match slot.bypass {
                true => painter.circle_stroke(dot, 2.5, Stroke::new(1.0, t.faint)),
                false => painter.circle_filled(dot, 3.0, t.meter),
            };
            // A slot whose fx is missing passes the sound through: marked, calmly, at the end;
            // so does one whose plug-in is still loading, with a mark that turns.
            let missing = self.why_missing(slot).is_some();
            let loading = !missing && self.plugins.is_loading(slot.id);
            let ink = if slot.bypass {
                t.faint
            } else if open {
                t.accent
            } else if missing || loading {
                t.dim
            } else {
                t.text
            };
            let name = if missing || loading { row.with_max_x(row.right() - 10.0) } else { *row };
            text_in(name, row.left() + 14.0, &slot_title(slot), &body, ink, Align2::LEFT_CENTER);
            if loading {
                let mark = pos2(row.right() - 4.0, row.center().y);
                // The missing mark's ring, faint, with a quarter of it in the name's ink going
                // round, slowly.
                painter.circle_stroke(mark, 4.0, Stroke::new(1.0, t.faint));
                let turn = painter.ctx().input(|i| i.time) * std::f64::consts::TAU * 0.8;
                let arc = (0..=8).map(|k| {
                    let a = (turn + k as f64 * 0.2) as f32;
                    mark + vec2(a.cos(), a.sin()) * 4.0
                });
                painter.add(egui::Shape::line(arc.collect(), Stroke::new(1.2, t.dim)));
            }
            if missing {
                let mark = pos2(row.right() - 4.0, row.center().y);
                // In the meters' warning colour: worth seeing, not an alarm.
                painter.circle_stroke(mark, 4.0, Stroke::new(1.0, t.meter_hot));
                painter.line_segment([mark - vec2(0.0, 2.0), mark + vec2(0.0, 0.5)], Stroke::new(1.2, t.meter_hot));
                painter.circle_filled(mark + vec2(0.0, 2.0), 0.6, t.meter_hot);
            }
        }
        text_in(strip.fx_add, strip.fx_add.left(), "+", &body, t.faint, Align2::CENTER_CENTER);
        // More slots than fit: how many are out of sight, and where the list is scrolled.
        if strip.fx_hidden > 0 {
            let more = format!("{} more", strip.fx_hidden);
            painter.text(
                pos2(strip.fx_add.right() - 1.0, strip.fx_add.center().y),
                Align2::RIGHT_CENTER,
                more,
                small.clone(),
                t.faint,
            );
            let (shown, all) = (strip.fx.len() as f32, (strip.fx.len() + strip.fx_hidden) as f32);
            let track = Rect::from_min_max(
                pos2(strip.fx_area.right() + 1.0, strip.fx_area.top()),
                pos2(strip.fx_area.right() + 2.5, strip.fx_add.top()),
            );
            let from = track.top() + track.height() * strip.fx_first as f32 / all;
            let thumb = Rect::from_min_max(pos2(track.left(), from), pos2(track.right(), from + track.height() * shown / all));
            painter.rect_filled(thumb, 1.0, t.faint);
        }
        let rule = strip.fx_area.bottom() + 2.0;
        painter.line_segment([pos2(strip.fx_area.left(), rule), pos2(strip.fx_area.right(), rule)], Stroke::new(1.0, t.line));

        // The sends: where to, and how loud, with a line for the level.
        let project = self.session.project();
        for (id, row) in &strip.sends {
            let Some(send) = track.and_then(|tr| tr.props.sends.iter().find(|s| s.id == *id)) else { continue };
            let to = project.track(send.to).map_or("?".to_string(), |tr| tr.props.name.clone());
            let ink = if send.mute { t.faint } else { t.text };
            let level = db_text(send.gain_db);
            let level_w = painter.layout_no_wrap(level.clone(), small.clone(), ink).size().x;
            let name_room = Rect::from_min_max(row.min, pos2(row.right() - level_w - 4.0, row.bottom()));
            text_in(name_room, row.left() + 2.0, &to, &small, ink, Align2::LEFT_CENTER);
            // A send taken before the fader says so in the accent.
            let level_ink = if send.mute {
                t.faint
            } else if send.pre {
                t.accent
            } else {
                t.dim
            };
            let bar_ink = if send.pre && !send.mute { t.accent } else { t.faint };
            painter.text(pos2(row.right() - 1.0, row.center().y), Align2::RIGHT_CENTER, level, small.clone(), level_ink);
            let y = row.bottom() - 1.5;
            let until = row.left() + row.width() * fader_pos(send.gain_db) as f32;
            painter.line_segment([pos2(row.left(), y), pos2(row.right(), y)], Stroke::new(1.0, t.meter_back));
            painter.line_segment([pos2(row.left(), y), pos2(until, y)], Stroke::new(1.0, bar_ink));
        }
        // Folded in a short zone: how many there are, dimmed when they are all muted.
        if let (Some(line), Some(track)) = (strip.sends_summary, track) {
            let n = track.props.sends.len();
            let ink = if track.props.sends.iter().all(|s| s.mute) { t.faint } else { t.dim };
            let text = format!("{n} send{}", if n == 1 { "" } else { "s" });
            text_in(line, line.left() + 2.0, &text, &small, ink, Align2::LEFT_CENTER);
        }
        if let Some(add) = strip.send_add {
            text_in(add, add.left(), "+", &body, t.faint, Align2::CENTER_CENTER);
        }

        // Where it goes: in the record colour when the device does not have those outputs.
        let (to, missing) = self.output_label(track);
        let routed = track.is_some_and(|tr| tr.props.output.is_some());
        let ink = if missing {
            t.armed
        } else if routed {
            t.accent
        } else {
            t.dim
        };
        text_in(strip.output, strip.output.left() + 2.0, &to, &small, ink, Align2::LEFT_CENTER);
        // Mono is said in the text's colour; stereo, what most tracks are, stays quiet.
        if let (Some(format), Some(track)) = (strip.format, track) {
            let mono = track.props.format == ChannelFormat::Mono;
            let (word, ink) = if mono { ("mono", t.text) } else { ("stereo", t.faint) };
            painter.text(pos2(format.right() - 1.0, format.center().y), Align2::RIGHT_CENTER, word, small.clone(), ink);
        }

        if let (Some(pan), Some(track)) = (strip.pan, track) {
            // The groove, lit from the middle to where the track stands, and the position
            // as text beside it, where no line crosses it.
            let groove = Rect::from_min_max(pan.min, pos2(pan.right() - 28.0, pan.bottom()));
            painter.rect_filled(groove, 2.0, t.groove);
            let mid = groove.center().x;
            let at = mid + (groove.width() * 0.5 - 2.0) * track.props.pan as f32;
            let lit = Rect::from_min_max(pos2(mid.min(at), groove.top() + 3.0), pos2(mid.max(at), groove.bottom() - 3.0));
            painter.rect_filled(lit, 0.0, t.faint);
            painter.line_segment([pos2(mid, groove.top() + 1.0), pos2(mid, groove.bottom() - 1.0)], Stroke::new(1.0, t.line));
            painter.line_segment([pos2(at, groove.top()), pos2(at, groove.bottom())], Stroke::new(2.0, t.dim));
            let ink = if track.props.pan == 0.0 { t.dim } else { t.text };
            painter.text(pos2(pan.right(), pan.center().y), Align2::RIGHT_CENTER, pan_text(track.props.pan), small.clone(), ink);
        }

        if let (Some(buttons), Some(track)) = (strip.buttons, track) {
            let p = &track.props;
            let states = [("ø", p.phase, t.accent), ("M", p.mute, t.muted), ("S", p.solo, t.solo), ("R", p.armed, t.armed)];
            // A click track records nothing: its arm button's place stays empty.
            let shown = if track.is_click() { 3 } else { 4 };
            for (button, (label, on, lit)) in buttons.into_iter().zip(states).take(shown) {
                painter.rect_filled(button, 3.0, if on { lit } else { t.line });
                painter.text(button.center(), Align2::CENTER_CENTER, label, small.clone(), if on { t.bg } else { t.dim });
            }
        }

        self.draw_fader(painter, strip);
        let reading = match strip.track {
            Some(id) => self.meter(id),
            None => Some(self.master_meter()),
        };
        if let Some(reading) = reading {
            // Read off the fader's scale; the bottom is empty, not the start of the law.
            let part = |db: f32| if db <= crate::meter::FLOOR { 0.0 } else { fader_pos(db as f64) as f32 };
            draw_meter_on(painter, strip.meter, &reading, t, &part);
        }

        // The level, or the field it is typed into.
        let level = self.level_of(strip.track);
        match self.mixer.edit.as_ref().filter(|e| e.track == strip.track && e.param.is_none()) {
            Some(edit) => {
                painter.rect_filled(strip.level, 3.0, t.bg);
                painter.rect_stroke(strip.level, 3.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
                let font = FontId::monospace(11.0);
                edit.text.paint(
                    &painter.with_clip_rect(strip.level),
                    pos2(strip.level.left() + 4.0, strip.level.center().y),
                    font,
                    t.text,
                    t.accent,
                    t.selection(),
                );
            }
            None => {
                let text = format!("{} dB", db_text(level));
                painter.text(strip.level.center(), Align2::CENTER_CENTER, text, FontId::monospace(11.0), t.text);
            }
        }

        // The name at the foot, in the track's colour over a band of it.
        let ink = Color32::from_rgb(colour[0], colour[1], colour[2]);
        let band = Rect::from_min_max(pos2(strip.name.left(), strip.name.bottom() - 3.0), strip.name.max);
        painter.rect_filled(band, egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, ink);
        let (name, muted) = match track {
            Some(track) => (track.props.name.as_str(), track.props.mute),
            None => ("Master", false),
        };
        let words = Rect::from_min_max(strip.name.min + vec2(4.0, 0.0), pos2(strip.name.right() - 4.0, band.top()));
        text_in(words, words.left(), name, &body, if muted { t.dim } else { ink }, Align2::CENTER_CENTER);
    }

    fn draw_fader(&self, painter: &Painter, strip: &StripLayout) {
        let t = &self.theme;
        let (foot, top) = strip.travel();
        let y_of = |db: f64| foot - (foot - top) * fader_pos(db) as f32;
        let x = strip.groove_x();
        // The scale: a line per mark, and its number where there is room for it.
        // The numbers most worth reading first; one that would crowd those already there
        // gives way, so that a short fader still shows −∞, 0 and −24.
        let mut labelled: Vec<f32> = Vec::new();
        for (db, label) in [
            (FLOOR_DB, "∞"),
            (0.0, "0"),
            (-24.0, "24"),
            (-12.0, "12"),
            (6.0, "6"),
            (-6.0, "6"),
            (-18.0, "18"),
            (-40.0, "40"),
            (12.0, "12"),
            (-60.0, "60"),
        ] {
            let y = y_of(db);
            let long = if db == 0.0 { 8.0 } else { 4.0 };
            painter.line_segment([pos2(x - 13.0 - long, y), pos2(x - 13.0, y)], Stroke::new(1.0, t.faint));
            if labelled.iter().all(|other| (y - other).abs() >= 11.0) {
                painter.text(pos2(x - 22.0, y), Align2::RIGHT_CENTER, label, FontId::proportional(9.0), t.faint);
                labelled.push(y);
            }
        }
        let groove = Rect::from_min_max(pos2(x - 2.0, top), pos2(x + 2.0, foot));
        painter.rect_filled(groove, 2.0, t.groove);
        let held = matches!(self.mixer.press, MixPress::Fader { track, .. } if track == strip.track);
        let y = y_of(self.level_of(strip.track));
        let cap = Rect::from_center_size(pos2(x, y), vec2(26.0, CAP_H));
        painter.rect_filled(cap, 2.0, if held { t.accent } else { t.cap });
        painter.line_segment([pos2(cap.left() + 3.0, y), pos2(cap.right() - 3.0, y)], Stroke::new(1.0, t.groove));
    }

    fn draw_params(&self, painter: &Painter, params: &ParamsLayout) {
        let t = &self.theme;
        painter.rect_filled(params.rect, 4.0, t.panel);
        painter.rect_stroke(params.rect, 4.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
        let Some((chain, slot)) = self.find_fx(params.fx) else { return };
        let head = pos2(params.rect.left() + 10.0, params.rect.top() + PARAMS_HEAD * 0.5 + 2.0);
        // The column is not beside the strip, so the head says whose fx it is.
        let owner = match chain {
            Some(id) => self.session.project().track(id).map_or(String::new(), |t| t.props.name.clone()),
            None if self.monitor_slot(params.fx).is_some() => "Monitor".into(),
            None => "Master".into(),
        };
        // The fx's name first; "bypassed" and whose it is after it, in what room is left.
        let right = params.rect.right() - 10.0;
        let small = FontId::proportional(10.0);
        let mut words = Vec::new();
        if slot.bypass {
            words.push(("bypassed".to_string(), small.clone(), t.faint));
        }
        words.push((owner, small.clone(), t.dim));
        let title = crate::scroll::fitted(painter, slot_title(&slot), FontId::proportional(12.0), t.text, right - head.x - 60.0);
        let mut x = head.x + title.size().x + 8.0;
        painter.galley(pos2(head.x, head.y - title.size().y * 0.5), title, t.text);
        for (text, font, ink) in words {
            if right - x < 24.0 || text.is_empty() {
                break;
            }
            let galley = crate::scroll::fitted(painter, text, font, ink, right - x);
            let w = galley.size().x;
            painter.galley(pos2(x, head.y - galley.size().y * 0.5), galley, ink);
            x += w + 8.0;
        }
        if is_plugin(&slot) {
            return self.draw_plugin_params(painter, params, &slot);
        }
        let Some((descs, values)) = slot_params(&slot) else {
            let at = pos2(head.x, head.y + PARAMS_HEAD);
            painter.text(at, Align2::LEFT_CENTER, "no parameters Moody can show", FontId::proportional(10.0), t.faint);
            return;
        };
        let name = builtin_name(&slot).unwrap_or("");
        if let Some(view) = params.view {
            self.draw_view(painter, view, params.fx, &slot, name);
        }
        let dragged = match &self.mixer.press {
            MixPress::Param { desc, .. } => Some(desc.name),
            _ => None,
        };
        let list = painter.with_clip_rect(params.list.intersect(painter.clip_rect()));
        let small = FontId::proportional(10.0);
        for (heading, row) in &params.headings {
            let y = row.bottom() - 6.0;
            let words = list.text(pos2(row.left(), y), Align2::LEFT_BOTTOM, heading, small.clone(), t.faint);
            list.line_segment([pos2(words.right() + 6.0, y - 5.0), pos2(row.right(), y - 5.0)], Stroke::new(1.0, t.line));
        }
        let editing = self.mixer.edit.as_ref().and_then(|e| e.param.filter(|(fx, _)| *fx == params.fx).map(|(_, d)| (d.name, e)));
        for (name_of_row, row) in &params.rows {
            let Some(desc) = descs.iter().find(|d| d.name == *name_of_row) else { continue };
            let value = values.get(desc.name).copied().unwrap_or(desc.default);
            let text = fxview::param_text(name, desc, value);
            let mid = row.top() + 11.0;
            list.text(pos2(row.left(), mid), Align2::LEFT_CENTER, desc.title, FontId::proportional(11.0), t.dim);
            if let Some((_, edit)) = editing.filter(|(n, _)| n == name_of_row) {
                let field = value_rect(*row).shrink2(vec2(0.0, 1.0));
                list.rect_filled(field, 3.0, t.bg);
                list.rect_stroke(field, 3.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
                let at = pos2(field.left() + 4.0, field.center().y);
                edit.text.paint(&list.with_clip_rect(field), at, FontId::monospace(11.0), t.text, t.accent, t.selection());
                continue;
            }
            if desc.unit.stepped() {
                let on = desc.unit == Unit::Toggle && value >= 0.5;
                let w = if desc.unit == Unit::Toggle { 40.0 } else { 96.0 };
                let button = Rect::from_min_max(pos2(row.right() - w, mid - 8.0), pos2(row.right(), mid + 8.0));
                list.rect_filled(button, 3.0, if on { t.accent } else { t.line });
                list.text(button.center(), Align2::CENTER_CENTER, text, small.clone(), if on { t.bg } else { t.text });
                continue;
            }
            let ink = if dragged == Some(desc.name) { t.accent } else { t.text };
            list.text(pos2(row.right(), mid), Align2::RIGHT_CENTER, text, FontId::monospace(11.0), ink);
            let bar = Rect::from_min_max(pos2(row.left(), row.top() + 22.0), pos2(row.right(), row.top() + 26.0));
            let part = desc.position(value) as f32;
            list.rect_filled(bar, 2.0, t.groove);
            list.rect_filled(Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * part, bar.bottom())), 2.0, ink);
            // Where the default is, so that it can be found again.
            let home = bar.left() + bar.width() * desc.position(desc.default) as f32;
            list.line_segment([pos2(home, bar.top() - 2.0), pos2(home, bar.bottom() + 2.0)], Stroke::new(1.0, t.faint));
        }
        self.draw_params_bar(painter, params);
    }

    /// How far down the rows of a panel are, when they do not all fit.
    fn draw_params_bar(&self, painter: &Painter, params: &ParamsLayout) {
        let (rect, list) = (params.rect, params.list);
        let track = Rect::from_min_max(pos2(rect.right() - 4.0, list.top() + 2.0), pos2(rect.right() - 2.5, list.bottom() - 2.0));
        crate::scroll::draw_bar(painter, &self.theme, track, list.height(), params.list_h, self.mixer.param_scroll);
    }

    /// A built-in's picture of itself, from its parameters and what it measures.
    fn draw_view(&self, painter: &Painter, view: Rect, fx: FxId, slot: &FxSlot, name: &str) {
        let t = &self.theme;
        let Some((descs, values)) = slot_params(slot) else { return };
        let value = value_of(descs, values);
        let readout = self.engine.fx_readout(fx);
        let rate = |at: usize| readout.as_ref().map_or(48_000.0, |r| r.get(at) as f64).max(8000.0);
        match name {
            "eq" => {
                let Some(bands) = eq_bands(slot) else { return };
                let held = match self.mixer.press {
                    MixPress::EqBand { fx: f, band, .. } if f == fx => Some(band),
                    _ => self.mixer.wheel_q.filter(|(f, ..)| *f == fx).map(|(_, band, ..)| band),
                };
                fxview::draw_eq(painter, t, view, &bands, rate(eq::RATE), self.spectrum_of(fx), held, slot.bypass);
            }
            "compressor" => fxview::draw_compressor(painter, t, view, &value, readout.as_deref()),
            "limiter" => fxview::draw_limiter(painter, t, view, readout.as_deref()),
            "reverb" => fxview::draw_reverb(painter, t, view, &value),
            "analyser" => fxview::draw_analyser(painter, t, view, self.spectrum_of(fx), rate(analyser::RATE), &value),
            "loudness" => fxview::draw_loudness(painter, t, view, readout.as_deref()),
            _ => {}
        }
    }
    /// A plug-in's panel below its head: why it does not run, or its tools and its
    /// parameters, each with the plug-in's own text for its value.
    fn draw_plugin_params(&self, painter: &Painter, params: &ParamsLayout, slot: &FxSlot) {
        let t = &self.theme;
        let fx = params.fx;
        let rect = params.rect;
        let small = FontId::proportional(10.0);
        // A few lines of text across the panel, from `y`; returns where they end.
        let say = |y: f32, text: &str, colour: Color32| {
            let mut job = egui::text::LayoutJob::single_section(
                text.to_string(),
                egui::TextFormat::simple(FontId::proportional(11.0), colour),
            );
            job.wrap.max_width = rect.width() - 20.0;
            let galley = painter.layout_job(job);
            let bottom = y + galley.size().y;
            painter.galley(pos2(rect.left() + 10.0, y), galley, colour);
            bottom
        };
        let below = rect.top() + PARAMS_HEAD + 4.0;
        if let Some(why) = self.why_missing(slot) {
            let end = say(below, &why, t.text);
            say(end + 8.0, "Its slot can still be bypassed, moved or removed.", t.faint);
            return;
        }
        if self.plugins.is_loading(fx) {
            let end = say(below, &format!("Loading {}…", slot.kind.name()), t.dim);
            say(end + 8.0, "Its slot passes the sound through until then.", t.faint);
            return;
        }
        let frozen = self
            .find_fx(fx)
            .is_some_and(|(chain, _)| chain.is_some_and(|t| self.freeze_state(t) == crate::freeze::FreezeState::Frozen));
        if frozen && !self.plugins.is_running(fx) {
            let end = say(below, "Unloaded: its track is frozen and plays what it rendered.", t.frozen);
            say(end + 8.0, "Unfreeze the track to load it again, with these settings.", t.faint);
            return;
        }
        if !self.plugins.is_running(fx) {
            let why = match self.engine.device() {
                None => "Not running: no audio device is open, so the plug-in has not been started. Its settings are kept.",
                Some(_) => "Not running yet: it starts when this composition plays.",
            };
            say(below, why, t.dim);
            return;
        }
        if let Some(editor) = params.editor {
            painter.rect_filled(editor, 3.0, t.line);
            painter.text(editor.center(), Align2::CENTER_CENTER, "Open editor", small.clone(), t.dim);
        }
        if let Some(field) = params.filter {
            let typing = self.mixer.filtering;
            painter.rect_filled(field, 3.0, t.bg);
            painter.rect_stroke(field, 3.0, Stroke::new(1.0, if typing { t.accent } else { t.line }), StrokeKind::Inside);
            let at = pos2(field.left() + 5.0, field.center().y);
            if self.mixer.filter.is_empty() && !typing {
                painter.text(at, Align2::LEFT_CENTER, "Filter", small.clone(), t.faint);
            } else {
                let caret = if typing { t.accent } else { Color32::TRANSPARENT };
                self.mixer.filter.paint(
                    &painter.with_clip_rect(field.shrink(1.0)),
                    at,
                    small.clone(),
                    t.text,
                    caret,
                    t.selection(),
                );
            }
        }
        let list = painter.with_clip_rect(params.list.intersect(painter.clip_rect()));
        for (module, row) in &params.headings {
            let y = row.bottom() - 6.0;
            let title = module.replace('/', " / ");
            let words = list.text(pos2(row.left(), y), Align2::LEFT_BOTTOM, title, small.clone(), t.faint);
            let x = if module.is_empty() { row.left() } else { words.right() + 6.0 };
            list.line_segment([pos2(x, y - 5.0), pos2(row.right(), y - 5.0)], Stroke::new(1.0, t.line));
        }
        let dragged = match self.mixer.press {
            MixPress::PluginParam { fx: held, id, value, .. } if held == fx => Some((id, value)),
            _ => None,
        };
        for (id, row) in &params.plugin_rows {
            let Some(info) = self.mixer.plugin_params.iter().find(|p| p.id == *id) else { continue };
            let held = dragged.filter(|(d, _)| d == id).map(|(_, v)| v);
            let value = held.or_else(|| self.plugins.param_value(fx, *id)).unwrap_or(info.default);
            let text = self.plugins.param_text(fx, *id, value).unwrap_or_else(|| format!("{value:.2}"));
            // What the plug-in only reports is dimmed and does not react.
            let (name_ink, ink) = match (info.read_only, held.is_some()) {
                (true, _) => (t.faint, t.faint),
                (false, true) => (t.dim, t.accent),
                (false, false) => (t.dim, t.text),
            };
            let mid = row.top() + 9.0;
            let shown = list.text(pos2(row.right(), mid), Align2::RIGHT_CENTER, text, FontId::monospace(10.0), ink);
            let mut job = egui::text::LayoutJob::simple_singleline(info.name.clone(), FontId::proportional(11.0), name_ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width((shown.left() - 6.0 - row.left()).max(0.0));
            let name = list.layout_job(job);
            list.galley(pos2(row.left(), mid - name.size().y * 0.5), name, name_ink);
            let bar = Rect::from_min_max(pos2(row.left(), row.top() + 19.0), pos2(row.right(), row.top() + 22.0));
            let span = info.max - info.min;
            let part = |v: f64| if span > 0.0 { ((v - info.min) / span).clamp(0.0, 1.0) as f32 } else { 0.0 };
            list.rect_filled(bar, 1.5, t.groove);
            let lit = Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * part(value), bar.bottom()));
            list.rect_filled(lit, 1.5, if info.read_only { t.faint } else { ink });
            if info.read_only {
                continue;
            }
            // A stepped one shows its steps when there are few enough to tell apart.
            if info.stepped && (1.0..=12.0).contains(&span) {
                for step in 0..=span as i64 {
                    let x = bar.left() + bar.width() * part(info.min + step as f64);
                    list.line_segment([pos2(x, bar.bottom() + 1.0), pos2(x, bar.bottom() + 3.0)], Stroke::new(1.0, t.faint));
                }
            }
            let home = bar.left() + bar.width() * part(info.default);
            list.line_segment([pos2(home, bar.top() - 2.0), pos2(home, bar.bottom() + 2.0)], Stroke::new(1.0, t.faint));
        }
        if params.plugin_rows.is_empty() {
            let none = if self.mixer.filter.text().trim().is_empty() { "No parameters to show" } else { "Nothing matches" };
            list.text(pos2(rect.left() + 10.0, params.list.top() + 12.0), Align2::LEFT_CENTER, none, small.clone(), t.faint);
        }
        self.draw_params_bar(painter, params);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fader_law_gives_most_of_its_travel_to_minus_24_to_plus_6_db_and_ends_in_silence() {
        assert_eq!(fader_db(0.0), FLOOR_DB);
        assert_eq!(fader_db(1.0), TOP_DB);
        assert!(fader_pos(6.0) - fader_pos(-24.0) > 0.7);
        for db in [-150.0, -90.0, -60.0, -24.0, -3.0, 0.0, 6.0, 12.0] {
            assert!((fader_db(fader_pos(db)) - db).abs() < 1e-9, "{db}");
        }
        let steps: Vec<f64> = (0..=100).map(|n| fader_db(n as f64 / 100.0)).collect();
        assert!(steps.windows(2).all(|w| w[1] > w[0]), "it only rises");
    }

    #[test]
    fn a_short_zone_folds_the_sends_then_drops_the_eq_then_shrinks_the_fx_and_keeps_the_fader() {
        let tall = strip_budget(600.0, 3, 2);
        assert_eq!(tall, Budget { eq: true, fx_rows: 4, send_rows: 3, folded: false });
        // Room for everything but the sends: they fold first.
        let h = KEEP + fxview::THUMB_H + 4.0 + 7.0 * ROW_H;
        assert_eq!(strip_budget(h - 1.0, 3, 2), Budget { eq: true, fx_rows: 4, send_rows: 1, folded: true });
        assert_eq!(strip_budget(KEEP + 5.0 * ROW_H, 3, 2), Budget { eq: false, fx_rows: 4, send_rows: 1, folded: true });
        assert_eq!(strip_budget(KEEP + 4.0 * ROW_H, 3, 2), Budget { eq: false, fx_rows: 3, send_rows: 1, folded: true });
        // The shortest zone holds the shortest strip, its fader at its least.
        let shortest = strip_budget(MIN_LOWER_H - ABOVE - BELOW, 12, 6);
        assert_eq!(shortest, Budget { eq: false, fx_rows: 2, send_rows: 1, folded: true });
    }

    #[test]
    fn a_level_is_shown_and_read_as_typed() {
        assert_eq!(
            (db_text(0.0), db_text(-3.04), db_text(2.5), db_text(FLOOR_DB)),
            ("0.0".into(), "−3.0".into(), "+2.5".into(), "−∞".into())
        );
        assert_eq!(parse_level("-3"), Some(-3.0));
        assert_eq!(parse_level("−4,5 dB"), Some(-4.5));
        assert_eq!(parse_level("-inf"), Some(FLOOR_DB));
        assert_eq!(parse_level("−∞"), Some(FLOOR_DB));
        assert_eq!(parse_level("-500"), Some(FLOOR_DB));
        assert_eq!(parse_level("loud"), None);
        assert_eq!((pan_text(0.0), pan_text(-0.3), pan_text(1.0)), ("C".into(), "L30".into(), "R100".into()));
    }
}
