//! `moody compare`: what changed between two versions of a song, in words. Both are only read.

use moody_core::Store;
use moody_core::whatchanged::what_changed;
use std::path::Path;

pub const USAGE: &str = "\
usage: moody compare OLDER NEWER

Says what NEWER has changed since OLDER, two versions of one song, each a project folder or
its .moody document: sections longer, new or taken out, takes and notes that are others, the
tempo, and the mix. Sections and tracks are matched, so what only moved along with a longer
verse is not a change. Neither project is changed.
";

pub fn main(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{USAGE}");
        return 0;
    }
    let [then, now] = args else {
        eprint!("{USAGE}");
        return 2;
    };
    match run(Path::new(then), Path::new(now)) {
        Ok(text) => {
            print!("{text}");
            0
        }
        Err(e) => {
            eprintln!("moody compare: {e}");
            1
        }
    }
}

fn run(then: &Path, now: &Path) -> Result<String, String> {
    let read = |path| Store::read(path).map_err(|e| e.to_string());
    let ((old, then), (new, now)) = (read(then)?, read(now)?);
    let changed = what_changed(&then, &now);
    let mut out = String::new();
    if !changed.same_song {
        out += "These share no track or section: they may not be versions of one song. Matched by name:\n\n";
    }
    if changed.changes.is_empty() {
        out += &format!("{} and {} are the same.\n", old.name(), new.name());
    }
    Ok(out + &changed.text())
}
