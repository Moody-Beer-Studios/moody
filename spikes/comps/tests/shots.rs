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
const SHIFT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: false };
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

    /// A point on the name tag of take row `k` of the comp `n` of `track`.
    fn tag(&self, track: usize, n: usize, k: usize) -> Pos2 {
        let l = &self.app.layout;
        pos2(l.x(self.item(track, n).start) + 20.0, l.take_y(track, k).0 + 10.0)
    }

    /// What the track plays, as (source, from, to), in order.
    fn plays(&self, track: usize) -> Vec<(usize, f64, f64)> {
        let mut spans: Vec<_> = self.app.proj.played(track).iter().map(|s| (s.source, s.out_start, s.out_end)).collect();
        spans.sort_by(|a, b| a.1.total_cmp(&b.1));
        spans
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
    for want in ["Lead", "Two comps", "Plain A", "Take 2", "Lead  (4 takes)", "5 Mute"] {
        assert!(texts.iter().any(|t| t == want), "{want} is not drawn: {texts:?}");
    }
    rig.shot("closed", None);
}

#[test]
fn an_open_comp_shows_its_takes_cut_off_at_its_edges() {
    let mut rig = Rig::new();
    rig.open(0, 0);
    assert_eq!(rig.app.layout.rows[0].1, 4);
    assert!(rig.texts().iter().any(|t| t == "Take 4"));
    // Take 1's item runs from 1 to 19 and the comp from 2 to 18: outside the comp there is
    // nothing to see and nothing to grab.
    let outside = rig.take(0, 0, 1.5);
    assert_eq!(rig.app.hit(outside), moody_comps_spike::ui::Hit::None);
    let r = rig.rows(0, 0.5, 19.5);
    rig.shot("open-clipped", Some(r));
}

#[test]
fn ctrl_drag_slips_a_comp_takes_and_transitions_together() {
    let mut rig = Rig::new();
    rig.open(0, 0);
    let before = rig.item(0, 0).clone();
    let (a, b) = (rig.at(0, 9.0, 0.6), rig.at(0, 10.0, 0.6));
    rig.drag(a, b, CTRL);
    assert!(rig.app.status.contains("slips"), "{}", rig.app.status);
    rig.release(b, CTRL);
    let after = rig.item(0, 0).clone();
    assert_eq!((after.start, after.len), (before.start, before.len));
    assert!((after.offset - (before.offset - 1.0)).abs() < 1e-6, "{} to {}", before.offset, after.offset);
    assert_eq!(after.content, before.content);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.item(0, 0), &before, "undo");
}

#[test]
fn slipping_a_comp_past_the_end_of_a_short_take_lets_the_take_before_carry_on() {
    let mut rig = Rig::new();
    // Take 1, chosen for the last stretch (from 16 on the timeline), is cut back to 16.5.
    rig.app.edit(|p| {
        let id = p.tracks[0].items[0].id;
        let c = p.comp_mut(0, id).unwrap();
        let inner = c.takes[0].items[0].id;
        trim_end(&mut c.takes[0].items, inner, 15.5, &[30.0; 8]);
    });
    rig.frame(vec![], NONE);
    rig.open(0, 0);
    let (first, third) = (rig.comp(0, 0).takes[0].id, rig.comp(0, 0).takes[2].id);
    let it = rig.item(0, 0).clone();
    assert_eq!(it.comp().unwrap().playing_at(it.to_content(17.0)), Some(third), "Take 3, chosen before it, carries on");
    // Slip a second earlier: Take 1 ends at 15.5 now, and Take 3 is heard from there.
    rig.drag_and_drop(rig.at(0, 9.0, 0.6), rig.at(0, 8.0, 0.6), CTRL);
    let it = rig.item(0, 0).clone();
    assert!((it.offset - 2.0).abs() < 1e-6);
    let c = it.comp().unwrap();
    assert_eq!((c.playing_at(it.to_content(15.2)), c.playing_at(it.to_content(16.0))), (Some(first), Some(third)));
    let last = *rig.plays(0).last().unwrap();
    assert!((last.2 - 18.0).abs() < 1e-6 && (last.1 - (15.5 - CARRY_FADE)).abs() < 1e-6, "no hole at the end: {last:?}");
    rig.frame(vec![], NONE);
    let r = rig.rows(0, 9.0, 18.5);
    rig.shot("slipped-past-a-short-take", Some(r));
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
    // A click on an item puts the playhead there.
    rig.click(rig.at(0, 11.0, 0.6));
    assert!((rig.app.playhead - 11.0).abs() < 1e-6);
}

#[test]
fn the_split_tool_cuts_a_comp_through_every_take_and_an_edge_pulled_out_takes_the_pieces_along() {
    let mut rig = Rig::new();
    let whole = rig.plays(0);
    rig.key(Key::Num2, NONE);
    assert_eq!(rig.app.tool, Tool::Split);
    rig.click(rig.at(0, 9.0, 0.6));
    assert_eq!(rig.app.proj.tracks[0].items.len(), 2);
    // Timeline 9 is local 8: Take 3 has a hole from 7 to 10, so it is not cut.
    let ends =
        |c: &Comp| c.takes.iter().map(|t| t.items.iter().map(|i| (i.start, i.end())).collect::<Vec<_>>()).collect::<Vec<_>>();
    assert_eq!(ends(rig.comp(0, 0)), [vec![(0.0, 8.0)], vec![(0.0, 8.0)], vec![(0.0, 7.0)], vec![(0.0, 8.0)]]);
    assert_eq!(ends(rig.comp(0, 1)), [vec![(8.0, 18.0)], vec![(8.0, 18.0)], vec![(10.0, 18.0)], vec![(8.0, 18.0)]]);
    assert_eq!(rig.plays(0).len(), whole.len() + 1, "the same audio, cut once more: at the split");
    rig.key(Key::Num1, NONE);
    // The left half's right edge, pulled a second out: the pieces that end on it come
    // along in the one gesture (Take 3's, which ends earlier, stays), and the two halves
    // now overlap: a crossfade.
    rig.drag_and_drop(rig.at(0, 9.0, 0.6) - vec2(3.0, 0.0), rig.at(0, 10.0, 0.6) - vec2(3.0, 0.0), NONE);
    assert!((rig.item(0, 0).end() - 10.0).abs() < 1e-6, "{}", rig.item(0, 0).end());
    assert_eq!(ends(rig.comp(0, 0)), [vec![(0.0, 9.0)], vec![(0.0, 9.0)], vec![(0.0, 7.0)], vec![(0.0, 9.0)]]);
    rig.open(0, 0);
    let r = rig.rows(0, 1.5, 18.5);
    rig.shot("split-left-edge-pulled-out", Some(r));
    rig.key(Key::Z, CMD);
    // One half moves alone.
    let left = rig.item(0, 0).clone();
    rig.drag_and_drop(rig.at(0, 12.0, 0.6), rig.at(0, 13.0, 0.6), NONE);
    assert_eq!(rig.item(0, 0), &left);
    assert!((rig.item(0, 1).start - 10.0).abs() < 1e-6);
    // Glue is the way back: move it home, select the left half, G.
    rig.drag_and_drop(rig.at(0, 13.0, 0.6), rig.at(0, 12.0, 0.6), NONE);
    rig.click(rig.at(0, 5.0, 0.6));
    rig.key(Key::G, NONE);
    assert_eq!(rig.app.proj.tracks[0].items.len(), 1, "{}", rig.app.note);
    assert_eq!(ends(rig.comp(0, 0)), [vec![(0.0, 18.0)], vec![(0.0, 18.0)], vec![(0.0, 7.0), (10.0, 18.0)], vec![(0.0, 18.0)]]);
    assert_eq!(rig.plays(0), whole);
}

#[test]
fn one_comp_is_open_per_track_and_two_comps_glue_with_a_row_for_every_take() {
    let mut rig = Rig::new();
    rig.open(1, 0);
    rig.open(0, 0);
    let (verse, chorus) = (rig.item(1, 0).id, rig.item(1, 1).id);
    rig.open(1, 1);
    assert!(!rig.app.open.contains(&verse) && rig.app.open.contains(&chorus), "opening the second closes the first");
    assert!(rig.app.open.contains(&rig.item(0, 0).id), "a comp on another track stays open");
    // They overlap half a second (a crossfade). Drag the second clear of the first, to
    // where they touch, select the first and glue.
    rig.drag_and_drop(rig.at(1, 14.0, 0.6), rig.at(1, 14.5, 0.6), NONE);
    assert!((rig.item(1, 1).start - 9.0).abs() < 1e-6);
    let before = rig.plays(1);
    rig.click(rig.at(1, 3.0, 0.6));
    rig.key(Key::G, NONE);
    assert_eq!(rig.app.proj.tracks[1].items.len(), 1, "{}", rig.app.note);
    let c = rig.comp(1, 0).clone();
    assert_eq!(
        c.takes.iter().map(|t| (t.name.as_str(), t.items.len())).collect::<Vec<_>>(),
        [("Take 1", 1), ("Take 2", 1), ("Take 1", 1), ("Take 2", 1)],
        "four takes of four sources: four rows, names kept"
    );
    assert_eq!(rig.plays(1), before, "and it plays what the two played");
    assert_eq!(rig.app.proj.check(), Ok(()));
    rig.frame(vec![], NONE);
    rig.open(1, 0);
    let r = rig.rows(1, 0.5, 18.0);
    rig.shot("two-comps-glued-rows-of-their-own", Some(r));
}

#[test]
fn a_copy_of_a_comp_is_a_comp_of_its_own_and_glues_to_its_original_row_on_row() {
    let mut rig = Rig::new();
    // Verse runs from 1 to 9; Chorus is in the way of a copy, so it goes.
    rig.click(rig.at(1, 14.0, 0.6));
    rig.key(Key::Delete, NONE);
    rig.click(rig.at(1, 3.0, 0.6));
    rig.key(Key::D, NONE);
    let (orig, copy) = (rig.item(1, 0).clone(), rig.item(1, 1).clone());
    assert_eq!((copy.start, copy.end()), (9.0, 17.0));
    assert!(matches!(rig.app.sel, Sel::Item { id, .. } if id == copy.id), "the copy is selected");
    let (c, d) = (orig.comp().unwrap(), copy.comp().unwrap());
    assert!(d.takes.iter().all(|t| c.take(t.id).is_none()), "its takes are its own");
    assert_eq!(c.transitions.len(), d.transitions.len());
    let before = rig.plays(1);
    assert_eq!(before.len(), 4);
    // Glued: the takes are of the same sources, so they share rows.
    rig.click(rig.at(1, 3.0, 0.6));
    rig.key(Key::G, NONE);
    assert_eq!(rig.app.proj.tracks[1].items.len(), 1, "{}", rig.app.note);
    assert_eq!(rig.comp(1, 0).takes.iter().map(|t| t.items.len()).collect::<Vec<_>>(), [2, 2]);
    assert_eq!(rig.plays(1), before);
    rig.open(1, 0);
    let r = rig.rows(1, 0.5, 17.5);
    rig.shot("copy-glued-to-its-original-rows-shared", Some(r));
    // Alt on an edge stretches, as before: the plain item C (15 to 19) to 20.
    rig.drag_and_drop(rig.at(2, 19.0, 0.6) - vec2(3.0, 0.0), rig.at(2, 20.0, 0.6) - vec2(3.0, 0.0), ALT);
    assert!((rig.item(2, 2).len - 5.0).abs() < 1e-6 && rig.item(2, 2).rate < 1.0);
    // Alt on the body copies: C to 21, and it is the copy that is selected.
    let c = rig.item(2, 2).clone();
    rig.drag(rig.at(2, 16.0, 0.6), rig.at(2, 22.0, 0.6), ALT);
    assert!(rig.app.status.contains("copies"), "{}", rig.app.status);
    rig.release(rig.at(2, 22.0, 0.6), ALT);
    let items = rig.app.proj.tracks[2].items.clone();
    assert_eq!(items.len(), 4);
    assert_eq!(items[2], c, "the original stays");
    assert_eq!((items[3].start, items[3].offset, items[3].rate, &items[3].content), (21.0, c.offset, c.rate, &c.content));
    assert!(matches!(rig.app.sel, Sel::Item { id, .. } if id == items[3].id));
}

#[test]
fn a_copy_inside_a_take_lands_on_its_row_and_moves_no_transition() {
    let mut rig = Rig::new();
    rig.open(0, 0);
    let before = rig.comp(0, 0).clone();
    let (second, third) = (before.takes[1].id, before.takes[2].id);
    // Take 3 is chosen from 13 to 16 and has a hole from 8 to 11. Swipe it over 6.5 to 13
    // as well: in the hole Take 2, chosen before it, fills in.
    rig.key(Key::Num4, NONE);
    rig.drag_and_drop(rig.take(0, 2, 6.5), rig.take(0, 2, 13.0), NONE);
    rig.key(Key::Num1, NONE);
    let (it, chosen) = (rig.item(0, 0).clone(), rig.comp(0, 0).clone());
    assert_eq!((chosen.take_at(it.to_content(9.5)), chosen.playing_at(it.to_content(9.5))), (third, Some(second)));
    // Alt-drag Take 3's first piece (1 to 8) three seconds later: the copy runs from 4 to
    // 11, over the original by four seconds (a crossfade) and through the hole.
    rig.drag_and_drop(rig.take(0, 2, 5.0), rig.take(0, 2, 8.0), ALT);
    let c = rig.comp(0, 0).clone();
    assert_eq!(c.transitions, chosen.transitions, "no transition moved");
    assert_eq!(c.takes[2].items.len(), 3);
    assert_eq!(
        (c.takes[0].clone(), c.takes[1].clone(), c.takes[3].clone()),
        (before.takes[0].clone(), before.takes[1].clone(), before.takes[3].clone())
    );
    assert_eq!(
        c.playing_at(it.to_content(9.5)),
        Some(third),
        "the copy is heard where its take is chosen: {:?}",
        c.takes[2].items.iter().map(|i| (i.start, i.end())).collect::<Vec<_>>()
    );
    assert!(matches!(rig.app.sel, Sel::Inner { take, .. } if take == third));
    assert_eq!(rig.app.proj.check(), Ok(()));
    rig.frame(vec![], NONE);
    let r = rig.rows(0, 1.5, 18.5);
    rig.shot("copied-inside-a-take", Some(r));
}

#[test]
fn the_stretch_tool_stretches_by_the_nearer_edge_and_a_double_click_opens_a_comp() {
    let mut rig = Rig::new();
    // A double click on a comp's body opens it, and another closes it.
    let id = rig.item(0, 0).id;
    rig.double_click(rig.at(0, 9.0, 0.6));
    assert!(rig.app.open.contains(&id));
    rig.double_click(rig.at(0, 9.0, 0.6));
    assert!(!rig.app.open.contains(&id));
    rig.double_click(rig.at(0, 9.0, 0.6));
    // Tool 3: a drag in the right half of an item stretches it by its end.
    rig.key(Key::Num3, NONE);
    assert_eq!(rig.app.tool, Tool::Stretch);
    let before = rig.item(0, 0).clone();
    rig.drag(rig.at(0, 15.0, 0.6), rig.at(0, 17.0, 0.6), NONE);
    assert!(rig.app.status.contains("stretches the comp"), "{}", rig.app.status);
    rig.release(rig.at(0, 17.0, 0.6), NONE);
    let it = rig.item(0, 0).clone();
    assert!(
        (it.start - 2.0).abs() < 1e-6 && (it.len - 18.0).abs() < 1e-6 && (it.rate - 16.0 / 18.0).abs() < 1e-6,
        "{} {} {}",
        it.start,
        it.len,
        it.rate
    );
    assert_eq!(it.content, before.content, "one time map: nothing inside changed");
    // The transition that was at 10 is at 2 + 8 * 18 / 16 now, with its takes.
    assert!((it.from_content(9.0) - 11.0).abs() < 1e-6);
    // In the left half: by its start, the end staying where it is.
    rig.drag_and_drop(rig.at(0, 4.0, 0.6), rig.at(0, 3.0, 0.6), NONE);
    let it = rig.item(0, 0).clone();
    assert!((it.start - 1.0).abs() < 1e-6 && (it.end() - 20.0).abs() < 1e-6 && (it.rate - 16.0 / 19.0).abs() < 1e-6);
    // And a take's item, inside: Take 4's, by its end. The transitions stay.
    let transitions = rig.comp(0, 0).transitions.clone();
    let x = rig.comp(0, 0).takes[3].items[0].clone();
    rig.drag_and_drop(rig.take(0, 3, 15.0), rig.take(0, 3, 14.0), NONE);
    let y = rig.comp(0, 0).takes[3].items[0].clone();
    assert!(y.len < x.len && y.rate > x.rate && y.start == x.start, "{} {}", y.len, y.rate);
    assert_eq!(rig.comp(0, 0).transitions, transitions);
    assert_eq!(rig.app.proj.check(), Ok(()));
    rig.frame(vec![], NONE);
    let r = rig.rows(0, 0.5, 20.5);
    rig.shot("stretched-with-the-stretch-tool", Some(r));
}

#[test]
fn the_comp_tool_swipes_and_a_transition_drags() {
    let mut rig = Rig::new();
    rig.open(0, 0);
    let takes = rig.comp(0, 0).takes.clone();
    let (first, third) = (takes[0].id, takes[2].id);
    rig.key(Key::Num4, NONE);
    // Take 3 has a hole from 8 to 11 on the timeline: swipe across it.
    rig.drag(rig.take(0, 2, 4.0), rig.take(0, 2, 13.0), NONE);
    assert!(rig.app.status.contains("swipe"), "{}", rig.app.status);
    rig.release(rig.take(0, 2, 13.0), NONE);
    let (it, c) = (rig.item(0, 0).clone(), rig.comp(0, 0).clone());
    assert_eq!(c.takes, takes, "a swipe moves no audio");
    assert_eq!(c.take_at(it.to_content(9.0)), third, "Take 3 is chosen across its hole");
    assert_eq!(c.playing_at(it.to_content(9.0)), Some(first), "and in the hole Take 1, chosen before it, carries on");
    assert_eq!(c.playing_at(it.to_content(12.0)), Some(third));
    rig.frame(vec![], NONE);
    let r = rig.rows(0, 2.0, 18.0);
    rig.shot("swiped-across-a-hole-the-take-before-carries-on", Some(r));
    // Drag the transition at 4 to 5.
    let i = c.transitions.iter().position(|t| (it.from_content(t.at) - 4.0).abs() < 1e-6).unwrap();
    rig.key(Key::Num1, NONE);
    rig.drag_and_drop(rig.at(0, 4.0, 0.7), rig.at(0, 5.0, 0.7), NONE);
    let moved = rig.comp(0, 0).transitions[i].at;
    assert!((rig.item(0, 0).from_content(moved) - 5.0).abs() < 1e-6);
    assert_eq!(rig.comp(0, 0).takes, takes);
    // Alt-drag sets its crossfade.
    rig.drag_and_drop(rig.at(0, 5.0, 0.7), rig.at(0, 5.5, 0.7), ALT);
    assert!((rig.comp(0, 0).transitions[i].fade - (DEFAULT_XFADE + 1.0)).abs() < 1e-6);
    // A double click on another take switches the stretch.
    let fourth = takes[3].id;
    rig.double_click(rig.take(0, 3, 10.0));
    assert_eq!(rig.comp(0, 0).take_at(rig.item(0, 0).to_content(10.0)), fourth);
}

#[test]
fn a_takes_item_takes_the_same_gestures_and_the_fills_it_leaves_become_transitions() {
    let mut rig = Rig::new();
    rig.open(0, 0);
    let before = rig.comp(0, 0).clone();
    let (first, second, third, fourth) = (before.takes[0].id, before.takes[1].id, before.takes[2].id, before.takes[3].id);
    let choice =
        |rig: &Rig| rig.comp(0, 0).transitions.iter().map(|t| (rig.item(0, 0).from_content(t.at), t.take)).collect::<Vec<_>>();
    assert_eq!(choice(&rig), [(6.0, second), (10.0, fourth), (13.0, third), (16.0, first)]);
    // Take 2 is chosen from 6 to 10 on the timeline, after Take 1 and before Take 4. Cut
    // its item at 8 and delete what follows: the gap is at the end of its stretch, so
    // Take 4, chosen after it, reaches back; and with the edit done, that is a transition:
    // Take 4 is chosen from 8, and the transition at 10 only repeated that.
    rig.click(rig.take(0, 1, 9.0));
    assert!(matches!(rig.app.sel, Sel::Inner { .. }));
    rig.playhead(8.0);
    rig.key(Key::S, NONE);
    assert_eq!(rig.comp(0, 0).takes[1].items.len(), 2);
    rig.click(rig.take(0, 1, 9.0));
    rig.key(Key::Delete, NONE);
    assert_eq!(choice(&rig), [(6.0, second), (8.0, fourth), (13.0, third), (16.0, first)]);
    assert!(rig.comp(0, 0).fills().is_empty());
    // Move what is left of it a second later. It still covers its stretch: nothing to fill,
    // no transition moves, and what is heard from 6 to 8 is a second earlier in the take.
    rig.drag(rig.take(0, 1, 5.0), rig.take(0, 1, 6.0), NONE);
    assert!(rig.app.status.contains("transitions, which stay"), "{}", rig.app.status);
    rig.release(rig.take(0, 1, 6.0), NONE);
    assert!((rig.comp(0, 0).takes[1].items[0].start - 1.0).abs() < 1e-6);
    assert_eq!(choice(&rig), [(6.0, second), (8.0, fourth), (13.0, third), (16.0, first)]);
    // Trim its start in to 7: a gap at the start of the stretch, which Take 1, chosen
    // before it, fills; when the drag ends Take 2 is chosen from 7 instead of from 6.
    rig.drag_and_drop(rig.take(0, 1, 2.0) + vec2(3.0, 0.0), rig.take(0, 1, 7.0) + vec2(3.0, 0.0), NONE);
    assert_eq!(choice(&rig), [(7.0, second), (8.0, fourth), (13.0, third), (16.0, first)]);
    assert!(rig.comp(0, 0).fills().is_empty());
    let (it, c) = (rig.item(0, 0).clone(), rig.comp(0, 0).clone());
    assert_eq!(
        (c.playing_at(it.to_content(6.5)), c.playing_at(it.to_content(7.5)), c.playing_at(it.to_content(9.5))),
        (Some(first), Some(second), Some(fourth))
    );
    rig.frame(vec![], NONE);
    let r = rig.rows(0, 1.5, 18.5);
    rig.shot("take-item-trimmed-at-both-ends-fills-are-transitions", Some(r));
    // The price of storing them: trimmed back out to 6, the item is as it was, but the
    // comp is not. Take 1 is still chosen to 7.
    rig.drag_and_drop(rig.take(0, 1, 7.0) + vec2(3.0, 0.0), rig.take(0, 1, 6.0) + vec2(3.0, 0.0), NONE);
    assert!((rig.comp(0, 0).takes[1].items[0].start - 5.0).abs() < 1e-6);
    assert_eq!(choice(&rig), [(7.0, second), (8.0, fourth), (13.0, third), (16.0, first)]);
    // Slip it with ctrl: its edges stay.
    let x = rig.comp(0, 0).takes[1].items[0].clone();
    rig.drag_and_drop(rig.take(0, 1, 7.5), rig.take(0, 1, 7.0), CTRL);
    let y = rig.comp(0, 0).takes[1].items[0].clone();
    assert!((y.offset - (x.offset + 0.5)).abs() < 1e-6 && y.start == x.start && y.len == x.len);
    assert_eq!(rig.app.proj.check(), Ok(()));
}

#[test]
fn a_fill_left_by_a_swipe_is_a_point_worked_out_until_it_is_dragged() {
    use moody_comps_spike::ui::Hit;
    let mut rig = Rig::new();
    rig.open(0, 0);
    let before = rig.comp(0, 0).clone();
    let (first, third) = (before.takes[0].id, before.takes[2].id);
    // Take 3 has a hole from 8 to 11 on the timeline. Swiped over 4 to 13, Take 1, chosen
    // before it, fills the hole: a fill point at each side of it, worked out, not stored.
    rig.key(Key::Num4, NONE);
    rig.drag_and_drop(rig.take(0, 2, 4.0), rig.take(0, 2, 13.0), NONE);
    rig.key(Key::Num1, NONE);
    let (id, it) = (rig.item(0, 0).id, rig.item(0, 0).clone());
    let swiped = rig.comp(0, 0).clone();
    assert_eq!(swiped.fills(), [it.to_content(8.0), it.to_content(11.0)]);
    assert_eq!(rig.app.hit(rig.at(0, 8.0, 0.7)), Hit::Fill { track: 0, comp: id, at: it.to_content(8.0) });
    assert_eq!(rig.app.hit(rig.take(0, 3, 11.0)), Hit::Fill { track: 0, comp: id, at: it.to_content(11.0) });
    assert!(matches!(rig.app.hit(rig.at(0, 4.0, 0.7)), Hit::Transition { .. }));
    rig.hover(rig.at(0, 11.0, 0.7), NONE);
    assert!(rig.app.status.starts_with("Fill point"), "{}", rig.app.status);
    rig.frame(vec![], NONE);
    let r = rig.rows(0, 1.5, 18.5);
    rig.shot("fill-points-at-a-hole", Some(r));
    // A click on one changes nothing. A drag makes it a transition: the one at 11 to 11.5,
    // and with it the other side of the hole, since Take 1 is now chosen over the hole.
    rig.click(rig.at(0, 11.0, 0.7));
    assert_eq!(rig.comp(0, 0).transitions, swiped.transitions);
    rig.drag_and_drop(rig.at(0, 11.0, 0.7), rig.at(0, 11.5, 0.7), NONE);
    let c = rig.comp(0, 0).clone();
    let choice: Vec<(f64, Id)> = c.transitions.iter().map(|t| (it.from_content(t.at), t.take)).collect();
    assert_eq!(choice[..3], [(4.0, third), (8.0, first), (11.5, third)]);
    assert_eq!(
        (c.playing_at(it.to_content(9.0)), c.playing_at(it.to_content(11.2)), c.playing_at(it.to_content(12.0))),
        (Some(first), Some(first), Some(third))
    );
    assert!(c.fills().is_empty());
    assert_eq!(c.takes, before.takes, "no audio moved");
    assert_eq!(rig.app.proj.check(), Ok(()));
}

#[test]
fn recording_over_a_plain_item_makes_a_comp_and_a_take_goes_with_its_last_item() {
    let mut rig = Rig::new();
    // The plain item on the last track runs from 4 to 10: record from 8.
    rig.click(rig.at(3, 12.0, 0.5));
    assert_eq!(rig.app.cur_track, 3);
    rig.playhead(8.0);
    rig.key(Key::R, NONE);
    let it = rig.item(3, 0).clone();
    assert_eq!((it.start, it.end()), (4.0, 12.0));
    assert_eq!(it.comp().unwrap().takes.len(), 2);
    assert!(rig.app.open.contains(&it.id), "a recording opens the comp it makes, unless told not to");
    // O: the next one does not.
    rig.key(Key::Z, CMD);
    rig.key(Key::T, NONE);
    rig.key(Key::O, NONE);
    assert!(!rig.app.record_opens);
    assert!(rig.texts().iter().any(|t| t.contains("O: leaves closed")), "{:?}", rig.texts());
    rig.click(rig.at(3, 13.0, 0.5));
    rig.playhead(8.0);
    rig.key(Key::R, NONE);
    assert!(rig.app.open.is_empty() && rig.comp(3, 0).takes.len() == 2);
    rig.key(Key::O, NONE);
    rig.playhead(6.0);
    rig.key(Key::R, NONE);
    assert_eq!(rig.comp(3, 0).takes.len(), 3);
    assert!(rig.app.open.contains(&rig.item(3, 0).id));
    rig.frame(vec![], NONE);
    let r = rig.rows(3, 3.0, 15.0);
    rig.shot("recorded-a-third-take", Some(r));
    // Delete the third take's only item: no empty row is left behind.
    rig.click(rig.take(3, 2, 7.0));
    rig.key(Key::Delete, NONE);
    assert_eq!(rig.comp(3, 0).takes.len(), 2);
    assert_eq!(rig.app.layout.rows[3].1, 2);
    rig.frame(vec![], NONE);
    let r = rig.rows(3, 3.0, 15.0);
    rig.shot("a-take-went-with-its-last-item", Some(r));
    // Shift-Del removes a whole take, whatever it holds: one take left is no comp.
    rig.click(rig.take(3, 1, 11.0));
    rig.key(Key::Delete, SHIFT);
    let items = rig.app.proj.tracks[3].items.clone();
    assert!(items.iter().all(|i| i.comp().is_none()), "{}", rig.app.note);
    assert_eq!(
        items.iter().map(|i| (i.name.as_str(), i.start, i.end())).collect::<Vec<_>>(),
        [("Guitar", 4.0, 10.0)],
        "the old item, as it was"
    );
    assert_eq!(rig.app.layout.rows[3].1, 0);
}

#[test]
fn a_comp_and_a_plain_item_do_not_glue() {
    let mut rig = Rig::new();
    // Plain B (7 to 13) and Plain C (15 to 19): record over C to make it a comp, bring it
    // up against B, and try to glue B to it.
    rig.click(rig.at(2, 20.0, 0.5));
    rig.playhead(16.0);
    rig.key(Key::R, NONE);
    let comp = rig.app.proj.tracks[2].items.iter().position(|i| i.comp().is_some()).unwrap();
    rig.drag_and_drop(rig.at(2, 17.0, 0.3), rig.at(2, 15.0, 0.3), NONE);
    assert!((rig.item(2, comp).start - 13.0).abs() < 1e-6);
    let before = rig.app.proj.clone();
    rig.click(rig.at(2, 10.0, 0.6));
    rig.key(Key::G, NONE);
    assert_eq!(rig.app.proj, before);
    assert!(rig.app.note.contains("do not glue"), "{}", rig.app.note);
    assert!(rig.texts().iter().any(|t| t.contains("do not glue")), "the status line says so");
}

#[test]
fn the_mute_tool_silences_an_item_a_take_or_a_comp_in_place() {
    let mut rig = Rig::new();
    rig.open(0, 0);
    let before = rig.app.proj.clone();
    let played = rig.plays(0);
    rig.key(Key::Num5, NONE);
    assert_eq!(rig.app.tool, Tool::Mute);
    // A whole take, by its name tag: Take 2 plays from 6 to 10.
    rig.click(rig.tag(0, 0, 1));
    assert!(rig.comp(0, 0).takes[1].muted);
    assert_eq!(rig.comp(0, 0).transitions, before.tracks[0].items[0].comp().unwrap().transitions);
    let now = rig.plays(0);
    assert_eq!(now.len(), played.len() - 1);
    assert!(now.iter().all(|s| s.2 <= 6.02 || s.1 >= 9.98), "silent in place, nothing plays instead: {now:?}");
    assert!(rig.texts().iter().any(|t| t == "Take 2 (muted)"));
    // An item of a take, a plain item and a comp.
    rig.click(rig.take(0, 3, 11.0));
    assert!(rig.comp(0, 0).takes[3].items[0].muted);
    rig.hover(rig.take(0, 3, 11.0), NONE);
    assert!(rig.app.status.contains("muted"), "{}", rig.app.status);
    rig.click(rig.at(2, 4.0, 0.6));
    assert!(rig.item(2, 0).muted && rig.plays(2).len() == 2);
    rig.click(rig.at(1, 4.0, 0.6));
    assert!(rig.item(1, 0).muted);
    rig.frame(vec![], NONE);
    rig.shot("muted", None);
    // Clicked again, everything is as it was.
    for p in [rig.tag(0, 0, 1), rig.take(0, 3, 11.0), rig.at(2, 4.0, 0.6), rig.at(1, 4.0, 0.6)] {
        rig.click(p);
    }
    assert_eq!(rig.app.proj, before);
    assert_eq!(rig.plays(0), played);
}
