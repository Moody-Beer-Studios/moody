//! A built-in's real window and sound on a web page. The same module is instantiated twice: in
//! the page's AudioWorklet it runs the built-in (`audio_*`, `process`), and on the page it draws
//! the built-in's panel with moody-draw (`ui_*`) into meshes that `site/live/moody.js` paints
//! with WebGL. The two halves share no memory: the page sends values to the worklet as
//! messages, and the worklet sends back what the built-in measured (`readout_take`,
//! `readout_give`).
//!
//! Everything goes through plain numbers and buffers this module owns, so the page needs no
//! generated glue: a function hands out a buffer's address and length, JavaScript reads or
//! fills it at once, and the next call may move it.

mod audio;
mod ui;

/// The built-ins a page can show: the effects (an instrument wants notes the page does not
/// send yet). Their order is the index the page names one by.
pub fn effects() -> impl Iterator<Item = &'static moody_dsp::fx::Builtin> {
    moody_dsp::fx::BUILTINS.iter().filter(|b| !matches!(b.sort(), "Instrument") && b.name != "board")
}

pub fn effect(n: u32) -> Option<&'static moody_dsp::fx::Builtin> {
    effects().nth(n as usize)
}

thread_local! {
    /// Text handed to the page: a name, a title.
    static TEXT: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Leaves `text` for the page; its length. `text_ptr` is where it is.
fn put(text: &str) -> u32 {
    TEXT.with_borrow_mut(|t| {
        t.clear();
        t.extend_from_slice(text.as_bytes());
        t.len() as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn text_ptr() -> *const u8 {
    TEXT.with_borrow(|t| t.as_ptr())
}

/// How many effects there are, and each one's name and title.
#[unsafe(no_mangle)]
pub extern "C" fn effect_count() -> u32 {
    effects().count() as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn effect_name(n: u32) -> u32 {
    put(effect(n).map_or("", |b| b.name))
}

#[unsafe(no_mangle)]
pub extern "C" fn effect_title(n: u32) -> u32 {
    put(effect(n).map_or("", |b| b.title))
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_effect_can_be_shown_and_heard() {
        let names: Vec<&str> = super::effects().map(|b| b.name).collect();
        assert!(names.contains(&"plate") && names.contains(&"eq") && !names.contains(&"drums"), "{names:?}");
    }
}
