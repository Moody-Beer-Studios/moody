//! moody-plugins' integration tests, in one binary: each file a module. The editor tests
//! need the main thread and are a binary of their own (`tests/editor.rs`).

// Any allocation inside `assert_no_alloc` aborts the test run: see `no_alloc` and
// `engine_no_alloc`. The check is per thread, so other tests allocate freely.
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

mod common;

mod automation;
mod engine_no_alloc;
mod formats;
mod host;
mod inplace;
mod instruments;
mod loading;
mod no_alloc;
mod project;
mod render;
mod scan;
mod strict;
mod vst3;
