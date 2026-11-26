//! `moody mcp`: the assistant's tools for an assistant outside (O-5), on standard input and
//! output; the protocol and the tools are `moody_assistant::mcp`. This opens the project
//! without a window or an audio device, analyses its audio as the window does (from the same
//! cache, so what the window worked out is not worked out again), and reads the document and
//! the comments again whenever they changed on disk: what was saved, and what was commented
//! in the window a moment ago. It writes nothing but comment lines.

use moody_analysis::{AnalysisCache, PitchCache, default_cache_dir};
use moody_assistant::mcp::{self, Song};
use moody_core::{Session, Store};
use moody_model::SourceId;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

pub const USAGE: &str = "\
usage: moody mcp PROJECT [--cache-dir DIR]

Serves PROJECT (a project folder or its .moody document) to an assistant over the Model
Context Protocol on standard input and output: the song as last saved, analysed as the window
analyses it, and its comments. The assistant answers in conversations that name @Moody, with
a proposal to audition and apply in the window. Nothing here changes the song.

For Claude Code:   claude mcp add moody -- moody mcp /path/to/project
For a client's JSON configuration:
  { \"mcpServers\": { \"moody\": { \"command\": \"moody\", \"args\": [\"mcp\", \"/path/to/project\"] } } }

  --cache-dir DIR   the analysis cache (default: Moody's cache folder)
";

pub fn main(args: &[String]) -> i32 {
    let (path, cache) = match parse(args) {
        Ok(parsed) => parsed,
        Err(why) if why.is_empty() => {
            print!("{USAGE}");
            return 0;
        }
        Err(why) => {
            eprintln!("moody mcp: {why}\n\n{USAGE}");
            return 2;
        }
    };
    let mut song = match Files::open(&path, cache) {
        Ok(song) => song,
        Err(why) => {
            eprintln!("moody mcp: {why}");
            return 2;
        }
    };
    let stdin = std::io::stdin();
    match mcp::serve(&mut song, stdin.lock(), std::io::stdout()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("moody mcp: {e}");
            1
        }
    }
}

fn parse(args: &[String]) -> Result<(PathBuf, PathBuf), String> {
    let (mut path, mut cache) = (None, None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Err(String::new()),
            "--cache-dir" => cache = Some(PathBuf::from(args.next().ok_or("--cache-dir wants a folder")?)),
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            _ if path.is_some() => return Err(format!("one project only, not also {arg}")),
            _ => path = Some(PathBuf::from(arg)),
        }
    }
    Ok((path.ok_or("which project?")?, cache.unwrap_or_else(default_cache_dir)))
}

/// The project's files, as last read.
struct Files {
    path: PathBuf,
    store: Store,
    session: Session,
    /// When the document was written, and how long the comments' file was, when last read.
    document: Option<SystemTime>,
    comments: Option<u64>,
    analyses: AnalysisCache,
    pitches: PitchCache,
    /// The sources analysed so far, or found unreadable.
    analysed: HashSet<SourceId>,
}

impl Files {
    fn open(path: &Path, cache: PathBuf) -> Result<Files, String> {
        let (store, project) = Store::open(path).map_err(|e| e.to_string())?;
        let mut files = Files {
            path: path.to_path_buf(),
            document: modified(&store.document()),
            session: Session::new(project),
            store,
            comments: None,
            analyses: AnalysisCache::new(&cache),
            pitches: PitchCache::new(&cache),
            analysed: HashSet::new(),
        };
        files.read_comments()?;
        Ok(files)
    }

    fn read_comments(&mut self) -> Result<(), String> {
        self.comments = std::fs::metadata(self.store.comments_file()).map(|m| m.len()).ok();
        let comments = self.store.read_comments().map_err(|e| e.to_string())?;
        self.session.set_comments(comments);
        Ok(())
    }

    /// The analysis of every source not analysed yet: from the cache, or worked out and put
    /// there. Its pitch only where the window found it already (the Pitch view), as finding it
    /// takes long.
    fn analyse(&mut self) {
        let sources: Vec<_> = self.session.project().sources.iter().filter(|s| !self.analysed.contains(&s.id)).cloned().collect();
        for source in sources {
            self.analysed.insert(source.id);
            let Ok(audio) = moody_engine::Audio::load_wav(&self.store.resolve(&source.path)) else { continue };
            let (analysis, _) = self.analyses.get(&source.hash, audio.rate, &audio.channels);
            self.session.set_analysis(source.id, Arc::new(analysis));
            if let Some(pitch) = self.pitches.load(&source.hash) {
                self.session.set_pitch(source.id, Arc::new(pitch));
            }
        }
    }
}

impl Song for Files {
    fn session(&mut self) -> Result<&mut Session, String> {
        if modified(&self.store.document()) != self.document {
            // Saved in the window since: the song as it is now, its analyses kept.
            let (store, project) = Store::open(&self.path).map_err(|e| e.to_string())?;
            let mut session = Session::new(project);
            for source in &session.project().sources.clone() {
                if let Some(analysis) = self.session.analysis(source.id) {
                    session.set_analysis(source.id, Arc::clone(analysis));
                }
                if let Some(pitch) = self.session.pitch(source.id) {
                    session.set_pitch(source.id, Arc::clone(pitch));
                }
            }
            self.document = modified(&store.document());
            (self.store, self.session) = (store, session);
            self.analysed.retain(|id| self.session.analysis(*id).is_some());
            self.comments = None;
        }
        if std::fs::metadata(self.store.comments_file()).map(|m| m.len()).ok() != self.comments {
            self.read_comments()?;
        }
        self.analyse();
        Ok(&mut self.session)
    }

    fn write(&mut self) -> Result<(), String> {
        let lines = self.session.take_comment_lines();
        self.store.append_comments(&lines).map_err(|e| e.to_string())?;
        // Its own lines are in already: the file need not be read again for them.
        self.comments = std::fs::metadata(self.store.comments_file()).map(|m| m.len()).ok();
        Ok(())
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}
