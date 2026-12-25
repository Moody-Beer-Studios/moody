//! The whole of Moody on a page on the web: the app as it is, built for `wasm32-wasip1-threads`,
//! where Rust's own files, clocks and threads work. The page (`page/`) gives what a system
//! would:
//!
//! - **Threads**: workers of the page that share this module's memory (`page/worker.js`). The
//!   window runs in one too, as a page's own thread may never wait.
//! - **Files** (`files.rs`): a disk in memory, in this module, so that every thread sees it.
//! - **The window** (`window.rs`): the page hands in the pointer and the keys, `App::frame`
//!   draws, and the page paints the meshes with WebGL.
//! - **Sound** (`moody_engine::page`): the engine fills a ring the browser's audio plays.
//!
//! As in moody-web, everything goes through plain numbers and buffers, with no generated glue.

#[cfg(any(target_family = "wasm", test))]
mod files;
#[cfg(target_family = "wasm")]
mod window;
