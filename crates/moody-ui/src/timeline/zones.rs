//! What is under the pointer in the lanes: the smart zones of an item or comp, the
//! crossfades, and what the frame finds there before (`Hits`) and after (`Pointed`) the
//! input.

use super::{Frame, Hits, Pointed, Press};
use crate::app::{App, ERASE, GLUE, MUTE, SELECT, SPLIT, STRETCH};
use eframe::egui::{Pos2, Rect, pos2};
use moody_model::{ClickPattern, Comp, Crossfade, Item, ItemId, TrackId};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Zone {
    Body,
    TrimL,
    TrimR,
    FadeIn,
    FadeOut,
    Gain,
}

/// Items lower than this have no fade handles: they would be all corner. Trim and gain stay.
pub(super) const FADES_MIN_H: f32 = 24.0;

/// How much the fade and gain handles shrink on an item of height `h`: not at all from
/// 40 points up, which is what a track's own row has, and to 0.6 on a low take row.
fn zone_scale(h: f32) -> f32 {
    (h / 40.0).clamp(0.6, 1.0)
}

/// Which smart zone of an item a point is in; `x`, `y` are from the item's top-left, `w`
/// is its width and `h` its height. Zones give way when the item is too small: gain first
/// when narrow, fades when low. One test for the rows of tracks and of takes alike.
pub(crate) fn zone_at(x: f32, y: f32, w: f32, h: f32) -> Zone {
    if w < 24.0 {
        return Zone::Body;
    }
    let s = zone_scale(h);
    let fades = h >= FADES_MIN_H;
    if fades && y < 12.0 * s && x < 14.0 * s {
        Zone::FadeIn
    } else if fades && y < 12.0 * s && x > w - 14.0 * s {
        Zone::FadeOut
    } else if x < 6.0 {
        Zone::TrimL
    } else if x > w - 6.0 {
        Zone::TrimR
    } else if w > 60.0 && y < 9.0 * s && (x - w * 0.5).abs() < w * 0.2 {
        Zone::Gain
    } else {
        Zone::Body
    }
}

/// How far from a fade's handle a press still takes hold of it, points.
pub(super) const HANDLE_R: f32 = 6.0;

/// `zone_at`, with the handles of the fades an item has: `fade_in` and `fade_out` are their
/// lengths in points. A handle sits at the top, where its fade ends, and takes hold of
/// the fade before the trim and gain zones do; the corner still does when a fade has no
/// length, or the handle is somewhere else.
pub(crate) fn zone_with_fades(x: f32, y: f32, w: f32, h: f32, fade_in: f32, fade_out: f32) -> Zone {
    if w >= 24.0 && h >= FADES_MIN_H && y < 12.0 * zone_scale(h) {
        if fade_in > 0.0 && (x - fade_in).abs() <= HANDLE_R {
            return Zone::FadeIn;
        }
        if fade_out > 0.0 && (x - (w - fade_out)).abs() <= HANDLE_R {
            return Zone::FadeOut;
        }
    }
    zone_at(x, y, w, h)
}

/// Where a zone is on an item drawn in `r`, as `zone_at` finds it: what lights up under
/// the pointer.
pub(crate) fn zone_rect(zone: Zone, r: Rect) -> Option<Rect> {
    let (x0, x1, y0, y1, w) = (r.left(), r.right(), r.top(), r.bottom(), r.width());
    let s = zone_scale(r.height());
    match zone {
        Zone::Body => None,
        Zone::TrimL => Some(Rect::from_min_max(pos2(x0, y0), pos2(x0 + 6.0, y1))),
        Zone::TrimR => Some(Rect::from_min_max(pos2(x1 - 6.0, y0), pos2(x1, y1))),
        Zone::FadeIn => Some(Rect::from_min_max(pos2(x0, y0), pos2(x0 + 14.0 * s, y0 + 12.0 * s))),
        Zone::FadeOut => Some(Rect::from_min_max(pos2(x1 - 14.0 * s, y0), pos2(x1, y0 + 12.0 * s))),
        Zone::Gain => Some(Rect::from_min_max(pos2(x0 + w * 0.3, y0), pos2(x0 + w * 0.7, y0 + 9.0 * s))),
    }
}

/// Where on a crossfade a press landed: an edge trims one item, the body slides both.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum XZone {
    /// The start of the later item.
    EdgeL,
    /// The end of the earlier item.
    EdgeR,
    Body,
}

pub(super) struct Hit {
    pub(super) item: ItemId,
    pub(super) zone: Zone,
}

/// A comp under the pointer, and the zone of it the pointer is in.
pub(crate) struct CompHit {
    pub(crate) comp: Comp,
    pub(super) zone: Zone,
}

/// A comp as an item, for the gestures and handles items have: its span, level and
/// fades. It plays nothing itself.
pub(super) fn comp_item(comp: &Comp) -> Item {
    let mut item = Item::click(ClickPattern::default(), comp.start, comp.len());
    (item.gain_db, item.fade_in, item.fade_out) = (comp.gain_db, comp.fade_in, comp.fade_out);
    item
}

impl App {
    /// The item of a track's own row under `p`, with any tool.
    pub(crate) fn item_hit(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<ItemId> {
        self.hit(lanes, p, rows).map(|hit| hit.item)
    }

    fn hit(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<Hit> {
        if !lanes.contains(p) {
            return None;
        }
        let y = p.y - lanes.top() + self.scroll_y;
        // Items are worked on in a track's own row. With takes, that row shows what the
        // comp plays, and a comp is worked on as a whole over all of its length
        // (`comp_hit`), also where the main lane is heard through it. Outside the comps
        // an item of the main lane is still an ordinary item where it is heard.
        let row = self.spot(y).filter(|spot| spot.lane.is_none())?.row;
        let track = self.session.project().track(rows.get(row)?.0)?;
        let (top, h) = self.track_rows().get(row).map(|r| (r.top, r.h))?;
        let t = self.time_of(lanes, p.x);
        let main = track.lanes[0].id;
        let in_comp = track.comps.iter().any(|c| t >= c.start && t < c.end);
        if track.has_takes() && (in_comp || !track.regions().iter().any(|r| r.lane == main && t >= r.start && t < r.end)) {
            return None;
        }
        // The last one drawn is on top.
        let item = track.lanes[0].items.iter().rfind(|it| t >= it.start && t < it.end())?;
        let x = ((t - item.start) * self.pps) as f32;
        let (fade_in, fade_out) = ((item.fade_in.len * self.pps) as f32, (item.fade_out.len * self.pps) as f32);
        let zone = zone_with_fades(x, y - top - 2.0, (item.len * self.pps) as f32, h - 5.0, fade_in, fade_out);
        Some(Hit { item: item.id, zone })
    }

    /// The comp under `p` in the own row of a track with takes, and its zone there: its
    /// edges trim the takes at that edge (`comp.trim`).
    pub(crate) fn comp_hit(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<CompHit> {
        if !lanes.contains(p) {
            return None;
        }
        let y = p.y - lanes.top() + self.scroll_y;
        let row = self.spot(y).filter(|spot| spot.lane.is_none())?.row;
        let track = self.session.project().track(rows.get(row)?.0).filter(|track| track.has_takes())?;
        let (top, h) = self.track_rows().get(row).map(|r| (r.top, r.h))?;
        let t = self.time_of(lanes, p.x);
        let comp = track.comps.iter().rfind(|c| t >= c.start && t < c.end)?.clone();
        let x = ((t - comp.start) * self.pps) as f32;
        let (fade_in, fade_out) = ((comp.fade_in.len * self.pps) as f32, (comp.fade_out.len * self.pps) as f32);
        let zone = zone_with_fades(x, y - top - 2.0, (comp.len() * self.pps) as f32, h - 5.0, fade_in, fade_out);
        // A comp of MIDI takes has no fades: its corners are its body.
        let zone = match zone {
            Zone::FadeIn | Zone::FadeOut if moody_core::midi_comp(track, &comp) => Zone::Body,
            zone => zone,
        };
        Some(CompHit { comp, zone })
    }

    /// The crossfade under `p`, and where on it: the overlap of two items on the main lane
    /// of a track without takes. It takes precedence over the items' own zones.
    pub(crate) fn crossfade_at(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<(Crossfade, XZone)> {
        if !lanes.contains(p) {
            return None;
        }
        let row = self.spot(p.y - lanes.top() + self.scroll_y).filter(|spot| spot.lane.is_none())?.row;
        let track = self.session.project().track(rows.get(row)?.0).filter(|track| !track.has_takes())?;
        let x = |t: f64| self.x_of(lanes, t);
        track.main_lane().crossfades().into_iter().find_map(|c| {
            let (x0, x1) = (x(c.start), x(c.end).max(x(c.start) + 2.0));
            if p.x < x0 - 3.0 || p.x > x1 + 3.0 {
                return None;
            }
            let (near0, near1) = ((p.x - x0).abs(), (p.x - x1).abs());
            let zone = match (near0 <= 3.0 && near0 <= near1, near1 <= 3.0) {
                (true, _) => XZone::EdgeL,
                (_, true) => XZone::EdgeR,
                _ => XZone::Body,
            };
            Some((c, zone))
        })
    }

    /// What is under the pointer before the press, which the press, the cursor and the
    /// drawing all read. A crossfade and a comp boundary already win over the item here.
    pub(super) fn hits(&self, f: &Frame) -> Hits {
        let (lanes, rows, over) = (f.lanes, &f.rows, f.over);
        let xhit = over.and_then(|p| self.crossfade_at(lanes, p, rows));
        // A comp boundary's handle wins over the item and the comp it is on.
        let on_boundary = over.is_some_and(|p| self.tool == SELECT && self.boundary_at(p, lanes).is_some());
        let hit = over
            .filter(|_| !on_boundary)
            .and_then(|p| self.hit(lanes, p, rows))
            .filter(|_| xhit.is_none() || self.tool != SELECT);
        let comp_hit = over.filter(|_| self.tool == SELECT && !on_boundary).and_then(|p| self.comp_hit(lanes, p, rows));
        // The other tools work on what is under them in a lane row as on any item, and on
        // the comp in the top row as a whole.
        let tooled = [SPLIT, GLUE, ERASE, MUTE].contains(&self.tool);
        // The Stretch tool too, on the take under it: a take is warped in its own row.
        let hit = hit.or_else(|| {
            let (item, _) = over.filter(|_| tooled || self.tool == STRETCH).and_then(|p| self.lane_hit(p, lanes))?;
            Some(Hit { item, zone: Zone::Body })
        });
        let comp_tooled = over.filter(|_| tooled && hit.is_none()).and_then(|p| self.comp_hit(lanes, p, rows));
        Hits { crossfade: xhit, item: hit, comp: comp_hit, comp_tooled }
    }

    /// What the pointer is on once the input has been handled.
    pub(super) fn pointed(&self, f: &Frame) -> Pointed {
        let x_zone = match &self.press {
            Press::Crossfade { zone, .. } => Some(*zone),
            _ => f.hits.crossfade.filter(|_| self.tool == SELECT).map(|(_, zone)| zone),
        };
        let dragged_zone = match &self.press {
            Press::Item { zone, .. } | Press::Comp { zone, .. } => Some(*zone),
            _ => None,
        };
        let lane_zone = f.over.filter(|_| self.tool == SELECT).and_then(|p| self.lane_zone_at(p, f.lanes));
        let lane_edge = lane_zone.map(|(_, zone)| zone);
        let active_zone = dragged_zone
            .or(f.hits.item.as_ref().filter(|_| self.tool == SELECT).map(|h| h.zone))
            .or(f.hits.comp.as_ref().map(|h| h.zone))
            .or(lane_edge);
        Pointed { x_zone, dragged_zone, lane_zone, active_zone }
    }
}
