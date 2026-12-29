//! How a track, or the master, sounds: its fader, pan, switches, fx, sends and output.

use super::{About, Change, pair, played, short};
use moody_dsp::fx::{builtin_or_node, builtin_or_node_at, db_text};
use moody_model::{FxKind, FxSlot, Project, Track, TrackId};

/// Levels closer than this read the same.
const DB: f64 = 0.05;

pub(super) fn compare(a: &Track, b: &Track, track: usize, name: &dyn Fn(TrackId) -> Option<String>, out: &mut Vec<Change>) {
    let (x, y) = (&a.props, &b.props);
    let mut said: Vec<String> = Vec::new();
    said.extend(fader(x.gain_db, y.gain_db));
    let pan = |p: f64| match (p * 100.0).round() as i32 {
        0 => "C".to_string(),
        n if n < 0 => format!("L{}", -n),
        n => format!("R{n}"),
    };
    if pan(x.pan) != pan(y.pan) {
        said.push(format!("Pan {} → {}", pan(x.pan), pan(y.pan)));
    }
    let switches = [
        (x.mute, y.mute, "Muted", "No longer muted"),
        (x.phase, y.phase, "Polarity inverted", "Polarity no longer inverted"),
        (x.fx_bypass, y.fx_bypass, "All its fx bypassed", "Its fx no longer bypassed"),
    ];
    said.extend(
        switches.iter().filter(|(was, is, ..)| was != is).map(|(_, is, on, off)| if *is { *on } else { *off }.to_string()),
    );
    chain(&x.fx, &y.fx, &mut said);
    let to = |id: TrackId| name(id).unwrap_or_else(|| "a track that is gone".into());
    let (of_now, _) = pair(&x.sends, &y.sends, |s, t| s.id == t.id && s.to == t.to, |s, t| s.to == t.to);
    for (send, was) in y.sends.iter().zip(&of_now) {
        let Some(was) = was.map(|i| &x.sends[i]) else {
            said.push(format!("Send to {} added, at {} dB", to(send.to), db_text(send.gain_db)));
            continue;
        };
        if (send.gain_db - was.gain_db).abs() > DB {
            said.push(format!("Send to {} {} → {} dB", to(send.to), db_text(was.gain_db), db_text(send.gain_db)));
        }
        if send.mute != was.mute {
            said.push(format!("Send to {} {}", to(send.to), if send.mute { "muted" } else { "no longer muted" }));
        }
        if send.pre != was.pre {
            said.push(format!("Send to {} taken {} the fader", to(send.to), if send.pre { "before" } else { "after" }));
        }
    }
    let gone = (0..x.sends.len()).filter(|i| !of_now.contains(&Some(*i)));
    said.extend(gone.map(|i| format!("Send to {} taken out", to(x.sends[i].to))));
    if x.output != y.output {
        said.push(match y.output {
            Some(o) => format!("Goes to outputs {}", o.label()),
            None => "Goes to the master again".into(),
        });
    }
    if x.midi_out != y.midi_out {
        said.push("Its MIDI goes elsewhere".into());
    }
    out.extend(said.into_iter().map(|what| Change { about: About::Mix, track: Some(track), what, at: None }));
}

pub(super) fn master(then: &Project, now: &Project, out: &mut Vec<Change>) {
    let (a, b) = (&then.props.master, &now.props.master);
    let mut said: Vec<String> = fader(a.gain_db, b.gain_db).into_iter().collect();
    chain(&a.fx, &b.fx, &mut said);
    if played::whole(&a.automation, &b.automation) {
        said.push("Its automation changed".into());
    }
    if a.output != b.output {
        said.push("Goes to other outputs".into());
    }
    out.extend(said.into_iter().map(|what| Change { about: About::Mix, track: None, what, at: None }));
}

fn fader(was: f64, is: f64) -> Option<String> {
    let by = is - was;
    // A fader at its foot is −∞ or near it: how far it went is no use.
    let foot = |db: f64| db <= moody_model::FADER_FLOOR_DB;
    let level = |db: f64| if foot(db) { "−∞".to_string() } else { db_text(db) };
    let way = if by > 0.0 { "up" } else { "down" };
    match () {
        _ if foot(was) && foot(is) || by.abs() <= DB => None,
        _ if foot(was) || foot(is) => Some(format!("Fader {way}: {} → {}", level(was), level(is))),
        _ => Some(format!("Fader {way} {} dB: {} → {}", short((by.abs() * 10.0).round() / 10.0), level(was), level(is))),
    }
}

fn title(kind: &FxKind) -> String {
    match kind {
        FxKind::Builtin { name, .. } => builtin_or_node(name).map_or(name.clone(), |b| b.title.to_string()),
        FxKind::Plugin { name, .. } => name.clone(),
    }
}

fn chain(a: &[FxSlot], b: &[FxSlot], said: &mut Vec<String>) {
    let kin = |x: &FxSlot, y: &FxSlot| x.kind.key() == y.kind.key();
    let (of_now, _) = pair(a, b, |x, y| x.id == y.id, kin);
    for (y, was) in b.iter().zip(&of_now) {
        let name = title(&y.kind);
        let Some(x) = was.map(|i| &a[i]) else {
            said.push(format!("{name} added{}", if y.bypass { ", bypassed" } else { "" }));
            continue;
        };
        if x.kind.key() != y.kind.key() {
            said.push(format!("{name} in the place of {}", title(&x.kind)));
            continue;
        }
        if x.bypass != y.bypass {
            said.push(format!("{name} {}", if y.bypass { "bypassed" } else { "no longer bypassed" }));
        }
        said.extend(settings(x, y, &name));
    }
    said.extend((0..a.len()).filter(|i| !of_now.contains(&Some(*i))).map(|i| format!("{} taken out", title(&a[i].kind))));
    let kept: Vec<usize> = of_now.into_iter().flatten().collect();
    if !kept.is_sorted() {
        said.push("Its fx in another order".into());
    }
}

/// What differs in how one effect is set: up to two by name, more as a count.
fn settings(x: &FxSlot, y: &FxSlot, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    match (&x.kind, &y.kind) {
        (FxKind::Builtin { name: key, version: v, params: p }, FxKind::Builtin { version: w, params: q, .. }) => {
            if v != w {
                out.push(format!("{name}: version {v} → {w}"));
            }
            let known = builtin_or_node_at(key, *w).or_else(|| builtin_or_node(key));
            let mut said = Vec::new();
            for desc in known.map_or(&[][..], |b| b.params) {
                let at = |m: &std::collections::BTreeMap<String, f64>| {
                    desc.text(key, m.get(desc.name).copied().unwrap_or(desc.default))
                };
                if at(p) != at(q) {
                    said.push(format!("{} {} → {}", desc.title, at(p), at(q)));
                }
            }
            match said.len() {
                0 => {}
                1 | 2 => out.push(format!("{name}: {}", said.join(", "))),
                n => out.push(format!("{name}: {n} settings changed")),
            }
        }
        // Its own bytes, which only it can read.
        (FxKind::Plugin { state: p, .. }, FxKind::Plugin { state: q, .. }) if p != q => {
            out.push(format!("{name}: other settings"));
        }
        _ => {}
    }
    if x.file != y.file {
        out.push(format!("{name}: plays from another file"));
    }
    if x.board != y.board {
        out.push(format!("{name}: its pedals or their settings changed"));
    }
    if x.pads != y.pads {
        out.push(format!("{name}: its pads changed"));
    }
    out
}
