//! The focus trial: a window standing in for Moody's, and the plug-in's editor in a window
//! of the helper's. The stand-in counts the keys it gets and what the helper passes on, and
//! says in its title and on stdout who has the keyboard. It also plays an animation, drawn
//! on its main thread as Moody draws its window: whatever holds that thread up shows as a
//! stutter, and as a tall bar in the strip of frame times along the bottom.

use crate::remote::host;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBezierPath, NSBitmapImageFileType, NSColor, NSEvent,
    NSEventMask, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSRectFill, NSResponder, NSStringDrawing, NSView,
    NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSDictionary, NSPoint, NSRect, NSSize, NSString};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Keys {
    spaces: Cell<u32>,
    last: RefCell<String>,
    playing: Cell<bool>,
    /// What the stand-in is doing, said in its window.
    doing: RefCell<String>,
    began: Cell<Option<Instant>>,
    drawn: Cell<Option<Instant>>,
    /// Milliseconds between the frames drawn, the newest last.
    gaps: RefCell<VecDeque<f32>>,
    /// Gaps long enough to see, for the log.
    stalls: RefCell<Vec<f32>>,
}

/// A frame this late is a stutter anyone sees.
const STALL_MS: f32 = 50.0;
/// The song the playhead sweeps, in seconds: two bars at 120 bpm.
const SWEEP: f64 = 4.0;

fn colour(r: f64, g: f64, b: f64) {
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0).set();
}

fn fill(x: f64, y: f64, w: f64, h: f64) {
    NSRectFill(NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)));
}

fn text(what: &str, x: f64, y: f64, grey: f64) {
    let colour = NSColor::colorWithSRGBRed_green_blue_alpha(grey, grey, grey, 1.0);
    let font = NSFont::systemFontOfSize(13.0);
    let (colour, font): (&AnyObject, &AnyObject) = (&colour, &font);
    // SAFETY: AppKit's own keys, each with a value of the kind it takes.
    unsafe {
        let attrs = NSDictionary::from_slices(&[NSForegroundColorAttributeName, NSFontAttributeName], &[colour, font]);
        NSString::from_str(what).drawAtPoint_withAttributes(NSPoint::new(x, y), Some(&attrs));
    }
}

impl Keys {
    /// One frame: lanes of items, a playhead sweeping them, a ball bouncing on the beat,
    /// and the time every frame took since the one before.
    fn draw(&self, w: f64, h: f64) {
        let now = Instant::now();
        if let Some(last) = self.drawn.replace(Some(now)) {
            let gap = now.duration_since(last).as_secs_f32() * 1e3;
            let mut gaps = self.gaps.borrow_mut();
            gaps.push_back(gap);
            if gaps.len() as f64 > w / 3.0 {
                gaps.pop_front();
            }
            if gap > STALL_MS {
                self.stalls.borrow_mut().push(gap);
            }
        }
        let t = self.began.get().map_or(0.0, |b| b.elapsed().as_secs_f64());
        let (strip, top) = (90.0, h - 34.0);
        colour(0.10, 0.11, 0.13);
        fill(0.0, 0.0, w, h);

        // Lanes with items, as a song would have them.
        let lanes: [(f64, f64, f64, &[(f64, f64)]); 4] = [
            (0.85, 0.45, 0.30, &[(0.0, 0.48), (0.5, 0.5)]),
            (0.35, 0.65, 0.85, &[(0.0, 0.23), (0.25, 0.23), (0.5, 0.23), (0.75, 0.25)]),
            (0.55, 0.75, 0.40, &[(0.125, 0.35), (0.625, 0.3)]),
            (0.75, 0.55, 0.85, &[(0.25, 0.7)]),
        ];
        let lane = (top - strip - 20.0) / lanes.len() as f64;
        for (i, (r, g, b, items)) in lanes.iter().enumerate() {
            let y = top - (i + 1) as f64 * lane;
            colour(0.13, 0.14, 0.17);
            fill(0.0, y + 2.0, w, lane - 4.0);
            colour(r * 0.7, g * 0.7, b * 0.7);
            for (from, len) in items.iter() {
                fill(from * w + 1.0, y + 6.0, len * w - 2.0, lane - 12.0);
            }
        }
        // Beat lines, the bar lines brighter.
        for beat in 0..8 {
            let grey = if beat % 4 == 0 { 0.45 } else { 0.25 };
            colour(grey, grey, grey);
            fill(beat as f64 / 8.0 * w, strip + 20.0, 1.0, top - strip - 20.0);
        }
        // The playhead, and a ball that lands on every beat.
        let at = (t % SWEEP) / SWEEP * w;
        let playing = self.playing.get();
        if playing {
            colour(0.35, 0.95, 0.45)
        } else {
            colour(0.95, 0.95, 0.95)
        }
        fill(at - 1.0, strip + 20.0, 2.0, top - strip - 20.0);
        let up = (t * 2.0 * std::f64::consts::PI).sin().abs();
        let ball = NSRect::new(NSPoint::new(at - 9.0, strip + 22.0 + up * (lane - 22.0)), NSSize::new(18.0, 18.0));
        NSBezierPath::bezierPathWithOvalInRect(ball).fill();

        // The frame times: one bar a frame, red when it was late enough to see.
        colour(0.07, 0.07, 0.09);
        fill(0.0, 0.0, w, strip);
        let gaps = self.gaps.borrow();
        let scale = (strip - 22.0) / 60.0;
        for (i, gap) in gaps.iter().enumerate() {
            if *gap > STALL_MS {
                colour(0.95, 0.30, 0.25)
            } else {
                colour(0.35, 0.75, 0.95)
            }
            fill(i as f64 * 3.0, 0.0, 2.0, (*gap as f64).min(60.0) * scale);
        }
        colour(0.5, 0.5, 0.5);
        fill(0.0, 16.7 * scale, w, 1.0);
        let longest = gaps.iter().copied().fold(0.0f32, f32::max);
        text(
            &format!(
                "frames: last {:.1} ms, longest shown {longest:.0} ms (the line is 16.7 ms; red is over {STALL_MS:.0} ms)",
                gaps.back().copied().unwrap_or(0.0)
            ),
            10.0,
            strip - 19.0,
            0.7,
        );
        text(&format!("{}   {}", if playing { "PLAYING" } else { "stopped" }, self.doing.borrow()), 10.0, top + 9.0, 0.9);
    }
}

define_class!(
    // SAFETY: NSView has no subclassing requirements, and `HostView` has no Drop.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SpikeHostView"]
    #[ivars = Rc<Keys>]
    struct HostView;

    impl HostView {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let size = self.bounds().size;
            self.ivars().draw(size.width, size.height);
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let keys = self.ivars();
            let text = event.charactersIgnoringModifiers().map(|c| c.to_string()).unwrap_or_default();
            if text == " " {
                keys.spaces.set(keys.spaces.get() + 1);
            }
            keys.last.replace(text);
        }
    }
);

pub struct Opts {
    pub bundle: String,
    pub id: Option<String>,
    /// `panel`: the editor's window takes keys without its app becoming the active one.
    /// `app`: the helper becomes the active app when its window is clicked.
    pub mode: String,
    /// Quit by itself after this many seconds.
    pub auto: Option<f64>,
    pub snap: Option<String>,
}

pub fn run(o: &Opts) {
    let mtm = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.finishLaunching();
    let rect = NSRect::new(NSPoint::new(200.0, 200.0), NSSize::new(900.0, 560.0));
    let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Resizable;
    // SAFETY: a plain window, kept by the `Retained` (so not released on close).
    let window = unsafe {
        let w =
            NSWindow::initWithContentRect_styleMask_backing_defer(mtm.alloc(), rect, style, NSBackingStoreType::Buffered, false);
        w.setReleasedWhenClosed(false);
        w
    };
    let keys = Rc::new(Keys::default());
    let view: Retained<HostView> = {
        let this = HostView::alloc(mtm).set_ivars(keys.clone());
        // SAFETY: NSView's designated initialiser.
        unsafe { msg_send![super(this), initWithFrame: rect] }
    };
    window.setContentView(Some(&view));
    window.makeFirstResponder(Some(&view));
    window.makeKeyAndOrderFront(None);
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);

    let started = Instant::now();
    let log = |what: &str| println!("{:7.2}s  {what}", started.elapsed().as_secs_f64());
    // The stand-in must stay alive while the plug-in loads: the load is asked for, not
    // waited for, and the longest the window went without a turn is what it cost.
    keys.began.set(Some(started));
    keys.doing.replace("loading the plug-in in a helper".into());
    let pump = |secs: f64| {
        for gap in keys.stalls.borrow_mut().drain(..) {
            log(&format!("the window stood still for {gap:.0} ms"));
        }
        view.setNeedsDisplay(true);
        let until = NSDate::dateWithTimeIntervalSinceNow(secs);
        // SAFETY: the run loop mode is AppKit's own constant.
        while let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&until),
            unsafe { NSDefaultRunLoopMode },
            true,
        ) {
            app.sendEvent(&event);
        }
    };
    log("the stand-in's window is up; loading the plug-in in a helper");
    let mut hosted = None;
    let (tx, rx) = std::sync::mpsc::channel();
    let (bundle, id) = (o.bundle.clone(), o.id.clone());
    // `host` waits on the helper, so it has a thread of its own here; Moody would poll.
    std::thread::spawn(move || tx.send(host(&bundle, id.as_deref(), 48_000.0, 512, 0, None).map(SendIt)));
    let (mut turns, mut worst, mut last) = (0u32, Duration::ZERO, Instant::now());
    while hosted.is_none() {
        pump(0.008);
        turns += 1;
        worst = worst.max(last.elapsed());
        last = Instant::now();
        if let Ok(h) = rx.try_recv() {
            hosted = Some(h.expect("the plug-in loads in a helper").0);
        }
    }
    let mut hosted = hosted.unwrap();
    log(&format!(
        "{} is loaded (the helper took {:.0} ms); the window had {turns} turns meanwhile, the longest gap {:.1} ms",
        hosted.loaded["name"],
        hosted.loaded["load_ms"].as_f64().unwrap(),
        worst.as_secs_f64() * 1e3
    ));

    // Opening the editor is asked for and waited for with the window still taking turns.
    keys.doing.replace("opening the editor in the helper".into());
    let frame = window.frame();
    let asked = hosted
        .helper
        .send(json!({ "cmd": "editor_open", "title": format!("{} (helper)", hosted.loaded["name"].as_str().unwrap()),
            "mode": o.mode, "x": frame.origin.x + 80.0, "y": frame.origin.y + frame.size.height - 60.0 }));
    let opened = loop {
        pump(0.008);
        if let Some(answer) = hosted.helper.answer(asked) {
            break answer.expect("the editor opens");
        }
        assert!(hosted.helper.alive(), "the helper died opening the editor");
    };
    log(&format!("the editor is open: {opened}"));
    keys.doing
        .replace(format!("{} plays in a helper, its editor is the helper's window", hosted.loaded["name"].as_str().unwrap()));

    let (mut transport, mut from_editor, mut editor_key, mut helper_active, mut shown) = (false, 0u32, false, false, true);
    let (mut seen_spaces, mut away_since, mut snapped) = (0u32, None::<Instant>, false);
    let mut title = String::new();
    loop {
        pump(0.008);
        keys.playing.set(transport);
        if !window.isVisible() || !hosted.helper.alive() || o.auto.is_some_and(|s| started.elapsed().as_secs_f64() > s) {
            break;
        }
        if keys.spaces.get() != seen_spaces {
            seen_spaces = keys.spaces.get();
            transport = !transport;
            log("Space in the stand-in's window");
        }
        hosted.helper.poll();
        for e in std::mem::take(&mut hosted.helper.events) {
            match e["event"].as_str() {
                Some("space") => {
                    from_editor += e["count"].as_u64().unwrap_or(1) as u32;
                    transport = !transport;
                    log("Space in the editor, passed on by the helper");
                }
                Some("focus") => {
                    (editor_key, helper_active) = (e["key"] == json!(true), e["active"] == json!(true));
                    log(&format!(
                        "the editor's window is {}the key window; the helper is {}the active app; the stand-in is {}",
                        if editor_key { "" } else { "not " },
                        if helper_active { "" } else { "not " },
                        if app.isActive() { "active" } else { "not active" }
                    ));
                }
                Some("editor_closed") => log("the editor was closed"),
                _ => log(&format!("the helper says {e}")),
            }
        }
        // The editor floats above every app's windows, so it must go when the user is in
        // neither of ours, and come back with them. A hand-over takes a moment.
        let ours = app.isActive() || helper_active;
        away_since = if ours { None } else { away_since.or(Some(Instant::now())) };
        let away = away_since.is_some_and(|t| t.elapsed() > Duration::from_millis(150));
        // Left unattended there is nobody to come back, so the editor stays.
        if away == shown && o.auto.is_none() {
            shown = !away;
            let _ = hosted.helper.send(json!({ "cmd": "editor_show", "show": shown }));
            log(if shown { "back in Moody: the editor is shown again" } else { "another app is in front: the editor is hidden" });
        }
        if let Some(path) = o.snap.as_ref().filter(|_| !snapped && started.elapsed().as_secs_f64() > o.auto.unwrap_or(4.0) - 2.0)
        {
            snapped = true;
            let info = hosted.helper.call(json!({ "cmd": "editor_info" }));
            log(&format!("the editor's window: {info:?}"));
            let snap = hosted.helper.call(json!({ "cmd": "editor_snap", "path": path }));
            log(&format!("a picture of the editor: {snap:?}"));
            log(&format!("the stand-in: active {}, its window key {}", app.isActive(), window.isKeyWindow()));
            let bounds = view.bounds();
            if let Some(rep) = view.bitmapImageRepForCachingDisplayInRect(bounds) {
                view.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
                // SAFETY: an empty dictionary of properties is what PNG takes.
                if let Some(png) =
                    unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }
                {
                    let _ = std::fs::write(path.replace(".png", "-host.png"), png.to_vec());
                }
            }
        }
        let now = format!(
            "Moody stand-in · {} · Space here {seen_spaces}, from the editor {from_editor} · last key here {:?} · keyboard: {}",
            if transport { "PLAYING" } else { "stopped" },
            keys.last.borrow(),
            if editor_key {
                "the editor"
            } else if window.isKeyWindow() {
                "this window"
            } else {
                "elsewhere"
            }
        );
        if now != title {
            window.setTitle(&NSString::from_str(&now));
            title = now;
        }
    }
    let _ = hosted.helper.call(json!({ "cmd": "quit" }));
    log("done");
}

/// The hosted plug-in's handles cross to the main thread once, when it is loaded.
struct SendIt(crate::remote::Hosted);
// SAFETY: made on the loading thread and only ever used by the one that receives it.
unsafe impl Send for SendIt {}

impl Opts {
    pub fn parse(args: &[String]) -> Opts {
        let mut o = Opts { bundle: String::new(), id: None, mode: "panel".into(), auto: None, snap: None };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--id" => o.id = it.next().cloned(),
                "--mode" => o.mode = it.next().unwrap().clone(),
                "--auto" => o.auto = it.next().unwrap().parse().ok(),
                "--snap" => o.snap = it.next().cloned(),
                _ => o.bundle = a.clone(),
            }
        }
        assert!(!o.bundle.is_empty(), "which bundle?");
        o
    }
}
