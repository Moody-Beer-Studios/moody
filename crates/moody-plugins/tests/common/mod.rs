//! The test plug-in, built once per test binary and put in bundles in temporary directories.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub const LATENCY: usize = 64;
pub const TAIL_FRAMES: u32 = 2400;
pub const PARAM_GAIN: u32 = 0;
pub const PARAM_PEAK: u32 = 1;
pub const PARAM_THREAD_ERRORS: u32 = 2;
pub const PARAM_LATENCY: u32 = 3;
pub const PARAM_ACTIVATIONS: u32 = 4;
pub const PARAM_RESTART: u32 = 5;

pub mod studio;

/// The test plug-in's library, built by a cargo of its own: in its own target directory under
/// cargo's temporary one, so it never waits on the build that runs these tests.
pub fn library() -> &'static Path {
    static LIB: OnceLock<PathBuf> = OnceLock::new();
    LIB.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("test-clap");
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let status = Command::new(cargo)
            .current_dir(&root)
            .args(["build", "--quiet", "-p", "moody-test-clap", "--target-dir"])
            .arg(&target)
            .status()
            .expect("cannot run cargo");
        assert!(status.success(), "the test plug-in did not build");
        let name = format!("{}moody_test_clap{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX);
        target.join("debug").join(name)
    })
}

/// A bundle called `<name>.clap` in `dir` holding the test plug-in, laid out as on this
/// platform. Its name sets its mode: one containing `crash` or `hang` does that on load.
pub fn bundle(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(format!("{name}.clap"));
    if cfg!(target_os = "macos") {
        let macos = path.join("Contents").join("MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::copy(library(), macos.join(name)).unwrap();
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
             <key>CFBundleExecutable</key><string>{name}</string>\
             <key>CFBundlePackageType</key><string>BNDL</string></dict></plist>\n"
        );
        std::fs::write(path.join("Contents").join("Info.plist"), plist).unwrap();
    } else {
        std::fs::copy(library(), &path).unwrap();
    }
    path
}

/// The parameters of the plug-ins with editors, and what their editors are like (see
/// `moody-test-clap`'s `gui.rs`).
pub const PARAM_TICKS: u32 = 6;
pub const PARAM_GUI_THREAD_ERRORS: u32 = 7;
pub const PARAM_GUI_REQUEST: u32 = 8;
pub mod gui {
    pub const SIZE: (f64, f64) = (400.0, 300.0);
    pub const MAX: (f64, f64) = (800.0, 600.0);
    pub const ASKED: (f64, f64) = (600.0, 450.0);
    pub const COLOUR: (f64, f64, f64) = (0.2, 0.6, 0.4);
    pub const RESIZE: f64 = 1.0;
    pub const HIDE: f64 = 2.0;
    pub const SHOW: f64 = 3.0;
    pub const CLOSED: f64 = 4.0;
}

/// A test bundle that also holds the plug-ins with editors, in a directory of its own.
pub fn editors() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = bundle(dir.path(), "moody-editor");
    (dir, path)
}

/// The calls the editors in `bundle` received, one a line, each saying when it came off the
/// main thread. Every bundle is a copy of the library of its own, with a list of its own.
pub fn gui_calls(bundle: &Path) -> Vec<String> {
    let name = bundle.file_stem().unwrap();
    let binary = if cfg!(target_os = "macos") { bundle.join("Contents").join("MacOS").join(name) } else { bundle.to_owned() };
    // SAFETY: the library is the test plug-in, loaded already, and the function has this
    // signature there.
    unsafe {
        let library = libloading::Library::new(&binary).unwrap();
        let calls: libloading::Symbol<unsafe extern "C" fn(*mut u8, usize) -> usize> =
            library.get(b"moody_test_clap_gui_calls").unwrap();
        let mut buf = vec![0u8; calls(std::ptr::null_mut(), 0)];
        calls(buf.as_mut_ptr(), buf.len());
        String::from_utf8(buf).unwrap().lines().map(str::to_owned).collect()
    }
}

/// One test bundle in a directory of its own.
pub fn plugins() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = bundle(dir.path(), "moody-test");
    (dir, path)
}
