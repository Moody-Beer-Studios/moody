//! The helper process: it holds one plug-in, runs AppKit for its editor, and plays the
//! blocks the host puts in the shared memory. The host talks to it in lines of JSON over
//! its stdin; it answers and reports over (what was) its stdout.

use crate::shm::{self, Region};
use moody_dsp::fx::Fx;
use moody_plugins::{PluginFx, PluginHandle, describe_bundle, keep_editors_off_screen};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBitmapImageFileType, NSEventMask, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSDictionary};
use serde_json::{Value, json};
use std::fs::File;
use std::io::{BufRead, Write};
use std::os::fd::FromRawFd;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc;
use std::time::Instant;

struct Helper {
    out: File,
    app: Retained<NSApplication>,
    handle: Option<PluginHandle>,
    region: Option<Arc<Region>>,
    /// The editor's window, shown by the spike itself in the way under trial.
    window: Option<Retained<NSWindow>>,
    was_key: bool,
    was_active: bool,
}

pub fn run() -> ! {
    // What a plug-in prints must not be read as an answer: answers go on a copy of stdout,
    // and stdout itself becomes stderr.
    // SAFETY: file descriptors of our own, at the start of the process.
    let out = unsafe {
        let fd = libc::dup(1);
        libc::dup2(2, 1);
        File::from_raw_fd(fd)
    };
    let (tx, rx) = mpsc::channel::<Value>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if let Ok(cmd) = serde_json::from_str(&line) {
                let _ = tx.send(cmd);
            }
        }
        // The host is gone: so is the reason to be here.
        std::process::exit(0);
    });
    let mtm = MainThreadMarker::new().expect("the helper's main thread");
    let app = NSApplication::sharedApplication(mtm);
    // No Dock icon and no menu bar of its own.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.finishLaunching();
    let mut helper = Helper { out, app, handle: None, region: None, window: None, was_key: false, was_active: false };
    loop {
        helper.pump(0.004);
        while let Ok(cmd) = rx.try_recv() {
            let re = cmd["id"].clone();
            let mut answer = match helper.obey(&cmd) {
                Ok(v) => v,
                Err(e) => json!({ "error": e }),
            };
            answer["re"] = re;
            helper.say(&answer);
        }
        helper.tick();
    }
}

impl Helper {
    fn say(&mut self, v: &Value) {
        let _ = writeln!(self.out, "{v}");
    }

    /// AppKit's events, for as long as `secs`.
    fn pump(&self, secs: f64) {
        let until = NSDate::dateWithTimeIntervalSinceNow(secs);
        // SAFETY: the run loop mode is AppKit's own constant.
        while let Some(event) = self.app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&until),
            unsafe { NSDefaultRunLoopMode },
            true,
        ) {
            self.app.sendEvent(&event);
        }
    }

    fn tick(&mut self) {
        let Some(handle) = &mut self.handle else { return };
        let tick = handle.tick();
        let mut events = Vec::new();
        if tick.space > 0 {
            events.push(json!({ "event": "space", "count": tick.space }));
        }
        if tick.editor_closed {
            self.window = None;
            events.push(json!({ "event": "editor_closed" }));
        }
        if tick.restart {
            events.push(json!({ "event": "restart" }));
        }
        if tick.state_dirty {
            events.push(json!({ "event": "dirty" }));
        }
        if !tick.param_changes.is_empty() {
            events.push(json!({ "event": "params", "count": tick.param_changes.len() }));
        }
        if let Some(window) = &self.window {
            let (key, active) = (window.isKeyWindow(), self.app.isActive());
            if key != self.was_key || active != self.was_active {
                (self.was_key, self.was_active) = (key, active);
                events.push(json!({ "event": "focus", "key": key, "active": active }));
            }
        }
        for e in events {
            self.say(&e);
        }
    }

    fn obey(&mut self, cmd: &Value) -> Result<Value, String> {
        let text = |key: &str| cmd[key].as_str().ok_or_else(|| format!("no {key}"));
        match text("cmd")? {
            "load" => {
                let bundle = PathBuf::from(text("bundle")?);
                let id = match cmd["plugin"].as_str() {
                    Some(id) => id.to_owned(),
                    None => {
                        let found = describe_bundle(&bundle).map_err(|e| e.0)?;
                        found.iter().find(|p| p.is_effect()).or(found.first()).ok_or("an empty bundle")?.id.clone()
                    }
                };
                let t = Instant::now();
                let handle = PluginHandle::load(&bundle, &id).map_err(|e| e.0)?;
                let answer = json!({
                    "name": handle.info().name,
                    "id": id,
                    "params": handle.params().len(),
                    "load_ms": t.elapsed().as_secs_f64() * 1e3,
                });
                self.handle = Some(handle);
                Ok(answer)
            }
            "prepare" => {
                let handle = self.handle.as_mut().ok_or("nothing loaded")?;
                let rate = cmd["rate"].as_f64().ok_or("no rate")?;
                let block = cmd["block"].as_u64().ok_or("no block")? as usize;
                let spin_ns = cmd["spin_ns"].as_u64().unwrap_or(0);
                let mut fx = handle.take_fx().ok_or("its audio half is taken")?;
                let t = Instant::now();
                fx.prepare(rate, block);
                let ms = t.elapsed().as_secs_f64() * 1e3;
                let active = fx.is_active();
                let region = Arc::new(Region::open(text("shm")?));
                // The host's workgroup, when it has one for the helper's audio thread to join.
                let workgroup = match cmd["workgroup"].as_str() {
                    Some(name) => Some(
                        crate::ports::fetch(name)
                            .and_then(crate::ports::workgroup)
                            .map(shm::Workgroup)
                            .ok_or("the host's workgroup did not arrive")?,
                    ),
                    None => None,
                };
                let joins = workgroup.is_some();
                self.region = Some(region.clone());
                std::thread::Builder::new()
                    .name("audio".into())
                    .spawn(move || audio(fx, region, block as f64 / rate, spin_ns, workgroup))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "active": active, "latency": handle.latency(), "prepare_ms": ms, "workgroup": joins }))
            }
            "param" => {
                let handle = self.handle.as_mut().ok_or("nothing loaded")?;
                let id = cmd["param"].as_u64().ok_or("no param")? as u32;
                if let Some(value) = cmd["value"].as_f64() {
                    handle.set_param(id, value);
                }
                Ok(json!({ "value": handle.param_value(id) }))
            }
            "params" => {
                let handle = self.handle.as_ref().ok_or("nothing loaded")?;
                let list: Vec<Value> = handle
                    .params()
                    .iter()
                    .filter(|p| !p.hidden && !p.read_only)
                    .take(cmd["take"].as_u64().unwrap_or(8) as usize)
                    .map(|p| json!({ "id": p.id, "name": p.name, "min": p.min, "max": p.max, "value": handle.param_value(p.id) }))
                    .collect();
                Ok(json!({ "params": list }))
            }
            "save" => {
                let handle = self.handle.as_ref().ok_or("nothing loaded")?;
                let bytes = handle.save_state().map_err(|e| e.0)?;
                Ok(json!({ "state": hex(&bytes) }))
            }
            "restore" => {
                let handle = self.handle.as_mut().ok_or("nothing loaded")?;
                handle.load_state(&unhex(text("state")?)).map_err(|e| e.0)?;
                Ok(json!({}))
            }
            "editor_open" => {
                let handle = self.handle.as_mut().ok_or("nothing loaded")?;
                // Made but not shown: the spike dresses the window for a helper first.
                keep_editors_off_screen(true);
                let place = cmd["x"].as_f64().zip(cmd["y"].as_f64());
                let t = Instant::now();
                handle.open_editor(text("title")?, place).map_err(|e| e.0)?;
                let window = handle.editor_window().ok_or("the editor has no window of ours")?;
                // The helper is hardly ever the active app: a panel that hides then would
                // never be seen.
                window.setHidesOnDeactivate(false);
                if cmd["mode"].as_str() == Some("panel") {
                    // Takes clicks and keys without making the helper the active app.
                    window.setStyleMask(window.styleMask() | NSWindowStyleMask::NonactivatingPanel);
                }
                window.orderFrontRegardless();
                let frame = window.frame();
                self.window = Some(window);
                Ok(json!({ "open_ms": t.elapsed().as_secs_f64() * 1e3, "w": frame.size.width, "h": frame.size.height }))
            }
            "editor_show" => {
                let window = self.window.as_ref().ok_or("no editor")?;
                match cmd["show"].as_bool() {
                    Some(false) => window.orderOut(None),
                    _ => window.orderFrontRegardless(),
                }
                Ok(json!({}))
            }
            "editor_info" => {
                let window = self.window.as_ref().ok_or("no editor")?;
                Ok(json!({
                    "visible": window.isVisible(),
                    "key": window.isKeyWindow(),
                    "app_active": self.app.isActive(),
                    "number": window.windowNumber(),
                    "level": window.level(),
                    "nonactivating": window.styleMask().contains(NSWindowStyleMask::NonactivatingPanel),
                }))
            }
            "editor_snap" => {
                let window = self.window.as_ref().ok_or("no editor")?;
                let view = window.contentView().ok_or("no content view")?;
                let bounds = view.bounds();
                let rep = view.bitmapImageRepForCachingDisplayInRect(bounds).ok_or("no bitmap")?;
                view.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
                // SAFETY: an empty dictionary of properties is what PNG takes.
                let png = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }
                    .ok_or("no png")?;
                std::fs::write(text("path")?, png.to_vec()).map_err(|e| e.to_string())?;
                Ok(json!({ "w": rep.pixelsWide(), "h": rep.pixelsHigh() }))
            }
            "editor_close" => {
                self.window = None;
                self.handle.as_mut().ok_or("nothing loaded")?.close_editor();
                Ok(json!({}))
            }
            "quit" => {
                if let Some(region) = &self.region {
                    region.quit.store(1, SeqCst);
                }
                if let Some(handle) = &mut self.handle {
                    handle.close_editor();
                }
                self.say(&json!({ "re": cmd["id"] }));
                std::process::exit(0);
            }
            other => Err(format!("what is {other}?")),
        }
    }
}

/// The helper's audio thread: sleeps until the host asks for a block, plays it in place,
/// says it is done.
fn audio(mut fx: PluginFx, region: Arc<Region>, period_secs: f64, spin_ns: u64, workgroup: Option<shm::Workgroup>) {
    shm::realtime(period_secs);
    // In the host's workgroup the system counts this thread's work toward the host's
    // deadline. The helper's process ends with the thread in it, so it never leaves.
    let joined = workgroup.as_ref().map(|wg| wg.join());
    region.joined.store(joined.as_ref().is_some_and(|j| j.is_some()) as u32, SeqCst);
    std::mem::forget(joined);
    let mut seen = region.req.load(SeqCst);
    while region.quit.load(SeqCst) == 0 {
        let Some(req) = shm::wait(&region.req, seen, &region.helper_parked, spin_ns, None) else { continue };
        let t = shm::now();
        let frames = (region.frames.load(SeqCst) as usize).min(shm::MAX_BLOCK);
        // SAFETY: the host leaves the block alone from asking until it is told it is done.
        let (l, r) = unsafe { region.block(frames) };
        fx.process(l, r);
        region.seen_ns.store(t, SeqCst);
        region.done_ns.store(shm::now(), SeqCst);
        seen = req;
        shm::post(&region.done, req, &region.host_parked);
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap_or(0)).collect()
}
