//! `moody setlist`: the songs of a show (#425) without a window. Each stays a project of its
//! own; preparing renders what it sends to every output, and the show is laid out from that as one
//! project that any Moody plays.

use moody_core::setlist::{SetFile, Standing};
use moody_model::setlist::{LEAD, MAX_PAUSE, SetSong, Setlist, Then};
use moody_plugins::{Headless, prepare_song};
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
usage: moody setlist SHOW [options]

Lists the songs of SHOW, a .moodyset file: what each plays, how long it is, what happens
after it, and whether it is prepared. The projects are only read.

  --add PROJECT          adds a song at the end; a SHOW that is not there yet is made
  --arrangement NAME     the arrangement the added song plays, instead of the timeline
  --note TEXT            what the stage shows before the added song (\"Drop D\")
  --then WHAT            after the added song: wait (the default), on, or a number of seconds
  --move FROM TO         moves a song to another place, both counted from 1
  --remove N             takes a song out; its project stays
  --count-in BARS        bars counted in before each song: 0 to 2
  --prepare              renders the songs that are new or were changed, each output a file and
                         the MIDI of every port, into a folder beside SHOW
  --anyway               prepares a song that misses a plug-in or a recording without it
  --project FOLDER       writes the show as a project: every song with sections, and an arrangement
                         for every song that waits, which stops by itself
  --plugin-dir DIR       look for plug-ins here instead of the usual folders; again for more
  --cache-dir DIR        the plug-in scan's cache (default: Moody's cache folder)

Another order or count-in needs nothing prepared again.
";

#[derive(Default)]
struct Args {
    show: Option<PathBuf>,
    add: Option<PathBuf>,
    arrangement: Option<String>,
    note: Option<String>,
    then: Option<Then>,
    moves: Option<(usize, usize)>,
    remove: Option<usize>,
    count_in: Option<u32>,
    prepare: bool,
    anyway: bool,
    project: Option<PathBuf>,
    plugin_dirs: Vec<PathBuf>,
    cache_dir: Option<PathBuf>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut out = Args::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or(format!("{arg} needs a value"));
        let place = |v: String| v.parse::<usize>().ok().filter(|n| *n > 0).ok_or(format!("songs are counted from 1, not {v}"));
        match arg.as_str() {
            "--add" => out.add = Some(value()?.into()),
            "--arrangement" => out.arrangement = Some(value()?),
            "--note" => out.note = Some(value()?),
            "--then" => {
                let v = value()?;
                out.then = Some(match v.as_str() {
                    "wait" => Then::Wait,
                    "on" => Then::On,
                    _ => {
                        let secs = v.parse().ok().filter(|s| (0.0..=MAX_PAUSE).contains(s));
                        Then::After(secs.ok_or(format!("--then is wait, on or 0 to {MAX_PAUSE} seconds, not {v}"))?)
                    }
                });
            }
            "--move" => out.moves = Some((place(value()?)?, place(value()?)?)),
            "--remove" => out.remove = Some(place(value()?)?),
            "--count-in" => {
                let v = value()?;
                out.count_in =
                    Some(v.parse().ok().filter(|b| *b <= LEAD).ok_or(format!("--count-in is 0 to {LEAD} bars, not {v}"))?);
            }
            "--prepare" => out.prepare = true,
            "--anyway" => out.anyway = true,
            "--project" => out.project = Some(value()?.into()),
            "--plugin-dir" => out.plugin_dirs.push(value()?.into()),
            "--cache-dir" => out.cache_dir = Some(value()?.into()),
            "-h" | "--help" => return Err(String::new()),
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            path if out.show.is_none() => out.show = Some(path.into()),
            extra => return Err(format!("one show at a time ({extra})")),
        }
    }
    if out.show.is_none() {
        return Err("which show?".into());
    }
    if out.add.is_none() && (out.arrangement.is_some() || out.note.is_some() || out.then.is_some()) {
        return Err("--arrangement, --note and --then say how a song is added: give it with --add".into());
    }
    Ok(out)
}

/// The exit code: 0 when all that was asked is done, 1 when it is not, 2 when the arguments make no sense.
pub fn main(args: &[String]) -> i32 {
    let args = match parse(args) {
        Ok(args) => args,
        Err(why) if why.is_empty() => {
            print!("{USAGE}");
            return 0;
        }
        Err(why) => {
            eprintln!("moody setlist: {why}\n\n{USAGE}");
            return 2;
        }
    };
    match run(args) {
        Ok(()) => 0,
        Err(why) => {
            eprintln!("moody setlist: {why}");
            1
        }
    }
}

fn run(args: Args) -> Result<(), String> {
    let file = SetFile::at(args.show.as_deref().expect("parse asks for it")).map_err(|e| e.to_string())?;
    let mut set = match args.add.is_some() && !file.path().exists() {
        true => Setlist::default(),
        false => file.read().map_err(|e| e.to_string())?,
    };
    let before = set.clone();
    if let Some(project) = &args.add {
        set.songs.push(added(&file, project, &args)?);
    }
    let count = set.songs.len();
    let there = |n: usize| if n <= count { Ok(n - 1) } else { Err(format!("there is no song {n}: the last is {count}")) };
    if let Some((from, to)) = args.moves {
        let (from, to) = (there(from)?, there(to)?);
        let song = set.songs.remove(from);
        set.songs.insert(to, song);
    }
    if let Some(n) = args.remove {
        let n = there(n)?;
        set.songs.remove(n);
    }
    if let Some(bars) = args.count_in {
        set.count_in = bars;
    }
    if set != before || !file.path().exists() {
        file.write(&set).map_err(|e| e.to_string())?;
    }

    let mut failed = 0;
    if args.prepare {
        let with = Headless {
            strict: !args.anyway,
            plugin_dirs: args.plugin_dirs,
            cache_dir: args.cache_dir.unwrap_or_else(moody_analysis::default_cache_dir),
            config_dir: moody_ui::config_dir(),
            hosting: moody_plugins::Hosting::from_env(),
            settle: Some(moody_ui::render_settle(&moody_ui::config_dir())),
            ..Default::default()
        };
        for song in &set.songs {
            if matches!(file.standing(song), Standing::New | Standing::Changed) {
                eprintln!("preparing “{}”", song.name);
                if let Err(why) = prepare_song(&file, song, &with, &mut |line| eprintln!("  {line}")) {
                    eprintln!("{why}");
                    failed += 1;
                }
            }
        }
    }
    list(&file, &set);
    if let Some(dir) = &args.project {
        let store = file.write_show(&set, dir)?;
        println!("{}", store.dir().display());
    }
    if failed > 0 { Err(format!("{failed} not prepared")) } else { Ok(()) }
}

/// The song `--add` asks for.
fn added(file: &SetFile, project: &Path, args: &Args) -> Result<SetSong, String> {
    let mut song = file.song(project).map_err(|e| e.to_string())?;
    if let Some(name) = &args.arrangement {
        let (_, project) = file.open(&song)?;
        let found = project.props.arrangements.iter().find(|a| a.name.eq_ignore_ascii_case(name.trim()));
        song.arrangement = Some(found.ok_or(format!("“{}” has no arrangement \"{name}\"", song.name))?.id);
    }
    song.note = args.note.clone().unwrap_or_default();
    song.then = args.then.unwrap_or_default();
    Ok(song)
}

fn list(file: &SetFile, set: &Setlist) {
    if set.songs.is_empty() {
        println!("{} has no songs yet: --add PROJECT", file.name());
    }
    for (n, song) in set.songs.iter().enumerate() {
        let prepared = file.prepared(song.id);
        let length = prepared.as_ref().map_or("-:--".into(), |p| {
            let secs = p.secs().round() as u64;
            format!("{}:{:02}", secs / 60, secs % 60)
        });
        let standing = match file.standing(song) {
            Standing::Ready => "ready".into(),
            Standing::Changed => "changed since it was prepared".into(),
            Standing::New => "not prepared".into(),
            Standing::Gone { why, prepared: true } => format!("ready, but {why}"),
            Standing::Gone { why, prepared: false } => format!("cannot play: {why}"),
        };
        let mut line = format!("{:>2}  {}  {length}  {standing}", n + 1, song.name);
        if !song.note.is_empty() {
            line += &format!("  ({})", song.note);
        }
        println!("{line}");
        if n + 1 < set.songs.len() {
            match song.then {
                Then::Wait => {}
                Then::On => println!("    straight on"),
                Then::After(secs) => println!("    goes on after {secs} s"),
            }
        }
    }
}
