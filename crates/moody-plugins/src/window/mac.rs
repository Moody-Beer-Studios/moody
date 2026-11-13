//! macOS: an editor's window is an `NSPanel` made on the main thread. A floating panel stays
//! above Moody's window while Moody is the active app and hides while it is not, so it is
//! never above other apps; unlike a window that only floats, it can still become the key
//! window, so the plug-in's text fields get what is typed.
//!
//! Keys go to the plug-in first, as AppKit sends them: plain keys to its view, keys with ⌘
//! to its view's key equivalents and then to the menu bar. A plain Space that the plug-in
//! does not use travels up the responder chain to the panel's content view, which takes it
//! for the transport (`take_space`). Plug-ins that swallow every key keep Space too.

use super::off_screen;
use crate::PluginError;
use crate::editor::{Place, View};
use crate::host::Waker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSEvent, NSEventModifierFlags, NSPanel, NSResponder, NSView, NSWindow, NSWindowDelegate,
    NSWindowStyleMask,
};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

pub(crate) fn available_here() -> bool {
    true
}

/// AppKit makes windows on its main thread only.
pub(crate) fn available() -> bool {
    MainThreadMarker::new().is_some()
}

/// The content view of Moody's own window, which a floating editor is kept above.
pub(crate) fn main_view() -> Option<*mut c_void> {
    let mtm = MainThreadMarker::new()?;
    let view = NSApplication::sharedApplication(mtm).mainWindow()?.contentView()?;
    // The window holds its content view; the pointer is only lent for the call.
    Some(Retained::as_ptr(&view) as *mut c_void)
}

/// What the window and its delegate share.
struct Shared {
    /// The plug-in's view, until it is going: cleared before the editor is destroyed, so
    /// AppKit never calls it after.
    view: RefCell<Option<Rc<dyn View>>>,
    resizable: Cell<bool>,
    /// Moody is resizing the window itself, at the plug-in's request.
    ours: Cell<bool>,
    close_asked: Cell<bool>,
    space: Cell<u32>,
    waker: Option<Waker>,
}

impl Shared {
    /// The view, lent out of the cell so that a call into the plug-in borrows nothing.
    fn view(&self) -> Option<Rc<dyn View>> {
        self.view.borrow().clone()
    }

    fn wake(&self) {
        if let Some(wake) = &self.waker {
            wake();
        }
    }
}

fn round(size: NSSize) -> (u32, u32) {
    (size.width.round().max(1.0) as u32, size.height.round().max(1.0) as u32)
}

fn size((w, h): (u32, u32)) -> NSSize {
    NSSize::new(w as f64, h as f64)
}

define_class!(
    // SAFETY: NSView has no subclassing requirements, and `ContentView` has no Drop.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MoodyEditorContentView"]
    #[ivars = Rc<Shared>]
    struct ContentView;

    impl ContentView {
        /// So that a key reaches this view when the plug-in's view does not take focus.
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let held = NSEventModifierFlags::Command
                | NSEventModifierFlags::Control
                | NSEventModifierFlags::Option
                | NSEventModifierFlags::Shift;
            let space = event.charactersIgnoringModifiers().is_some_and(|c| c.to_string() == " ");
            if space && !event.modifierFlags().intersects(held) {
                if !event.isARepeat() {
                    let shared = self.ivars();
                    shared.space.set(shared.space.get() + 1);
                    shared.wake();
                }
                return;
            }
            // SAFETY: NSView's own keyDown: with the event it was given; it passes the key on
            // up the chain.
            unsafe { msg_send![super(self), keyDown: event] }
        }
    }
);

impl ContentView {
    fn new(mtm: MainThreadMarker, shared: Rc<Shared>, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(shared);
        // SAFETY: NSView's designated initialiser.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and `Delegate` has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MoodyEditorWindowDelegate"]
    #[ivars = Rc<Shared>]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSWindowDelegate for Delegate {
        /// The user closed it. The window is kept (not released on close) with the
        /// plug-in's view in it until the handle destroys the editor in its next `tick`.
        /// Moody's own `close` comes without a delegate, so it is never this.
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _: &NSNotification) {
            let shared = self.ivars();
            shared.close_asked.set(true);
            shared.wake();
        }

        /// A size the user drags to, made one the plug-in can take.
        #[unsafe(method(windowWillResize:toSize:))]
        fn window_will_resize(&self, window: &NSWindow, frame: NSSize) -> NSSize {
            let shared = self.ivars();
            let Some(view) = shared.view().filter(|_| shared.resizable.get()) else { return frame };
            let content = window.contentRectForFrameRect(NSRect::new(NSPoint::ZERO, frame)).size;
            let adjusted = view.adjust(round(content));
            window.frameRectForContentRect(NSRect::new(NSPoint::ZERO, size(adjusted))).size
        }

        #[unsafe(method(windowDidResize:))]
        fn window_did_resize(&self, notification: &NSNotification) {
            let shared = self.ivars();
            let Some(view) = shared.view().filter(|_| shared.resizable.get() && !shared.ours.get()) else { return };
            let Some(window) = notification.object().and_then(|o| o.downcast::<NSWindow>().ok()) else { return };
            view.set_size(round(window.contentRectForFrameRect(window.frame()).size));
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker, shared: Rc<Shared>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(shared);
        // SAFETY: NSObject's `init` is all there is to initialise.
        unsafe { msg_send![super(this), init] }
    }
}

pub(crate) struct EditorWindow {
    panel: Retained<NSPanel>,
    /// The panel holds its delegate weakly.
    _delegate: Retained<Delegate>,
    shared: Rc<Shared>,
}

impl EditorWindow {
    /// A panel whose content is `size` points, not shown yet. Its content view is the
    /// plug-in's parent.
    pub fn new(
        title: &str,
        content: (u32, u32),
        place: Option<Place>,
        view: Rc<dyn View>,
        waker: Option<Waker>,
    ) -> Result<Self, PluginError> {
        let mtm = MainThreadMarker::new().ok_or_else(|| PluginError("editors open only on the main thread".into()))?;
        // AppKit wants its application before any window.
        let _ = NSApplication::sharedApplication(mtm);
        let shared = Rc::new(Shared {
            view: RefCell::new(Some(view)),
            resizable: Cell::new(false),
            ours: Cell::new(false),
            close_asked: Cell::new(false),
            space: Cell::new(0),
            waker,
        });
        let rect = NSRect::new(NSPoint::ZERO, size(content));
        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
        // Deferred: nothing is made in the window server until it is shown.
        let panel =
            NSPanel::initWithContentRect_styleMask_backing_defer(mtm.alloc(), rect, style, NSBackingStoreType::Buffered, true);
        // SAFETY: the panel is held by a `Retained` here, so AppKit must not release it on
        // `close` as well.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setFloatingPanel(true);
        panel.setHidesOnDeactivate(true);
        panel.setTitle(&NSString::from_str(title));
        let view = ContentView::new(mtm, shared.clone(), rect);
        panel.setContentView(Some(&view));
        panel.makeFirstResponder(Some(&view));
        let delegate = Delegate::new(mtm, shared.clone());
        panel.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        match place {
            Some((x, y)) => panel.setFrameTopLeftPoint(NSPoint::new(x, y)),
            None => panel.center(),
        }
        Ok(EditorWindow { panel, _delegate: delegate, shared })
    }

    /// The `NSView*` the plug-in's view goes into.
    pub fn parent(&self) -> *mut c_void {
        self.panel.contentView().map_or(std::ptr::null_mut(), |v| Retained::as_ptr(&v) as *mut c_void)
    }

    pub fn set_title(&self, title: &str) {
        self.panel.setTitle(&NSString::from_str(title));
    }

    /// In front of the other editors, and the key window.
    pub fn show(&self) {
        if !off_screen() {
            self.panel.makeKeyAndOrderFront(None);
        }
    }

    pub fn hide(&self) {
        self.panel.orderOut(None);
    }

    /// Whether the user can resize it, and the ratio of width to height it keeps if any.
    pub fn set_resizable(&self, resizable: bool, aspect: Option<(u32, u32)>) {
        self.shared.resizable.set(resizable);
        let mut style = self.panel.styleMask();
        style.set(NSWindowStyleMask::Resizable, resizable);
        self.panel.setStyleMask(style);
        match aspect {
            Some(ratio) => self.panel.setContentAspectRatio(size(ratio)),
            // Setting increments is what clears an aspect ratio.
            None => self.panel.setContentResizeIncrements(NSSize::new(1.0, 1.0)),
        }
    }

    pub fn resizable(&self) -> bool {
        self.shared.resizable.get()
    }

    /// Resizes the content to what the plug-in asked for, keeping the top-left corner where
    /// it is. The plug-in is not told: it asked.
    pub fn resize(&self, content: (u32, u32)) {
        let top_left = self.place();
        self.shared.ours.set(true);
        self.panel.setContentSize(size(content));
        self.panel.setFrameTopLeftPoint(NSPoint::new(top_left.0, top_left.1));
        self.shared.ours.set(false);
    }

    pub fn place(&self) -> Place {
        let frame = self.panel.frame();
        (frame.origin.x, frame.origin.y + frame.size.height)
    }

    pub fn take_close_asked(&self) -> bool {
        self.shared.close_asked.replace(false)
    }

    pub fn take_space(&self) -> u32 {
        self.shared.space.replace(0)
    }

    /// From now on the window does not call the plug-in: its editor is going.
    pub fn detach(&self) {
        self.shared.view.replace(None);
    }

    pub fn close(self) {
        self.detach();
        self.panel.setDelegate(None);
        self.panel.close();
    }

    pub fn ns_window(&self) -> Retained<NSWindow> {
        Retained::into_super(self.panel.clone())
    }
}
