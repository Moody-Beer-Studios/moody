//! The menu bar's model (A-10): every action and window command under the menu of what it
//! works on, with its key, and whether it applies right now. Plain data, so a menu bar of
//! any kind can be hung on it; choosing an item is `App::run_menu`, which does what the
//! palette does.

use crate::app::App;
use crate::commands::{COMMANDS, Entry};
use crate::settings;
use serde_json::Value;

/// A menu of the menu bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub title: &'static str,
    pub items: Vec<MenuItem>,
}

/// A line of a menu.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuItem {
    /// `title` ends in "…" when choosing it asks for arguments first.
    Action {
        id: &'static str,
        title: String,
        shortcut: Option<String>,
        enabled: bool,
    },
    Separator,
}

/// The menu whose lines belong to the application itself.
pub const APP: &str = "Moody";
/// The menu that helps to find things.
pub const HELP: &str = "Help";

/// The menus, and in each the groups of ids between separators, in the order they read.
/// Everything the palette lists but a setting must be here once (a test checks it); what
/// is not ends up in a menu of its own at the end, so it is never out of reach.
const MENUS: &[(&str, &[&[&str]])] = &[
    (
        "File",
        &[
            &["project.new", "project.open", "project.open_recent"],
            &["project.save", "project.open_copy"],
            &["project.import"],
            &["render.panel", "render.master", "render.selected_stems", "render.preset", "render.start", "render.cancel"],
            &["render.load_preset", "render.save_preset"],
            &["render.midi_selected", "render.midi_project"],
            &["project.set_rate"],
            &["media.panel", "media.find", "media.choose_find", "media.relink_found"],
            &["media.choose", "media.relink", "media.collect", "media.cancel"],
            &[crate::properties::SELECT_ITEMS],
            &["drum_maps.open_file"],
        ],
    ),
    (
        "Edit",
        &[
            &["edit.undo", "edit.redo"],
            &["select.all_items", "select.none"],
            &["snap.toggle"],
            &["range.set", "range.clear", "range.toggle", "range.from_selection", "range.from_section"],
            &["range.cut", "range.copy", "range.paste", "range.delete_time", "range.insert_silence", "range.duplicate"],
        ],
    ),
    (
        "Item",
        &[
            &["item.split_at_cursor", "item.split_at", "item.glue"],
            &["item.duplicate", "item.duplicate_to"],
            &["item.move_by", "item.trim_by", "item.trim_start_to_cursor", "item.trim_end_to_cursor", "item.slip_by"],
            &["item.set_gain", "item.adjust_gain", "item.even_out_levels", "item.set_fade_in", "item.set_fade_out"],
            &[
                "transients.toggle",
                "item.set_transient_sensitivity",
                "item.split_at_transients",
                "item.quantize_transients",
                "item.align_to_track",
                "cursor.next_transient",
                "cursor.previous_transient",
            ],
            &["item.crossfade", "crossfade.set_length", "crossfade.set_shape", "crossfade.set"],
            &["item.toggle_mute", "item.toggle_reverse", "item.rename", "item.set_timebase", crate::properties::PROPERTIES],
            &[
                "item.set_stretch",
                "item.toggle_varispeed",
                "item.stretch_to",
                "item.add_warp_marker",
                "item.move_warp_marker",
                "item.remove_warp_marker",
                "item.clear_warp",
            ],
            // The gain line (16a), edited in the Editor's Waveform view.
            &[
                "item.add_gain_point",
                "item.move_gain_point",
                "item.remove_gain_point",
                "item.clear_gain_line",
                "item.set_gain_line",
                "item.raise_gain_over",
                "item.reset_gain_over",
                "item.mute_gain_over",
            ],
            // The sung notes (16a), edited in the Editor's Pitch view.
            &[
                "pitch.set_notes",
                "pitch.shift_notes",
                "pitch.shift_formants",
                "pitch.move_notes",
                "pitch.adjust_ends",
                "pitch.as_sung",
                "pitch.correct",
                "pitch.split_note",
                "pitch.join_notes",
                "pitch.move_cut",
                "pitch.stretch_note",
                "editor.vibrato",
                "editor.ends",
            ],
            &["item.render_in_place", "inplace.cancel"],
            // MIDI (M5): the notes of the selected MIDI item, as the Editor edits them.
            &[
                "item.add_midi",
                "note.add",
                "note.add_many",
                "note.select",
                "note.delete",
                "note.move",
                "note.resize",
                "note.set_velocity",
                "note.adjust_velocity",
                "note.level_velocity",
                "note.tilt_velocity",
                "note.stretch",
                "note.quantize",
                "note.transpose",
                "note.set_channel",
                "note.duplicate_to",
                "note.split",
                "note.cut",
                "note.copy",
                "note.paste",
                "note.duplicate",
                "note.glue",
                "note.toggle_mute",
                "editor.select_all",
                "editor.select_next",
                "editor.select_previous",
                "editor.nudge",
                "editor.quantize",
                crate::editor::GRID,
                crate::editor::DIVISION,
                crate::editor::TUPLET,
                crate::editor::CHANNEL,
                crate::editor::MOVE_ROW,
                crate::editor::RENAME_ROW,
                crate::editor::SET_PITCH,
                crate::editor::ADD_ROW,
                crate::editor::REMOVE_ROW,
                crate::editor::MAP_COPY,
                crate::editor::MAP_FROM_NOTES,
                crate::editor::MAP_RENAME,
                crate::editor::MAP_DELETE,
                crate::editor::NEXT_CHANNEL,
                crate::editor::PREVIOUS_CHANNEL,
                crate::editor::FAINT,
                crate::editor::LANE,
                crate::editor::ADD_LANE,
                crate::editor::REMOVE_LANE,
                crate::editor::RENAME_LANE,
            ],
            // The item's own controller events, as the Editor's lane edits them.
            &[
                "control.add",
                "control.draw",
                "control.select",
                "control.delete",
                "control.move",
                "control.set_value",
                "control.cut",
                "control.copy",
                "control.paste",
                "control.to_automation",
            ],
            &["item.delete"],
        ],
    ),
    (
        "Track",
        &[
            &["track.add", "track.add_instrument", "track.add_from_preset"],
            &["track.select_previous", "track.select_next"],
            &["track.rename", "track.set_colour", "track.set_gain", "track.set_pan"],
            &[
                "track.toggle_mute",
                "track.toggle_solo",
                "track.solo_alone",
                "track.unmute_all",
                "track.unsolo_all",
                "track.toggle_arm",
                "track.set_input",
                "track.set_midi_input",
                "track.set_drum_map",
                "track.toggle_phase",
            ],
            &["track.set_output", "track.set_format", "track.set_midi_output", "track.set_device_map", "track.name_controller"],
            &["track.freeze", "track.unfreeze", "track.toggle_freeze", "freeze.cancel"],
            &["track.duplicate", "track.duplicate_empty"],
            &["track.save_preset", "track.apply_preset", "track.remove_preset"],
            &["track.move", "track.move_into", "track.move_out", "track.move_to", "track.toggle_folded"],
            &["track.toggle_edit_as_one", "group.toggle", "group.remove_tracks", "group.rename", "group.toggle_suspended"],
            &[
                "fx.add",
                "send.add",
                "master.set_gain",
                "plugins.rescan",
                "track.open_instrument",
                crate::mixer::TOGGLE_WINDOWS,
                "fx.close_editors",
            ],
            &["track.delete"],
        ],
    ),
    (
        "Takes",
        &[
            &["lanes.toggle", "lanes.toggle_all"],
            &["lane.rename", "lane.move", "lane.move_item", "lane.copy_item", "lane.audition"],
            &["lanes.activate", "lanes.choose", "lanes.move_cut", "lanes.set_cut_fade"],
            &["item.flatten", "lanes.clean_up"],
        ],
    ),
    (
        "Automation",
        &[
            &["automation.toggle"],
            &["automation.add", "automation.set_mode"],
            &["automation.clear_range", "automation.move_range"],
        ],
    ),
    (
        "Song",
        &[
            &["tempo.set", "tempo.tap", "tempo.move_point", "tempo.remove_point"],
            &["tempo.set_signature", "tempo.move_signature", "tempo.remove_signature"],
            &["key.set", "key.move", "key.remove"],
            &[
                "section.add",
                "marker.add",
                "section.rename",
                "section.set_colour",
                "section.move",
                "section.resize",
                "section.remove",
            ],
            &["section.move_to", "section.move_earlier", "section.move_later", "section.duplicate", "section.delete_time"],
            &["cursor.next_section", "cursor.previous_section"],
            // Conversations on the song's things and its time (O-1).
            &["comment.add", "comment.reply", "comment.edit", "comment.resolve", "comment.reopen", "comment.delete"],
            &["comment.next", "comment.previous"],
            &[
                "assistant.panel",
                "assistant.new",
                "assistant.show",
                "assistant.use",
                "assistant.rename",
                "assistant.set_format",
                "assistant.set_address",
                "assistant.set_model",
                "assistant.test",
                "assistant.remove",
            ],
            // Other orders to play the sections in (O-3); the arrangements follow, each by name.
            &["arrangement.panel"],
            &["arrangement.choose", "arrangement.new", "arrangement.duplicate", "arrangement.rename", "arrangement.delete"],
            &[
                "arrangement.add_entry",
                "arrangement.remove_entry",
                "arrangement.move_entry",
                "arrangement.set_repeats",
                "arrangement.apply",
            ],
            &["click.toggle", "click.add_region", "click.set_pattern"],
            &["click.panel", "click.set_bar", "click.reset_bar"],
        ],
    ),
    (
        "Transport",
        &[
            &[
                "transport.toggle_play",
                "transport.toggle_record",
                "transport.stop_and_return",
                "transport.toggle_loop",
                crate::topbar::PRE_ROLL,
            ],
            &["transport.capture"],
            &["cursor.set", "cursor.to_bar", "cursor.move_by", "cursor.move_by_bars", "cursor.to_range_start"],
            &["audio.panel", "audio.choose_output", "audio.choose_input", "audio.set_rate", "audio.set_buffer"],
            &["monitor.toggle_dim", "monitor.toggle_mono", "monitor.toggle_swap", "monitor.toggle_mute", "monitor.set_level"],
            &["monitor.add_fx", "monitor.remove_fx", "monitor.toggle_fx_bypass"],
            &["audio.measure_latency"],
            // Only on the simulated device.
            &["sim.unplug", "sim.unplug_input", "sim.plug"],
        ],
    ),
    (
        "View",
        &[
            &["view.toggle_mixer", "view.toggle_editor", crate::commands::MIXER_SHOWS, crate::commands::SHOW_PATH],
            &[
                crate::layouts::CHOOSE,
                crate::layouts::UPDATE,
                crate::layouts::SAVE,
                crate::layouts::DELETE,
                crate::layouts::RESTORE,
                crate::layouts::HEADERS,
            ],
            &[crate::inspector::COMMAND, crate::tracklist::COMMAND],
            &[crate::lanes::TOGGLE_LANE, crate::lanes::TOGGLE_ALL],
            &[crate::panelwindow::UNDOCK, crate::panelwindow::DOCK],
            &[crate::commentlist::WINDOW, crate::commentlist::TOGGLE],
            &["view.zoom_in", "view.zoom_out", "view.zoom_tracks_in", "view.zoom_tracks_out"],
            &[
                "tool.select",
                "tool.range",
                "tool.split",
                "tool.glue",
                "tool.erase",
                "tool.mute",
                "tool.draw",
                "tool.stretch",
                "tool.listen",
            ],
            &["theme.toggle"],
            &["view.toggle_full_screen"],
            // Which tracks are shown (T-10, T-8); the sets follow, each by name.
            &["track.hide", "track.show", "track.show_only", "track.show_all", "track.toggle_hidden"],
            &["set.save", "set.recall", "set.update", "set.rename", "set.delete"],
        ],
    ),
    // The macros of the user's file follow the line that opens it.
    ("Macros", &[&["macros.open_file"]]),
    // On macOS its lines go into the application's own menu: About Moody in place of the
    // system's own panel, then Settings… where it belongs (A-14).
    (APP, &[&["about.open"], &["settings.open"]]),
    // The system puts its search of all menus at the top of this one (A-14).
    (HELP, &[&["palette.open"], &["settings.open_file", "keymap.open_file"]]),
];

/// Actions that work on one fx or send, named by its id: they are reached from the thing
/// itself, a mixer strip and its context menu (A-11), which give the id, and from the
/// palette. A line of the menu bar has no such target, so they are not in it; they count
/// as placed, so that "More" stays for what has no home.
pub const IN_PLACE: &[&str] = &[
    // An offline item's file: its menu and its File block.
    crate::mediapanel::FIND_FILE,
    "fx.remove",
    "fx.move",
    "fx.copy",
    "fx.toggle_bypass",
    "fx.set_param",
    "fx.set_params",
    "send.remove",
    "send.set_level",
    "send.toggle_pre",
    "send.toggle_mute",
    // An automation lane, named by its id, and its points: reached from the lane itself,
    // its context menu and the palette.
    "automation.remove",
    "automation.rename",
    "automation.to_items",
    "automation.add_point",
    "automation.set_point",
    "automation.move_points",
    "automation.set_bend",
    "automation.delete_points",
    "automation.write",
    // What a press and a swipe over M, S and R set, named by their tracks: reached from
    // the buttons and the palette; the menus have the toggles.
    "track.set_mute",
    "track.set_solo",
    "track.set_arm",
];

/// Titles that would read the same as another line of the menus.
const RETITLED: &[(&str, &str)] = &[("item.duplicate_to", "Duplicate items to a place")];

impl App {
    /// The line of the palette for `id`, or the command that only keys and menus reach.
    pub(crate) fn entry_of(&self, id: &str) -> Option<Entry> {
        let listed = self.entries().into_iter().find(|entry| entry.id == id);
        listed.or_else(|| {
            let c = COMMANDS.iter().find(|c| c.id == id && c.id != crate::commands::GLIDE && self.offers(c))?;
            Some(Entry { id: c.id, title: c.title, also: c.also, params: c.params, enabled: true, via: None })
        })
    }

    /// The line of a menu that runs `entry` given `given`: its title says whether choosing
    /// it asks for more.
    pub(crate) fn menu_item(&self, entry: &Entry, given: &Value) -> MenuItem {
        let asks = entry.params.iter().any(|p| p.default.is_none() && given.get(p.name).is_none());
        let title = RETITLED.iter().find(|(id, _)| *id == entry.id).map_or(entry.title, |(_, title)| title);
        MenuItem::Action {
            id: entry.id,
            title: if asks { format!("{title}…") } else { title.to_string() },
            shortcut: self.key_label(entry.id),
            enabled: entry.enabled,
        }
    }

    /// The menu bar: every action and window command once, grouped by what it works on.
    /// Settings are not here; the files that hold them are.
    pub fn menus(&self) -> Vec<Menu> {
        let entries = self.entries();
        let find = |id: &str| entries.iter().copied().find(|e| e.id == id).or_else(|| self.entry_of(id));
        let mut placed: Vec<&str> = Vec::new();
        let mut menus = Vec::new();
        for (title, groups) in MENUS {
            let mut items = Vec::new();
            for group in *groups {
                let lines: Vec<MenuItem> =
                    group.iter().filter_map(|id| find(id)).map(|entry| self.menu_item(&entry, &Value::Null)).collect();
                placed.extend(group.iter());
                if !lines.is_empty() {
                    if !items.is_empty() {
                        items.push(MenuItem::Separator);
                    }
                    items.extend(lines);
                }
            }
            if *title == "View" {
                let sets = self.set_entries();
                // Set apart from the actions on sets, as the macros are in theirs.
                if !sets.is_empty() {
                    items.push(MenuItem::Separator);
                }
                items.extend(sets.iter().map(|entry| self.menu_item(entry, &Value::Null)));
                placed.extend(sets.iter().map(|entry| entry.id));
            }
            if *title == "Song" {
                let arrangements = self.arrangement_entries();
                if !arrangements.is_empty() {
                    items.push(MenuItem::Separator);
                }
                items.extend(arrangements.iter().map(|entry| self.menu_item(entry, &Value::Null)));
                placed.extend(arrangements.iter().map(|entry| entry.id));
            }
            if *title == "Macros" {
                let macros = self.macro_entries();
                if !macros.is_empty() {
                    items.push(MenuItem::Separator);
                }
                items.extend(macros.iter().map(|entry| self.menu_item(entry, &Value::Null)));
                placed.extend(macros.iter().map(|entry| entry.id));
            }
            menus.push(Menu { title, items });
        }
        placed.extend(IN_PLACE);
        let left: Vec<MenuItem> = entries
            .iter()
            .filter(|e| settings::by_id(e.id).is_none() && !placed.contains(&e.id))
            .map(|e| self.menu_item(e, &Value::Null))
            .collect();
        if !left.is_empty() {
            menus.push(Menu { title: "More", items: left });
        }
        menus
    }

    /// Chooses `id` in a menu: what the palette does with it, so a line that needs
    /// arguments opens the palette on it, and one that is run is among the recent.
    pub fn run_menu(&mut self, id: &str) {
        self.run_menu_with(id, Value::Null);
    }

    /// As `run_menu`, with arguments the menu already knows.
    pub fn run_menu_with(&mut self, id: &str, given: Value) {
        let Some(entry) = self.entry_of(id) else { return };
        self.context = None;
        self.run_or_ask(entry, given);
    }
}
