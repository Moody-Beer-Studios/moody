//! The window: the page's worker hands in the pointer, the keys and the files (`page_event`,
//! `page_file`) and asks for a frame whenever its screen shows one or the last frame asked to
//! come round again. All of it runs on that one worker, as the app's window does on its thread.

use crate::files;
use egui::{
    Context, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, TouchPhase, pos2, vec2,
};
use moody_draw::packed::Packed;
use moody_engine::Drive;
use moody_ui::{App, Options};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Instant;

/// The signs the window draws that egui's faces lack and that a system's fonts have elsewhere
/// (`fonts/README.md`).
const SYMBOLS: &[u8] = include_bytes!("../fonts/MoodySymbols.ttf");

struct Window {
    ctx: Context,
    app: App,
    /// The canvas, in points, and how many pixels a point is.
    size: [f32; 2],
    scale: f32,
    events: Vec<Event>,
    dropped: Vec<egui::DroppedFileHandle>,
    modifiers: Modifiers,
    focused: bool,
    packed: Packed,
}

#[derive(Default)]
struct Buffers {
    /// What the page hands in, and what it is told.
    given: Vec<u8>,
    told: Vec<u8>,
    /// The bytes of the files `page_changes` tells of, one after the other.
    changed: Vec<u8>,
}

/// A file dropped on the page, on its disk by now (`page_file`).
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes_async(&self) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, String>> + '_>> {
        Box::pin(std::future::ready(std::fs::read(&self.0).map_err(|e| e.to_string())))
    }
}

thread_local! {
    static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) };
    static BUFFERS: RefCell<Buffers> = RefCell::default();
}

fn with<T: Default>(f: impl FnOnce(&mut Window) -> T) -> T {
    WINDOW.with_borrow_mut(|w| w.as_mut().map(f)).unwrap_or_default()
}

/// Room for `len` bytes from the page, for the next call.
#[unsafe(no_mangle)]
extern "C" fn page_give(len: usize) -> *mut u8 {
    BUFFERS.with_borrow_mut(|b| {
        b.given.clear();
        b.given.resize(len, 0);
        b.given.as_mut_ptr()
    })
}

fn given() -> Vec<u8> {
    BUFFERS.with_borrow_mut(|b| std::mem::take(&mut b.given))
}

fn given_json() -> Value {
    serde_json::from_slice(&given()).unwrap_or_default()
}

/// Puts a file on the page's disk: its path, `path_len` bytes of what was given, then its
/// bytes. Whether it is there.
#[unsafe(no_mangle)]
extern "C" fn page_file(path_len: usize) -> bool {
    let mut path = given();
    let data = path.split_off(path_len.min(path.len()));
    std::str::from_utf8(&path).is_ok_and(|path| files::store(path, data).is_ok())
}

/// Whether there is anything at the path given.
#[unsafe(no_mangle)]
extern "C" fn page_there() -> bool {
    std::str::from_utf8(&given()).is_ok_and(|path| Path::new(path).exists())
}

/// Puts back a file or folder the browser kept, before Moody opens. Given: `head_len` bytes of
/// JSON as `page_changes` told of it, then the file's bytes.
#[unsafe(no_mangle)]
extern "C" fn page_restore(head_len: usize) {
    let mut head = given();
    let data = head.split_off(head_len.min(head.len()));
    let head: Value = serde_json::from_slice(&head).unwrap_or_default();
    let (Some(id), Some(changed)) = (head["id"].as_u64(), head["changed"].as_str().and_then(|c| c.parse().ok())) else { return };
    let names = head["names"].as_object();
    let names = names.map(|names| names.iter().filter_map(|(name, id)| Some((name.clone(), id.as_u64()?))).collect());
    files::restore(id, changed, names.map_or(files::Node::File(data), files::Node::Folder));
}

/// All that was kept is back.
#[unsafe(no_mangle)]
extern "C" fn page_restored() {
    files::restored();
}

/// What changed on the disk and the browser is to keep (`Disk::changes`): the length of the
/// JSON at `page_told`; the files' bytes are at `page_changed`, in the same order.
#[unsafe(no_mangle)]
extern "C" fn page_changes() -> usize {
    let changes = files::changes(32 << 20);
    // A page's numbers are too short for the nanoseconds since 1970: those go as text.
    let files = changes.files.iter().map(|(id, at, data)| json!({ "id": id, "changed": at.to_string(), "size": data.len() }));
    let folders = changes.folders.iter().map(|(id, at, names)| json!({ "id": id, "changed": at.to_string(), "names": names }));
    let nodes: Vec<Value> = files.chain(folders).collect();
    let told = json!({ "nodes": nodes, "gone": changes.gone, "more": changes.more }).to_string().into_bytes();
    BUFFERS.with_borrow_mut(|b| {
        b.changed = changes.files.into_iter().map(|f| f.2).collect::<Vec<_>>().concat();
        b.told = told;
        b.told.len()
    })
}

#[unsafe(no_mangle)]
extern "C" fn page_changed() -> *const u8 {
    BUFFERS.with_borrow(|b| b.changed.as_ptr())
}

/// Whether the browser could keep the last `page_changes`.
#[unsafe(no_mangle)]
extern "C" fn page_handed(kept: bool) {
    BUFFERS.with_borrow_mut(|b| b.changed = Vec::new());
    files::handed(kept);
}

/// Whether something would be lost if the page closed now.
#[unsafe(no_mangle)]
extern "C" fn page_unkept() -> bool {
    files::unkept() || with(|w| w.app.session().dirty())
}

/// Opens Moody for a canvas `width` × `height` points of `scale` pixels each. Given: the paths
/// to open, as on the command line, in JSON.
#[unsafe(no_mangle)]
extern "C" fn page_open(width: f32, height: f32, scale: f32) {
    let paths = given_json();
    let paths = paths.as_array().into_iter().flatten().filter_map(Value::as_str).map(PathBuf::from).collect();
    let options = Options {
        simulated: Some(Drive::Page),
        plugin_dirs: Vec::new(),
        finder: false,
        new_window: None,
        start_empty: false,
        // No crash report leaves a page, and a page is always the newest version.
        reports: None,
        updates: None,
        ..Options::standard(paths, Instant::now())
    };
    // Where Moody puts what it need not keep (`moody_model::system::temp_dir`).
    let _ = std::fs::create_dir_all("/tmp");
    let ctx = Context::default();
    let app = moody_ui::on_page(&ctx, options);
    let lowest = |family| egui::epaint::text::InsertFontFamily { family, priority: egui::epaint::text::FontPriority::Lowest };
    ctx.add_font(egui::epaint::text::FontInsert::new(
        "Moody Symbols",
        egui::FontData::from_static(SYMBOLS),
        moody_draw::kit::font::families().into_iter().map(lowest).collect(),
    ));
    let window = Window {
        ctx,
        app,
        size: [width, height],
        scale,
        events: Vec::new(),
        dropped: Vec::new(),
        modifiers: Modifiers::NONE,
        focused: true,
        packed: Packed::default(),
    };
    WINDOW.set(Some(window));
}

#[unsafe(no_mangle)]
extern "C" fn page_resize(width: f32, height: f32, scale: f32) {
    with(|w| (w.size, w.scale) = ([width, height], scale));
}

/// Leaves everything as it is found again: the page is closing.
#[unsafe(no_mangle)]
extern "C" fn page_close() {
    with(|w| w.app.close());
}

/// Something happened on the page: given, in JSON, as `page/worker.js` writes it.
#[unsafe(no_mangle)]
extern "C" fn page_event() {
    let e = given_json();
    with(|w| w.hear(&e));
}

/// Draws a frame at `time` seconds. The length of what it says, in JSON, at `page_told`; the
/// meshes and textures are then at `page_meshes` and so on, as `Packed` has them.
#[unsafe(no_mangle)]
extern "C" fn page_frame(time: f64) -> usize {
    let said = with(|w| w.frame(time)).to_string().into_bytes();
    BUFFERS.with_borrow_mut(|b| {
        b.told = said;
        b.told.len()
    })
}

#[unsafe(no_mangle)]
extern "C" fn page_told() -> *const u8 {
    BUFFERS.with_borrow(|b| b.told.as_ptr())
}

#[unsafe(no_mangle)]
extern "C" fn page_meshes() -> usize {
    with(|w| w.packed.meshes.as_ptr() as usize)
}

#[unsafe(no_mangle)]
extern "C" fn page_textures() -> usize {
    with(|w| w.packed.textures.as_ptr() as usize)
}

/// Where the engine leaves the sound (`moody_engine::page::Ring`), and how many frames it holds.
#[unsafe(no_mangle)]
extern "C" fn page_ring() -> *const moody_engine::page::Ring {
    &moody_engine::page::RING
}

#[unsafe(no_mangle)]
extern "C" fn page_ring_frames() -> usize {
    moody_engine::page::FRAMES
}

/// Where the engine is to find what the microphone hears (`moody_engine::page::Capture`).
#[unsafe(no_mangle)]
extern "C" fn page_capture() -> *const moody_engine::page::Capture {
    &moody_engine::page::CAPTURE
}

impl Window {
    fn hear(&mut self, e: &Value) {
        let num = |n: usize| e[n].as_f64().unwrap_or(0.0) as f32;
        let yes = |n: usize| e[n].as_bool().unwrap_or(false);
        let word = |n: usize| e[n].as_str().unwrap_or("");
        let modifiers = self.modifiers;
        let event = match word(0) {
            "move" => Event::PointerMoved(pos2(num(1), num(2))),
            "button" => {
                let button = match num(3) as i32 {
                    0 => PointerButton::Primary,
                    1 => PointerButton::Middle,
                    2 => PointerButton::Secondary,
                    3 => PointerButton::Extra1,
                    _ => PointerButton::Extra2,
                };
                Event::PointerButton { pos: pos2(num(1), num(2)), button, pressed: yes(4), modifiers }
            }
            "gone" => Event::PointerGone,
            "wheel" => Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(num(1), num(2)),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers,
            },
            "zoom" => Event::Zoom(num(1)),
            "keys" => {
                // One command key, whichever the browser's system has: this Moody shows Ctrl.
                let command = yes(2) || yes(4);
                self.modifiers = Modifiers { alt: yes(1), ctrl: command, shift: yes(3), mac_cmd: false, command };
                Event::ModifiersChanged(self.modifiers)
            }
            "key" => {
                let physical_key = Key::from_name(word(2));
                // With ⌥ held a Mac says what it would type (`å`): the key itself is meant.
                let Some(key) = Key::from_name(word(1)).or(physical_key) else { return };
                Event::Key { key, physical_key, pressed: yes(3), repeat: yes(4), modifiers }
            }
            "text" => Event::Text(word(1).into()),
            "copy" => Event::Copy,
            "cut" => Event::Cut,
            "paste" => Event::Paste(word(1).into()),
            "focus" => {
                self.focused = yes(1);
                Event::WindowFocused(self.focused)
            }
            "drop" => {
                let paths = e[1].as_array().into_iter().flatten().filter_map(Value::as_str);
                self.dropped.extend(paths.map(|p| Arc::new(Dropped(p.into())) as egui::DroppedFileHandle));
                return;
            }
            _ => return,
        };
        self.events.push(event);
    }

    fn frame(&mut self, time: f64) -> Value {
        let screen = Rect::from_min_size(Pos2::ZERO, self.size.into());
        let mut input = RawInput {
            screen_rect: Some(screen),
            time: Some(time),
            events: std::mem::take(&mut self.events),
            dropped_files: std::mem::take(&mut self.dropped),
            focused: self.focused,
            ..RawInput::default()
        };
        let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        info.native_pixels_per_point = Some(self.scale);
        info.focused = Some(self.focused);
        let ctx = self.ctx.clone();
        let mut output = ctx.run_ui(input, |ui| self.app.frame(ui));
        self.packed.pack(&ctx, &mut output);
        let mut said = json!({
            "count": self.packed.count,
            "meshes": self.packed.meshes.len(),
            "textures": self.packed.textures.len(),
            "freed": self.packed.freed,
            "cursor": format!("{:?}", output.platform_output.cursor_icon),
        });
        let root = output.viewport_output.get(&egui::ViewportId::ROOT);
        // Milliseconds until it wants to come round again by itself; none when it can wait.
        if let Some(wait) = root.map(|v| v.repaint_delay).filter(|d| d.as_secs() < 3600) {
            said["wait"] = json!(wait.as_millis() as u64);
        }
        for command in &output.platform_output.commands {
            match command {
                egui::OutputCommand::CopyText(text) => said["copy"] = json!(text),
                egui::OutputCommand::OpenUrl(open) => said["url"] = json!(open.url),
                _ => {}
            }
        }
        said
    }
}
