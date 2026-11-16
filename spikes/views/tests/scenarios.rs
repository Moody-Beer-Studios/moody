//! The scenarios of `spikes/SCENARIOS.md` (G1 to G3, V1 to V6) and two of this spike's own (X1, X2), played on the real `App::frame` with a simulated
//! pointer and keyboard, drawn offscreen through wgpu, no audio device. Each step asserts
//! what plays and writes a picture to `target/tmp/scenarios/<scenario>/<nn>-<what>.png`,
//! and says how many gestures it took (a click, a drag or a key each count as one).
//!
//! Positions are in bars: bar 1 is at two seconds, "bars 5-6" is from bar 5 to bar 7.
//! Two things are set without a gesture, because they are not one: the camera (zoom and
//! scroll), and the time that passes while a recording runs.

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::{LazyRenderer, TestRenderer};
use moody_views_spike::audio::{BAR, Bank, RATE, render};
use moody_views_spike::demo::{self, bar};
use moody_views_spike::model::*;
use moody_views_spike::rec::Take;
use moody_views_spike::ui::{App, Sel};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: false };
const CTRL: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: false };
const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };
const CMD: Modifiers = Modifiers { alt: false, ctrl: false, shift: false, mac_cmd: true, command: true };
const ALT_CMD: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: true, command: true };

const GUITAR: usize = 0;
const VOCAL: usize = 1;
const DOUBLE: usize = 2;

fn bank() -> Arc<Bank> {
    static BANK: OnceLock<Arc<Bank>> = OnceLock::new();
    BANK.get_or_init(|| Arc::new(Bank::synthetic(52.0))).clone()
}

struct Rig {
    ctx: egui::Context,
    app: App,
    time: f64,
    renderer: LazyRenderer,
    output: egui::FullOutput,
    scenario: &'static str,
    step: usize,
    gestures: usize,
}

/// What plays, as (the item's name, from bar, to bar).
type Plays = Vec<(String, f64, f64)>;

fn plays(list: &[(&str, f64, f64)]) -> Plays {
    list.iter().map(|(n, a, b)| (n.to_string(), *a, *b)).collect()
}

impl Rig {
    /// The empty session.
    fn new(scenario: &'static str, track: usize) -> Self {
        let bank = bank();
        let mut app = App::new(demo::empty(&bank), bank);
        app.mute = true;
        app.cur_track = track;
        let mut rig = Self {
            ctx: egui::Context::default(),
            app,
            time: 0.0,
            renderer: LazyRenderer::default(),
            output: Default::default(),
            scenario,
            step: 0,
            gestures: 0,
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
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(2.0);
        self.time += 1.0 / 60.0;
        let app = &mut self.app;
        let mut output = self.ctx.run_ui(input, |ui| app.frame(ui));
        self.renderer.handle_delta(&mut output.textures_delta);
        self.output = output;
        assert_eq!(self.app.proj.check(), Ok(()));
    }

    /// The camera: not a gesture.
    fn view(&mut self, pps: f64, from_bar: f64) {
        self.app.pps = pps;
        self.app.scroll_t = bar(from_bar);
        self.frame(vec![], NONE);
    }

    fn hover(&mut self, p: Pos2, mods: Modifiers) {
        self.frame(vec![Event::PointerMoved(p)], mods);
        self.frame(vec![], mods);
    }

    fn button(&mut self, p: Pos2, pressed: bool, mods: Modifiers) {
        self.frame(vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: mods }], mods);
    }

    fn drag(&mut self, a: Pos2, b: Pos2, mods: Modifiers) {
        self.gestures += 1;
        self.hover(a, mods);
        self.button(a, true, mods);
        for n in 1..=4 {
            self.frame(vec![Event::PointerMoved(a + (b - a) * (n as f32 / 4.0))], mods);
        }
        self.button(b, false, mods);
        // Later clicks must not count as a double click on this one.
        self.time += 1.0;
        self.frame(vec![], NONE);
    }

    fn click(&mut self, p: Pos2) {
        self.gestures += 1;
        self.hover(p, NONE);
        self.button(p, true, NONE);
        self.button(p, false, NONE);
        self.time += 1.0;
        self.frame(vec![], NONE);
    }

    fn double_click(&mut self, p: Pos2) {
        self.double_click_with(p, NONE);
    }

    fn double_click_with(&mut self, p: Pos2, mods: Modifiers) {
        self.gestures += 1;
        self.hover(p, mods);
        self.button(p, true, mods);
        self.button(p, false, mods);
        self.button(p, true, mods);
        self.button(p, false, mods);
        self.time += 1.0;
        self.frame(vec![], NONE);
    }

    fn click_with(&mut self, p: Pos2, mods: Modifiers) {
        self.gestures += 1;
        self.hover(p, mods);
        self.button(p, true, mods);
        self.button(p, false, mods);
        self.time += 1.0;
        self.frame(vec![], NONE);
    }

    fn key(&mut self, key: Key, mods: Modifiers) {
        self.gestures += 1;
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods }], mods);
        self.frame(vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: mods }], mods);
    }

    // ---- places ------------------------------------------------------------------------

    fn ruler(&self, b: f64) -> Pos2 {
        let l = &self.app.layout;
        pos2(l.x(bar(b)), l.lanes.top() - 12.0)
    }

    /// On the track's own row, in the middle of its height.
    fn row(&self, track: usize, b: f64) -> Pos2 {
        let l = &self.app.layout;
        let (y0, y1) = l.track_y(track);
        pos2(l.x(bar(b)), (y0 + y1) / 2.0)
    }

    /// On lane `k` (from 0) of the track.
    fn lane(&self, track: usize, k: usize, b: f64) -> Pos2 {
        let l = &self.app.layout;
        let (y0, y1) = l.lane_y(track, k);
        pos2(l.x(bar(b)), (y0 + y1) / 2.0)
    }

    fn strip(&self, track: usize, b: f64) -> Pos2 {
        let l = &self.app.layout;
        let (y0, y1) = l.strip_y(track);
        pos2(l.x(bar(b)), (y0 + y1) / 2.0)
    }

    fn header(&self, track: usize) -> Pos2 {
        let l = &self.app.layout;
        pos2(l.lanes.left() - 60.0, l.rows[track].0 + 60.0)
    }

    // ---- gestures of more than one step ------------------------------------------------

    /// A click in the ruler: the playhead goes there.
    fn playhead(&mut self, b: f64) {
        self.click(self.ruler(b));
        assert!((self.app.playhead - bar(b)).abs() < 1e-6, "the playhead is at {}", self.app.playhead / BAR);
    }

    /// A drag in the ruler: the locators.
    fn locators(&mut self, a: f64, b: f64) {
        self.drag(self.ruler(a), self.ruler(b), NONE);
        assert_eq!(self.app.loc, (bar(a), bar(b)));
    }

    /// Without punch: playhead, R, the time passes, R. Three gestures.
    fn record(&mut self, from: f64, to: f64) {
        self.playhead(from);
        self.key(Key::R, NONE);
        assert!(self.app.rec.is_some());
        self.app.playhead = bar(to);
        self.key(Key::R, NONE);
        assert!(self.app.rec.is_none());
    }

    /// With punch: the playhead before the left locator, R, the time passes the right locator,
    /// which does not stop the recording, and Space. Three gestures.
    fn punch(&mut self) {
        let before = self.app.loc.0 / BAR - 1.0;
        self.playhead(before);
        self.key(Key::R, NONE);
        self.app.playhead = self.app.loc.1 + 0.2;
        self.frame(vec![], NONE);
        assert!(self.app.rec.is_some() && self.app.playing, "it plays and records on past the right locator");
        self.key(Key::Space, NONE);
        assert!(self.app.rec.is_none() && !self.app.playing);
    }

    // ---- what there is -----------------------------------------------------------------

    fn track(&self, track: usize) -> &Track {
        &self.app.proj.tracks[track]
    }

    /// The comp of the track that lies over bar `b`.
    fn comp_at(&self, track: usize, b: f64) -> &Item {
        let t = bar(b);
        let found = self.track(track).items.iter().find(|i| i.comp.is_some() && i.start <= t && i.end() >= t);
        found.unwrap_or_else(|| panic!("no comp at bar {b}"))
    }

    /// The first comp of the track.
    fn comp(&self, track: usize) -> &Comp {
        let mut comps: Vec<&Item> = self.track(track).items.iter().filter(|i| i.comp.is_some()).collect();
        comps.sort_by(|a, b| a.start.total_cmp(&b.start));
        comps.first().and_then(|i| i.comp.as_ref()).expect("the track has a comp")
    }

    /// On the lane of the take `name`, in the comp that lies over bar `b`.
    fn take(&self, track: usize, name: &str, b: f64) -> Pos2 {
        let it = self.comp_at(track, b);
        let k = it.comp.as_ref().unwrap().lanes.iter().position(|l| l.name == name).unwrap_or_else(|| panic!("no take {name}"));
        assert_eq!(self.app.open[track], Some(it.id), "the comp is open");
        self.lane(track, k, b)
    }

    /// The audio items of the track with the row time they start at: plain items, and
    /// the pieces of its comps.
    fn all(&self, track: usize) -> Vec<(&Item, f64, f64)> {
        let mut out = Vec::new();
        for it in &self.track(track).items {
            match &it.comp {
                Some(comp) => out.extend(comp.items().map(|p| (p, it.from_content(p.start), it.from_content(p.end())))),
                None => out.push((it, it.start, it.end())),
            }
        }
        out
    }

    fn plays(&self, track: usize) -> Plays {
        let round = |t: f64| (t / BAR * 1000.0).round() / 1000.0;
        let all = self.all(track);
        let mut spans = self.track(track).played();
        spans.sort_by(|a, b| a.out_start.total_cmp(&b.out_start));
        let name = |id: Id| all.iter().find(|(i, ..)| i.id == id).map_or("?".to_string(), |(i, ..)| i.name.clone());
        spans.iter().map(|s| (name(s.item), round(s.out_start), round(s.out_end))).collect()
    }

    /// The piece of `name` on the track that lies over bar `b`, heard or not.
    fn piece(&self, track: usize, name: &str, b: f64) -> &Item {
        let t = bar(b);
        let all = self.all(track);
        let found = all.iter().find(|(i, from, to)| i.name == name && *from <= t && *to > t);
        found.unwrap_or_else(|| panic!("no piece of {name} at bar {b}")).0
    }

    /// Where a piece is drawn on its lane.
    fn rect(&self, track: usize, id: Id) -> Rect {
        for it in &self.track(track).items {
            let Some(comp) = &it.comp else { continue };
            if let Some((k, piece)) = comp.lane_of(id).zip(comp.item(id)) {
                return self.app.layout.piece_rect(track, it, k, piece);
            }
        }
        panic!("no piece {id}")
    }

    fn pieces(&self, track: usize) -> usize {
        self.all(track).len()
    }

    /// What is on a track, in order: a plain item by its name, a comp as its takes in
    /// brackets, each from bar to bar.
    fn on(&self, track: usize) -> Plays {
        let mut items: Vec<&Item> = self.track(track).items.iter().collect();
        items.sort_by(|a, b| a.start.total_cmp(&b.start));
        let said = |i: &Item| match &i.comp {
            Some(c) => format!("[{}]", c.lanes.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(" ")),
            None => i.name.clone(),
        };
        let round = |t: f64| (t / BAR * 1000.0).round() / 1000.0;
        items.iter().map(|i| (said(i), round(i.start), round(i.end()))).collect()
    }

    /// Just inside an edge of the item of the track that lies over bar `b`, on its row.
    fn edge(&self, track: usize, b: f64, left: bool) -> Pos2 {
        let t = bar(b);
        let it =
            self.track(track).items.iter().find(|i| i.start <= t && i.end() >= t).unwrap_or_else(|| panic!("nothing at bar {b}"));
        let r = self.app.layout.row_rect(track, it);
        pos2(if left { r.left() + 2.0 } else { r.right() - 2.0 }, r.center().y)
    }

    /// The picture of a step: the ruler and the rows of `tracks`, at one pixel per point.
    /// Says how many gestures the step took.
    fn shot(&mut self, what: &str, tracks: &[usize]) -> PathBuf {
        self.frame(vec![], NONE);
        self.step += 1;
        let l = &self.app.layout;
        let top = l.lanes.top() - 26.0;
        let bottom = tracks.iter().map(|t| l.block(*t).bottom()).fold(top, f32::max) + 4.0;
        let image = self.renderer.render(&self.ctx, &self.output).expect("the frame could not be rendered");
        let image = image::imageops::crop_imm(&image, 0, (top * 2.0) as u32, 2880, ((bottom - top) * 2.0) as u32).to_image();
        let image = image::imageops::resize(&image, image.width() / 2, image.height() / 2, image::imageops::FilterType::Triangle);
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("scenarios").join(self.scenario);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{:02}-{what}.png", self.step));
        image.save(&path).unwrap();
        eprintln!(
            "{} {:02}-{what}: {} gestures, {} pieces",
            self.scenario,
            self.step,
            self.gestures,
            (0..2).map(|t| self.pieces(t)).sum::<usize>()
        );
        self.gestures = 0;
        path
    }

    /// A part of the window, at full resolution.
    fn look_at(&mut self, what: &str, r: Rect) -> PathBuf {
        self.frame(vec![], NONE);
        let image = self.renderer.render(&self.ctx, &self.output).expect("the frame could not be rendered");
        let (x, y, w, h) = ((r.left() * 2.0) as u32, (r.top() * 2.0) as u32, (r.width() * 2.0) as u32, (r.height() * 2.0) as u32);
        let image = image::imageops::crop_imm(&image, x, y, w, h).to_image();
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("scenarios").join(self.scenario);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{what}.png"));
        image.save(&path).unwrap();
        path
    }

    fn arm(&self, track: usize) -> Pos2 {
        self.app.layout.arm_rect(track).center()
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
}

// ---- the guitar ---------------------------------------------------------------------------

/// G1, steps 1 to 3 and 5: the long take, two punches at 5-6, a fix at 11-12, and back to
/// the first punch. With `shots`, the pictures and the checks of each step.
fn g1(rig: &mut Rig, shots: bool) {
    rig.view(30.0, 0.0);
    rig.click(rig.header(GUITAR));
    rig.record(1.0, 17.0);
    if shots {
        assert_eq!(rig.plays(GUITAR), plays(&[("Take 1", 1.0, 17.0)]));
        assert!(rig.track(GUITAR).items[0].comp.is_none(), "one recording is a plain item");
        rig.shot("the-long-take", &[GUITAR]);
    }

    rig.locators(5.0, 7.0);
    rig.key(Key::P, NONE);
    rig.punch();
    if shots {
        assert_eq!(rig.plays(GUITAR), plays(&[("Take 1", 1.0, 5.0), ("Take 2", 5.0, 7.0), ("Take 1", 7.0, 17.0)]));
        assert_eq!(rig.track(GUITAR).items.len(), 1, "the punch made a comp of the item, and it is still one item");
        assert!(rig.texts().iter().any(|t| t == "Comp, 2 takes"), "{:?}", rig.texts());
        rig.shot("first-punch", &[GUITAR]);
    }
    rig.punch();
    if shots {
        assert_eq!(rig.plays(GUITAR), plays(&[("Take 1", 1.0, 5.0), ("Take 3", 5.0, 7.0), ("Take 1", 7.0, 17.0)]));
        rig.shot("second-punch", &[GUITAR]);
    }

    rig.locators(11.0, 13.0);
    rig.punch();
    let heard = plays(&[
        ("Take 1", 1.0, 5.0),
        ("Take 3", 5.0, 7.0),
        ("Take 1", 7.0, 11.0),
        ("Take 4", 11.0, 13.0),
        ("Take 1", 13.0, 17.0),
    ]);
    if shots {
        assert_eq!(rig.plays(GUITAR), heard);
        let names: Vec<&str> = rig.comp(GUITAR).lanes.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Take 1", "Take 2", "Take 3", "Take 4"], "a lane for every recording, named after it");
        rig.shot("the-fix", &[GUITAR]);

        // Step 4: what is heard, read off the closed comp.
        rig.key(Key::L, NONE);
        assert_eq!(rig.app.layout.rows[GUITAR].1, 0);
        let texts = rig.texts();
        for name in ["Take 1", "Take 3", "Take 4", "Comp, 4 takes"] {
            assert!(texts.iter().any(|t| t == name), "{name} is not named on the closed comp: {texts:?}");
        }
        assert!(!texts.iter().any(|t| t == "Take 2"), "the punch that does not play is not on the closed comp");
        rig.shot("closed-what-plays", &[GUITAR]);
        rig.key(Key::L, NONE);
        rig.gestures = 0;
    }

    // Step 5: the first punch after all. One double-click on it.
    let before = rig.app.proj.clone();
    rig.double_click(rig.take(GUITAR, "Take 2", 6.0));
    if shots {
        assert_eq!(
            rig.plays(GUITAR),
            plays(&[
                ("Take 1", 1.0, 5.0),
                ("Take 2", 5.0, 7.0),
                ("Take 1", 7.0, 11.0),
                ("Take 4", 11.0, 13.0),
                ("Take 1", 13.0, 17.0)
            ])
        );
        rig.shot("back-to-the-first-punch", &[GUITAR]);
        // There and back: the second punch again, and the project is what it was.
        rig.double_click(rig.take(GUITAR, "Take 3", 6.0));
        assert!(rig.app.proj.tracks == before.tracks, "there and back gives the same project");
        rig.double_click(rig.take(GUITAR, "Take 2", 6.0));
        rig.gestures = 0;
    }
}

#[test]
fn g1_the_first_punch_makes_a_comp_and_an_earlier_attempt_comes_back_with_one_click() {
    let mut rig = Rig::new("g1", GUITAR);
    g1(&mut rig, true);
    assert_eq!(rig.pieces(GUITAR), 8, "four recordings are eight pieces: the long take is in five");
}

/// G2, steps 1, 2 and 4.
fn g2(rig: &mut Rig, shots: bool) {
    rig.locators(4.5, 8.0);
    rig.punch();
    if shots {
        assert_eq!(
            rig.plays(GUITAR),
            plays(&[
                ("Take 1", 1.0, 4.5),
                ("Take 5", 4.5, 8.0),
                ("Take 1", 8.0, 11.0),
                ("Take 4", 11.0, 13.0),
                ("Take 1", 13.0, 17.0)
            ])
        );
        // The long take was cut at 5 and 7 by the first punches; those cuts separate nothing now.
        let under = rig.piece(GUITAR, "Take 1", 6.0);
        assert_eq!(
            (under.start, under.end(), under.active),
            (bar(4.5), bar(8.0), false),
            "the long take lies whole and silent under the punch"
        );
        rig.shot("wider-punch", &[GUITAR]);
    }

    rig.locators(5.25, 6.75);
    rig.punch();
    let heard = plays(&[
        ("Take 1", 1.0, 4.5),
        ("Take 5", 4.5, 5.25),
        ("Take 6", 5.25, 6.75),
        ("Take 5", 6.75, 8.0),
        ("Take 1", 8.0, 11.0),
        ("Take 4", 11.0, 13.0),
        ("Take 1", 13.0, 17.0),
    ]);
    if shots {
        assert_eq!(rig.plays(GUITAR), heard);
        assert_eq!(rig.comp(GUITAR).lanes.len(), 6);
        rig.shot("narrower-punch", &[GUITAR]);

        // Step 3: an earlier attempt is one double-click away. Plain: where the piece under
        // the pointer plays. With alt: over the attempt's own length.
        let before = rig.app.proj.clone();
        rig.double_click(rig.take(GUITAR, "Take 2", 6.0));
        assert_eq!(
            rig.plays(GUITAR)[1..4],
            plays(&[("Take 5", 4.5, 5.25), ("Take 2", 5.25, 6.75), ("Take 5", 6.75, 8.0)]),
            "the first punch instead of the narrow one, and no further"
        );
        rig.shot("reach-the-first-punch-where-the-narrow-one-played", &[GUITAR]);
        rig.key(Key::Z, CMD);
        assert!(rig.app.proj.tracks == before.tracks, "undo gives what was there");
        rig.double_click_with(rig.take(GUITAR, "Take 2", 6.0), ALT);
        assert_eq!(
            rig.plays(GUITAR)[1..4],
            plays(&[("Take 5", 4.5, 5.0), ("Take 2", 5.0, 7.0), ("Take 5", 7.0, 8.0)]),
            "the first punch over its own two bars; the wide one still plays around it"
        );
        rig.shot("reach-the-first-punch-whole", &[GUITAR]);
        rig.key(Key::Z, CMD);
        assert!(rig.app.proj.tracks == before.tracks, "undo gives what was there");
        // The long take itself: its silent piece under the punches, whole.
        rig.double_click_with(rig.take(GUITAR, "Take 1", 6.0), ALT);
        assert_eq!(
            rig.plays(GUITAR),
            plays(&[("Take 1", 1.0, 11.0), ("Take 4", 11.0, 13.0), ("Take 1", 13.0, 17.0)]),
            "the long take plays again, in one piece: its cuts at 4.5 and 8 separated nothing any more"
        );
        rig.shot("reach-the-long-take", &[GUITAR]);
        rig.key(Key::Z, CMD);
        assert!(rig.app.proj.tracks == before.tracks, "undo gives what was there");
        rig.gestures = 0;
    }

    // Step 4: the newest attempt takes over a little earlier. One drag of the cut on the comp.
    rig.drag(rig.row(GUITAR, 5.25), rig.row(GUITAR, 5.0), NONE);
    if shots {
        assert_eq!(rig.plays(GUITAR)[1..3], plays(&[("Take 5", 4.5, 5.0), ("Take 6", 5.0, 6.75)]));
        let under = rig.piece(GUITAR, "Take 5", 6.0);
        assert_eq!((under.start, under.active), (bar(5.0), false), "the silent piece of the wide punch follows the cut");
        rig.shot("the-cut-moved-earlier", &[GUITAR]);
        // And no further: the narrow punch has half a second before its punch-in, no more.
        rig.drag(rig.row(GUITAR, 5.0), rig.row(GUITAR, 4.75), NONE);
        assert_eq!(
            rig.plays(GUITAR)[1..3],
            plays(&[("Take 5", 4.5, 5.0), ("Take 6", 5.0, 6.75)]),
            "the recording does not reach further back"
        );
        rig.gestures = 0;
    }
}

#[test]
fn g2_new_locators_need_no_rule_and_an_older_attempt_comes_back_narrow_or_whole() {
    let mut rig = Rig::new("g2", GUITAR);
    g1(&mut rig, false);
    rig.gestures = 0;
    g2(&mut rig, true);
    assert_eq!(rig.pieces(GUITAR), 12, "six recordings are twelve pieces");
}

/// What the track plays between two bars, as (source, from, to, source time).
fn sound(rig: &Rig, track: usize, from: f64, to: f64) -> Vec<(usize, f64, f64, f64)> {
    let (a, b) = (bar(from), bar(to));
    let round = |t: f64| (t * 1000.0).round() / 1000.0;
    let mut found: Vec<_> = rig
        .track(track)
        .played()
        .iter()
        .filter(|s| s.out_start < b - NEAR && s.out_end > a + NEAR)
        .map(|s| (s.source, round(s.out_start.max(a) - a), round(s.out_end.min(b) - a), round(s.src_at(s.out_start.max(a)))))
        .collect();
    found.sort_by(|x, y| x.1.total_cmp(&y.1));
    found
}

#[test]
fn g3_the_part_moves_as_one_item_and_a_range_of_it_is_copied_without_cutting_it() {
    let mut rig = Rig::new("g3", GUITAR);
    g1(&mut rig, false);
    g2(&mut rig, false);
    rig.gestures = 0;
    let was = rig.plays(GUITAR);
    let inside = rig.comp(GUITAR).clone();

    // Step 1: everything, one bar later. One drag of the comp.
    rig.drag(rig.row(GUITAR, 9.0), rig.row(GUITAR, 10.0), NONE);
    let later: Plays = was.iter().map(|(n, a, b)| (n.clone(), a + 1.0, b + 1.0)).collect();
    assert_eq!(rig.plays(GUITAR), later);
    assert_eq!(rig.comp(GUITAR), &inside, "nothing inside the comp knows that it moved");
    assert_eq!(rig.track(GUITAR).items.len(), 1);
    rig.shot("the-part-one-bar-later", &[GUITAR]);

    // Step 2: bars 5-8 as they sound, to bars 13-16. A range over the comp, and an alt-drag of it.
    let count = rig.pieces(GUITAR);
    rig.key(Key::Num3, NONE);
    rig.drag(rig.row(GUITAR, 5.0), rig.row(GUITAR, 9.0), NONE);
    rig.shot("a-range-over-bars-5-to-8", &[GUITAR]);
    rig.drag(rig.row(GUITAR, 6.0), rig.row(GUITAR, 14.0), ALT);
    assert_eq!(sound(&rig, GUITAR, 13.0, 17.0), sound(&rig, GUITAR, 5.0, 9.0), "bars 13-16 sound as bars 5-8 do");
    assert_eq!(sound(&rig, GUITAR, 13.0, 17.0).len(), 4, "four pieces of three takes");
    assert_eq!(rig.plays(GUITAR)[..5], later[..5], "what was copied from is as it was");
    assert_eq!(rig.track(GUITAR).items.len(), 1, "and the part is still one comp");
    assert_eq!(rig.pieces(GUITAR), count + 4 + 1, "four copies, and one piece more where they landed; none where they came from");
    let names: Vec<&str> = rig.comp(GUITAR).lanes.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(
        names.last(),
        Some(&"Copies"),
        "the copy of the long take's piece could not go on the long take's lane: {names:?}"
    );
    assert_eq!(names.len(), 7);
    rig.shot("copied-to-bars-13-to-16", &[GUITAR]);

    // Step 3: a punch slipped a few milliseconds. Zoomed in: ctrl-drag its piece on its lane.
    rig.key(Key::Num1, NONE);
    rig.view(600.0, 11.6);
    let before = rig.piece(GUITAR, "Take 4", 12.5).clone();
    rig.drag(rig.take(GUITAR, "Take 4", 12.2), rig.take(GUITAR, "Take 4", 12.2) + vec2(3.0, 0.0), CTRL);
    let after = rig.piece(GUITAR, "Take 4", 12.5).clone();
    assert_eq!((after.start, after.len), (before.start, before.len), "the edges stay");
    assert!(
        (before.offset - after.offset - 0.005).abs() < 1e-6,
        "the audio is five milliseconds later: {}",
        before.offset - after.offset
    );
    rig.shot("the-punch-slipped", &[GUITAR]);
}

// ---- the vocal ----------------------------------------------------------------------------

/// What V1 leaves playing: take 2's half bar before the verse and take 3's two bars after
/// it are plain items beside the comp.
fn session() -> Plays {
    plays(&[
        ("Take 2", 0.5, 1.0),
        ("Take 2", 1.0, 3.0),
        ("Take 3", 3.0, 5.0),
        ("Take 5", 5.0, 7.0),
        ("Take 3", 7.0, 9.0),
        ("Take 3", 9.0, 11.0),
    ])
}

/// V1: the verse three times and one line twice more, wherever the playhead was.
fn v1(rig: &mut Rig, shots: bool) {
    rig.view(23.0, 0.0);
    rig.click(rig.header(VOCAL));
    rig.record(1.0, 9.0);
    if shots {
        assert_eq!(rig.plays(VOCAL), plays(&[("Take 1", 1.0, 9.0)]));
        rig.shot("the-verse", &[VOCAL]);
    }
    rig.record(0.5, 9.0);
    if shots {
        assert_eq!(rig.plays(VOCAL), plays(&[("Take 2", 0.5, 1.0), ("Take 2", 1.0, 9.0)]));
        assert!(!rig.piece(VOCAL, "Take 1", 2.0).active);
        assert_eq!(
            rig.on(VOCAL),
            plays(&[("Take 2", 0.5, 1.0), ("[Take 1 Take 2]", 1.0, 9.0)]),
            "the comp is where the first take was; the half bar before it is an item of its own"
        );
        rig.shot("again-from-earlier", &[VOCAL]);
    }
    rig.record(3.0, 11.0);
    if shots {
        assert_eq!(
            rig.plays(VOCAL),
            plays(&[("Take 2", 0.5, 1.0), ("Take 2", 1.0, 3.0), ("Take 3", 3.0, 9.0), ("Take 3", 9.0, 11.0)])
        );
        rig.shot("a-third-time-from-bar-3", &[VOCAL]);
    }
    rig.record(5.0, 7.0);
    rig.record(5.0, 7.0);
    if shots {
        assert_eq!(rig.plays(VOCAL), session());
        assert_eq!(
            rig.on(VOCAL),
            plays(&[("Take 2", 0.5, 1.0), ("[Take 1 Take 2 Take 3 Take 4 Take 5]", 1.0, 9.0), ("Take 3", 9.0, 11.0)]),
            "the session is a comp where the verse was first sung, and the two ends that ran over beside it"
        );
        // What was never heard since is still whole: a recording only cuts what played.
        let first = rig.piece(VOCAL, "Take 1", 2.0);
        assert_eq!((first.start, first.end()), (bar(1.0), bar(9.0)));
        rig.shot("one-line-twice-more", &[VOCAL]);
        rig.key(Key::L, NONE);
        rig.shot("closed-what-plays", &[VOCAL]);
        rig.key(Key::L, NONE);
        rig.gestures = 0;
    }
}

#[test]
fn v1_a_session_without_locators_is_a_comp_of_five_takes_and_the_ends_that_ran_over_beside_it() {
    let mut rig = Rig::new("v1", VOCAL);
    v1(&mut rig, true);
    assert_eq!(rig.pieces(VOCAL), 10, "five recordings are ten pieces: two of them the ends beside the comp");
}

/// V2: audition, a choice for each line, one word from another attempt, a crossfade and a
/// moved cut.
fn v2(rig: &mut Rig, shots: bool) {
    // Step 1: the attempts of the first line, one after the other: solo a take each.
    if shots {
        let before = rig.app.proj.clone();
        for k in 0..2 {
            let solo = rig.app.layout.solo_rect(VOCAL, k).center();
            rig.click(solo);
            let name = format!("Take {}", k + 1);
            let inside = rig.plays(VOCAL).into_iter().filter(|p| p.1 >= 1.0 && p.2 <= 9.0).collect::<Vec<_>>();
            assert!(inside.iter().all(|p| p.0 == name), "take {} alone is heard in the comp", k + 1);
        }
        assert!(rig.texts().iter().any(|t| t == "Comp, 5 takes, solo: Take 2"), "{:?}", rig.texts());
        rig.shot("take-2-soloed", &[VOCAL]);
        let solo = rig.app.layout.solo_rect(VOCAL, 1).center();
        rig.click(solo);
        assert!(rig.app.proj.tracks == before.tracks, "the choice is what it was");
    }

    // Step 2: a choice for each line: take 1, take 2, take 4, take 1. A double-click each,
    // on a take that is whole: it plays where the piece under the pointer played.
    rig.double_click(rig.take(VOCAL, "Take 1", 2.0));
    rig.double_click(rig.take(VOCAL, "Take 2", 4.0));
    rig.double_click(rig.take(VOCAL, "Take 4", 6.0));
    rig.double_click(rig.take(VOCAL, "Take 1", 8.0));
    let lines = plays(&[
        ("Take 2", 0.5, 1.0),
        ("Take 1", 1.0, 3.0),
        ("Take 2", 3.0, 5.0),
        ("Take 4", 5.0, 7.0),
        ("Take 1", 7.0, 9.0),
        ("Take 3", 9.0, 11.0),
    ]);
    if shots {
        assert_eq!(rig.plays(VOCAL), lines, "with what nobody chose at either end: take 2 before bar 1, take 3 after bar 9");
        assert_eq!(rig.pieces(VOCAL), 11);
        rig.shot("a-choice-for-each-line", &[VOCAL]);
        rig.key(Key::L, NONE);
        rig.shot("closed-what-plays", &[VOCAL]);
        rig.key(Key::L, NONE);
        rig.gestures = 0;
    }

    // Step 3: in the line at bars 3-4, the second word from take 3. A swipe between words.
    rig.view(80.0, 2.5);
    rig.key(Key::Num4, NONE);
    rig.drag(rig.take(VOCAL, "Take 3", 3.5), rig.take(VOCAL, "Take 3", 4.0), NONE);
    if shots {
        assert_eq!(rig.plays(VOCAL)[2..5], plays(&[("Take 2", 3.0, 3.5), ("Take 3", 3.5, 4.0), ("Take 2", 4.0, 5.0)]));
        let whole = rig.piece(VOCAL, "Take 1", 4.0);
        assert_eq!((whole.start, whole.end()), (bar(3.0), bar(7.0)), "a take that does not change there is not cut");
        rig.shot("one-word-from-take-3", &[VOCAL, DOUBLE]);
    }

    // Step 4: a crossfade on the cut at 3.5, and the cut at 4 a little earlier.
    rig.drag(rig.row(VOCAL, 3.5), rig.row(VOCAL, 3.5) + vec2(4.0, 0.0), ALT);
    rig.drag(rig.row(VOCAL, 4.0), rig.row(VOCAL, 4.0) - vec2(8.0, 0.0), CMD);
    if shots {
        let cuts = rig.comp(VOCAL).cuts();
        let fade = cuts.iter().find(|c| (c.at - bar(3.5)).abs() < 1e-6).expect("the cut at 3.5 is where it was");
        assert!((fade.fade - 0.1).abs() < 1e-6, "a crossfade of a tenth of a second: {}", fade.fade);
        assert!(
            cuts.iter().any(|c| (c.at - (bar(4.0) - 0.1)).abs() < 1e-6 && c.fade == 0.0),
            "the cut at 4 is a tenth earlier: {cuts:?}"
        );
        let under = rig.piece(VOCAL, "Take 2", 3.8);
        assert!(!under.active && (under.end() - (bar(4.0) - 0.1)).abs() < 1e-6, "the silent piece cut at 4 followed the cut");
        rig.shot("a-crossfade-and-a-moved-cut", &[VOCAL, DOUBLE]);
    }
}

#[test]
fn v2_lines_are_chosen_by_a_double_click_each_and_a_word_by_a_swipe() {
    let mut rig = Rig::new("v2", VOCAL);
    v1(&mut rig, false);
    rig.gestures = 0;
    v2(&mut rig, true);
    assert_eq!(rig.pieces(VOCAL), 15, "five recordings are fifteen pieces after the choosing");
}

#[test]
fn v3_a_word_is_moved_and_another_stretched_on_its_own_piece() {
    let mut rig = Rig::new("v3", VOCAL);
    v1(&mut rig, false);
    v2(&mut rig, false);
    rig.gestures = 0;
    rig.view(80.0, 2.5);
    rig.shot("before", &[VOCAL, DOUBLE]);

    // Step 1: the third word of the line (take 2, after the cut near bar 4) is early. It
    // shares a piece with the fourth: cut between them on the take's lane, then move it.
    rig.key(Key::Num2, NONE);
    rig.click(rig.take(VOCAL, "Take 2", 4.5));
    rig.key(Key::Num1, NONE);
    let (word, next) = (rig.piece(VOCAL, "Take 2", 4.2).id, rig.piece(VOCAL, "Take 2", 4.7).clone());
    let before_it = rig.piece(VOCAL, "Take 3", 3.8).clone();
    let at = rig.take(VOCAL, "Take 2", 4.25);
    rig.drag(at, at + vec2(0.12 * 80.0, 0.0), CMD);
    let moved = rig.comp(VOCAL).item(word).unwrap().clone();
    assert!((moved.start - (bar(4.0) - 0.1 + 0.12)).abs() < 1e-4 && (moved.end() - (bar(4.5) + 0.12)).abs() < 1e-4);
    assert_eq!(rig.piece(VOCAL, "Take 3", 3.8), &before_it, "the piece before it is as it was");
    assert_eq!(rig.comp(VOCAL).item(next.id), Some(&next), "the piece after it is as it was");
    // What is heard around it: silence behind it, and it now overlaps the next piece.
    let cuts = rig.comp(VOCAL).cuts();
    assert!(
        cuts.iter().any(|c| c.left == word && (c.fade - 0.12).abs() < 1e-4),
        "it crossfades into the next piece over its overlap: {cuts:?}"
    );
    assert!(!cuts.iter().any(|c| c.right == word), "the cut before it is gone: there is a gap");
    let gap = rig.plays(VOCAL);
    assert!(gap.iter().all(|p| p.2 <= 3.95 || p.1 >= 4.01), "nothing is heard in the gap: {gap:?}");
    rig.shot("the-early-word-moved-later", &[VOCAL, DOUBLE]);

    // Step 2: the fourth word stops short. Trim its piece to the word, then stretch it.
    let edge = |rig: &Rig| {
        let r = rig.rect(VOCAL, next.id);
        pos2(r.right() - 2.0, r.center().y)
    };
    let from = edge(&rig);
    rig.drag(from, pos2(rig.app.layout.x(bar(4.75)), from.y), NONE);
    assert_eq!(rig.comp(VOCAL).item(next.id).unwrap().end(), bar(4.75));
    let from = edge(&rig);
    rig.drag(from, pos2(rig.app.layout.x(bar(4.5) + 0.83), from.y), ALT_CMD);
    let long = rig.comp(VOCAL).item(next.id).unwrap().clone();
    assert!((long.end() - (bar(4.5) + 0.83)).abs() < 0.01 && (1.0 / long.rate - 1.66).abs() < 0.02, "stretched: {long:?}");
    assert!(rig.texts().iter().any(|t| t.starts_with("Take 2  x1.6")), "the stretch is named on the piece: {:?}", rig.texts());
    rig.shot("the-short-word-stretched", &[VOCAL, DOUBLE]);

    // Step 3: what happened to the cuts.
    let cuts = rig.comp(VOCAL).cuts();
    assert!(
        !cuts.iter().any(|c| c.left == next.id),
        "the cut at bar 5 is gone: the stretched piece no longer reaches the next line"
    );
    assert_eq!(rig.piece(VOCAL, "Take 4", 5.5).start, bar(5.0), "the next line did not move");

    // And a gap filled on purpose: a double-click on a take beneath it.
    rig.double_click(rig.take(VOCAL, "Take 1", 4.96));
    let fill = rig.plays(VOCAL);
    assert!(
        fill.iter().any(|p| p.0 == "Take 1" && (p.1 - 4.915).abs() < 0.001 && p.2 == 5.0),
        "take 1 plays in the gap, and only there: {fill:?}"
    );
    rig.shot("the-gap-before-bar-5-filled-from-take-1", &[VOCAL, DOUBLE]);
}

#[test]
fn v4_a_level_and_a_move_belong_to_the_piece_and_come_back_with_it() {
    let mut rig = Rig::new("v4", VOCAL);
    v1(&mut rig, false);
    v2(&mut rig, false);
    rig.gestures = 0;
    rig.view(80.0, 3.5);

    // Step 1: the line at bars 5-6 (take 4) into its words, one down, one up.
    rig.key(Key::Num2, NONE);
    for b in [5.5, 6.0, 6.5] {
        rig.click(rig.take(VOCAL, "Take 4", b));
    }
    rig.key(Key::Num1, NONE);
    let gain = |rig: &Rig, b: f64| {
        let r = rig.rect(VOCAL, rig.piece(VOCAL, "Take 4", b).id);
        pos2(r.center().x, r.top() + 4.0)
    };
    let at = gain(&rig, 5.75);
    rig.drag(at, at + vec2(0.0, 24.0), NONE);
    let at = gain(&rig, 6.25);
    rig.drag(at, at - vec2(0.0, 12.0), NONE);
    let (down, up) = (rig.piece(VOCAL, "Take 4", 5.75).clone(), rig.piece(VOCAL, "Take 4", 6.25).clone());
    assert!((20.0 * down.gain.log10() + 6.0).abs() < 0.01 && (20.0 * up.gain.log10() - 3.0).abs() < 0.01);
    let texts = rig.texts();
    assert!(texts.iter().any(|t| t == "Take 4  -6.0 dB") && texts.iter().any(|t| t == "Take 4  +3.0 dB"), "{texts:?}");
    assert_eq!(rig.pieces(VOCAL), 18, "three cuts, in take 4 only");
    rig.shot("words-cut-and-levelled", &[VOCAL]);

    // Step 2: the word that was turned down is also moved a little later ...
    let at = rig.take(VOCAL, "Take 4", 5.75);
    rig.drag(at, at + vec2(8.0, 0.0), CMD);
    assert!((rig.comp(VOCAL).item(down.id).unwrap().start - (bar(5.5) + 0.1)).abs() < 1e-6);
    let moved = rig.app.proj.clone();
    rig.shot("the-quiet-word-moved", &[VOCAL]);
    // ... and then another attempt is chosen for it: a double-click on take 5 under it.
    rig.double_click(rig.take(VOCAL, "Take 5", 5.8));
    let new = rig.piece(VOCAL, "Take 5", 5.8).clone();
    assert!(new.active && new.gain == 1.0, "the new choice has its own level: the -6 dB stayed with the old piece");
    assert_eq!(new.to_content(bar(5.8)), bar(5.8), "and its own timing: it is heard where it was sung");
    assert!(
        (new.start - (bar(5.5) + 0.1)).abs() < 1e-6 && (new.end() - (bar(6.0) + 0.1)).abs() < 1e-6,
        "over the stretch the moved word played"
    );
    let old = rig.comp(VOCAL).item(down.id).unwrap().clone();
    assert_eq!(
        &old,
        &Item {
            active: false,
            ..moved.tracks[VOCAL].items.iter().find_map(|i| i.comp.as_ref()).unwrap().item(down.id).unwrap().clone()
        },
        "the old piece is untouched but silent"
    );
    assert_eq!(rig.pieces(VOCAL), 20);
    rig.shot("another-attempt-for-the-word", &[VOCAL]);

    // The tenth of a second the moved word left behind is still silent. Fill it: a
    // double-click on take 5 in the gap.
    rig.double_click(rig.take(VOCAL, "Take 5", 5.52));
    let filled = rig.piece(VOCAL, "Take 5", 5.8).clone();
    assert!(
        (filled.start - bar(5.5)).abs() < 1e-6 && (filled.end() - (bar(6.0) + 0.1)).abs() < 1e-6,
        "one piece of take 5 from 5.5: {filled:?}"
    );
    assert_eq!(rig.pieces(VOCAL), 20);
    rig.shot("the-gap-filled", &[VOCAL]);

    // Back: a double-click on the old piece. The project is what it was before take 5 was chosen.
    rig.double_click(rig.take(VOCAL, "Take 4", 5.8));
    assert!(rig.app.proj.tracks == moved.tracks, "level, timing, edges and the gap: all as they were");
    rig.shot("and-back", &[VOCAL]);
}

#[test]
fn v5_the_comped_verse_moves_and_copies_as_one_item_and_flattens_to_one_item() {
    let mut rig = Rig::new("v5", VOCAL);
    v1(&mut rig, false);
    v2(&mut rig, false);
    rig.gestures = 0;
    rig.view(23.0, 0.0);

    // Step 1: the verse with everything in it, half a bar later. The verse is the comp; the
    // ends that ran over are items beside it, in the way and not wanted: click, Del, twice.
    rig.key(Key::Num1, NONE);
    for b in [0.75, 10.0] {
        rig.click(rig.row(VOCAL, b));
        rig.key(Key::Delete, NONE);
    }
    assert_eq!(rig.track(VOCAL).items.len(), 1);
    rig.shot("the-ends-that-ran-over-deleted", &[VOCAL]);
    let was = rig.plays(VOCAL);
    let count = rig.pieces(VOCAL);
    let inside = rig.comp(VOCAL).clone();
    // Then one drag.
    rig.drag(rig.row(VOCAL, 2.0), rig.row(VOCAL, 2.5), NONE);
    let later: Plays = was.iter().map(|(n, a, b)| (n.clone(), a + 0.5, b + 0.5)).collect();
    assert_eq!(rig.plays(VOCAL), later);
    assert_eq!(rig.comp(VOCAL), &inside, "nothing inside the comp changed");
    rig.shot("the-verse-half-a-bar-later", &[VOCAL]);

    // Step 2: a copy for the second verse, sixteen bars on, and one other choice in it.
    rig.drag(rig.row(VOCAL, 2.5), rig.row(VOCAL, 18.5), ALT);
    let copy: Plays = later.iter().map(|(n, a, b)| (n.clone(), a + 16.0, b + 16.0)).collect();
    assert_eq!(rig.plays(VOCAL), [later.clone(), copy.clone()].concat());
    assert_eq!((rig.track(VOCAL).items.len(), rig.pieces(VOCAL)), (2, 2 * count));
    rig.shot("copied-as-a-second-verse", &[VOCAL]);
    rig.double_click(rig.row(VOCAL, 22.5));
    assert_eq!(rig.app.open[VOCAL], Some(rig.comp_at(VOCAL, 22.5).id), "the copy is open, and the first verse closed");
    rig.double_click(rig.take(VOCAL, "Take 5", 22.5));
    let heard = rig.plays(VOCAL);
    assert_eq!(heard[..later.len()], later, "the first verse is as it was");
    assert_eq!(rig.comp(VOCAL), &inside);
    assert!(heard.contains(&("Take 5".to_string(), 21.5, 23.5)) && !heard.contains(&("Take 4".to_string(), 21.5, 23.5)));
    rig.shot("another-choice-in-the-copy", &[VOCAL]);

    // Step 3: the first verse as one plain item. Click it, F.
    let render_verse =
        |rig: &Rig| render(&rig.track(VOCAL).played(), &rig.app.bank, 8000.0, bar(1.0), (bar(9.0) * 8000.0) as usize);
    let before = render_verse(&rig);
    rig.click(rig.row(VOCAL, 2.5));
    rig.key(Key::F, NONE);
    let worst = before.iter().zip(render_verse(&rig)).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(before.iter().any(|s| s.abs() > 0.2) && worst < 0.02, "the flat item sounds as the comp did: {worst}");
    let heard = rig.plays(VOCAL);
    assert_eq!(heard[0], ("Flat 1".to_string(), 1.5, 9.5));
    assert_eq!(heard.len(), 1 + copy.len());
    let flat = rig.track(VOCAL).items.iter().find(|i| i.name == "Flat 1").unwrap();
    assert!(flat.comp.is_none(), "one plain item");
    rig.shot("the-first-verse-flattened", &[VOCAL]);

    // And the second verse tidied without a render: what does not play is deleted.
    rig.click(rig.row(VOCAL, 18.5));
    rig.key(Key::K, NONE);
    assert_eq!(rig.plays(VOCAL), heard, "clean up changes nothing that is heard");
    assert_eq!(rig.pieces(VOCAL), heard.len());
    rig.shot("cleaned-up", &[VOCAL]);
}

#[test]
fn v6_a_word_copied_from_a_take_that_is_not_chosen_is_heard_where_it_lands() {
    let mut rig = Rig::new("v6", VOCAL);
    v1(&mut rig, false);
    v2(&mut rig, false);
    rig.gestures = 0;
    rig.view(80.0, 3.5);
    let was = rig.plays(VOCAL);
    let count = rig.pieces(VOCAL);

    // Step 1: a good word in take 3, which is not heard there: cut before and after it.
    rig.key(Key::Num2, NONE);
    rig.click(rig.take(VOCAL, "Take 3", 5.0));
    rig.click(rig.take(VOCAL, "Take 3", 5.5));
    let word = rig.piece(VOCAL, "Take 3", 5.25).clone();
    assert_eq!((word.start, word.end(), word.active), (bar(5.0), bar(5.5), false));
    assert_eq!(rig.plays(VOCAL), was, "nothing that is heard changed");
    rig.shot("a-word-cut-out-of-take-3", &[VOCAL]);

    // Step 2: copy it to bar 7, where the same word is sung. Alt-drag.
    rig.key(Key::Num1, NONE);
    rig.drag(rig.take(VOCAL, "Take 3", 5.25), rig.take(VOCAL, "Take 3", 7.25), ALT);
    let heard = rig.plays(VOCAL);
    assert_eq!(heard[5..8], plays(&[("Take 4", 5.0, 7.0), ("Take 3", 7.0, 7.5), ("Take 1", 7.5, 9.0)]), "{heard:?}");
    let copy = rig.comp(VOCAL).lanes.last().unwrap().items[0].clone();
    assert!(
        copy.active && copy.id != word.id && copy.offset == word.offset,
        "the copy plays the word, though the word itself does not"
    );
    let comp = rig.comp(VOCAL);
    assert_eq!(
        comp.lanes[comp.lane_of(copy.id).unwrap()].name,
        "Copies",
        "take 3 has its own singing at bar 7, so the copy has a lane of copies"
    );
    assert_eq!(rig.piece(VOCAL, "Take 3", 5.25), &word, "the word it was copied from is as it was");
    assert_eq!(
        rig.pieces(VOCAL),
        count + 2 + 1,
        "two cuts for the word, and the copy; what it silenced joined the silent piece beside it"
    );
    rig.shot("the-word-copied-to-bar-7", &[VOCAL]);

    // Step 3: the copy a little down. The level is the piece's.
    let r = rig.rect(VOCAL, copy.id);
    let at = pos2(r.center().x, r.top() + 4.0);
    rig.drag(at, at + vec2(0.0, 12.0), NONE);
    let copy = rig.comp(VOCAL).item(copy.id).unwrap().clone();
    assert!((20.0 * copy.gain.log10() + 3.0).abs() < 0.01);
    assert_eq!(rig.piece(VOCAL, "Take 3", 5.25).gain, 1.0, "the word it was copied from keeps its level");
    assert!(rig.texts().iter().any(|t| t == "Take 3  -3.0 dB"), "{:?}", rig.texts());
    rig.shot("the-copy-turned-down", &[VOCAL]);
    rig.key(Key::L, NONE);
    rig.shot("closed-what-plays", &[VOCAL]);
}

#[test]
fn the_session_the_spike_opens_with_is_g1_and_v1() {
    let bank = bank();
    let mut rig = Rig::new("session", GUITAR);
    rig.app = App::new(demo::session(&bank), bank);
    rig.app.mute = true;
    rig.frame(vec![], NONE);
    assert_eq!(
        rig.plays(GUITAR),
        plays(&[
            ("Take 1", 1.0, 5.0),
            ("Take 3", 5.0, 7.0),
            ("Take 1", 7.0, 11.0),
            ("Take 4", 11.0, 13.0),
            ("Take 1", 13.0, 17.0)
        ])
    );
    assert_eq!(rig.plays(VOCAL), session());
    assert_eq!(rig.app.open[GUITAR], Some(rig.track(GUITAR).items[0].id), "a comp is open on each track");
    assert_eq!(rig.app.open[VOCAL], Some(rig.comp_at(VOCAL, 2.0).id));
    rig.shot("as-it-opens", &[GUITAR, VOCAL, DOUBLE]);

    // The whole window, with the pointer on a cut: the bar of tools and keys, and the status line.
    rig.hover(rig.row(GUITAR, 5.0), NONE);
    assert!(rig.app.status.starts_with("A cut: drag moves it"), "{}", rig.app.status);
    let texts = rig.texts();
    assert!(texts.iter().any(|t| t == "4 Comp") && texts.iter().any(|t| t == "punch off"), "{texts:?}");
    let image = rig.renderer.render(&rig.ctx, &rig.output).unwrap();
    let image = image::imageops::resize(&image, 1440, 900, image::imageops::FilterType::Triangle);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("scenarios/session/02-the-whole-window.png");
    image.save(path).unwrap();
}

#[test]
fn a_comp_is_an_item_and_the_gestures_the_scenarios_do_not_use_work_too() {
    let bank = bank();
    let mut rig = Rig::new("other", GUITAR);
    rig.app = App::new(demo::session(&bank), bank);
    rig.app.mute = true;
    rig.view(30.0, 0.0);
    let was = rig.plays(GUITAR);
    let comp = rig.track(GUITAR).items[0].id;

    // The comp's own edge, level and fade, on the track's row.
    let r = rig.app.layout.row_rect(GUITAR, &rig.track(GUITAR).items[0]);
    rig.drag(pos2(r.right() - 2.0, r.center().y), pos2(rig.app.layout.x(bar(15.0)), r.center().y), NONE);
    assert_eq!(
        rig.plays(GUITAR).last(),
        Some(&("Take 1".to_string(), 13.0, 15.0)),
        "trimmed in: the takes are cut off, not changed"
    );
    let r = rig.app.layout.row_rect(GUITAR, &rig.track(GUITAR).items[0]);
    rig.drag(pos2(r.right() - 2.0, r.center().y), pos2(rig.app.layout.x(bar(17.0)), r.center().y), NONE);
    assert_eq!(rig.plays(GUITAR), was, "trimmed out again: what it was");
    let r = rig.app.layout.row_rect(GUITAR, &rig.track(GUITAR).items[0]);
    rig.drag(pos2(r.right() - 2.0, r.center().y), pos2(rig.app.layout.x(bar(19.0)), r.center().y), NONE);
    assert_eq!(
        rig.plays(GUITAR).last(),
        Some(&("Take 1".to_string(), 13.0, 17.25)),
        "and further out: the half second the long take was recorded beyond its end, and no more"
    );
    rig.key(Key::Z, CMD);
    let r = rig.app.layout.row_rect(GUITAR, &rig.track(GUITAR).items[0]);
    rig.drag(pos2(r.center().x, r.top() + 4.0), pos2(r.center().x, r.top() + 28.0), NONE);
    rig.drag(r.right_top() + vec2(-4.0, 4.0), r.right_top() + vec2(-64.0, 4.0), NONE);
    let it = rig.track(GUITAR).items[0].clone();
    assert!(
        (20.0 * it.gain.log10() + 6.0).abs() < 0.01 && (it.fade_out - 64.0 / 30.0).abs() < 1e-4,
        "{} {}",
        it.gain,
        it.fade_out
    );
    assert!(rig.texts().iter().any(|t| t == "Comp, 4 takes  -6.0 dB"), "{:?}", rig.texts());
    let quiet = rig.track(GUITAR).played();
    assert!(quiet.iter().all(|s| (s.gain - it.gain).abs() < 1e-6), "the comp's level is on everything it plays");

    // M: the whole comp is silent, and plays again.
    rig.click(rig.strip(GUITAR, 9.0));
    assert_eq!(rig.app.sel, Sel { track: GUITAR, comp: None, ids: vec![comp] });
    rig.key(Key::M, NONE);
    assert!(rig.plays(GUITAR).is_empty());
    rig.key(Key::M, NONE);
    assert_eq!(rig.plays(GUITAR), was);

    // The Split tool on the row cuts the comp: each half keeps the takes it has anything of.
    rig.key(Key::Num2, NONE);
    rig.click(rig.row(GUITAR, 9.0));
    assert_eq!(rig.plays(GUITAR).len(), was.len() + 1);
    let takes: Vec<usize> = rig.track(GUITAR).items.iter().map(|i| i.comp.as_ref().map_or(1, |c| c.lanes.len())).collect();
    assert_eq!(takes, [3, 2], "the punches at 5-6 on the left, the fix at 11-12 on the right");
    rig.key(Key::Z, CMD);
    rig.click(rig.row(GUITAR, 3.0));
    assert!(rig.track(GUITAR).items.iter().any(|i| i.comp.is_none()), "a half with only the long take in it is a plain item");
    rig.key(Key::Z, CMD);
    assert_eq!(rig.plays(GUITAR), was);
    rig.key(Key::Num1, NONE);

    // Inside: fades at the top corners of a piece, on its lane.
    let r = rig.rect(GUITAR, rig.piece(GUITAR, "Take 3", 6.0).id);
    rig.drag(r.left_top() + vec2(4.0, 4.0), r.left_top() + vec2(34.0, 4.0), NONE);
    rig.drag(r.right_top() + vec2(-4.0, 4.0), r.right_top() + vec2(-49.0, 4.0), NONE);
    let it = rig.piece(GUITAR, "Take 3", 6.0).clone();
    assert!(
        (it.fade_in - 34.0 / 30.0).abs() < 1e-4 && (it.fade_out - 49.0 / 30.0).abs() < 1e-4,
        "{} {}",
        it.fade_in,
        it.fade_out
    );

    // M on a piece: silence, nothing comes up instead. M again: it plays.
    rig.click(rig.take(GUITAR, "Take 3", 6.0));
    rig.key(Key::M, NONE);
    assert_eq!(rig.plays(GUITAR), [&was[..1], &was[2..]].concat(), "silence between bars 5 and 7");
    rig.key(Key::M, NONE);
    assert_eq!(rig.plays(GUITAR), was);

    // Alt-drag of a piece: a copy on its own take's lane where that is free, heard there.
    rig.drag(rig.take(GUITAR, "Take 4", 12.0), rig.take(GUITAR, "Take 4", 15.0), ALT);
    let heard = rig.plays(GUITAR);
    assert!(heard.contains(&("Take 4".to_string(), 14.0, 16.0)), "{heard:?}");
    assert_eq!(rig.comp(GUITAR).lanes.len(), 4, "no lane of copies was needed");

    // Alt with the Split tool cuts every take; S cuts the selection at the playhead.
    let count = rig.pieces(GUITAR);
    rig.key(Key::Num2, NONE);
    rig.click_with(rig.take(GUITAR, "Take 2", 6.0), ALT);
    assert_eq!(rig.pieces(GUITAR), count + 3, "the long take and both punches are cut at bar 6");
    rig.key(Key::Num1, NONE);
    rig.click(rig.take(GUITAR, "Take 1", 9.0));
    rig.playhead(9.0);
    rig.key(Key::S, NONE);
    assert_eq!(rig.pieces(GUITAR), count + 4);
    rig.key(Key::Z, CMD);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.pieces(GUITAR), count);

    // Deleting a take's last piece removes the take; one take left is a plain item again.
    rig.click(rig.header(VOCAL));
    for name in ["Take 5", "Take 4", "Take 3", "Take 3", "Take 3", "Take 1"] {
        let lane = rig.comp(VOCAL).lanes.iter().find(|l| l.name == name).unwrap();
        let b = lane.items[0].start / BAR + 0.1;
        rig.click(rig.take(VOCAL, name, b));
        rig.key(Key::Delete, NONE);
    }
    assert!(rig.track(VOCAL).items.iter().all(|i| i.comp.is_none()), "take 2 alone: plain items");
    assert_eq!(
        rig.plays(VOCAL),
        plays(&[("Take 2", 0.5, 1.0), ("Take 2", 1.0, 3.0), ("Take 3", 9.0, 11.0)]),
        "its silent piece is a silent item"
    );
    assert_eq!(rig.track(VOCAL).items.len(), 4);
    assert_eq!(rig.app.layout.rows[VOCAL].1, 0, "the comp that was open is gone, and its lanes with it");
    for _ in 0..6 {
        rig.key(Key::Z, CMD);
    }

    // A recording that runs is drawn red.
    rig.click(rig.header(GUITAR));
    rig.playhead(18.0);
    rig.key(Key::R, NONE);
    rig.app.playhead = bar(20.0);
    rig.hover(r.left_top() + vec2(4.0, 4.0), NONE);
    assert!(rig.texts().iter().any(|t| t == "recording"));
    rig.shot("a-comp-with-a-level-and-a-fade-and-a-recording-that-runs", &[GUITAR, VOCAL]);
    rig.app.playhead = bar(20.0);
    rig.key(Key::Space, NONE);
    assert!(rig.plays(GUITAR).contains(&("Take 5".to_string(), 18.0, 20.0)), "{:?}", rig.plays(GUITAR));
    assert_eq!(rig.track(GUITAR).items.len(), 2, "on empty track beside the comp: a plain item");
}

// ---- what is particular to this model -----------------------------------------------------

#[test]
fn x1_a_long_recording_across_a_comp_a_gap_and_a_plain_item_lands_in_each_and_glue_makes_it_one() {
    let mut rig = Rig::new("x1", VOCAL);
    rig.view(40.0, 0.0);
    rig.click(rig.header(VOCAL));
    rig.record(1.0, 5.0);
    rig.record(7.0, 9.0);
    rig.record(1.0, 5.0);
    assert_eq!(rig.on(VOCAL), plays(&[("[Take 1 Take 3]", 1.0, 5.0), ("Take 2", 7.0, 9.0)]));
    rig.shot("a-comp-a-gap-and-a-plain-item", &[VOCAL]);

    // Step 1: one recording from bar 3 to bar 10, over all of it. Three gestures, as any recording.
    rig.record(3.0, 10.0);
    assert_eq!(
        rig.on(VOCAL),
        plays(&[
            ("[Take 1 Take 3 Take 4]", 1.0, 5.0),
            ("Take 4", 5.0, 7.0),
            ("[Take 2 Take 4]", 7.0, 9.0),
            ("Take 4", 9.0, 10.0)
        ]),
        "cut at every edge: a take in the comp, an item in the gap, the plain item a comp, an item after it"
    );
    assert_eq!(
        rig.plays(VOCAL),
        plays(&[("Take 3", 1.0, 3.0), ("Take 4", 3.0, 5.0), ("Take 4", 5.0, 7.0), ("Take 4", 7.0, 9.0), ("Take 4", 9.0, 10.0)])
    );
    let first = rig.comp_at(VOCAL, 2.0).id;
    assert_eq!(rig.app.open[VOCAL], Some(first), "the first comp it landed in is open");
    assert!(rig.app.note.starts_with("Recorded across edges"), "{}", rig.app.note);
    rig.shot("one-recording-across-all-of-it", &[VOCAL]);
    // Beyond the comp's edge there is only to look.
    rig.hover(rig.lane(VOCAL, 2, 8.0), NONE);
    assert!(rig.app.status.starts_with("Beyond the comp's edge"), "{}", rig.app.status);
    let before = rig.app.proj.clone();
    rig.double_click(rig.lane(VOCAL, 2, 8.0));
    rig.drag(rig.lane(VOCAL, 2, 6.0), rig.lane(VOCAL, 2, 8.0), NONE);
    assert!(rig.app.proj.tracks == before.tracks, "a double-click and a drag out there do nothing");
    rig.gestures = 0;

    // Step 2: the other comp. A double-click on it opens it and closes the first.
    rig.double_click(rig.row(VOCAL, 8.0));
    let second = rig.comp_at(VOCAL, 8.0).id;
    assert_eq!(rig.app.open[VOCAL], Some(second));
    assert_eq!(rig.app.layout.rows[VOCAL].1, 2, "two lanes now: this comp's takes");
    rig.shot("the-other-comp-open", &[VOCAL]);

    // Step 3: all of it as one thing. cmd-A, G.
    let heard = rig.plays(VOCAL);
    rig.key(Key::A, CMD);
    rig.key(Key::G, NONE);
    assert_eq!(rig.on(VOCAL), plays(&[("[Take 1 Take 3 Take 4 Take 2]", 1.0, 10.0)]));
    let take = rig.piece(VOCAL, "Take 4", 6.0);
    assert_eq!(
        (take.start, take.end(), take.active),
        (bar(3.0), bar(10.0), true),
        "the recording is one piece on one lane again"
    );
    assert_eq!(
        rig.plays(VOCAL),
        plays(&[("Take 3", 1.0, 3.0), ("Take 4", 3.0, 10.0)]),
        "and what is heard is what was heard: {heard:?}"
    );
    rig.shot("glued-into-one-comp", &[VOCAL]);

    // Or not: without the glue, the end that ran over is an item to delete. Click, Del.
    rig.key(Key::Z, CMD);
    rig.gestures = 0;
    rig.click(rig.row(VOCAL, 9.5));
    rig.key(Key::Delete, NONE);
    assert_eq!(rig.on(VOCAL).len(), 3);
    rig.shot("or-the-end-that-ran-over-deleted", &[VOCAL]);
}

#[test]
fn x2_a_comps_edge_dragged_outward_brings_in_more_of_its_takes_to_choose_from_and_pushes_its_neighbour() {
    let mut rig = Rig::new("x2", VOCAL);
    rig.view(40.0, 0.0);
    rig.click(rig.header(VOCAL));
    rig.record(1.0, 9.0);
    rig.record(5.0, 13.0);
    rig.record(7.0, 13.0);
    assert_eq!(rig.on(VOCAL), plays(&[("[Take 1 Take 2 Take 3]", 1.0, 9.0), ("[Take 2 Take 3]", 9.0, 13.0)]));
    let heard = plays(&[("Take 1", 1.0, 5.0), ("Take 2", 5.0, 7.0), ("Take 3", 7.0, 9.0), ("Take 3", 9.0, 13.0)]);
    assert_eq!(rig.plays(VOCAL), heard);
    rig.shot("two-comps-side-by-side-the-first-open", &[VOCAL]);
    let other = rig.comp_at(VOCAL, 12.0).comp.clone();

    // Step 1: the first comp's right edge, two bars out, pushing the other's. One ctrl-drag.
    rig.drag(rig.edge(VOCAL, 8.0, false), rig.row(VOCAL, 11.0), CTRL);
    assert_eq!(
        rig.on(VOCAL),
        plays(&[("[Take 1 Take 2 Take 3]", 1.0, 11.0), ("[Take 2 Take 3]", 11.0, 13.0)]),
        "one grew, one shrank"
    );
    assert_eq!(
        rig.plays(VOCAL),
        plays(&[("Take 1", 1.0, 5.0), ("Take 2", 5.0, 7.0), ("Take 3", 7.0, 11.0), ("Take 3", 11.0, 13.0)]),
        "what played at the edge plays on"
    );
    let second = rig.piece(VOCAL, "Take 2", 10.0);
    assert_eq!((second.start, second.end(), second.active), (bar(7.0), bar(11.0), false), "take 2 came along, silent as it was");
    assert_eq!(rig.piece(VOCAL, "Take 1", 9.1).end(), bar(9.0) + HANDLE, "take 1 as far as it was recorded");
    assert_eq!(rig.comp_at(VOCAL, 12.0).comp, other, "the comp that shrank lost nothing");
    rig.shot("the-edge-dragged-out-two-bars", &[VOCAL]);

    // Step 2: choose in what was revealed. Comp tool, a swipe along take 2.
    rig.key(Key::Num4, NONE);
    rig.drag(rig.take(VOCAL, "Take 2", 9.0), rig.take(VOCAL, "Take 2", 11.0), NONE);
    assert_eq!(
        rig.plays(VOCAL),
        plays(&[("Take 1", 1.0, 5.0), ("Take 2", 5.0, 7.0), ("Take 3", 7.0, 9.0), ("Take 2", 9.0, 11.0), ("Take 3", 11.0, 13.0)])
    );
    rig.shot("another-take-chosen-in-what-was-revealed", &[VOCAL]);

    // Step 3: and back. The edge in again leaves a gap; the other comp's edge brings back
    // what it had, and the first comp keeps its choice out there, dimmed.
    rig.key(Key::Num1, NONE);
    rig.drag(rig.edge(VOCAL, 10.0, false), rig.row(VOCAL, 9.0), NONE);
    assert!(rig.plays(VOCAL).iter().all(|p| p.2 <= 9.0 || p.1 >= 11.0), "a gap where the first comp was");
    rig.shot("the-edge-back-in-leaves-a-gap", &[VOCAL]);
    rig.drag(rig.edge(VOCAL, 12.0, true), rig.row(VOCAL, 9.0), CTRL);
    assert_eq!(rig.plays(VOCAL), heard, "as it was heard at the start");
    assert_eq!(rig.comp_at(VOCAL, 12.0).comp, other);
    rig.shot("the-other-comps-edge-brings-back-what-it-had", &[VOCAL]);
}

#[test]
fn x3_a_recording_through_a_crossfade_lands_in_both_items_and_one_comp_is_open_per_track() {
    let mut rig = Rig::new("x3", VOCAL);
    rig.view(80.0, 0.5);
    rig.click(rig.header(VOCAL));
    rig.record(1.0, 5.0);
    rig.record(5.0, 9.0);
    // The second take half a bar earlier: the two crossfade from bar 4.5 to bar 5.
    rig.drag(rig.row(VOCAL, 7.0), rig.row(VOCAL, 6.5), NONE);
    assert_eq!(rig.on(VOCAL), plays(&[("Take 1", 1.0, 5.0), ("Take 2", 4.5, 8.5)]));
    rig.shot("two-items-crossfaded", &[VOCAL]);

    rig.record(3.0, 7.0);
    assert_eq!(rig.on(VOCAL), plays(&[("[Take 1 Take 3]", 1.0, 5.0), ("[Take 2 Take 3]", 4.5, 8.5)]));
    assert_eq!(
        rig.plays(VOCAL),
        plays(&[("Take 1", 1.0, 3.0), ("Take 3", 3.0, 5.0), ("Take 3", 4.5, 7.0), ("Take 2", 7.0, 8.5)]),
        "the new take in both, over the crossfade in each"
    );
    let first = rig.comp_at(VOCAL, 2.0).id;
    assert_eq!(rig.app.open[VOCAL], Some(first));
    rig.shot("a-recording-through-the-crossfade", &[VOCAL]);
    let l = rig.app.layout.clone();
    let near = Rect::from_min_max(pos2(l.x(bar(3.5)), l.rows[VOCAL].0), pos2(l.x(bar(6.0)), l.block(VOCAL).bottom()));
    rig.look_at("the-crossfade-close-up", near);

    // The other comp: a double-click on its row, clear of the first. One comp per track is open.
    rig.double_click(rig.row(VOCAL, 7.5));
    assert_eq!(rig.app.open[VOCAL], Some(rig.comp_at(VOCAL, 7.5).id));
    rig.shot("the-comp-that-fades-in-open", &[VOCAL]);
    rig.look_at("the-crossfade-close-up-from-the-other-comp", near);

    // A comp on another track stays open beside it.
    rig.click(rig.header(GUITAR));
    rig.record(1.0, 5.0);
    rig.record(2.0, 4.0);
    assert!(rig.app.open[GUITAR].is_some() && rig.app.open[VOCAL].is_some());
    assert_eq!((rig.app.layout.rows[GUITAR].1, rig.app.layout.rows[VOCAL].1), (2, 2));
    rig.shot("a-comp-open-on-each-track", &[GUITAR, VOCAL]);
}

// ---- recording for real, as far as it goes without a device -------------------------------

#[test]
fn with_nothing_armed_a_real_recording_does_not_start_and_says_so() {
    let mut rig = Rig::new("nothing-armed", GUITAR);
    rig.app.live = true;
    rig.playhead(1.0);
    rig.key(Key::R, NONE);
    assert!(rig.app.rec.is_none() && !rig.app.playing);
    assert!(rig.app.note.starts_with("Nothing armed"), "{}", rig.app.note);
    assert!(rig.track(GUITAR).items.is_empty());
}

#[test]
fn the_armed_track_takes_the_recording_whichever_track_is_current() {
    let mut rig = Rig::new("armed", GUITAR);
    rig.click(rig.arm(VOCAL));
    assert_eq!(rig.app.armed, Some(VOCAL));
    rig.click(rig.header(GUITAR));
    rig.record(1.0, 3.0);
    assert!(rig.track(GUITAR).items.is_empty());
    assert_eq!(rig.plays(VOCAL), plays(&[("Take 1", 1.0, 3.0)]));
    // One track at a time: arming another moves it, and A on the armed one disarms.
    rig.click(rig.arm(GUITAR));
    assert_eq!(rig.app.armed, Some(GUITAR));
    rig.key(Key::A, NONE);
    assert_eq!(rig.app.armed, None);
    rig.key(Key::A, NONE);
    assert_eq!(rig.app.armed, Some(GUITAR), "A arms the current track");
}

#[test]
fn space_space_listens_and_comes_back_and_so_does_a_recording() {
    let mut rig = Rig::new("come-back", GUITAR);
    rig.playhead(3.0);
    rig.key(Key::Space, NONE);
    assert!(rig.app.playing);
    rig.app.playhead = bar(5.5);
    rig.key(Key::Space, NONE);
    assert!(!rig.app.playing);
    assert_eq!(rig.app.playhead, bar(3.0));
    rig.record(1.0, 3.0);
    assert_eq!(rig.app.playhead, bar(1.0));
    // A punch runs on past the right locator until Space, and comes back to where it started.
    rig.locators(5.0, 7.0);
    rig.key(Key::P, NONE);
    rig.punch();
    assert_eq!(rig.app.playhead, bar(4.0));
    assert!(rig.plays(GUITAR).contains(&("Take 2".to_string(), 5.0, 7.0)), "{:?}", rig.plays(GUITAR));
}

#[test]
fn brackets_move_the_playhead_a_bar_and_with_shift_set_the_locators() {
    let mut rig = Rig::new("brackets", GUITAR);
    rig.app.playhead = bar(3.5);
    for (key, to) in [(Key::OpenBracket, 3.0), (Key::OpenBracket, 2.0), (Key::CloseBracket, 3.0), (Key::CloseBracket, 4.0)] {
        rig.key(key, NONE);
        assert_eq!(rig.app.playhead, bar(to), "{key:?}");
    }
    rig.key(Key::OpenCurlyBracket, SHIFT);
    rig.key(Key::CloseBracket, NONE);
    rig.key(Key::CloseBracket, SHIFT);
    assert_eq!((rig.app.loc, rig.app.playhead), ((bar(4.0), bar(5.0)), bar(5.0)));
    // Not while recording: the take is placed by where the playhead was when it began.
    rig.key(Key::R, NONE);
    rig.key(Key::OpenBracket, NONE);
    assert!(rig.app.playhead > bar(5.0), "it runs on");
    rig.app.playhead = bar(6.0);
    rig.key(Key::R, NONE);
    assert_eq!(rig.plays(GUITAR), plays(&[("Take 1", 5.0, 6.0)]));
}

#[test]
fn c_turns_the_click_on_and_off_and_the_top_bar_says_which() {
    let mut rig = Rig::new("click", GUITAR);
    assert!(rig.texts().iter().any(|t| t == "click off"));
    rig.key(Key::C, NONE);
    assert!(rig.app.click);
    assert!(rig.texts().iter().any(|t| t == "click on"));
    rig.key(Key::C, NONE);
    assert!(!rig.app.click);
}

#[test]
fn a_real_take_lands_as_a_simulated_one_does_where_it_was_played() {
    let mut rig = Rig::new("real-take", GUITAR);
    rig.view(30.0, 0.0);
    rig.click(rig.arm(VOCAL));
    rig.key(Key::C, NONE);
    // What R does with an input device, with the take handed over instead: two bars of a
    // slow sine at 48 kHz, from bar 1.
    rig.app.live = true;
    rig.app.rec_track = VOCAL;
    rig.app.rec = Some(bar(1.0));
    let sine = |t: f64| (0.5 * (t * 3.0 * std::f64::consts::TAU).sin()) as f32;
    let mut take = Take::new(48_000.0, RATE, None);
    let input: Vec<f32> = (0..192_000).map(|i| sine(i as f64 / 48_000.0)).collect();
    input.chunks(512).for_each(|c| take.feed(c));
    rig.app.take = Some(take);
    rig.app.playhead = bar(3.0);
    rig.hover(rig.arm(VOCAL), NONE);
    assert!(rig.texts().iter().any(|t| t == "Double"));
    assert!(rig.texts().iter().any(|t| t == "no comp, armed"), "{:?}", rig.texts());
    assert!(!rig.texts().iter().any(|t| t == "simulated recording"));
    rig.shot("a-real-take-that-runs", &[GUITAR, VOCAL]);
    let bar_rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1440.0, 34.0));
    rig.look_at("the-top-bar", bar_rect);

    let sources = rig.app.bank.sources.len();
    rig.key(Key::R, NONE);
    assert_eq!(rig.app.bank.sources.len(), sources + 1);
    assert_eq!(rig.plays(VOCAL), plays(&[("Take 1", 1.0, 3.0)]));
    // A quarter of a period in: the top of the sine, where it was played.
    let t = bar(1.0) + 1.0 / 12.0;
    let heard = render(&rig.track(VOCAL).played(), &rig.app.bank, RATE, t, 1)[0];
    assert!((heard - 0.5).abs() < 0.01, "{heard}");

    // A second take over the first: a comp, by the same model call.
    rig.app.rec = Some(bar(1.5));
    let mut take = Take::new(48_000.0, RATE, None);
    take.feed(&input[..96_000]);
    rig.app.take = Some(take);
    rig.app.playhead = bar(2.5);
    rig.key(Key::R, NONE);
    assert_eq!(rig.plays(VOCAL), plays(&[("Take 1", 1.0, 1.5), ("Take 2", 1.5, 2.5), ("Take 1", 2.5, 3.0)]));
    rig.shot("a-second-real-take-over-the-first", &[VOCAL]);
}

// ---- the rubber band ----------------------------------------------------------------------

/// What is selected, by name and the bars it lies over, in order of time.
fn selected(rig: &Rig) -> Plays {
    let round = |t: f64| (t / BAR * 1000.0).round() / 1000.0;
    let all = rig.all(rig.app.sel.track);
    let found = rig.app.sel.ids.iter().filter_map(|id| all.iter().find(|(i, ..)| i.id == *id));
    let mut out: Plays = found.map(|(i, a, b)| (i.name.clone(), round(*a), round(*b))).collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    out
}

#[test]
fn a_rubber_band_from_empty_space_selects_the_items_it_touches_and_with_shift_adds_to_them() {
    let mut rig = Rig::new("band-items", VOCAL);
    rig.view(30.0, 0.0);
    rig.click(rig.header(VOCAL));
    for (a, b) in [(1.0, 3.0), (4.0, 6.0), (7.0, 9.0)] {
        rig.record(a, b);
    }
    let before = rig.app.proj.clone();
    let down = vec2(0.0, 6.0);
    rig.drag(rig.row(VOCAL, 3.5), rig.row(VOCAL, 8.0) + down, NONE);
    assert_eq!(selected(&rig), plays(&[("Take 2", 4.0, 6.0), ("Take 3", 7.0, 9.0)]));
    assert_eq!((rig.app.sel.track, rig.app.sel.comp), (VOCAL, None));
    rig.drag(rig.row(VOCAL, 3.5), rig.row(VOCAL, 2.0) + down, SHIFT);
    assert_eq!(selected(&rig).len(), 3, "shift adds what the band touches");
    rig.drag(rig.row(VOCAL, 6.5), rig.row(VOCAL, 8.0) + down, NONE);
    assert_eq!(selected(&rig), plays(&[("Take 3", 7.0, 9.0)]), "without shift it starts over");
    rig.click(rig.row(VOCAL, 3.5));
    assert!(rig.app.sel.ids.is_empty(), "a click on empty space still selects nothing");
    assert!(rig.app.proj == before, "a band changes nothing in the project");
}

#[test]
fn a_rubber_band_on_the_takes_of_an_open_comp_selects_the_pieces_it_touches() {
    let mut rig = Rig::new("band-pieces", GUITAR);
    g1(&mut rig, false);
    let before = rig.app.proj.clone();
    // From where take 2 has nothing, down to take 4 and across bars 3 to 12.
    rig.drag(rig.take(GUITAR, "Take 2", 3.0), rig.take(GUITAR, "Take 4", 12.0), NONE);
    assert_eq!(rig.app.sel.comp, Some(rig.comp_at(GUITAR, 3.0).id));
    assert_eq!(selected(&rig), plays(&[("Take 2", 5.0, 7.0), ("Take 3", 5.0, 7.0), ("Take 4", 11.0, 13.0)]));
    assert!(rig.app.proj == before, "a band changes nothing in the project");
}
