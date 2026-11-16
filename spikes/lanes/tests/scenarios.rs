//! The scenarios of `spikes/SCENARIOS.md`, played on the real `App::frame` with a simulated
//! pointer and keyboard, drawn offscreen through wgpu, no audio device. Each step asserts
//! what plays and writes a picture to `target/tmp/scenarios/<scenario>/<nn>-<what>.png`,
//! and says how many gestures it took (a click, a drag or a key each count as one).
//!
//! Positions are in bars: bar 1 is at two seconds, "bars 5-6" is from bar 5 to bar 7.
//! Two things are set without a gesture, because they are not one: the camera (zoom and
//! scroll), and the time that passes while a recording runs.

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::{LazyRenderer, TestRenderer};
use moody_lanes_spike::audio::{BAR, Bank, RATE, render};
use moody_lanes_spike::demo::{self, bar};
use moody_lanes_spike::model::*;
use moody_lanes_spike::rec::Take;
use moody_lanes_spike::ui::{App, Hit};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: false };
const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };
const SHIFT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: false };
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
    /// The empty session, with only the lanes of `track` shown.
    fn new(scenario: &'static str, track: usize) -> Self {
        let bank = bank();
        let mut app = App::new(demo::empty(&bank), bank);
        app.mute = true;
        app.open = vec![false; 3];
        app.open[track] = true;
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
        self.gestures += 1;
        self.hover(p, NONE);
        self.button(p, true, NONE);
        self.button(p, false, NONE);
        self.button(p, true, NONE);
        self.button(p, false, NONE);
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

    /// On the track's last lane, where it has nothing: where a rubber band over every lane
    /// can start.
    fn bottom(&self, track: usize, b: f64) -> Pos2 {
        let at = self.lane(track, self.app.layout.rows[track].1 - 1, b);
        assert!(matches!(self.app.hit(at), Hit::Lane { .. }), "the last lane has something at bar {b}");
        at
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

    fn plays(&self, track: usize) -> Plays {
        let round = |t: f64| (t / BAR * 1000.0).round() / 1000.0;
        self.track(track).sounding().iter().map(|i| (i.name.clone(), round(i.start), round(i.end()))).collect()
    }

    /// The piece of `name` on the track that lies over bar `b`.
    fn piece(&self, track: usize, name: &str, b: f64) -> &Item {
        let t = bar(b);
        self.track(track)
            .items()
            .find(|i| i.name == name && i.start <= t && i.end() > t)
            .unwrap_or_else(|| panic!("no piece of {name} at bar {b}"))
    }

    fn pieces(&self, track: usize) -> usize {
        self.track(track).items().count()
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
            self.app.proj.tracks.iter().map(|t| t.items().count()).sum::<usize>()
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
        rig.shot("the-long-take", &[GUITAR]);
    }

    rig.locators(5.0, 7.0);
    rig.key(Key::P, NONE);
    rig.punch();
    if shots {
        assert_eq!(rig.plays(GUITAR), plays(&[("Take 1", 1.0, 5.0), ("Take 2", 5.0, 7.0), ("Take 1", 7.0, 17.0)]));
        rig.shot("first-punch", &[GUITAR]);
    }
    rig.punch();
    if shots {
        assert_eq!(rig.plays(GUITAR), plays(&[("Take 1", 1.0, 5.0), ("Take 3", 5.0, 7.0), ("Take 1", 7.0, 17.0)]));
        assert_eq!(rig.track(GUITAR).lanes.len(), 3, "a second punch at the same place needs a lane of its own");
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
        assert_eq!(
            rig.track(GUITAR).lane_of(rig.piece(GUITAR, "Take 4", 11.5).id),
            Some(1),
            "the fix fits on lane 2, beside the first punch"
        );
        rig.shot("the-fix", &[GUITAR]);

        // Step 4: what is heard, read off the closed track.
        rig.key(Key::L, NONE);
        let texts = rig.texts();
        for name in ["Take 1", "Take 3", "Take 4"] {
            assert!(texts.iter().any(|t| t == name), "{name} is not named on the closed track: {texts:?}");
        }
        assert!(!texts.iter().any(|t| t == "Take 2"), "the punch that does not play is not on the closed track");
        rig.shot("closed-what-plays", &[GUITAR]);
        rig.key(Key::L, NONE);
        rig.gestures = 0;
    }

    // Step 5: the first punch after all. One double-click on it.
    let before = rig.app.proj.clone();
    rig.double_click(rig.lane(GUITAR, 1, 6.0));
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
        rig.double_click(rig.lane(GUITAR, 2, 6.0));
        assert_eq!(rig.plays(GUITAR), heard);
        let ids = |p: &Project| -> Vec<(Id, bool, f64, f64)> {
            p.tracks[GUITAR].items().map(|i| (i.id, i.active, i.start, i.len)).collect()
        };
        assert_eq!(ids(&rig.app.proj), ids(&before), "there and back gives the same pieces");
        rig.double_click(rig.lane(GUITAR, 1, 6.0));
        rig.gestures = 0;
    }
}

#[test]
fn g1_mistakes_are_fixed_with_punches_and_the_first_attempt_comes_back_with_one_click() {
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
        // The long take was cut at 5 and 7 by the first punches; nothing changes there now.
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
        assert_eq!(rig.track(GUITAR).lanes.len(), 5);
        rig.shot("narrower-punch", &[GUITAR]);

        // Step 3: every earlier attempt is one double-click away, and what it brings back
        // is its own length, whatever the locators were when something else was recorded.
        let before = rig.app.proj.clone();
        rig.double_click(rig.lane(GUITAR, 1, 6.0));
        assert_eq!(
            rig.plays(GUITAR)[1..4],
            plays(&[("Take 5", 4.5, 5.0), ("Take 2", 5.0, 7.0), ("Take 5", 7.0, 8.0)]),
            "the first punch comes back between 5 and 7; the wide one still plays around it"
        );
        rig.shot("reach-the-first-punch", &[GUITAR]);
        rig.key(Key::Z, CMD);
        assert_eq!(rig.app.proj, before);
        // The long take itself: its silent piece under the punches. It plays as the piece it
        // is; a second double-click glues it to the pieces of it on either side.
        rig.double_click(rig.lane(GUITAR, 0, 6.0));
        assert_eq!(
            rig.plays(GUITAR),
            plays(&[
                ("Take 1", 1.0, 4.5),
                ("Take 1", 4.5, 8.0),
                ("Take 1", 8.0, 11.0),
                ("Take 4", 11.0, 13.0),
                ("Take 1", 13.0, 17.0)
            ]),
            "the long take plays again, still in three pieces"
        );
        rig.double_click(rig.lane(GUITAR, 0, 6.0));
        assert_eq!(
            rig.plays(GUITAR),
            plays(&[("Take 1", 1.0, 11.0), ("Take 4", 11.0, 13.0), ("Take 1", 13.0, 17.0)]),
            "glued: its cuts at 4.5 and 8 said nothing any more"
        );
        rig.shot("reach-the-long-take", &[GUITAR]);
        rig.key(Key::Z, CMD);
        rig.key(Key::Z, CMD);
        assert_eq!(rig.app.proj, before);
        rig.gestures = 0;
    }

    // Step 4: the newest attempt takes over a little earlier. One drag of the cut.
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
fn g2_new_locators_cut_the_older_attempts_and_each_is_still_one_click_away() {
    let mut rig = Rig::new("g2", GUITAR);
    g1(&mut rig, false);
    rig.gestures = 0;
    g2(&mut rig, true);
    assert_eq!(rig.pieces(GUITAR), 12, "six recordings are twelve pieces");
}

#[test]
fn g3_the_part_moves_as_a_selection_and_a_stretch_is_copied_with_a_rubber_band() {
    let mut rig = Rig::new("g3", GUITAR);
    g1(&mut rig, false);
    g2(&mut rig, false);
    rig.gestures = 0;
    let was = rig.plays(GUITAR);
    let all: Vec<(Id, f64)> = rig.track(GUITAR).items().map(|i| (i.id, i.start)).collect();

    // Step 1: everything, one bar later. Select all, drag any piece.
    rig.key(Key::A, CMD);
    rig.drag(rig.row(GUITAR, 9.0), rig.row(GUITAR, 10.0), NONE);
    let later: Plays = was.iter().map(|(n, a, b)| (n.clone(), a + 1.0, b + 1.0)).collect();
    assert_eq!(rig.plays(GUITAR), later);
    for (id, start) in &all {
        assert_eq!(rig.track(GUITAR).item(*id).unwrap().start, start + BAR, "every attempt moved, heard or not");
    }
    rig.shot("the-part-one-bar-later", &[GUITAR]);

    // Step 2: bars 5-8 as they sound, to bars 13-16. Every lane cut at bars 5 and 9 (S at
    // the playhead), a rubber band from the last lane up over every lane and the row, an
    // alt-drag.
    rig.key(Key::Escape, NONE);
    for b in [5.0, 9.0] {
        rig.playhead(b);
        rig.key(Key::S, NONE);
    }
    rig.drag(rig.bottom(GUITAR, 8.95), rig.row(GUITAR, 5.05), NONE);
    rig.shot("bars-5-to-8-on-every-lane-selected", &[GUITAR]);
    rig.drag(rig.row(GUITAR, 6.5), rig.row(GUITAR, 14.5), ALT);
    let sound = |rig: &Rig, from: f64, to: f64| -> Vec<(usize, f64, f64, f64)> {
        let (a, b) = (bar(from), bar(to));
        let round = |t: f64| (t * 1000.0).round() / 1000.0;
        let mut found: Vec<_> = rig
            .track(GUITAR)
            .played()
            .iter()
            .filter(|s| s.out_start < b - NEAR && s.out_end > a + NEAR)
            .map(|s| (s.source, round(s.out_start.max(a) - a), round(s.out_end.min(b) - a), round(s.src_at(s.out_start.max(a)))))
            .collect();
        found.sort_by(|x, y| x.1.total_cmp(&y.1));
        found
    };
    assert_eq!(sound(&rig, 13.0, 17.0), sound(&rig, 5.0, 9.0), "bars 13-16 sound as bars 5-8 do");
    assert_eq!(sound(&rig, 13.0, 17.0).len(), 4, "four pieces of three takes");
    rig.shot("copied-to-bars-13-to-16", &[GUITAR]);

    // Step 3: a punch slipped a few milliseconds. Zoomed in: ctrl-drag its body.
    rig.view(600.0, 11.6);
    let before = rig.piece(GUITAR, "Take 4", 12.5).clone();
    rig.drag(rig.lane(GUITAR, 1, 12.2), rig.lane(GUITAR, 1, 12.2) + vec2(3.0, 0.0), CTRL);
    let after = rig.piece(GUITAR, "Take 4", 12.5).clone();
    assert_eq!((after.start, after.len), (before.start, before.len), "the edges stay");
    assert!(
        (before.offset - after.offset - 0.005).abs() < 1e-6,
        "the audio is five milliseconds later: {}",
        before.offset - after.offset
    );
    rig.shot("the-punch-slipped", &[GUITAR]);
    assert_eq!(rig.pieces(GUITAR), 12 + 3 + 8, "the range cut three pieces more, the copy is eight");
}

// ---- the vocal ----------------------------------------------------------------------------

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
        assert_eq!(rig.plays(VOCAL), plays(&[("Take 2", 0.5, 9.0)]));
        assert!(!rig.piece(VOCAL, "Take 1", 2.0).active);
        rig.shot("again-from-earlier", &[VOCAL]);
    }
    rig.record(3.0, 11.0);
    if shots {
        assert_eq!(rig.plays(VOCAL), plays(&[("Take 2", 0.5, 3.0), ("Take 3", 3.0, 11.0)]));
        rig.shot("a-third-time-from-bar-3", &[VOCAL]);
    }
    rig.record(5.0, 7.0);
    rig.record(5.0, 7.0);
    if shots {
        assert_eq!(
            rig.plays(VOCAL),
            plays(&[("Take 2", 0.5, 3.0), ("Take 3", 3.0, 5.0), ("Take 5", 5.0, 7.0), ("Take 3", 7.0, 11.0)])
        );
        assert_eq!(rig.track(VOCAL).lanes.len(), 5);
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
fn v1_a_session_without_locators_leaves_five_lanes_and_the_newest_on_top() {
    let mut rig = Rig::new("v1", VOCAL);
    v1(&mut rig, true);
    assert_eq!(rig.pieces(VOCAL), 8, "five recordings are eight pieces");
}

/// V2: audition, a choice for each line, one word from another attempt, a crossfade and a
/// moved cut.
fn v2(rig: &mut Rig, shots: bool) {
    // Step 1: the attempts of the first line, one after the other: solo a lane each.
    if shots {
        let comp = rig.plays(VOCAL);
        for k in 0..2 {
            let solo = rig.app.layout.solo_rect(VOCAL, k).center();
            rig.click(solo);
            let name = format!("Take {}", k + 1);
            assert!(rig.plays(VOCAL).iter().all(|p| p.0 == name), "lane {} alone is heard", k + 1);
        }
        rig.shot("lane-2-soloed", &[VOCAL]);
        let solo = rig.app.layout.solo_rect(VOCAL, 1).center();
        rig.click(solo);
        assert_eq!(rig.plays(VOCAL), comp, "the choice is what it was");
    }

    // Step 2: a choice for each line. Take 1, take 2, take 4, take 1.
    rig.key(Key::Num3, NONE);
    rig.drag(rig.lane(VOCAL, 0, 1.0), rig.lane(VOCAL, 0, 3.0), NONE);
    rig.drag(rig.lane(VOCAL, 1, 3.0), rig.lane(VOCAL, 1, 5.0), NONE);
    rig.click(rig.lane(VOCAL, 3, 6.0));
    rig.drag(rig.lane(VOCAL, 0, 7.0), rig.lane(VOCAL, 0, 9.0), NONE);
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
        rig.shot("a-choice-for-each-line", &[VOCAL]);
        rig.key(Key::L, NONE);
        rig.shot("closed-what-plays", &[VOCAL]);
        rig.key(Key::L, NONE);
        rig.gestures = 0;
    }

    // Step 3: in the line at bars 3-4, the second word from take 3. A swipe between words.
    rig.view(80.0, 2.5);
    rig.drag(rig.lane(VOCAL, 2, 3.5), rig.lane(VOCAL, 2, 4.0), NONE);
    if shots {
        assert_eq!(rig.plays(VOCAL)[2..5], plays(&[("Take 2", 3.0, 3.5), ("Take 3", 3.5, 4.0), ("Take 2", 4.0, 5.0)]));
        rig.shot("one-word-from-take-3", &[VOCAL, DOUBLE]);
    }

    // Step 4: a crossfade on the cut at 3.5, and the cut at 4 a little earlier.
    rig.drag(rig.row(VOCAL, 3.5), rig.row(VOCAL, 3.5) + vec2(4.0, 0.0), ALT);
    rig.drag(rig.row(VOCAL, 4.0), rig.row(VOCAL, 4.0) - vec2(8.0, 0.0), CMD);
    if shots {
        let cuts = rig.track(VOCAL).cuts();
        let fade = cuts.iter().find(|c| (c.at - bar(3.5)).abs() < 1e-6).expect("the cut at 3.5 is where it was");
        assert!((fade.fade - 0.1).abs() < 1e-6, "a crossfade of a tenth of a second: {}", fade.fade);
        assert!(
            cuts.iter().any(|c| (c.at - (bar(4.0) - 0.1)).abs() < 1e-6 && c.fade == 0.0),
            "the cut at 4 is a tenth earlier: {cuts:?}"
        );
        let under = rig.piece(VOCAL, "Take 1", 3.8);
        assert!((under.end() - (bar(4.0) - 0.1)).abs() < 1e-6, "the silent pieces cut at 4 followed the cut");
        rig.shot("a-crossfade-and-a-moved-cut", &[VOCAL, DOUBLE]);
    }
}

#[test]
fn v2_lines_are_chosen_by_swipes_and_a_word_by_a_swipe_between_words() {
    let mut rig = Rig::new("v2", VOCAL);
    v1(&mut rig, false);
    rig.gestures = 0;
    v2(&mut rig, true);
    assert_eq!(rig.pieces(VOCAL), 21, "five recordings are twenty-one pieces after the choosing");
}

#[test]
fn v3_a_word_is_moved_and_another_stretched_on_its_own_piece() {
    let mut rig = Rig::new("v3", VOCAL);
    rig.app.open[DOUBLE] = true;
    v1(&mut rig, false);
    v2(&mut rig, false);
    rig.gestures = 0;
    rig.view(80.0, 2.5);
    rig.shot("before", &[VOCAL, DOUBLE]);

    // Step 1: the third word of the line (take 2, after the cut near bar 4) is early. It
    // shares a piece with the fourth: cut between them, then move it.
    rig.key(Key::Num2, NONE);
    rig.click(rig.row(VOCAL, 4.5));
    rig.key(Key::Num1, NONE);
    let (word, next) = (rig.piece(VOCAL, "Take 2", 4.2).id, rig.piece(VOCAL, "Take 2", 4.7).clone());
    let before_it = rig.piece(VOCAL, "Take 3", 3.8).clone();
    let at = rig.row(VOCAL, 4.25);
    rig.drag(at, at + vec2(0.12 * 80.0, 0.0), CMD);
    let moved = rig.track(VOCAL).item(word).unwrap().clone();
    assert!((moved.start - (bar(4.0) - 0.1 + 0.12)).abs() < 1e-4 && (moved.end() - (bar(4.5) + 0.12)).abs() < 1e-4);
    assert_eq!(rig.piece(VOCAL, "Take 3", 3.8), &before_it, "the piece before it is as it was");
    assert_eq!(rig.track(VOCAL).item(next.id), Some(&next), "the piece after it is as it was");
    // But what is heard around it changed: a gap behind it, and it now overlaps the next.
    let cuts = rig.track(VOCAL).cuts();
    assert!(
        cuts.iter().any(|c| c.left == word && (c.fade - 0.12).abs() < 1e-4),
        "it crossfades into the next piece over its overlap: {cuts:?}"
    );
    assert!(!cuts.iter().any(|c| c.right == word), "the cut before it is gone: there is a gap");
    rig.shot("the-early-word-moved-later", &[VOCAL, DOUBLE]);

    // Step 2: the fourth word stops short. Trim its piece to the word, on its lane (on the
    // track's row that edge is a cut, which would pull the next line back), then stretch.
    let lane_edge = |rig: &Rig, id: Id| {
        let r = rig.app.layout.lane_rect(VOCAL, 1, rig.track(VOCAL).item(id).unwrap());
        pos2(r.right() - 2.0, r.center().y)
    };
    let from = lane_edge(&rig, next.id);
    rig.drag(from, pos2(rig.app.layout.x(bar(4.75)), from.y), NONE);
    assert_eq!(rig.track(VOCAL).item(next.id).unwrap().end(), bar(4.75));
    let from = lane_edge(&rig, next.id);
    rig.drag(from, pos2(rig.app.layout.x(bar(4.5) + 0.83), from.y), ALT_CMD);
    let long = rig.track(VOCAL).item(next.id).unwrap().clone();
    assert!((long.end() - (bar(4.5) + 0.83)).abs() < 0.01 && (1.0 / long.rate - 1.66).abs() < 0.02, "stretched: {long:?}");
    assert!(rig.texts().iter().any(|t| t.starts_with("Take 2  x1.6")), "the stretch is named on the piece: {:?}", rig.texts());
    rig.shot("the-short-word-stretched", &[VOCAL, DOUBLE]);

    // Step 3: what happened to the cuts.
    let cuts = rig.track(VOCAL).cuts();
    assert!(
        !cuts.iter().any(|c| c.left == next.id),
        "the cut at bar 5 is gone: the stretched piece no longer reaches the next line"
    );
    assert_eq!(rig.piece(VOCAL, "Take 4", 5.5).start, bar(5.0), "the next line did not move");
}

#[test]
fn v4_a_level_and_a_move_belong_to_the_piece_and_stay_behind_when_another_is_chosen() {
    let mut rig = Rig::new("v4", VOCAL);
    v1(&mut rig, false);
    v2(&mut rig, false);
    rig.gestures = 0;
    rig.view(80.0, 3.5);

    // Step 1: the line at bars 5-6 (take 4) into its words, one down, one up.
    rig.key(Key::Num2, NONE);
    for b in [5.5, 6.0, 6.5] {
        rig.click(rig.row(VOCAL, b));
    }
    rig.key(Key::Num1, NONE);
    let gain = |rig: &Rig, b: f64| {
        let r = rig.app.layout.row_rect(VOCAL, rig.piece(VOCAL, "Take 4", b));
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
    rig.shot("words-cut-and-levelled", &[VOCAL]);

    // Step 2: the word that was turned down is also moved a little later ...
    let at = rig.row(VOCAL, 5.75);
    rig.drag(at, at + vec2(8.0, 0.0), CMD);
    assert!((rig.track(VOCAL).item(down.id).unwrap().start - (bar(5.5) + 0.1)).abs() < 1e-6);
    rig.shot("the-quiet-word-moved", &[VOCAL]);
    // ... and then another attempt is chosen for it: a swipe on take 5's lane.
    rig.key(Key::Num3, NONE);
    rig.drag(rig.lane(VOCAL, 4, 5.5), rig.lane(VOCAL, 4, 6.0), NONE);
    let new = rig.piece(VOCAL, "Take 5", 5.75).clone();
    assert!(new.active && new.gain == 1.0, "the new choice has its own level: the -6 dB stayed with the old piece");
    assert_eq!(new.start, bar(5.5), "and its own timing: it starts where it was sung, not a tenth later");
    assert!(
        (new.end() - (bar(6.0) + 0.1)).abs() < 1e-6,
        "but it reaches as far over the next word as the moved one did: {}",
        new.end()
    );
    let old = rig.track(VOCAL).item(down.id).unwrap().clone();
    assert!(!old.active && (20.0 * old.gain.log10() + 6.0).abs() < 0.01, "the old piece lies silent with its level");
    assert_eq!((old.start, old.end()), (bar(5.5) + 0.1, bar(6.0)), "and its move, less what hung over the swipe's end");
    rig.shot("another-attempt-for-the-word", &[VOCAL]);

    // Back: a click on the old piece. Its level and its timing come back with it, but not
    // its edges: it takes over the edges of what played there, as any choice does.
    rig.click(rig.lane(VOCAL, 3, 5.8));
    let back = rig.track(VOCAL).item(down.id).unwrap().clone();
    assert!(back.active && back.gain == down.gain);
    let moved = rig.app.proj.clone();
    assert!((back.src_at(bar(5.75)) - (bar(5.75) - 0.1)).abs() < 1e-6, "its audio is where it was moved to");
    assert!(
        (back.start - bar(5.5)).abs() < 1e-6 && (back.end() - (bar(6.0) + 0.1)).abs() < 1e-6,
        "{} {}",
        back.start,
        back.end()
    );
    let _ = moved;
    rig.shot("and-back", &[VOCAL]);
}

#[test]
fn v5_the_comped_verse_moves_and_copies_as_a_selection_and_flattens_to_one_item() {
    let mut rig = Rig::new("v5", VOCAL);
    v1(&mut rig, false);
    v2(&mut rig, false);
    rig.gestures = 0;
    rig.view(23.0, 0.0);
    let was = rig.plays(VOCAL);
    let count = rig.pieces(VOCAL);

    // Step 1: the verse with everything under it, half a bar later. Cmd-A, and a drag of
    // what plays.
    rig.key(Key::Num1, NONE);
    rig.key(Key::A, CMD);
    rig.drag(rig.row(VOCAL, 2.0), rig.row(VOCAL, 2.5), NONE);
    let later: Plays = was.iter().map(|(n, a, b)| (n.clone(), a + 0.5, b + 0.5)).collect();
    assert_eq!(rig.plays(VOCAL), later);
    assert!(rig.track(VOCAL).items().all(|i| i.start >= bar(1.0) - NEAR), "the attempts that are not heard moved along");
    assert_eq!(rig.pieces(VOCAL), count, "selecting everything cuts nothing");
    rig.shot("the-verse-half-a-bar-later", &[VOCAL]);

    // Step 2: a copy for the second verse, sixteen bars on, and one other choice in it.
    rig.drag(rig.row(VOCAL, 2.5), rig.row(VOCAL, 18.5), ALT);
    let copy: Plays = later.iter().map(|(n, a, b)| (n.clone(), a + 16.0, b + 16.0)).collect();
    assert_eq!(rig.plays(VOCAL), [later.clone(), copy.clone()].concat());
    assert_eq!(rig.pieces(VOCAL), 2 * count);
    rig.shot("copied-as-a-second-verse", &[VOCAL]);
    rig.key(Key::Num3, NONE);
    rig.click(rig.lane(VOCAL, 4, 22.5));
    let heard = rig.plays(VOCAL);
    assert_eq!(heard[..later.len()], later, "the first verse is as it was");
    assert!(heard.contains(&("Take 5".to_string(), 21.5, 23.5)) && !heard.contains(&("Take 4".to_string(), 21.5, 23.5)));
    rig.shot("another-choice-in-the-copy", &[VOCAL]);

    // Step 3: the first verse as one plain item. A rubber band over it on every lane, then F.
    let sound = |rig: &Rig| render(&rig.track(VOCAL).played(), &rig.app.bank, 8000.0, bar(1.0), (bar(10.5) * 8000.0) as usize);
    let before = sound(&rig);
    rig.key(Key::Num1, NONE);
    rig.drag(rig.bottom(VOCAL, 12.5), rig.row(VOCAL, 0.9), NONE);
    rig.key(Key::F, NONE);
    let worst = before.iter().zip(sound(&rig)).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(before.iter().any(|s| s.abs() > 0.2) && worst < 0.02, "the flat item sounds as the pieces did: {worst}");
    let heard = rig.plays(VOCAL);
    assert_eq!(heard[0], ("Flat 1".to_string(), 1.0, 11.5));
    assert_eq!(heard.len(), 1 + copy.len());
    assert_eq!(rig.pieces(VOCAL), 1 + count, "the first verse is one piece; the copy has all of its own");
    rig.shot("the-first-verse-flattened", &[VOCAL]);

    // And the second verse tidied the Cubase way: what does not play is deleted.
    rig.key(Key::K, NONE);
    assert_eq!(rig.plays(VOCAL), heard, "clean up changes nothing that is heard");
    assert_eq!(rig.pieces(VOCAL), heard.len());
    assert!(rig.track(VOCAL).lanes.len() <= 2, "what plays fits on {} lanes", rig.track(VOCAL).lanes.len());
    rig.shot("cleaned-up", &[VOCAL]);
}

#[test]
fn the_session_the_spike_opens_with_is_g1_and_v1() {
    let bank = bank();
    let mut rig = Rig::new("session", GUITAR);
    rig.app.proj = demo::session(&bank);
    rig.app.open = vec![true; 3];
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
    assert_eq!(
        rig.plays(VOCAL),
        plays(&[("Take 2", 0.5, 3.0), ("Take 3", 3.0, 5.0), ("Take 5", 5.0, 7.0), ("Take 3", 7.0, 11.0)])
    );
    rig.shot("as-it-opens", &[GUITAR, VOCAL, DOUBLE]);

    // The whole window, with the pointer on a cut: the bar of tools and keys, and the status line.
    rig.hover(rig.row(GUITAR, 5.0), NONE);
    assert!(rig.app.status.starts_with("A cut: drag moves it"), "{}", rig.app.status);
    let texts = rig.texts();
    assert!(texts.iter().any(|t| t == "3 Comp") && texts.iter().any(|t| t == "punch off"), "{texts:?}");
    let image = rig.renderer.render(&rig.ctx, &rig.output).unwrap();
    let image = image::imageops::resize(&image, 1440, 900, image::imageops::FilterType::Triangle);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("scenarios/session/02-the-whole-window.png");
    image.save(path).unwrap();
}

#[test]
fn the_gestures_the_scenarios_do_not_use_work_too() {
    let mut rig = Rig::new("other", GUITAR);
    rig.app.proj = demo::session(&bank());
    rig.view(30.0, 0.0);
    let was = rig.plays(GUITAR);

    // Fades at the top corners of a piece, in its lane.
    let r = rig.app.layout.lane_rect(GUITAR, 2, rig.piece(GUITAR, "Take 3", 6.0));
    rig.drag(r.left_top() + vec2(4.0, 4.0), r.left_top() + vec2(34.0, 4.0), NONE);
    let r = rig.app.layout.lane_rect(GUITAR, 2, rig.piece(GUITAR, "Take 3", 6.0));
    rig.drag(r.right_top() + vec2(-4.0, 4.0), r.right_top() + vec2(-49.0, 4.0), NONE);
    let it = rig.piece(GUITAR, "Take 3", 6.0).clone();
    assert!(
        (it.fade_in - 34.0 / 30.0).abs() < 1e-4 && (it.fade_out - 49.0 / 30.0).abs() < 1e-4,
        "{} {}",
        it.fade_in,
        it.fade_out
    );

    // M: the piece is silent and nothing comes up instead. M again: it plays.
    rig.click(rig.lane(GUITAR, 2, 6.0));
    rig.key(Key::M, NONE);
    assert_eq!(rig.plays(GUITAR), [&was[..1], &was[2..]].concat(), "silence between bars 5 and 7");
    rig.key(Key::M, NONE);
    assert_eq!(rig.plays(GUITAR), was);

    // Shift-click adds to the selection.
    rig.frame(vec![Event::PointerMoved(rig.lane(GUITAR, 1, 12.0))], SHIFT);
    let at = rig.lane(GUITAR, 1, 12.0);
    rig.button(at, true, SHIFT);
    rig.button(at, false, SHIFT);
    rig.time += 1.0;
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.sel.ids.len(), 2);

    // Alt-drag of a piece: a copy, on the same lane where that is free, playing there.
    rig.key(Key::Escape, NONE);
    rig.drag(rig.lane(GUITAR, 1, 12.0), rig.lane(GUITAR, 1, 15.0), ALT);
    let heard = rig.plays(GUITAR);
    assert!(heard.contains(&("Take 4".to_string(), 14.0, 16.0)), "{heard:?}");
    assert_eq!(rig.track(GUITAR).lanes.len(), 3);

    // The Split tool with alt cuts every lane; S cuts the selection at the playhead.
    let count = rig.pieces(GUITAR);
    rig.key(Key::Num2, NONE);
    rig.hover(rig.row(GUITAR, 6.0), ALT);
    let at = rig.row(GUITAR, 6.0);
    rig.button(at, true, ALT);
    rig.button(at, false, ALT);
    rig.time += 1.0;
    rig.frame(vec![], NONE);
    assert_eq!(rig.pieces(GUITAR), count + 3, "the long take and both punches are cut at bar 6");
    rig.key(Key::Num1, NONE);
    rig.click(rig.row(GUITAR, 9.0));
    rig.playhead(9.0);
    rig.key(Key::S, NONE);
    assert_eq!(rig.pieces(GUITAR), count + 4);
    rig.key(Key::Z, CMD);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.pieces(GUITAR), count);

    // A double-click on the header shows the lanes; a recording that runs is drawn red.
    rig.double_click(rig.header(VOCAL));
    assert_eq!(rig.app.layout.rows[VOCAL].1, 5);
    rig.double_click(rig.header(VOCAL));
    assert_eq!(rig.app.layout.rows[VOCAL].1, 0);
    rig.click(rig.header(GUITAR));
    rig.playhead(18.0);
    rig.key(Key::R, NONE);
    rig.app.playhead = bar(20.0);
    rig.hover(r.left_top() + vec2(4.0, 4.0), NONE);
    assert!(rig.texts().iter().any(|t| t == "recording"));
    rig.shot("fades-a-copy-and-a-recording-that-runs", &[GUITAR]);
    rig.app.playhead = bar(20.0);
    rig.key(Key::Space, NONE);
    assert!(rig.plays(GUITAR).contains(&("Take 5".to_string(), 18.0, 20.0)), "{:?}", rig.plays(GUITAR));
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
    assert!(rig.plays(GUITAR).is_empty());
}

#[test]
fn the_armed_track_takes_the_recording_whichever_track_is_current() {
    let mut rig = Rig::new("armed", GUITAR);
    rig.click(rig.arm(VOCAL));
    assert_eq!(rig.app.armed, Some(VOCAL));
    rig.click(rig.header(GUITAR));
    rig.record(1.0, 3.0);
    assert!(rig.plays(GUITAR).is_empty());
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
    assert!(rig.texts().iter().any(|t| t.ends_with(", armed")), "{:?}", rig.texts());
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

    // A second take over the first: a lane of its own, by the same model call.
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
    let tr = rig.track(rig.app.sel.track);
    let found = rig.app.sel.ids.iter().filter_map(|id| tr.items().find(|i| i.id == *id));
    let mut out: Plays = found.map(|i| (i.name.clone(), round(i.start), round(i.end()))).collect();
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
    assert_eq!(rig.app.sel.track, VOCAL);
    rig.drag(rig.row(VOCAL, 3.5), rig.row(VOCAL, 2.0) + down, SHIFT);
    assert_eq!(selected(&rig).len(), 3, "shift adds what the band touches");
    rig.drag(rig.row(VOCAL, 6.5), rig.row(VOCAL, 8.0) + down, NONE);
    assert_eq!(selected(&rig), plays(&[("Take 3", 7.0, 9.0)]), "without shift it starts over");
    rig.click(rig.row(VOCAL, 3.5));
    assert!(rig.app.sel.ids.is_empty(), "a click on empty space still selects nothing");
    assert!(rig.app.proj == before, "a band changes nothing in the project");
}

#[test]
fn a_rubber_band_on_the_lanes_selects_the_items_it_touches_there() {
    let mut rig = Rig::new("band-lanes", GUITAR);
    g1(&mut rig, false);
    let before = rig.app.proj.clone();
    // From where the third lane has nothing, up to the second and across bars 3 to 12.
    rig.drag(rig.lane(GUITAR, 2, 3.0), rig.lane(GUITAR, 1, 12.0), NONE);
    assert_eq!(selected(&rig), plays(&[("Take 2", 5.0, 7.0), ("Take 3", 5.0, 7.0), ("Take 4", 11.0, 13.0)]));
    assert!(rig.app.proj == before, "a band changes nothing in the project");
}

// ---- the first round of observations ------------------------------------------------------

#[test]
fn a_first_take_shows_no_lanes_and_one_that_adds_a_lane_opens_them() {
    let mut rig = Rig::new("lanes-open", VOCAL);
    rig.app.open = vec![false; 3];
    rig.view(30.0, 0.0);
    rig.click(rig.header(VOCAL));
    rig.record(1.0, 5.0);
    assert!(!rig.app.open[VOCAL], "one take, one lane: nothing to show beneath the row");
    rig.record(6.0, 8.0);
    assert!(!rig.app.open[VOCAL], "a take beside it shares its lane");
    rig.record(2.0, 3.0);
    assert!(rig.app.open[VOCAL], "a take over it took a second lane");
    // A double-click on the row hides the lanes, and another shows them.
    rig.double_click(rig.row(VOCAL, 4.0));
    assert!(!rig.app.open[VOCAL]);
    rig.double_click(rig.row(VOCAL, 4.0));
    assert!(rig.app.open[VOCAL]);
}

#[test]
fn a_silenced_take_shows_dim_on_the_row_and_can_be_brought_back_there() {
    let mut rig = Rig::new("ghost", VOCAL);
    rig.app.open = vec![false; 3];
    rig.view(30.0, 0.0);
    rig.click(rig.header(VOCAL));
    rig.record(1.0, 5.0);
    rig.click(rig.row(VOCAL, 3.0));
    rig.key(Key::M, NONE);
    assert!(rig.plays(VOCAL).is_empty());
    let Hit::Item { id, row: true, .. } = rig.app.hit(rig.row(VOCAL, 3.0)) else { panic!("nothing on the row") };
    assert!(!rig.track(VOCAL).item(id).unwrap().active);
    assert!(rig.texts().iter().any(|t| t == "Take 1"), "{:?}", rig.texts());
    rig.shot("silenced", &[VOCAL]);
    rig.click(rig.row(VOCAL, 3.0));
    rig.key(Key::M, NONE);
    assert_eq!(rig.plays(VOCAL), plays(&[("Take 1", 1.0, 5.0)]));
}

#[test]
fn a_level_drag_changes_every_selected_piece_by_as_much() {
    let mut rig = Rig::new("level", VOCAL);
    rig.view(30.0, 0.0);
    rig.click(rig.header(VOCAL));
    rig.record(1.0, 3.0);
    rig.record(4.0, 6.0);
    rig.key(Key::A, CMD);
    let r = rig.app.layout.row_rect(VOCAL, rig.piece(VOCAL, "Take 1", 2.0));
    let top = pos2(r.center().x, r.top() + 4.0);
    rig.drag(top, top - vec2(0.0, 24.0), NONE);
    for (name, b) in [("Take 1", 2.0), ("Take 2", 5.0)] {
        let db = 20.0 * rig.piece(VOCAL, name, b).gain.log10();
        assert!((db - 6.0).abs() < 0.01, "{name} is {db} dB");
    }
}

#[test]
fn a_take_dragged_onto_another_track_lands_there_and_alt_copies_it() {
    let mut rig = Rig::new("other-track", GUITAR);
    rig.view(30.0, 0.0);
    rig.click(rig.header(GUITAR));
    rig.record(1.0, 5.0);
    rig.record(2.0, 3.0);
    let guitar = rig.plays(GUITAR);
    assert!(rig.app.open[GUITAR] && rig.track(VOCAL).lanes.is_empty());

    rig.drag(rig.lane(GUITAR, 1, 2.5), rig.row(VOCAL, 2.5), NONE);
    assert_eq!(rig.plays(VOCAL), plays(&[("Take 2", 2.0, 3.0)]));
    assert_eq!(rig.plays(GUITAR), plays(&[("Take 1", 1.0, 2.0), ("Take 1", 3.0, 5.0)]), "silence where it was");
    assert_eq!((rig.app.sel.track, rig.app.cur_track), (VOCAL, VOCAL));
    assert_eq!(rig.track(GUITAR).lanes.len(), 1, "the lane it left empty is gone");
    assert!(!rig.app.open[GUITAR], "and with one lane left the guitar folds");
    rig.shot("moved-to-the-vocal", &[GUITAR, VOCAL]);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.plays(GUITAR), guitar);
    assert!(rig.track(VOCAL).lanes.is_empty() && rig.track(GUITAR).lanes.len() == 2, "one step of undo");
    rig.double_click(rig.header(GUITAR));

    rig.drag(rig.lane(GUITAR, 1, 2.5), rig.row(VOCAL, 2.5), ALT);
    assert_eq!(rig.plays(VOCAL), plays(&[("Take 2", 2.0, 3.0)]));
    assert_eq!(rig.plays(GUITAR), guitar, "a copy leaves the guitar as it was");
}
