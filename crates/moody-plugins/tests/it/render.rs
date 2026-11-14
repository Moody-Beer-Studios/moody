//! A render to files with plug-ins in it: its own instances, with the settings the running
//! ones have, told they render offline, made a phase a frame while playback goes on, and
//! the running instances left as they were. For CLAP and for VST3.

use crate::common::studio::*;
use crate::common::*;
use moody_engine::Audio;
use moody_engine::render::{Depth, Job, Outcome, Range, Scope, Settings, Source as From, file_names};
use moody_model::*;
use moody_plugins::RenderTask;
use std::path::Path;

macro_rules! both {
    ($clap:ident, $vst3:ident, $body:ident) => {
        #[test]
        fn $clap() {
            $body(CLAP)
        }

        #[test]
        fn $vst3() {
            $body(VST3)
        }
    };
}

fn job(s: &Studio, cells: &[(From, Range)], folder: &Path) -> Job {
    let settings = Settings { depth: Depth::Float32, tail: Some(0.0), ..Settings::default() };
    let composition = s.session.view().composition;
    let scope = Scope { project: s.session.project(), composition, selection: None, name: "Song", date: "today", rate: RATE };
    let files = file_names(&scope, &settings, cells, folder).into_iter().map(Result::unwrap).collect();
    Job { project: s.session.project().clone(), composition, media: s.media.clone(), settings, rate: RATE, files }
}

/// How many instances of the test plug-in in `dir` were told to render offline.
fn offline(dir: &Path, g: Gain) -> u32 {
    let (binary, symbol): (_, &[u8]) = match g.format {
        PluginFormat::Clap => (dir.join("moody-test.clap/Contents/MacOS/moody-test"), b"moody_test_clap_offline"),
        PluginFormat::Vst3 => (vst3_binary(&dir.join("moody-test.vst3")), b"moody_test_vst3_offline"),
    };
    // SAFETY: the test plug-in's library, loaded already, with this function in it.
    unsafe {
        let library = libloading::Library::new(&binary).unwrap();
        let count: libloading::Symbol<unsafe extern "C" fn() -> u32> = library.get(symbol).unwrap();
        count()
    }
}

both!(
    a_render_has_its_own_offline_instance_with_the_running_settings,
    a_render_has_its_own_offline_vst3_instance_with_the_running_settings,
    own_instance
);

fn own_instance(g: Gain) {
    let mut s = Studio::new();
    let track = s.track(s.dc, |_| {});
    let fx = s.add(track, g);
    s.plugins.set_param(fx, PARAM_GAIN, g.value(0.5));
    s.wait(0.01);
    let dir = tempfile::tempdir().unwrap();
    let job = job(&s, &[(From::Master, Range::Song), (From::Track(track), Range::Song)], dir.path());
    assert_eq!(offline(s.plugin_dir.path(), g), 0);
    s.engine.play();
    let heard_before = left(&s.wait(0.6));
    let mut task = RenderTask::start(&s.plugins, job, false);
    // A frame at a time, while the engine plays on.
    // However long the machine takes over it: only a render that hangs fails here (a count
    // of frames ran out when other builds had the processors).
    let mut frames = 0;
    let mut heard = Vec::new();
    let hung = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while !task.is_done() {
        task.tick(true);
        heard.extend(left(&s.wait(0.005)));
        frames += 1;
        assert!(std::time::Instant::now() < hung, "the render never ended");
        if frames > 2_000 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    assert!(frames > 2, "the instance was made over several frames");
    for result in task.results() {
        let result = result.as_ref().unwrap();
        assert_eq!(result.outcome, Outcome::Wrote);
        let audio = Audio::load_wav(&result.path).unwrap();
        let mid = audio.channels[0][RATE as usize / 2];
        assert!((mid - 0.5).abs() < 1e-5, "the running instance's settings: {mid}");
    }
    assert!(task.missing().is_empty());
    assert!(offline(s.plugin_dir.path(), g) >= 1, "it was told to render offline");
    // The running instance is as it was, and so is what it plays.
    assert_eq!(s.value(fx, PARAM_GAIN), Some(g.value(0.5)));
    assert_eq!(s.value(fx, PARAM_ACTIVATIONS), Some(1.0), "the render made its own instance");
    assert_eq!(s.value(fx, PARAM_THREAD_ERRORS), Some(0.0));
    // The item ends a second in; until then playback went on at 0.5.
    let until_end = &heard[..heard.len().min(RATE as usize * 3 / 10)];
    assert!(until_end.iter().chain(&heard_before[RATE as usize / 4..]).all(|x| (x - 0.5).abs() < 1e-5), "playback went on");
}

#[test]
fn a_plugin_that_is_not_installed_renders_dry_and_fails_a_strict_render() {
    let mut s = Studio::new();
    let track = s.track(s.dc, |_| {});
    let fx = s.add_gain(track);
    let mut project = s.session.project().clone();
    let slot = project.compositions[0].tracks[0].props.fx.iter_mut().find(|f| f.id == fx).unwrap();
    slot.kind = FxKind::plugin(PluginFormat::Clap, "com.nowhere.gain", "Nowhere Gain");
    s.session = moody_core::Session::new(project);
    let dir = tempfile::tempdir().unwrap();
    let cells = [(From::Master, Range::Song)];
    let mut task = RenderTask::start(&s.plugins, job(&s, &cells, dir.path()), false);
    task.wait();
    assert_eq!(task.missing(), ["“Nowhere Gain” is not installed; rendered dry"]);
    let result = task.results()[0].clone().unwrap();
    assert_eq!(result.outcome, Outcome::Wrote);
    assert!((Audio::load_wav(&result.path).unwrap().channels[0][RATE as usize / 2] - 1.0).abs() < 1e-6, "dry");

    let mut strict = RenderTask::start(&s.plugins, job(&s, &cells, dir.path()), true);
    strict.wait();
    let result = strict.results()[0].clone().unwrap();
    assert!(matches!(&result.outcome, Outcome::Failed(why) if why.contains("Nowhere Gain")), "{result:?}");
    assert!(!result.path.exists());
}

#[test]
fn a_render_cancelled_while_its_plugins_load_writes_nothing() {
    let mut s = Studio::new();
    let track = s.track(s.dc, |_| {});
    s.add_gain(track);
    let dir = tempfile::tempdir().unwrap();
    let mut task = RenderTask::start(&s.plugins, job(&s, &[(From::Master, Range::Song)], dir.path()), false);
    assert!(task.preparing().is_some());
    task.cancel();
    assert!(task.is_done());
    assert_eq!(task.results()[0].as_ref().unwrap().outcome, Outcome::Cancelled);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
