//! What every zone draws the same way: the icons, and the five states of a button
//! (the design page, sections `icons` and `mouse`). The icons are egui shapes, not a
//! font, so they scale on any display and take the theme's colours.

use crate::pointer::Pointer;
use crate::theme::Theme;
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use std::sync::OnceLock;

/// The icons of the design page (`docs/design/window-layout.html`, section `icons`), by its names.
#[allow(dead_code)] // The whole sheet: the zones take them up step by step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Icon {
    Select,
    Comment,
    Range,
    Split,
    Glue,
    Erase,
    MuteTool,
    Draw,
    Stretch,
    Listen,
    Prev,
    Next,
    Stop,
    Play,
    Record,
    Loop,
    PreRoll,
    Click,
    Snap,
    Inspector,
    Tracks,
    Mixer,
    Editor,
    Render,
    Search,
    Freeze,
    Mono,
    Stereo,
    Lanes,
    Automation,
    Monitor,
    Group,
    Fx,
    Instrument,
    Open,
    Eye,
    EyeOff,
    Gear,
    Power,
    Folder,
    Wave,
    Midi,
    Undo,
    Redo,
    Mic,
    Speaker,
    Capture,
    Disk,
    Marker,
    Key,
    Load,
    Plus,
    Close,
    Down,
    RightFilled,
    DownFilled,
    Grip,
    Tick,
    Path,
    Arrangement,
}

const ALL: [Icon; 60] = [
    Icon::Select,
    Icon::Comment,
    Icon::Range,
    Icon::Split,
    Icon::Glue,
    Icon::Erase,
    Icon::MuteTool,
    Icon::Draw,
    Icon::Stretch,
    Icon::Listen,
    Icon::Prev,
    Icon::Next,
    Icon::Stop,
    Icon::Play,
    Icon::Record,
    Icon::Loop,
    Icon::PreRoll,
    Icon::Click,
    Icon::Snap,
    Icon::Inspector,
    Icon::Tracks,
    Icon::Mixer,
    Icon::Editor,
    Icon::Render,
    Icon::Search,
    Icon::Freeze,
    Icon::Mono,
    Icon::Stereo,
    Icon::Lanes,
    Icon::Automation,
    Icon::Monitor,
    Icon::Group,
    Icon::Fx,
    Icon::Instrument,
    Icon::Open,
    Icon::Eye,
    Icon::EyeOff,
    Icon::Gear,
    Icon::Power,
    Icon::Folder,
    Icon::Wave,
    Icon::Midi,
    Icon::Undo,
    Icon::Redo,
    Icon::Mic,
    Icon::Speaker,
    Icon::Capture,
    Icon::Disk,
    Icon::Marker,
    Icon::Key,
    Icon::Load,
    Icon::Plus,
    Icon::Close,
    Icon::Down,
    Icon::RightFilled,
    Icon::DownFilled,
    Icon::Grip,
    Icon::Tick,
    Icon::Path,
    Icon::Arrangement,
];

impl Icon {
    /// The drawing, as the design page has it: SVG on a 16-point grid.
    fn markup(self) -> &'static str {
        match self {
            Icon::Select => r#"<path d="M4.5 2.5v10.5l2.8-2.8 2 4.3 1.6-.8-2-4.2h4z"/>"#,
            Icon::Comment => r#"<path d="M2.5 3h11v7.5H7.5L4.5 13v-2.5h-2z"/>"#,
            Icon::Range => r#"<path d="M4.5 3H2.5v10h2M11.5 3h2v10h-2"/><path d="M6 8h4"/>"#,
            Icon::Split => {
                r#"<circle cx="4.5" cy="11.5" r="2"/><circle cx="11.5" cy="11.5" r="2"/><path d="M5.8 9.9L11 2.5M10.2 9.9L5 2.5"/>"#
            }
            Icon::Glue => {
                r#"<rect x="1.5" y="5" width="5.5" height="6" rx="1"/><rect x="9" y="5" width="5.5" height="6" rx="1"/><path d="M6.5 8h3"/>"#
            }
            Icon::Erase => r#"<path d="M9.5 2.5l4 4-6.5 6.5H4l-1.5-1.5z"/><path d="M6 6l4 4M7.5 13.5h6"/>"#,
            Icon::MuteTool => r#"<rect x="2" y="5" width="12" height="6" rx="1"/><path d="M3 13.5L13 2.5"/>"#,
            Icon::Draw => r#"<path d="M11 2.5l2.5 2.5L5.5 13H3v-2.5z"/><path d="M9.5 4l2.5 2.5"/>"#,
            Icon::Stretch => r#"<path d="M1.5 8h13M1.5 8L4 5.5M1.5 8L4 10.5M14.5 8L12 5.5M14.5 8L12 10.5"/>"#,
            Icon::Listen => {
                r#"<path d="M3 10.5V8a5 5 0 0110 0v2.5"/><rect x="2.5" y="9.5" width="2.5" height="4" rx="1"/><rect x="11" y="9.5" width="2.5" height="4" rx="1"/>"#
            }
            Icon::Prev => r#"<path d="M3.5 3v10"/><path class="f" d="M13 3.2L5.5 8l7.5 4.8z"/>"#,
            Icon::Next => r#"<path d="M12.5 3v10"/><path class="f" d="M3 3.2L10.5 8 3 12.8z"/>"#,
            Icon::Stop => r#"<rect class="f" x="4" y="4" width="8" height="8" rx="1.2"/>"#,
            Icon::Play => r#"<path class="f" d="M5 3.2v9.6L12.8 8z"/>"#,
            Icon::Record => r#"<circle class="f" cx="8" cy="8" r="4.6"/>"#,
            Icon::Loop => {
                r#"<path d="M2.5 9.5V7A2.5 2.5 0 015 4.5h7.5"/><path d="M10.5 2.5l2 2-2 2"/><path d="M13.5 6.5V9a2.5 2.5 0 01-2.5 2.5H3.5"/><path d="M5.5 13.5l-2-2 2-2"/>"#
            }
            Icon::PreRoll => r#"<path d="M1.5 8h8"/><path d="M7 5.5L9.5 8 7 10.5"/><path d="M12.5 3v10"/>"#,
            Icon::Click => r#"<path d="M5.5 2.5h5l2.5 11h-10z"/><path d="M8 11l3.8-6.5"/><path d="M4.2 9.5h7.6" opacity=".4"/>"#,
            Icon::Snap => {
                r#"<path d="M3.5 2.5v5.5a4.5 4.5 0 009 0V2.5h-3V8a1.5 1.5 0 01-3 0V2.5z"/><path d="M3.5 5h3M9.5 5h3"/>"#
            }
            Icon::Inspector => r#"<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><path d="M6.5 2.5v11"/>"#,
            Icon::Tracks => {
                r#"<path d="M6 4h8M6 8h8M6 12h8"/><rect class="f" x="2" y="3" width="2" height="2" rx=".5"/><rect class="f" x="2" y="7" width="2" height="2" rx=".5"/><rect class="f" x="2" y="11" width="2" height="2" rx=".5"/>"#
            }
            Icon::Mixer => {
                r#"<path d="M4 2.5v11M8 2.5v11M12 2.5v11"/><rect class="f" x="2.5" y="8.5" width="3" height="2.2" rx=".6"/><rect class="f" x="6.5" y="4.5" width="3" height="2.2" rx=".6"/><rect class="f" x="10.5" y="9.5" width="3" height="2.2" rx=".6"/>"#
            }
            Icon::Editor => {
                r#"<rect x="2" y="2.5" width="12" height="11" rx="1.2"/><path d="M5.5 2.5v6.5M8 2.5v6.5M10.5 2.5v6.5"/>"#
            }
            Icon::Render => r#"<path d="M8 2.5v7.5"/><path d="M5 7l3 3 3-3"/><path d="M2.5 10.5v3h11v-3"/>"#,
            Icon::Search => r#"<circle cx="7" cy="7" r="4.2"/><path d="M10.2 10.2l3.3 3.3"/>"#,
            Icon::Freeze => {
                r#"<path d="M8 1.8v12.4M2.6 4.9l10.8 6.2M2.6 11.1l10.8-6.2"/><path d="M6.5 2.8L8 4.2l1.5-1.4M6.5 13.2L8 11.8l1.5 1.4"/>"#
            }
            Icon::Mono => r#"<circle cx="8" cy="8" r="4"/>"#,
            Icon::Stereo => r#"<circle cx="6" cy="8" r="3.6"/><circle cx="10" cy="8" r="3.6"/>"#,
            Icon::Lanes => {
                r#"<rect x="2" y="2.5" width="12" height="3.5" rx=".8"/><rect x="2" y="7.5" width="12" height="2.5" rx=".8" opacity=".6"/><rect x="2" y="11.5" width="12" height="2.5" rx=".8" opacity=".35"/>"#
            }
            Icon::Automation => {
                r#"<path d="M2 11.5l3.5-4.5 3 2.5L14 4"/><circle class="f" cx="5.5" cy="7" r="1.2"/><circle class="f" cx="8.5" cy="9.5" r="1.2"/>"#
            }
            Icon::Monitor => {
                r#"<path d="M2.5 6h2.5L8.5 3v10L5 10H2.5z"/><path d="M11 5.5a3.5 3.5 0 010 5M12.8 3.8a6 6 0 010 8.4"/>"#
            }
            Icon::Group => {
                r#"<rect x="2" y="3" width="12" height="4" rx=".8"/><rect x="2" y="9" width="12" height="4" rx=".8"/><path d="M8 1.5v13" stroke-dasharray="1.5 1.5"/>"#
            }
            Icon::Fx => r#"<path d="M6 2v3M10 2v3"/><path d="M4.5 5h7v2.5a3.5 3.5 0 01-7 0z"/><path d="M8 11v3"/>"#,
            Icon::Instrument => {
                r#"<rect x="1.5" y="3.5" width="13" height="9" rx="1"/><path d="M5.5 3.5v5.5M8 3.5v5.5M10.5 3.5v5.5"/>"#
            }
            Icon::Open => r#"<rect x="2.5" y="4.5" width="9" height="9" rx="1"/><path d="M9 2.5h4.5V7M13.5 2.5L8 8"/>"#,
            Icon::Eye => {
                r#"<path d="M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z"/><circle cx="8" cy="8" r="2"/>"#
            }
            Icon::EyeOff => {
                r#"<path d="M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z" opacity=".5"/><path d="M2.5 13.5l11-11"/>"#
            }
            Icon::Gear => {
                r#"<circle cx="8" cy="8" r="2.2"/><path d="M8 1.8v2M8 12.2v2M1.8 8h2M12.2 8h2M3.6 3.6L5 5M11 11l1.4 1.4M3.6 12.4L5 11M11 5l1.4-1.4"/>"#
            }
            Icon::Power => r#"<path d="M8 2.5v5"/><path d="M4.8 4.6a4.6 4.6 0 106.4 0"/>"#,
            Icon::Folder => r#"<path d="M2 4h4l1.5 1.5H14V12.5H2z"/>"#,
            Icon::Wave => r#"<path d="M1.5 8h1.5l1.5-4 2 8 2-6 1.5 4 1-2h3.5"/>"#,
            Icon::Midi => {
                r#"<circle cx="8" cy="8" r="5.5"/><circle class="f" cx="5" cy="8" r=".8"/><circle class="f" cx="11" cy="8" r=".8"/><circle class="f" cx="8" cy="5" r=".8"/><circle class="f" cx="5.9" cy="5.9" r=".8"/><circle class="f" cx="10.1" cy="5.9" r=".8"/>"#
            }
            Icon::Undo => r#"<path d="M5 4L2.5 6.5 5 9"/><path d="M2.5 6.5H10a3.5 3.5 0 010 7H7"/>"#,
            Icon::Redo => r#"<path d="M11 4l2.5 2.5L11 9"/><path d="M13.5 6.5H6a3.5 3.5 0 000 7h3"/>"#,
            Icon::Mic => r#"<rect x="6" y="2" width="4" height="7.5" rx="2"/><path d="M3.5 7.5a4.5 4.5 0 009 0M8 12v2.5"/>"#,
            Icon::Speaker => r#"<path d="M2.5 6h2.5L8.5 3v10L5 10H2.5z"/><path d="M11 5.5a3.5 3.5 0 010 5"/>"#,
            Icon::Capture => r#"<circle cx="8" cy="8" r="5.5"/><path d="M8 5v3.2l2.2 1.4"/>"#,
            Icon::Disk => r#"<rect x="2" y="4.5" width="12" height="7" rx="1.2"/><circle class="f" cx="11" cy="8" r=".9"/>"#,
            Icon::Marker => r#"<path d="M4 2.5v11"/><path d="M4 3h7.5l-2 2.5 2 2.5H4"/>"#,
            Icon::Key => {
                r#"<path d="M6 12V3.5l7-1.5v8.5"/><circle cx="4.5" cy="12" r="1.6"/><circle cx="11.5" cy="10.5" r="1.6"/>"#
            }
            Icon::Load => r#"<path d="M2 12.5a6 6 0 0112 0"/><path d="M8 12.5l3-4.5"/>"#,
            Icon::Plus => r#"<path d="M8 3v10M3 8h10"/>"#,
            Icon::Close => r#"<path d="M4 4l8 8M12 4l-8 8"/>"#,
            Icon::Down => r#"<path d="M4 6l4 4 4-4"/>"#,
            Icon::RightFilled => r#"<path class="f" d="M5.5 3.5L11 8l-5.5 4.5z"/>"#,
            Icon::DownFilled => r#"<path class="f" d="M3.5 5.5L8 11l4.5-5.5z"/>"#,
            Icon::Grip => {
                r#"<circle class="f" cx="6" cy="4" r="1"/><circle class="f" cx="10" cy="4" r="1"/><circle class="f" cx="6" cy="8" r="1"/><circle class="f" cx="10" cy="8" r="1"/><circle class="f" cx="6" cy="12" r="1"/><circle class="f" cx="10" cy="12" r="1"/>"#
            }
            Icon::Tick => r#"<path d="M2.5 8.5l3.5 3.5 7.5-8"/>"#,
            Icon::Path => {
                r#"<circle cx="3.5" cy="8" r="1.5"/><circle cx="12.5" cy="4" r="1.5"/><circle cx="12.5" cy="12" r="1.5"/><path d="M5 8h3l3-3.2M8 8l3 3.2"/>"#
            }
            Icon::Arrangement => {
                r#"<rect x="2" y="2.5" width="8" height="3" rx=".8"/><rect x="2" y="6.5" width="12" height="3" rx=".8"/><rect x="2" y="10.5" width="5" height="3" rx=".8"/>"#
            }
        }
    }
}

/// The side of the grid the icons are drawn on, and their stroke on it.
const GRID: f32 = 16.0;
const STROKE: f32 = 1.5;

/// One shape of an icon, in the grid's points.
#[derive(Clone, Debug, PartialEq)]
enum Prim {
    Path { points: Vec<Pos2>, closed: bool, fill: bool, dashed: bool, opacity: f32 },
    Circle { centre: Pos2, r: f32, fill: bool, opacity: f32 },
    Rect { rect: Rect, rx: f32, fill: bool, opacity: f32 },
}

/// The numbers and letters of a path's `d`, read from the left.
struct Cursor<'a> {
    s: &'a [u8],
    i: usize,
}

impl Cursor<'_> {
    fn skip(&mut self) {
        while self.s.get(self.i).is_some_and(|c| *c == b' ' || *c == b',') {
            self.i += 1;
        }
    }

    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.s.get(self.i).filter(|c| c.is_ascii_alphabetic())?;
        self.i += 1;
        Some(c)
    }

    /// A number: one ends where a second point or a sign begins, as in `1.6-.8`.
    fn number(&mut self) -> f32 {
        self.skip();
        let start = self.i;
        if self.s.get(self.i).is_some_and(|c| *c == b'-' || *c == b'+') {
            self.i += 1;
        }
        let mut point = false;
        while let Some(c) = self.s.get(self.i) {
            match c {
                b'0'..=b'9' => {}
                b'.' if !point => point = true,
                _ => break,
            }
            self.i += 1;
        }
        let text = std::str::from_utf8(&self.s[start..self.i]).unwrap_or_default();
        text.parse().unwrap_or_else(|_| panic!("an icon's path has no number at {start}"))
    }

    /// One of an arc's two flags, which may stand against the next number: `0110`.
    fn flag(&mut self) -> bool {
        self.skip();
        let on = self.s.get(self.i) == Some(&b'1');
        self.i += 1;
        on
    }

    fn pair(&mut self) -> egui::Vec2 {
        vec2(self.number(), self.number())
    }

    fn more(&mut self) -> bool {
        self.skip();
        self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'.' | b'-' | b'+'))
    }
}

/// The points of an elliptical arc from `from` to `to`, as SVG gives one: by its ends.
fn arc(points: &mut Vec<Pos2>, from: Pos2, radii: egui::Vec2, large: bool, sweep: bool, to: Pos2) {
    let (mut rx, mut ry) = (radii.x.abs(), radii.y.abs());
    if rx == 0.0 || ry == 0.0 || from == to {
        return points.push(to);
    }
    let half = (from - to) * 0.5;
    // Radii too small to reach are grown until they do.
    let grow = (half.x * half.x) / (rx * rx) + (half.y * half.y) / (ry * ry);
    if grow > 1.0 {
        (rx, ry) = (rx * grow.sqrt(), ry * grow.sqrt());
    }
    let (num, den) = (rx * rx * ry * ry, rx * rx * half.y * half.y + ry * ry * half.x * half.x);
    let k = ((num - den).max(0.0) / den).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let c = vec2(k * rx * half.y / ry, -k * ry * half.x / rx);
    let centre = from + (to - from) * 0.5 + c;
    let angle = |v: egui::Vec2| (v.y / ry).atan2(v.x / rx);
    let (a0, a1) = (angle(half - c), angle(-half - c));
    let mut sweep_by = a1 - a0;
    if sweep && sweep_by < 0.0 {
        sweep_by += std::f32::consts::TAU;
    } else if !sweep && sweep_by > 0.0 {
        sweep_by -= std::f32::consts::TAU;
    }
    let steps = (sweep_by.abs() / (std::f32::consts::PI / 10.0)).ceil().max(1.0) as usize;
    for n in 1..=steps {
        let a = a0 + sweep_by * n as f32 / steps as f32;
        points.push(centre + vec2(rx * a.cos(), ry * a.sin()));
    }
    *points.last_mut().unwrap() = to;
}

/// The subpaths of a path's `d` as points, each with whether it is closed. The commands
/// the icons use: M, L, H, V, S, A and Z, absolute and relative.
fn flatten(d: &str) -> Vec<(Vec<Pos2>, bool)> {
    let mut cur = Cursor { s: d.as_bytes(), i: 0 };
    let mut paths: Vec<(Vec<Pos2>, bool)> = Vec::new();
    let (mut at, mut start, mut cmd) = (Pos2::ZERO, Pos2::ZERO, b'M');
    // The second control point of the curve before, which a smooth curve mirrors.
    let mut control: Option<Pos2> = None;
    loop {
        match cur.command() {
            Some(c) => cmd = c,
            None if cur.more() && !cmd.eq_ignore_ascii_case(&b'z') => {}
            None => break,
        }
        let base = if cmd.is_ascii_lowercase() { at.to_vec2() } else { egui::Vec2::ZERO };
        let mut smooth = None;
        // A move begins a path with its point; the lines after it each add theirs.
        let line = matches!(cmd.to_ascii_uppercase(), b'L' | b'H' | b'V');
        match cmd.to_ascii_uppercase() {
            b'M' => {
                at = (base + cur.pair()).to_pos2();
                start = at;
                paths.push((vec![at], false));
                // Pairs after the first are lines.
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' => at = (base + cur.pair()).to_pos2(),
            b'H' => at.x = base.x + cur.number(),
            b'V' => at.y = base.y + cur.number(),
            b'Z' => {
                at = start;
                if let Some(path) = paths.last_mut() {
                    path.1 = true;
                }
            }
            b'S' => {
                let (c2, to) = ((base + cur.pair()).to_pos2(), (base + cur.pair()).to_pos2());
                let c1 = control.map_or(at, |c| at + (at - c));
                let Some(path) = paths.last_mut() else { break };
                for n in 1..=8 {
                    let (t, u) = (n as f32 / 8.0, 1.0 - n as f32 / 8.0);
                    let p = at.to_vec2() * (u * u * u)
                        + c1.to_vec2() * (3.0 * u * u * t)
                        + c2.to_vec2() * (3.0 * u * t * t)
                        + to.to_vec2() * (t * t * t);
                    path.0.push(p.to_pos2());
                }
                (at, smooth) = (to, Some(c2));
            }
            b'A' => {
                let radii = cur.pair();
                let _rotation = cur.number();
                let (large, sweep) = (cur.flag(), cur.flag());
                let to = (base + cur.pair()).to_pos2();
                let Some(path) = paths.last_mut() else { break };
                arc(&mut path.0, at, radii, large, sweep, to);
                at = to;
            }
            other => panic!("an icon's path uses {:?}, which is not drawn", other as char),
        }
        if line && let Some(path) = paths.last_mut() {
            path.0.push(at);
        }
        control = smooth;
    }
    paths
}

/// The shapes of an icon's markup: `path`, `circle` and `rect`, filled when of class `f`.
fn parse(markup: &str) -> Vec<Prim> {
    let mut prims = Vec::new();
    for tag in markup.split('<').filter(|tag| !tag.is_empty()) {
        let (name, rest) = tag.split_once(' ').unwrap_or((tag, ""));
        let rest = format!(" {rest}");
        let attr = |key: &str| {
            let from = rest.find(&format!(" {key}=\""))? + key.len() + 3;
            Some(&rest[from..from + rest[from..].find('"')?])
        };
        let num = |key: &str| attr(key).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let fill = attr("class") == Some("f");
        let opacity = attr("opacity").and_then(|v| v.parse().ok()).unwrap_or(1.0);
        match name {
            "path" => {
                let dashed = attr("stroke-dasharray").is_some();
                for (points, closed) in flatten(attr("d").unwrap_or_default()) {
                    prims.push(Prim::Path { points, closed, fill, dashed, opacity });
                }
            }
            "circle" => prims.push(Prim::Circle { centre: pos2(num("cx"), num("cy")), r: num("r"), fill, opacity }),
            "rect" => {
                let rect = Rect::from_min_size(pos2(num("x"), num("y")), vec2(num("width"), num("height")));
                prims.push(Prim::Rect { rect, rx: num("rx"), fill, opacity });
            }
            other => panic!("an icon has a <{other}>, which is not drawn"),
        }
    }
    prims
}

fn prims(icon: Icon) -> &'static [Prim] {
    static PARSED: OnceLock<Vec<Vec<Prim>>> = OnceLock::new();
    &PARSED.get_or_init(|| ALL.iter().map(|icon| parse(icon.markup())).collect())[icon as usize]
}

impl Icon {
    /// Draws the icon `size` points wide and high around `centre`, in `ink`.
    pub(crate) fn draw(self, painter: &egui::Painter, centre: Pos2, size: f32, ink: Color32) {
        let scale = size / GRID;
        let to = |p: Pos2| centre + (p - pos2(GRID * 0.5, GRID * 0.5)) * scale;
        for prim in prims(self) {
            let (Prim::Path { opacity, .. } | Prim::Circle { opacity, .. } | Prim::Rect { opacity, .. }) = prim;
            let ink = if *opacity < 1.0 { ink.gamma_multiply(*opacity) } else { ink };
            let stroke = Stroke::new(STROKE * scale, ink);
            match prim {
                Prim::Path { points, closed, fill, dashed, .. } => {
                    let points: Vec<Pos2> = points.iter().map(|p| to(*p)).collect();
                    if *fill {
                        painter.add(Shape::convex_polygon(points, ink, Stroke::NONE));
                    } else if *dashed {
                        painter.extend(Shape::dashed_line(&points, stroke, 1.5 * scale, 1.5 * scale));
                    } else if *closed {
                        painter.add(Shape::closed_line(points, stroke));
                    } else {
                        painter.add(Shape::line(points, stroke));
                    }
                }
                Prim::Circle { centre, r, fill: true, .. } => _ = painter.circle_filled(to(*centre), r * scale, ink),
                Prim::Circle { centre, r, .. } => _ = painter.circle_stroke(to(*centre), r * scale, stroke),
                Prim::Rect { rect, rx, fill, .. } => {
                    let rect = Rect::from_min_max(to(rect.min), to(rect.max));
                    match fill {
                        true => _ = painter.rect_filled(rect, rx * scale, ink),
                        false => _ = painter.rect_stroke(rect, rx * scale, stroke, StrokeKind::Middle),
                    }
                }
            }
        }
    }
}

/// How a button stands to the pointer. What is on is the caller's to say.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum State {
    Rest,
    Hover,
    Press,
    /// It does not apply now: drawn at a third, and it does not react.
    NotNow,
}

impl State {
    /// The state of a button in `rect` with the pointer at `pointer` and its button `down`.
    pub(crate) fn at(rect: Rect, pointer: Option<Pos2>, down: bool) -> Self {
        match (pointer.is_some_and(|p| rect.contains(p)), down) {
            (false, _) => State::Rest,
            (true, false) => State::Hover,
            (true, true) => State::Press,
        }
    }
}

/// How much is left of a control that does not apply now.
const NOT_NOW: f32 = 0.35;
/// How much of its colour an icon button that is on stands on, at rest and under the pointer.
const ON_TINT: f32 = 0.16;
const ON_TINT_HOVER: f32 = 0.24;

/// What a button is drawn with: what it stands on and the colour of its letter or icon.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Look {
    pub fill: Color32,
    pub ink: Color32,
}

impl Theme {
    /// Black or white, whichever reads on `fill`.
    fn ink_on(&self, fill: Color32) -> Color32 {
        let [r, g, b, _] = fill.to_array();
        let light = (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000 >= 150;
        if light { Color32::from_rgb(0x1b, 0x1d, 0x25) } else { Color32::WHITE }
    }

    fn quiet(&self, state: State, rest: Color32, rest_ink: Color32) -> Look {
        match state {
            State::Rest => Look { fill: rest, ink: rest_ink },
            State::Hover => Look { fill: self.button_hover, ink: self.text },
            State::Press => Look { fill: self.button_press, ink: self.text },
            State::NotNow => Look { fill: rest.gamma_multiply(NOT_NOW), ink: rest_ink.gamma_multiply(NOT_NOW) },
        }
    }

    /// A button with a letter (M, S, R): quiet at rest, a faint letter on a ground that is
    /// barely there, and filled with its own colour, `on`, when it is on.
    pub(crate) fn letter_button(&self, state: State, on: Option<Color32>) -> Look {
        match on {
            Some(fill) if state == State::NotNow => Look { fill: fill.gamma_multiply(NOT_NOW), ink: self.ink_on(fill) },
            Some(fill) => Look { fill, ink: self.ink_on(fill) },
            None => self.quiet(state, self.button, self.faint),
        }
    }

    /// A button with an icon: no ground at rest, and when it is on its colour, `on`, over
    /// a tint of itself.
    pub(crate) fn icon_button(&self, state: State, on: Option<Color32>) -> Look {
        match (on, state) {
            (Some(ink), State::NotNow) => Look { fill: Color32::TRANSPARENT, ink: ink.gamma_multiply(NOT_NOW) },
            (Some(ink), State::Hover | State::Press) => Look { fill: ink.gamma_multiply(ON_TINT_HOVER), ink },
            (Some(ink), State::Rest) => Look { fill: ink.gamma_multiply(ON_TINT), ink },
            (None, state) => self.quiet(state, Color32::TRANSPARENT, self.dim),
        }
    }
}

/// The side of a button with an icon, the corner of one, and the side of its icon.
pub(crate) const ICON_BUTTON: f32 = 24.0;
const ICON_BUTTON_R: f32 = 5.0;

/// A button with an icon in `rect`, painted with `look`: for a bar laid out by hand.
pub(crate) fn icon_button_at(painter: &egui::Painter, rect: Rect, icon: Icon, look: Look) {
    painter.rect_filled(rect, ICON_BUTTON_R, look.fill);
    icon.draw(painter, rect.center(), GRID, look.ink);
}

/// After a rest of the pointer on `rect`, its name, its key and its action. Nothing is said
/// of what lies under the palette or a menu.
pub(crate) fn tooltip(
    ui: &egui::Ui,
    theme: &Theme,
    pointer: &Pointer,
    rect: Rect,
    (name, key, action): (&str, Option<&str>, &str),
) {
    if pointer.over.is_none() {
        return;
    }
    let response = ui.interact(rect, ui.scope_id().with(("tooltip", name)), egui::Sense::hover());
    response.on_hover_ui(|ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(name).color(theme.text).size(12.0));
            if let Some(key) = key {
                ui.label(egui::RichText::new(key).color(theme.dim).monospace().size(11.0));
            }
            if !action.is_empty() {
                ui.label(egui::RichText::new(action).color(theme.faint).monospace().size(10.0));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_parses_and_stays_on_its_grid() {
        for icon in ALL {
            let prims = prims(icon);
            assert!(!prims.is_empty(), "{icon:?} draws nothing");
            for prim in prims {
                let points: Vec<Pos2> = match prim {
                    Prim::Path { points, .. } => points.clone(),
                    Prim::Circle { centre, r, .. } => vec![*centre - vec2(*r, *r), *centre + vec2(*r, *r)],
                    Prim::Rect { rect, .. } => vec![rect.min, rect.max],
                };
                assert!(points.len() >= 2, "{icon:?} has a path of one point");
                for p in points {
                    assert!((0.0..=GRID).contains(&p.x) && (0.0..=GRID).contains(&p.y), "{icon:?} leaves its grid at {p:?}");
                }
            }
        }
    }

    #[test]
    fn a_path_is_read_with_its_relative_lines_arcs_and_smooth_curves() {
        // The Select tool's arrow: seven corners, closed.
        let arrow = flatten("M4.5 2.5v10.5l2.8-2.8 2 4.3 1.6-.8-2-4.2h4z");
        assert_eq!((arrow.len(), arrow[0].0.len(), arrow[0].1), (1, 7, true));
        assert!((arrow[0].0[6] - pos2(12.9, 9.5)).length() < 1e-4, "{:?}", arrow[0].0[6]);
        // Half a circle of radius 5 over the top, its flags written against the next number.
        let half = &flatten("M3 8a5 5 0 0110 0")[0].0;
        assert!((*half.last().unwrap() - pos2(13.0, 8.0)).length() < 1e-4);
        assert!(half.iter().all(|p| ((*p - pos2(8.0, 8.0)).length() - 5.0).abs() < 1e-3 && p.y <= 8.001), "{half:?}");
        // The eye: four smooth curves, closed.
        let eye = flatten("M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z");
        assert_eq!((eye[0].0.len(), eye[0].1), (33, true));
        assert!(eye[0].0.iter().all(|p| (3.4..=12.6).contains(&p.y)));
    }

    #[test]
    fn a_button_that_is_on_is_read_on_its_colour_and_one_that_does_not_apply_is_at_a_third() {
        let theme = crate::theme::builtin("dark").unwrap();
        let rest = theme.letter_button(State::Rest, None);
        assert_eq!((rest.fill, rest.ink), (theme.button, theme.faint));
        assert_eq!(theme.letter_button(State::Hover, None), Look { fill: theme.button_hover, ink: theme.text });
        assert_eq!(theme.letter_button(State::Rest, Some(theme.muted)).ink, Color32::WHITE);
        assert_eq!(theme.letter_button(State::Rest, Some(theme.armed)).ink, Color32::WHITE);
        assert_ne!(theme.letter_button(State::Rest, Some(theme.solo)).ink, Color32::WHITE);
        assert_eq!(theme.icon_button(State::Rest, None), Look { fill: Color32::TRANSPARENT, ink: theme.dim });
        assert_eq!(theme.icon_button(State::Rest, Some(theme.accent)).ink, theme.accent);
        assert_eq!(theme.icon_button(State::NotNow, None).ink, theme.dim.gamma_multiply(NOT_NOW));
    }
}
