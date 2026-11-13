//! The processor trait a hosted plug-in implements. It is identical to `moody_dsp::fx::Fx` and
//! will be replaced by it when the crates are joined.

pub trait Fx: Send {
    /// Off the audio thread, before first use and when the rate changes.
    fn prepare(&mut self, rate: f64, max_block: usize);
    /// Stereo, in place. Never allocates, locks or blocks.
    fn process(&mut self, l: &mut [f32], r: &mut [f32]);
    /// Frames of delay the processor adds.
    fn latency(&self) -> usize {
        0
    }
    /// Seconds it keeps sounding after its input ends.
    fn tail(&self) -> f64 {
        0.0
    }
    fn reset(&mut self);
    /// Safe on the audio thread.
    fn set_param(&mut self, id: u32, value: f64);
}
