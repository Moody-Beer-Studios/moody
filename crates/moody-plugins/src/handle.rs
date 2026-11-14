//! A hosted plug-in, whatever its format: [`PluginHandle`] is its main-thread half and
//! [`PluginFx`] its audio half. Each format is a backend behind the [`Backend`] and
//! [`AudioHalf`] traits (CLAP in `plugin.rs`, VST3 in `vst3/`), so what holds plug-ins
//! (`Plugins`, the engine, the window) never asks which format one is. AU would be a third.

use std::marker::PhantomData;
use std::path::Path;
use std::time::Instant;

use moody_model::PluginFormat;

use crate::editor::Place;
use crate::host::Waker;
use crate::plugin::Tick;
use crate::{ParamInfo, PluginError, PluginInfo};
use moody_dsp::fx::Fx;

/// The main-thread calls of a hosted plug-in, as each format makes them.
pub(crate) trait Backend {
    fn info(&self) -> &PluginInfo;
    fn take_fx(&mut self) -> Option<PluginFx>;
    fn params(&self) -> Vec<ParamInfo>;
    fn param_value(&self, id: u32) -> Option<f64>;
    fn param_text(&self, id: u32, value: f64) -> Option<String>;
    fn param_from_text(&self, id: u32, text: &str) -> Option<f64>;
    fn set_param(&mut self, id: u32, value: f64);
    fn save_state(&self) -> Result<Vec<u8>, PluginError>;
    fn load_state(&mut self, bytes: &[u8]) -> Result<(), PluginError>;
    fn latency(&self) -> usize;
    /// The channels of its main output as it is laid out now.
    fn channels(&self) -> Option<u32>;
    fn set_offline(&mut self) -> bool;
    fn tick(&mut self) -> Tick;
    fn next_timer(&self) -> Option<Instant>;
    fn set_waker(&self, waker: Option<Waker>);
    fn audio_alive(&self) -> bool;
    fn host_misbehaviour(&self) -> u32;
    fn has_editor(&self) -> bool;
    fn editor_is_open(&self) -> bool;
    fn open_editor(&mut self, title: &str, place: Option<Place>) -> Result<(), PluginError>;
    fn close_editor(&mut self);
    fn editor_place(&self) -> Option<Place>;
    fn editor_title(&self) -> Option<&str>;
    #[cfg(target_os = "macos")]
    fn editor_window(&self) -> Option<objc2::rc::Retained<objc2_app_kit::NSWindow>>;
}

/// The audio half of a hosted plug-in, as each format makes it.
pub(crate) trait AudioHalf: Fx {
    fn is_active(&self) -> bool;
}

/// The main-thread half of a hosted plug-in. Not `Send`: plug-ins bind these calls to the
/// thread that made them.
pub struct PluginHandle {
    backend: Box<dyn Backend>,
    _main_thread: PhantomData<*const ()>,
}

impl PluginHandle {
    /// Loads the bundle (once per process) and makes the plug-in with this id: a CLAP id, or
    /// for a `.vst3` bundle the class id in hex. The calling thread becomes its main thread.
    pub fn load(bundle: &Path, id: &str) -> Result<PluginHandle, PluginError> {
        Self::load_as(format_of(bundle), bundle, id)
    }

    fn load_as(format: PluginFormat, bundle: &Path, id: &str) -> Result<PluginHandle, PluginError> {
        crate::load::load_now(format, bundle, id)
    }

    pub(crate) fn from_backend(backend: Box<dyn Backend>) -> PluginHandle {
        PluginHandle { backend, _main_thread: PhantomData }
    }

    /// Makes the plug-in a scan found, wholly on this thread, which waits for it: see
    /// `PluginLoad` for a load that does not.
    pub fn open(info: &PluginInfo) -> Result<PluginHandle, PluginError> {
        Self::load_as(info.format, &info.bundle, &info.id)
    }

    /// What the scan knew, with what loading it told: its ports, and whether it is an effect.
    pub fn info(&self) -> &PluginInfo {
        self.backend.info()
    }

    /// The audio half, once. Call its `prepare` before its first `process`.
    pub fn take_fx(&mut self) -> Option<PluginFx> {
        self.backend.take_fx()
    }

    pub fn params(&self) -> Vec<ParamInfo> {
        self.backend.params()
    }

    /// The value the plug-in holds now, in its `ParamInfo`'s range.
    pub fn param_value(&self, id: u32) -> Option<f64> {
        self.backend.param_value(id)
    }

    /// The plug-in's text for a value, such as "-6.0 dB".
    pub fn param_text(&self, id: u32, value: f64) -> Option<String> {
        self.backend.param_text(id, value)
    }

    /// The value the plug-in reads from typed text.
    pub fn param_from_text(&self, id: u32, text: &str) -> Option<f64> {
        self.backend.param_from_text(id, text)
    }

    /// Sets a parameter: it is heard from the next block (or taken in while idle).
    pub fn set_param(&mut self, id: u32, value: f64) {
        self.backend.set_param(id, value)
    }

    /// The plug-in's state as bytes, to keep in the project.
    pub fn save_state(&self) -> Result<Vec<u8>, PluginError> {
        self.backend.save_state()
    }

    /// Restores state saved by `save_state`.
    pub fn load_state(&mut self, bytes: &[u8]) -> Result<(), PluginError> {
        self.backend.load_state(bytes)
    }

    /// Frames of delay, as read at the last activation.
    pub fn latency(&self) -> usize {
        self.backend.latency()
    }

    /// The channels of its main output as it is laid out now: 1 on a mono track when it
    /// offers mono (E-8).
    pub fn channels(&self) -> Option<u32> {
        self.backend.channels()
    }

    /// Tells the plug-in it renders offline, not in real time (CLAP's `clap.render`, VST3's
    /// `kOffline`): it may take its time and use its best quality. For a render's own
    /// instance, before its audio half is prepared. Whether the plug-in took it (a VST3 one
    /// is not asked, only told).
    pub fn set_offline(&mut self) -> bool {
        self.backend.set_offline()
    }

    /// Handles what the plug-in asked for since the last call. Call it every frame.
    pub fn tick(&mut self) -> Tick {
        self.backend.tick()
    }

    /// When the plug-in's soonest timer is due, if it has any.
    pub fn next_timer(&self) -> Option<Instant> {
        self.backend.next_timer()
    }

    /// What wakes the window when the plug-in or its editor asks for something.
    pub fn set_waker(&self, waker: Option<Waker>) {
        self.backend.set_waker(waker)
    }

    /// Whether its audio half is out there: taken and not dropped yet. Once it is gone the
    /// handle is all that is left of the plug-in and can be dropped without a care.
    pub fn audio_alive(&self) -> bool {
        self.backend.audio_alive()
    }

    /// Messages the plug-in logged saying Moody misbehaved.
    pub fn host_misbehaviour(&self) -> u32 {
        self.backend.host_misbehaviour()
    }

    /// Whether the plug-in has an editor Moody can show on this platform, as far as is known
    /// without making one: a VST3 plug-in tells only when asked for its view.
    pub fn has_editor(&self) -> bool {
        self.backend.has_editor()
    }

    /// Whether its editor is open and shown.
    pub fn editor_is_open(&self) -> bool {
        self.backend.editor_is_open()
    }

    /// Opens the editor in a window titled `title`, with its top-left corner at `place` (else
    /// in the middle of the screen); one already open is brought to the front. Only on the
    /// main thread, which must be the one AppKit runs on.
    pub fn open_editor(&mut self, title: &str, place: Option<Place>) -> Result<(), PluginError> {
        self.backend.open_editor(title, place)
    }

    /// Closes the editor, if open, before its window goes.
    pub fn close_editor(&mut self) {
        self.backend.close_editor()
    }

    /// Where its editor window is now; none while it has no window of Moody's.
    pub fn editor_place(&self) -> Option<Place> {
        self.backend.editor_place()
    }

    /// The title its editor window was opened with.
    pub fn editor_title(&self) -> Option<&str> {
        self.backend.editor_title()
    }

    /// The window around its editor, for tests to look into.
    #[cfg(target_os = "macos")]
    pub fn editor_window(&self) -> Option<objc2::rc::Retained<objc2_app_kit::NSWindow>> {
        self.backend.editor_window()
    }
}

impl Drop for PluginHandle {
    /// The editor goes first: its window must never outlive the plug-in.
    fn drop(&mut self) {
        self.backend.close_editor();
    }
}

impl std::fmt::Debug for PluginHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let info = self.backend.info();
        f.debug_struct("PluginHandle").field("format", &info.format).field("id", &info.id).field("bundle", &info.bundle).finish()
    }
}

/// The audio-thread half of a hosted plug-in.
///
/// `prepare` activates the plug-in, which both formats ask for on the main thread: call it
/// from the thread that made the handle. Drop it off the audio thread too, as dropping the
/// last half destroys the plug-in.
pub struct PluginFx(Box<dyn AudioHalf>);

impl PluginFx {
    pub(crate) fn new(half: impl AudioHalf + 'static) -> PluginFx {
        PluginFx(Box::new(half))
    }

    /// Whether the last `prepare` activated the plug-in. When it did not, `process` passes the
    /// audio through untouched.
    pub fn is_active(&self) -> bool {
        self.0.is_active()
    }

    /// As the engine takes an fx, without a second box around it.
    pub fn boxed(self) -> Box<dyn Fx> {
        self.0
    }
}

impl Fx for PluginFx {
    fn prepare(&mut self, rate: f64, max_block: usize) {
        self.0.prepare(rate, max_block)
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.0.process(l, r)
    }

    fn latency(&self) -> usize {
        self.0.latency()
    }

    fn tail(&self) -> f64 {
        self.0.tail()
    }

    fn reset(&mut self) {
        self.0.reset()
    }

    fn set_param(&mut self, id: u32, value: f64) {
        self.0.set_param(id, value)
    }

    fn idle(&mut self) {
        self.0.idle()
    }

    fn set_channels(&mut self, channels: usize) -> bool {
        self.0.set_channels(channels)
    }

    fn process_mono(&mut self, x: &mut [f32], spare: &mut [f32]) {
        self.0.process_mono(x, spare)
    }

    fn takes_notes(&self) -> bool {
        self.0.takes_notes()
    }

    fn notes(&mut self, events: &[moody_dsp::midi::MidiEvent], from: u32) {
        self.0.notes(events, from)
    }

    fn transport(&mut self, transport: &moody_dsp::midi::Transport) {
        self.0.transport(transport)
    }
}

impl std::fmt::Debug for PluginFx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginFx").field("active", &self.is_active()).finish()
    }
}

/// Fills a plug-in's main input port from a stereo pair, or from one channel when `r` is
/// none: a mono port gets the pair halved and summed, a stereo one the channel on both
/// sides; channels past two get silence.
pub(crate) fn to_port(port: &mut [Vec<f32>], l: &[f32], r: Option<&[f32]>) {
    let frames = l.len();
    match (port, r) {
        ([mono], Some(r)) => {
            for ((m, a), b) in mono.iter_mut().zip(l).zip(r) {
                *m = 0.5 * (a + b);
            }
        }
        ([mono], None) => mono[..frames].copy_from_slice(l),
        ([a, b, rest @ ..], r) => {
            a[..frames].copy_from_slice(l);
            b[..frames].copy_from_slice(r.unwrap_or(l));
            rest.iter_mut().for_each(|c| c[..frames].fill(0.0));
        }
        ([], _) => {}
    }
}

/// Takes what a plug-in's main output port gave into a stereo pair, or into one channel
/// when `r` is none: a mono port on both sides, a stereo one halved and summed. No port
/// (or a failed call) gives silence.
pub(crate) fn from_port(port: &[Vec<f32>], l: &mut [f32], r: Option<&mut [f32]>) {
    let frames = l.len();
    match (port, r) {
        ([mono], r) => {
            l.copy_from_slice(&mono[..frames]);
            if let Some(r) = r {
                r.copy_from_slice(&mono[..frames]);
            }
        }
        ([a, b, ..], Some(r)) => {
            l.copy_from_slice(&a[..frames]);
            r.copy_from_slice(&b[..frames]);
        }
        ([a, b, ..], None) => {
            for ((x, a), b) in l.iter_mut().zip(a).zip(b) {
                *x = 0.5 * (a + b);
            }
        }
        ([], r) => {
            l.fill(0.0);
            if let Some(r) = r {
                r.fill(0.0);
            }
        }
    }
}

/// Which format a bundle is, by its extension: `.vst3`, else CLAP.
pub fn format_of(bundle: &Path) -> PluginFormat {
    match bundle.extension() {
        Some(e) if e.eq_ignore_ascii_case("vst3") => PluginFormat::Vst3,
        _ => PluginFormat::Clap,
    }
}

/// Lists every plug-in in a bundle: what the scan helper runs. Opening a bundle can crash or
/// hang, so the app calls this only through `moody-scan`. CLAP plug-ins are made to learn
/// their ports; VST3 ones are listed from their factory alone, without making any.
pub fn describe_bundle(path: &Path) -> Result<Vec<PluginInfo>, PluginError> {
    match format_of(path) {
        PluginFormat::Clap => crate::plugin::describe_clap_bundle(path),
        PluginFormat::Vst3 => crate::vst3::describe_vst3_bundle(path),
    }
}
