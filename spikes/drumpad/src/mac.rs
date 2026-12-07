//! The two ways macOS tells about fingers on the trackpad, and holding the pointer still.

use crate::touch::{self, Contact, Metrics, Source};
use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSApplication, NSEvent, NSEventMask, NSEventType, NSTouchPhase, NSTouchType, NSTouchTypeMask};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};

pub static GESTURE_EVENTS: AtomicU64 = AtomicU64::new(0);
pub static PRESSURE_EVENTS: AtomicU64 = AtomicU64::new(0);

/// Both sources. Called once the window exists.
pub fn install() {
    let Some(mtm) = MainThreadMarker::new() else { return touch::note("not on the main thread: no touches") };
    appkit(mtm);
    if let Err(e) = private() {
        touch::note(format!("private framework: {e}"));
    }
}

// --- AppKit -------------------------------------------------------------------------------

fn appkit(mtm: MainThreadMarker) {
    // Touches go only to a view that asks for them: winit's view does not, so ask for it.
    let app = NSApplication::sharedApplication(mtm);
    let mut views = 0;
    for window in app.windows().iter() {
        if let Some(view) = window.contentView() {
            view.setAllowedTouchTypes(NSTouchTypeMask::Indirect);
            // Else a finger that rests (a thumb at the edge) is cancelled and never reported.
            view.setWantsRestingTouches(true);
            views += 1;
        }
    }
    if views == 0 {
        touch::note("AppKit: no window to ask for touches");
    }
    let watch = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit hands over a live event for the length of the call.
        let e = unsafe { event.as_ref() };
        match e.r#type() {
            NSEventType::Gesture => {
                GESTURE_EVENTS.fetch_add(1, Ordering::Relaxed);
                let mut contacts = Vec::new();
                for t in e.touchesMatchingPhase_inView(NSTouchPhase::Any, None).iter() {
                    // A direct touch has no position on the trackpad and asking throws.
                    if t.r#type() != NSTouchType::Indirect {
                        continue;
                    }
                    let phase = t.phase();
                    if phase.intersects(NSTouchPhase::Ended | NSTouchPhase::Cancelled) {
                        continue;
                    }
                    let identity = t.identity();
                    // SAFETY: the identity is an NSObject; `hash` agrees with `isEqual:`.
                    let id: usize = unsafe { msg_send![&*identity, hash] };
                    let p = t.normalizedPosition();
                    contacts.push(Contact { id: id as u64, x: p.x as f32, y: p.y as f32, metrics: None });
                }
                touch::frame(Source::AppKit, None, &contacts);
            }
            NSEventType::Pressure => {
                PRESSURE_EVENTS.fetch_add(1, Ordering::Relaxed);
                touch::pressure(e.stage() as i64, e.pressure());
            }
            _ => {}
        }
        event.as_ptr()
    });
    // SAFETY: the block returns the event it was given.
    let token: Option<Retained<AnyObject>> =
        unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::Gesture | NSEventMask::Pressure, &watch) };
    match token {
        // For the life of the process.
        Some(token) => std::mem::forget(token),
        None => touch::note("AppKit: the event monitor was refused"),
    }
}

// --- MultitouchSupport (private) ----------------------------------------------------------

/// One contact as the private framework hands it over. The layout is reverse engineered
/// (it has been stable since 10.5 and is what every tool that reads it uses): 96 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
struct Finger {
    frame: c_int,
    timestamp: f64,
    identifier: c_int,
    /// 1, 2 hovering; 3 making touch; 4 touching; 5 breaking touch; 6, 7 leaving.
    state: c_int,
    finger_id: c_int,
    hand_id: c_int,
    position: [f32; 2],
    velocity: [f32; 2],
    size: f32,
    pressure: f32,
    angle: f32,
    major: f32,
    minor: f32,
    absolute: [f32; 4],
    unknown: [c_int; 2],
    density: f32,
}

const _: () = assert!(std::mem::size_of::<Finger>() == 96);

type Callback = extern "C" fn(device: *mut c_void, fingers: *const Finger, count: c_int, timestamp: f64, frame: c_int) -> c_int;

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFArrayGetCount(array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(array: *const c_void, index: isize) -> *const c_void;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGAssociateMouseAndMouseCursorPosition(connected: u32) -> i32;
}

extern "C" fn contacts(device: *mut c_void, fingers: *const Finger, count: c_int, _timestamp: f64, _frame: c_int) -> c_int {
    let fingers = if fingers.is_null() || count <= 0 {
        &[][..]
    } else {
        // SAFETY: the framework passes `count` contacts, alive for the call.
        unsafe { std::slice::from_raw_parts(fingers, count as usize) }
    };
    // Each trackpad (built-in, a Magic Trackpad) numbers its contacts from zero.
    let group = (device as usize as u64 >> 4) as u32;
    let down: Vec<Contact> = fingers
        .iter()
        .filter(|f| f.state == 3 || f.state == 4)
        .map(|f| Contact {
            id: f.identifier as u32 as u64 | ((group as u64) << 32),
            x: f.position[0],
            y: f.position[1],
            metrics: Some(Metrics { size: f.size, pressure: f.pressure, density: f.density, major: f.major, minor: f.minor }),
        })
        .collect();
    touch::frame(Source::Private, Some(group), &down);
    0
}

fn private() -> Result<(), String> {
    const PATH: &CStr = c"/System/Library/PrivateFrameworks/MultitouchSupport.framework/MultitouchSupport";
    // SAFETY: plain C calls; every pointer is checked before use.
    unsafe {
        let lib = dlopen(PATH.as_ptr(), 2 /* RTLD_NOW */);
        if lib.is_null() {
            let why = dlerror();
            return Err(if why.is_null() { "not found".into() } else { CStr::from_ptr(why).to_string_lossy().into_owned() });
        }
        let sym = |name: &CStr| {
            let f = dlsym(lib, name.as_ptr());
            if f.is_null() { Err(format!("no {}", name.to_string_lossy())) } else { Ok(f) }
        };
        let create_list: extern "C" fn() -> *const c_void = std::mem::transmute(sym(c"MTDeviceCreateList")?);
        let register: extern "C" fn(*const c_void, Callback) = std::mem::transmute(sym(c"MTRegisterContactFrameCallback")?);
        let start: extern "C" fn(*const c_void, c_int) -> c_int = std::mem::transmute(sym(c"MTDeviceStart")?);
        let list = create_list();
        if list.is_null() {
            return Err("no multitouch devices".into());
        }
        let n = CFArrayGetCount(list);
        if n == 0 {
            return Err("no multitouch devices".into());
        }
        for i in 0..n {
            let device = CFArrayGetValueAtIndex(list, i);
            register(device, contacts);
            start(device, 0);
        }
        // The list and the devices are kept for the life of the process.
        touch::note(format!("private framework: listening to {n} trackpad(s)"));
    }
    Ok(())
}

/// Holds the pointer still, so drumming does not move it (or click) out of the window.
/// Tap-to-click and two-finger scrolling still happen, in place.
pub fn hold_pointer(hold: bool) {
    // SAFETY: a plain call; macOS lets go again when the process ends.
    unsafe {
        CGAssociateMouseAndMouseCursorPosition(u32::from(!hold));
    }
}
