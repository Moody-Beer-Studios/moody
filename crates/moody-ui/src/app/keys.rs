//! Keys: the commands they run, renaming, Escape and zoom.

use super::*;

impl App {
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
            crate::reaper::FROM_REAPER => self.keys_from_reaper(&args),
            crate::reaper::SAVE_SCRIPT => self.save_reaper_script(&args),
            "macros.open_file" => self.open_macros_file(),
            "drum_maps.open_file" => self.open_drum_map_file(),
            id if id.starts_with(moody_core::MACRO_PREFIX) => self.run_macro(id),
            "settings.open_file" => self.open_text_file(self.settings_path.clone(), settings::HEADER, "settings"),
            "theme.toggle" => {
                let to = if self.theme.is_light() { "dark" } else { "light" };
                self.change_setting("theme", &Value::from(to));
            }
            "snap.toggle" => {
                let to = if self.settings.text("snap") == "off" { "on" } else { "off" };
                self.change_setting("snap", &Value::from(to));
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
            crate::layouts::CHOOSE
            | crate::layouts::SAVE
            | crate::layouts::UPDATE
            | crate::layouts::DELETE
            | crate::layouts::RESTORE
            | crate::layouts::HEADERS => self.layout_command(id, &args),
            crate::panelwindow::UNDOCK | crate::panelwindow::DOCK => self.panel_command(id, &args),
            "view.toggle_full_screen" => self.full_screen_asked = true,
            id if id.starts_with("editor.") || id.starts_with("drum_map.") => self.editor_command(id, &args),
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
            crate::arrangements::NEXT => self.step_entry(1),
            crate::arrangements::PREVIOUS => self.step_entry(-1),
            "view.zoom_in" => self.zoom_step(1.25, false),
            "view.zoom_out" => self.zoom_step(0.8, false),
            "view.zoom_tracks_in" => self.zoom_step(1.25, true),
            "view.zoom_tracks_out" => self.zoom_step(0.8, true),
            crate::commands::STEP => self.step_cursor(&args),
            crate::commands::TO_CURSOR => self.reveal = true,
            crate::commands::ZOOM_TO => self.zoom_to(&args),
            crate::commands::TRACK_HEIGHTS => self.track_heights(&args),
            crate::commands::QUEUE => self.queue_section(&args),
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
        if let Some(pitch) = rename.drum {
            let current = self.editor_item().and_then(|id| self.drum_map_of(id)?.name_of(pitch).map(str::to_string));
            if keep && !name.is_empty() && current.is_some_and(|current| current != name) {
                self.editor_command(crate::editor::RENAME_ROW, &json!({ "row": pitch.to_string(), "name": name }));
            }
            return;
        }
        if let Some(kind) = rename.control {
            // An empty name gives the usual one back.
            let key = crate::editor::LaneShows::Control(kind).arg();
            let current = self.session.project().track(rename.track).map(|t| t.props.control_names.get(&key).cloned());
            if keep && current.is_some_and(|current| current.as_deref().unwrap_or_default() != name) {
                self.session.view_mut().selection.tracks = [rename.track].into();
                self.act("track.name_controller", json!({ "control": key, "name": name }));
            }
            return;
        }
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
    pub(super) fn rename_input(&mut self, events: &[egui::Event]) {
        for event in events {
            let Some(rename) = &mut self.rename else { return };
            // Tab goes on to the next row of a drum map.
            if let (Some(pitch), egui::Event::Key { key: egui::Key::Tab, pressed: true, .. }) = (rename.drum, event) {
                let next = self.row_after(pitch);
                self.finish_rename(true);
                if let Some(next) = next {
                    self.start_row_rename(next);
                }
                continue;
            }
            match rename.text.feed(event) {
                Typed::Enter => self.finish_rename(true),
                Typed::Escape => self.finish_rename(false),
                Typed::Edited | Typed::Nothing => {}
            }
        }
    }

    pub(super) fn escape(&mut self) {
        // While the button is down it is a gesture of the place the press is on.
        if self.hand.holding() {
            self.does(crate::gestures::Kind::Escape);
        } else if self.stepping() {
            return self.toggle_step();
        }
        if self.close_fx_list()
            || self.inspector.held.take().is_some()
            || self.track_list.held.take().is_some()
            || self.input_menu.take().is_some()
            || self.cancel_section_drag()
        {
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

    pub(super) fn keys(&mut self, ctx: &egui::Context) {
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
        } else if self.top.signature.is_some() {
            self.held.clear();
            self.tool_down = None;
            self.signature_input(&events);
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
        } else if self.editor.typing.is_some() {
            self.held.clear();
            self.tool_down = None;
            self.control_value_input(&events);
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
                if self.step_key(key, modifiers.is_none()) {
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
                    // An action bound with less than it needs asks for the rest, as the
                    // menu does (REAPER's ⌘J asks for a time).
                    None => match self
                        .entry_of(&id)
                        .filter(|e| e.params.iter().any(|p| p.default.is_none() && args.get(p.name).is_none()))
                    {
                        Some(entry) => self.run_or_ask(entry, args),
                        None => self.run_command(&id, args),
                    },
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
    pub(super) fn zoom_step(&mut self, step: f64, tracks: bool) {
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
}

impl App {
    /// `cursor.step`: the playhead a grid line or a point on, as often as `steps` says, and
    /// with `extend` the range from where it stood: an end of the range on the playhead
    /// moves, else a range is drawn from there.
    fn step_cursor(&mut self, args: &Value) {
        let steps = args.get("steps").and_then(Value::as_f64).unwrap_or(1.0);
        let by = args.get("by").and_then(Value::as_str).unwrap_or("grid");
        let extend = args.get("extend").and_then(Value::as_bool).unwrap_or(false);
        let from = self.cursor();
        let to = match by {
            "pixel" => from + steps / self.pps,
            "grid" => {
                let (grid, tempo) = (self.snap_grid(), self.tempo());
                let (dir, mut at) = (steps.signum(), from);
                for _ in 0..steps.abs().round() as usize {
                    let secs = grid * 60.0 / tempo.bpm_at(tempo.beat_at(at.max(0.0)));
                    // Off the grid, the first step lands on the line in that direction.
                    let mut next = self.place_on(at + dir * secs * 0.6, true, grid);
                    if (next - at) * dir < 1e-6 {
                        next = self.place_on(at + dir * secs, true, grid);
                    }
                    at = next;
                }
                at
            }
            other => return self.message = format!("cursor.step goes by grid or pixel, not \"{other}\""),
        }
        .max(0.0);
        if extend {
            let anchor = match self.session.view().range {
                Some((start, end)) if (end - from).abs() < 1e-6 => start,
                Some((start, end)) if (start - from).abs() < 1e-6 => end,
                _ => from,
            };
            match (to - anchor).abs() < 1e-6 {
                true if self.session.view().range.is_some() => self.act("range.clear", Value::Null),
                true => {}
                false => self.act("range.set", json!({ "start": to.min(anchor), "end": to.max(anchor) })),
            }
        }
        self.act("cursor.set", json!({ "seconds": to }));
    }
}
