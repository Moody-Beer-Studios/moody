//! Moody's window. A frontend to `moody-core`: it draws the session and turns input into
//! actions, and has no other way to change a project.

// What only the system's window has (its place, its pinch) is not used on a page on the web.
#![cfg_attr(target_family = "wasm", allow(dead_code))]

// A page has no eframe: `eframe::egui` is then the egui this crate names itself.
#[cfg(target_family = "wasm")]
extern crate self as eframe;
#[cfg(target_family = "wasm")]
pub use ::egui;

mod about;
mod agent;
mod agentwindow;
mod analyser;
mod app;
mod arrangements;
mod arrpanel;
mod assistant;
mod audio;
mod automation;
mod choicelist;
mod clickedit;
mod colourpicker;
mod commands;
mod commentlist;
mod comments;
mod context;
mod controller;
mod controllers;
mod cuewindow;
mod devicemaps;
mod drummap;
mod editor;
mod fademenu;
mod feedback;
mod finer;
mod flatten;
mod freeze;
mod fxlist;
mod gestures;
mod historywindow;
mod home;
mod import;
mod inplace;
mod inputs;
mod inspector;
mod iolist;
mod jobs;
mod keymap;
mod kit;
mod lanes;
mod layouts;
mod loader;
mod machine;
mod macros;
mod mediapanel;
mod menu;
#[cfg(target_os = "macos")]
mod menubar;
mod midi;
mod midifile;
mod midikeys;
mod mixer;
mod monitorfx;
mod names;
mod outside;
mod pace;
mod palette;
mod panel;
mod panelwindow;
#[cfg(target_os = "macos")]
mod picker;
mod pinch;
mod plugins;
mod pointer;
mod presets;
mod projects;
mod properties;
mod reaper;
mod referencewindow;
mod relink;
mod render;
mod replacelist;
mod reports;
mod rpp;
mod settings;
mod settingswindow;
mod sharing;
mod songs;
mod speech;
mod spoken;
mod switches;
mod takes;
mod templates;
mod theme;
// What the window draws with no system behind it lives in moody-draw, under the same names.
use moody_draw::{field, fxview, meter, scroll};
mod groovewindow;
mod ticks;
mod timeline;
mod tips;
mod titlebar;
mod tomidi;
mod topbar;
mod tracklist;
mod trackpad;
mod updates;
mod versionlist;
mod viewfile;
mod visibility;
mod voice;
#[cfg(target_os = "macos")]
mod windowcycle;
mod windowplace;

pub use about::{AboutLayout, Component, Licence, Notices, notices, parse as parse_notices};
pub use agentwindow::{AgentButton, AgentLayout};
pub use app::{App, Layout, Options, config_dir};
pub use arrpanel::{ArrangementButton, ArrangementLayout, EntryRow};
pub use audio::MonitorLayout;
pub use choicelist::ChoiceListLayout;
pub use clickedit::{BarView, ClickLayout};
pub use colourpicker::ColourPickerLayout;
pub use commentlist::{CommentListLayout, Filter as CommentFilter};
pub use comments::{CommentPin, ConversationLayout, PinOn};
pub use controller::{ControlAt, ControllerLayout, drawing::Kind as ControlKind};
pub use cuewindow::{CueCell, CueHead, CueLayout, CueRow};
pub use editor::{
    AudioView, Dot as FollowDot, EditorLane, EditorLayout, EditorRow, FollowLayout, FormantHandle, Found, LaneShows, NoteEnd,
    PitchButton, PitchCut, PitchLayout, TrackpadLayout, WaveLayout, note_label,
};
pub use feedback::FeedbackLayout;
pub use freeze::{FreezeState, PrintState};
pub use fxlist::{FxListLayout, FxListRow};
pub use fxview::loudness_reset;
pub use fxview::pair::at as cuts_at;
pub use gestures::{Listed, listed};
pub use groovewindow::{GrooveButton, GrooveLayout};
pub use historywindow::{HistoryLayout, HistoryRow};
pub use import::Ghost;
pub use inspector::{InspectorLayout, Section};
pub use iolist::{IoListLayout, IoSendRow};
pub use keymap::{WrittenKey, written as written_keys};
pub use kit::pencil::Does as Pencil;
pub use kit::pick::sides as choice_sides;
pub use kit::practice::{BarLayout as PracticeBar, CardLayout as PracticeCard};
/// The kit's sheet of components, for `tests/it/kit.rs` to render.
pub use kit::sheet::{SIZE as KIT_SHEET_SIZE, sheet as kit_sheet};
pub use kit::span::time_parts;
pub use kit::trouble::CardLayout as TroubleCard;
pub use lanes::{GlobalLane, ShownLanes};
pub use mediapanel::{MediaLayout, MediaRow, OfferLine as MediaOffer, State as MediaState};
pub use menu::{APP, HELP, IN_PLACE, Menu, MenuItem};
pub use meter::MeterReading;
pub use mixer::TiePanelLayout;
pub use mixer::{
    BoardLayout, BoardView, FxWindowLayout, MixerLayout, NodeBox, ParamsLayout, StripLayout, bypass_switch, fader_db, fader_pos,
    value_rect,
};
pub use referencewindow::{ReferenceLayout, ReferenceRow};
pub use relink::How;
pub use render::{Control, Field, MissingLayout, Named, RenderLayout, RenderTab, ShowLayout};
pub use replacelist::ReplaceListLayout;
pub use reports::Reports;
pub use rpp::{Brought, bring_over};
pub use scroll::{Axis, scrolled_views};
pub use settings::crash_reports;
pub use settings::render_settle;
pub use settingswindow::{Place, PlaceTab, SettingsLayout, SettingsRow};
pub use sharing::{ShareButton, ShareLayout};
pub use songs::NewWindow;
pub use speech::{Able as SpeechAble, Dictation, Written as SpeechWritten};
pub use takes::TakeRowLayout;
pub use timeline::{AutoAddLayout, AutoHandle, AutoRowLayout, HeaderLayout, PinnedLayout, PinnedRow, Routed, ShapeBox};
pub use tomidi::{SheetButton, SheetLayout};
pub use topbar::{BarLayout, GaveWay};
pub use tracklist::{TrackListChip, TrackListLayout, TrackListRow};
pub use trackpad::Layout as PadLayout;
pub use updates::{Button as UpdateButton, NewsLayout, UpdateLayout, Updates};
pub use versionlist::VersionListLayout;

#[cfg(not(target_family = "wasm"))]
use eframe::egui;

/// Fonts beyond egui's own, which the window and the tests' rig both add before the first
/// frame: the bold and the italic (`kit::font`), and on Windows Segoe UI Symbol. There the
/// system's fallback asks only the generic families (Segoe UI, its emoji, Cambria Math),
/// none of which has ⌫ or ♩.
pub fn add_fonts(ctx: &egui::Context) {
    ctx.set_fonts(kit::font::definitions());
    if cfg!(windows) {
        let fonts = std::env::var_os("WINDIR").map_or_else(|| "C:\\Windows".into(), std::path::PathBuf::from).join("Fonts");
        if let Ok(data) = std::fs::read(fonts.join("seguisym.ttf")) {
            let lowest = |family| egui::InsertFontFamily { family, priority: egui::FontPriority::Lowest };
            ctx.add_font(egui::FontInsert::new(
                "Segoe UI Symbol",
                egui::FontData::from_owned(data),
                kit::font::families().into_iter().map(lowest).collect(),
            ));
        }
    }
}

/// Moody for a page on the web, which calls `App::frame` itself: a page has no system window
/// (crates/moody-page).
#[cfg(target_family = "wasm")]
pub fn on_page(ctx: &egui::Context, options: Options) -> App {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    add_fonts(ctx);
    let mut app = App::new(options);
    app.engine.plan_in_background();
    // Nothing outside a page can call in.
    app.set_mcp_enabled(false);
    app
}

/// Opens the window and runs until it is closed.
#[cfg(not(target_family = "wasm"))]
pub fn run(options: Options) -> Result<(), String> {
    let native = eframe::NativeOptions {
        viewport: windowplace::ask(egui::ViewportBuilder::default(), &options.machine_path)
            .with_min_inner_size(topbar::LEAST_WINDOW)
            .with_title("Moody")
            .with_icon(icon())
            // The system's bar see-through over the content, which draws it in the
            // interface's colours (`titlebar.rs`). Elsewhere these do nothing.
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        ..Default::default()
    };
    let create = move |cc: &eframe::CreationContext<'_>| {
        // ⌘= / ⌘- belong to the timeline, not to egui's whole-interface zoom.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        add_fonts(&cc.egui_ctx);
        let mut app = App::new(options);
        app.place_main_window(cc);
        // The trackpad's fingers are read in the real window only, once its drums play.
        app.trackpad.in_window(cc.egui_ctx.clone());
        // A touchpad's pinch, which winit does not hand on outside macOS.
        app.pinch = pinch::Pinch::listen(cc);
        // Each plug-in in a helper process of its own, which is this binary run again, unless
        // the environment asks for this process (`MOODY_PLUGIN_HOST=process`). Set here and
        // not in `App::new`, which the tests use: theirs host in process.
        app.plugins.set_hosting(moody_plugins::Hosting::from_env());
        // The window never waits for a stretch to be planned; the tests hear one at once.
        app.engine.plan_in_background();
        Ok(Box::new(app) as Box<dyn eframe::App>)
    };
    eframe::run_native("moody", native, Box::new(create)).map_err(|e| e.to_string())
}

/// The Dock's and the taskbar's icon while Moody runs; `tools/icon.py` writes it.
#[cfg(not(target_family = "wasm"))]
fn icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("icon.png")).expect("icon.png is a PNG")
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_window_icon_decodes_at_256_pixels() {
        let icon = super::icon();
        assert_eq!((icon.width, icon.height, icon.rgba.len()), (256, 256, 256 * 256 * 4));
    }
}
