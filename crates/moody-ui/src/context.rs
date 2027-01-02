//! Context menus (A-11): a right click, or a `⌃`-click that did not move, lists the actions
//! that apply to what is under the pointer. What is under it is made the target first, as
//! a plain click would; then the menu is a hand-written list of actions for that kind of
//! thing, run through the same path as the palette (`App::run_menu_with`).

use crate::app::App;
use crate::fademenu::{self, Peek};
use crate::field::TextField;
use crate::gestures::Kind;
use crate::gestures::overlays as places;
use crate::kit;
use crate::menu::MenuItem;
use crate::pointer::Part;
use eframe::egui::{self, Color32, FontId, Key, Pos2, Rect, pos2, vec2};
use moody_model::{AutoId, FxId, ItemId, LaneId, SectionId, SendId};
use serde_json::{Value, json};

const ROW_H: f32 = kit::menu::LINE_H;
/// What a line that is ticked begins with; its title is drawn after a column for it.
pub(crate) const TICK: &str = "✓ ";
const STRETCH_VERSION: &str = "item.set_stretch_version";
const SEPARATOR_H: f32 = kit::menu::SEPARATOR_H;
const PAD: f32 = kit::menu::PAD;
/// The room kept between the menu and the window's edge.
const MARGIN: f32 = 4.0;
/// Between a fade's menu and the row it is of.
const BESIDE_ROW: f32 = 4.0;

/// What the pointer was over when the menu was opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Target {
    Item,
    /// The corner or the handle of an item's fade in (true) or fade out.
    Fade(bool),
    Crossfade,
    /// An item in a lane row of a track with takes.
    TakeItem,
    /// The header of a lane row.
    TakeLane(LaneId),
    TrackHeader,
    Ruler,
    Section(SectionId),
    Marker(SectionId),
    /// A tempo point or a signature, by the bar it is at counted from 1.
    Tempo(u32),
    Signature(u32),
    /// A key change, by the bar it is at counted from 1.
    Key(u32),
    /// The part of the Sections, Signature or Tempo lane that holds nothing.
    SectionsLane,
    /// The Comments lane where it is empty.
    CommentsLane,
    SignatureLane,
    KeyLane,
    TempoLane,
    /// The part of a track lane that holds nothing.
    EmptyLane,
    /// A mixer strip of a track, which is selected first, as a header is.
    Strip,
    /// The sign of a printed track in its header.
    Printed(moody_model::TrackId),
    /// The master's strip, or its row under the tracks.
    Master,
    /// The monitor's row under the tracks.
    Monitor,
    /// The head of a headphone mix, and the outputs it plays to.
    Cue(moody_model::CueId),
    CueOutput(moody_model::CueId),
    /// An fx and a send on a strip; a plug-in's fx offers its editor too.
    Fx(FxId),
    Plugin(FxId),
    /// A pedal board: also the values shown on its face.
    Board(FxId),
    /// *A | B* in the bar of an fx's window (`App::two_settings_lines`).
    Settings(FxId),
    /// A value of a built-in, by its key: its row, its big button, its place in a picture; of
    /// a pedal board also a node's light.
    Value(FxId, &'static str),
    /// A pad of a Drum machine, from 0.
    Pad(FxId, usize),
    Send(SendId),
    /// An automation row, header or lane.
    Automation(AutoId),
    /// A click on an automation row's name: what it can move instead, and deleting it
    /// (`App::auto_param_lines`).
    AutoParam(AutoId),
    /// "Add automation" under a track's rows: its hidden rows, and what has no row yet
    /// (`App::auto_add_lines`).
    AutoAdd(moody_model::TrackId),
    /// A note or a hit in the Editor, which is selected first; and the notes' empty space.
    Notes,
    NotesEmpty,
    /// A controller event in a lane under the notes, selected first.
    ControlEvents,
    /// The labels of the global lanes, and the corner above the headers: the four lanes
    /// with ticks.
    GlobalLanes,
    /// The top bar's click button.
    Click,
    /// A bar of the click's bars, counted from 1.
    ClickBar(u32),
    /// The Editor's Grid button: its values and divisions, ticked (`App::grid_lines`).
    EditorGrid,
    /// The Editor's channel button: All channels, those the item uses, moving notes to
    /// another (`App::channel_lines`).
    EditorChannel,
    /// What a drum part follows (16b): the Follow view's source button.
    FollowSource,
    /// The drum map's name in the Editor's line: the maps, making and deleting them
    /// (`App::map_lines`); and the right click on a drum's name, by its pitch (`App::row_lines`).
    DrumMaps,
    DrumRow(u8),
    /// The name of one of the Editor's lanes under the notes, by its place from the top:
    /// what it shows, adding and removing one (`App::editor_lane_lines`).
    EditorLane(usize),
    /// The status line's layout chip: the layouts, Update, Save as and Delete
    /// (`App::layout_lines`).
    Layouts,
    /// The status line's message: the last twenty, newest first (`App::message_history_lines`).
    Messages,
    /// The status line's last undo step: the steps undo can take back (`App::undo_lines`).
    UndoHistory,
    /// The name of the MIDI controller drawn in its window (`App::controller_lines`), and a
    /// control there that plays several values (`App::control_lines`).
    Controllers,
    Control(crate::controller::drawing::Source),
    /// The tag of a footswitch or a pad that runs an action (`App::switch_lines`).
    Switch,
    /// The status line's plug-ins loading: each, loaded or not (`App::loading_lines`).
    Loading,
    /// The status line's DSP load: what each track costs (`App::cost_lines`).
    Costs,
    /// The Editor's Gain line ▾ on an audio item.
    GainLine,
    /// The Editor's Changes 3 items ▾ on a linked item.
    Linked,
    /// A message in the open conversation: its menu is made for it (`App::message_lines`).
    Message(moody_model::ConversationId, moody_model::EventId),
}

/// The id of a menu's line that only says something: choosing it runs nothing.
pub(crate) const NOTE: &str = "";

/// `›Title` opens a submenu and `‹` ends it, as in the menu bar's `MENUS`.
const ITEM: &[&str] = &[
    "item.split_at_cursor",
    "item.glue",
    "item.duplicate",
    "item.duplicate_linked",
    crate::commands::COPY_ITEMS,
    crate::commands::PASTE_ITEMS,
    "item.select_linked",
    "item.make_independent",
    "item.remove_silence",
    TOUCH_RANGE,
    TOUCH_UP,
    AS_RECORDED,
    CLEAR_MARKS,
    "-",
    "item.toggle_mute",
    "item.toggle_reverse",
    "-",
    "follow.new",
    "-",
    "›Gain",
    "item.set_gain",
    "item.even_out_levels",
    "‹",
    "›Fade in",
    fademenu::SET_IN,
    "‹",
    "›Fade out",
    fademenu::SET_OUT,
    "‹",
    "›Transients",
    "transients.toggle",
    "item.set_transient_sensitivity",
    "-",
    "item.split_at_transients",
    "item.quantize_transients",
    "item.align_to_track",
    "item.slice_to_pads",
    "‹",
    "›Stretch",
    "item.set_stretch",
    "item.toggle_varispeed",
    "-",
    "item.stretch_as_auto",
    "item.stretch_as_general",
    "item.stretch_as_voice",
    "item.stretch_as_chords",
    "-",
    "item.set_stretch_version",
    "-",
    "item.clear_warp",
    "‹",
    "›Grid from this take",
    "tempo.fit_to_take",
    "tempo.fit_to_take_half",
    "tempo.fit_to_take_double",
    "tempo.fit_to_take_steady",
    "-",
    "tempo.fit_to_take_later",
    "‹",
    "-",
    "groove.copy",
    crate::groovewindow::OPEN,
    "-",
    "item.render_in_place",
    crate::tomidi::OPEN,
    "item.flatten",
    "-",
    "comment.add",
    "item.rename",
    crate::mediapanel::FIND_FILE,
    crate::properties::PROPERTIES,
    "-",
    "item.delete",
];
const CROSSFADE: &[&str] =
    &[fademenu::SET_CROSS, "-", "crossfade.set_length", "-", "item.split_at_cursor", "item.toggle_mute", "-", "item.delete"];
const TAKE_ITEM: &[&str] = &[
    "item.split_at_cursor",
    TOUCH_RANGE,
    TOUCH_UP,
    AS_RECORDED,
    CLEAR_MARKS,
    "-",
    "item.toggle_mute",
    "item.toggle_reverse",
    "-",
    "›Gain",
    "item.set_gain",
    "‹",
    "›Fade in",
    fademenu::SET_IN,
    "‹",
    "›Fade out",
    fademenu::SET_OUT,
    "‹",
    "-",
    "groove.copy",
    crate::groovewindow::OPEN,
    "-",
    "item.render_in_place",
    crate::tomidi::OPEN,
    "item.flatten",
    "-",
    "comment.add",
    "item.rename",
    crate::mediapanel::FIND_FILE,
    crate::properties::PROPERTIES,
    "-",
    "item.delete",
];
const TAKE_LANE: &[&str] =
    &["lane.audition", "lane.rename", "lane.move", "-", "lanes.clean_up", "-", "lanes.toggle", "lanes.toggle_all"];
const TRACK_HEADER: &[&str] = &[
    "track.rename",
    "track.set_colour",
    "-",
    "track.toggle_mute",
    "track.toggle_solo",
    "track.toggle_arm",
    "-",
    "track.open_instrument",
    "track.toggle_freeze",
    "-",
    "track.add",
    "track.duplicate",
    "track.duplicate_empty",
    "follow.new",
    "-",
    "track.remove_silence",
    "-",
    "›Lanes and automation",
    "lanes.toggle",
    "lanes.clean_up",
    "-",
    "automation.add",
    "automation.set_mode",
    "‹",
    "›Presets",
    "track.save_preset",
    "track.apply_preset",
    "‹",
    "›Edit groups",
    "track.toggle_edit_as_one",
    "group.toggle",
    "group.toggle_suspended",
    "‹",
    "-",
    "track.hide",
    "track.show_only",
    "set.save",
    crate::commands::SHOW_PATH,
    "-",
    "comment.add",
    "-",
    "track.delete",
];
const RULER: &[&str] = &[
    "range.toggle",
    "range.clear",
    "range.from_selection",
    "-",
    "range.cut",
    "range.copy",
    "range.paste",
    "range.paste_linked",
    "range.delete_time",
    "range.insert_silence",
    "range.duplicate",
    "range.duplicate_linked",
    TOUCH_RANGE,
    "-",
    "transport.toggle_loop",
    crate::app::PRACTISE,
    "cursor.to_range_start",
    "-",
    "marker.add",
    "section.add",
    "comment.add",
    "-",
    "tempo.set",
    "tempo.set_signature",
];
const SECTION: &[&str] = &[
    "section.rename",
    "section.set_colour",
    "-",
    "range.from_section",
    "arrangement.add_entry",
    "comment.add",
    "-",
    "section.move_earlier",
    "section.move_later",
    "section.duplicate",
    "-",
    "section.add",
    "marker.add",
    "-",
    "section.remove",
    "section.delete_time",
];
const MARKER: &[&str] = &["section.rename", "section.set_colour", "-", "marker.add", "-", "section.remove"];
const TEMPO: &[&str] = &["tempo.set", "tempo.move_point", "tempo.remove_point", "-", "click.toggle"];
const SIGNATURE: &[&str] = &["tempo.set_signature", "tempo.move_signature", "tempo.remove_signature"];
const SECTIONS_LANE: &[&str] =
    &["section.add", "marker.add", "-", "cursor.previous_section", "cursor.next_section", "-", "range.from_selection"];
/// Add comment here: on the range when the playhead, put there, is in it, else on that place.
const COMMENTS_LANE: &[&str] = &["comment.add", "-", "comment.previous", "comment.next"];
const SIGNATURE_LANE: &[&str] = &["tempo.set_signature"];
const KEY: &[&str] = &["key.set", "key.move", "key.remove"];
const KEY_LANE: &[&str] = &["key.set"];
const TEMPO_LANE: &[&str] = &["tempo.set", "-", "click.toggle", "click.add_region"];
const CLICK: &[&str] = &["click.panel"];
const CLICK_BAR: &[&str] = &["click.spread_bar", "click.reset_pitches", "-", "click.reset_bar"];
const EMPTY_LANE: &[&str] = &[
    "select.all_items",
    "range.from_selection",
    "range.clear",
    "-",
    crate::commands::PASTE_ITEMS,
    "-",
    "range.cut",
    "range.copy",
    "range.paste",
    "range.paste_linked",
    "range.delete_time",
    "range.insert_silence",
    "range.duplicate",
    "range.duplicate_linked",
    TOUCH_RANGE,
    "-",
    "marker.add",
    "section.add",
    "comment.add",
    "-",
    "track.add",
    "track.add_from_preset",
    "lanes.toggle_all",
    "track.show_all",
    "-",
    "view.zoom_in",
    "view.zoom_out",
];
const STRIP: &[&str] = &[
    "track.rename",
    "track.set_colour",
    "-",
    "track.toggle_mute",
    "track.toggle_solo",
    "track.toggle_arm",
    "track.toggle_phase",
    "-",
    "track.open_instrument",
    "track.toggle_freeze",
    "-",
    "fx.add",
    "send.add",
    "track.set_output",
    "track.set_format",
    "-",
    "›Presets",
    "track.save_preset",
    "track.apply_preset",
    "‹",
    "-",
    "track.hide",
    "track.show_only",
    crate::commands::SHOW_PATH,
    "-",
    "track.delete",
];
/// After a line per lane, which `context_lines` puts first.
const GLOBAL_LANES: &[&str] = &[crate::lanes::TOGGLE_ALL];
const GAIN_LINE: &[&str] = &["item.clear_gain_line", "item.even_out_words"];
/// On an item with a mark where it clipped or dropped out.
const CLEAR_MARKS: &str = "item.clear_marks";
const TOUCH_UP: &str = "item.touch_up";
const AS_RECORDED: &str = "item.as_recorded";
/// While the range is short enough to be drawn again from what is around it.
const TOUCH_RANGE: &str = "range.touch_up";
const LINKED: &[&str] = &["item.select_linked", "item.make_independent"];
const MASTER: &[&str] = &["master.set_gain", "fx.add", "track.set_output", "-", TOGGLE_HIDDEN];
const MONITOR: &[&str] = &[
    "monitor.set_level",
    "-",
    "monitor.toggle_mute",
    "monitor.toggle_dim",
    "monitor.toggle_mono",
    "monitor.toggle_swap",
    "-",
    "monitor.add_fx",
    "monitor.toggle_fx_bypass",
    "-",
    crate::referencewindow::TOGGLE,
    crate::referencewindow::WINDOW,
    crate::cuewindow::TOGGLE,
    "-",
    TOGGLE_HIDDEN,
];
/// On the master and the monitor: hides or shows the row of that one under the tracks.
const TOGGLE_HIDDEN: &str = "track.toggle_hidden";
const FX: &[&str] =
    &[crate::mixer::OPEN_WINDOW, "fx.replace", "-", "fx.toggle_bypass", "fx.other_setting", "fx.match_level", "-", "fx.remove"];
const BOARD: &[&str] = &[
    crate::mixer::OPEN_WINDOW,
    "fx.replace",
    "-",
    "board.toggle_exposed",
    "board.rename_exposed",
    "-",
    "fx.toggle_bypass",
    "fx.other_setting",
    "fx.match_level",
    "-",
    "fx.remove",
];
/// After what can be learnt for a pedal board's value and what plays it (`mixer/ties.rs`).
const BOARD_VALUE: &[&str] = &["board.toggle_exposed", "board.rename_exposed"];
const DRUM_PAD: &[&str] = &[
    "drums.set_pad_sound",
    "drums.rename_pad",
    "drums.set_pad_key",
    "drums.set_pad_choke",
    "-",
    "drums.pad_to_track",
    "drums.pad_to_kit",
    "-",
    "drums.clear_pad",
    "-",
    "drums.set_kit",
];
const PLUGIN: &[&str] =
    &[crate::commands::OPEN_EDITOR, "-", "fx.toggle_bypass", "fx.other_setting", "fx.match_level", "-", "fx.remove"];
/// What a selected note's menu does, the Editor menu's lines for notes.
const NOTES: &[&str] = &[
    "note.cut",
    "note.copy",
    "note.paste",
    "note.duplicate",
    "-",
    "note.quantize",
    "note.transpose",
    "note.toggle_mute",
    "note.set_channel",
    "-",
    "groove.copy",
    crate::groovewindow::OPEN,
    "-",
    "›Velocity",
    "note.set_velocity",
    "note.adjust_velocity",
    "note.level_velocity",
    "note.tilt_velocity",
    "‹",
    "-",
    "note.delete",
];
const NOTES_EMPTY: &[&str] = &["note.paste", "editor.select_all", "-", "note.add"];
const CONTROL_EVENTS: &[&str] =
    &["control.cut", "control.copy", "control.paste", "-", "control.set_value", "control.to_automation", "-", "control.delete"];
const SEND: &[&str] = &["send.toggle_pre", "send.toggle_mute", "-", "send.remove"];
const AUTOMATION: &[&str] = &[
    "automation.clear_range",
    "automation.move_range",
    "-",
    "automation.set_mode",
    "automation.add",
    "automation.toggle",
    "-",
    "automation.rename",
    "automation.toggle_bypass",
    "automation.hide",
    "automation.to_items",
    "automation.remove",
];

/// Every list above, for the test that all their ids exist.
#[cfg(test)]
pub(crate) const LISTS: &[&[&str]] = &[
    BOARD,
    BOARD_VALUE,
    DRUM_PAD,
    ITEM,
    CROSSFADE,
    TAKE_ITEM,
    TAKE_LANE,
    TRACK_HEADER,
    RULER,
    SECTION,
    MARKER,
    TEMPO,
    SIGNATURE,
    SECTIONS_LANE,
    COMMENTS_LANE,
    SIGNATURE_LANE,
    KEY,
    KEY_LANE,
    TEMPO_LANE,
    EMPTY_LANE,
    STRIP,
    MASTER,
    MONITOR,
    FX,
    PLUGIN,
    SEND,
    AUTOMATION,
    GLOBAL_LANES,
    NOTES,
    NOTES_EMPTY,
    CONTROL_EVENTS,
];

impl Target {
    fn list(self) -> &'static [&'static str] {
        match self {
            Target::Item => ITEM,
            Target::Fade(true) => &[fademenu::SET_IN],
            Target::Fade(false) => &[fademenu::SET_OUT],
            Target::Crossfade => CROSSFADE,
            Target::TakeItem => TAKE_ITEM,
            Target::TakeLane(_) => TAKE_LANE,
            Target::TrackHeader => TRACK_HEADER,
            Target::Ruler => RULER,
            Target::Section(_) => SECTION,
            Target::Marker(_) => MARKER,
            Target::Tempo(_) => TEMPO,
            Target::Signature(_) => SIGNATURE,
            Target::SectionsLane => SECTIONS_LANE,
            Target::CommentsLane => COMMENTS_LANE,
            Target::SignatureLane => SIGNATURE_LANE,
            Target::Key(_) => KEY,
            Target::KeyLane => KEY_LANE,
            Target::TempoLane => TEMPO_LANE,
            Target::EmptyLane => EMPTY_LANE,
            Target::Strip => STRIP,
            Target::Master => MASTER,
            Target::Monitor => MONITOR,
            Target::Fx(_) => FX,
            Target::Plugin(_) => PLUGIN,
            Target::Board(_) => BOARD,
            Target::Value(..) | Target::Printed(_) | Target::Settings(_) => &[],
            Target::Pad(..) => DRUM_PAD,
            Target::Send(_) => SEND,
            Target::Automation(_) => AUTOMATION,
            Target::Notes => NOTES,
            Target::NotesEmpty => NOTES_EMPTY,
            Target::ControlEvents => CONTROL_EVENTS,
            Target::GlobalLanes => GLOBAL_LANES,
            Target::GainLine => GAIN_LINE,
            Target::Linked => LINKED,
            Target::Message(..)
            | Target::AutoParam(_)
            | Target::AutoAdd(_)
            | Target::EditorGrid
            | Target::EditorChannel
            | Target::FollowSource
            | Target::DrumMaps
            | Target::DrumRow(_)
            | Target::EditorLane(_)
            | Target::Layouts
            | Target::Messages
            | Target::UndoHistory
            | Target::Controllers
            | Target::Cue(_)
            | Target::CueOutput(_)
            | Target::Control(_)
            | Target::Switch
            | Target::Loading
            | Target::Costs => &[],
            Target::Click => CLICK,
            Target::ClickBar(_) => CLICK_BAR,
        }
    }

    /// What the target already says about the actions it is offered: an entry takes those
    /// of these arguments that it has, and then needs no asking for them.
    fn given(self) -> Value {
        match self {
            // Add comment is on what the menu was opened on.
            Target::Item | Target::TakeItem => json!({ "open": true, "on": "items" }),
            Target::TrackHeader => json!({ "on": "track" }),
            Target::Ruler | Target::EmptyLane => json!({ "on": "here" }),
            Target::TakeLane(id) => json!({ "lane": id.to_string() }),
            Target::Section(id) => json!({ "id": id.to_string(), "section": id.to_string(), "on": "section" }),
            Target::Marker(id) => json!({ "id": id.to_string() }),
            Target::Tempo(bar) | Target::Signature(bar) | Target::Key(bar) | Target::ClickBar(bar) => {
                json!({ "at_bar": bar, "from_bar": bar })
            }
            Target::CommentsLane => json!({ "on": "here" }),
            Target::Master => json!({ "track": "master", "only": false }),
            Target::Monitor => json!({ "track": "monitor", "only": false }),
            Target::Value(id, key) => json!({ "fx": id.to_string(), "key": key }),
            Target::Pad(id, pad) => json!({ "fx": id.to_string(), "pad": pad + 1 }),
            Target::Fx(id) | Target::Plugin(id) | Target::Board(id) | Target::Settings(id) => json!({ "fx": id.to_string() }),
            Target::Send(id) => json!({ "send": id.to_string() }),
            Target::Automation(id) => json!({ "lane": id.to_string() }),
            _ => Value::Null,
        }
    }
}

/// An open context menu.
pub(crate) struct ContextMenu {
    at: Pos2,
    target: Target,
    /// The highlighted line: under the pointer when it last moved, or reached by keys.
    selected: Option<usize>,
    /// Opened this frame: the press that opened it is not for its lines.
    fresh: bool,
    /// Where it was drawn last frame.
    frame: Rect,
    /// The line whose submenu is open, the highlighted line in it, and where it was drawn.
    open: Option<usize>,
    sub_selected: Option<usize>,
    sub_frame: Rect,
    /// The line the pointer rests on, and since when: resting `REST` opens its submenu.
    rest: Option<(usize, f64)>,
    /// What was typed to filter it, and where the whole menu stood when the typing began:
    /// filtered, it keeps that top-left corner and at least that width.
    query: TextField,
    whole: Option<Rect>,
    /// The top and foot of the row a fade's menu is of, which it leaves in sight.
    clear: Option<(f32, f32)>,
    /// The fades it is about, as they are drawn while it is open.
    peek: Option<Peek>,
}

/// A line the filter found: the line, the submenu it is in, and the letters that matched.
struct Found {
    line: (MenuItem, Value),
    within: Option<&'static str>,
    hits: Vec<usize>,
}

/// The line that offers the palette when the filter finds nothing in the menu.
const SEARCH: &str = "menu.search_everywhere";

/// How long the pointer rests on a line before its submenu opens, or another closes.
const REST: f64 = 0.15;

impl ContextMenu {
    fn new(at: Pos2, target: Target) -> Self {
        let (open, sub_selected, rest) = (None, None, None);
        let (query, whole) = (TextField::default(), None);
        let (sub_frame, frame) = (Rect::NOTHING, Rect::NOTHING);
        let (selected, fresh, clear, peek) = (None, true, None, None);
        Self { at, target, selected, fresh, frame, open, sub_selected, sub_frame, rest, query, whole, clear, peek }
    }
}

impl App {
    /// What the open menu lists, with the arguments each line is run with.
    fn context_lines(&self, menu: &ContextMenu) -> Vec<(MenuItem, Value)> {
        let mut lines = self.target_menu(menu);
        let heading = self.context_heading(menu.target).filter(|_| !lines.is_empty());
        if let Some(heading) = heading {
            lines.insert(0, (MenuItem::Heading(heading), Value::Null));
        }
        lines
    }

    /// What the menu of `target` is headed with: the thing's name, or what its lines are.
    /// Nothing where it would only say where the pointer is: a track's empty lane, the ruler.
    fn context_heading(&self, target: Target) -> Option<String> {
        let (project, selection) = (self.session.project(), &self.session.view().selection);
        let track = |id| project.track(id).map(|t| t.props.name.clone());
        Some(match target {
            Target::Item | Target::TakeItem => match selection.items.len() {
                1 => self.item_name(project.item(*selection.items.first()?)?.item),
                n => format!("{n} items"),
            },
            Target::Fade(inward) => self.fade_heading(inward),
            Target::Crossfade => "Crossfade".into(),
            Target::TakeLane(id) => project.tracks_flat().into_iter().find_map(|(t, _)| t.lane(id).map(|l| l.name.clone()))?,
            Target::TrackHeader | Target::Strip => match selection.tracks.len() {
                1 => track(*selection.tracks.first()?)?,
                n => format!("{n} tracks"),
            },
            Target::Section(id) | Target::Marker(id) => project.props.sections.iter().find(|s| s.id == id)?.name.clone(),
            Target::Tempo(bar) => format!("Tempo at bar {bar}"),
            Target::Signature(bar) => format!("Signature at bar {bar}"),
            Target::Key(bar) => format!("Key at bar {bar}"),
            Target::ClickBar(bar) => format!("Bar {bar}"),
            Target::SectionsLane => "Sections lane".into(),
            Target::CommentsLane => "Comments lane".into(),
            Target::SignatureLane => "Signature lane".into(),
            Target::KeyLane => "Key lane".into(),
            Target::TempoLane => "Tempo lane".into(),
            Target::Printed(id) => format!("{} plays", track(id)?),
            Target::Master => "Master".into(),
            Target::Monitor => "Monitor".into(),
            Target::Fx(id) | Target::Plugin(id) | Target::Board(id) | Target::Settings(id) => {
                let (chain, _) = self.find_fx(id)?;
                format!("{} · {}", crate::mixer::fx_title(self, id)?, self.fx_place_name(chain, id))
            }
            Target::Pad(_, pad) => format!("Pad {}", pad + 1),
            Target::Send(id) => {
                let sends = |t: &moody_model::Track| t.props.sends.iter().find(|s| s.id == id).map(|s| s.to);
                let to = project.tracks_flat().into_iter().find_map(|(t, _)| sends(t))?;
                format!("→ {}", track(to)?)
            }
            Target::Automation(id) => self.auto_lane(id)?.1.name.clone(),
            Target::Notes => "Notes".into(),
            Target::ControlEvents => "Controller events".into(),
            Target::GlobalLanes => "Global lanes".into(),
            Target::Click => "Click".into(),
            Target::EditorGrid => "The Editor’s grid".into(),
            Target::EditorChannel => "Channel shown and edited".into(),
            Target::FollowSource => "Follows".into(),
            Target::DrumMaps => "Drum map".into(),
            Target::DrumRow(pitch) => {
                let key = crate::editor::pitch_name(pitch);
                self.drum_name(pitch).map_or(key.clone(), |name| format!("{name} · {key}"))
            }
            Target::EditorLane(_) => "This lane shows".into(),
            Target::Layouts => "Layouts".into(),
            Target::Messages => "Messages".into(),
            Target::UndoHistory => "Undo".into(),
            Target::Controllers => "MIDI controller".into(),
            Target::Cue(id) => self.cue_heading(id)?,
            Target::CueOutput(id) => format!("{} plays to", self.cue_heading(id)?),
            Target::Control(source) => self.control_heading(source),
            Target::Switch => self.switch_heading()?,
            Target::Loading => "Plug-ins".into(),
            Target::Costs => "What each track costs".into(),
            Target::GainLine => "Gain line".into(),
            Target::Linked => format!("{} linked items", self.linked_count()),
            Target::Ruler | Target::EmptyLane | Target::NotesEmpty => return None,
            // They head their own lines.
            Target::AutoParam(_) | Target::AutoAdd(_) => return None,
            Target::Value(..) | Target::Message(..) => return None,
        })
    }

    /// How many items hold the music of the selected ones, themselves among them; 0 when
    /// none is linked.
    fn linked_count(&self) -> usize {
        moody_core::link::with_copies(self.session.project(), &self.session.view().selection.items).len()
    }

    /// The lines of the menu, its heading aside.
    fn target_menu(&self, menu: &ContextMenu) -> Vec<(MenuItem, Value)> {
        let given = menu.target.given();
        let entries = self.entries();
        let mut lines: Vec<(MenuItem, Value)> = Vec::new();
        if menu.target == Target::GlobalLanes {
            lines = self.lane_lines();
        }
        if menu.target == Target::EditorGrid {
            lines = self.grid_lines();
        }
        if menu.target == Target::EditorChannel {
            lines = self.channel_lines();
        }
        if menu.target == Target::FollowSource {
            lines = self.follow_source_lines();
        }
        if menu.target == Target::DrumMaps {
            lines = self.map_lines();
        }
        if let Target::DrumRow(pitch) = menu.target {
            lines = self.row_lines(pitch);
        }
        if let Target::EditorLane(n) = menu.target {
            lines = self.editor_lane_lines(n);
        }
        if let Target::Message(conversation, message) = menu.target {
            lines = self.message_lines(conversation, message);
        }
        if menu.target == Target::Layouts {
            lines = self.layout_lines();
        }
        match menu.target {
            Target::AutoParam(lane) => lines = self.auto_param_lines(lane),
            Target::AutoAdd(track) => lines = self.auto_add_lines(track),
            Target::Messages => lines = self.message_history_lines(),
            Target::UndoHistory => lines = self.undo_lines(),
            Target::Controllers => lines = self.controller_lines(),
            Target::Cue(id) => lines = self.cue_lines(id),
            Target::CueOutput(id) => lines = self.cue_output_lines(id),
            Target::Control(source) => lines = self.control_lines(source),
            Target::Switch => lines = self.switch_lines(),
            Target::Loading => lines = self.loading_lines(),
            Target::Costs => lines = self.cost_lines(),
            Target::Value(fx, key) => lines = self.value_lines(fx, key),
            Target::Settings(fx) => lines = self.two_settings_lines(fx),
            Target::Printed(track) => lines = self.print_lines(track),
            _ => {}
        }
        let board = |fx| self.find_fx(fx).is_some_and(|(_, slot)| moody_core::board::is_board(&slot));
        let list = match menu.target {
            Target::Value(fx, _) if board(fx) => BOARD_VALUE,
            target => target.list(),
        };
        let made = crate::menu::tree(list, &mut |id| {
            // Finding a file is offered only on an item whose file is missing.
            if id == crate::mediapanel::FIND_FILE && self.selected_offline().is_none() {
                return Vec::new();
            }
            // The linked items' lines only on one of them.
            if LINKED.contains(&id) && self.linked_count() == 0 {
                return Vec::new();
            }
            let applies = match id {
                CLEAR_MARKS => self.session.has_marks(),
                TOUCH_UP => self.session.can_touch_up(),
                AS_RECORDED => self.session.is_touched_up(),
                TOUCH_RANGE => !self.session.range_spots().is_empty(),
                _ => true,
            };
            if !applies {
                return Vec::new();
            }
            // Not of what only measures, nor of an instrument, which nothing goes into.
            if let Target::Fx(fx) | Target::Plugin(fx) | Target::Board(fx) = menu.target
                && (id == "fx.other_setting" && self.settings_of(fx).is_none()
                    || id == "fx.match_level" && !self.session.can_match(fx))
            {
                return Vec::new();
            }
            // The stretching's versions, a line each, where there is more than one.
            if id == STRETCH_VERSION {
                return self.stretch_version_lines();
            }
            // A fade's shapes, its length and taking it away; a crossfade's shapes.
            if let Some(inward) = fademenu::side(id) {
                return self.fade_lines(inward);
            }
            if id == fademenu::SET_CROSS {
                return self.crossfade_lines();
            }
            // A command only menus reach is found too: the plug-in's editor.
            let Some(entry) = entries.iter().copied().find(|e| e.id == id).or_else(|| self.entry_of(id)) else {
                return Vec::new();
            };
            vec![self.menu_item(&entry, &self.context_args(&given, &entry))]
        });
        lines.extend(made.into_iter().map(|item| {
            let args = self.line_args(&entries, &given, &item);
            (item, args)
        }));
        while lines.last().is_some_and(|(item, _)| *item == MenuItem::Separator) {
            lines.pop();
        }
        // How many items the selected ones are linked with, themselves among them.
        for (item, _) in &mut lines {
            if let MenuItem::Action { id: "item.select_linked", title, .. } = item {
                *title = format!("Select the {} linked items", self.linked_count());
            }
        }
        // A header's line says what freezing would do to its tracks, and why it cannot.
        if menu.target == Target::TrackHeader {
            let (says, can) = self.freeze_line();
            for (item, _) in &mut lines {
                if let MenuItem::Action { id: "track.toggle_freeze", title, enabled, .. } = item {
                    (*title, *enabled) = (says.clone(), can && *enabled);
                }
            }
        }
        // So does the line that hides the master's or the monitor's row.
        let end = match menu.target {
            Target::Master => Some("master"),
            Target::Monitor => Some("monitor"),
            _ => None,
        };
        for (item, _) in &mut lines {
            if let (Some(end), MenuItem::Action { id: TOGGLE_HIDDEN, title, .. }) = (end, item) {
                *title = format!("{} {end} track", if self.end_hidden(end) { "Show" } else { "Hide" });
            }
        }
        // `⌃G` says what it will do.
        let any = crate::lanes::GlobalLane::ALL.into_iter().any(|lane| self.shown_lanes().has(lane));
        for (item, _) in &mut lines {
            if let MenuItem::Action { id: crate::lanes::TOGGLE_ALL, title, .. } = item {
                *title = if any { "Hide all global lanes" } else { "Show the global lanes" }.into();
            }
        }
        lines
    }

    /// What the filter finds in the menu and its submenus, best first; what cannot be
    /// chosen now last. When it finds nothing, a line saying so and one that carries what
    /// was typed to the palette.
    fn found_lines(&self, menu: &ContextMenu) -> Vec<Found> {
        let query = menu.query.text().trim().to_lowercase();
        let mut all: Vec<((MenuItem, Value), Option<&'static str>)> = Vec::new();
        for line in self.context_lines(menu) {
            match line.0 {
                MenuItem::Sub { title, .. } => {
                    all.extend(self.sub_lines(menu, &line).into_iter().map(|inner| (inner, Some(title))))
                }
                MenuItem::Action { .. } => all.push((line, None)),
                MenuItem::Separator | MenuItem::Heading(_) => {}
            }
        }
        let mut found: Vec<(i32, Found)> = (all.into_iter())
            .filter_map(|(line, within)| {
                let MenuItem::Action { id, title, enabled, .. } = &line.0 else { return None };
                let bare = title.strip_prefix(TICK).unwrap_or(title);
                let own = crate::commands::fuzzy_at(&query, bare);
                // A fade's lines do not say they are of one: found by their submenu's name
                // too, in their own order, or by both.
                let whole = within.filter(|_| fademenu::side(id).is_some()).and_then(|within| {
                    if let Some((score, _)) = crate::commands::fuzzy_at(&query, within) {
                        return Some((score, Vec::new()));
                    }
                    let (score, hits) = crate::commands::fuzzy_at(&query, &format!("{within} {bare}"))?;
                    let before = within.chars().count() + 1;
                    Some((score, hits.into_iter().filter_map(|n| n.checked_sub(before)).collect()))
                });
                let (score, hits) = own.into_iter().chain(whole).max_by_key(|(score, _)| *score)?;
                Some((score - if *enabled { 0 } else { 10_000 }, Found { line, within, hits }))
            })
            .collect();
        // Of two as good, the one higher in the menu first.
        found.sort_by_key(|(score, _)| -score);
        let mut found: Vec<Found> = found.into_iter().map(|(_, found)| found).collect();
        if found.is_empty() {
            let line = |id, title: String, shortcut: Option<&str>, enabled| Found {
                line: (MenuItem::Action { id, title, shortcut: shortcut.map(str::to_string), enabled }, Value::Null),
                within: None,
                hits: Vec::new(),
            };
            found.push(line("", "Nothing in this menu matches".into(), None, false));
            let typed = menu.query.text().trim();
            found.push(line(SEARCH, format!("Search every action for \u{201c}{typed}\u{201d}"), Some("⌘K"), true));
        }
        found
    }

    /// The lines the menu shows: those the filter found while one is typed.
    fn shown_lines(&self, menu: &ContextMenu) -> Vec<(MenuItem, Value)> {
        match menu.query.is_empty() {
            true => self.context_lines(menu),
            false => self.found_lines(menu).into_iter().map(|found| found.line).collect(),
        }
    }

    /// Of the arguments the target gives, those `entry` has: the others are not for it.
    fn context_args(&self, given: &Value, entry: &crate::commands::Entry) -> Value {
        let own: serde_json::Map<String, Value> = match given {
            Value::Object(map) => map
                .iter()
                .filter(|(k, _)| entry.params.iter().any(|p| p.name == k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            _ => Default::default(),
        };
        if own.is_empty() { Value::Null } else { Value::Object(own) }
    }

    /// What a line of a list is run with.
    fn line_args(&self, entries: &[crate::commands::Entry], given: &Value, item: &MenuItem) -> Value {
        let MenuItem::Action { id, title, .. } = item else { return Value::Null };
        // The version its title ends in.
        if *id == STRETCH_VERSION {
            let version = title.rsplit(' ').next().and_then(|n| n.parse::<u32>().ok());
            return version.map_or(Value::Null, |version| json!({ "version": version }));
        }
        if fademenu::side(id).is_some() || matches!(*id, fademenu::SET_CROSS | fademenu::BEND_CROSS) {
            return fademenu::args_of(id, title);
        }
        let entry = entries.iter().copied().find(|e| e.id == *id).or_else(|| self.entry_of(id));
        entry.map_or(Value::Null, |entry| self.context_args(given, &entry))
    }

    /// A line per version of the stretching, the newest first, ticked where every selected
    /// audio item is stretched with it; none while there is only one.
    fn stretch_version_lines(&self) -> Vec<MenuItem> {
        let all = moody_model::stretching::versions();
        let project = self.session.project();
        let items = self.session.view().selection.items.iter().filter_map(|id| project.item(*id)).map(|f| f.item);
        let used: Vec<u32> = items.filter(|i| i.source().is_some()).map(|i| i.stretch_version).collect();
        if all.len() < 2 || used.is_empty() {
            return Vec::new();
        }
        let line = |(n, v): (usize, &moody_model::stretching::StretchVersion)| MenuItem::Action {
            id: STRETCH_VERSION,
            title: format!("{}Stretching version {}", if used.iter().all(|u| *u == v.number) { TICK } else { "" }, v.number),
            shortcut: (n == 0).then(|| "newest".to_string()),
            enabled: true,
        };
        all.iter().enumerate().map(line).collect()
    }

    /// The lines of the submenu of `line`, with what each is run with.
    fn sub_lines(&self, menu: &ContextMenu, line: &(MenuItem, Value)) -> Vec<(MenuItem, Value)> {
        let MenuItem::Sub { items, .. } = &line.0 else { return Vec::new() };
        let (given, entries) = (menu.target.given(), self.entries());
        items.iter().map(|item| (item.clone(), self.line_args(&entries, &given, item))).collect()
    }

    /// A line per global lane, ticked while it is shown, that shows or hides it; then the
    /// line of `⌃G`, said as what it will do.
    fn lane_lines(&self) -> Vec<(MenuItem, Value)> {
        let shown = self.shown_lanes();
        let line = |lane: crate::lanes::GlobalLane| {
            // The tick is drawn in a column of its own (`TICK`).
            let title = if shown.has(lane) { format!("{TICK}{}", lane.title()) } else { lane.title().to_string() };
            let item = MenuItem::Action { id: crate::lanes::TOGGLE_LANE, title, shortcut: None, enabled: true };
            (item, json!({ "lane": lane.name() }))
        };
        let mut lines: Vec<_> = crate::lanes::GlobalLane::ALL.into_iter().map(line).collect();
        lines.push((MenuItem::Separator, Value::Null));
        lines
    }

    /// What the open context menu lists, as the menu bar's lines are.
    pub fn context_menu(&self) -> Option<Vec<MenuItem>> {
        let menu = self.context.as_ref()?;
        Some(self.shown_lines(menu).into_iter().map(|(item, _)| item).collect())
    }

    /// What the open context menu was opened on.
    pub(crate) fn context_target(&self) -> Option<Target> {
        self.context.as_ref().map(|menu| menu.target)
    }

    /// Where the open context menu was drawn.
    pub fn context_menu_rect(&self) -> Option<Rect> {
        self.context.as_ref().map(|menu| menu.frame)
    }

    /// Opens the menu at `p`, after making what is there the target as a click would:
    /// an unselected item, take or header becomes the selection, one that is
    /// selected keeps it with all that goes with it, and on empty space the playhead goes
    /// there and the selection ends.
    pub(crate) fn open_context_menu(&mut self, p: Pos2, snap: bool) {
        self.finish_rename(true);
        self.finish_lane_edit(true);
        let Some(target) = self.target_at(p, snap) else { return };
        self.press = crate::timeline::Press::None;
        self.input_menu = None;
        let mut menu = ContextMenu::new(p, target);
        if matches!(target, Target::Fade(_)) {
            menu.clear = self.row_under(p);
        }
        self.context = Some(menu);
    }

    /// The top and foot on screen of the row at `p`, a lane of takes being one.
    fn row_under(&self, p: Pos2) -> Option<(f32, f32)> {
        let from = self.lanes.top() - self.scroll_y;
        let spot = self.spot(p.y - from)?;
        let row = self.track_rows().into_iter().nth(spot.row)?;
        let (top, h) = spot.lane.map_or((row.top, row.h), |n| (row.lane_top(n), row.lane_h(n)));
        Some((from + top, from + top + h))
    }

    /// The fades the open menu is about.
    pub(crate) fn peek(&self) -> Option<&Peek> {
        self.context.as_ref()?.peek.as_ref()
    }

    /// Opens the menu of `target` at `p`, which the caller has already made the target.
    pub(crate) fn open_context_on(&mut self, p: Pos2, target: Target) {
        self.finish_rename(true);
        self.finish_lane_edit(true);
        self.press = crate::timeline::Press::None;
        self.input_menu = None;
        self.context = Some(ContextMenu::new(p, target));
    }

    fn target_at(&mut self, p: Pos2, snap: bool) -> Option<Target> {
        let (lanes, window) = (self.lanes, self.window);
        if !window.contains(p) {
            return None;
        }
        let at = |app: &App| app.time_of(lanes, p.x);
        let place = |app: &mut App| {
            let secs = app.place_near(at(app), snap, &app.snap_points(false, false));
            app.act("cursor.set", json!({ "seconds": secs }));
        };
        // The labels of the global lanes and the corner above the headers: the lanes.
        let heads = Rect::from_min_max(pos2(lanes.left() - self.header_w, window.top()), pos2(lanes.left(), lanes.top()));
        if heads.contains(p) && p.x < lanes.left() && p.y < lanes.top() {
            self.did(places::ON_LANE_HEADS, Kind::Right);
            return Some(Target::GlobalLanes);
        }
        if self.ruler_rect(lanes).contains(p) {
            self.did(places::ON_RULER, Kind::Right);
            place(self);
            return Some(Target::Ruler);
        }
        if let Some(target) = self.lane_target(lanes, p, snap) {
            // Said once it is known what was found: the lanes find and pick in one step.
            let found = match target {
                Target::Section(_) => places::ON_SECTION,
                Target::Marker(_) => places::ON_MARKER,
                Target::Tempo(_) => places::ON_TEMPO,
                Target::Signature(_) => places::ON_SIGNATURE,
                Target::Key(_) => places::ON_KEY,
                Target::SectionsLane => places::ON_SECTIONS_LANE,
                Target::CommentsLane => places::ON_COMMENTS_LANE,
                Target::SignatureLane => places::ON_SIGNATURE_LANE,
                Target::KeyLane => places::ON_KEY_LANE,
                _ => places::ON_TEMPO_LANE,
            };
            self.did(found, Kind::Right);
            return Some(target);
        }
        let rows = self.rows();
        if let Some(row) = self.auto_row_at(lanes, p) {
            self.did(places::ON_AUTOMATION, Kind::Right);
            // Its track is what `automation.add` and the mode work on.
            self.session.view_mut().selection.tracks = [row.track].into();
            self.track_anchor = Some(row.track);
            return Some(Target::Automation(row.lane));
        }
        if p.x < lanes.left() && p.y >= lanes.top() {
            let spot = self.spot(p.y - lanes.top() + self.scroll_y)?;
            let row = self.track_rows().into_iter().nth(spot.row)?;
            if let Some(&lane) = spot.lane.and_then(|n| row.lanes.get(n)) {
                self.did(places::ON_TAKE_LANE, Kind::Right);
                return Some(Target::TakeLane(lane));
            }
            self.did(places::ON_HEADER, Kind::Right);
            if !self.session.view().selection.tracks.contains(&row.track) {
                self.session.view_mut().selection.tracks = [row.track].into();
                self.track_anchor = Some(row.track);
            }
            return Some(Target::TrackHeader);
        }
        if !lanes.contains(p) {
            return None;
        }
        // What a press would find: a selected one keeps the selection.
        let selected = |app: &App, id: ItemId| app.session.view().selection.items.contains(&id);
        if let Some((x, _)) = self.crossfade_at(lanes, p, &rows) {
            self.did(places::ON_CROSSFADE, Kind::Right);
            if !selected(self, x.earlier) && !selected(self, x.later) {
                self.session.view_mut().selection.items = [x.earlier, x.later].into();
            }
            return Some(Target::Crossfade);
        }
        let item = self.item_hit(lanes, p, &rows).map(|id| (id, Target::Item));
        let item = item.or_else(|| self.lane_hit(p, lanes).map(|(id, _)| (id, Target::TakeItem)));
        if let Some((id, target)) = item {
            let fade = self.fade_at(p).filter(|(on, _)| *on == id).map(|(_, inward)| Target::Fade(inward));
            let place = match (fade, target) {
                (Some(_), _) => places::ON_FADE,
                (None, Target::Item) => places::ON_ITEM,
                _ => places::ON_TAKE_ITEM,
            };
            let target = fade.unwrap_or(target);
            self.did(place, Kind::Right);
            if !selected(self, id) {
                self.session.view_mut().selection.items = [id].into();
            }
            return Some(target);
        }
        self.did(places::ON_EMPTY_LANE, Kind::Right);
        self.act("select.none", Value::Null);
        place(self);
        Some(Target::EmptyLane)
    }

    /// Keys while the menu is open: they move in it, and nothing else reacts. With a
    /// submenu open they move in that, and `←` or Escape close it. Typing filters it.
    pub(crate) fn context_input(&mut self, events: &[egui::Event]) {
        for event in events {
            if self.context_filter_input(event) {
                continue;
            }
            let egui::Event::Key { key, physical_key, pressed: true, .. } = event else { continue };
            let Some(menu) = &self.context else { return };
            let lines = self.context_lines(menu);
            let sub = menu.open.and_then(|n| lines.get(n)).map(|line| self.sub_lines(menu, line));
            let shown = sub.as_ref().unwrap_or(&lines);
            let current = if sub.is_some() { menu.sub_selected } else { menu.selected };
            let step = |forward: bool| {
                let order: Vec<usize> = (0..shown.len()).collect();
                let order: Vec<usize> = match (forward, current) {
                    (true, Some(at)) => order.into_iter().filter(|n| *n > at).collect(),
                    (true, None) => order,
                    (false, Some(at)) => order.into_iter().filter(|n| *n < at).rev().collect(),
                    (false, None) => order.into_iter().rev().collect(),
                };
                order.into_iter().find(|n| usable(shown, *n)).or(current)
            };
            let opens = |n: usize| matches!(lines[n].0, MenuItem::Sub { .. });
            // The first line that can be chosen in the submenu of the highlighted line.
            let first = current.filter(|n| sub.is_none() && opens(*n)).map(|n| {
                let inner = self.sub_lines(menu, &lines[n]);
                (0..inner.len()).find(|k| usable(&inner, *k))
            });
            let menu = self.context.as_mut().unwrap();
            match (physical_key.unwrap_or(*key), sub.is_some()) {
                (Key::Escape | Key::ArrowLeft, true) => (menu.open, menu.sub_selected) = (None, None),
                (Key::Escape, false) => self.context = None,
                (Key::ArrowDown, true) => menu.sub_selected = step(true),
                (Key::ArrowUp, true) => menu.sub_selected = step(false),
                (Key::ArrowDown, false) => menu.selected = step(true),
                (Key::ArrowUp, false) => menu.selected = step(false),
                (Key::ArrowRight | Key::Enter, false) if first.is_some() => {
                    (menu.open, menu.sub_selected) = (current, first.flatten())
                }
                (Key::Enter, _) => {
                    if let Some(n) = current.filter(|n| usable(shown, *n)) {
                        let (line, at) = (shown[n].clone(), menu.at);
                        self.choose_context(&line, at);
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    /// The keys of the filter: a letter begins it (a space only goes on with it), and
    /// while it is typed ↑↓ move among what it found, Enter runs the lit line, and Escape
    /// or emptying it gives the whole menu back. Returns whether the event was the filter's.
    fn context_filter_input(&mut self, event: &egui::Event) -> bool {
        let Some(menu) = &mut self.context else { return false };
        let filtering = !menu.query.is_empty();
        match event {
            egui::Event::Text(text) if filtering || !text.trim().is_empty() => {
                menu.query.insert(text);
                (menu.open, menu.sub_selected) = (None, None);
                menu.whole.get_or_insert(menu.frame);
            }
            egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } if filtering => {
                match physical_key.unwrap_or(*key) {
                    Key::Escape => menu.query = TextField::default(),
                    Key::ArrowDown | Key::ArrowUp => {
                        let forward = physical_key.unwrap_or(*key) == Key::ArrowDown;
                        let menu = self.context.as_ref().unwrap();
                        let lines = self.shown_lines(menu);
                        let order: Vec<usize> = match (forward, menu.selected) {
                            (true, Some(at)) => (at + 1..lines.len()).collect(),
                            (false, Some(at)) => (0..at).rev().collect(),
                            (true, None) => (0..lines.len()).collect(),
                            (false, None) => (0..lines.len()).rev().collect(),
                        };
                        let next = order.into_iter().find(|n| usable(&lines, *n)).or(menu.selected);
                        self.context.as_mut().unwrap().selected = next;
                        return true;
                    }
                    Key::Enter => {
                        let menu = self.context.as_ref().unwrap();
                        let lines = self.shown_lines(menu);
                        if let Some(n) = menu.selected.filter(|n| *n < lines.len() && usable(&lines, *n)) {
                            let (line, at) = (lines[n].clone(), menu.at);
                            self.choose_context(&line, at);
                        }
                        return true;
                    }
                    key => {
                        menu.query.key(key, *modifiers);
                    }
                }
            }
            _ => return false,
        }
        // What was typed changed: the best line is lit, or the whole menu is back.
        let menu = self.context.as_ref().unwrap();
        let selected = match menu.query.is_empty() {
            true => None,
            false => {
                let lines = self.shown_lines(menu);
                (0..lines.len()).find(|n| usable(&lines, *n))
            }
        };
        let menu = self.context.as_mut().unwrap();
        menu.selected = selected;
        if menu.query.is_empty() {
            menu.whole = None;
        }
        true
    }

    /// Whether the list of the outputs of the headphone mix `id` is open.
    pub(crate) fn cue_output_open(&self, id: moody_model::CueId) -> bool {
        self.context.as_ref().is_some_and(|menu| menu.target == Target::CueOutput(id))
    }

    /// Runs a line of the menu that hung from `at`. "Set track colour…" opens the colour
    /// picker there rather than asking for a colour as text.
    fn choose_context(&mut self, (item, args): &(MenuItem, Value), at: Pos2) {
        let typed = self.context.take().map(|menu| menu.query.text().trim().to_string());
        if let MenuItem::Action { id, .. } = item {
            if *id == SEARCH {
                return self.open_palette_with(&typed.unwrap_or_default());
            }
            if *id == "track.set_colour" && args.get("colour").is_none() {
                return self.toggle_colour_picker(at);
            }
            if *id == crate::mixer::TIE_PANEL {
                return self.tie_panel_command(args, at);
            }
            if self.fade_wants_length(id, args)
                && let Some(entry) = self.entry_of(id)
            {
                return self.ask_the_rest(entry, args);
            }
            self.run_menu_with(id, args.clone());
        }
    }

    /// The lines of the open submenu, if one is.
    pub fn context_submenu(&self) -> Option<Vec<MenuItem>> {
        let menu = self.context.as_ref()?;
        let lines = self.context_lines(menu);
        let line = lines.get(menu.open?)?;
        Some(self.sub_lines(menu, line).into_iter().map(|(item, _)| item).collect())
    }

    /// Where the open submenu was drawn.
    pub fn context_submenu_rect(&self) -> Option<Rect> {
        self.context.as_ref().filter(|menu| menu.open.is_some()).map(|menu| menu.sub_frame)
    }

    /// Draws the open menu over the window and takes the clicks on it. A click anywhere
    /// else closes it, and goes no further.
    pub(crate) fn context_ui(&mut self, ctx: &egui::Context) {
        let Some(mut menu) = self.context.take() else { return };
        let t = self.theme.clone();
        let screen = ctx.content_rect();
        let now = ctx.input(|i| i.time);
        // A switch's menu opens over the settings window.
        let (part, order) = match self.settings_window {
            Some(_) => (Part::SettingsMenu, egui::Order::Tooltip),
            None => (Part::Menu, egui::Order::Foreground),
        };
        let painter = ctx.layer_painter(egui::LayerId::new(order, egui::Id::unique("context")));
        let found = (!menu.query.is_empty()).then(|| self.found_lines(&menu));
        let lines = match &found {
            Some(found) => found.iter().map(|found| found.line.clone()).collect(),
            None => self.context_lines(&menu),
        };
        let width_of = |text: &str, font: FontId| painter.layout_no_wrap(text.to_string(), font, Color32::WHITE).size().x;
        // Filtered, the heading stays over the filter.
        let heading = found.is_some().then(|| self.context_heading(menu.target)).flatten();
        let headed = if heading.is_some() { kit::menu::HEADING_H } else { 0.0 };
        let (frame, rows) = match (&found, menu.whole) {
            // Filtered, it keeps the whole menu's top-left corner and width, the filter
            // over its lines: only its foot moves.
            (Some(found), Some(whole)) => {
                let titled: Vec<(MenuItem, Value)> = (found.iter())
                    .map(|found| match (&found.line.0, found.within) {
                        (MenuItem::Action { id, title, shortcut, enabled }, Some(within)) => {
                            let title = format!("{within}{}{title}", kit::menu::WITHIN);
                            (MenuItem::Action { id, title, shortcut: shortcut.clone(), enabled: *enabled }, Value::Null)
                        }
                        (line, _) => (line.clone(), Value::Null),
                    })
                    .collect();
                let (width, height) = size_of(&titled, &width_of);
                let above = headed + kit::menu::QUERY_H;
                let frame = place(screen, whole.min, vec2(width.max(whole.width()), height + above));
                (frame, rows_of(&lines, frame.with_min_y(frame.top() + above)))
            }
            // Hanging from the pointer; where it would run out of the window it goes to the
            // other side of the pointer, and then no further than the window's edge.
            _ => {
                let (width, height) = size_of(&lines, &width_of);
                let (mut x, mut y) = (menu.at.x, menu.at.y);
                if x + width > screen.right() - MARGIN {
                    x = menu.at.x - width;
                }
                // A fade's under its row, or over it.
                let (over, under) = menu.clear.map_or((y, y), |(top, foot)| (top - BESIDE_ROW, foot + BESIDE_ROW));
                y = under;
                if y + height > screen.bottom() - MARGIN {
                    y = over - height;
                }
                let frame = place(screen, pos2(x, y), vec2(width, height));
                (frame, rows_of(&lines, frame))
            }
        };
        menu.frame = frame;
        if menu.open.is_some_and(|n| !matches!(lines.get(n), Some((MenuItem::Sub { .. }, _)))) {
            menu.open = None;
        }
        // The submenu stands beside its line, at its top, on the left where the window ends.
        let submenu = |app: &App, menu: &mut ContextMenu| {
            let sub = menu.open.map(|n| app.sub_lines(menu, &lines[n]));
            let sub_rows = sub.as_ref().map(|sub| {
                let (w, h) = size_of(sub, &width_of);
                let line = menu.open.map_or(frame.top(), |n| rows[n].top());
                menu.sub_frame = beside(screen, frame, line, vec2(w, h));
                rows_of(sub, menu.sub_frame)
            });
            (sub, sub_rows)
        };
        let (sub, sub_rows) = submenu(self, &mut menu);

        // A press of either button chooses a line, or closes the menu from beside it.
        let pointer = self.pointer_in(part, screen);
        let (hover, moved) = (pointer.hover, pointer.delta != vec2(0.0, 0.0));
        let pressed = pointer.press().is_some() || pointer.secondary;
        let in_sub = |p: Pos2| sub.is_some() && menu.sub_frame.contains(p);
        let over = hover.filter(|p| !in_sub(*p)).and_then(|p| rows.iter().position(|row| row.contains(p)));
        let over_sub = hover.filter(|p| in_sub(*p)).and_then(|p| sub_rows.as_ref()?.iter().position(|row| row.contains(p)));
        if moved {
            if let (Some(sub), Some(_)) = (&sub, hover.filter(|p| in_sub(*p))) {
                menu.sub_selected = over_sub.filter(|n| usable(sub, *n));
            } else if hover.is_some_and(|p| frame.contains(p)) {
                menu.selected = over.filter(|n| usable(&lines, *n));
            }
            if over != menu.rest.map(|(n, _)| n) {
                menu.rest = over.map(|n| (n, now));
            }
        }
        // Resting on a line opens its submenu, or closes the one that is open.
        if let Some((n, since)) = menu.rest.filter(|(n, _)| over == Some(*n) && menu.open != Some(*n)) {
            let opens = matches!(lines[n].0, MenuItem::Sub { .. });
            if opens || menu.open.is_some() {
                if now - since >= REST {
                    (menu.open, menu.sub_selected) = (opens.then_some(n), None);
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(REST - (now - since)));
                }
            }
        }
        if std::mem::take(&mut menu.fresh) {
            // The press that opened it is over.
        } else if pressed && let Some(p) = hover {
            // Either button: the left one is a press of the menu's, the right one is not.
            let kind = if pointer.press().is_some() { Kind::Click } else { Kind::Right };
            if in_sub(p) {
                if let (Some(sub), Some(n)) = (&sub, over_sub.filter(|n| sub.as_ref().is_some_and(|s| usable(s, *n)))) {
                    self.did(places::MENU_LINE, kind);
                    self.choose_context(&sub[n], menu.at);
                    return;
                }
                if kind == Kind::Click {
                    self.press_on(places::MENU_REST);
                }
            } else if !frame.contains(p) {
                self.did(places::MENU_BESIDE, kind);
                return;
            } else if let Some(n) = over.filter(|n| matches!(lines[*n].0, MenuItem::Sub { .. })) {
                self.did(places::MENU_SUB, kind);
                (menu.open, menu.sub_selected, menu.selected) = (Some(n), None, Some(n));
            } else if let Some(n) = over.filter(|n| usable(&lines, *n)) {
                self.did(places::MENU_LINE, kind);
                self.choose_context(&lines[n], menu.at);
                return;
            } else if kind == Kind::Click {
                self.press_on(places::MENU_REST);
            }
        }

        // What was pressed or rested on may have opened or closed it.
        let (sub, sub_rows) = submenu(self, &mut menu);
        kit::menu::frame(&painter, &t, frame);
        match &found {
            Some(found) => {
                let head = Rect::from_min_size(frame.min + vec2(0.0, PAD), vec2(frame.width(), headed));
                if let Some(heading) = &heading {
                    kit::menu::heading(&painter, &t, head, heading);
                }
                let field = Rect::from_min_size(head.left_bottom(), vec2(frame.width(), ROW_H));
                kit::menu::query(&painter, &t, field, &menu.query);
                draw_found(&painter, &t, found, &rows, menu.selected);
            }
            None => draw_lines(&painter, &t, &lines, &rows, menu.selected, menu.open),
        }
        if let (Some(sub), Some(sub_rows)) = (&sub, &sub_rows) {
            kit::menu::frame(&painter, &t, menu.sub_frame);
            draw_lines(&painter, &t, sub, sub_rows, menu.sub_selected, None);
        }
        // The fades the lit line would change are drawn so, from the next frame on.
        let list = match (menu.target, menu.open.map(|n| &lines[n].0)) {
            (Target::Fade(inward), _) => Some(inward),
            (_, Some(MenuItem::Sub { title: fademenu::IN, .. })) => Some(true),
            (_, Some(MenuItem::Sub { title: fademenu::OUT, .. })) => Some(false),
            _ => None,
        };
        let lit = match &sub {
            Some(sub) => menu.sub_selected.and_then(|n| sub.get(n)),
            None => menu.selected.and_then(|n| lines.get(n)),
        };
        let peek = self.fade_peek(list, lit.map(|(item, _)| item));
        if peek != menu.peek {
            menu.peek = peek;
            ctx.request_repaint();
        }
        self.context = Some(menu);
    }
}

/// Whether line `n` can be chosen: an action that applies, or a submenu.
fn usable(lines: &[(MenuItem, Value)], n: usize) -> bool {
    matches!(&lines[n].0, MenuItem::Action { enabled: true, .. } | MenuItem::Sub { .. })
}

/// How high a line is.
fn height_of(item: &MenuItem) -> f32 {
    match item {
        MenuItem::Separator => SEPARATOR_H,
        MenuItem::Heading(_) => kit::menu::HEADING_H,
        _ => ROW_H,
    }
}

/// Whether the lines keep a column for a tick: where one is ticked, and in the lists of
/// lanes and layouts also when none is, so that the titles stand in one line.
fn ticks(lines: &[(MenuItem, Value)]) -> bool {
    lines.iter().any(|(item, _)| match item {
        MenuItem::Action { id, title, .. } => {
            title.starts_with(TICK)
                || matches!(*id, crate::lanes::TOGGLE_LANE | crate::layouts::CHOOSE)
                || fademenu::shape_of(id, title).is_some()
        }
        _ => false,
    })
}

/// The title without its tick, and the tick for its column, where the lines keep one.
fn ticked(title: &str, column: bool) -> (&str, Option<bool>) {
    let bare = title.strip_prefix(TICK);
    (bare.unwrap_or(title), column.then_some(bare.is_some()))
}

/// How wide and high a frame of `lines` is.
fn size_of(lines: &[(MenuItem, Value)], width_of: &dyn Fn(&str, FontId) -> f32) -> (f32, f32) {
    let (body, small) = (FontId::proportional(kit::menu::TITLE_FONT), FontId::monospace(kit::menu::KEY_FONT));
    let (mut title_w, mut key_w) = (0.0f32, 0.0f32);
    let column = ticks(lines);
    let tick_w = if column { kit::menu::TICK_W } else { 0.0 };
    for (item, _) in lines {
        match item {
            MenuItem::Action { id, title, shortcut, .. } => {
                let curve_w =
                    if fademenu::shape_of(id, title).is_some() { kit::menu::CURVE_W + kit::menu::CURVE_GAP } else { 0.0 };
                title_w = title_w.max(tick_w + curve_w + width_of(ticked(title, column).0, body.clone()));
                key_w = key_w.max(shortcut.as_deref().map_or(0.0, |key| width_of(key, small.clone())));
            }
            MenuItem::Sub { title, .. } => {
                title_w = title_w.max(tick_w + width_of(title, body.clone()));
                key_w = key_w.max(width_of(kit::menu::MORE, body.clone()));
            }
            // A heading takes the width its lines give it.
            MenuItem::Separator | MenuItem::Heading(_) => {}
        }
    }
    let height = 2.0 * PAD + lines.iter().map(|(item, _)| height_of(item)).sum::<f32>();
    (kit::menu::width(title_w, key_w), height)
}

/// A frame of `size` at `at`, moved no further than the window's edge.
fn place(screen: Rect, at: Pos2, size: egui::Vec2) -> Rect {
    let x = at.x.min(screen.right() - MARGIN - size.x).max(screen.left() + MARGIN);
    let y = at.y.min(screen.bottom() - MARGIN - size.y).max(screen.top() + MARGIN);
    Rect::from_min_size(pos2(x, y), size)
}

/// Where a submenu of `size` stands: beside `frame`, its first line level with the line
/// at `line`; on the left where the window ends on the right; up where it ends below.
fn beside(screen: Rect, frame: Rect, line: f32, size: egui::Vec2) -> Rect {
    let x =
        if frame.right() - PAD + size.x > screen.right() - MARGIN { frame.left() + PAD - size.x } else { frame.right() - PAD };
    place(screen, pos2(x, line - PAD), size)
}

/// The rect of each line in `frame`.
fn rows_of(lines: &[(MenuItem, Value)], frame: Rect) -> Vec<Rect> {
    let mut top = frame.top() + PAD;
    lines
        .iter()
        .map(|(item, _)| {
            let h = height_of(item);
            top += h;
            Rect::from_min_size(pos2(frame.left(), top - h), vec2(frame.width(), h))
        })
        .collect()
}

/// The lines the filter found in their rows; `selected` is lit.
fn draw_found(painter: &egui::Painter, t: &crate::theme::Theme, found: &[Found], rows: &[Rect], selected: Option<usize>) {
    for (n, (found, row)) in found.iter().zip(rows).enumerate() {
        let MenuItem::Action { title, shortcut, enabled, .. } = &found.line.0 else { continue };
        let (title, tick) = ticked(title, true);
        let line = kit::menu::Line { title, key: shortcut.as_deref(), enabled: *enabled, tick };
        kit::menu::found(painter, t, *row, line, found.within, &found.hits, selected == Some(n));
    }
}

/// The lines in their rows; `selected` is lit, and so is `open`, whose submenu shows.
fn draw_lines(
    painter: &egui::Painter,
    t: &crate::theme::Theme,
    lines: &[(MenuItem, Value)],
    rows: &[Rect],
    selected: Option<usize>,
    open: Option<usize>,
) {
    let column = ticks(lines);
    for (n, ((item, _), row)) in lines.iter().zip(rows).enumerate() {
        let lit = selected == Some(n) || open == Some(n);
        match item {
            MenuItem::Separator => kit::menu::separator(painter, t, *row),
            MenuItem::Heading(text) => kit::menu::heading(painter, t, *row, text),
            MenuItem::Sub { title, .. } => {
                let line = kit::menu::Line { title, key: None, enabled: true, tick: column.then_some(false) };
                kit::menu::line(painter, t, *row, line, lit);
                kit::menu::more(painter, t, *row);
            }
            MenuItem::Action { id, title, shortcut, enabled } => {
                let shape = fademenu::shape_of(id, title);
                let (title, tick) = ticked(title, column);
                let line = kit::menu::Line { title, key: shortcut.as_deref(), enabled: *enabled, tick };
                match shape {
                    Some(shape) => {
                        let falls = *id == fademenu::SET_OUT;
                        let fade = moody_model::Fade { len: 1.0, shape, bend: fademenu::bend_said(line.key) };
                        let gain = |u: f64| fade.gain(if falls { 1.0 - u } else { u }) as f32;
                        kit::menu::curved(painter, t, *row, line, lit, &gain);
                    }
                    None => kit::menu::line(painter, t, *row, line, lit),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::COMMANDS;
    use moody_core::Session;
    use moody_model::Project;

    #[test]
    fn a_submenu_stands_beside_its_line_and_inside_the_window() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1440.0, 900.0));
        let size = vec2(220.0, 150.0);
        // Room on the right: there, its first line level with the line that opens it.
        let frame = Rect::from_min_size(pos2(400.0, 300.0), vec2(240.0, 400.0));
        let sub = beside(screen, frame, 340.0, size);
        assert_eq!((sub.left(), sub.top() + PAD), (frame.right() - PAD, 340.0));
        // None: on the left of the menu.
        let frame = Rect::from_min_size(pos2(1200.0, 300.0), vec2(236.0, 400.0));
        let sub = beside(screen, frame, 340.0, size);
        assert_eq!(sub.right(), frame.left() + PAD);
        // A line near the bottom: it moves up to stay inside.
        let sub = beside(screen, frame, 880.0, size);
        assert_eq!(sub.bottom(), screen.bottom() - MARGIN);
    }

    #[test]
    fn every_id_in_the_lists_of_the_context_menus_exists() {
        let session = Session::new(Project::new());
        for list in LISTS {
            for id in list.iter().filter(|id| **id != "-" && **id != crate::menu::END && !id.starts_with(crate::menu::SUB)) {
                assert!(session.action(id).is_some() || COMMANDS.iter().any(|c| c.id == *id), "{id} is no action or command");
            }
            assert!(list.first() != Some(&"-") && list.last() != Some(&"-"), "{list:?}");
        }
    }

    #[test]
    fn what_is_not_in_the_menu_bar_is_reached_from_a_context_menu_or_a_gesture_of_the_mixer() {
        for id in crate::menu::IN_PLACE {
            let listed = LISTS.iter().any(|list| list.contains(id));
            let gesture = crate::mixer::GESTURES.contains(id)
                || crate::timeline::AUTO_GESTURES.contains(id)
                || crate::timeline::header::SWITCHES.contains(id)
                || crate::timeline::header::MONITORS == *id;
            assert!(listed || gesture, "{id} cannot be reached from where it works");
        }
    }
}
