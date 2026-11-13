//! `moody render`: renders a project to files without a window or an audio device, as the
//! Render panel would with the same preset (N-8). Plug-ins load as in the window, from the
//! scan's cache; a slot whose plug-in is missing renders dry and is reported, unless
//! `--strict`.

use moody_core::Store;
use moody_engine::render::{
    Channels, Depth, Format, Job, Outcome, Place, Preset, RangeSpec, Scope, SourceSpec, file_names, global_presets_dir,
    output_dir, presets_in, project_presets_dir, today,
};
use moody_engine::{Audio, Media};
use moody_model::FxKind;
use moody_plugins::{Plugins, RenderTask, ScanConfig};
use std::path::PathBuf;

pub const USAGE: &str = "\
usage: moody render PROJECT [options]

Renders PROJECT (a project folder or its .moody document) to files: every source over
every range, each a file. Without a preset or sources, the master over the whole song.

  --preset NAME          a preset of the project's or the global ones (\"Master\", \"Stems\")
  --source SOURCE        master, all-stems, click or track:<name>; again for more
  --range RANGE          song (or all), sections or section:<name>; again for more
  --format FORMAT        wav or flac
  --bits BITS            16, 24 or 32 (float, WAV only)
  --rate RATE            44100, 48000, 88200, 96000 or project
  --dither on|off        on by default for 16-bit
  --tail SECONDS         rendered past each range; auto takes it from the fx
  --through-master       stems go through the master's fx and fader
  --mono                 one channel instead of two
  --pattern PATTERN      the files' names: {project} {source} {range} {date} {rate} {bits} {format} {n}
  --out FOLDER           where the files go (default: Renders in the project's folder)
  --strict               a missing plug-in fails the render instead of leaving its slot dry
  --plugin-dir DIR       look for plug-ins here instead of the usual folders; again for more
  --cache-dir DIR        the plug-in scan's cache (default: Moody's cache folder)
";

/// What the command line asks for.
#[derive(Default)]
struct Args {
    project: Option<PathBuf>,
    preset: Option<String>,
    sources: Vec<SourceSpec>,
    ranges: Vec<RangeSpec>,
    format: Option<Format>,
    bits: Option<Depth>,
    rate: Option<Option<u32>>,
    dither: Option<bool>,
    tail: Option<Option<f64>>,
    through_master: bool,
    mono: bool,
    pattern: Option<String>,
    out: Option<PathBuf>,
    strict: bool,
    plugin_dirs: Vec<PathBuf>,
    cache_dir: Option<PathBuf>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut out = Args::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--preset" => out.preset = Some(value()?),
            "--source" => {
                for s in value()?.split(',') {
                    out.sources.push(SourceSpec::parse(s)?);
                }
            }
            "--range" => {
                for r in value()?.split(',') {
                    out.ranges.push(RangeSpec::parse(r)?);
                }
            }
            "--format" => {
                let v = value()?;
                out.format = Some(Format::parse(&v).ok_or(format!("not a format: {v} (wav or flac; MP3 is not there yet)"))?);
            }
            "--bits" => {
                let v = value()?;
                out.bits = Some(v.parse().ok().and_then(Depth::from_bits).ok_or(format!("bits are 16, 24 or 32, not {v}"))?);
            }
            "--rate" => {
                let v = value()?;
                out.rate = Some(match v.as_str() {
                    "project" => None,
                    _ => Some(v.parse().ok().filter(|r| (8_000..=384_000).contains(r)).ok_or(format!("not a rate: {v}"))?),
                });
            }
            "--dither" => {
                out.dither = Some(match value()?.as_str() {
                    "on" | "yes" | "true" => true,
                    "off" | "no" | "false" => false,
                    v => return Err(format!("--dither is on or off, not {v}")),
                })
            }
            "--tail" => {
                let v = value()?;
                out.tail = Some(match v.as_str() {
                    "auto" => None,
                    _ => Some(v.parse().ok().filter(|t: &f64| t.is_finite() && *t >= 0.0).ok_or(format!("not a tail: {v}"))?),
                });
            }
            "--through-master" => out.through_master = true,
            "--mono" => out.mono = true,
            "--pattern" => out.pattern = Some(value()?),
            "--out" => out.out = Some(PathBuf::from(value()?)),
            "--strict" => out.strict = true,
            "--plugin-dir" => out.plugin_dirs.push(PathBuf::from(value()?)),
            "--cache-dir" => out.cache_dir = Some(PathBuf::from(value()?)),
            "-h" | "--help" => return Err(String::new()),
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            path if out.project.is_none() => out.project = Some(PathBuf::from(path)),
            extra => return Err(format!("one project at a time ({extra})")),
        }
    }
    if out.project.is_none() {
        return Err("which project?".into());
    }
    Ok(out)
}

/// Runs `moody render` with the arguments after `render`. Returns the exit code: 0 when
/// every file was written, 1 when one was not, 2 when the command could not start.
pub fn main(args: &[String]) -> i32 {
    let args = match parse(args) {
        Ok(args) => args,
        Err(why) if why.is_empty() => {
            print!("{USAGE}");
            return 0;
        }
        Err(why) => {
            eprintln!("moody render: {why}\n\n{USAGE}");
            return 2;
        }
    };
    match render(args) {
        Ok(code) => code,
        Err(why) => {
            eprintln!("moody render: {why}");
            2
        }
    }
}

fn render(args: Args) -> Result<i32, String> {
    let path = args.project.as_ref().expect("parse asks for it");
    let (store, project) = Store::open(path).map_err(|e| e.to_string())?;
    let composition = project.compositions.first().map(|c| c.id).ok_or("the project has no composition")?;

    // The preset, then what the command line says over it.
    let dirs = [(global_presets_dir(&moody_ui::config_dir()), Place::Global), (project_presets_dir(store.dir()), Place::Project)];
    let (presets, problems) = presets_in(&dirs.iter().map(|(d, p)| (d.as_path(), *p)).collect::<Vec<_>>());
    let mut preset = match &args.preset {
        Some(name) => {
            let found = presets.into_iter().find(|p| p.name.eq_ignore_ascii_case(name.trim()));
            found.ok_or_else(|| {
                let more = problems.iter().map(|p| format!("\n  {p}")).collect::<String>();
                format!("there is no preset \"{name}\"{more}")
            })?
        }
        None => {
            let mut master = Preset::builtins().remove(0);
            master.name = "the command line".into();
            master
        }
    };
    if !args.sources.is_empty() {
        preset.sources = args.sources.clone();
        preset.cells.clear();
    }
    if !args.ranges.is_empty() {
        preset.ranges = args.ranges.clone();
        preset.cells.clear();
    }
    let settings = &mut preset.settings;
    if let Some(format) = args.format {
        settings.format = format;
    }
    if let Some(bits) = args.bits {
        settings.depth = bits;
    }
    if !settings.format.depths().contains(&settings.depth) {
        return Err(format!("{} cannot hold {}", settings.format.title(), settings.depth.title()));
    }
    if let Some(rate) = args.rate {
        settings.rate = rate;
    }
    if args.dither.is_some() {
        settings.dither = args.dither;
    }
    if let Some(tail) = args.tail {
        settings.tail = tail;
    }
    settings.through_master |= args.through_master;
    if args.mono {
        settings.channels = Channels::Mono;
    }
    if let Some(pattern) = &args.pattern {
        settings.pattern = pattern.clone();
    }
    let folder = match &args.out {
        Some(out) => std::env::current_dir().map_err(|e| e.to_string())?.join(out),
        None => output_dir(settings, store.dir()),
    };

    let name = store.name();
    let date = today();
    let scope = Scope {
        project: &project,
        composition,
        selection: None,
        name: &name,
        date: &date,
        rate: project.record_rate.unwrap_or(48_000),
    };
    let cells = preset.cells_in(&scope)?;
    let planned = file_names(&scope, &preset.settings, &cells, &folder);
    let mut failed = 0;
    let mut files = Vec::new();
    for (planned, (source, range)) in planned.into_iter().zip(&cells) {
        match planned {
            Ok(file) => files.push(file),
            Err(why) => {
                let what = format!(
                    "{} over {}",
                    scope.source_name(*source).unwrap_or_default(),
                    scope.range_name(*range).unwrap_or_default()
                );
                eprintln!("not rendered: {what}: {why}");
                failed += 1;
            }
        }
    }

    // The audio, as the window reads it.
    let mut media = Media::new();
    for source in &project.sources {
        let file = store.resolve(&source.path);
        match Audio::load_wav(&file) {
            Ok(audio) => media.insert(source.id, audio),
            Err(e) if args.strict => return Err(e.to_string()),
            Err(e) => eprintln!("{e}: it renders as silence"),
        }
    }
    // Frozen tracks play their files; one whose file is lost or stale plays live.
    let live = moody_engine::freeze::load(&project, &store.freeze_dir(), &mut media);
    for (track, why) in &live {
        let name = project.track(*track).map(|t| t.props.name.clone()).unwrap_or_default();
        eprintln!("“{name}” is frozen, but {why}: it renders live");
    }
    let live: Vec<_> = live.into_iter().map(|(t, _)| t).collect();
    let project = moody_engine::freeze::heard(&project, &live).into_owned();

    // The plug-ins, from the scan's cache; scanned again first when it lacks one the
    // project uses.
    let plugin_dirs = if args.plugin_dirs.is_empty() { moody_plugins::default_dirs() } else { args.plugin_dirs.clone() };
    let cache_dir = args.cache_dir.clone().unwrap_or_else(moody_analysis::default_cache_dir);
    let mut plugins = Plugins::new(ScanConfig::new(plugin_dirs, cache_dir));
    let wanted = project.compositions.iter().flat_map(|c| {
        // A frozen track plays its file: its plug-ins are not needed.
        let tracks = c.tracks_flat();
        let live = tracks.iter().filter(|(t, _)| t.props.freeze.is_none());
        live.flat_map(|(t, _)| t.props.fx.clone()).chain(c.props.master.fx.clone()).collect::<Vec<_>>()
    });
    let unknown = wanted.filter(|slot| !slot.bypass).any(|slot| match &slot.kind {
        FxKind::Plugin { .. } => plugins.why_missing(&slot).is_some(),
        FxKind::Builtin { .. } => false,
    });
    if unknown {
        eprintln!("scanning plug-ins…");
        plugins.wait_for_scan();
    }

    let rate = scope.rate_of(&preset.settings);
    let s = &preset.settings;
    let count = files.len();
    eprintln!(
        "rendering {count} file{} with {}: {} {} at {} Hz into {}",
        if count == 1 { "" } else { "s" },
        preset.name,
        s.depth_for_format().title(),
        s.format.title(),
        rate,
        folder.display()
    );
    let job = Job { project: project.clone(), composition, media, settings: preset.settings.clone(), rate, files };
    let mut task = RenderTask::start(&plugins, job, args.strict);
    let mut told = 0;
    let mut said = 0;
    while !task.is_done() {
        task.tick(true);
        for why in &task.missing()[told..] {
            eprintln!("{why}");
        }
        told = task.missing().len();
        let percent = (task.fraction() * 100.0) as usize / 10 * 10;
        if percent > said && !task.is_done() {
            eprintln!("{percent}%");
            said = percent;
        }
        if !task.is_done() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    for why in &task.missing()[told..] {
        eprintln!("{why}");
    }
    for result in task.results().iter().flatten() {
        match &result.outcome {
            Outcome::Wrote => println!("{}", result.path.display()),
            Outcome::Failed(why) => {
                eprintln!("failed: {}: {why}", result.name);
                failed += 1;
            }
            Outcome::Cancelled => {
                eprintln!("cancelled: {}", result.name);
                failed += 1;
            }
        }
    }
    Ok(if failed == 0 { 0 } else { 1 })
}
