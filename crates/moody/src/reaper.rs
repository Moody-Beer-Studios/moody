//! `moody import-reaper`: makes a Moody project from a Reaper project, with no window. The
//! Reaper file is only read. What did not come across is printed and kept beside the new
//! project as `reaper-import.txt`.

use moody_core::Store;
use moody_engine::Audio;
use moody_reaper::{Media, Rpp};
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
usage: moody import-reaper SONG.rpp [FOLDER]

Makes a Moody project in FOLDER (by default `SONG` beside SONG.rpp) from the Reaper
project: tracks and folders, items with their takes and lanes, fades, play rates and
stretch markers, the mix and its sends, the tempo map, markers and regions, and MIDI. The
audio stays where Reaper keeps it.
";

pub fn main(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{USAGE}");
        return 0;
    }
    let (rpp, folder) = match args {
        [rpp] if !rpp.starts_with('-') => (PathBuf::from(rpp), None),
        [rpp, folder] => (PathBuf::from(rpp), Some(PathBuf::from(folder))),
        _ => {
            eprint!("{USAGE}");
            return 2;
        }
    };
    match run(&rpp, folder) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("moody import-reaper: {e}");
            1
        }
    }
}

fn run(path: &Path, folder: Option<PathBuf>) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let rpp = Rpp::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = moody_core::canonical(path.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let folder = folder.unwrap_or_else(|| dir.join(&stem));
    let mut probe = |file: &Path| -> Result<Media, String> {
        let (rate, channels, frames) = Audio::probe_wav(file).map_err(|e| e.to_string())?;
        let hash = moody_analysis::content_hash(file).map_err(|e| e.to_string())?;
        Ok(Media { rate, channels, frames, hash })
    };
    let mut imported = moody_reaper::import(&rpp, &dir, &mut probe);
    let store = Store::create(&folder).map_err(|e| e.to_string())?;
    for source in &mut imported.project.sources {
        source.path = store.source_path(Path::new(&source.path));
    }
    store.save(&imported.project).map_err(|e| e.to_string())?;
    let report = if imported.report.is_empty() {
        "Everything came across.\n".to_owned()
    } else {
        imported.report.iter().map(|l| format!("{l}\n")).collect()
    };
    let kept = store.dir().join("reaper-import.txt");
    std::fs::write(&kept, format!("From {}\n\n{report}", path.display())).map_err(|e| format!("{}: {e}", kept.display()))?;
    println!("{}\n{report}", store.document().display());
    Ok(())
}
