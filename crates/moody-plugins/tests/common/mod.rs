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

/// One test bundle in a directory of its own.
pub fn plugins() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = bundle(dir.path(), "moody-test");
    (dir, path)
}
