//! The window: owns the session, the engine and the view, and turns keys and pointer
//! gestures into actions. Nothing here changes the document except through the session.

use crate::audio::rate_text;
use crate::commands::{GLIDE, repeats, tool_index};
use crate::field::TextField;
use crate::gestures::Kind;
use crate::gestures::overlays as places;
use crate::import::Onto;
use crate::keymap::{Chord, HEADER, Keymap, base};
use crate::kit::Icon;
use crate::lanes::Lanes;
use crate::loader::Loader;
use crate::machine::{Machine, pair};
use crate::meter::{Meter, MeterReading};
use crate::mixer::Mixer;
use crate::palette::Palette;
use crate::panel::{LOWER_H, Lower};
use crate::pointer::Part;
use crate::settings::{self, Settings};
use crate::settingswindow::SettingsWindow;
use crate::takes::Takes;
use crate::theme::{self, Theme};
use crate::timeline::Press;
use crate::viewfile::ViewState;
use eframe::egui::{self, Key};
use moody_analysis::{Peaks, content_hash, default_cache_dir};
use moody_core::{
    Context, CutShort, Error, Held, Journal, Lock, Pass, Phase, Punch, Recorded, Session, Store, add_captures_with_midi,
    add_loop_recordings, new_idea_dir, passes, placement,
};
use moody_engine::{Audio, CaptureSpec, Drive, Engine, Event, Hear, Media, Monitor, RecordMute, TakeSpec};
use moody_model::{Colour, Input, Item, LaneId, Op, Parent, Project, Source, SourceId, Track, TrackId, TrackSlot};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

pub(crate) const TOOLS: [&str; 9] = ["Select", "Range", "Split", "Glue", "Erase", "Mute", "Draw", "Stretch", "Listen"];
/// The tools that do something so far.
pub(crate) const TOOL_READY: [bool; 9] = [true, true, true, true, true, true, true, true, false];
/// Their icons in the top bar.
pub(crate) const TOOL_ICONS: [Icon; 9] =
    [Icon::Select, Icon::Range, Icon::Split, Icon::Glue, Icon::Erase, Icon::MuteTool, Icon::Draw, Icon::Stretch, Icon::Listen];

pub(crate) const SELECT: usize = 0;
pub(crate) const RANGE: usize = 1;
pub(crate) const SPLIT: usize = 2;
pub(crate) const GLUE: usize = 3;
pub(crate) const ERASE: usize = 4;
pub(crate) const MUTE: usize = 5;
/// Chooses what plays, with swipes and clicks on lanes; draws empty MIDI items.
pub(crate) const DRAW: usize = 6;
/// Stretches items by their edges and warp markers (D-10).
pub(crate) const STRETCH: usize = 7;

/// What a track records from when it has not been given an input.
/// What the status line says while the output is gone (E-7).
const WAITING: &str = "no audio output — waiting for a device";
/// Said when something would play while a render runs the playing plug-ins.
pub(crate) const LENT: &str = "a render is using the playing plug-ins: playback waits until it is done";

pub(crate) const DEFAULT_INPUT: Input = Input { first: 1, count: 1 };

/// What a recording has written so far, to draw its waveform as it grows (from the
/// engine's min/max bins), and for the moment after it ends until the new item's own
/// peaks are there.
pub(crate) struct LiveWave {
    pub track: TrackId,
    /// Which recording of the engine this is; another one means the bins are not these.
    recording: u64,
    /// Where the take's first frame is on the timeline.
    pub start: Option<f64>,
    /// Per channel of the take, bins of `LIVE_BINS_PER_SECOND` from `start`.
    pub channels: Vec<Vec<(f32, f32)>>,
    /// Once the recording is over: the item's source, and the stretch it covers.
    ended: Option<(SourceId, f64, f64)>,
}

impl LiveWave {
    /// How many bins there are.
    pub fn bins(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }

    /// The stretch of the timeline that is left to draw once the recording is over.
    pub fn ended(&self) -> Option<(f64, f64)> {
        self.ended.map(|(_, from, until)| (from, until))
    }

    /// The lowest and highest sample of one channel, or over all channels for `None`, from
    /// `t0` to `t1` seconds on the timeline; `None` where there are no bins (yet).
    pub fn range(&self, channel: Option<usize>, t0: f64, t1: f64) -> Option<(f32, f32)> {
        let per = moody_engine::LIVE_BINS_PER_SECOND;
        let start = self.start?;
        let (a, b) = ((t0 - start) * per, (t1 - start) * per);
        let n = self.bins();
        if n == 0 || b < 0.0 || a >= n as f64 {
            return None;
        }
        let a = a.max(0.0) as usize;
        let b = (b.ceil() as usize).clamp(a + 1, n);
        let mut out = (0.0f32, 0.0f32);
        let all = &self.channels[..];
        for bins in channel.map_or(all, |c| &all[c..=c]) {
            for (lo, hi) in &bins[a..b.min(bins.len())] {
                out = (out.0.min(*lo), out.1.max(*hi));
            }
        }
        Some(out)
    }
}

/// A recording in progress.
struct Recording {
    /// Where the transport started, and where it punches in and out.
    punch: Punch,
    /// The tracks being recorded, in the order their files were asked for.
    tracks: Vec<TrackId>,
    /// Those recording MIDI (`midi.rs`).
    midi: Vec<TrackId>,
    /// Once stopped, and while capture goes on for the post-roll: when to finish, and
    /// where the take ends on the timeline.
    tail: Option<(Instant, f64)>,
    /// The loop it runs round, a take a pass (R-6): the range as it was when it began.
    looped: Option<(f64, f64)>,
    /// Whether the loop has gone round, and where the transport was a frame ago.
    wrapped: bool,
    last_pos: f64,
}

/// What is silent because it is being recorded over (DESIGN §7, tape-style): the tracks
/// of a recording that has not been stopped, from the punch-in point to the punch-out
/// point, or on to the end. Pre-roll and post-roll are heard. Derived afresh from the
/// recording state each frame, so that no way out of that state can leave it on.
fn record_mutes(recording: Option<&Recording>) -> Vec<RecordMute> {
    let Some(r) = recording.filter(|r| r.tail.is_none()) else { return Vec::new() };
    r.tracks.iter().chain(&r.midi).map(|track| RecordMute { track: *track, from: r.punch.from, until: r.punch.to }).collect()
}

/// What the status line says of a take's level: a take that looks empty in the window
/// is told apart from one that is only quiet, and from an input that gave nothing.
fn take_level(peak: f32) -> String {
    let db = 20.0 * peak.max(1e-6).log10();
    match peak {
        p if p <= 0.0 => "the input gave only silence".to_string(),
        p if p < QUIET_TAKE => format!("a quiet take: peak {db:.0} dB (turn the input's gain up)"),
        _ => format!("peak {db:.1} dB"),
    }
}

/// A take whose peak is below this (−30 dB) is said to be quiet: its waveform is all but flat.
const QUIET_TAKE: f32 = 0.0316;

/// Whether `track` records: it is armed and is not a click track, which a file may still
/// have armed from before arming one was refused.
fn records(track: &Track) -> bool {
    track.props.armed && !track.is_click() && !track.takes_midi()
}

/// Which armed tracks hear their input (R-8), by the `monitoring` setting: never (`off`),
/// whenever the input is open (`always`), or tape-style (`tape`): while the transport is
/// stopped, and while recording only from the punch-in to the punch-out point, the very
/// stretch `record_mutes` silences, so that one place says when a track is recorded over.
/// Pre-roll, post-roll and plain playback hear the track's own audio.
fn monitors(mode: &str, armed: &[&Track], recording: Option<&Recording>) -> Vec<Monitor> {
    let input = |track: &Track| track.props.input.unwrap_or(DEFAULT_INPUT);
    let all = |when: Hear| armed.iter().map(|t| Monitor { track: t.id, input: input(t), when }).collect();
    match (mode, recording) {
        ("always", _) => all(Hear::Always),
        ("tape", None) => all(Hear::Stopped),
        ("tape", Some(_)) => record_mutes(recording)
            .into_iter()
            .filter_map(|m| armed.iter().find(|t| t.id == m.track).map(|t| (m, input(t))))
            .map(|(m, input)| Monitor { track: m.track, input, when: Hear::Between { from: m.from, until: m.until } })
            .collect(),
        _ => Vec::new(),
    }
}

/// The menu of inputs, open on a track header.
pub(crate) struct InputMenu {
    pub track: TrackId,
    at: egui::Pos2,
    choices: Vec<InputChoice>,
}

/// A line of the input menu: device inputs for a track that records audio, MIDI for one
/// that takes MIDI (every port, or one).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum InputChoice {
    Audio(Input),
    Midi(moody_model::MidiIn),
    /// Where its MIDI goes (I-5): its instrument, or a port, whose channel is asked next.
    Out(Option<String>),
    Channel(String, u8),
    /// The device map that names its controllers (I-4), or none.
    Map(Option<String>),
}

/// The least and the most a track's own row can be high when it has a height of its own:
/// at the least its header's buttons still fit.
pub(crate) const MIN_TRACK_H: f32 = 24.0;
pub(crate) const MAX_TRACK_H: f32 = 520.0;

/// A track name being edited in its header, or with `lane` the name of one of its takes.
pub(crate) struct Rename {
    pub track: TrackId,
    pub text: TextField,
    pub lane: Option<LaneId>,
}

/// A latency measurement in progress: the engine is playing the probe and recording it.
struct Measuring {
    until: Instant,
    /// Where the recording goes; deleted afterwards.
    path: PathBuf,
    reference: Vec<f32>,
    rate: u32,
    /// The device pair being measured.
    pair: String,
}

/// How long the window is on screen, in ms, before the plug-ins begin to load.
const SHOWN_FIRST_MS: f32 = 200.0;

/// How the window is started.
pub struct Options {
    /// A project folder or document to open, and audio files to add as tracks.
    pub paths: Vec<PathBuf>,
    /// When the process began, to measure start-up (B-1).
    pub started: Instant,
    /// Whether to open an audio output. The tests run without one.
    pub audio: bool,
    /// Run on the simulated device pair instead of the system's, driven this way
    /// (`MOODY_DEVICE=sim` in real time). No real device is opened.
    pub simulated: Option<Drive>,
    /// Where untitled projects are saved (R-9).
    pub ideas_dir: PathBuf,
    /// Where peaks are cached (S-3).
    pub cache_dir: PathBuf,
    /// The file that holds what Moody remembers about this machine.
    pub machine_path: PathBuf,
    /// The user's settings, a text file (A-5).
    pub settings_path: PathBuf,
    /// The folder of the user's themes.
    pub themes_dir: PathBuf,
    /// The file of key bindings laid over the built-in ones (A-3).
    pub keymap_path: PathBuf,
    /// Where CLAP plug-ins are looked for; their scan is cached in `cache_dir`.
    pub plugin_dirs: Vec<PathBuf>,
    /// Whether "Reveal" on a rendered file opens the Finder. Tests leave it off.
    pub finder: bool,
    /// Whether the window draws its own title bar, the system's made see-through over it
    /// (macOS): set by `run`, so the rig lays the window out without one unless asked.
    pub title_bar: bool,
    /// What the assistant sends with and keeps keys in. None is HTTP and the system's
    /// keychain; the rig gives a stand-in, so that no test touches either.
    pub assistant: Option<moody_assistant::Client>,
}

impl Options {
    /// The settings for normal use.
    pub fn standard(paths: Vec<PathBuf>, started: Instant) -> Self {
        let home = PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default());
        let music = home.join("Music");
        let ideas_dir = if music.is_dir() { music } else { home.clone() }.join("Moody").join("Ideas");
        let config = config_dir();
        Self {
            paths,
            started,
            audio: true,
            simulated: (std::env::var("MOODY_DEVICE").as_deref() == Ok("sim")).then_some(Drive::RealTime),
            ideas_dir,
            cache_dir: default_cache_dir(),
            machine_path: config.join("settings.json"),
            settings_path: config.join("settings.toml"),
            themes_dir: config.join("themes"),
            keymap_path: config.join("keymap.toml"),
            plugin_dirs: moody_plugins::default_dirs(),
            finder: true,
            title_bar: cfg!(target_os = "macos"),
            assistant: None,
        }
    }
}

/// Where the user's settings, keys, themes and render presets are kept.
pub fn config_dir() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default());
    if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support").join("Moody")
    } else {
        home.join(".config").join("moody")
    }
}

pub struct App {
    pub(crate) session: Session,
    /// The project's folder, once it has one: an idea gets its folder at the first save.
    store: Option<Store>,
    /// The crash journal, while the project has a folder and the journal works.
    journal: Option<Journal>,
    /// Our claim on the project's folder, and who else has the project open, if anyone:
    /// then it is read-only and nothing is written to its folder.
    lock: Option<Lock>,
    /// Assistants outside, through `moody mcp`.
    pub(crate) outside: crate::outside::Outside,
    other: Option<Held>,
    pub(crate) ideas_dir: PathBuf,
    pub(crate) loader: Loader,
    /// The view as last seen, when it last changed (egui time), and as last written or read.
    view_seen: Option<ViewState>,
    view_changed: f64,
    view_kept: Option<ViewState>,
    /// Since when (in egui time) the document has had unsaved changes.
    dirty_since: Option<f64>,
    /// A window title waiting to be set.
    title: Option<String>,
    /// The window's title as it was last set, which the title bar draws.
    pub(crate) window_title: String,
    /// Whether the window draws its own title bar (`Options::title_bar`), and when it was
    /// last pressed, to tell a double click.
    pub(crate) title_bar: bool,
    pub(crate) title_pressed: Option<f64>,
    /// Full screen was asked to be entered or left: done in the next frame, which has the
    /// window to ask.
    full_screen_asked: bool,
    pub(crate) engine: Engine,
    pub(crate) plugins: moody_plugins::Plugins,
    /// The frame the plug-ins were last ticked in: a frame syncs twice, but a load must move
    /// on one phase a frame, never two.
    pub(crate) plugins_frame: Option<u64>,
    pub(crate) media: Media,
    pub(crate) peaks: HashMap<SourceId, Peaks>,
    /// Finds the transients and levels of loaded files, in the background (D-8, D-11).
    pub(crate) analyser: crate::analyser::Analyser,
    pub(crate) audio: bool,
    /// The MIDI ports are open: a track took MIDI (`midi.rs`).
    pub(crate) midi_open: bool,
    /// The timeline's whole area last frame.
    pub(crate) window: egui::Rect,
    /// Where the lanes were drawn last frame.
    pub(crate) lanes: egui::Rect,
    /// Paths named on the command line, opened on the first frame.
    pending: Vec<PathBuf>,
    /// The document revision the engine was last given.
    pub(crate) synced: Option<u64>,
    frames: u64,
    /// What the user asked for; the engine follows within a buffer.
    pub(crate) playing: bool,
    recording: Option<Recording>,
    /// Whether the range is looped, and the loop the engine was last given.
    pub(crate) looping: bool,
    loop_sent: Option<(f64, f64)>,
    /// The stretches of the arrangement chosen that the engine was last given (O-4).
    route_sent: Option<Vec<(f64, f64)>>,
    /// Whether the engine has been heard playing since playback was asked for: once it
    /// has, its stopping by itself is the end of the arrangement.
    engine_played: bool,
    /// The entry of the arrangement being played, counted from 0.
    pub(crate) entry_now: Option<usize>,
    pub(crate) input_menu: Option<InputMenu>,
    pub(crate) rename: Option<Rename>,
    /// The Sections and Tempo lanes: what is picked, dragged or being typed into.
    pub(crate) lane: Lanes,
    /// Take lanes: a take name clicked, and the audition the engine has.
    pub(crate) takes: Takes,
    /// The track header last clicked without a modifier, and when: a second click on its
    /// name soon after edits the name.
    pub(crate) header_click: Option<(TrackId, f64)>,
    /// The track whose header's lower edge was pressed last, and when: a second press soon
    /// after puts its height back.
    pub(crate) grip_click: Option<(TrackId, f64)>,
    /// The header's pan last pressed, for the double click that centres it.
    pub(crate) pan_click: crate::panel::DoubleClick<TrackId>,
    /// When the grip of the Tempo lane was last pressed, to tell a double click.
    pub(crate) tempo_grip_click: Option<f64>,
    /// The crossfade last clicked (by its earlier item) and when: a second click soon
    /// after cycles its shape.
    pub(crate) crossfade_click: Option<(moody_model::ItemId, f64)>,
    /// The last click on a block of a folder's overview (the folder, when): a second one
    /// soon after folds or unfolds it.
    pub(crate) block_click: Option<(moody_model::TrackId, f64)>,
    /// The last click on the empty space under the last track, whose second adds one.
    pub(crate) below_click: crate::panel::DoubleClick<()>,
    /// When the tempo in the top bar was tapped, in window time: the last eight of a run.
    taps: Vec<f64>,
    /// The top bar: where it was laid out, the position typed, which is in front.
    pub(crate) top: crate::topbar::TopBar,
    /// The pointer of this frame, and which part of the window has it (`pointer.rs`).
    pub(crate) hand: crate::pointer::Hand,
    /// The run of taps has set a tempo, so the next tap replaces that step.
    tap_set: bool,
    /// The window's time at the last frame, for commands that have no frame of their own.
    pub(crate) window_time: f64,
    /// The fade last clicked (of an item, and whether the one in) and when: a
    /// second click soon after cycles its shape.
    pub(crate) fade_click: Option<(moody_model::ItemId, bool, f64)>,
    /// Where ⇧-click on a header extends the selection from.
    pub(crate) track_anchor: Option<TrackId>,
    /// The track selection the arming last followed, and the tracks it armed: those are
    /// disarmed again once they are no longer selected, the ones armed by hand are not.
    arm_seen: Option<std::collections::BTreeSet<TrackId>>,
    arm_selected: std::collections::BTreeSet<TrackId>,
    pub(crate) machine: Machine,
    pub(crate) settings: Settings,
    settings_path: PathBuf,
    /// The connections to models, and what is being asked of them.
    pub(crate) assistant: crate::assistant::Assistant,
    /// The settings file's and the theme file's modification times as of the last look.
    settings_seen: Option<SystemTime>,
    theme_seen: Option<SystemTime>,
    /// The colours in use. Drawing code reads them as `self.theme.line`.
    pub(crate) theme: Theme,
    themes_dir: PathBuf,
    theme_problems: Vec<String>,
    /// Whether egui has still to be given the theme's visuals.
    visuals_stale: bool,
    /// The track height setting as last applied, to follow it when it changes.
    track_height_set: f64,
    #[cfg(target_os = "macos")]
    bar: Option<crate::menubar::Bar>,
    pub(crate) keymap: Keymap,
    pub(crate) keymap_path: PathBuf,
    /// When the keymap file was last changed, as of the last look, and when that was.
    keymap_seen: Option<SystemTime>,
    keymap_checked: f64,
    /// The macros of `macros.toml` (A-4).
    pub(crate) macros: crate::macros::MacroFile,
    pub(crate) device_maps: crate::devicemaps::DeviceMapFiles,
    pub(crate) track_presets: crate::presets::TrackPresetFiles,
    /// When the files were last looked at, for all that are watched.
    watch_checked: f64,
    pub(crate) palette: Option<Palette>,
    /// The settings window, while it is open (A-13).
    pub(crate) settings_window: Option<SettingsWindow>,
    /// The About window, while it is open.
    pub(crate) about: Option<crate::about::AboutWindow>,
    /// The context menu, while one is open.
    pub(crate) context: Option<crate::context::ContextMenu>,
    /// Where a `⌃`-press began: let go without moving it opens the context menu.
    pub(crate) ctrl_press: Option<egui::Pos2>,
    /// What the palette ran last, latest first.
    pub(crate) recent: Vec<&'static str>,
    measuring: Option<Measuring>,
    /// The device pair whose stored round trip the engine was last given.
    latency_pair: Option<String>,
    /// Whether the input is open, or was asked for and refused: it follows the arm buttons.
    input_wanted: bool,
    /// The input level, for the status line.
    input_peak: f32,
    /// Whether the user has been told the output is gone, since it was last opened: told
    /// once, while the status line says that Moody is waiting for a device.
    told_gone: bool,
    /// What each track's meter shows, from the peaks the engine gave last frame.
    meters: HashMap<TrackId, Meter>,
    /// The master's meter, from the engine's peak of the output.
    pub(crate) master_meter: Meter,
    /// The window time the meters were last fed, and whether any of them is lit.
    pub(crate) meter_at: f64,
    meters_lit: bool,
    /// Moody or a helper of its plug-ins is the active app (`pace.rs`).
    pub(crate) in_front: bool,
    /// The waveforms of the recording in progress, a take each in the order of its tracks.
    pub(crate) live: Vec<LiveWave>,
    /// What the MIDI recording has heard so far, a take per track, drawn as it comes in.
    pub(crate) live_midi: Vec<moody_engine::MidiTake>,
    /// The last position the engine reported and when it changed, to move the playhead
    /// smoothly between audio callbacks.
    heard: (f64, Instant),
    /// After a seek, until when the engine's old position is ignored.
    hold_until: Option<Instant>,
    pub(crate) message: String,
    /// Where the playhead was when playback or recording last started: Enter goes back to it.
    play_origin: Option<f64>,

    // The camera and gesture state, as tuned in the feel spike.
    pub(crate) pps: f64,
    pub(crate) scroll_t: f64,
    pub(crate) track_h: f32,
    /// The height of the Tempo lane, which is dragged. View state like the track heights.
    pub(crate) tempo_h: f32,
    /// Which global lanes are shown, and those `⌃G` hid, which it brings back. View state.
    pub(crate) shown_lanes: crate::lanes::ShownLanes,
    pub(crate) lanes_before: Option<crate::lanes::ShownLanes>,
    /// What the lower zone shows, if it is open, and how tall it is. View state.
    pub(crate) lower: Option<Lower>,
    pub(crate) lower_h: f32,
    /// Where the lower zone was drawn last frame, for which panel.
    pub(crate) zone: crate::panel::Zone,
    pub(crate) mixer: Mixer,
    pub(crate) render: crate::render::RenderPanel,
    /// Tracks being frozen, and what is known of the frozen files (T-7).
    pub(crate) freezes: crate::freeze::Freezes,
    /// Items being rendered in place (D-12).
    pub(crate) inplace: crate::inplace::InPlaces,
    /// The flatten under way (C-5), while its files are rendered and read.
    pub(crate) flatten: Option<crate::flatten::Flattening>,
    pub(crate) click: crate::clickedit::ClickPanel,
    pub(crate) arrangement_panel: crate::arrpanel::ArrangementPanel,
    /// The MIDI editor: the item it edits, its view, its gesture and the drum maps (`editor/`).
    pub(crate) editor: crate::editor::EditorPanel,
    /// The Media panel, with what is offline and the relink or collect running.
    pub(crate) files: crate::mediapanel::MediaPanel,
    /// The choosers of *Open…* and of an idea's place (S-9, S-11).
    pub(crate) projects: crate::projects::Projects,
    /// What "Import…" was given by the chooser.
    pub(crate) imports: crate::import::Imports,
    /// Whether revealing a rendered file shows it in the Finder; the tests leave it off.
    pub(crate) finder: bool,
    /// Tracks of a height of their own: the factor of `track_h` each has. View state, not
    /// the document, kept with the rest of the view.
    pub(crate) track_scale: BTreeMap<TrackId, f32>,
    pub(crate) scroll_y: f32,
    pub(crate) wave_zoom: f32,
    pub(crate) tool: usize,
    prev_tool: usize,
    /// The key that is holding a tool, and since when.
    tool_down: Option<(Key, Instant)>,
    pub(crate) press: Press,
    /// What `⇧` has made of the timeline's drag of a value since its press.
    pub(crate) finer: crate::finer::Finer,
    /// Automation's points selected and passes being written (X-7).
    pub(crate) autos: crate::automation::Autos,
    /// The project as it was when the drag being previewed began. What a drag snaps to is
    /// read from it: read from the previewed project, the points move with the drag (an
    /// item cut back under the dragged one), and the drag flips between two places.
    pub(crate) rest: Option<moody_model::Project>,
    pub(crate) follow: bool,
    /// Counts the times an action moved the playhead: the Editor pages to it then.
    pub(crate) sought: u64,
    pub(crate) reveal: bool,
    shuttle: f64,
    /// The keys held down that glide the playhead.
    held: Vec<Key>,
    /// The playhead is being glided with ⌘[ / ⌘]; see `keys`.
    gliding: bool,
    pub(crate) view_dur: f64,
    pub(crate) view_h: f32,
    pub(crate) mid_pan: bool,
    /// The view under a press: held against paging, scrolled at the edges by a drag.
    pub(crate) drag_view: crate::timeline::DragView,
    pub(crate) wheel_pending: Option<(f64, egui::Vec2, egui::Modifiers, f32, f32)>,
    pub(crate) last_phys_wheel: f64,
    pub(crate) mid_released_at: f64,
    pub(crate) min_pps: f64,
    pub(crate) cmd_gesture: bool,
    pub(crate) last_wheel: f64,

    started: Instant,
    startup_ms: Option<f32>,
    /// Where the status line was drawn, and its pieces about the output and the input.
    status: egui::Rect,
    /// Whether the Properties window is open, and where it was drawn (`properties.rs`).
    pub(crate) properties: crate::properties::Properties,
    /// The list of a track's fx that its header's chip opens (`fxlist.rs`).
    pub(crate) fx_list: crate::fxlist::FxList,
    /// The comments' pins and the conversation open at one (`comments.rs`).
    pub(crate) comments: crate::comments::Comments,
    pub(crate) comment_list: crate::commentlist::CommentList,
    /// The left zone's inspector (`inspector.rs`).
    pub(crate) inspector: crate::inspector::Inspector,
    pub(crate) track_list: crate::tracklist::TrackList,
    /// The mixer and the Editor in windows of their own (`panelwindow.rs`).
    pub(crate) out: crate::panelwindow::Outs,
    /// Where the status line's Output, Input and load were drawn, and its capture and dropouts.
    status_audio: [Option<egui::Rect>; 3],
    status_capture: Option<egui::Rect>,
    status_dropouts: Option<egui::Rect>,
    status_pieces: Vec<(&'static str, egui::Rect)>,
    /// The dropouts the status line was told to forget: it counts those after.
    xruns_seen: u32,
    /// Where the status line's buttons of the mixer and the Editor were drawn.
    status_panels: [Option<egui::Rect>; 2],
    /// How far start-up had come, in ms since the process began, at each of its steps.
    marks: Vec<(&'static str, f32)>,
    /// Whether the plug-ins' loads still wait for the window to be on screen.
    loads_held: bool,
    cpu_ms: f32,
}

impl App {
    pub fn new(options: Options) -> Self {
        // The window and its GPU device exist by now: their making is the first step.
        let window_ms = options.started.elapsed().as_secs_f32() * 1000.0;
        let Options {
            paths,
            started,
            audio,
            simulated,
            ideas_dir,
            cache_dir,
            machine_path,
            settings_path,
            themes_dir,
            keymap_path,
            plugin_dirs,
            finder,
            title_bar,
            assistant,
        } = options;
        let mut app = Self {
            store: None,
            journal: None,
            lock: None,
            outside: Default::default(),
            other: None,
            ideas_dir,
            loader: Loader::new(&cache_dir),
            analyser: crate::analyser::Analyser::new(&cache_dir),
            view_seen: None,
            view_changed: 0.0,
            view_kept: None,
            dirty_since: None,
            title: None,
            window_title: "Moody".to_string(),
            title_bar,
            title_pressed: None,
            full_screen_asked: false,
            audio,
            midi_open: false,
            window: egui::Rect::NOTHING,
            lanes: egui::Rect::NOTHING,
            session: Session::new(Project::new()),
            engine: simulated.map_or_else(Engine::new, Engine::simulated),
            plugins: crate::plugins::start(plugin_dirs, &cache_dir),
            plugins_frame: None,
            media: Media::new(),
            peaks: HashMap::new(),
            pending: paths,
            synced: None,
            frames: 0,
            playing: false,
            recording: None,
            looping: false,
            loop_sent: None,
            route_sent: None,
            engine_played: false,
            entry_now: None,
            input_menu: None,
            rename: None,
            lane: Lanes::default(),
            takes: Takes::default(),
            header_click: None,
            grip_click: None,
            pan_click: Default::default(),
            tempo_grip_click: None,
            tempo_h: crate::lanes::TEMPO_H,
            shown_lanes: Default::default(),
            lanes_before: None,
            lower: None,
            lower_h: LOWER_H,
            out: Default::default(),
            fx_list: Default::default(),
            comments: Default::default(),
            comment_list: Default::default(),
            inspector: Default::default(),
            track_list: Default::default(),
            zone: Default::default(),
            mixer: Mixer::default(),
            render: Default::default(),
            freezes: Default::default(),
            inplace: Default::default(),
            flatten: None,
            click: Default::default(),
            arrangement_panel: Default::default(),
            editor: Default::default(),
            files: Default::default(),
            projects: Default::default(),
            imports: Default::default(),
            finder,
            crossfade_click: None,
            block_click: None,
            below_click: Default::default(),
            taps: Vec::new(),
            top: Default::default(),
            hand: Default::default(),
            tap_set: false,
            window_time: 0.0,
            fade_click: None,
            track_anchor: None,
            arm_seen: None,
            arm_selected: Default::default(),
            machine: Machine::load(&machine_path),
            settings: Settings::defaults(),
            assistant: crate::assistant::Assistant::new(
                settings_path.parent().map_or_else(config_dir, Path::to_path_buf).join("assistant.toml"),
                assistant,
            ),
            settings_path,
            settings_seen: None,
            theme_seen: None,
            theme: theme::builtin("dark").expect("the dark theme ships"),
            themes_dir,
            theme_problems: Vec::new(),
            visuals_stale: true,
            track_height_set: 0.0,
            #[cfg(target_os = "macos")]
            bar: None,
            keymap: Keymap::builtin(),
            keymap_path,
            keymap_seen: None,
            keymap_checked: 0.0,
            macros: Default::default(),
            device_maps: Default::default(),
            track_presets: Default::default(),
            watch_checked: 0.0,
            palette: None,
            settings_window: None,
            about: None,
            context: None,
            ctrl_press: None,
            recent: Vec::new(),
            measuring: None,
            latency_pair: None,
            input_wanted: false,
            input_peak: 0.0,
            told_gone: false,
            meters: HashMap::new(),
            master_meter: Meter::new(false, 2, 0.0),
            meter_at: 0.0,
            meters_lit: false,
            in_front: true,
            live: Vec::new(),
            live_midi: Vec::new(),
            heard: (0.0, Instant::now()),
            hold_until: None,
            play_origin: None,
            message: String::new(),
            pps: 60.0,
            scroll_t: 0.0,
            track_h: 72.0,
            track_scale: BTreeMap::new(),
            scroll_y: 0.0,
            wave_zoom: 1.0,
            tool: SELECT,
            prev_tool: SELECT,
            tool_down: None,
            press: Press::None,
            finer: Default::default(),
            autos: Default::default(),
            rest: None,
            follow: true,
            sought: 0,
            reveal: false,
            shuttle: 0.0,
            held: Vec::new(),
            gliding: false,
            view_dur: 100.0,
            view_h: 600.0,
            mid_pan: false,
            drag_view: Default::default(),
            wheel_pending: None,
            last_phys_wheel: -1.0,
            mid_released_at: -1.0,
            min_pps: 1.0,
            cmd_gesture: false,
            last_wheel: -1.0,
            started,
            startup_ms: None,
            status: egui::Rect::NOTHING,
            properties: Default::default(),
            status_audio: [None; 3],
            status_capture: None,
            status_dropouts: None,
            status_pieces: Vec::new(),
            xruns_seen: 0,
            status_panels: [None; 2],
            marks: vec![("window", window_ms)],
            // A device stepped by a test has no screen to wait for.
            loads_held: audio && !matches!(simulated, Some(Drive::Stepped)),
            cpu_ms: 0.0,
        };
        app.load_settings();
        app.load_macros();
        app.load_device_maps();
        app.load_track_presets();
        app.load_keymap();
        app.engine.set_fx_factory(app.plugins.factory());
        // The devices this machine was set to, opened on the first frame; the monitor
        // section as it was left.
        let _ = app.engine.choose(app.machine.devices.clone());
        app.engine.set_listen(app.machine.monitor.listen());
        app.engine.set_monitor_fx(app.machine.monitor_fx.clone());
        app.plugins.pause_loads(app.loads_held);
        app.mark("settings");
        app
    }

    fn mark(&mut self, step: &'static str) {
        self.marks.push((step, self.started.elapsed().as_secs_f32() * 1000.0));
    }

    /// The steps of start-up and when each was done, in ms since the process began. The
    /// last, "shown", is the first frame drawn after the project and the audio output
    /// were opened: what the settings window calls the start.
    pub fn startup(&self) -> &[(&'static str, f32)] {
        &self.marks
    }

    /// The folder of the user's settings, keys, themes and render presets.
    pub(crate) fn config_dir(&self) -> PathBuf {
        self.settings_path.parent().map_or_else(config_dir, Path::to_path_buf)
    }

    pub(crate) fn cursor(&self) -> f64 {
        self.session.view().cursor
    }

    /// Runs an action. An action with nothing to work on is not an error worth showing.
    pub(crate) fn act(&mut self, id: &str, args: Value) {
        let before = self.cursor();
        if self.monitor_fx_action(id, &args) {
            return;
        }
        self.share_settings();
        let args = self.with_settings(id, args);
        self.store_plugin_states();
        if id == "automation.add" {
            self.describe_plugins();
        }
        let result = self.session.run(id, args);
        self.settle(result, before);
    }

    /// Tells the session the settings it reads itself: how long an overlap is still a
    /// crossfade where something lands (a recording, a choice of take).
    pub(crate) fn share_settings(&mut self) {
        let max = self.settings.num("crossfade_max");
        if self.session.view().crossfade_max != max {
            self.session.view_mut().crossfade_max = max;
        }
    }

    /// `args` with the settings an action takes as arguments filled in: how long a
    /// crossfade an edit may leave on its own.
    pub(crate) fn with_settings(&self, id: &str, mut args: Value) -> Value {
        const CROSSFADING: [&str; 5] =
            ["item.move_by", "item.trim_by", "item.trim_start_to_cursor", "item.trim_end_to_cursor", "item.crossfade"];
        if CROSSFADING.contains(&id) && args.get("crossfade_max").is_none() {
            if args.is_null() {
                args = json!({});
            }
            args["crossfade_max"] = json!(self.settings.num("crossfade_max"));
        }
        // Automation follows items unless the setting says not (DESIGN §8).
        const FOLLOWING: [&str; 3] = ["item.move_by", "item.duplicate", "item.duplicate_to"];
        if FOLLOWING.contains(&id) && args.get("automation").is_none() {
            if args.is_null() {
                args = json!({});
            }
            args["automation"] = json!(self.settings.text("automation_follows_items") != "off");
        }
        args
    }

    /// Runs an action as the current state of a drag (see `Session::preview`).
    pub(crate) fn preview(&mut self, id: &str, args: Value) {
        if self.monitor_fx_action(id, &args) {
            return;
        }
        let before = self.cursor();
        self.share_settings();
        let args = self.with_settings(id, args);
        if !self.session.previewing() {
            self.rest = Some(self.session.project().clone());
        }
        let result = self.session.preview(id, args);
        self.settle(result, before);
    }

    pub(crate) fn settle(&mut self, result: Result<(), Error>, cursor_before: f64) {
        match result {
            Ok(()) | Err(Error::Disabled(_)) => {}
            Err(e) => self.message = e.to_string(),
        }
        // What an action has to say besides (a bar a range operation gave a signature).
        if let Some(note) = self.session.view_mut().note.take() {
            self.message = note;
        }
        let cursor = self.cursor();
        if cursor != cursor_before {
            self.reveal = true;
            self.sought += 1;
            // A recording is placed by where the transport is, so it is left alone.
            if self.playing && !self.gliding && self.recording.is_none() {
                self.seek(cursor);
            }
        }
    }

    fn seek(&mut self, secs: f64) {
        self.engine.seek(secs);
        self.heard = (secs, Instant::now());
        // A device's next callback may still report where it was; a stepped one cannot.
        self.hold_until = (!self.engine.stepped()).then(|| Instant::now() + Duration::from_millis(80));
    }

    fn toggle_play(&mut self) {
        if self.measuring.is_some() {
            return;
        }
        if self.recording.is_some() || self.playing {
            self.stop(self.settings.text("stop_returns") != "off");
        } else if self.render_borrows() {
            self.message = LENT.into();
        } else if self.output_missing() {
            self.message = WAITING.into();
        } else {
            self.play_origin = Some(self.cursor());
            // An arrangement plays from the playhead when it is in one of its sections,
            // else from its first. Round a loop the timeline plays as it lies.
            self.sync_route();
            let from = self.arrangement_start(self.cursor()).filter(|_| self.route_sent.is_some()).unwrap_or(self.cursor());
            self.session.view_mut().cursor = from;
            let sections = &self.session.project().props.sections;
            let played = self.arrangement().map(|a| a.played(sections)).unwrap_or_default();
            self.entry_now = played.iter().position(|s| from >= s.start - 1e-9 && from < s.end());
            self.seek(from);
            // The first stretch that holds the place, whichever the transport stood in.
            let leg = self.legs().iter().position(|l| from >= l.start - 1e-9 && from < l.end - 1e-9);
            if let Some(leg) = leg.filter(|_| self.route_sent.is_some()) {
                self.engine.seek_leg(leg, from);
            }
            self.engine.play();
            self.playing = true;
            self.engine_played = false;
            self.follow = true;
        }
    }

    /// Gives the engine the stretches of the arrangement chosen, or none: while a take is
    /// made and round a loop the timeline plays as it lies.
    fn sync_route(&mut self) {
        let legs: Vec<(f64, f64)> = self.legs().iter().map(|l| (l.start, l.end)).collect();
        let wanted = Some(legs).filter(|l| !l.is_empty() && self.recording.is_none() && !self.loop_on());
        if wanted != self.route_sent {
            self.engine.set_route(wanted.clone());
            self.route_sent = wanted;
        }
    }

    /// Whether the range is looped: then the timeline plays as it lies, round it.
    pub(crate) fn loop_on(&self) -> bool {
        self.looping && self.session.view().range.is_some()
    }

    /// Follows an arrangement as it plays: which entry it is in, by the stretch the engine
    /// says it is in, and its end, where the engine stops by itself and the window stops
    /// as Space would.
    fn follow_route(&mut self) {
        if !self.playing || self.route_sent.is_none() {
            self.entry_now = None;
            return;
        }
        let project = self.session.project();
        let played = self.arrangement().map(|a| a.played(&project.props.sections)).unwrap_or_default();
        let legs = self.legs();
        let cursor = self.cursor();
        if let Some(n) = self.engine.leg().filter(|n| *n < legs.len()) {
            // Of the entries that make up the stretch, the one the playhead is in.
            let until = legs.get(n + 1).map_or(played.len(), |next| next.entry);
            let holds = |e: &usize| played.get(*e).is_some_and(|s| cursor >= s.start - 1e-9 && cursor < s.end());
            self.entry_now = (legs[n].entry..until).find(holds).or(self.entry_now);
        }
        let engine = self.engine.playing();
        self.engine_played |= engine;
        if self.engine_played && !engine && self.recording.is_none() {
            self.stop(self.settings.text("stop_returns") != "off");
        }
    }

    /// Enter: stops the way Space does not (the setting `stop_returns`): in place when
    /// Space returns, back where it started when Space stays. Does nothing while stopped.
    fn stop_and_return(&mut self) {
        if self.measuring.is_none() && (self.playing || self.recording.is_some()) {
            self.stop(self.settings.text("stop_returns") == "off");
        }
    }

    /// Stops playback or a recording, which ends as it does either way, and with `back`
    /// puts the playhead where playback or the recording started.
    pub(crate) fn stop(&mut self, back: bool) {
        if self.recording.is_some() {
            self.stop_recording();
        }
        if self.playing {
            self.engine.stop();
            self.playing = false;
        }
        // The engine is not sought: it is when playback starts, and a seek would clear what
        // the meters measured, which is read once the music has stopped.
        if let Some(origin) = self.play_origin.take().filter(|_| back) {
            self.act("cursor.set", json!({ "seconds": origin }));
        }
    }

    /// The stretch of the timeline the recording on `track` has taken so far, if one is
    /// running: from the punch-in point, growing with the playhead up to the punch-out.
    pub fn recording_span(&self, track: TrackId) -> Option<(f64, f64)> {
        let r = self.recording.as_ref().filter(|r| r.tracks.contains(&track) || r.midi.contains(&track))?;
        // Round a loop: the pass that is being played.
        let from = r.looped.filter(|_| r.wrapped).map_or(r.punch.from, |(start, _)| start);
        Some((from, r.tail.map_or_else(|| r.punch.end_at(self.cursor()), |(_, until)| until)))
    }

    /// The notes a recording from a MIDI keyboard on `track` has heard so far: (on, off,
    /// the note), seconds on the timeline. Empty when it is not being recorded.
    pub fn live_notes(&self, track: TrackId) -> Vec<(f64, f64, moody_model::Note)> {
        self.live_midi.iter().filter(|m| m.track == track).flat_map(|m| m.notes.iter().copied()).collect()
    }

    /// Each frame of a recording: what the armed tracks that take MIDI have heard so far,
    /// from the punch-in (or the pass of the loop being played) to the playhead.
    pub(crate) fn read_live_midi(&mut self) {
        let Some(recording) = self.recording.as_ref().filter(|r| !r.midi.is_empty()) else { return };
        let Some(track) = recording.midi.first() else { return };
        let Some((from, until)) = self.recording_span(*track) else { return };
        self.live_midi = self.engine.live_midi(from, until);
    }

    /// Fetches the bins the recording has written since the last frame.
    fn read_live(&mut self) {
        let Some(recording) = &self.recording else { return };
        // Until the engine places the take (and when it cannot, its clocks disagreeing), the
        // waveform is where the take will go then: where the transport started.
        let fallback = recording.punch.start;
        let have = self.live.iter().map(LiveWave::bins).min().unwrap_or(0);
        let takes = self.engine.live_takes(have);
        if takes.len() != recording.tracks.len() {
            return;
        }
        let fresh = takes.first().is_some_and(|t| self.live.first().is_none_or(|w| w.recording != t.recording));
        if fresh || self.live.len() != takes.len() {
            self.live.clear();
            if fresh && have > 0 {
                // Bins from the middle of a recording that is not ours: ask again from the start.
                return;
            }
            for (track, take) in recording.tracks.iter().zip(&takes) {
                self.live.push(LiveWave {
                    track: *track,
                    recording: take.recording,
                    start: take.start.or(Some(fallback)),
                    channels: vec![Vec::new(); take.channels.len()],
                    ended: None,
                });
            }
        }
        for (wave, take) in self.live.iter_mut().zip(takes) {
            // Round a loop the bins are placed as the pass being played has them.
            let pass = take.passes.last().map(|(frame, pos)| pos - *frame as f64 / take.rate.max(1) as f64);
            wave.start = pass.or(take.start).or(Some(fallback));
            wave.channels.resize(take.channels.len(), Vec::new());
            for (mine, new) in wave.channels.iter_mut().zip(take.channels) {
                // Only whole runs of bins are added; if the engine's do not follow ours, start over.
                if take.first <= mine.len() {
                    mine.truncate(take.first);
                    mine.extend(new);
                } else {
                    mine.clear();
                }
            }
        }
    }

    /// Reads the engine's peaks once and moves every track's meter on: an armed track
    /// shows the input channels it records from, any other its output.
    fn update_meters(&mut self, ctx: &egui::Context, now: f64) {
        let output = self.engine.take_track_peaks();
        let input = self.engine.take_input_peaks();
        let recorded = |t: &moody_model::Track| records(t).then(|| t.props.input.unwrap_or(DEFAULT_INPUT));
        let all = self.session.project().tracks_flat().into_iter();
        let tracks: Vec<(TrackId, Option<Input>, usize)> =
            all.map(|(t, _)| (t.id, recorded(t), t.props.format.channels())).collect();
        self.meters.retain(|id, _| tracks.iter().any(|(t, ..)| t == id));
        for (id, armed, format) in tracks {
            let (is_input, channels, peaks) = match armed {
                Some(armed) => {
                    let at = |n: usize| input.get((armed.first as usize).saturating_sub(1) + n).copied().unwrap_or(0.0);
                    match armed.count {
                        1 => (true, 1, [at(0); 2]),
                        _ => (true, 2, [at(0), at(1)]),
                    }
                }
                None => {
                    let [l, r] = output.iter().find(|(t, _)| *t == id).map_or([0.0; 2], |(_, p)| *p);
                    // A mono track's one bar: its level after the fader, which the pan
                    // leaves on the nearer side.
                    let peaks = if format == 1 { [l.max(r); 2] } else { [l, r] };
                    (false, format, peaks)
                }
            };
            let meter = self.meters.entry(id).or_insert_with(|| Meter::new(is_input, channels, now));
            if !meter.is(is_input, channels) {
                *meter = Meter::new(is_input, channels, now);
            }
            meter.feed(peaks, now);
        }
        self.master_meter.feed(self.engine.take_peak(), now);
        self.meter_at = now;
        self.meters_lit = self.meters.values().any(|m| m.lit(now)) || self.master_meter.lit(now);
        if self.meters_lit {
            self.repaint_moving_after(ctx, Duration::from_millis(33));
        }
    }

    /// What the meter on `track`'s header shows, when it has one.
    pub fn meter(&self, track: TrackId) -> Option<MeterReading> {
        self.meters.get(&track).map(|m| m.reading(self.meter_at))
    }

    /// Whether any meter shows something, so that the window keeps redrawing; when none
    /// does, the meters leave the window to sleep.
    pub fn meters_lit(&self) -> bool {
        self.meters_lit
    }

    /// How many bins of its waveform the recording on `track` has, once it has begun.
    pub fn live_bins(&self, track: TrackId) -> usize {
        self.live.iter().find(|w| w.track == track).map_or(0, LiveWave::bins)
    }

    /// Where the first frame of the recording on `track` is on the timeline.
    pub fn live_start(&self, track: TrackId) -> Option<f64> {
        self.live.iter().find(|w| w.track == track).and_then(|w| w.start)
    }

    /// Runs the simulated device (`Drive::Stepped`) on for `secs`, on this thread. Does
    /// nothing on any other device.
    pub fn advance_device(&mut self, secs: f64) {
        self.engine.advance(secs);
    }

    /// As `advance_device`, and returns what the simulated output played meanwhile:
    /// interleaved stereo at its rate.
    pub fn hear_device(&mut self, secs: f64) -> Vec<f32> {
        self.engine.advance_heard(secs)
    }

    /// Whether the transport is running.
    pub fn playing(&self) -> bool {
        self.playing
    }

    pub fn recording(&self) -> bool {
        self.recording.is_some()
    }

    /// Whether the transport is running in towards the punch-in point of a recording.
    pub fn pre_rolling(&self) -> bool {
        self.recording.as_ref().is_some_and(|r| r.tail.is_none() && r.punch.phase(self.cursor()) == Phase::PreRoll)
    }

    /// Whether the range is being looped.
    pub fn looping(&self) -> bool {
        self.looping
    }

    /// What `R` would do now: where the transport would start and where the take is.
    pub fn record_plan(&self) -> Punch {
        let view = self.session.view();
        let bars = self.settings.num("pre_roll_bars");
        Punch::plan(&self.tempo(), view.cursor, view.range, bars, self.playing)
    }

    /// `L`: loops playback over the range, or stops looping. Not while recording: a
    /// recording begun with the loop on goes round it until it is stopped (R-6).
    fn toggle_loop(&mut self) {
        if self.recording.is_some() {
            return;
        }
        if !self.looping && self.session.view().range.is_none() {
            return self.message = "no range to loop".into();
        }
        self.looping = !self.looping;
    }

    /// The tracks that record when `R` is pressed, and hear their input.
    fn armed(&self) -> Vec<&Track> {
        self.session.project().tracks_flat().into_iter().map(|(t, _)| t).filter(|t| records(t)).collect()
    }

    /// The inputs a track can be given: every channel of the input device on its own,
    /// then the stereo pairs.
    fn input_choices(&self) -> Vec<Input> {
        let channels = if self.audio { self.engine.input_channels().unwrap_or(2) } else { 2 }.max(1);
        let mono = (1..=channels).map(|first| Input { first, count: 1 });
        mono.chain((1..channels).step_by(2).map(|first| Input { first, count: 2 })).collect()
    }

    /// Opens the menu of inputs for `track`, hanging from `at`.
    pub(crate) fn open_input_menu(&mut self, track: TrackId, at: egui::Pos2) {
        let midi = self.session.project().track(track).filter(|t| t.takes_midi());
        let choices = match midi {
            Some(t) => {
                let ins = self.midi_choices().into_iter().map(InputChoice::Midi);
                ins.chain(self.midi_out_choices(t)).collect()
            }
            None => self.input_choices().into_iter().map(InputChoice::Audio).collect(),
        };
        self.input_menu = Some(InputMenu { track, at, choices });
    }

    /// The rows of the open input menu, kept inside `within`.
    pub(crate) fn input_menu_rows(&self, within: egui::Rect) -> Vec<(egui::Rect, InputChoice)> {
        let Some(menu) = &self.input_menu else { return Vec::new() };
        let audio = menu.choices.iter().all(|c| matches!(c, InputChoice::Audio(_)));
        let size = egui::vec2(if audio { 120.0 } else { 210.0 }, 20.0);
        let top = menu.at.y.min(within.bottom() - size.y * menu.choices.len() as f32 - 4.0).max(within.top());
        let left = menu.at.x.min(within.right() - size.x - 4.0);
        let row = |n: usize| egui::Rect::from_min_size(egui::pos2(left, top + n as f32 * size.y), size);
        menu.choices.iter().enumerate().map(|(n, input)| (row(n), input.clone())).collect()
    }

    /// A press while the input menu is open: on a row it gives the track that input.
    /// Either way the menu closes and the press goes no further.
    pub(crate) fn press_input_menu(&mut self, p: egui::Pos2, within: egui::Rect) {
        let chosen = self.input_menu_rows(within).into_iter().find(|(row, _)| row.contains(p)).map(|(_, input)| input);
        let Some(menu) = self.input_menu.take() else { return };
        let place = if chosen.is_some() { crate::gestures::headers::INPUT_ROW } else { crate::gestures::headers::INPUT_BESIDE };
        self.did(place, crate::gestures::Kind::Click);
        self.session.view_mut().selection.tracks = [menu.track].into();
        match chosen {
            Some(InputChoice::Audio(input)) => self.act("track.set_input", json!({ "first": input.first, "count": input.count })),
            Some(InputChoice::Midi(input)) => {
                let channel = input.channel.map_or(0, |c| c + 1);
                self.act("track.set_midi_input", json!({ "port": input.port.unwrap_or_default(), "channel": channel }))
            }
            Some(InputChoice::Out(None)) => self.act("track.set_midi_output", json!({ "port": "" })),
            // A port: its channel next, in the same place.
            Some(InputChoice::Out(Some(port))) => {
                let choices = self.midi_channel_choices(&port);
                self.input_menu = Some(InputMenu { choices, ..menu });
            }
            Some(InputChoice::Channel(port, c)) => {
                self.act("track.set_midi_output", json!({ "port": port, "channel": c as f64 + 1.0 }))
            }
            Some(InputChoice::Map(id)) => self.act("track.set_device_map", json!({ "map": id.unwrap_or_default() })),
            None => {}
        }
    }

    /// `R`: starts recording on the armed tracks from the playhead, or stops. With no
    /// track armed, a new armed track is made, so that `R` always records (B-2).
    fn toggle_record(&mut self) {
        if self.measuring.is_some() {
            return;
        }
        if self.recording.is_some() {
            return self.stop_recording();
        }
        if self.other.is_some() {
            return self.message = "cannot record: the project is read-only".into();
        }
        if self.output_missing() {
            return self.message = WAITING.into();
        }
        self.session.commit_preview();
        if self.armed().is_empty() && self.armed_midi().is_empty() {
            let result = self.session.edit("Add armed track", |t| {
                let index = t.project().tracks.len();
                let mut track = Track::new(format!("Audio {}", t.project().tracks_flat().len() + 1));
                let [r, g, b] = self.theme.palette(index);
                track.props.colour = Some(Colour(r, g, b));
                track.props.armed = true;
                t.view.selection.tracks = [track.id].into();
                t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index }, track })
            });
            if let Err(e) = result {
                return self.message = e.to_string();
            }
        }
        if !self.audio {
            return self.message = "cannot record: audio is off".into();
        }
        if self.render_borrows() {
            return self.message = LENT.into();
        }
        // Tracks that take MIDI record it, and need no audio input.
        let audio = !self.armed().is_empty();
        if audio && let Err(e) = self.engine.open_input() {
            return self.message = format!("cannot record: {e}");
        }
        self.input_wanted |= audio;
        let Some(store) = self.ensure_store() else { return };
        let mut tracks = Vec::new();
        let mut takes = Vec::new();
        for track in self.armed() {
            let input = track.props.input.unwrap_or(DEFAULT_INPUT);
            match store.recording_path(&track.props.name) {
                Ok(path) => {
                    // Two tracks of the same name, armed together, must not share a file.
                    let path = if takes.iter().any(|t: &TakeSpec| t.path == path) {
                        path.with_file_name(format!(
                            "{} {}.wav",
                            path.file_stem().unwrap_or_default().to_string_lossy(),
                            track.id
                        ))
                    } else {
                        path
                    };
                    tracks.push(track.id);
                    takes.push(TakeSpec { path, first: input.first.saturating_sub(1), count: input.count });
                }
                Err(e) => return self.message = format!("cannot record: {e}"),
            }
        }
        if audio && let Err(e) = self.engine.record(takes) {
            return self.message = format!("cannot record: {e}");
        }
        let midi = self.start_midi_recording();
        self.live.clear();
        let mut punch = self.record_plan();
        // Round a loop there is no punch-out: every pass is a take, until it is stopped.
        let looped = self.session.view().range.filter(|(_, end)| self.looping && punch.from < *end);
        if looped.is_some() {
            punch.to = None;
        }
        self.recording = Some(Recording { punch, tracks, midi, tail: None, looped, wrapped: false, last_pos: punch.start });
        self.message.clear();
        if !self.playing {
            // Capture begins with the transport, bars before the take if there is pre-roll.
            self.play_origin = Some(self.cursor());
            self.seek(punch.start);
            self.engine.play();
            self.playing = true;
            self.follow = true;
        }
    }

    /// Stops recording by hand. The take ends where the transport is, but the input is
    /// kept for the post-roll so that a late stop can be trimmed back out (R-4); a second
    /// stop in that time finishes at once, and so does one during the pre-roll, which has
    /// no take to give a tail to.
    fn stop_recording(&mut self) {
        let Some(recording) = &self.recording else { return };
        let until = recording.punch.end_at(self.cursor());
        // Past a punch-out the input went on being kept: that much of the post-roll is had.
        let post = self.settings.num("post_roll") - (self.cursor() - until).max(0.0);
        if recording.tail.is_some() || post <= 0.0 || until <= recording.punch.from {
            return self.finish_recording();
        }
        self.begin_tail(until, post);
        self.engine.stop();
        self.playing = false;
    }

    /// The take has ended at `until`: capture runs on for `post` seconds, then finishes.
    fn begin_tail(&mut self, until: f64, post: f64) {
        if let Some(recording) = &mut self.recording {
            recording.tail = Some((Instant::now() + Duration::from_secs_f64(post), until));
        }
    }

    /// When the post-roll is over.
    fn follow_recording(&mut self, ctx: &egui::Context) {
        let pos = self.cursor();
        if let Some(recording) = self.recording.as_mut().filter(|r| r.tail.is_none()) {
            recording.wrapped |= recording.looped.is_some() && pos < recording.last_pos - 1e-3;
            recording.last_pos = pos;
        }
        let Some(recording) = &self.recording else { return };
        match recording.tail {
            Some((deadline, _)) if Instant::now() >= deadline => self.finish_recording(),
            Some(_) => ctx.request_repaint_after(Duration::from_millis(20)),
            // Past the punch-out the transport plays on and the input is kept, behind the
            // take's right edge, until it is stopped by hand.
            None => {}
        }
    }

    /// Stops the transport, finishes the files and puts them on their tracks.
    fn finish_recording(&mut self) {
        let Some(recording) = self.recording.as_ref() else { return };
        let until = recording.tail.map_or_else(|| recording.punch.end_at(self.cursor()), |(_, until)| until);
        // What came in since the last frame belongs to the waveform too.
        self.read_live();
        let mut waves = std::mem::take(&mut self.live);
        self.live_midi.clear();
        let Some(recording) = self.recording.take() else { return };
        let done = self.engine.finish();
        let mut notes = Vec::new();
        let (midi, short_midi) =
            self.finish_midi_recording(recording.punch.start, recording.punch.from, until, recording.looped, &mut notes);
        self.engine.stop();
        self.playing = false;
        let Some(store) = self.store.clone() else { return };
        let mut recorded = Vec::new();
        let mut short = CutShort { takes: Vec::new(), midi: short_midi };
        let loop_end = recording.looped.map_or(f64::INFINITY, |(_, end)| end);
        for (track, take) in recording.tracks.iter().zip(done) {
            let take = match take {
                Ok(take) => take,
                Err(e) => {
                    notes.push(e.to_string());
                    continue;
                }
            };
            if take.frames == 0 {
                let _ = std::fs::remove_file(&take.path);
                notes.push("no audio came in".to_string());
                continue;
            }
            let hash = match content_hash(&take.path) {
                Ok(hash) => hash,
                Err(e) => {
                    notes.push(format!("{}: {e}", take.path.display()));
                    continue;
                }
            };
            let file_start = take.start.unwrap_or(recording.punch.start);
            let secs = take.frames as f64 / take.rate as f64;
            // Round a loop the file holds every pass, one after the other (R-6).
            let passes: Vec<Pass> = passes(file_start, take.rate, &take.passes, recording.punch.from, until, loop_end)
                .into_iter()
                .filter(|p| placement(p.file_start, secs, p.from, p.until).is_some())
                .collect();
            // Stopped before the punch-in point: all there is is pre-roll, so it is dropped.
            let Some(heard) = passes.iter().rfind(|p| p.complete).or(passes.last()).copied() else {
                let _ = std::fs::remove_file(&take.path);
                notes.push("stopped before the take began".to_string());
                continue;
            };
            if take.lost > 0 {
                notes.push(format!("{} frames were lost", take.lost));
            }
            let source = Source {
                id: SourceId::new(),
                path: store.source_path(&take.path),
                hash: hash.clone(),
                rate: take.rate,
                channels: take.channels,
                frames: take.frames,
            };
            self.loader.load(source.id, take.path.clone(), hash);
            notes.push(take_level(take.peak));
            notes.push(format!("round trip {:.1} ms", take.round_trip * 1e3));
            if let Some(wave) = waves.iter_mut().find(|w| w.track == *track) {
                wave.start = Some(heard.file_start);
                wave.ended = Some((source.id, heard.from, heard.until));
            }
            for pass in passes {
                let take = Recorded {
                    track: *track,
                    source: source.clone(),
                    file_start: pass.file_start,
                    from: pass.from,
                    until: pass.until,
                };
                // The pass that was stopped is kept, under the last one played to the end.
                match pass.complete || !heard.complete {
                    true => recorded.push(take),
                    false => short.takes.push(take),
                }
            }
        }
        // Kept until the item's own peaks are loaded, so that its waveform does not blink.
        waves.retain(|w| w.ended.is_some());
        self.live = waves;
        notes.dedup();
        self.message = notes.join(" · ");
        if (!recorded.is_empty() || !midi.is_empty())
            && let Err(e) = add_loop_recordings(&mut self.session, recorded, midi, short)
        {
            self.message = e.to_string();
        }
    }

    /// `⇧R`: puts what the armed tracks played in the last minutes on them as takes, whether
    /// or not anything was recording (R-7): a stretch played with the transport running
    /// where it was heard, one played while it stood still at the playhead, oldest first,
    /// as one undo step. What was handed out once is not handed out again.
    fn capture(&mut self) {
        if self.measuring.is_some() || self.recording.is_some() {
            return self.message = "cannot capture while recording".into();
        }
        if self.other.is_some() {
            return self.message = "cannot capture: the project is read-only".into();
        }
        if !self.audio {
            return self.message = "cannot capture: audio is off".into();
        }
        let names: HashMap<TrackId, String> = self.armed().iter().map(|t| (t.id, t.props.name.clone())).collect();
        if names.is_empty() && self.armed_midi().is_empty() {
            return self.message = "nothing to capture: arm a track and play".into();
        }
        let Some(store) = self.ensure_store() else { return };
        let name = |track| names.get(&track).map_or("Take", String::as_str);
        let taken = self.engine.capture(|track| store.recording_path(name(track)).unwrap_or_default());
        let mut recorded = Vec::new();
        let mut notes = Vec::new();
        let mut secs = 0.0;
        for captured in taken {
            let captured = match captured {
                Ok(captured) => captured,
                Err(e) => {
                    notes.push(e.to_string());
                    continue;
                }
            };
            let hash = match content_hash(&captured.path) {
                Ok(hash) => hash,
                Err(e) => {
                    notes.push(format!("{}: {e}", captured.path.display()));
                    continue;
                }
            };
            let source = Source {
                id: SourceId::new(),
                path: store.source_path(&captured.path),
                hash: hash.clone(),
                rate: captured.rate,
                channels: captured.channels,
                frames: captured.frames,
            };
            self.loader.load(source.id, captured.path.clone(), hash);
            let len = captured.frames as f64 / captured.rate as f64;
            secs += len;
            let (track, start) = (captured.track, captured.start);
            recorded.push(Recorded { track, source, file_start: start, from: start, until: start + len });
        }
        let midi = self.capture_midi();
        secs += midi.iter().map(|m| m.until - m.from).sum::<f64>();
        if recorded.is_empty() && midi.is_empty() {
            notes.insert(0, "nothing to capture: nothing was played since the last capture".into());
        } else {
            let n = recorded.len() + midi.len();
            let total = secs.round() as u64;
            notes.insert(0, format!("captured {n} take{} ({}:{:02})", if n == 1 { "" } else { "s" }, total / 60, total % 60));
            if let Err(e) = add_captures_with_midi(&mut self.session, recorded, midi) {
                notes = vec![e.to_string()];
            }
        }
        self.message = notes.join(" · ");
    }

    /// The output and input devices that are open, as the settings name the pair.
    fn device_pair(&self) -> Option<String> {
        let (input, in_rate, _) = self.engine.input()?;
        Some(pair(self.engine.device()?, self.engine.rate()?, input, in_rate))
    }

    /// The measured round trip of the devices in use, and whether one is being measured.
    pub(crate) fn round_trip_now(&self) -> (Option<f64>, bool) {
        (self.latency_pair.as_ref().and_then(|pair| self.machine.round_trip(pair)), self.measuring.is_some())
    }

    /// The open project's name and its folder; an idea that was never saved has neither.
    pub(crate) fn project_place(&self) -> Option<(String, PathBuf)> {
        self.store.as_ref().map(|store| (store.name(), store.dir().to_path_buf()))
    }

    /// `⇧⌘L`: plays bursts of noise, records them, and from how late they come back
    /// works out the round trip of this pair of devices. Recordings are placed with it
    /// from then on (B-7). Needs the input to hear the output: a cable, or a microphone
    /// near the speakers.
    fn measure_latency(&mut self) {
        if self.measuring.is_some() || self.recording.is_some() || self.playing {
            return self.message = "stop the transport before measuring latency".into();
        }
        if !self.audio {
            return self.message = "cannot measure latency: audio is off".into();
        }
        if self.render_borrows() {
            return self.message = LENT.into();
        }
        if let Err(e) = self.engine.open_input() {
            // Not to be waited for unless a track is armed.
            if !self.input_wanted {
                self.engine.close_input();
            }
            return self.message = format!("cannot measure latency: {e}");
        }
        let (Some(pair), Some((_, rate, _))) = (self.device_pair(), self.engine.input()) else {
            return self.message = "cannot measure latency: no audio output".into();
        };
        // The input of the selected track, or of the first armed one, or the first.
        let selected = self.session.view().selection.tracks.first().and_then(|id| self.session.project().track(*id));
        let input = selected.or_else(|| self.armed().first().copied()).and_then(|t| t.props.input).unwrap_or(DEFAULT_INPUT);
        let probe = moody_engine::probe(rate);
        let path = std::env::temp_dir().join(format!("moody-latency-{}.wav", std::process::id()));
        self.engine.set_project(&probe.project, &probe.media);
        // Recorded with no compensation, so that all of the lag is there to be found.
        self.engine.set_round_trip(Some(0.0));
        self.engine.seek(0.0);
        if let Err(e) = self.engine.record(vec![TakeSpec { path: path.clone(), first: input.first.saturating_sub(1), count: 1 }])
        {
            self.restore_after_measuring();
            return self.message = format!("cannot measure latency: {e}");
        }
        self.engine.play();
        self.message = format!("measuring latency on input {}…", input.first);
        let until = Instant::now() + Duration::from_secs_f64(probe.secs + 0.3);
        self.measuring = Some(Measuring { until, path, reference: probe.reference, rate, pair });
    }

    /// Gives the engine the real project and the stored round trip back.
    fn restore_after_measuring(&mut self) {
        self.engine.stop();
        self.engine.seek(self.cursor());
        self.synced = None;
        self.latency_pair = None;
        // The input was opened for the measurement alone unless a track is armed.
        if !self.input_wanted {
            self.engine.close_input();
        }
    }

    fn finish_measuring(&mut self) {
        let Some(measuring) = self.measuring.take() else { return };
        let done = self.engine.finish();
        self.restore_after_measuring();
        let heard = done.into_iter().next().unwrap_or_else(|| Err(moody_engine::Error("nothing was recorded".into())));
        let found = heard.and_then(|take| {
            let audio = Audio::load_wav(&take.path)?;
            let start = take.start.ok_or_else(|| moody_engine::Error("the transport did not run".into()))?;
            Ok(audio
                .channels
                .first()
                .and_then(|recorded| moody_engine::round_trip(&measuring.reference, recorded, measuring.rate, start)))
        });
        let _ = std::fs::remove_file(&measuring.path);
        self.message = match found {
            Ok(Some((secs, clear))) if clear >= 3.0 => {
                let saved = self.machine.set_round_trip(&measuring.pair, secs).err().map(|e| format!(" (not saved: {e})"));
                format!(
                    "round trip {:.2} ms ({:.1} samples at {} Hz); recordings are placed with it{}",
                    secs * 1e3,
                    secs * measuring.rate as f64,
                    measuring.rate,
                    saved.unwrap_or_default()
                )
            }
            Ok(_) => "latency not measured: the input did not hear the output. Connect an output to the input, or bring \
                      the microphone near the speakers, and check microphone access"
                .into(),
            Err(e) => format!("latency not measured: {e}"),
        };
    }

    /// The project's folder; an untitled project gets one in the Ideas folder.
    pub(crate) fn ensure_store(&mut self) -> Option<Store> {
        if self.store.is_none() {
            match Store::create(&new_idea_dir(&self.ideas_dir)) {
                Ok(store) => {
                    self.remember(&store);
                    self.title = Some(store.name());
                    self.lock = Lock::acquire(&store).ok();
                    self.store = Some(store);
                }
                Err(e) => self.message = format!("cannot save: {e}"),
            }
        }
        self.store.clone()
    }

    /// Puts the project's folder first among the recent ones (S-12).
    fn remember(&mut self, store: &Store) {
        if let Err(e) = self.machine.opened(store.dir()) {
            self.message = format!("recent projects: {e}");
        }
    }

    /// Lets go of the project's folder, its lock and its journal, to move it.
    pub(crate) fn release_folder(&mut self) {
        self.journal = None;
        self.lock = None;
    }

    /// The project's folder is `store` now: its lock and title, and a journal once saved.
    pub(crate) fn take_folder(&mut self, store: Store) {
        self.lock = Lock::acquire(&store).ok();
        self.title = Some(store.name());
        self.start_journal(&store);
        self.store = Some(store);
    }

    /// Puts `project` in place of the one there, with nothing of the old one left: no
    /// folder, no files loaded, no undo steps, nothing pressed or half-done. What is
    /// scrolled goes back to the start; the zoom and the lower zone stay.
    pub(crate) fn forget_project(&mut self, project: Project) {
        self.lock = None;
        self.other = None;
        self.journal = None;
        self.store = None;
        // Empty: the window is "Moody" again until the idea has a folder.
        self.title = Some(String::new());
        self.media = Media::new();
        self.peaks.clear();
        self.files.clear();
        self.freezes = Default::default();
        self.track_scale.clear();
        self.meters.clear();
        self.press = Press::None;
        self.rest = None;
        self.autos = Default::default();
        self.input_menu = None;
        self.rename = None;
        self.context = None;
        self.comments.forget();
        self.comment_list.forget();
        self.flatten = None;
        self.track_anchor = None;
        self.play_origin = None;
        // A new session knows nothing the window told the old one. The plug-ins' parameters
        // are of the old project's slots and are told again before `automation.add`.
        let installed = self.session.installed().to_vec();
        self.session = Session::new(project);
        self.forget_pitch();
        self.share_keys();
        self.session.set_device_maps(self.device_maps.list.clone());
        self.session.set_installed(installed);
        (self.scroll_t, self.scroll_y) = (0.0, 0.0);
        self.looping = false;
        self.view_seen = Some(self.view());
        self.view_kept = self.view_seen.clone();
        self.synced = None;
        self.dirty_since = None;
    }

    /// Opens the project at `path` in place of the current one.
    pub(crate) fn open(&mut self, path: &Path) {
        let (store, mut project) = match Store::open(path) {
            Ok(opened) => opened,
            Err(e) => return self.message = e.to_string(),
        };
        // The old project's lock goes first, so that opening it again finds it free.
        self.lock = None;
        self.other = None;
        match Lock::acquire(&store) {
            Ok(lock) => self.lock = Some(lock),
            Err(held) => self.other = Some(held),
        }
        // What a crash left in the journal goes back in before anything is built from it.
        // Not when someone else has the project open: the journal is theirs.
        let recovered = if self.other.is_some() {
            0
        } else {
            Journal::recover(&store, &mut project).unwrap_or_else(|e| {
                self.message = format!("journal: {e}");
                0
            })
        };
        let mut kept = self.other.is_none();
        if recovered > 0 {
            match store.save(&project) {
                Ok(()) => {
                    let s = if recovered == 1 { "" } else { "s" };
                    self.message = format!("Recovered {recovered} change{s} from before the crash");
                }
                Err(e) => {
                    kept = false;
                    self.message = format!("cannot save: {e}");
                }
            }
        }
        let (lock, other) = (self.lock.take(), self.other.take());
        let sources: Vec<_> = project.sources.iter().map(|s| (s.id, store.resolve(&s.path), s.hash.clone())).collect();
        self.forget_project(project);
        (self.lock, self.other) = (lock, other);
        for (id, path, hash) in sources {
            self.loader.load(id, path, hash);
        }
        self.title = Some(store.name());
        if self.other.is_none() {
            self.remember(&store);
        }
        // Without the save the old journal still holds what was recovered: keep it.
        if kept {
            self.start_journal(&store);
        }
        if let Some(view) = ViewState::read(&store.view_file()) {
            self.pps = view.pps;
            self.scroll_t = view.scroll_t;
            self.scroll_y = view.scroll_y as f32;
            self.track_h = view.track_h as f32;
            self.tempo_h = view.tempo_h as f32;
            (self.shown_lanes, self.lanes_before) = (view.lanes, None);
            self.out.restore(&view.windows);
            self.lower = Lower::named(&view.lower).filter(|lower| self.out.of(*lower).is_none());
            self.lower_h = view.lower_h as f32;
            self.session.view_mut().cursor = view.cursor;
            let project = self.session.project();
            self.track_scale =
                view.scales.iter().filter(|(id, _)| project.track(**id).is_some()).map(|(id, f)| (*id, *f as f32)).collect();
            let known = |ids: &std::collections::BTreeSet<TrackId>| {
                ids.iter().copied().filter(|id| project.track(*id).is_some()).collect()
            };
            let (hidden, folded, pitch) = (known(&view.hidden), known(&view.folded), known(&view.pitch));
            let arrangement = view.arrangement.filter(|id| project.props.arrangements.iter().any(|a| a.id == *id));
            let shown = self.session.view_mut();
            (shown.hidden, shown.folded, shown.set) = (hidden, folded, view.set);
            shown.arrangement = arrangement;
            (shown.range, shown.range_off) = (view.range, view.range_off);
            self.looping = view.looping && view.range.is_some();
            self.mixer.shows = if view.mixer_path { crate::mixer::Shows::Path } else { crate::mixer::Shows::Shown };
            self.inspector.shows = crate::inspector::Left::from_name(&view.left);
            self.editor.pitch = pitch;
            self.editor.wave = !view.no_wave;
            self.editor.grid = view.editor_grid;
            let list = &mut self.comment_list;
            list.filter = crate::commentlist::Filter::named(&view.comment_filter).unwrap_or_default();
            (list.hidden, list.read) = (view.comments_hidden, view.comments_read);
        }
        self.view_seen = Some(self.view());
        self.view_kept = self.view_seen.clone();
        match store.read_comments() {
            Ok(comments) => self.session.set_comments(comments),
            Err(e) => self.message = format!("comments: {e}"),
        }
        self.store = Some(store);
    }

    fn view(&self) -> ViewState {
        let project = self.session.project();
        ViewState {
            pps: self.pps,
            scroll_t: self.scroll_t,
            scroll_y: self.scroll_y as f64,
            track_h: self.track_h as f64,
            tempo_h: self.tempo_h as f64,
            lanes: self.shown_lanes,
            lower: self.lower.map_or("", Lower::name).to_string(),
            lower_h: self.lower_h as f64,
            windows: self.out.kept(),
            scales: self
                .track_scale
                .iter()
                .filter(|(id, _)| project.track(**id).is_some())
                .map(|(id, f)| (*id, *f as f64))
                .collect(),
            cursor: self.cursor(),
            hidden: self.session.view().hidden.iter().copied().filter(|id| project.track(*id).is_some()).collect(),
            folded: self.session.view().folded.iter().copied().filter(|id| project.track(*id).is_some()).collect(),
            set: self.session.view().set,
            arrangement: self.session.view().arrangement,
            range: self.session.view().range,
            range_off: self.session.view().range_off,
            looping: self.looping,
            mixer_path: self.mixer.shows == crate::mixer::Shows::Path,
            left: self.inspector.shows.map_or("", crate::inspector::Left::name).to_string(),
            pitch: self.editor.pitch.iter().copied().filter(|id| project.track(*id).is_some()).collect(),
            no_wave: !self.editor.wave,
            editor_grid: self.editor.grid,
            comment_filter: self.comment_list.filter.name().to_string(),
            comments_hidden: self.comment_list.hidden,
            comments_read: self.comment_list.read.clone(),
        }
    }

    /// Writes the view when it has changed and then been still for a second, or `force`d.
    pub(crate) fn keep_view(&mut self, now: f64, force: bool) {
        let Some(store) = &self.store else { return };
        if self.other.is_some() {
            return;
        }
        let view = self.view();
        if self.view_seen.as_ref() != Some(&view) {
            self.view_seen = Some(view.clone());
            self.view_changed = now;
        }
        if self.view_kept.as_ref() != Some(&view) && (force || now - self.view_changed >= 1.0) {
            view.write(&store.view_file());
            self.view_kept = Some(view);
        }
    }

    /// A journal for the document as it is on disk now. If that fails the app goes on
    /// without one; the next save tries again.
    fn start_journal(&mut self, store: &Store) {
        match Journal::start(store) {
            Ok(journal) => self.journal = Some(journal),
            Err(e) => {
                self.journal = None;
                self.message = format!("no crash journal: {e}");
            }
        }
    }

    /// Hands what the session changed to the journal, or drops it where there is none.
    pub(crate) fn journal_changes(&mut self) {
        let changes = self.session.take_changes();
        if let Some(Err(e)) = self.journal.as_mut().map(|j| j.append(&changes)) {
            self.journal = None;
            self.message = format!("no crash journal: {e}");
        }
    }

    /// Writes the project as it is now to a folder of its own beside the original and opens
    /// that, editable, with a lock of its own: what to do with a project another Moody has
    /// open. The original is not touched, and recordings are linked, never copied.
    fn open_copy(&mut self) {
        let Some(store) = self.store.clone().filter(|_| self.other.is_some()) else {
            return self.message = "nothing to copy: the project is not read-only".into();
        };
        self.session.commit_preview();
        match store.copy_to_sibling(self.session.project()) {
            Ok((copy, copied)) => {
                self.open(copy.dir());
                // After `open`, which may have a message of its own.
                let s = |n: usize| if n == 1 { "" } else { "s" };
                let audio = match (copied.linked, copied.referred) {
                    (linked, 0) => format!("{linked} recording{} linked, none copied", s(linked)),
                    (linked, referred) => {
                        format!(
                            "{linked} linked, {referred} recording{} not linkable and read from the original folder",
                            s(referred)
                        )
                    }
                };
                self.message = format!("Opened a copy, {} ({audio})", copy.name());
            }
            Err(e) => self.message = format!("cannot copy: {e}"),
        }
    }

    /// Writes the document to the project folder. An untitled project gets its folder,
    /// in the Ideas folder, the first time there is something to save. What `project.save`
    /// does besides is in `projects.rs`.
    pub fn write(&mut self) {
        self.session.commit_preview();
        self.store_plugin_states();
        // Journalled before the save, or the entry would be replayed onto a document
        // that has it already.
        self.journal_changes();
        if self.other.is_some() {
            return;
        }
        let Some(store) = self.ensure_store() else { return };
        match store.save(self.session.project()) {
            Ok(()) => {
                self.session.mark_saved();
                self.start_journal(&store);
            }
            Err(e) => self.message = format!("cannot save: {e}"),
        }
        self.dirty_since = None;
    }

    /// Saves a second after the last change, so nothing has to be saved by hand.
    fn autosave(&mut self, now: f64) {
        if self.other.is_some() {
            return;
        }
        if !self.session.dirty() {
            self.dirty_since = None;
        } else if !self.session.previewing() {
            let since = *self.dirty_since.get_or_insert(now);
            if now - since >= self.settings.num("autosave_delay") {
                self.write();
            }
        }
    }

    /// Adds a WAV file as an item at `at` seconds, on `track` or on a new track: what a
    /// drop and "Import…" do (a MIDI file goes to `import_midi`, on the project's tempo).
    /// The file stays where it is; its audio is decoded in the background.
    pub(crate) fn import(&mut self, path: &Path, at: f64, track: Option<TrackId>) {
        self.import_with(path, at, track, crate::midifile::Tempo::Project);
    }

    /// As `import`; a MIDI file as `how` says, which says where the time it inserted ends.
    pub(crate) fn import_with(
        &mut self,
        path: &Path,
        at: f64,
        track: Option<TrackId>,
        how: crate::midifile::Tempo,
    ) -> Option<f64> {
        if crate::midifile::is_midi_file(path) {
            return self.import_midi(path, at, track, how);
        }
        self.import_audio(path, at, track);
        None
    }

    fn import_audio(&mut self, path: &Path, at: f64, track: Option<TrackId>) {
        let file = moody_core::canonical(path).unwrap_or_else(|_| path.to_path_buf());
        let probed = Audio::probe_wav(&file).map_err(|e| e.to_string());
        let hashed = content_hash(&file).map_err(|e| format!("{}: {e}", file.display()));
        let ((rate, channels, frames), hash) = match (probed, hashed) {
            (Ok(probed), Ok(hash)) => (probed, hash),
            (Err(e), _) | (_, Err(e)) => return self.message = e,
        };
        let source_path = match &self.store {
            Some(store) => store.source_path(&file),
            None => file.to_string_lossy().to_string(),
        };
        let source = Source { id: SourceId::new(), path: source_path, hash: hash.clone(), rate, channels, frames };
        let landing = self.audio_landing(path, source.secs(), at, track);
        let item = Item::new(source.id, landing.start, landing.len, 0.0);
        self.loader.load(source.id, file, hash);
        // Not an action of the session: the file is probed and loaded here, in the window.
        let result = self.session.edit("Import audio", |t| {
            t.apply(Op::AddSource(source))?;
            let lane = match landing.onto {
                // On a track that is there it lands as a recording does (R-5).
                Onto::Track(id) => return moody_core::land(t, id, item),
                Onto::New { name, .. } => {
                    let index = t.project().tracks.len();
                    let mut track = Track::new(name);
                    let [r, g, b] = self.theme.palette(index);
                    track.props.colour = Some(Colour(r, g, b));
                    let lane = track.lanes[0].id;
                    t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index }, track })?;
                    lane
                }
            };
            t.apply(Op::InsertItem { lane, item })
        });
        if let Err(e) = result {
            self.message = e.to_string();
        }
    }

    /// Reads the keymap file, again or for the first time.
    pub(crate) fn load_keymap(&mut self) {
        self.keymap_seen = std::fs::metadata(&self.keymap_path).and_then(|file| file.modified()).ok();
        self.keymap = Keymap::load(&self.keymap_path, &|id, args| self.check(id, args));
        self.share_keys();
    }

    /// Tells the session the key each action has, as the window shows it, for the messages
    /// it writes that name one.
    fn share_keys(&mut self) {
        let keys = self.session.actions().iter().filter_map(|def| Some((def.id.to_string(), self.key_label(def.id)?))).collect();
        self.session.set_keys(keys);
    }

    /// The keymap file is applied as soon as it is saved.
    fn watch_keymap(&mut self, now: f64) {
        if (now - self.keymap_checked).abs() >= 0.5 {
            self.keymap_checked = now;
            if std::fs::metadata(&self.keymap_path).and_then(|file| file.modified()).ok() != self.keymap_seen {
                self.load_keymap();
            }
        }
    }

    /// Reads the settings file, again or for the first time, and applies it.
    pub(crate) fn load_settings(&mut self) {
        self.settings_seen = mtime(&self.settings_path);
        self.settings = Settings::load(&self.settings_path);
        let height = self.settings.num("track_height");
        if height != self.track_height_set {
            // Only a change of the setting moves the height; a project's own is kept.
            self.track_h = height as f32;
            self.track_height_set = height;
        }
        self.load_theme();
    }

    /// Reads the theme the settings name, again or for the first time.
    fn load_theme(&mut self) {
        let name = self.settings.text("theme").to_string();
        self.theme_seen = mtime(&theme::file(&self.themes_dir, &name));
        (self.theme, self.theme_problems) = theme::load(&name, &self.themes_dir);
        self.visuals_stale = true;
    }

    /// The settings file and the active theme's file are applied as soon as they are saved.
    fn watch_config(&mut self, now: f64) {
        if (now - self.watch_checked).abs() < 0.5 {
            return;
        }
        self.watch_checked = now;
        if mtime(&self.settings_path) != self.settings_seen {
            self.load_settings();
        } else if mtime(&theme::file(&self.themes_dir, self.settings.text("theme"))) != self.theme_seen {
            self.load_theme();
        }
    }

    /// What in the settings file and the theme could not be used, as shown to the user.
    pub(crate) fn config_problems(&self) -> Vec<String> {
        let settings = self.settings.problems.iter().map(|p| format!("settings.toml: {p}"));
        let themes = self.theme_problems.iter().map(|p| format!("theme {}: {p}", self.settings.text("theme")));
        let macros = self.macros.problems.iter().map(|p| format!("macros.toml: {p}"));
        let drums = self.drum_map_problems().iter().cloned();
        let maps = self.device_maps.problems.iter().cloned();
        let presets = self.track_presets.problems.iter().cloned();
        let keymap = self.keymap.problems.iter().map(|p| format!("keymap.toml: {p}"));
        let assistant = self.assistant.problems.iter().cloned();
        keymap.chain(assistant).chain(macros).chain(drums).chain(maps).chain(presets).chain(settings).chain(themes).collect()
    }

    /// Writes a setting to the settings file and applies it, and says so in the status line.
    pub(crate) fn change_setting(&mut self, key: &str, typed: &Value) {
        let (Ok(said) | Err(said)) = self.set_setting(key, typed);
        self.message = said;
    }

    /// Writes a setting to the settings file and applies it: what it then is, or why not.
    pub(crate) fn set_setting(&mut self, key: &str, typed: &Value) -> Result<String, String> {
        let def = settings::def(key).ok_or_else(|| format!("there is no setting \"{key}\""))?;
        let value = match typed {
            Value::Null => Ok(settings::Value::of(def.default)),
            Value::Number(n) => def.parse(&n.to_string()),
            other => def.parse(other.as_str().unwrap_or_default()),
        };
        match value.and_then(|value| settings::write(&self.settings_path, def, &value)) {
            Ok(()) => {
                self.load_settings();
                Ok(format!("{}: {}", def.title(), self.settings.get(key).map_or_else(String::new, |v| v.show())))
            }
            Err(why) => Err(format!("{}: {why}", def.key)),
        }
    }

    /// Opens `path` in the text editor, with `header` written to it first if it is new.
    pub(crate) fn open_text_file(&mut self, path: PathBuf, header: &str, what: &str) {
        let made = match path.exists() {
            true => Ok(()),
            false => {
                std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).and_then(|()| std::fs::write(&path, header))
            }
        };
        let (program, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
            ("open", &["-t"])
        } else if cfg!(target_os = "windows") {
            ("notepad", &[])
        } else {
            ("xdg-open", &[])
        };
        let opened = made.and_then(|()| std::process::Command::new(program).args(args).arg(&path).spawn());
        self.message = match opened {
            Ok(_) => format!("{what}: {}", path.display()),
            Err(e) => format!("{}: {e}", path.display()),
        };
    }

    fn open_keymap_file(&mut self) {
        self.open_text_file(self.keymap_path.clone(), HEADER, "key bindings");
    }

    /// Runs a command of the window or an action of the session: what a key or the
    /// palette asks for.
    pub(crate) fn run_command(&mut self, id: &str, mut args: Value) {
        match id {
            "transport.toggle_play" => self.toggle_play(),
            "transport.toggle_record" => self.toggle_record(),
            "transport.capture" => self.capture(),
            "transport.stop_and_return" => self.stop_and_return(),
            "transport.toggle_loop" => self.toggle_loop(),
            crate::topbar::PRE_ROLL => self.toggle_pre_roll(),
            "project.save" => self.save_command(&args),
            "project.new" => self.new_project(),
            "project.open" => self.open_command(&args),
            "project.open_recent" => self.open_recent_command(&args),
            "project.open_copy" => self.open_copy(),
            "project.import" => self.import_command(&args),
            "audio.measure_latency" => self.measure_latency(),
            "sim.unplug" => self.engine.sim_unplug(),
            "sim.unplug_input" => self.engine.sim_unplug_input(),
            "sim.plug" => self.engine.sim_plug(),
            "plugins.rescan" => self.plugins.rescan(),
            crate::commands::OPEN_EDITOR => match args["fx"].as_str().and_then(|fx| fx.parse().ok()) {
                Some(fx) => self.open_editor_of(fx),
                None => self.message = format!("not an fx id: {}", args["fx"]),
            },
            "track.open_instrument" => self.open_instrument(&args),
            "track.save_preset" | "track.remove_preset" => self.track_preset_command(id, &args),
            "fx.close_editors" => {
                self.plugins.close_editors();
                self.close_fx_windows();
            }
            crate::mixer::OPEN_WINDOW => match args["fx"].as_str().and_then(|fx| fx.parse().ok()) {
                Some(fx) => self.open_fx_window(fx),
                None => self.message = format!("not an fx id: {}", args["fx"]),
            },
            crate::mixer::TOGGLE_WINDOWS => self.toggle_fx_windows(),
            "palette.open" => self.open_palette(),
            "settings.open" => self.open_settings(),
            "about.open" => self.open_about(),
            "keymap.open_file" => self.open_keymap_file(),
            "macros.open_file" => self.open_macros_file(),
            "drum_maps.open_file" => self.open_drum_map_file(),
            id if id.starts_with(moody_core::MACRO_PREFIX) => self.run_macro(id),
            "settings.open_file" => self.open_text_file(self.settings_path.clone(), settings::HEADER, "settings"),
            "theme.toggle" => {
                let to = if self.theme.is_light() { "dark" } else { "light" };
                self.change_setting("theme", &Value::from(to));
            }
            _ if settings::by_id(id).is_some() => {
                let key = id.trim_start_matches("setting.");
                self.change_setting(key, &args["value"]);
            }
            "view.toggle_mixer" => self.toggle_lower(Lower::Mixer),
            crate::inspector::COMMAND => self.toggle_left(crate::inspector::Left::Inspector),
            crate::tracklist::COMMAND => self.toggle_left(crate::inspector::Left::Tracks),
            crate::lanes::TOGGLE_LANE => self.toggle_lane_named(args["lane"].as_str().unwrap_or_default()),
            crate::lanes::TOGGLE_ALL => self.toggle_global_lanes(),
            crate::properties::PROPERTIES => self.properties_command(args["open"].as_bool().unwrap_or(false)),
            crate::commands::SHOW_PATH => self.mixer_shows("path"),
            crate::commands::MIXER_SHOWS => self.mixer_shows(args["what"].as_str().unwrap_or_default()),
            "view.toggle_editor" => self.toggle_editor(),
            crate::panelwindow::UNDOCK | crate::panelwindow::DOCK => self.panel_command(id, &args),
            "view.toggle_full_screen" => self.full_screen_asked = true,
            id if id.starts_with("editor.") => self.editor_command(id, &args),
            id if id.starts_with("render.") => self.render_command(id, &args),
            "monitor.add_fx" | "monitor.remove_fx" | "monitor.toggle_fx_bypass" => self.monitor_fx_command(id, &args),
            id if id.starts_with("audio.") || id.starts_with("monitor.") => self.audio_command(id, &args),
            id if id.starts_with("assistant.") => self.assistant_command(id, &args),
            id if id.starts_with("media.") => self.media_command(id, &args),
            "track.freeze" | "track.toggle_freeze" | "freeze.cancel" => self.freeze_command(id, &args),
            "item.render_in_place" | "inplace.cancel" => self.in_place_command(id, &[]),
            "item.flatten" => self.start_flatten(),
            "tempo.tap" => self.tap_tempo(self.window_time),
            // With no words it opens the field where the pin will be; with them it is the
            // core's, as from a script.
            "comment.add" if args.get("text").and_then(Value::as_str).is_none_or(|t| t.trim().is_empty()) => {
                self.new_comment(&args)
            }
            // With no words it puts the message in the field to be changed there.
            "comment.edit" if args.get("text").and_then(Value::as_str).is_none_or(|t| t.trim().is_empty()) => {
                self.edit_in_field(&args)
            }
            crate::commentlist::WINDOW => self.toggle_comment_window(),
            crate::commentlist::TOGGLE => self.toggle_comments_shown(),
            "click.panel" => self.toggle_click_panel(),
            "arrangement.panel" => self.toggle_lower(crate::panel::Lower::Arrangement),
            "view.zoom_in" => self.zoom_step(1.25, false),
            "view.zoom_out" => self.zoom_step(0.8, false),
            "view.zoom_tracks_in" => self.zoom_step(1.25, true),
            "view.zoom_tracks_out" => self.zoom_step(0.8, true),
            // Only does something while its key is held; see `keys`.
            GLIDE => {}
            _ => match tool_index(id) {
                Some(tool) => self.tool = tool,
                None => {
                    // A little grace while playing, so that repeated steps back
                    // walk back instead of landing on the same bar line each time.
                    if id == "cursor.move_by_bars" && self.playing && args.get("grace").is_none() {
                        args["grace"] = json!(self.settings.num("glide_grace"));
                    }
                    self.act(id, args);
                }
            },
        }
    }

    /// Ends the editing of a track name, keeping the new name when there is one.
    pub(crate) fn finish_rename(&mut self, keep: bool) {
        let Some(rename) = self.rename.take() else { return };
        let name = rename.text.text().trim();
        if let Some(lane) = rename.lane {
            let current = self.session.project().lane(lane).map(|(_, l)| l.name.clone());
            if keep && !name.is_empty() && current.is_some_and(|current| current != name) {
                self.act("lane.rename", json!({ "lane": lane.to_string(), "name": name }));
            }
            return;
        }
        let current = self.session.project().track(rename.track).map(|t| t.props.name.clone());
        if keep && !name.is_empty() && current.is_some_and(|current| current != name) {
            self.session.view_mut().selection.tracks = [rename.track].into();
            self.act("track.rename", json!({ "name": name }));
        }
    }

    /// While a name is being edited, all typing goes to it and no key binding runs.
    fn rename_input(&mut self, events: &[egui::Event]) {
        for event in events {
            let Some(rename) = &mut self.rename else { return };
            match event {
                egui::Event::Text(text) | egui::Event::Paste(text) => {
                    rename.text.insert(text);
                }
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => match physical_key.unwrap_or(*key) {
                    Key::Enter => self.finish_rename(true),
                    Key::Escape => self.finish_rename(false),
                    key => {
                        rename.text.key(key, *modifiers);
                    }
                },
                _ => {}
            }
        }
    }

    fn escape(&mut self) {
        // While the button is down it is a gesture of the place the press is on.
        if self.hand.holding() {
            self.does(crate::gestures::Kind::Escape);
        }
        if self.close_fx_list() || self.input_menu.take().is_some() || self.cancel_section_drag() {
        } else if self.session.previewing() {
            // The range a drag of automation moved goes back with it.
            if let Press::AutoRange { from, .. } = self.press {
                self.session.view_mut().range = Some(from);
            }
            self.session.cancel_preview();
            self.press = Press::None;
            self.mixer_let_go();
            self.mixer.press = crate::mixer::MixPress::None;
            self.editor_escape();
        } else if self.zone_grip_escape() || self.arrangement_escape() || self.mixer_escape() || self.editor_escape() {
        } else if matches!(self.press, Press::Header { .. } | Press::Pan { .. }) {
            self.press = Press::None;
        } else if let Press::Grip { before, .. } = &self.press {
            // The heights the drag started from.
            self.track_scale = before.clone();
            self.press = Press::None;
        } else if let Press::TempoGrip { base, .. } = self.press {
            self.tempo_h = base;
            self.press = Press::None;
        } else if let Press::Range { before, .. } = self.press {
            self.session.view_mut().range = before;
            self.press = Press::None;
        } else {
            let selection = &self.session.view().selection;
            let selected = !selection.items.is_empty() || !selection.tracks.is_empty();
            self.act(if selected || self.session.view().range.is_none() { "select.none" } else { "range.clear" }, Value::Null);
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let typed = |event: &&egui::Event| {
            use egui::Event::*;
            matches!(event, Key { .. } | Text(_) | Paste(_) | Copy | Cut | PasteImage(_))
        };
        let (mut events, mut modifiers, mut focused, dt) = ctx
            .input(|i| (i.events.iter().filter(typed).cloned().collect::<Vec<_>>(), i.modifiers, i.focused, i.stable_dt as f64));
        // What was typed in a panel's window is typed here: keys work from every window.
        if let Some(away) = self.out.keys.take() {
            events.extend(away.events);
            if !focused {
                (modifiers, focused) = (away.modifiers, true);
            }
        }
        if self.lane.editing() {
            self.held.clear();
            self.tool_down = None;
            self.lane_edit_input(&events);
        } else if self.top.edit.is_some() {
            self.held.clear();
            self.tool_down = None;
            self.position_input(&events);
        } else if self.mixer.edit.is_some() {
            self.held.clear();
            self.tool_down = None;
            self.level_input(&events);
        } else if self.mixer.filtering {
            self.held.clear();
            self.tool_down = None;
            self.filter_input(&events);
        } else if self.render.editing.is_some() {
            self.held.clear();
            self.tool_down = None;
            self.render_input(&events);
        } else if self.rename.is_some() {
            self.held.clear();
            self.tool_down = None;
            self.rename_input(&events);
        } else if self.palette.is_some() {
            self.held.clear();
            self.tool_down = None;
            self.palette_input(&events);
        } else if self.settings_window.is_some() {
            self.held.clear();
            self.tool_down = None;
            self.settings_input(&events);
        } else if self.about.is_some() {
            self.held.clear();
            self.tool_down = None;
            self.about_input(&events);
        } else if self.context.is_some() {
            self.held.clear();
            self.tool_down = None;
            self.context_input(&events);
        } else if self.conversation_typing() {
            self.held.clear();
            self.tool_down = None;
            self.conversation_input(&events);
        } else if self.track_list.filtering {
            self.held.clear();
            self.tool_down = None;
            self.track_list_filter_input(&events);
        } else {
            let mut run = Vec::new();
            // The window turns ⌘X, ⌘C and ⌘V into clipboard events (egui-winit), sending ⌘V
            // only when the system clipboard holds something: here they are the keys again.
            let key = |key| egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers };
            let events: Vec<egui::Event> = events
                .into_iter()
                .map(|event| match event {
                    egui::Event::Copy => key(Key::C),
                    egui::Event::Cut => key(Key::X),
                    egui::Event::Paste(_) | egui::Event::PasteImage(_) => key(Key::V),
                    event => event,
                })
                .collect();
            // Keys go to the editor while the last press was in it (`Context::MidiEditor`).
            let context = if self.editor_focused() { Context::MidiEditor } else { Context::Timeline };
            for event in &events {
                let egui::Event::Key { key, physical_key, pressed, repeat, modifiers } = event else { continue };
                // Keys are told apart by where they are, not by what they type: with ⇧ the
                // same key reports as `{` on press and `[` on release (or the reverse),
                // which would leave a phantom key down.
                let key = base(physical_key.unwrap_or(*key));
                if !pressed {
                    self.held.retain(|held| *held != key);
                    if let Some((held, since)) = self.tool_down
                        && held == key
                    {
                        // Tap = switch tool. Hold = borrow the tool, then return.
                        if since.elapsed().as_millis() > 300 {
                            self.tool = self.prev_tool;
                        }
                        self.tool_down = None;
                    }
                    continue;
                }
                if key == Key::Escape {
                    if !repeat {
                        self.escape();
                    }
                    continue;
                }
                // A section or tempo point that was clicked takes Backspace and Delete (⇧ deletes time).
                if matches!(key, Key::Backspace | Key::Delete)
                    && !repeat
                    && !modifiers.shift
                    && (self.delete_picked() || self.delete_auto_points())
                {
                    continue;
                }
                let chord = Chord::of(*modifiers, key);
                let Some(mut bind) = self.keymap.lookup(chord, context) else { continue };
                // A key that is the notes' in the Editor stays the timeline's while there
                // is no note for it to work on.
                if context == Context::MidiEditor && !self.editor_takes(&bind.action) {
                    let Some(timeline) = self.keymap.lookup(chord, Context::Timeline) else { continue };
                    bind = timeline;
                }
                if bind.action == GLIDE {
                    if !self.held.contains(&key) {
                        self.held.push(key);
                    }
                } else if let Some(tool) = tool_index(&bind.action) {
                    if !repeat && self.tool_down.is_none() {
                        self.prev_tool = self.tool;
                        self.tool = tool;
                        self.tool_down = Some((key, Instant::now()));
                    }
                } else if !repeat || repeats(&bind.action) {
                    run.push((bind.action.clone(), bind.args.clone()));
                }
            }
            for (id, args) in run {
                let key = if context == Context::MidiEditor { self.editor_key(id, args) } else { Some((id, args)) };
                let Some((id, args)) = key else { continue };
                let pitched = args.get("pitch").and_then(Value::as_f64).is_some_and(|by| by != 0.0);
                match self.range_key_refused(&id) {
                    Some(why) => self.message = why,
                    None => self.run_command(&id, args),
                }
                // The copies may be past what the Editor shows, in an item just lengthened.
                if context == Context::MidiEditor && matches!(id.as_str(), "note.duplicate" | "note.paste") {
                    self.editor_reveal_selected();
                }
                // A key that moved notes to another pitch: the first of them is heard there.
                if context == Context::MidiEditor && id == "note.move" && pitched {
                    let first = self.session.view().selection.notes.iter().next().copied();
                    if let Some((item, n)) = first {
                        self.hear_note_of(item, n);
                    }
                }
            }
        }

        // A glide lasts for as long as its key is held with the modifiers of its binding:
        // letting go of ⌘, or losing focus, ends it, and ⇧ changes gear on the way.
        if !focused {
            self.held.clear();
        }
        let keymap = &self.keymap;
        let mut speed = 0.0;
        self.held.retain(|key| match keymap.lookup(Chord::of(modifiers, *key), Context::Timeline) {
            Some(bind) if bind.action == GLIDE => {
                speed += bind.args.get("speed").and_then(Value::as_f64).unwrap_or(0.0);
                true
            }
            _ => false,
        });
        // A fraction of the screen per second, whatever the zoom.
        self.shuttle = speed;
        let glide = speed * self.view_dur * dt;
        // A glide moves the playhead on screen only. Playback carries on from where it
        // was and jumps once, when the keys are let go.
        if glide != 0.0 {
            self.gliding = true;
            self.act("cursor.move_by", json!({ "seconds": glide }));
        } else if self.gliding && self.shuttle == 0.0 {
            self.gliding = false;
            if self.playing {
                self.seek(self.cursor());
            }
        }
    }

    /// One step of zoom from the keyboard, in time or in track height.
    fn zoom_step(&mut self, step: f64, tracks: bool) {
        if tracks {
            // Keep the selected track in place; bring it to the centre first if it is
            // off screen. With no selection, zoom around the centre.
            let mid = self.view_h * 0.5;
            let anchor = match self.selection_y() {
                Some(y) if y >= 0.0 && y <= self.view_h => y,
                Some(y) => {
                    self.scroll_y = (self.scroll_y + y - mid).max(0.0);
                    mid
                }
                None => mid,
            };
            self.zoom_tracks(step as f32, anchor);
        } else {
            // Anchor at the playhead when it is on screen, else at the centre.
            let view_w = self.view_dur * self.pps;
            let x = (self.cursor() - self.scroll_t) * self.pps;
            let anchor = if x >= 0.0 && x <= view_w { x } else { view_w * 0.5 };
            self.zoom_time(step, anchor as f32);
        }
    }

    /// Start-up work that should not delay the first frame.
    fn first_frames(&mut self) {
        if self.frames == 0 {
            self.mark("first frame");
        }
        // A plug-in's own start can hold this thread for seconds. Begun with the project it
        // did so before the system had put the first frames on screen: the window stood blank.
        if self.loads_held
            && self.startup_ms.is_some_and(|shown| self.started.elapsed().as_secs_f32() * 1000.0 - shown >= SHOWN_FIRST_MS)
        {
            self.loads_held = false;
            self.plugins.pause_loads(false);
        }
        // The frame after the one that did the work: that one has been shown by now.
        if self.frames == 2 {
            self.mark("shown");
            self.startup_ms = self.marks.last().map(|m| m.1);
            if std::env::var_os("MOODY_STARTUP").is_some() {
                let steps: Vec<String> = self.marks.iter().map(|(step, ms)| format!("{step} {ms:.0}")).collect();
                eprintln!("start-up, ms: {}", steps.join(" · "));
            }
        }
        if self.frames == 1 {
            let paths = std::mem::take(&mut self.pending);
            match paths.iter().find(|p| Store::is_project(p)) {
                Some(project) => self.open(project),
                None if paths.is_empty() => self.start_without_project(),
                None => {}
            }
            for path in paths.iter().filter(|p| !Store::is_project(p)) {
                self.import(path, 0.0, None);
            }
            self.mark("project");
            if self.audio {
                match self.engine.open() {
                    Ok(event) => self.note(&event),
                    Err(e) => self.message = format!("no audio output: {e}"),
                }
            }
            self.mark("audio");
        }
        self.frames += 1;
    }

    pub(crate) fn note(&mut self, event: &Event) {
        self.message = match event {
            // Said only when it is not one of the tries every second.
            Event::Opening if self.told_gone => return,
            Event::Opening => "opening the audio output…".into(),
            Event::InputFailed(why) => format!("no audio input: {why}"),
            Event::Opened { device, rate, channels } => {
                self.told_gone = false;
                format!("output: {device}, {rate} Hz, {channels} ch")
            }
            Event::Changed => {
                self.told_gone = true;
                match self.pause_lost() {
                    Some(what) => format!("the audio output went away; {what}"),
                    None => "the output device went away or changed; reopening".into(),
                }
            }
            Event::Failed(why) => {
                // Tried again every second: the status line says it stands, so say it once.
                if std::mem::replace(&mut self.told_gone, true) {
                    return;
                }
                format!("no audio output: {why}")
            }
            // The engine opens the input again by itself once it is back.
            Event::InputLost => match self.recording.is_some().then(|| self.pause_lost()).flatten() {
                Some(what) => format!("the audio input went away; {what}"),
                None => "the audio input went away".into(),
            },
            Event::InputOpened { device, rate, channels } => format!("input: {device}, {rate} Hz, {channels} ch"),
            Event::Broken => "the audio stopped after an internal error; save and restart Moody".into(),
        };
    }

    /// The audio stopped by itself (E-7): the playhead stays where the audio stopped, a
    /// recording ends keeping what came in, and the transport is paused; it does not start
    /// again by itself when a device is back. Says what it did, if anything.
    fn pause_lost(&mut self) -> Option<String> {
        if !self.playing && self.recording.is_none() {
            return None;
        }
        if self.playing {
            let pos = self.engine.pos();
            self.session.view_mut().cursor = pos;
            self.heard = (pos, Instant::now());
            self.hold_until = None;
        }
        let what = if self.recording.is_some() {
            self.finish_recording();
            "the recording so far was kept".to_string()
        } else {
            format!("paused at {}", self.position_text(self.cursor()).replace("   ", " · "))
        };
        self.engine.stop();
        self.playing = false;
        Some(what)
    }

    /// Whether the output is gone and Moody is waiting for a device.
    fn output_missing(&self) -> bool {
        self.audio && self.engine.output_missing()
    }

    /// Keeps the engine and the playhead in step with the session.
    fn sync(&mut self, ctx: &egui::Context) {
        let events = self.engine.tick();
        // A lost output takes the input with it; the output says what happened.
        let output_gone = events.contains(&Event::Changed);
        for event in events.iter().filter(|e| !(output_gone && **e == Event::InputLost)) {
            self.note(event);
        }
        self.tick_plugins(ctx);
        for loaded in self.loader.take() {
            let Err(loaded) = self.take_frozen(loaded) else { continue };
            let Err(loaded) = self.take_rendered(loaded) else { continue };
            if let Err(loaded) = self.take_flattened(loaded) {
                self.take_loaded(loaded);
            }
        }
        for (id, analysis) in self.analyser.take() {
            self.session.set_analysis(id, analysis);
        }
        self.tick_pitch();
        if self.analyser.waiting > 0 {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        self.tick_media(ctx);
        self.tick_imports(ctx);
        self.tick_projects(ctx);
        if self.loader.waiting > 0 {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        if let Some(title) = self.title.take() {
            let title = if title.is_empty() { "Moody".to_string() } else { format!("{title} — Moody") };
            self.window_title = title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        if std::mem::take(&mut self.full_screen_asked) {
            // The window's own word on where it is: the green button changes it too.
            let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
        }
        let now = ctx.input(|i| i.time);
        self.autosave(now);
        self.keep_view(now, false);
        self.watch_keymap(now);
        self.watch_macros(now);
        self.watch_device_maps(now);
        self.watch_track_presets(now);
        self.watch_config(now);
        self.watch_comments(ctx, now);
        self.tick_outside(ctx);
        let drum_maps = self.drum_maps_dir();
        self.editor.maps.watch(&drum_maps, now);
        if self.measuring.as_ref().is_some_and(|m| Instant::now() >= m.until) {
            self.finish_measuring();
        }
        if self.measuring.is_some() {
            // The engine has the probe; the project comes back when it is done.
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        // Recordings are placed with the measured round trip of the devices in use.
        let pair = self.device_pair();
        if pair != self.latency_pair && self.recording.is_none() {
            self.engine.set_round_trip(pair.as_ref().and_then(|p| self.machine.round_trip(p)));
            self.latency_pair = pair;
        }
        self.engine.set_record_mute(record_mutes(self.recording.as_ref()));
        let monitors = monitors(self.settings.text("monitoring"), &self.armed(), self.recording.as_ref());
        self.engine.set_monitors(monitors);
        let capture =
            self.armed().into_iter().map(|t| CaptureSpec { track: t.id, input: t.props.input.unwrap_or(DEFAULT_INPUT) });
        self.engine.set_capture(self.settings.num("capture_minutes") * 60.0, capture.collect());
        self.sync_midi();
        // What is played while stopped is captured at the playhead, which the stopped
        // transport does not follow.
        self.engine.set_playhead(self.cursor());
        // The loop is the range; a recording keeps the one it began with, or none.
        let range = self.session.view().range;
        self.looping &= range.is_some();
        let wanted = match &self.recording {
            Some(recording) => recording.looped,
            None => range.filter(|_| self.looping),
        };
        if wanted != self.loop_sent {
            self.engine.set_loop(wanted);
            self.loop_sent = wanted;
        }
        self.sync_route();
        let audition = self.session.view().audition;
        if audition != self.takes.audition_sent {
            self.engine.set_audition(audition);
            self.takes.audition_sent = audition;
        }
        if self.synced != Some(self.session.revision()) {
            match self.heard_project() {
                Some(heard) => self.engine.set_project(&heard, &self.media),
                None => self.engine.set_project(self.session.project(), &self.media),
            }
            self.synced = Some(self.session.revision());
            // The input is open while a track is armed, so that `R` records at once.
            let armed = !self.armed().is_empty();
            if self.audio && armed != self.input_wanted && self.recording.is_none() {
                self.input_wanted = armed;
                if !armed {
                    self.engine.close_input();
                } else if let Err(e) = self.engine.open_input() {
                    self.message = format!("no audio input: {e}");
                }
            }
        }
        if self.engine.input().is_some() {
            // The level falls back slowly enough to read.
            self.input_peak = self.engine.take_input_peak().max(self.input_peak * 0.9);
            self.repaint_moving_after(ctx, Duration::from_millis(50));
        }
        let window_now = ctx.input(|i| i.time);
        self.update_meters(ctx, window_now);
        self.tick_automation();
        if self.recording.is_some() {
            self.read_live();
            self.read_live_midi();
        }
        let (peaks, waiting) = (&self.peaks, self.loader.waiting);
        self.live.retain(|w| w.ended.is_none_or(|(source, ..)| waiting > 0 && !peaks.contains_key(&source)));
        if self.playing && !self.gliding {
            let now = Instant::now();
            if self.hold_until.is_some_and(|until| now >= until) {
                self.hold_until = None;
            }
            let pos = self.engine.pos();
            if self.hold_until.is_none() && pos != self.heard.0 {
                self.heard = (pos, now);
            }
            let shown = self.heard.0 + now.duration_since(self.heard.1).as_secs_f64().min(0.05);
            self.session.view_mut().cursor = shown;
            self.follow_route();
            self.repaint_moving(ctx);
        } else if self.playing {
            self.repaint_moving(ctx);
        } else {
            // Device changes are noticed in `tick`, so keep ticking while idle.
            self.repaint_idle(ctx);
        }
        self.follow_recording(ctx);
        self.arm_the_selected();
    }

    /// Disarms `track` when it is armed only by being selected.
    pub(crate) fn disarm_selected(&mut self, track: TrackId) {
        if self.arm_selected.remove(&track) {
            self.session.set_armed(&[(track, false)]);
        }
    }

    /// The selected tracks are armed (setting `arm_selected`), with the tracks of a folder
    /// edited as one, and the ones this armed are disarmed once they are selected no
    /// longer. A track armed or disarmed by hand stays as it was put. Not while a take is
    /// being made, nor on a frozen track, which arming would have to thaw.
    fn arm_the_selected(&mut self) {
        if self.settings.text("arm_selected") == "off" {
            (self.arm_seen, self.arm_selected) = (None, Default::default());
            return;
        }
        if self.recording.is_some() || self.other.is_some() || self.session.previewing() {
            return;
        }
        let project = self.session.project();
        let armed = |id: &TrackId| project.track(*id).is_some_and(|t| t.props.armed);
        self.arm_selected.retain(|id| armed(id));
        let selected = self.session.view().selection.tracks.clone();
        if self.arm_seen.as_ref() == Some(&selected) {
            return;
        }
        let takes =
            |id: &TrackId| project.track(*id).is_some_and(|t| t.children.is_empty() && !t.is_click() && t.props.freeze.is_none());
        let want: Vec<TrackId> = self.session.armed_with(selected.iter().copied().collect()).into_iter().filter(takes).collect();
        let mut changes: Vec<(TrackId, bool)> =
            self.arm_selected.iter().filter(|id| !want.contains(id)).map(|id| (*id, false)).collect();
        changes.extend(want.iter().filter(|id| !armed(id)).map(|id| (*id, true)));
        self.arm_selected.retain(|id| want.contains(id));
        self.arm_selected.extend(changes.iter().filter(|c| c.1).map(|c| c.0));
        self.session.set_armed(&changes);
        if selected.len() == 1 {
            self.track_anchor = selected.first().copied();
        }
        self.arm_seen = Some(selected);
    }

    /// A tap on the tempo (`tempo.tap`): from the second of a run on, the tempo point that
    /// is picked in the tempo lane, or else holds at the playhead, is set to the taps' pace, in
    /// whole beats a minute. A run ends after two seconds without a tap, and is one undo step however many taps it had.
    pub(crate) fn tap_tempo(&mut self, now: f64) {
        const RUN: f64 = 2.0;
        if self.taps.last().is_some_and(|last| now - last > RUN) {
            self.taps.clear();
            self.tap_set = false;
        }
        self.taps.push(now);
        if self.taps.len() > 8 {
            self.taps.remove(0);
        }
        let (Some(first), n) = (self.taps.first().copied(), self.taps.len()) else { return };
        if n < 2 || now <= first {
            return;
        }
        let range = moody_model::BPM_RANGE;
        let bpm = (60.0 * (n - 1) as f64 / (now - first)).round().clamp(*range.start(), *range.end());
        let tempo = self.tempo();
        // The point whose value is being typed or that is picked in the tempo lane; else
        // the one that holds at the playhead.
        let picked = self.lane.tapped().and_then(|beat| tempo.points().iter().find(|p| p.beat == beat).copied());
        let beat = tempo.beat_at(self.cursor());
        let held = || tempo.points().iter().rfind(|p| p.beat <= beat + 1e-9).or(tempo.points().first()).copied();
        let Some(point) = picked.or_else(held) else { return };
        if self.tap_set && self.session.undo_title() == Some("Set tempo") {
            self.act("edit.undo", Value::Null);
        }
        let at_bar = tempo.bar_at(point.beat).0 + 1;
        self.act("tempo.set", json!({ "bpm": bpm, "at_bar": at_bar, "ramp": point.ramp, "per_second": point.per_second }));
        self.tap_set = true;
        self.lane.show_tapped(bpm);
    }

    /// `t` as the top bar shows the playhead: bar.beat, then minutes:seconds.
    fn position_text(&self, t: f64) -> String {
        let tempo = self.tempo();
        let (bar, within) = tempo.bar_at(tempo.beat_at(t));
        let signature = tempo.signature_at_bar(bar);
        format!(
            "{}.{}   {}:{:06.3}",
            bar + 1,
            (within * signature.beat_unit as f64 / 4.0) as u64 + 1,
            (t / 60.0) as u64,
            t % 60.0
        )
    }

    /// `t` as the ruler labels the edges of the range: bar.beat.
    pub(crate) fn ruler_position(&self, t: f64) -> String {
        let tempo = self.tempo();
        let (bar, within) = tempo.bar_at(tempo.beat_at(t));
        let signature = tempo.signature_at_bar(bar);
        format!("{}.{}", bar + 1, (within * signature.beat_unit as f64 / 4.0 + 1e-9) as u64 + 1)
    }

    /// How long the range from `start` to `end` is, in whole bars and beats (from 0).
    pub(crate) fn range_len(&self, start: f64, end: f64) -> (u64, u64) {
        let tempo = self.tempo();
        let signature = tempo.signature_at_bar(tempo.bar_at(tempo.beat_at(start)).0);
        let beats = tempo.beat_at(end) - tempo.beat_at(start);
        let bars = (beats / signature.bar_beats() + 1e-9).floor();
        let within = ((beats - bars * signature.bar_beats()).max(0.0) * signature.beat_unit as f64 / 4.0 + 1e-9) as u64;
        (bars as u64, within)
    }

    /// The status line (the design page, section `status`): the panels' buttons, the message
    /// with the room that is left, then pieces from the right edge. Those that come and go
    /// stand beside the message and take their room from it, so the standing ones never
    /// shift; when there is too little room for the message they give way, the last first.
    fn status_line(&mut self, ui: &mut egui::Ui) {
        use crate::kit::status::{self as status, Part as Bit};
        let pointer = self.pointer_in(Part::Status, self.status);
        let line = ui.max_rect();
        let (painter, t) = (ui.painter().clone(), self.theme.clone());
        let y = line.center().y;
        let mut toggle = None;

        // The two panels of the lower zone: that they are there, and which is shown.
        let mut x = line.left() + status::EDGE;
        let panels = [(Lower::Mixer, "Mixer", "view.toggle_mixer"), (Lower::Editor, "Editor", "view.toggle_editor")];
        for (n, (lower, name, command)) in panels.into_iter().enumerate() {
            let rect = egui::Rect::from_min_size(
                egui::pos2(x, y - crate::panel::BUTTON_H / 2.0),
                egui::vec2(46.0, crate::panel::BUTTON_H),
            );
            x = rect.right() + 1.0;
            let shown = self.panel_shown(lower);
            crate::kit::button::text(&painter, &t, rect, name, crate::kit::State::hovered(rect, pointer.over), shown);
            // A dot: the panel lives in a window of its own.
            if self.out.of(lower).is_some() {
                let ink = if shown { t.accent } else { t.dim };
                painter.circle_filled(egui::pos2(rect.right() - 4.5, rect.top() + 4.5), 1.6, ink);
            }
            self.status_panels[n] = Some(rect);
            let key = self.key_label(command);
            let tip = format!("Show or hide the {}", name.to_lowercase());
            crate::kit::tooltip(ui, &t, &pointer, rect, (&tip, key.as_deref(), command));
            if pointer.press().is_some_and(|p| rect.contains(p)) {
                self.did(places::STATUS_PANEL, Kind::Click);
                toggle = Some(command);
            }
        }
        x += 4.0;
        painter.line_segment(
            [egui::pos2(x + 0.5, y - status::PIECE_H / 2.0), egui::pos2(x + 0.5, y + status::PIECE_H / 2.0)],
            egui::Stroke::new(1.0, t.line),
        );
        let message_left = x + 2.0;

        // The message: what stands in the way of hearing and recording, in the record colour,
        // first; then what was just done; then what is wrong with the files.
        let mut said: Vec<(String, egui::Color32)> = Vec::new();
        let plugins = self.plugins.loading();
        if self.output_missing() {
            said.push((WAITING.to_string(), t.armed));
        }
        if self.audio && self.engine.input_missing() {
            said.push(("no audio input — waiting for it".to_string(), t.armed));
        }
        if self.audio {
            said.extend(self.audio_notices().into_iter().map(|notice| (notice, t.armed)));
        }
        // What is heard is not the mix yet: said where it cannot be missed.
        if let Some((n, of)) = plugins.filter(|_| self.playing || self.recording.is_some()) {
            said.push((
                match of + 1 - n {
                    1 => "1 plug-in still loading — its slot plays dry".to_string(),
                    left => format!("{left} plug-ins still loading — their slots play dry"),
                },
                t.armed,
            ));
        }
        // Until they are back, an edit reaches one track of a group (D-7).
        if self.session.view().groups_suspended {
            let key = self.key_label("group.toggle_suspended").map(|k| format!(" ({k})")).unwrap_or_default();
            said.push((format!("edit groups suspended{key}"), t.accent));
        }
        if !self.message.is_empty() {
            said.push((self.message.clone(), t.text));
        }
        let problems = self.config_problems();
        if let Some(first) = problems.first() {
            let more = match problems.len() - 1 {
                0 => String::new(),
                n => format!(" (and {n} more)"),
            };
            said.push((format!("{first}{more}"), t.muted));
        }
        if let Some(why) = self.read_only() {
            said.push((why.to_string(), t.text));
        }

        // The pieces, left to right: those that come and go, then the standing ones.
        #[derive(Clone, Copy, PartialEq)]
        enum Act {
            None,
            Audio(usize),
            Capture,
            Dropouts,
            Comments,
        }
        struct Piece {
            id: &'static str,
            parts: Vec<Bit>,
            act: Act,
            tip: (String, Option<String>, &'static str),
        }
        let mut pieces = Vec::new();
        let load = self.engine.load();
        let dropouts = load.xruns.saturating_sub(self.xruns_seen);
        if dropouts > 0 {
            let text = format!("{dropouts} dropout{}", if dropouts == 1 { "" } else { "s" });
            pieces.push(Piece {
                id: "dropouts",
                parts: vec![Bit::Words { text, max: f32::INFINITY, ink: Some(t.armed) }],
                act: Act::Dropouts,
                tip: ("Dropouts — a click sets the count back".into(), None, ""),
            });
        }
        let new = self.new_comments();
        if new > 0 {
            pieces.push(Piece {
                id: "comments",
                parts: vec![Bit::Icon(Icon::Comment), Bit::words(format!("{new} new"))],
                act: Act::Comments,
                tip: (
                    "Comments written by others since you last looked".into(),
                    self.key_label(crate::commentlist::WINDOW),
                    crate::commentlist::WINDOW,
                ),
            });
        }
        if let Some((n, of)) = plugins {
            pieces.push(Piece {
                id: "plugins",
                parts: vec![Bit::Icon(Icon::Fx), Bit::Figures { text: format!("{n} of {of}"), room: format!("{of} of {of}") }],
                act: Act::None,
                tip: ("Plug-ins loading".into(), None, ""),
            });
        }
        if self.loader.waiting > 0 {
            let n = self.loader.waiting;
            pieces.push(Piece {
                id: "files",
                parts: vec![
                    Bit::Icon(Icon::Wave),
                    Bit::words(format!("loading {n} audio file{}", if n == 1 { "" } else { "s" })),
                ],
                act: Act::None,
                tip: ("Audio files loading".into(), None, ""),
            });
        }
        let input = self.engine.input();
        if input.is_some() {
            // How much a capture would bring back, while it would bring back any.
            let held = self.engine.capture_held().max(self.engine.midi_capture_held()).round() as u64;
            if held > 0 {
                pieces.push(Piece {
                    id: "capture",
                    parts: vec![
                        Bit::Icon(Icon::Capture),
                        Bit::Figures { text: format!("{}:{:02}", held / 60, held % 60), room: "00:00".into() },
                    ],
                    act: Act::Capture,
                    tip: ("Capture — keep as a take".into(), self.key_label("transport.capture"), "transport.capture"),
                });
            }
        }
        if let Some(title) = self.session.undo_title() {
            pieces.push(Piece {
                id: "undo",
                parts: vec![Bit::Icon(Icon::Undo), Bit::Name { text: title.to_string(), room: status::NAME_W }],
                act: Act::None,
                tip: (format!("Last undo step: {title}"), self.key_label("edit.undo"), "edit.undo"),
            });
        }
        if let Some((name, rate, _)) = input {
            let mut parts = vec![Bit::Icon(Icon::Mic), Bit::Words { text: name.to_string(), max: status::DEVICE_W, ink: None }];
            // Its rate only when it is not the output's: then it is converted.
            if Some(rate) != self.engine.rate() {
                parts.push(Bit::Figures { text: format!("{} kHz", rate_text(rate)), room: format!("{} kHz", rate_text(rate)) });
            }
            parts.push(Bit::Bar { size: status::LEVEL, full: crate::kit::meter::part(self.input_db()) });
            // The latency while it is not measured: that is a thing to do.
            let latency = match (self.round_trip_now().0, self.key_label("audio.measure_latency")) {
                (Some(_), _) => String::new(),
                (None, Some(key)) => format!(" · latency not measured ({key})"),
                (None, None) => " · latency not measured".into(),
            };
            pieces.push(Piece {
                id: "input",
                parts,
                act: Act::Audio(1),
                tip: (format!("Input: {name}, {:.0} dB{latency}", self.input_db().max(-100.0)), None, ""),
            });
        }
        match (self.engine.device(), self.engine.rate()) {
            (Some(name), Some(rate)) => pieces.push(Piece {
                id: "output",
                parts: vec![
                    Bit::Icon(Icon::Speaker),
                    Bit::Words { text: name.to_string(), max: status::DEVICE_W, ink: None },
                    Bit::Figures { text: format!("{} kHz", rate_text(rate)), room: format!("{} kHz", rate_text(rate)) },
                ],
                act: Act::Audio(0),
                tip: (format!("Output: {name}"), None, ""),
            }),
            // Said in the message, where it cannot be missed.
            _ if self.output_missing() => {}
            _ => pieces.push(Piece {
                id: "output",
                parts: vec![Bit::Icon(Icon::Speaker), Bit::words("no audio output")],
                act: Act::Audio(0),
                tip: ("Output".into(), None, ""),
            }),
        }
        if self.engine.rate().is_some() {
            pieces.push(Piece {
                id: "load",
                parts: vec![
                    Bit::Bar { size: status::LOAD, full: load.average as f32 },
                    Bit::Figures { text: load_text(load.average), room: "100%".into() },
                ],
                act: Act::Audio(2),
                tip: ("DSP load".into(), None, ""),
            });
        }

        // The message keeps the room of its first words at least; pieces give way for it.
        let right = line.right() - status::EDGE;
        let least = status::message_width(&painter, &said).min(MESSAGE_LEAST);
        let mut widths: Vec<f32> = pieces.iter().map(|piece| status::width(&painter, &piece.parts)).collect();
        while !widths.is_empty() && right - widths.iter().sum::<f32>() - message_left < least {
            widths.pop();
        }
        pieces.truncate(widths.len());

        self.status_audio = [None; 3];
        self.status_capture = None;
        self.status_pieces.clear();
        self.status_dropouts = None;
        let (mut act, mut named) = (Act::None, false);
        let mut x = right - widths.iter().sum::<f32>();
        let message = egui::Rect::from_x_y_ranges(message_left..=x, line.y_range());
        for (n, (piece, w)) in pieces.iter().zip(widths).enumerate() {
            let rect = egui::Rect::from_min_size(egui::pos2(x, y - status::PIECE_H / 2.0), egui::vec2(w, status::PIECE_H));
            x += w;
            let state = match piece.act {
                Act::None => crate::kit::State::Rest,
                _ => crate::kit::State::at(rect, pointer.over, pointer.down),
            };
            status::piece(&painter, &t, rect, &piece.parts, state, n > 0);
            self.status_pieces.push((piece.id, rect));
            let (name, key, action) = &piece.tip;
            crate::kit::tooltip(ui, &t, &pointer, rect, (name, key.as_deref(), action));
            let place = match piece.act {
                Act::None => places::STATUS_PIECE,
                Act::Audio(which) => {
                    self.status_audio[which] = Some(rect);
                    places::STATUS_AUDIO
                }
                Act::Capture => {
                    self.status_capture = Some(rect);
                    places::STATUS_CAPTURE
                }
                Act::Dropouts => {
                    self.status_dropouts = Some(rect);
                    places::STATUS_DROPOUTS
                }
                Act::Comments => places::STATUS_COMMENTS,
            };
            if piece.act != Act::None && pointer.over.is_some_and(|p| rect.contains(p)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if pointer.press().is_some_and(|p| rect.contains(p)) {
                if piece.act == Act::None {
                    self.press_on(place);
                    named = true;
                } else {
                    self.did(place, Kind::Click);
                    act = piece.act;
                }
            }
        }

        // The message, whole in a tip when it was cut.
        if status::message(&painter, &t, message, &said) && pointer.over.is_some_and(|p| message.contains(p)) {
            let whole = said.iter().map(|(text, _)| text.as_str()).collect::<Vec<_>>().join("  ·  ");
            crate::kit::tooltip::show(ui, &pointer, message, ui.scope_id().with("status message"), |ui| {
                ui.set_max_width(status::TIP_W);
                ui.add(egui::Label::new(egui::RichText::new(whole).color(t.text).size(status::FONT)).wrap());
            });
        }

        if let Some(command) = toggle {
            self.run_command(command, Value::Null);
        } else {
            match act {
                Act::Audio(_) => self.open_settings_at(crate::settingswindow::Place::Audio),
                Act::Capture => self.run_command("transport.capture", Value::Null),
                Act::Dropouts => self.xruns_seen = load.xruns,
                Act::Comments => self.open_comment_window(),
                Act::None => {
                    if pointer.press().is_some() && !named {
                        self.press_on(places::STATUS_REST);
                    }
                }
            }
        }
    }

    /// The input's level as the status line and the settings window say it, in dB.
    pub(crate) fn input_db(&self) -> f32 {
        20.0 * self.input_peak.max(1e-5).log10()
    }

    /// What a frame costs and how long the start took, in ms: said in the settings window.
    pub(crate) fn diagnostics(&self) -> (f32, f32) {
        (self.cpu_ms, self.startup_ms.unwrap_or(0.0))
    }
}

#[cfg(target_os = "macos")]
impl App {
    /// Runs what was chosen in the menu bar and brings the bar up to date. Only the real
    /// window comes here; tests build frames without it.
    fn menu_bar(&mut self, ctx: &egui::Context) {
        if self.bar.is_none() {
            self.bar = crate::menubar::Bar::new(ctx);
        }
        let chosen = self.bar.as_mut().map(|bar| bar.chosen()).unwrap_or_default();
        for id in chosen {
            self.run_menu(id);
        }
        let menus = self.menus();
        if let Some(bar) = &mut self.bar {
            bar.sync(menus);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        self.menu_bar(ui.ctx());
        self.frame(ui);
    }

    fn on_exit(&mut self) {
        self.finish_recording();
        if self.session.dirty() {
            self.write();
        }
        self.keep_view(0.0, true);
        self.lock = None;
    }
}

/// Where things are on screen, for tests that drive the window with a simulated pointer.
#[derive(Clone, Debug)]
pub struct Layout {
    /// The area the track lanes are drawn in; the headers are to its left, and above it
    /// are the Tempo, Signature and Sections lanes and the ruler.
    pub lanes: egui::Rect,
    pub ruler: egui::Rect,
    pub sections: egui::Rect,
    /// The Comments lane (`comments.rs`).
    pub comments: egui::Rect,
    pub signatures: egui::Rect,
    pub keys: egui::Rect,
    pub tempo: egui::Rect,
    /// A hidden lane has no height. The eye on the label of each lane shown, which hides it,
    /// drawn while the pointer is on the label.
    pub lane_eyes: Vec<(crate::lanes::GlobalLane, egui::Rect)>,
    /// The corner above the headers that says how many lanes are hidden, while any are.
    pub hidden_lanes: Option<egui::Rect>,
    /// Points per second.
    pub pps: f64,
    /// The buttons of the nine tools in the top bar, in the tools' order.
    pub tools: Vec<egui::Rect>,
    /// The top bar's button of the inspector, at its left edge above the left zone.
    pub inspector_button: egui::Rect,
    pub track_list_button: egui::Rect,
    /// Every part of the top bar.
    pub bar: crate::topbar::BarLayout,
    /// The time at the left edge of the lanes.
    pub scroll_t: f64,
    /// How far down the rows the lanes are scrolled, points.
    pub scroll_y: f32,
    pub track_h: f32,
    /// Where each shown track's own row is, from the top of the lanes before scrolling:
    /// its top and its height, which is `track_h` unless the track has one of its own.
    pub rows: Vec<(f32, f32)>,
    /// The height of a take's row under its track.
    pub sub_h: f32,
    /// The height of all tracks together, take rows and the empty row under them included.
    pub rows_height: f32,
    /// Where the markers of the time range's start and end are in the ruler, when there is
    /// a range: the points to press on.
    pub range_markers: Option<(egui::Pos2, egui::Pos2)>,
    /// Where the parts of each shown track's header are, as `rows`.
    pub headers: Vec<crate::timeline::HeaderLayout>,
    /// Where each automation row shown is, in the order of the tracks (X-7).
    pub automation: Vec<crate::timeline::AutoRowLayout>,
    /// The foot of the track list, while tracks are hidden or a visibility set is shown
    /// (T-10, T-8): a click on it shows them all.
    pub foot: Option<egui::Rect>,
    /// Where the Editor's parts are, while the lower zone shows it.
    pub editor: Option<crate::editor::EditorLayout>,
    /// The status line at the foot of the window, and where it says what plays and what
    /// is recorded from: a click on either opens the settings window on Audio.
    pub status: egui::Rect,
    /// The status line's buttons of the mixer and the Editor.
    pub status_mixer: Option<egui::Rect>,
    pub status_editor: Option<egui::Rect>,
    pub status_output: Option<egui::Rect>,
    pub status_input: Option<egui::Rect>,
    /// The DSP load, the capture and the dropouts, while they are drawn.
    pub status_load: Option<egui::Rect>,
    pub status_capture: Option<egui::Rect>,
    pub status_dropouts: Option<egui::Rect>,
    /// Every piece of the status line drawn, by its name ("plugins", "undo", "load", …),
    /// left to right.
    pub status_pieces: Vec<(&'static str, egui::Rect)>,
}

impl Layout {
    /// Where the status line's piece named `id` is, while it is drawn.
    pub fn status_piece(&self, id: &str) -> Option<egui::Rect> {
        self.status_pieces.iter().find(|(piece, _)| *piece == id).map(|(_, rect)| *rect)
    }
}

impl App {
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The session itself, for what reaches it from outside the window: finished
    /// recordings, and tests standing in for them.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The project's folder, once it has been saved for the first time.
    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref()
    }

    /// Whether this window has the project's lock: it alone changes the project.
    pub(crate) fn holds_lock(&self) -> bool {
        self.lock.is_some()
    }

    /// Why nothing is saved, while another Moody has the project open.
    pub fn read_only(&self) -> Option<String> {
        let held = self.other.as_ref()?;
        let host = if held.host == moody_core::host_name() { String::new() } else { format!(" on {}", held.host) };
        Some(format!("Read-only: open in another Moody (pid {}{host}). File > Open a copy keeps your changes", held.pid))
    }

    /// How many audio files are still being loaded.
    pub fn loading(&self) -> usize {
        self.loader.waiting
    }

    /// How many loaded files are still having their transients and levels found, or the
    /// pitch the Pitch view asked for.
    pub fn analysing(&self) -> usize {
        self.analyser.waiting
    }

    pub fn layout(&self) -> Layout {
        Layout {
            lanes: self.lanes,
            ruler: self.ruler_rect(self.lanes),
            tools: self.top.layout.tools.clone(),
            inspector_button: self.top.layout.inspector,
            track_list_button: self.top.layout.track_list,
            bar: self.top.layout.clone(),
            sections: self.sections_rect(self.lanes),
            comments: self.comments_rect(self.lanes),
            signatures: self.signatures_rect(self.lanes),
            keys: self.keys_rect(self.lanes),
            tempo: self.tempo_rect(self.lanes),
            lane_eyes: self.lane_eyes(self.lanes),
            hidden_lanes: self.hidden_lanes_rect(self.lanes),
            pps: self.pps,
            scroll_t: self.scroll_t,
            scroll_y: self.scroll_y,
            track_h: self.track_h,
            rows: self.track_rows().iter().map(|r| (r.top, r.h)).collect(),
            sub_h: self.sub_h(),
            rows_height: self.rows_height(),
            range_markers: self.range_markers(self.lanes),
            headers: self.track_rows().iter().map(|r| self.header_layout(self.lanes, r)).collect(),
            automation: self.auto_rows(self.lanes),
            foot: self.foot_rect(),
            editor: self.editor_layout(),
            status: self.status,
            status_mixer: self.status_panels[0],
            status_editor: self.status_panels[1],
            status_output: self.status_audio[0],
            status_input: self.status_audio[1],
            status_load: self.status_audio[2],
            status_capture: self.status_capture,
            status_dropouts: self.status_dropouts,
            status_pieces: self.status_pieces.clone(),
        }
    }

    /// Where the rows of the open input menu are, top to bottom: each channel of the
    /// input device, then the stereo pairs.
    pub fn input_menu(&self) -> Vec<egui::Rect> {
        self.input_menu_rows(self.window).into_iter().map(|(row, _)| row).collect()
    }

    /// The name being edited in a track header, if any.
    pub fn renaming(&self) -> Option<&str> {
        self.rename.as_ref().map(|r| r.text.text())
    }

    /// What in the keymap file could not be used.
    pub fn keymap_problems(&self) -> &[String] {
        &self.keymap.problems
    }

    /// What in the settings file could not be used.
    pub fn settings_problems(&self) -> &[String] {
        &self.settings.problems
    }

    /// What in the active theme could not be used.
    pub fn theme_problems(&self) -> &[String] {
        &self.theme_problems
    }

    /// The name of the active theme.
    pub fn theme_name(&self) -> &str {
        &self.theme.name
    }

    /// A colour of the active theme as written in a theme file, `#rrggbb`.
    pub fn theme_token(&self, token: &str) -> Option<String> {
        self.theme.token(token)
    }

    /// A setting's value as shown in the palette.
    pub fn setting(&self, key: &str) -> Option<String> {
        self.settings.get(key).map(|value| value.show())
    }

    /// The key that runs a command or action, as shown to the user.
    pub fn shortcut(&self, id: &str) -> Option<String> {
        self.key_label(id)
    }

    /// The tool in hand, counted from 0 as in the tool bar.
    pub fn tool(&self) -> usize {
        self.tool
    }

    /// The last thing the window had to tell the user.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Builds one frame of the whole window.
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let frame_start = Instant::now();
        crate::scroll::new_frame(ctx);
        self.hand.read(ctx);
        if std::mem::take(&mut self.visuals_stale) {
            ctx.set_visuals(self.theme.visuals());
        }
        self.first_frames();
        self.share_settings();
        self.share_author();
        self.poll_assistant();
        if self.assistant.waiting() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.sync(ctx);
        // Nothing here is worked by keyboard focus, and Tab must not hand it to a label
        // of the tool bar, where Space and Enter would then press it.
        ctx.memory_mut(|memory| {
            if let Some(focused) = memory.focused() {
                memory.surrender_focus(focused);
            }
        });
        self.panel_windows_begin(ctx);
        self.keys(ctx);
        self.panel_windows_after_keys(ctx);
        self.fx_list_pointer();
        self.conversation_pointer();
        self.comment_list_pointer();
        self.properties_pointer();
        self.fx_windows_pointer(ctx);
        if self.shuttle != 0.0 || self.frames < 3 {
            ctx.request_repaint();
        }

        if self.title_bar_shown(ctx) {
            egui::Panel::top("title")
                .exact_size(crate::titlebar::HEIGHT)
                .resizable(false)
                .frame(egui::Frame::new().fill(self.theme.panel))
                .show(ui, |ui| self.title_bar(ui));
        }
        egui::Panel::top("bar")
            .exact_size(crate::topbar::HEIGHT)
            .resizable(false)
            .frame(egui::Frame::new().fill(self.theme.panel))
            .show(ui, |ui| self.top_bar(ui));
        let status = egui::Panel::bottom("status")
            .exact_size(crate::kit::status::HEIGHT)
            .resizable(false)
            .frame(egui::Frame::new().fill(self.theme.panel))
            .show(ui, |ui| self.status_line(ui));
        self.status = status.response.rect;
        // Only the panel shown has a place this frame.
        self.zone.clear();
        if let Some(lower) = self.lower {
            let h = self.lower_height(ctx.content_rect().height());
            egui::Panel::bottom("lower")
                .exact_size(h)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(self.theme.bg))
                .show(ui, |ui| self.lower_panel(ui, lower));
        }
        // The left zone lies beside the timeline, between the top bar and the lower zone.
        if let Some(shows) = self.inspector.shows {
            egui::Panel::left("left")
                .exact_size(crate::inspector::WIDTH)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(self.theme.panel))
                .show(ui, |ui| match shows {
                    crate::inspector::Left::Inspector => self.inspector_ui(ui),
                    crate::inspector::Left::Tracks => self.track_list_ui(ui),
                });
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(self.theme.bg)).show(ui, |ui| self.timeline(ui));
        self.fx_windows_ui(ctx);
        self.fx_list_ui(ctx);
        self.comment_list_ui(ctx);
        self.conversation_ui(ctx);
        self.palette_ui(ctx);
        self.settings_ui(ctx);
        self.about_ui(ctx);
        self.properties_ui(ctx);
        // A menu opened in a panel's window is drawn there.
        if self.out.menu_in.is_none() {
            self.context_ui(ctx);
        }
        self.press_is_placed();
        self.panel_windows_ui(ctx);
        // An edit made this frame should be heard without waiting for the next one.
        self.sync(ctx);
        self.journal_changes();
        self.write_comments();

        // The frame that opened the project is built; what follows until "shown" is its
        // painting and the wait for the screen.
        if self.frames == 2 && self.startup_ms.is_none() {
            self.mark("built");
        }
        let cpu_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        self.cpu_ms = self.cpu_ms * 0.9 + cpu_ms * 0.1;
    }
}

/// When the file at `path` was last changed; None when it is not there.
fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|file| file.modified()).ok()
}

/// The load in the status line; its piece keeps the room of 100%.
fn load_text(share: f64) -> String {
    format!("{:.0}%", (share * 100.0).clamp(0.0, 999.0))
}

/// The least room the message keeps before the status line's pieces give way.
const MESSAGE_LEAST: f32 = 200.0;

#[cfg(test)]
mod record_mute_tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn tracks_being_recorded_are_silent_from_the_punch_in_until_the_recording_is_stopped() {
        let tracks = vec![TrackId::new(), TrackId::new()];
        let punch = Punch { start: 2.0, from: 4.0, to: Some(8.0) };
        let mut recording = Recording {
            punch,
            tracks: tracks.clone(),
            midi: Vec::new(),
            tail: None,
            looped: None,
            wrapped: false,
            last_pos: 0.0,
        };
        let want = |until| tracks.iter().map(|t| RecordMute { track: *t, from: 4.0, until }).collect::<Vec<_>>();
        assert_eq!(record_mutes(Some(&recording)), want(Some(8.0)));
        recording.punch.to = None;
        assert_eq!(record_mutes(Some(&recording)), want(None), "open-ended without a range");
        recording.tail = Some((Instant::now(), 9.0));
        assert!(record_mutes(Some(&recording)).is_empty(), "the post-roll is heard");
        assert!(record_mutes(None).is_empty());
    }

    #[test]
    fn a_take_that_looks_empty_is_said_to_be_quiet_or_silent() {
        assert_eq!(take_level(0.5), "peak -6.0 dB");
        assert_eq!(take_level(0.016), "a quiet take: peak -36 dB (turn the input's gain up)");
        assert_eq!(take_level(0.0), "the input gave only silence");
    }
}
