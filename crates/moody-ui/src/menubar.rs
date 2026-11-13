//! The macOS menu bar, hung on the menu model (`menu.rs`). It only shows and reports: a
//! chosen item is handed to `App::run_menu` on the next frame, and the keys shown beside
//! the items stay the keymap's to handle, so a field being typed in still gets `⌘A`.

use crate::menu::{Menu, MenuItem};
use eframe::egui;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSMenu, NSMenuDelegate, NSMenuItem};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
use std::cell::RefCell;
use std::ffi::c_void;

thread_local! {
    /// The tags of the items chosen since the last frame.
    static CHOSEN: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// Wakes the window, which sleeps while nothing happens in it.
    static WAKE: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and `Target` has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MoodyMenuTarget"]
    struct Target;

    impl Target {
        #[unsafe(method(chosen:))]
        fn chosen(&self, item: &NSMenuItem) {
            CHOSEN.with_borrow_mut(|chosen| chosen.push(item.tag() as usize));
            WAKE.with_borrow(|ctx| ctx.iter().for_each(egui::Context::request_repaint));
        }

        /// No key belongs to a menu: an item only shows the key that the keymap binds.
        /// Left alone, the menu would take `⌘A` before the window saw it, and a field
        /// being typed in would never get it. So every key is claimed here and handed on.
        #[unsafe(method(menuHasKeyEquivalent:forEvent:target:action:))]
        fn has_key(&self, _menu: &NSMenu, _event: &NSEvent, target: *mut *const AnyObject, action: *mut *const c_void) -> bool {
            // SAFETY: AppKit passes two places to write the receiver and its method to.
            unsafe {
                *target = (self as *const Self).cast();
                *action = std::mem::transmute::<Sel, *const c_void>(sel!(passKey:));
            }
            true
        }

        /// Gives the key that a menu was asked about to the window, as if there were no menu.
        #[unsafe(method(passKey:))]
        fn pass_key(&self, _sender: Option<&AnyObject>) {
            let app = NSApplication::sharedApplication(self.mtm());
            let (Some(event), Some(window)) = (app.currentEvent(), app.keyWindow()) else { return };
            if let Some(responder) = window.firstResponder().filter(|_| event.r#type() == NSEventType::KeyDown) {
                responder.keyDown(&event);
            }
        }
    }

    unsafe impl NSObjectProtocol for Target {}

    unsafe impl NSMenuDelegate for Target {}
);

pub(crate) struct Bar {
    mtm: MainThreadMarker,
    target: Retained<Target>,
    /// What the bar shows now.
    shown: Vec<Menu>,
    /// Our menus in the bar, after the application's own.
    tops: Vec<Retained<NSMenuItem>>,
    /// Every item that runs something and its id; its place here is its tag.
    lines: Vec<(Retained<NSMenuItem>, &'static str)>,
}

impl Bar {
    /// None when this is not the main thread, where alone menus can be made.
    pub fn new(ctx: &egui::Context) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        WAKE.set(Some(ctx.clone()));
        let target = Target::alloc(mtm).set_ivars(());
        // SAFETY: NSObject's `init` is all there is to initialise.
        let target: Retained<Target> = unsafe { msg_send![super(target), init] };
        Some(Self { mtm, target, shown: Vec::new(), tops: Vec::new(), lines: Vec::new() })
    }

    /// The ids of the items chosen since the last call.
    pub fn chosen(&mut self) -> Vec<&'static str> {
        let tags = CHOSEN.take();
        tags.into_iter().filter_map(|tag| self.lines.get(tag).map(|(_, id)| *id)).collect()
    }

    /// Makes the bar show `menus`. Only what applies changes often, so that is set on the
    /// items in place; anything else builds the menus anew.
    pub fn sync(&mut self, menus: Vec<Menu>) {
        if menus == self.shown {
            return;
        }
        if same_lines(&menus, &self.shown) {
            let enabled = menus.iter().flat_map(|menu| &menu.items).filter_map(|item| match item {
                MenuItem::Action { enabled, .. } => Some(*enabled),
                MenuItem::Separator => None,
            });
            for ((item, _), enabled) in self.lines.iter().zip(enabled) {
                item.setEnabled(enabled);
            }
        } else {
            self.build(&menus);
        }
        self.shown = menus;
    }

    fn build(&mut self, menus: &[Menu]) {
        let Some(bar) = NSApplication::sharedApplication(self.mtm).mainMenu() else { return };
        for top in self.tops.drain(..) {
            bar.removeItem(&top);
        }
        self.lines.clear();
        let none = NSString::new();
        for menu in menus {
            let title = NSString::from_str(menu.title);
            let sub = NSMenu::initWithTitle(self.mtm.alloc(), &title);
            sub.setAutoenablesItems(false);
            sub.setDelegate(Some(ProtocolObject::from_ref(&*self.target)));
            for item in &menu.items {
                let MenuItem::Action { id, title, shortcut, enabled } = item else {
                    sub.addItem(&NSMenuItem::separatorItem(self.mtm));
                    continue;
                };
                let (key, held) =
                    shortcut.as_deref().and_then(key_equivalent).unwrap_or((String::new(), NSEventModifierFlags::empty()));
                // SAFETY: `chosen:` is a method of the target, which the item is given below.
                let line = unsafe {
                    let title = NSString::from_str(title);
                    let line = NSMenuItem::initWithTitle_action_keyEquivalent(
                        self.mtm.alloc(),
                        &title,
                        Some(sel!(chosen:)),
                        &NSString::from_str(&key),
                    );
                    line.setTarget(Some(&self.target));
                    line
                };
                line.setKeyEquivalentModifierMask(held);
                line.setTag(self.lines.len() as isize);
                line.setEnabled(*enabled);
                sub.addItem(&line);
                self.lines.push((line, id));
            }
            // SAFETY: an item without an action, which only opens its menu.
            let top = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(self.mtm.alloc(), &title, None, &none) };
            bar.addItem(&top);
            bar.setSubmenu_forItem(Some(&sub), &top);
            self.tops.push(top);
        }
    }
}

/// Whether two sets of menus differ at most in what applies.
fn same_lines(a: &[Menu], b: &[Menu]) -> bool {
    let plain = |menus: &[Menu]| -> Vec<Menu> {
        let mut menus = menus.to_vec();
        for item in menus.iter_mut().flat_map(|menu| &mut menu.items) {
            if let MenuItem::Action { enabled, .. } = item {
                *enabled = true;
            }
        }
        menus
    };
    plain(a) == plain(b)
}

/// A key as the keymap shows it ("⇧⌘D", "Space") as the key and modifiers a menu item
/// shows. None for a key that has no character to give it.
fn key_equivalent(label: &str) -> Option<(String, NSEventModifierFlags)> {
    let mut held = NSEventModifierFlags::empty();
    let mut rest = label;
    loop {
        let flag = match rest.chars().next()? {
            '⌃' => NSEventModifierFlags::Control,
            '⌥' => NSEventModifierFlags::Option,
            '⇧' => NSEventModifierFlags::Shift,
            '⌘' => NSEventModifierFlags::Command,
            _ => break,
        };
        // A key that is itself one of these signs does not occur: the keymap names keys.
        held |= flag;
        rest = &rest[rest.chars().next()?.len_utf8()..];
    }
    let special = |code: u32| char::from_u32(code).map(String::from);
    let key = match rest {
        "Space" => " ".to_string(),
        "Enter" => "\r".to_string(),
        "Tab" => "\t".to_string(),
        "Backspace" => "\u{8}".to_string(),
        "Delete" => "\u{7f}".to_string(),
        "Escape" => "\u{1b}".to_string(),
        "⏶" => special(0xF700)?,
        "⏷" => special(0xF701)?,
        "⏴" => special(0xF702)?,
        "⏵" => special(0xF703)?,
        "Home" => special(0xF729)?,
        "End" => special(0xF72B)?,
        "PageUp" => special(0xF72C)?,
        "PageDown" => special(0xF72D)?,
        "−" => "-".to_string(),
        name if name.chars().count() == 1 => name.to_lowercase(),
        name => {
            let n: u32 = name.strip_prefix('F')?.parse().ok()?;
            special(0xF704 + n.checked_sub(1)?)?
        }
    };
    Some((key, held))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_label_becomes_the_key_and_modifiers_of_a_menu_item() {
        let both = NSEventModifierFlags::Shift | NSEventModifierFlags::Command;
        assert_eq!(key_equivalent("⇧⌘D"), Some(("d".to_string(), both)));
        assert_eq!(key_equivalent("S"), Some(("s".to_string(), NSEventModifierFlags::empty())));
        assert_eq!(key_equivalent("Space"), Some((" ".to_string(), NSEventModifierFlags::empty())));
        assert_eq!(key_equivalent("⌥⏴"), Some(("\u{F702}".to_string(), NSEventModifierFlags::Option)));
        assert_eq!(key_equivalent("F2"), Some(("\u{F705}".to_string(), NSEventModifierFlags::empty())));
        assert_eq!(key_equivalent("Insert"), None);
    }

    #[test]
    fn menus_that_differ_only_in_what_applies_keep_their_items() {
        let line = |enabled| MenuItem::Action { id: "x", title: "X".into(), shortcut: None, enabled };
        let menu = |enabled| vec![Menu { title: "M", items: vec![line(enabled), MenuItem::Separator] }];
        assert!(same_lines(&menu(true), &menu(false)));
        assert!(!same_lines(&menu(true), &[]));
    }
}
