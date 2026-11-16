//! The scenarios of `spikes/SCENARIOS.md`, played through the window the way a user
//! would: pointer and keys, no model calls. Every step writes a picture to
//! `target/tmp/scenarios/<scenario>/<nn>-<what>.png` and a line to `steps.txt` beside it
//! (the gestures it took, and what plays), and asserts what plays with `eval_row`.
//! `SCENARIOS-RESULT.md` is written from those.

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::{LazyRenderer, TestRenderer};
use moody_comps_spike::audio::{BAR, Bank, RATE, WORDS};
use moody_comps_spike::model::*;
use moody_comps_spike::rec::Take;
use moody_comps_spike::ui::{App, Tool};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

const NONE: Modifiers = Modifiers::NONE;
const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };
const SHIFT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: false };
const CMD: Modifiers = Modifiers { alt: false, ctrl: false, shift: false, mac_cmd: true, command: true };
const CTRL_CMD: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: true, command: true };
const ALT_CMD: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: true, command: true };

/// Bar 1 is four seconds in: two bars of count-in, so that "bar 0.5" exists.
const ORIGIN: f64 = 4.0;

/// The time of a bar, seconds: bar 1 is the origin, bar 5.5 is half way through bar 5.
fn bar(b: f64) -> f64 {
    ORIGIN + (b - 1.0) * BAR
}

struct Rig {
    ctx: egui::Context,
    app: App,
    time: f64,
    renderer: LazyRenderer,
    output: egui::FullOutput,
    dir: PathBuf,
    steps: usize,
    /// What was done since the last step, one entry per gesture.
    gestures: Vec<String>,
    log: String,
}

impl Rig {
    fn new(scenario: &str, tracks: Vec<Track>, bank: Bank, pps: f64) -> Self {
        let proj = Project { tracks, source_lens: bank.lens(), next_id: 1000 };
        let mut app = App::new(proj, Arc::new(bank));
        app.mute = true;
        app.origin = ORIGIN;
        app.pps = pps;
        app.playhead = 0.0;
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("scenarios").join(scenario);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut rig = Self {
            ctx: egui::Context::default(),
            app,
            time: 0.0,
            renderer: LazyRenderer::default(),
            output: Default::default(),
            dir,
            steps: 0,
            gestures: Vec::new(),
            log: String::new(),
        };
        rig.frame(vec![], NONE);
        rig
    }

    fn frame(&mut self, mut events: Vec<Event>, modifiers: Modifiers) {
        events.insert(0, Event::ModifiersChanged(modifiers));
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0))),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.0);
        self.time += 1.0 / 60.0;
        let app = &mut self.app;
        let mut output = self.ctx.run_ui(input, |ui| app.frame(ui));
        self.renderer.handle_delta(&mut output.textures_delta);
        self.output = output;
    }

    fn button(&mut self, p: Pos2, pressed: bool, mods: Modifiers) {
        self.frame(vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: mods }], mods);
    }

    fn settle(&mut self) {
        // Later clicks must not count as a double click on this one.
        self.time += 1.0;
        self.frame(vec![], NONE);
    }

    // ---- the gestures: each is one thing a hand does, and is counted ----------------------

    fn click(&mut self, p: Pos2, what: &str) {
        self.gestures.push(format!("click {what}"));
        self.frame(vec![Event::PointerMoved(p)], NONE);
        self.button(p, true, NONE);
        self.button(p, false, NONE);
        self.settle();
    }

    fn double_click(&mut self, p: Pos2, what: &str) {
        self.gestures.push(format!("double-click {what}"));
        self.frame(vec![Event::PointerMoved(p)], NONE);
        self.button(p, true, NONE);
        self.button(p, false, NONE);
        self.button(p, true, NONE);
        self.button(p, false, NONE);
        self.settle();
    }

    fn drag(&mut self, a: Pos2, b: Pos2, mods: Modifiers, what: &str) {
        let with = match (mods.ctrl, mods.alt, mods.command) {
            (true, _, true) => "ctrl-cmd-drag",
            (true, _, false) => "ctrl-drag",
            (_, true, true) => "alt-cmd-drag",
            (_, true, false) => "alt-drag",
            (_, _, true) => "cmd-drag",
            _ => "drag",
        };
        self.gestures.push(format!("{with} {what}"));
        self.frame(vec![Event::PointerMoved(a)], mods);
        self.frame(vec![], mods);
        self.button(a, true, mods);
        for n in 1..=4 {
            self.frame(vec![Event::PointerMoved(a + (b - a) * (n as f32 / 4.0))], mods);
        }
        self.button(b, false, mods);
        self.settle();
    }

    fn key(&mut self, key: Key, mods: Modifiers, what: &str) {
        self.gestures.push(format!("key {what}"));
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods }], mods);
        self.frame(vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: mods }], mods);
    }

    /// A zoom or scroll of the view: one gesture, done here by setting the camera.
    fn view(&mut self, pps: f64, from_bar: f64, what: &str) {
        self.gestures.push(format!("zoom {what}"));
        self.app.pps = pps;
        self.app.scroll_t = bar(from_bar).max(0.0);
        self.frame(vec![], NONE);
        self.frame(vec![], NONE);
    }

    fn playhead(&mut self, b: f64) {
        let p = pos2(self.app.layout.x(bar(b)), self.app.layout.lanes.top() - 12.0);
        self.click(p, &format!("the ruler at bar {b}"));
        assert!((self.app.playhead - bar(b)).abs() < 1e-6, "the playhead is at {} s, not at bar {b}", self.app.playhead);
    }

    // ---- where things are -------------------------------------------------------------------

    /// The point at bar `b`, `part` of the way down the items of `track`.
    fn at(&self, track: usize, b: f64, part: f32) -> Pos2 {
        let l = &self.app.layout;
        let (y0, y1) = l.track_y(track);
        pos2(l.x(bar(b)), y0 + (y1 - y0) * part)
    }

    /// The point at bar `b` in the middle of take row `k` under `track`.
    fn take(&self, track: usize, k: usize, b: f64) -> Pos2 {
        let l = &self.app.layout;
        let (y0, y1) = l.take_y(track, k);
        pos2(l.x(bar(b)), (y0 + y1) / 2.0)
    }

    /// The comp of `track` that is at bar `b`.
    fn comp_at(&self, track: usize, b: f64) -> &Item {
        let t = bar(b);
        self.app.proj.tracks[track]
            .items
            .iter()
            .find(|i| i.comp().is_some() && i.start <= t && t < i.end())
            .expect("no comp there")
    }

    /// The row of the take called `name` in the comp at bar `b`.
    fn row(&self, track: usize, b: f64, name: &str) -> usize {
        let c = self.comp_at(track, b).comp().unwrap();
        c.takes
            .iter()
            .position(|t| t.name == name)
            .unwrap_or_else(|| panic!("no {name} in {:?}", c.takes.iter().map(|t| &t.name).collect::<Vec<_>>()))
    }

    // ---- what plays -------------------------------------------------------------------------

    /// The name of what a span comes from: its take's, or the plain item's.
    fn name_of(&self, track: usize, s: &Span) -> String {
        let item = self.app.proj.item(track, s.item).unwrap();
        match (item.comp(), s.take) {
            (Some(c), Some(take)) => c.take(take).map_or("?".into(), |t| t.name.clone()),
            _ => item.name.clone(),
        }
    }

    /// What is heard on `track` at bar `b`: the name of the loudest thing playing there.
    fn heard(&self, track: usize, b: f64) -> String {
        let t = bar(b);
        let spans = eval_row(&self.app.proj.tracks[track].items);
        let loudest =
            spans.iter().filter(|s| !s.muted && s.out_start <= t && t < s.out_end).max_by(|a, b| a.amp(t).total_cmp(&b.amp(t)));
        loudest.map_or("silence".into(), |s| self.name_of(track, s))
    }

    /// Everything `track` plays, in bars: "Take 1 1-5 | Take 3 5-7 | ...".
    fn plays(&self, track: usize) -> String {
        let mut spans: Vec<Span> = eval_row(&self.app.proj.tracks[track].items).into_iter().filter(|s| !s.muted).collect();
        spans.sort_by(|a, b| a.out_start.total_cmp(&b.out_start));
        let mut parts: Vec<(String, f64, f64)> = Vec::new();
        for s in &spans {
            let name = self.name_of(track, s);
            match parts.last_mut() {
                Some(last) if last.0 == name && s.out_start <= last.2 + 0.03 => last.2 = last.2.max(s.out_end),
                _ => parts.push((name, s.out_start, s.out_end)),
            }
        }
        let in_bars = |t: f64| {
            let b = (((t - ORIGIN) / BAR + 1.0) * 40.0).round() / 40.0;
            format!("{b}")
        };
        parts.iter().map(|(n, a, b)| format!("{n} {}-{}", in_bars(*a), in_bars(*b))).collect::<Vec<_>>().join(" | ")
    }

    // ---- the storyboard ---------------------------------------------------------------------

    /// Ends a step: a picture of the tracks, and a line in the log with the gestures the
    /// step took and what the first track plays now.
    fn step(&mut self, name: &str) {
        self.frame(vec![], NONE);
        self.frame(vec![], NONE);
        assert_eq!(self.app.proj.check(), Ok(()), "after {name}");
        self.steps += 1;
        let image = self.renderer.render(&self.ctx, &self.output).expect("the frame could not be rendered");
        let l = &self.app.layout;
        let bottom = l.rows.last().map_or(400.0, |(top, takes)| top + 96.0 + *takes as f32 * 58.0 + 10.0).min(840.0);
        let image = image::imageops::crop_imm(&image, 0, 0, 1440, bottom as u32).to_image();
        let path = self.dir.join(format!("{:02}-{name}.png", self.steps));
        image.save(&path).unwrap();
        let n = self.gestures.len();
        writeln!(
            self.log,
            "{:02} {name}\n   {n} gesture{}: {}\n   plays: {}\n   note: {}\n",
            self.steps,
            if n == 1 { "" } else { "s" },
            self.gestures.join("; "),
            self.plays(0),
            self.app.note
        )
        .unwrap();
        self.gestures.clear();
        std::fs::write(self.dir.join("steps.txt"), &self.log).unwrap();
    }

    fn texts(&self) -> Vec<String> {
        fn collect(shape: &egui::Shape, found: &mut Vec<String>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, found)),
                egui::Shape::Text(text) => found.push(text.galley.text().to_string()),
                _ => {}
            }
        }
        let mut found = Vec::new();
        self.output.shapes.iter().for_each(|c| collect(&c.shape, &mut found));
        found
    }

    fn arm(&self, track: usize) -> Pos2 {
        self.app.layout.arm_rect(track).center()
    }

    fn takes(&self, track: usize, b: f64) -> Vec<String> {
        self.comp_at(track, b).comp().unwrap().takes.iter().map(|t| t.name.clone()).collect()
    }
}

/// A recording from bar `from` to bar `to`, the playhead way: shift-R at both ends.
fn record_free(rig: &mut Rig, from: f64, to: f64) {
    rig.playhead(from);
    rig.key(Key::R, SHIFT, "shift-R (start recording)");
    rig.playhead(to);
    rig.key(Key::R, SHIFT, "shift-R (stop)");
}

/// The locators at bars `from` and `to`.
fn locators(rig: &mut Rig, from: f64, to: f64) {
    rig.playhead(from);
    rig.key(Key::OpenBracket, SHIFT, "shift-[ (left locator)");
    rig.playhead(to);
    rig.key(Key::CloseBracket, SHIFT, "shift-] (right locator)");
    assert_eq!((rig.app.left, rig.app.right), (bar(from), bar(to)));
}

#[test]
fn guitar_a_long_take_and_overdubs() {
    let mut rig = Rig::new("guitar", vec![Track { name: "Guitar".into(), items: Vec::new() }], Bank::synthetic(48.0), 32.0);
    rig.step("empty");

    // ---- G1. Fix mistakes with punches -----------------------------------------------------
    // 1. The whole part, bars 1 to 16.
    record_free(&mut rig, 1.0, 17.0);
    assert_eq!(rig.plays(0), "rec 1-17");
    assert!(rig.app.proj.tracks[0].items[0].comp().is_none(), "one recording is a plain item");
    rig.step("G1-1-the-whole-part");

    // 2. Locators at bars 5-6, punch on, record; and again.
    locators(&mut rig, 5.0, 7.0);
    rig.key(Key::P, NONE, "P (punch on)");
    rig.key(Key::R, NONE, "R (record)");
    assert_eq!(rig.takes(0, 2.0), ["Take 1", "Take 2"]);
    assert_eq!(rig.plays(0), "Take 1 1-5 | Take 2 5-7 | Take 1 7-17");
    rig.step("G1-2a-first-punch");
    rig.key(Key::R, NONE, "R (record)");
    assert_eq!(rig.plays(0), "Take 1 1-5 | Take 3 5-7 | Take 1 7-17");
    rig.step("G1-2b-second-punch");

    // 3. A fix at bars 11-12.
    locators(&mut rig, 11.0, 13.0);
    rig.key(Key::R, NONE, "R (record)");
    rig.step("G1-3-fix-at-11");

    // 4. What plays: the long take, the last punch at 5-6, the fix at 11-12.
    assert_eq!(rig.plays(0), "Take 1 1-5 | Take 3 5-7 | Take 1 7-11 | Take 4 11-13 | Take 1 13-17");

    // 5. The first attempt at 5-6 was better: back to it.
    let k = rig.row(0, 2.0, "Take 2");
    rig.double_click(rig.take(0, k, 6.0), "Take 2 in its row");
    assert_eq!(rig.plays(0), "Take 1 1-5 | Take 2 5-7 | Take 1 7-11 | Take 4 11-13 | Take 1 13-17");
    rig.step("G1-5-back-to-the-first-attempt");

    // ---- G2. Change the locators afterwards ------------------------------------------------
    // 1. Wider: 4.5 to 7 (to the end of bar 7).
    locators(&mut rig, 4.5, 8.0);
    rig.key(Key::R, NONE, "R (record)");
    assert_eq!(rig.plays(0), "Take 1 1-4.5 | Take 5 4.5-8 | Take 1 8-11 | Take 4 11-13 | Take 1 13-17");
    rig.step("G2-1-wider-punch");

    // 2. Narrower: 5.25 to 5.75.
    locators(&mut rig, 5.25, 5.75);
    rig.key(Key::R, NONE, "R (record)");
    assert_eq!(
        rig.plays(0),
        "Take 1 1-4.5 | Take 5 4.5-5.25 | Take 6 5.25-5.75 | Take 5 5.75-8 | Take 1 8-11 | Take 4 11-13 | Take 1 13-17"
    );
    rig.step("G2-2-narrower-punch");

    // 3. The earlier attempts at 5-6 (Take 2, Take 3) are still rows. A double click on
    //    one switches the stretch it is under, which is Take 5's from 5.75 to 8, not the
    //    attempt's own two bars.
    let k = rig.row(0, 2.0, "Take 3");
    rig.double_click(rig.take(0, k, 6.5), "Take 3 in its row");
    assert_eq!(
        rig.plays(0),
        "Take 1 1-4.5 | Take 5 4.5-5.25 | Take 6 5.25-5.75 | Take 3 5.75-7 | Take 1 7-11 | Take 4 11-13 | Take 1 13-17"
    );
    rig.step("G2-3a-double-click-an-earlier-attempt");
    rig.key(Key::Z, CMD, "cmd-Z (undo)");
    //    A swipe over its two bars brings the whole attempt back, over the newer ones.
    rig.key(Key::Num4, NONE, "4 (Comp tool)");
    rig.drag(rig.take(0, k, 5.0), rig.take(0, k, 7.0), NONE, "along Take 3 from bar 5 to 7 (swipe)");
    assert_eq!(rig.plays(0), "Take 1 1-4.5 | Take 5 4.5-5 | Take 3 5-7 | Take 5 7-8 | Take 1 8-11 | Take 4 11-13 | Take 1 13-17");
    rig.step("G2-3b-swipe-an-earlier-attempt");
    rig.key(Key::Z, CMD, "cmd-Z (undo)");
    rig.key(Key::Num1, NONE, "1 (Select tool)");

    // 4. The newest attempt (Take 6, from 5.25) should take over a little earlier. Dragging
    //    the transition does it in the choice, but the punch has no audio before 5.25, so
    //    Take 5 carries on and nothing is heard to change.
    rig.drag(rig.at(0, 5.25, 0.7), rig.at(0, 5.0, 0.7), NONE, "the transition at 5.25 to 5");
    assert_eq!(rig.heard(0, 5.1), "Take 5");
    assert_eq!(rig.comp_at(0, 2.0).comp().unwrap().fills().len(), 1, "a fill point where Take 6 really starts");
    rig.step("G2-4a-transition-moved-earlier-nothing-heard");
    //    The punch's item has to be pulled out too: its source has what was played before
    //    the punch-in.
    let k = rig.row(0, 2.0, "Take 6");
    rig.drag(
        rig.take(0, k, 5.25) + vec2(3.0, 0.0),
        rig.take(0, k, 5.0) + vec2(3.0, 0.0),
        NONE,
        "the left edge of Take 6's item to bar 5",
    );
    assert_eq!(
        rig.plays(0),
        "Take 1 1-4.5 | Take 5 4.5-5 | Take 6 5-5.75 | Take 5 5.75-8 | Take 1 8-11 | Take 4 11-13 | Take 1 13-17"
    );
    rig.step("G2-4b-item-pulled-out-now-heard");

    // ---- G3. The part as a whole -----------------------------------------------------------
    // 1. The whole part, all its attempts with it, one bar later.
    let before = rig.comp_at(0, 2.0).clone();
    rig.drag(rig.at(0, 2.0, 0.6), rig.at(0, 3.0, 0.6), NONE, "the comp by its body, one bar later");
    let after = rig.comp_at(0, 3.0).clone();
    assert_eq!((after.start, &after.content), (before.start + BAR, &before.content), "only its start changed");
    assert_eq!(
        rig.plays(0),
        "Take 1 2-5.5 | Take 5 5.5-6 | Take 6 6-6.75 | Take 5 6.75-9 | Take 1 9-12 | Take 4 12-14 | Take 1 14-18"
    );
    rig.step("G3-1-moved-one-bar-later");

    // 2. Bars 5-8, as they sound, copied to 13-16: split at 5 and at 9, alt-drag the piece.
    rig.key(Key::Num2, NONE, "2 (Split tool)");
    rig.click(rig.at(0, 5.0, 0.6), "the comp at bar 5");
    rig.click(rig.at(0, 9.0, 0.6), "the comp at bar 9");
    rig.key(Key::Num1, NONE, "1 (Select tool)");
    rig.step("G3-2a-split-at-5-and-9");
    rig.drag(rig.at(0, 7.5, 0.6), rig.at(0, 15.5, 0.6), ALT, "the piece from 5 to 9 by its body, eight bars later (copy)");
    let bounds: Vec<(f64, f64)> = {
        let mut b: Vec<(f64, f64)> = rig.app.proj.tracks[0]
            .items
            .iter()
            .map(|i| ((i.start - ORIGIN) / BAR + 1.0, (i.end() - ORIGIN) / BAR + 1.0))
            .collect();
        b.sort_by(|x, y| x.0.total_cmp(&y.0));
        b
    };
    assert_eq!(bounds, [(2.0, 5.0), (5.0, 9.0), (9.0, 13.0), (13.0, 17.0), (17.0, 18.0)], "five items on the row now");
    // The pieces that hold nothing but the long take are no comps any more: one take is
    // a plain item, named as the recording was.
    let kinds: Vec<bool> = {
        let mut items: Vec<&Item> = rig.app.proj.tracks[0].items.iter().collect();
        items.sort_by(|a, b| a.start.total_cmp(&b.start));
        items.iter().map(|i| i.comp().is_some()).collect()
    };
    assert_eq!(kinds, [false, true, true, true, false]);
    for b in [5.2, 5.7, 6.3, 7.0, 8.5] {
        assert_eq!(rig.heard(0, b + 8.0), rig.heard(0, b), "bar {b} and its copy");
    }
    assert_eq!(
        rig.plays(0),
        "rec 2-5 | Take 1 5-5.5 | Take 5 5.5-6 | Take 6 6-6.75 | Take 5 6.75-9 | Take 1 9-12 | Take 4 12-13 | Take 1 13-13.5 | Take 5 13.5-14 | Take 6 14-14.75 | Take 5 14.75-17 | rec 17-18"
    );
    rig.step("G3-2b-copied-to-13");

    // 3. One punch was played late: slip it a few milliseconds against the long take. The
    //    fix at 12 is in the third comp now; open it, zoom in, ctrl-drag its item.
    rig.double_click(rig.at(0, 10.0, 0.6), "the comp from 9 to 13 (open it)");
    let k = rig.row(0, 10.0, "Take 4");
    let was = rig.comp_at(0, 10.0).comp().unwrap().clone();
    rig.view(400.0, 11.5, "in on bar 12");
    rig.drag(
        rig.take(0, k, 12.5),
        rig.take(0, k, 12.5) - vec2(4.0, 0.0),
        CTRL_CMD,
        "Take 4's item 4 points earlier (slip, no snap)",
    );
    let now = rig.comp_at(0, 10.0).comp().unwrap().clone();
    let (x, y) = (&was.takes[k].items[0], &now.takes[k].items[0]);
    assert!(
        (y.offset - x.offset - 0.01).abs() < 1e-6 && y.start == x.start && y.len == x.len,
        "10 ms earlier, edges where they were"
    );
    assert_eq!(now.transitions, was.transitions);
    assert_eq!(now.takes[0], was.takes[0], "the long take is untouched");
    rig.step("G3-3-punch-slipped-10ms");
    rig.view(32.0, -1.0, "out again");
    rig.step("G3-end");
}

/// When word `n` (from 0) of the line that starts at bar `line` starts and ends, in bars.
fn word(line: f64, n: usize) -> (f64, f64) {
    let (at, len) = WORDS[n];
    (line + at / BAR, line + (at + len) / BAR)
}

#[test]
fn vocals_a_chaotic_session_sorted_out_at_home() {
    let bank = Bank::vocal(60.0);
    let double = Item::audio(1, "Double", 7, bar(1.0), 8.0 * BAR, bar(1.0));
    let tracks = vec![Track { name: "Vocal".into(), items: Vec::new() }, Track { name: "Double".into(), items: vec![double] }];
    let mut rig = Rig::new("vocals", tracks, bank, 48.0);
    rig.step("the-double-only");

    // ---- V1. The session: no locators, recording starts where the playhead is ---------------
    record_free(&mut rig, 1.0, 9.0);
    assert_eq!(rig.plays(0), "rec 1-9");
    rig.step("V1-1-the-verse");
    record_free(&mut rig, 0.5, 9.0);
    assert_eq!(rig.plays(0), "Take 2 0.5-9");
    rig.step("V1-2-again-from-earlier");
    record_free(&mut rig, 3.0, 11.0);
    assert_eq!(rig.plays(0), "Take 2 0.5-3 | Take 3 3-11");
    rig.step("V1-3-a-third-from-bar-3");
    record_free(&mut rig, 5.0, 7.0);
    rig.step("V1-4a-one-line-again");
    record_free(&mut rig, 5.0, 7.0);
    // 5. What is heard: the newest wherever there is one. Five rows show what there is.
    assert_eq!(rig.plays(0), "Take 2 0.5-3 | Take 3 3-5 | Take 5 5-7 | Take 3 7-11");
    assert_eq!(rig.takes(0, 2.0), ["Take 1", "Take 2", "Take 3", "Take 4", "Take 5"]);
    rig.step("V1-4b-and-again");

    // ---- V2. Choose ------------------------------------------------------------------------
    // 1. Each attempt of the line at bars 1-2 on its own. There is no audition: the only
    //    way to hear a take is to choose it. Take 1, then back to Take 2, then Take 1.
    rig.key(Key::Num4, NONE, "4 (Comp tool)");
    rig.click(rig.take(0, 0, 1.5), "Take 1 in its row at bar 1.5");
    assert_eq!(rig.plays(0), "Take 2 0.5-1 | Take 1 1-3 | Take 3 3-5 | Take 5 5-7 | Take 3 7-11");
    rig.step("V2-1a-hear-take-1-by-choosing-it");
    rig.click(rig.take(0, 1, 1.5), "Take 2 in its row at bar 1.5");
    assert_eq!(rig.heard(0, 1.5), "Take 2");
    rig.click(rig.take(0, 0, 1.5), "Take 1 in its row at bar 1.5");
    rig.step("V2-1b-and-take-2-and-back");

    // 2. The best for each line: 1-2 Take 1 (done), 3-4 Take 2, 5-6 Take 4, 7-8 Take 3 (as it is).
    rig.drag(rig.take(0, 1, 3.0), rig.take(0, 1, 5.0), NONE, "along Take 2 from bar 3 to 5 (swipe)");
    rig.click(rig.take(0, 3, 6.0), "Take 4 in its row at bar 6");
    assert_eq!(rig.plays(0), "Take 2 0.5-1 | Take 1 1-3 | Take 2 3-5 | Take 4 5-7 | Take 3 7-11");
    rig.step("V2-2-a-take-for-each-line");

    // 3. In the line at 3-4, the third word from Take 3: cut between two words.
    let (from, to) = (word(3.0, 2).0 - 0.05, word(3.0, 2).1 + 0.05);
    rig.drag(rig.take(0, 2, from), rig.take(0, 2, to), CMD, "along Take 3 over the third word of the line (swipe, no snap)");
    assert_eq!(
        (rig.heard(0, from + 0.1), rig.heard(0, from - 0.02), rig.heard(0, to + 0.02)),
        ("Take 3".into(), "Take 2".into(), "Take 2".into())
    );
    rig.step("V2-3-one-word-from-another-take");

    // 4. A crossfade on one of those cuts, and the other a little earlier.
    rig.key(Key::Num1, NONE, "1 (Select tool)");
    let c = rig.comp_at(0, 2.0).clone();
    let cuts: Vec<usize> = (0..c.comp().unwrap().transitions.len())
        .filter(|i| (c.from_content(c.comp().unwrap().transitions[*i].at) - bar((from + to) / 2.0)).abs() < 1.0)
        .collect();
    assert_eq!(cuts.len(), 2);
    rig.drag(
        rig.at(0, from, 0.7),
        rig.at(0, from, 0.7) + vec2(4.0, 0.0),
        ALT_CMD,
        "the cut before the word, 4 points (crossfade)",
    );
    rig.drag(rig.at(0, to, 0.7), rig.at(0, to, 0.7) - vec2(3.0, 0.0), CMD, "the cut after the word, 3 points earlier");
    let now = rig.comp_at(0, 2.0).comp().unwrap().clone();
    let was = c.comp().unwrap();
    assert!(now.transitions[cuts[0]].fade > 0.15 && now.transitions[cuts[0]].at == was.transitions[cuts[0]].at);
    assert!((was.transitions[cuts[1]].at - now.transitions[cuts[1]].at - 3.0 / 48.0).abs() < 1e-6);
    assert_eq!(now.takes, was.takes, "no audio moved");
    rig.step("V2-4-a-crossfade-and-a-cut-moved");

    // ---- V3. Timing ------------------------------------------------------------------------
    // 1. The second word of the line at 5-6 (Take 4) is early: 60 ms later, neighbours
    //    left alone. It has to be cut out of its take first.
    rig.view(130.0, 4.6, "in on bars 5 and 6");
    let k = 3;
    let (w0, w1) = word(5.0, 1);
    let (cut_a, cut_b) = (5.0 + 0.75 / BAR, 5.0 + 1.375 / BAR);
    rig.key(Key::Num2, NONE, "2 (Split tool)");
    rig.click(rig.take(0, k, cut_a), "Take 4's item before the word");
    rig.click(rig.take(0, k, cut_b), "Take 4's item after the word");
    rig.key(Key::Num1, NONE, "1 (Select tool)");
    assert_eq!(rig.comp_at(0, 2.0).comp().unwrap().takes[k].items.len(), 3);
    let transitions = rig.comp_at(0, 2.0).comp().unwrap().transitions.len();
    rig.step("V3-1a-the-word-cut-out");
    let mid = (w0 + w1) / 2.0;
    rig.drag(rig.take(0, k, mid), rig.take(0, k, mid) + vec2(8.0, 0.0), CMD, "the word 8 points later (no snap)");
    let c = rig.comp_at(0, 2.0).comp().unwrap().clone();
    let pieces: Vec<(f64, f64)> = {
        let it = rig.comp_at(0, 2.0);
        let mut p: Vec<(f64, f64)> = c.takes[k]
            .items
            .iter()
            .map(|i| ((it.from_content(i.start) - ORIGIN) / BAR + 1.0, (it.from_content(i.end()) - ORIGIN) / BAR + 1.0))
            .collect();
        p.sort_by(|a, b| a.0.total_cmp(&b.0));
        p
    };
    let moved = 8.0 / 130.0 / BAR;
    assert!(
        (pieces[1].0 - (cut_a + moved)).abs() < 1e-6 && pieces[0] == (5.0, cut_a) && (pieces[2].0 - cut_b).abs() < 1e-9,
        "the word moved, its neighbours did not: {pieces:?}"
    );
    // What the move left behind is a gap in Take 4's stretch, and a gap is filled: for
    // those 60 ms the take chosen before this stretch is heard, and since the drag ended
    // that is two new transitions.
    assert_eq!(rig.heard(0, cut_a + moved / 2.0), "Take 2");
    assert_eq!(c.transitions.len(), transitions + 2);
    // (The fill at bar 1, left by a click in V2, is not this drag's: it stays worked out.)
    assert_eq!(c.fills().len(), 1);
    rig.step("V3-1b-the-word-moved-later");

    // 2. It ends too soon: stretch it by its end, 80 ms longer.
    let end = pieces[1].1;
    //    Its right edge now lies under the next piece of the take, which it overlaps, and an
    //    alt-drag there takes hold of that piece's left edge instead. The Stretch tool,
    //    dragged in the word's right half, is what reaches it.
    assert!(
        matches!(rig.app.hit(rig.take(0, k, end) - vec2(3.0, 0.0)), moody_comps_spike::ui::Hit::TakeItem { id, .. } if id != c.takes[k].items.iter().find(|i| i.start > c.takes[k].items.iter().map(|i| i.start).fold(f64::INFINITY, f64::min) && i.len < 1.0).unwrap().id)
    );
    rig.key(Key::Num3, NONE, "3 (Stretch tool)");
    rig.drag(
        rig.take(0, k, end) - vec2(14.0, 0.0),
        rig.take(0, k, end) - vec2(4.0, 0.0),
        CMD,
        "the word, in its right half, 10 points later (stretch, no snap)",
    );
    rig.key(Key::Num1, NONE, "1 (Select tool)");
    let c2 = rig.comp_at(0, 2.0).comp().unwrap().clone();
    let piece = c2.takes[k].items.iter().find(|i| i.rate < 1.0).expect("one piece is stretched");
    assert!((piece.len - (cut_b - cut_a) * BAR - 10.0 / 130.0).abs() < 1e-6);
    // 3. The cuts and the neighbours: the transitions are where they were, the neighbours
    //    are untouched, and the word now overlaps the next piece of its own take, which is
    //    a crossfade between the two.
    assert_eq!(c2.transitions, c.transitions);
    assert_eq!(c2.takes[k].items.iter().filter(|i| i.rate == 1.0).count(), 2);
    rig.step("V3-2-the-word-stretched");

    // ---- V4. Levels ------------------------------------------------------------------------
    // 1. The rest of the line into words (two more cuts), one word down, another up.
    rig.key(Key::Num2, NONE, "2 (Split tool)");
    rig.click(rig.take(0, k, 5.0 + 2.2 / BAR), "Take 4's item between the third and fourth word");
    rig.click(rig.take(0, k, 5.0 + 2.875 / BAR), "Take 4's item between the fourth and fifth word");
    rig.key(Key::Num1, NONE, "1 (Select tool)");
    assert_eq!(rig.comp_at(0, 2.0).comp().unwrap().takes[k].items.len(), 5);
    let third = (word(5.0, 2).0 + word(5.0, 2).1) / 2.0;
    let fourth = (word(5.0, 3).0 + word(5.0, 3).1) / 2.0;
    rig.click(rig.take(0, k, third), "the third word");
    rig.key(Key::Minus, NONE, "- (2 dB down)");
    rig.key(Key::Minus, NONE, "- (2 dB down)");
    rig.click(rig.take(0, k, fourth), "the fourth word");
    rig.key(Key::Equals, NONE, "= (2 dB up)");
    let gains: Vec<f32> = {
        let mut items = rig.comp_at(0, 2.0).comp().unwrap().takes[k].items.clone();
        items.sort_by(|a, b| a.start.total_cmp(&b.start));
        items.iter().map(|i| (20.0 * i.gain.log10()).round()).collect()
    };
    assert_eq!(gains, [0.0, 0.0, -4.0, 2.0, 0.0]);
    rig.step("V4-1-words-levelled");

    // 2. The second word was moved and stretched; level it too, then change your mind and
    //    take that word from Take 5. A double click would switch the stretch it is in,
    //    which runs to the end of the line; a swipe over the word is what does it.
    rig.click(rig.take(0, k, mid + 0.02), "the second word");
    rig.key(Key::Minus, NONE, "- (2 dB down)");
    rig.key(Key::Num4, NONE, "4 (Comp tool)");
    rig.drag(rig.take(0, 4, w0 - 0.03), rig.take(0, 4, w1 + 0.06), CMD, "along Take 5 over the second word (swipe, no snap)");
    assert_eq!(rig.heard(0, mid), "Take 5");
    let spans = eval_row(&rig.app.proj.tracks[0].items);
    let t = bar(mid);
    let s = spans.iter().find(|s| s.out_start <= t && t < s.out_end && rig.name_of(0, s) == "Take 5").unwrap();
    assert!(
        (s.gain - 1.0).abs() < 1e-6 && (s.rate - 1.0).abs() < 1e-9 && (s.src_at(t) - t).abs() < 1e-6,
        "Take 5's word at Take 5's level, speed and time"
    );
    // The level, the move and the stretch stay behind, on Take 4's piece, unheard.
    let left = rig.comp_at(0, 2.0).comp().unwrap().takes[k].items.iter().find(|i| i.rate < 1.0).unwrap().gain;
    assert!((20.0 * left.log10() + 2.0).abs() < 0.01);
    rig.step("V4-2-another-take-for-the-levelled-word");
    rig.key(Key::Num1, NONE, "1 (Select tool)");

    // ---- V5. Afterwards --------------------------------------------------------------------
    rig.view(24.0, -1.0, "out, to see bars 1 to 25");
    // 1. The whole comped verse half a bar later.
    let before = rig.comp_at(0, 2.0).clone();
    let plays = rig.plays(0);
    rig.drag(rig.at(0, 8.5, 0.6), rig.at(0, 9.0, 0.6), NONE, "the comp by its body, half a bar later");
    let after = rig.comp_at(0, 2.5).clone();
    assert_eq!((after.start, &after.content), (before.start + BAR / 2.0, &before.content));
    assert_ne!(rig.plays(0), plays);
    rig.step("V5-1-half-a-bar-later");

    // 2. A copy at bars 17-24, and one choice changed in the copy only.
    rig.drag(rig.at(0, 9.0, 0.6), rig.at(0, 25.0, 0.6), ALT, "the comp by its body, sixteen bars later (copy)");
    assert_eq!(rig.app.proj.tracks[0].items.len(), 2);
    let copy = rig.comp_at(0, 20.0).clone();
    assert_eq!(copy.start, after.start + 16.0 * BAR);
    rig.step("V5-2a-copied");
    rig.key(Key::T, NONE, "T (open the copy)");
    rig.key(Key::Num4, NONE, "4 (Comp tool)");
    let k2 = rig.row(0, 20.0, "Take 2");
    assert_eq!(rig.heard(0, 18.2), "Take 1");
    rig.click(rig.take(0, k2, 18.2), "Take 2 in the copy's row, in the first line");
    assert_eq!((rig.heard(0, 18.2), rig.heard(0, 2.2)), ("Take 2".into(), "Take 1".into()));
    rig.key(Key::Num1, NONE, "1 (Select tool)");
    assert_eq!(rig.comp_at(0, 2.5), &after, "the original is as it was");
    assert_ne!(rig.comp_at(0, 20.0).comp().unwrap().transitions, copy.comp().unwrap().transitions);
    rig.step("V5-2b-a-choice-changed-in-the-copy");

    // 3. One plain item, when all is settled: flatten gives plain items, one per stretch.
    let plays = rig.plays(0);
    rig.click(rig.at(0, 9.0, 0.6), "the first comp");
    rig.key(Key::F, NONE, "F (flatten)");
    let plain = rig.app.proj.tracks[0].items.iter().filter(|i| i.comp().is_none()).count();
    assert!(plain > 1 && rig.app.proj.tracks[0].items.iter().filter(|i| i.comp().is_some()).count() == 1);
    // The same audio plays, named by its item now.
    assert_eq!(rig.plays(0).split(" | ").count(), plays.split(" | ").count());
    rig.step(&format!("V5-3-flattened-to-{plain}-items"));
    assert_eq!(rig.app.tool, Tool::Select);
}

// ---- recording for real, as far as it goes without a device -------------------------------

fn two_tracks(scenario: &str) -> Rig {
    let tracks = vec![Track { name: "Guitar".into(), items: Vec::new() }, Track { name: "Vocal".into(), items: Vec::new() }];
    Rig::new(scenario, tracks, Bank::synthetic(48.0), 32.0)
}

#[test]
fn with_nothing_armed_a_real_recording_does_not_start_and_says_so() {
    let mut rig = two_tracks("nothing-armed");
    rig.app.live = true;
    rig.playhead(1.0);
    rig.key(Key::R, NONE, "R");
    assert!(rig.app.rec.is_none() && !rig.app.playing);
    assert!(rig.app.note.starts_with("Nothing armed"), "{}", rig.app.note);
    assert!(rig.app.proj.tracks[0].items.is_empty());
}

#[test]
fn the_armed_track_takes_the_recording_whichever_track_is_current() {
    let mut rig = two_tracks("armed");
    rig.click(rig.arm(1), "arm the vocal");
    assert_eq!(rig.app.armed, Some(1));
    rig.click(rig.at(0, 9.0, 0.5), "the guitar track");
    assert_eq!(rig.app.cur_track, 0);
    record_free(&mut rig, 1.0, 3.0);
    assert!(rig.app.proj.tracks[0].items.is_empty());
    assert_eq!(rig.plays(1), "rec 1-3");
    // One track at a time: arming another moves it, and A on the armed one disarms.
    rig.click(rig.arm(0), "arm the guitar");
    assert_eq!(rig.app.armed, Some(0));
    rig.key(Key::A, NONE, "A");
    assert_eq!(rig.app.armed, None);
    rig.key(Key::A, NONE, "A");
    assert_eq!(rig.app.armed, Some(0), "A arms the current track");
}

#[test]
fn space_space_listens_and_comes_back() {
    let mut rig = two_tracks("come-back");
    rig.playhead(3.0);
    rig.key(Key::Space, NONE, "Space");
    assert!(rig.app.playing);
    rig.app.playhead = bar(5.5);
    rig.key(Key::Space, NONE, "Space");
    assert!(!rig.app.playing);
    assert_eq!(rig.app.playhead, bar(3.0));
}

#[test]
fn brackets_move_the_playhead_a_bar_and_with_shift_set_the_locators() {
    let mut rig = two_tracks("brackets");
    rig.app.playhead = bar(3.5);
    for (key, to) in [(Key::OpenBracket, 3.0), (Key::OpenBracket, 2.0), (Key::CloseBracket, 3.0), (Key::CloseBracket, 4.0)] {
        rig.key(key, NONE, "a bracket");
        assert_eq!(rig.app.playhead, bar(to), "{key:?}: bar lines are counted from bar 1");
    }
    rig.key(Key::OpenCurlyBracket, SHIFT, "shift-[");
    rig.key(Key::CloseBracket, NONE, "]");
    rig.key(Key::CloseCurlyBracket, SHIFT, "shift-]");
    assert_eq!((rig.app.left, rig.app.right, rig.app.playhead), (bar(4.0), bar(5.0), bar(5.0)));
}

#[test]
fn c_turns_the_click_on_and_off_and_the_top_bar_says_which() {
    let mut rig = two_tracks("click");
    assert!(rig.texts().iter().any(|t| t == "click off"));
    rig.key(Key::C, NONE, "C");
    assert!(rig.app.click);
    assert!(rig.texts().iter().any(|t| t == "click on"));
    rig.key(Key::C, NONE, "C");
    assert!(!rig.app.click);
}

#[test]
fn a_real_punch_plays_and_records_on_past_the_right_locator_until_it_is_stopped() {
    let mut rig = two_tracks("real-punch");
    rig.click(rig.arm(1), "arm the vocal");
    locators(&mut rig, 2.0, 3.0);
    rig.key(Key::P, NONE, "P (punch on)");
    // What R does with an input device, with the take handed over instead: from bar 1 to
    // a bar past the right locator. Playing is set by hand, so that no device opens.
    rig.app.live = true;
    rig.app.playing = true;
    rig.app.rec_track = 1;
    rig.app.rec = Some(bar(1.0));
    let mut take = Take::new(44_100.0, RATE, None);
    take.feed(&vec![0.25; 3 * 88_200]);
    rig.app.take = Some(take);
    rig.app.playhead = bar(4.0);
    rig.frame(vec![], NONE);
    assert!(rig.app.rec.is_some() && rig.app.playing, "the right locator stops neither");

    let sources = rig.app.bank.sources.len();
    rig.key(Key::R, NONE, "R (stop)");
    assert!(rig.app.rec.is_none() && !rig.app.playing);
    assert_eq!(rig.plays(1), "rec 2-3", "it lands between the locators only");
    assert!(rig.app.bank.sources[sources].len() > bar(4.0) - 0.01, "the source keeps all that was played");
}

#[test]
fn a_real_take_lands_as_a_simulated_one_does_where_it_was_played() {
    let mut rig = two_tracks("real-take");
    rig.click(rig.arm(1), "arm the vocal");
    rig.key(Key::C, NONE, "C");
    rig.playhead(1.0);
    // What R does with an input device, with the take handed over instead: two bars of a
    // slow sine at 44.1 kHz, from bar 1.
    rig.app.live = true;
    rig.app.rec_track = 1;
    rig.app.rec = Some(bar(1.0));
    let sine = |t: f64| (0.5 * (t * 3.0 * std::f64::consts::TAU).sin()) as f32;
    let input: Vec<f32> = (0..176_400).map(|i| sine(i as f64 / 44_100.0)).collect();
    let mut take = Take::new(44_100.0, RATE, None);
    input.chunks(512).for_each(|c| take.feed(c));
    rig.app.take = Some(take);
    rig.app.playhead = bar(3.0);
    rig.frame(vec![Event::PointerMoved(rig.arm(1))], NONE);
    assert!(rig.texts().iter().any(|t| t == "armed"), "{:?}", rig.texts());
    assert!(!rig.texts().iter().any(|t| t == "simulated recording"));
    rig.step("a-real-take-that-runs");

    let sources = rig.app.bank.sources.len();
    rig.key(Key::R, NONE, "R (stop)");
    assert_eq!(rig.app.bank.sources.len(), sources + 1);
    assert_eq!(rig.plays(1), "rec 1-3");
    let it = &rig.app.proj.tracks[1].items[0];
    assert_eq!((it.start, it.offset), (bar(1.0), bar(1.0)), "the source lies on the timeline");
    // A quarter of a period in: the top of the sine, where it was played.
    let heard = rig.app.bank.sources[sources].at(bar(1.0) + 1.0 / 12.0);
    assert!((heard - 0.5).abs() < 0.01, "{heard}");

    // A second take over the first: a comp, by the same model call.
    rig.app.rec = Some(bar(1.5));
    let mut take = Take::new(44_100.0, RATE, None);
    take.feed(&input[..88_200]);
    rig.app.take = Some(take);
    rig.app.playhead = bar(2.5);
    rig.key(Key::R, NONE, "R (stop)");
    assert_eq!(rig.takes(1, 2.0), ["Take 1", "Take 2"]);
    rig.step("a-second-real-take-over-the-first");
}
