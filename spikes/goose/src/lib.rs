//! Moody's saturator written in Goose (`goose/saturator.goose`), run from Rust through the C
//! functions Goose exports, behind the same `Fx` trait as the built-ins.
//!
//! The state is a packed Goose struct that Rust owns as bytes: Goose says how many, and
//! every call gets a pointer to them. The Goose runtime is started once per process.

pub mod mirror;

use moody_dsp::fx::Fx;
use std::sync::Once;

/// Goose's C shape of an `f32[:]`.
#[repr(C)]
struct Slice {
    data: *mut f32,
    len: i64,
}

unsafe extern "C" {
    fn goose_init(argc: i32, argv: *mut *mut std::ffi::c_char);
    fn goose_sat_size() -> i64;
    fn goose_sat_sizeof() -> i64;
    fn goose_sat_new(s: *mut u8);
    fn goose_sat_prepare(s: *mut u8, rate: f64);
    fn goose_sat_reset(s: *mut u8);
    fn goose_sat_set_param(s: *mut u8, id: u32, value: f64);
    fn goose_sat_process(s: *mut u8, l: Slice, r: Slice) -> f32;
}

static INIT: Once = Once::new();

/// Starts the Goose runtime, once. Its exports are meant to be called from this thread.
pub fn init() {
    INIT.call_once(|| unsafe { goose_init(0, std::ptr::null_mut()) });
}

/// The size Goose states for its state and the one C gives it.
pub fn sizes() -> (i64, i64) {
    init();
    unsafe { (goose_sat_size(), goose_sat_sizeof()) }
}

pub struct GooseSaturator {
    state: Box<[u8]>,
    /// The input's peak over the last block.
    pub peak: f32,
}

impl Default for GooseSaturator {
    fn default() -> Self {
        let (size, c_size) = sizes();
        assert_eq!(size, c_size, "Goose's state is not the size it says");
        let mut state = vec![0u8; size as usize].into_boxed_slice();
        unsafe { goose_sat_new(state.as_mut_ptr()) };
        Self { state, peak: 0.0 }
    }
}

// The state is plain bytes that only this instance's calls touch.
unsafe impl Send for GooseSaturator {}

impl Fx for GooseSaturator {
    fn prepare(&mut self, rate: f64, _max_block: usize) {
        unsafe { goose_sat_prepare(self.state.as_mut_ptr(), rate) }
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let (l, r) = (&mut l[..n], &mut r[..n]);
        let (l, r) = (Slice { data: l.as_mut_ptr(), len: n as i64 }, Slice { data: r.as_mut_ptr(), len: n as i64 });
        self.peak = unsafe { goose_sat_process(self.state.as_mut_ptr(), l, r) };
    }

    fn reset(&mut self) {
        unsafe { goose_sat_reset(self.state.as_mut_ptr()) }
    }

    fn set_param(&mut self, id: u32, value: f64) {
        unsafe { goose_sat_set_param(self.state.as_mut_ptr(), id, value) }
    }
}
