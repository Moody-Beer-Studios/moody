//! The window driven without a window: the real `App::frame` with a simulated pointer
//! and keyboard, drawn offscreen through wgpu (as moody-ui's rig does), no audio device.
//! Each test makes a gesture, checks what it did to the project, and writes a picture to
//! `target/tmp/shots/<name>.png`.

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::{LazyRenderer, TestRenderer};
use moody_comps_spike::audio::Bank;
use moody_comps_spike::demo;
use moody_comps_spike::model::*;
use moody_comps_spike::ui::{App, Sel, Tool};
use std::path::PathBuf;
use std::sync::Arc;

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: false };
const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };
const CMD: Modifiers = Modifiers { alt: false, ctrl: false, shift: false, mac_cmd: true, command: true };

struct Rig {
    ctx: egui::Context,
    app: App,
    time: f64,
    renderer: LazyRenderer,
    output: egui::FullOutput,
}

impl Rig {
    fn new() -> Self {
        let bank = Bank::synthetic(24.0);
        let mut app = App::new(demo::project(&bank, false), Arc::new(bank));
        app.mute = true;
        let mut rig =
            Self { ctx: egui::Context::default(), app, time: 0.0, renderer: LazyRenderer::default(), output: Default::default() };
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
    }

    fn hover(&mut self, p: Pos2, mods: Modifiers) {
        self.frame(vec![Event::PointerMoved(p)], mods);
        self.frame(vec![], mods);
    }

    fn button(&mut self, p: Pos2, pressed: bool, mods: Modifiers) {
        self.frame(vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: mods }], mods);
    }

    /// Press at `a` and drag to `b`, still holding.
    fn drag(&mut self, a: Pos2, b: Pos2, mods: Modifiers) {
        self.hover(a, mods);
        self.button(a, true, mods);
        for n in 1..=4 {
            self.frame(vec![Event::PointerMoved(a + (b - a) * (n as f32 / 4.0))], mods);
        }
    }

    fn release(&mut self, p: Pos2, mods: Modifiers) {
        self.button(p, false, mods);
        // Later clicks must not count as a double click on this one.
        self.time += 1.0;
        self.frame(vec![], NONE);
    }

    fn drag_and_drop(&mut self, a: Pos2, b: Pos2, mods: Modifiers) {
        self.drag(a, b, mods);
        self.release(b, mods);
    }

    fn click(&mut self, p: Pos2) {
        self.hover(p, NONE);
        self.button(p, true, NONE);
        self.release(p, NONE);
    }

    fn double_click(&mut self, p: Pos2) {
        self.hover(p, NONE);
        self.button(p, true, NONE);
        self.button(p, false, NONE);
        self.button(p, true, NONE);
        self.release(p, NONE);
    }

    /// A click on the ruler: the playhead goes to `secs`.
    fn playhead(&mut self, secs: f64) {
        let l = &self.app.layout;
        let p = pos2(l.x(secs), l.lanes.top() - 10.0);
        self.click(p);
        assert!((self.app.playhead - secs).abs() < 1e-6);
    }

    fn key(&mut self, key: Key, mods: Modifiers) {
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods }], mods);
        self.frame(vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: mods }], mods);
    }

    /// The point at `secs`, `part` of the way down the items of `track`.
    fn at(&self, track: usize, secs: f64, part: f32) -> Pos2 {
        let l = &self.app.layout;
        let (y0, y1) = l.track_y(track);
        pos2(l.x(secs), y0 + (y1 - y0) * part)
    }

    /// The point at `secs` in the middle of take row `k` under `track`.
    fn take(&self, track: usize, k: usize, secs: f64) -> Pos2 {
        let l = &self.app.layout;
        let (y0, y1) = l.take_y(track, k);
        pos2(l.x(secs), (y0 + y1) / 2.0)
    }

    fn item(&self, track: usize, n: usize) -> &Item {
        &self.app.proj.tracks[track].items[n]
    }

    fn comp(&self, track: usize, n: usize) -> &Comp {
        self.item(track, n).comp().unwrap()
    }

    fn open(&mut self, track: usize, n: usize) {
        let it = self.item(track, n);
        let p = self.at(track, it.start, 0.0) + vec2(22.0, 7.0);
        self.click(p);
        assert!(self.app.open.contains(&self.item(track, n).id), "the disclosure opens the comp");
    }

    /// The whole window at one pixel per point, or `part` of it at two.
    fn shot(&mut self, name: &str, part: Option<Rect>) -> PathBuf {
        let image = self.renderer.render(&self.ctx, &self.output).expect("the frame could not be rendered");
        let image = match part {
            Some(r) => {
                let r = r.intersect(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0)));
                image::imageops::crop_imm(
                    &image,
                    (r.left() * 2.0) as u32,
                    (r.top() * 2.0) as u32,
                    (r.width() * 2.0) as u32,
                    (r.height() * 2.0) as u32,
                )
                .to_image()
            }
            None => image::imageops::resize(&image, 1440, 900, image::imageops::FilterType::Triangle),
        };
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("shots");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.png"));
        image.save(&path).unwrap();
        eprintln!("shot: {}", path.display());
        path
    }

    /// The rows of `track`, takes included, from `from` to `to` seconds.
    fn rows(&self, track: usize, from: f64, to: f64) -> Rect {
        let l = &self.app.layout;
        let (top, takes) = l.rows[track];
        let bottom = if takes > 0 { l.take_y(track, takes - 1).1 + 4.0 } else { l.track_y(track).1 + 4.0 };
        Rect::from_min_max(pos2(l.x(from) - 6.0, top), pos2(l.x(to) + 6.0, bottom))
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

#[test]
fn the_window_opens_with_closed_comps_drawn_as_single_items() {
    let mut rig = Rig::new();
    assert_eq!(rig.app.proj.check(), Ok(()));
    let texts = rig.texts();
    for want in ["Lead", "Two comps", "Plain A", "Take 2", "Lead  (4 takes)"] {
        assert!(texts.iter().any(|t| t == want), "{want} is not drawn: {texts:?}");
    }
    rig.shot("closed", None);
    let r = rig.rows(0, 2.0, 18.0);
    rig.shot("closed-comp", Some(r));
}

#[test]
fn the_disclosure_opens_a_comp_into_its_take_rows() {
    let mut rig = Rig::new();
    rig.open(0, 0);
    assert_eq!(rig.app.layout.rows[0].1, 4);
    assert!(rig.texts().iter().any(|t| t == "Take 4"));
    rig.shot("open", None);
    let r = rig.rows(0, 2.0, 18.0);
    rig.shot("open-comp", Some(r));
}

#[test]
fn ctrl_drag_slips_a_comp_takes_and_transitions_together() {
    let mut rig = Rig::new();
    rig.open(0, 0);
    let before = rig.item(0, 0).clone();
    let (a, b) = (rig.at(0, 9.0, 0.6), rig.at(0, 10.0, 0.6));
    rig.drag(a, b, CTRL);
    assert!(rig.app.status.contains("slips"), "{}", rig.app.status);
    let r = rig.rows(0, 2.0, 18.0);
    rig.shot("mid-slip", Some(r));
    rig.release(b, CTRL);
    let after = rig.item(0, 0).clone();
    assert_eq!((after.start, after.len), (before.start, before.len));
    assert!((after.offset - (before.offset - 1.0)).abs() < 1e-6, "{} to {}", before.offset, after.offset);
    assert_eq!(after.content, before.content);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.item(0, 0), &before, "undo");
}

#[test]
fn a_comp_moves_trims_fades_and_stretches_like_a_plain_item() {
    let mut rig = Rig::new();
    let before = rig.item(0, 0).clone();
    // Move by the body.
    rig.drag_and_drop(rig.at(0, 9.0, 0.6), rig.at(0, 10.0, 0.6), NONE);
    assert!((rig.item(0, 0).start - 3.0).abs() < 1e-6);
    assert_eq!(rig.item(0, 0).content, before.content);
    // Trim by the right edge.
    let end = rig.item(0, 0).end();
    rig.drag_and_drop(rig.at(0, end, 0.6) - vec2(3.0, 0.0), rig.at(0, end - 2.0, 0.6) - vec2(3.0, 0.0), NONE);
    assert!((rig.item(0, 0).end() - (end - 2.0)).abs() < 1e-6);
    assert_eq!(rig.item(0, 0).rate, 1.0);
    // Fade in by the top left corner.
    let start = rig.item(0, 0).start;
    rig.drag_and_drop(rig.at(0, start, 0.0) + vec2(5.0, 5.0), rig.at(0, start + 1.5, 0.0) + vec2(5.0, 5.0), NONE);
    assert!((rig.item(0, 0).fade_in - 1.5).abs() < 0.01, "{}", rig.item(0, 0).fade_in);
    // Stretch by the right edge with alt.
    let (end, len) = (rig.item(0, 0).end(), rig.item(0, 0).len);
    rig.drag(rig.at(0, end, 0.6) - vec2(3.0, 0.0), rig.at(0, end + 2.0, 0.6) - vec2(3.0, 0.0), ALT);
    assert!(rig.app.status.contains("stretches the comp"), "{}", rig.app.status);
    rig.release(rig.at(0, end + 2.0, 0.6), ALT);
    let it = rig.item(0, 0).clone();
    assert!((it.len - (len + 2.0)).abs() < 1e-6 && (it.rate - len / (len + 2.0)).abs() < 1e-6, "{} {}", it.len, it.rate);
    assert_eq!(it.content, before.content, "nothing inside changed through all of it");
    rig.open(0, 0);
    let r = rig.rows(0, 2.0, 20.0);
    rig.shot("moved-trimmed-faded-stretched", Some(r));
}

#[test]
fn the_split_tool_makes_two_comps_and_one_half_moves_alone() {
    let mut rig = Rig::new();
    rig.key(Key::Num2, NONE);
    assert_eq!(rig.app.tool, Tool::Split);
    rig.click(rig.at(0, 9.0, 0.6));
    assert_eq!(rig.app.proj.tracks[0].items.len(), 2);
    rig.key(Key::Num1, NONE);
    let left = rig.item(0, 0).clone();
    rig.drag_and_drop(rig.at(0, 12.0, 0.6), rig.at(0, 13.0, 0.6), NONE);
    assert_eq!(rig.item(0, 0), &left);
    assert!((rig.item(0, 1).start - 10.0).abs() < 1e-6);
    rig.open(0, 1);
    rig.shot("after-split", None);
}

#[test]
fn two_comps_dragged_over_each_other_crossfade() {
    let mut rig = Rig::new();
    rig.open(1, 0);
    rig.open(1, 1);
    let r = rig.rows(1, 0.5, 17.5);
    rig.shot("two-comps-crossfaded", Some(r));
    // Drag the second further over the first: a longer crossfade, nothing else.
    let before = rig.item(1, 1).content.clone();
    rig.drag_and_drop(rig.at(1, 14.0, 0.6), rig.at(1, 13.0, 0.6), NONE);
    let (a, b) = (rig.item(1, 0).clone(), rig.item(1, 1).clone());
    assert!((b.start - 7.5).abs() < 1e-6 && (a.end() - 9.0).abs() < 1e-6);
    assert_eq!(b.content, before);
    let spans = rig.app.proj.played(1);
    assert!(spans.iter().filter(|s| s.item == b.id).all(|s| s.envs.contains(&Env { from: 7.5, to: 9.0 })));
    let r = rig.rows(1, 0.5, 17.5);
    rig.shot("two-comps-longer-crossfade", Some(r));
}

#[test]
fn the_comp_tool_swipes_and_a_transition_drags() {
    let mut rig = Rig::new();
    rig.open(0, 0);
    let takes = rig.comp(0, 0).takes.clone();
    let third = takes[2].id;
    rig.key(Key::Num4, NONE);
    // Take 3 has a hole from 9 to 12 on the timeline: swipe across it.
    rig.drag(rig.take(0, 2, 7.0), rig.take(0, 2, 13.0), NONE);
    assert!(rig.app.status.contains("swipe"), "{}", rig.app.status);
    rig.release(rig.take(0, 2, 13.0), NONE);
    let c = rig.comp(0, 0).clone();
    assert_eq!(c.takes, takes, "a swipe moves no audio");
    assert_eq!(c.take_at(rig.item(0, 0).to_content(10.0)), third);
    let r = rig.rows(0, 2.0, 18.0);
    rig.shot("swiped-over-a-hole", Some(r));
    // Drag the transition at 7 to 8.
    let i = c.transitions.iter().position(|t| (rig.item(0, 0).from_content(t.at) - 7.0).abs() < 1e-6).unwrap();
    rig.key(Key::Num1, NONE);
    rig.drag_and_drop(rig.at(0, 7.0, 0.7), rig.at(0, 8.0, 0.7), NONE);
    let moved = rig.comp(0, 0).transitions[i].at;
    assert!((rig.item(0, 0).from_content(moved) - 8.0).abs() < 1e-6);
    assert_eq!(rig.comp(0, 0).takes, takes);
    // Alt-drag sets its crossfade.
    rig.drag_and_drop(rig.at(0, 8.0, 0.7), rig.at(0, 8.5, 0.7), ALT);
    assert!((rig.comp(0, 0).transitions[i].fade - (DEFAULT_XFADE + 1.0)).abs() < 1e-6);
    // A double click on another take switches the stretch.
    let first = takes[0].id;
    let p = rig.take(0, 0, 10.0);
    rig.double_click(p);
    assert_eq!(rig.comp(0, 0).take_at(rig.item(0, 0).to_content(10.0)), first);
    let r = rig.rows(0, 2.0, 18.0);
    rig.shot("transition-moved-crossfade-set-stretch-switched", Some(r));
}

#[test]
fn a_takes_item_takes_the_same_gestures_as_any_item() {
    let mut rig = Rig::new();
    rig.open(0, 0);
    let before = rig.comp(0, 0).clone();
    // Take 2's item runs from 1 to 19 on the timeline (the comp shows 2 to 18 of it).
    rig.drag_and_drop(rig.take(0, 1, 9.0), rig.take(0, 1, 9.5), NONE);
    let c = rig.comp(0, 0).clone();
    assert!((c.takes[1].items[0].start - 0.5).abs() < 1e-6);
    assert_eq!(c.transitions, before.transitions, "moving a take's item moves no transition");
    assert!(matches!(rig.app.sel, Sel::Inner { .. }));
    // Slip it back with ctrl: the audio is where it was, the item is not.
    rig.drag_and_drop(rig.take(0, 1, 9.0), rig.take(0, 1, 8.5), CTRL);
    let x = rig.comp(0, 0).takes[1].items[0].clone();
    assert!((x.offset - 0.5).abs() < 1e-6 && (x.start - 0.5).abs() < 1e-6);
    // Split it with S at the playhead, trim the right half, fade it.
    rig.click(rig.at(3, 12.0, 0.5));
    rig.click(rig.take(0, 1, 9.0));
    rig.key(Key::S, NONE);
    assert_eq!(rig.comp(0, 0).takes[1].items.len(), 2);
    rig.drag_and_drop(rig.take(0, 1, 12.0) + vec2(3.0, 0.0), rig.take(0, 1, 13.0) + vec2(3.0, 0.0), NONE);
    let x = rig.comp(0, 0).takes[1].items[1].clone();
    assert!((rig.item(0, 0).from_content(x.start) - 13.0).abs() < 1e-6);
    assert_eq!(rig.comp(0, 0).transitions, before.transitions);
    assert_eq!(rig.app.proj.check(), Ok(()));
    let r = rig.rows(0, 0.5, 19.5);
    rig.shot("take-item-moved-split-trimmed", Some(r));
}

#[test]
fn recording_over_a_plain_item_makes_a_comp_and_again_adds_a_take() {
    let mut rig = Rig::new();
    // The plain item on the last track runs from 4 to 10: record from 8.
    rig.click(rig.at(3, 12.0, 0.5));
    assert_eq!(rig.app.cur_track, 3);
    rig.playhead(8.0);
    rig.key(Key::R, NONE);
    let it = rig.item(3, 0).clone();
    assert_eq!((it.start, it.end()), (4.0, 12.0));
    assert_eq!(it.comp().unwrap().takes.len(), 2);
    assert!(rig.app.open.contains(&it.id), "the new comp opens so that the takes are seen");
    rig.frame(vec![], NONE);
    let r = rig.rows(3, 3.0, 15.0);
    rig.shot("recorded-over-a-plain-item", Some(r));
    rig.playhead(6.0);
    rig.key(Key::R, NONE);
    assert_eq!(rig.comp(3, 0).takes.len(), 3);
    rig.frame(vec![], NONE);
    let r = rig.rows(3, 3.0, 15.0);
    rig.shot("recorded-a-third-take", Some(r));
    // Flatten: plain items again, of what it played.
    rig.key(Key::F, NONE);
    assert!(rig.app.proj.tracks[3].items.iter().all(|i| i.comp().is_none()));
    rig.frame(vec![], NONE);
    let r = rig.rows(3, 3.0, 15.0);
    rig.shot("flattened", Some(r));
}
