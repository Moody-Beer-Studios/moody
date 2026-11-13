//! `Fx::process` of a hosted plug-in allocates nothing. In a binary of its own because the
//! checking allocator aborts the process on a violation.
//!
//! Only the host's side is checked: the plug-in library has its own allocator.

mod common;

use assert_no_alloc::assert_no_alloc;
use common::*;
use moody_plugins::{Fx, PluginHandle};

#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn processing_a_hosted_plugin_allocates_nothing() {
    let (_dir, path) = plugins();
    let mut handle = PluginHandle::load(&path, "moody.test.gain").unwrap();
    let mut fx = handle.take_fx().unwrap();
    fx.prepare(48000.0, 256);
    let mut l = vec![0.5; 1000];
    let mut r = vec![0.5; 1000];
    // The first block starts processing; values from both threads and changes coming back.
    handle.set_param(PARAM_GAIN, 2.0);
    assert_no_alloc(|| {
        for i in 0..20 {
            fx.set_param(PARAM_GAIN, 1.0 + i as f64 * 0.1);
            fx.process(&mut l, &mut r);
            fx.reset();
            let _ = (fx.latency(), fx.tail());
        }
    });
    assert!(!handle.tick().param_changes.is_empty());
}

#[test]
fn processing_a_hosted_vst3_plugin_allocates_nothing() {
    let (_dir, path) = vst3_plugins();
    let mut handle = PluginHandle::load(&path, common::vst3::GAIN).unwrap();
    let mut fx = handle.take_fx().unwrap();
    fx.prepare(48000.0, 256);
    let mut l = vec![0.5; 1000];
    let mut r = vec![0.5; 1000];
    // Values from both threads, an edit in the controller, idling, and changes coming back.
    handle.set_param(PARAM_GAIN, 0.5);
    handle.set_param(common::vst3::PARAM_POKE, 0.4);
    assert_no_alloc(|| {
        for i in 0..20 {
            fx.set_param(PARAM_GAIN, 0.25 + i as f64 * 0.01);
            fx.process(&mut l, &mut r);
            fx.reset();
            fx.idle();
            let _ = (fx.latency(), fx.tail());
        }
    });
    assert!(!handle.tick().param_changes.is_empty());
}
