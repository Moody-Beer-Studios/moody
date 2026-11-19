//! The measurements: what a block through a helper costs beside one played in the host's
//! own process, whether the sound comes back the same, and what a helper's death costs.

use crate::remote::{Hop, RemoteFx, host, host_in};
use crate::shm;
use moody_dsp::fx::Fx;
use moody_plugins::PluginHandle;
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

pub struct Opts {
    pub bundle: String,
    pub id: Option<String>,
    pub rate: f64,
    pub blocks: Vec<usize>,
    pub secs: f64,
    /// Helpers played one after another in every block, as a chain of plug-ins would be.
    pub instances: usize,
    pub host_spin_us: u64,
    pub helper_spin_us: u64,
    /// Threads that do nothing but burn a core while it is measured.
    pub load: usize,
    pub baseline: bool,
    /// All helpers are asked before any is waited for, as tracks beside each other could be.
    pub parallel: bool,
    /// The host's audio thread is in an audio workgroup, as a device's thread is.
    pub workgroup: bool,
    /// The helpers' audio threads join that workgroup too.
    pub join: bool,
}

impl Opts {
    pub fn parse(args: &[String]) -> Opts {
        let mut o = Opts {
            bundle: String::new(),
            id: None,
            rate: 48_000.0,
            blocks: vec![64, 128, 512],
            secs: 10.0,
            instances: 1,
            host_spin_us: 0,
            helper_spin_us: 0,
            load: 0,
            baseline: true,
            parallel: false,
            workgroup: false,
            join: false,
        };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let mut value = || it.next().unwrap_or_else(|| panic!("{a} wants a value")).clone();
            match a.as_str() {
                "--id" => o.id = Some(value()),
                "--rate" => o.rate = value().parse().unwrap(),
                "--block" => o.blocks = value().split(',').map(|b| b.parse().unwrap()).collect(),
                "--secs" => o.secs = value().parse().unwrap(),
                "--instances" => o.instances = value().parse().unwrap(),
                "--spin-host" => o.host_spin_us = value().parse().unwrap(),
                "--spin-helper" => o.helper_spin_us = value().parse().unwrap(),
                "--load" => o.load = value().parse().unwrap(),
                "--no-baseline" => o.baseline = false,
                "--parallel" => o.parallel = true,
                "--workgroup" => o.workgroup = true,
                "--join" => (o.workgroup, o.join) = (true, true),
                _ => o.bundle = a.clone(),
            }
        }
        assert!(!o.bundle.is_empty(), "which bundle?");
        o
    }
}

/// A guitar-like note every half second: something an amp has work with.
fn signal(frame: u64, rate: f64) -> f32 {
    let t = (frame as f64 / rate) % 0.5;
    let tone = (t * 110.0 * std::f64::consts::TAU).sin() + 0.5 * (t * 220.0 * std::f64::consts::TAU).sin();
    (0.25 * tone * (-6.0 * t).exp()) as f32
}

/// Calls `play` once a block on a real-time thread, as a device would: woken when the
/// block is due, with the time by which it must be done.
fn drive<F: FnMut(&mut [f32], &mut [f32], u64) + Send>(
    rate: f64,
    block: usize,
    secs: f64,
    wg: Option<&shm::Workgroup>,
    play: &mut F,
) {
    let period = (block as f64 / rate * 1e9) as u64;
    let count = (secs * rate / block as f64) as u64;
    std::thread::scope(|s| {
        s.spawn(|| {
            let (mut l, mut r) = (vec![0.0f32; block], vec![0.0f32; block]);
            assert!(shm::realtime(block as f64 / rate), "no real-time thread");
            let joined = wg.map(|wg| wg.join().expect("the thread joins the workgroup"));
            let mut due = shm::now() + period;
            for b in 0..count {
                shm::sleep_until(due);
                for (i, (l, r)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
                    *l = signal(b * block as u64 + i as u64, rate);
                    *r = *l;
                }
                if let Some(wg) = wg {
                    wg.start(shm::now(), due + period);
                }
                play(&mut l, &mut r, due + period);
                if let Some(wg) = wg {
                    wg.finish();
                }
                due += period;
            }
            if let (Some(wg), Some(token)) = (wg, joined) {
                wg.leave(token);
            }
        });
    });
}

struct Row(Vec<u64>);

impl Row {
    fn with(blocks: usize) -> Row {
        Row(Vec::with_capacity(blocks + 16))
    }

    fn at(sorted: &[u64], q: f64) -> f64 {
        sorted[((sorted.len() - 1) as f64 * q) as usize] as f64 / 1e3
    }

    fn print(&mut self, name: &str) {
        if self.0.is_empty() {
            return;
        }
        self.0.sort_unstable();
        let s = &self.0;
        println!(
            "  {name:<28}{:>9.1}{:>9.1}{:>9.1}{:>9.1}",
            Self::at(s, 0.5),
            Self::at(s, 0.99),
            Self::at(s, 0.999),
            Self::at(s, 1.0)
        );
    }
}

fn burn(n: usize) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    for _ in 0..n {
        let stop = stop.clone();
        std::thread::spawn(move || {
            let mut x = 1u64;
            while !stop.load(SeqCst) {
                x = std::hint::black_box(x.wrapping_mul(6364136223846793005).wrapping_add(1));
            }
        });
    }
    stop
}

pub fn hop(o: &Opts) {
    for &block in &o.blocks {
        let period_us = block as f64 / o.rate * 1e6;
        let count = (o.secs * o.rate / block as f64) as usize;
        // The first second is the plug-in and the caches warming up.
        let warm = (o.rate / block as f64) as usize;
        println!("\nblock {block} at {} Hz: {period_us:.0} µs a block, {count} blocks, in µs", o.rate);
        println!("  {:<28}{:>9}{:>9}{:>9}{:>9}", "", "p50", "p99", "p99.9", "max");
        let burning = burn(o.load);
        let wg = o.workgroup.then(shm::Workgroup::new);

        if o.baseline {
            let mut handle = PluginHandle::load(o.bundle.as_ref(), &plugin_id(o)).expect("it loads here");
            let mut fx = handle.take_fx().unwrap();
            fx.prepare(o.rate, block);
            let mut work = Row::with(count);
            let mut n = 0;
            drive(o.rate, block, o.secs, wg.as_ref(), &mut |l, r, _| {
                let t = shm::now();
                fx.process(l, r);
                n += 1;
                if n > warm {
                    work.0.push(shm::now() - t);
                }
            });
            work.print("in process: the plug-in");
            drop(fx);
            drop(handle);
        }

        let mut hosted: Vec<_> = (0..o.instances)
            .map(|_| {
                let theirs = wg.as_ref().filter(|_| o.join);
                host_in(&o.bundle, o.id.as_deref(), o.rate, block, o.helper_spin_us * 1000, None, theirs).expect("a helper")
            })
            .collect();
        let mut fxs: Vec<RemoteFx> = hosted.iter().map(|h| RemoteFx::new(h.region.clone(), o.host_spin_us * 1000)).collect();
        let (mut wake, mut work, mut back, mut over, mut total) = (
            Row::with(count * o.instances),
            Row::with(count * o.instances),
            Row::with(count * o.instances),
            Row::with(count * o.instances),
            Row::with(count),
        );
        let (mut late, mut n, mut peak) = (0u64, 0usize, 0.0f32);
        let mut asked = vec![None; o.instances];
        let (mut pl, mut pr) = (vec![0.0f32; block], vec![0.0f32; block]);
        drive(o.rate, block, o.secs, wg.as_ref(), &mut |l, r, deadline| {
            let t = shm::now();
            n += 1;
            if o.parallel {
                // Each helper gets the same input, as the first plug-ins of as many tracks.
                for (fx, at) in fxs.iter_mut().zip(asked.iter_mut()) {
                    *at = fx.ask(l, r);
                }
                for (fx, at) in fxs.iter_mut().zip(&asked) {
                    match at.and_then(|at| fx.collect(&mut pl, &mut pr, at, deadline)) {
                        Some(h) if n > warm => work.0.push(h.work),
                        Some(_) => {}
                        None => late += 1,
                    }
                }
                l.copy_from_slice(&pl);
            } else {
                for fx in &mut fxs {
                    match fx.process(l, r, deadline) {
                        Some(Hop { wake: w, work: k, back: b }) if n > warm => {
                            wake.0.push(w);
                            work.0.push(k);
                            back.0.push(b);
                            over.0.push(w + b);
                        }
                        Some(_) => {}
                        None => late += 1,
                    }
                }
            }
            peak = l.iter().fold(peak, |p, x| p.max(x.abs()));
            if n > warm {
                total.0.push(shm::now() - t);
            }
        });
        work.print("in a helper: the plug-in");
        wake.print("  the way there (wake)");
        back.print("  the way back");
        over.print("  both ways: the hop");
        if o.instances > 1 {
            total.print(&format!("the block, {} helpers{}", o.instances, if o.parallel { " at once" } else { " in a row" }));
        }
        let joined = hosted.iter().filter(|h| h.region.joined.load(SeqCst) != 0).count();
        println!("  late: {late} of {} hops; peak out {peak:.3}; helpers in the host's workgroup: {joined}", count * o.instances);
        burning.store(true, SeqCst);
        for h in &mut hosted {
            let _ = h.helper.call(json!({ "cmd": "quit" }));
        }
    }
}

fn plugin_id(o: &Opts) -> String {
    o.id.clone().unwrap_or_else(|| {
        let found = moody_plugins::describe_bundle(o.bundle.as_ref()).expect("the bundle can be read");
        found.iter().find(|p| p.is_effect()).or(found.first()).expect("a plug-in in it").id.clone()
    })
}

/// Whether a block through the helper is the block played here, to the bit.
pub fn check(o: &Opts) {
    let block = o.blocks[0];
    let blocks = 200;
    let input = |b: usize| -> Vec<f32> { (0..block).map(|i| signal((b * block + i) as u64, o.rate)).collect() };
    let mut handle = PluginHandle::load(o.bundle.as_ref(), &plugin_id(o)).expect("it loads here");
    let mut fx = handle.take_fx().unwrap();
    fx.prepare(o.rate, block);
    let mut here = Vec::new();
    for b in 0..blocks {
        let (mut l, mut r) = (input(b), input(b));
        fx.process(&mut l, &mut r);
        here.extend(l.into_iter().zip(r));
    }
    let latency = handle.latency();
    drop(fx);
    drop(handle);

    let mut hosted = host(&o.bundle, o.id.as_deref(), o.rate, block, 0, None).expect("a helper");
    let mut remote = RemoteFx::new(hosted.region.clone(), 0);
    let mut there = Vec::new();
    for b in 0..blocks {
        let (mut l, mut r) = (input(b), input(b));
        remote.process(&mut l, &mut r, shm::now() + 1_000_000_000).expect("the helper answers within a second");
        there.extend(l.into_iter().zip(r));
    }
    let differ =
        here.iter().zip(&there).filter(|(a, b)| a.0.to_bits() != b.0.to_bits() || a.1.to_bits() != b.1.to_bits()).count();
    let peak = there.iter().fold(0.0f32, |p, x| p.max(x.0.abs()));
    println!(
        "{} frames through {}: {differ} differ from the same played in process; peak {peak:.3}; latency {latency} here, {} there",
        there.len(),
        hosted.loaded["name"],
        hosted.prepared["latency"]
    );
    let _ = hosted.helper.call(json!({ "cmd": "quit" }));
    assert_eq!(differ, 0);
}

/// Kills the helper while it plays and brings the plug-in back with the state it had.
pub fn crash(o: &Opts) {
    let block = o.blocks[0];
    let mut hosted = host(&o.bundle, o.id.as_deref(), o.rate, block, 0, None).expect("a helper");
    let t = Instant::now();
    let state = hosted.helper.call(json!({ "cmd": "save" })).unwrap()["state"].as_str().unwrap().to_owned();
    println!(
        "{}: its state is {} bytes, read in {:.1} ms",
        hosted.loaded["name"],
        state.len() / 2,
        t.elapsed().as_secs_f64() * 1e3
    );

    let (tx, rx) = mpsc::channel::<RemoteFx>();
    let rx = std::sync::Mutex::new(rx);
    let stop = AtomicBool::new(false);
    let (good, silent, first_silent, back_at, worst) =
        (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    let mut fx = RemoteFx::new(hosted.region.clone(), 0);
    let period = (block as f64 / o.rate * 1e9) as u64;
    std::thread::scope(|s| {
        s.spawn(|| {
            let mut play = |l: &mut [f32], r: &mut [f32], deadline: u64| {
                if stop.load(SeqCst) {
                    return;
                }
                if let Some(new) = rx.try_lock().ok().and_then(|rx| rx.try_recv().ok()) {
                    fx = new;
                }
                let t = shm::now();
                // A helper gets three quarters of the block: the rest is the engine's.
                match fx.process(l, r, deadline - period / 4) {
                    Some(_) => {
                        good.fetch_add(1, SeqCst);
                        if first_silent.load(SeqCst) != 0 && back_at.load(SeqCst) == 0 {
                            back_at.store(shm::now(), SeqCst);
                        }
                    }
                    None => {
                        silent.fetch_add(1, SeqCst);
                        let _ = first_silent.compare_exchange(0, t, SeqCst, SeqCst);
                    }
                }
                worst.fetch_max(shm::now() - t, SeqCst);
            };
            drive(o.rate, block, 30.0, None, &mut play);
        });

        std::thread::sleep(Duration::from_secs(2));
        println!(
            "playing: {} blocks, {} silent. Killing the helper (pid {}).",
            good.load(SeqCst),
            silent.load(SeqCst),
            hosted.helper.pid()
        );
        // A plug-in may be late in its first blocks: only what the kill costs counts here.
        let silent_before = silent.load(SeqCst);
        first_silent.store(0, SeqCst);
        let killed = shm::now();
        // SAFETY: the pid of our own child.
        unsafe { libc::kill(hosted.helper.pid() as i32, libc::SIGKILL) };
        while hosted.helper.alive() {
            std::thread::sleep(Duration::from_micros(200));
        }
        let noticed = shm::now();
        let mut again = host(&o.bundle, o.id.as_deref(), o.rate, block, 0, Some(&state)).expect("a new helper");
        let ready = shm::now();
        tx.send(RemoteFx::new(again.region.clone(), 0)).unwrap();
        while back_at.load(SeqCst) == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        let ms = |a: u64, b: u64| (b as f64 - a as f64) / 1e6;
        println!("  the process was seen gone after        {:>8.2} ms", ms(killed, noticed));
        println!("  the audio thread went silent after     {:>8.2} ms", ms(killed, first_silent.load(SeqCst)));
        println!(
            "  a new helper had the plug-in ready in  {:>8.2} ms (load {:.0} ms, prepare {:.0} ms)",
            ms(noticed, ready),
            again.loaded["load_ms"].as_f64().unwrap(),
            again.prepared["prepare_ms"].as_f64().unwrap()
        );
        println!("  sound again after                      {:>8.2} ms", ms(killed, back_at.load(SeqCst)));
        println!(
            "  silent blocks since the kill: {}; the longest a block took: {:.0} µs of {:.0}",
            silent.load(SeqCst) - silent_before,
            worst.load(SeqCst) as f64 / 1e3,
            period as f64 / 1e3
        );
        let after = again.helper.call(json!({ "cmd": "save" })).unwrap()["state"].as_str().unwrap().to_owned();
        let differ = state.as_bytes().chunks(2).zip(after.as_bytes().chunks(2)).filter(|(a, b)| a != b).count();
        println!("  its state read back: {} bytes, {differ} differ from what was restored", after.len() / 2);
        std::thread::sleep(Duration::from_secs(1));
        println!("  one second on: {} blocks played, {} silent in all", good.load(SeqCst), silent.load(SeqCst));
        stop.store(true, SeqCst);
        let _ = again.helper.call(json!({ "cmd": "quit" }));
        std::process::exit(0);
    });
}

/// What the plug-in in a bundle is, as a helper tells it.
pub fn info(o: &Opts) {
    let mut hosted = host(&o.bundle, o.id.as_deref(), o.rate, o.blocks[0], 0, None).expect("a helper");
    println!("{}\n{}", hosted.loaded, hosted.prepared);
    let params = hosted.helper.call(json!({ "cmd": "params", "take": 24 })).unwrap();
    for p in params["params"].as_array().unwrap() {
        println!("  {p}");
    }
    let _ = hosted.helper.call(json!({ "cmd": "quit" }));
}

/// What `instances` of the plug-in cost in memory when they share one process.
pub fn mem(o: &Opts) {
    let rss = || {
        let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().unwrap_or(0.0) / 1024.0
    };
    println!("before: {:.0} MB", rss());
    let mut kept = Vec::new();
    for n in 1..=o.instances {
        let mut handle = PluginHandle::load(o.bundle.as_ref(), &plugin_id(o)).expect("it loads here");
        let mut fx = handle.take_fx().unwrap();
        fx.prepare(o.rate, o.blocks[0]);
        let (mut l, mut r) = (vec![0.0f32; o.blocks[0]], vec![0.0f32; o.blocks[0]]);
        for _ in 0..200 {
            fx.process(&mut l, &mut r);
        }
        kept.push((handle, fx));
        println!("{n} in one process: {:.0} MB", rss());
    }
}
