//! Range operations as heard (D-5): an offline render of the song after deleting a stretch of
//! time is the render before it with that stretch taken out, sample for sample away from
//! the cut, where the pieces get the split's anti-click ramp.

use moody_core::Session;
use moody_engine::{Audio, KernelCache, Media, Quality, Rack, builtins, compile_in, render};
use moody_model::*;
use serde_json::{Value, json};
use std::sync::Arc;

const RATE: u32 = 48_000;

/// A song of two tracks of a signal that never repeats, one with a gain curve, and the
/// media to play it.
fn song() -> (Session, Media) {
    let frames = 12 * RATE as usize;
    let signal: Vec<f32> =
        (0..frames).map(|n| (n as f32 * 0.01).sin() * 0.4 + (n as f32 * 0.0371).sin() * 0.2 + (n % 97) as f32 * 1e-3).collect();
    let source =
        Source { id: SourceId::new(), path: String::new(), hash: String::new(), rate: RATE, channels: 1, frames: frames as u64 };
    let mut media = Media::new();
    media.insert(source.id, Audio { rate: RATE, channels: vec![signal] });
    let mut s = Session::new(Project::new());
    let root = Parent::Composition(s.view().composition);
    let (a, mut b) = (Track::new("A"), Track::new("B"));
    let mut lane = AutoLane::mix(AutoTarget::Gain, "Gain");
    lane.points = vec![AutoPoint::new(0.0, -12.0), AutoPoint::new(10.0, 0.0)];
    b.automation.lanes.push(lane);
    let (al, bl) = (a.lanes[0].id, b.lanes[0].id);
    let mut quiet = Item::new(source.id, 1.0, 6.0, 2.0);
    quiet.gain_db = -6.0;
    s.edit("Set up", |t| {
        t.apply(Op::AddSource(source.clone()))?;
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track: a })?;
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: root, index: 1 }, track: b })?;
        t.apply(Op::InsertItem { lane: al, item: Item::new(source.id, 0.0, 10.0, 0.0) })?;
        t.apply(Op::InsertItem { lane: bl, item: quiet })
    })
    .unwrap();
    (s, media)
}

fn rendered(s: &Session, media: &Media, secs: f64) -> Vec<f32> {
    let project = s.project();
    let mut rack = Rack::new(builtins());
    let mut kernels = KernelCache::default();
    let plan = compile_in(project, project.compositions[0].id, media, RATE as f64, Quality::Offline, &mut kernels, &mut rack);
    render(Arc::new(plan), 0.0, secs)
}

#[test]
fn a_render_after_deleting_time_is_the_render_before_with_that_stretch_taken_out() {
    let (mut s, media) = song();
    let before = rendered(&s, &media, 10.0);
    s.run("range.set", json!({ "start": 3.0, "end": 5.0 })).unwrap();
    s.run("range.delete_time", Value::Null).unwrap();
    let after = rendered(&s, &media, 8.0);
    let frame = |secs: f64| (secs * RATE as f64).round() as usize * 2;
    // The pieces either side of the cut ramp in and out over 1.5 ms; the gain is set every 64 frames.
    let margin = 256 * 2;
    let cut = frame(3.0);
    let shift = frame(2.0);
    let mut worst = 0.0f32;
    for n in (0..cut - margin).chain(cut + margin..frame(8.0)) {
        let was = if n < cut { before[n] } else { before[n + shift] };
        worst = worst.max((after[n] - was).abs());
    }
    assert!(worst < 1e-6, "off by {worst}");
    assert!(before[cut..cut + margin].iter().any(|x| x.abs() > 0.1), "there is sound at the cut to compare");
}
