//! Looking at what the rig's window draws: pictures rendered offscreen through wgpu, as
//! the real window would show them, and the text that was drawn where. No window, no
//! display and no screen control are needed, so this works for any test at any step.
//!
//! - `rig.look("name")` writes the whole window, at one pixel per point.
//! - `rig.look_at("name", rect)` writes the part of the window in `rect` (points), at
//!   the full Retina resolution: use it for anything small.
//! - `rig.texts()` / `rig.texts_in(rect)` list the text drawn, cheaply and without a
//!   picture.
//! - `MOODY_LOOK=1 cargo test …` writes a picture of every rig as it was when its test
//!   ended, also when the test failed.
//!
//! Pictures go to `target/tmp/look/<test>/<name>.png`, and their paths are printed.

use super::{PIXELS_PER_POINT, Rig};
use eframe::egui::{self, Rect, Shape};
use eframe::egui_wgpu;
use egui_kittest::{LazyRenderer, TestRenderer};
use image::{DynamicImage, RgbaImage};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

/// A software renderer on a busy machine (WARP on CI, with every test drawing) can outlast
/// egui_kittest's 10 s wait for a frame. So one picture is drawn at a time over all tests, with
/// the machine's cores to itself, and one that still takes too long is drawn again, twice at
/// most. Before that what was given up on is let finish (`idle`): it would go on in the queue, and
/// the next try would wait for both. Inside the lazy renderer, which forgets how to make its
/// renderer, and the textures, when its first frame fails.
struct Patient<R, I> {
    renderer: R,
    idle: I,
}

static DRAWING: Mutex<()> = Mutex::new(());

impl<R: TestRenderer, I: Fn()> TestRenderer for Patient<R, I> {
    fn handle_delta(&mut self, delta: &mut egui::TexturesDelta) {
        self.renderer.handle_delta(delta);
    }

    fn render(&mut self, ctx: &egui::Context, output: &egui::FullOutput) -> Result<RgbaImage, String> {
        // A test that failed while it drew leaves nothing behind that the next one needs.
        let _alone = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        let mut tries = 0;
        loop {
            match self.renderer.render(ctx, output) {
                Err(e) if e.contains("timed out") && tries < 2 => {
                    tries += 1;
                    (self.idle)();
                }
                rendered => return rendered,
            }
        }
    }
}

/// How long a frame that was given up on may still take before the next try.
const IDLE: Duration = Duration::from_secs(60);

/// Pictures at one pixel per point: `MOODY_LOOK_COARSE=1`, for CI's Windows and Linux, whose machines
/// have no graphics card. Most take over two seconds for a picture at the Retina resolution, and a
/// third of that for one of a quarter of the pixels. Text in it is less sharp.
fn coarse() -> bool {
    std::env::var_os("MOODY_LOOK_COARSE").is_some_and(|v| !v.is_empty())
}

/// The rig's renderer, made at the first picture.
pub fn renderer() -> LazyRenderer {
    LazyRenderer::new(|| {
        let state = egui_kittest::wgpu::create_render_state(
            egui_kittest::wgpu::default_wgpu_setup(),
            egui_wgpu::RendererOptions::PREDICTABLE,
        );
        let device = state.device.clone();
        // A wait that ends in time or not: the next try says what is wrong.
        let idle = move || {
            let _ = device.poll(egui_wgpu::wgpu::PollType::Wait { submission_index: None, timeout: Some(IDLE) });
        };
        Patient { renderer: egui_kittest::wgpu::WgpuTestRenderer::from_render_state(state), idle }
    })
}

#[test]
fn a_first_picture_that_times_out_is_drawn_again_once_the_renderer_is_idle() {
    use std::cell::Cell;
    use std::rc::Rc;

    /// Every frame given up on is in the way of the next until it is waited for.
    struct Slow {
        drawn: u32,
        busy: Rc<Cell<bool>>,
    }
    impl TestRenderer for Slow {
        fn handle_delta(&mut self, _: &mut egui::TexturesDelta) {}
        fn render(&mut self, _: &egui::Context, _: &egui::FullOutput) -> Result<RgbaImage, String> {
            assert!(!self.busy.get(), "drawn again while the last try was still in the queue");
            self.drawn += 1;
            self.busy.set(self.drawn < 3);
            if self.busy.get() { Err("PollError: timed out".into()) } else { Ok(RgbaImage::new(1, 1)) }
        }
    }
    let mut renderer = LazyRenderer::new(|| {
        let busy = Rc::new(Cell::new(false));
        let waited = busy.clone();
        Patient { renderer: Slow { drawn: 0, busy }, idle: move || waited.set(false) }
    });
    renderer.render(&egui::Context::default(), &egui::FullOutput::default()).unwrap();
}

impl Rig {
    /// Writes a picture of the whole window, scaled to one pixel per point (1440 × 900),
    /// and returns its path.
    pub fn look(&mut self, name: &str) -> PathBuf {
        let image = self.render_to_look_at();
        if coarse() {
            return self.save(name, &image);
        }
        let (w, h) = (image.width() as f32 / PIXELS_PER_POINT, image.height() as f32 / PIXELS_PER_POINT);
        let image =
            DynamicImage::from(image).resize_exact(w as u32, h as u32, image::imageops::FilterType::Triangle).into_rgba8();
        self.save(name, &image)
    }

    /// Writes a picture of the part of the window in `rect`, given in points as the
    /// layout gives them, at full resolution, and returns its path.
    pub fn look_at(&mut self, name: &str, rect: Rect) -> PathBuf {
        let image = self.render_to_look_at();
        let scale = if coarse() { 1.0 } else { PIXELS_PER_POINT };
        let window = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(image.width() as f32, image.height() as f32));
        let px = Rect::from_min_max(rect.min * scale, rect.max * scale).intersect(window);
        assert!(px.width() >= 1.0 && px.height() >= 1.0, "{rect:?} is outside the window");
        let image = DynamicImage::from(image);
        let image = image.crop_imm(px.min.x as u32, px.min.y as u32, px.width() as u32, px.height() as u32).into_rgba8();
        self.save(name, &image)
    }

    /// Every piece of text the last frame drew, with where it shows, top to bottom and
    /// left to right. Text clipped out of sight is left out.
    pub fn texts(&self) -> Vec<(Rect, String)> {
        reading_order(self.drawn_texts())
    }

    /// The text the last frame drew inside `rect`, in reading order: put in lines among
    /// themselves, so that text elsewhere at nearly their height does not split a line.
    pub fn texts_in(&self, rect: Rect) -> Vec<String> {
        let inside = self.drawn_texts().into_iter().filter(|(r, _)| rect.intersects(*r)).collect();
        reading_order(inside).into_iter().map(|(_, text)| text).collect()
    }

    fn drawn_texts(&self) -> Vec<(Rect, String)> {
        // Each text with the clip it was drawn in.
        let mut found: Vec<(Rect, String, Rect)> = Vec::new();
        self.drawn(|output| {
            for clipped in &output.shapes {
                let mut texts = Vec::new();
                collect(&clipped.shape, clipped.clip_rect, &mut texts);
                found.extend(texts.into_iter().map(|(rect, text)| (rect, text, clipped.clip_rect)));
            }
        });
        if self.window.is_none() {
            // What a task's window drawn inside the main one covers is not read: text under
            // it drawn before its title, the first text the window draws.
            for (title, rect) in self.app.task_windows() {
                let Some(window) = rect else { continue };
                let title_line = window.with_max_y(window.top() + 24.0);
                let Some(at) = found.iter().position(|(r, text, _)| text == title && title_line.contains_rect(*r)) else {
                    continue;
                };
                let mut n = 0;
                found.retain(|(r, _, _)| {
                    n += 1;
                    n > at || !window.intersects(*r)
                });
            }
        }
        found.into_iter().map(|(rect, text, _)| (rect, text)).collect()
    }

    /// Where item `n` of track `row` is drawn, with a margin of a few points: a rect to
    /// hand to `look_at` or `texts_in`.
    pub fn item_rect(&self, row: usize, n: usize) -> Rect {
        let item = &self.items(row)[n];
        Rect::from_min_max(self.at(item.start, row, 0.0), self.at(item.start + item.len, row, 1.0)).expand(4.0)
    }

    /// The whole row of track `row` (hidden take lanes aside): its header and its lane.
    pub fn row_rect(&self, row: usize) -> Rect {
        let (top, bottom) = (self.at(0.0, row, 0.0).y, self.at(0.0, row, 1.0).y);
        Rect::from_min_max(egui::pos2(0.0, top), egui::pos2(self.app.layout().lanes.right(), bottom))
    }

    /// The last frame, drawn at `PIXELS_PER_POINT`. Pictures are cut and shrunk through
    /// `DynamicImage`, which is compiled in the image crate, optimised: `imageops` is generic, so
    /// it is compiled here, without, and copying one picture took a tenth of a second.
    pub fn render(&mut self) -> RgbaImage {
        self.render_at(PIXELS_PER_POINT)
    }

    /// The last frame for a picture that no test reads the pixels of.
    fn render_to_look_at(&mut self) -> RgbaImage {
        self.render_at(if coarse() { 1.0 } else { PIXELS_PER_POINT })
    }

    fn render_at(&mut self, scale: f32) -> RgbaImage {
        // The renderer asks the context for the scale; the frame stays laid out as it was.
        self.ctx.input_mut(|i| i.pixels_per_point = scale);
        let (ctx, renderer) = (&self.ctx, &mut self.renderer);
        let rendered = match &self.window {
            None => renderer.render(ctx, &self.output),
            Some(_) => super::windows::render(ctx, renderer, self.window.as_deref()),
        };
        self.ctx.input_mut(|i| i.pixels_per_point = PIXELS_PER_POINT);
        // A second window is drawn into the main one's picture, from its corner.
        let image = rendered.unwrap_or_else(|e| panic!("the frame could not be rendered: {e:?}"));
        let size = self.window_size() * scale;
        let (w, h) = ((size.x as u32).min(image.width()), (size.y as u32).min(image.height()));
        if (w, h) == image.dimensions() {
            return image;
        }
        DynamicImage::from(image).crop_imm(0, 0, w, h).into_rgba8()
    }

    fn save(&self, name: &str, image: &RgbaImage) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("look").join(&self.test);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.png"));
        image.save(&path).unwrap();
        eprintln!("look: {}", path.display());
        path
    }
}

/// Top to bottom and left to right. Text on one line can differ a point or two in height: a
/// text within 3 points of a line's first is on it. Not a grid of fixed lines, which a panel
/// moved by a point or two crosses.
fn reading_order(mut found: Vec<(Rect, String)>) -> Vec<(Rect, String)> {
    found.sort_by(|(a, _), (b, _)| a.center().y.total_cmp(&b.center().y));
    let mut lines: Vec<Vec<(Rect, String)>> = Vec::new();
    for text in found {
        match lines.last_mut() {
            Some(line) if text.0.center().y - line[0].0.center().y <= 3.0 => line.push(text),
            _ => lines.push(vec![text]),
        }
    }
    for line in &mut lines {
        line.sort_by(|(a, _), (b, _)| a.left().total_cmp(&b.left()));
    }
    lines.concat()
}

fn collect(shape: &Shape, clip: Rect, found: &mut Vec<(Rect, String)>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, clip, found)),
        Shape::Text(text) => {
            let rect = text.visual_bounding_rect().intersect(clip);
            if rect.is_positive() && !text.galley.text().trim().is_empty() {
                found.push((rect, text.galley.text().to_string()));
            }
        }
        _ => {}
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        if std::env::var_os("MOODY_LOOK").is_some() {
            self.look(if std::thread::panicking() { "failed" } else { "end" });
        }
        // The test plug-ins are strict about the host, as real ones are: a rig that used
        // them fails when the host did what their format forbids.
        let said = self.plugin_misbehaviour();
        if !said.is_empty() && !std::thread::panicking() {
            panic!("the host misbehaved toward a test plug-in:\n{said}");
        }
    }
}
