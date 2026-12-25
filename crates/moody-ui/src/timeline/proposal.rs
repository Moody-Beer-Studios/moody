//! The ghost of a proposal (O-6): while a conversation with a proposal not yet applied is
//! open, the lanes show what it would change, as `App::poll_ghost` worked it out on a fork.
//! An item it changes, moves or adds is drawn where it would be, washed and outlined in
//! the accent with a dashed line, its waveform or notes as they would be; one it removes is
//! hatched where it is. Each says so in a tag. Nothing takes the pointer.
//!
//! What one of the agent's jobs made is shown the same way while it waits to be kept, and
//! where one is at work the lanes are striped (`jobs.rs`).

use super::draw::Paint;
use crate::app::App;
use crate::assistant::GhostItem;
use eframe::egui::{Align2, FontId, Mesh, Rect, Shape, Stroke, pos2, vec2};

/// The tags, and how wide a ghost must be to have one.
pub(crate) const PROPOSED: &str = "proposed";
pub(crate) const REMOVED: &str = "removed";
const TAG_ROOM: f32 = 64.0;

impl App {
    /// The rect a ghost's item would be drawn in, as an item is: in its track's own row, or
    /// in its lane's row while the lanes are shown. None for a track not drawn.
    fn ghost_rect(&self, d: &Paint, g: &GhostItem) -> Option<Rect> {
        let lanes = d.f.lanes;
        let at = d.f.rows.iter().position(|(id, _)| *id == g.track)?;
        let place = d.geometry.get(at)?;
        let top = lanes.top() + place.top - self.scroll_y;
        let (y0, y1) = match place.lanes.iter().position(|l| *l == g.lane) {
            Some(k) => {
                let y = top + place.lane_top(k) - place.top;
                (y, y + place.lane_h(k))
            }
            None => {
                let drop = self.session.project().track(g.track).map_or(0.0, super::own_drop);
                (top + drop, top + place.h)
            }
        };
        let (x0, x1) = (d.to_x(g.item.start), d.to_x(g.item.end()));
        Some(Rect::from_min_max(pos2(x0, y0 + 2.0), pos2(x1 - 1.0, y1 - 3.0)))
    }

    /// Over the items and under the playhead.
    pub(super) fn draw_proposal_ghost(&self, d: &Paint) {
        self.draw_jobs_at_work(d);
        let Some(ghost) = &self.assistant.ghost else { return };
        let (t_left, t_right) = d.times();
        let accent = self.theme.accent;
        let mut mesh = Mesh::default();
        let mut tags = Vec::new();
        for g in ghost.items.iter().filter(|g| g.item.end() > t_left && g.item.start < t_right) {
            let Some(r) = self.ghost_rect(d, g) else { continue };
            if !r.intersects(d.f.lanes) {
                continue;
            }
            if g.gone {
                crate::mediapanel::hatch(&d.lane_clip, r.shrink(1.0), accent.gamma_multiply(0.45));
            } else {
                d.lane_clip.rect_filled(r, 4.0, accent.gamma_multiply(0.12));
                let span = (r.left().max(d.f.lanes.left()).floor(), r.right().min(d.f.lanes.right()));
                self.draw_wave(&mut mesh, &g.item, r, span, accent.gamma_multiply(0.6));
            }
            let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            d.lane_clip.extend(Shape::dashed_line(&corners, Stroke::new(1.0, accent), 4.0, 3.0));
            if r.width() >= TAG_ROOM && r.height() >= 16.0 {
                tags.push((r, if g.gone { REMOVED } else { ghost.tag.as_str() }));
            }
        }
        d.lane_clip.add(Shape::mesh(mesh));
        // The tags over the waveforms, at the ghost's top right, on the lane's colour.
        let font = FontId::proportional(10.0);
        for (r, tag) in tags {
            let clip = d.lane_clip.with_clip_rect(r.intersect(d.f.lanes));
            let at = pos2(r.right().min(d.f.lanes.right()) - 5.0, r.top() + 3.0);
            let room = (r.right().min(d.f.lanes.right()) - r.left().max(d.f.lanes.left()) - 10.0).max(0.0);
            let galley = crate::scroll::fitted(&clip, tag, font.clone(), accent, room);
            let back = Rect::from_min_size(at - vec2(galley.size().x, 0.0), galley.size()).expand2(vec2(3.0, 1.0));
            clip.rect_filled(back, 3.0, self.theme.lane);
            clip.text(at, Align2::RIGHT_TOP, galley.text(), font.clone(), accent);
        }
    }

    /// Where jobs are at work: the bars of the track each is about, striped.
    fn draw_jobs_at_work(&self, d: &Paint) {
        let accent = self.theme.accent;
        let tempo = &self.session.project().props.tempo;
        for job in self.agent.jobs.iter().filter(|j| j.is == crate::jobs::JobIs::AtWork) {
            let (Some(track), Some((from, to))) = (job.track, job.bars) else { continue };
            let Some(at) = d.f.rows.iter().position(|(id, _)| *id == track) else { continue };
            let Some(place) = d.geometry.get(at) else { continue };
            let lanes = d.f.lanes;
            let top = lanes.top() + place.top - self.scroll_y;
            let x = |bar: u32| d.to_x(tempo.bar_start_secs(bar));
            let r = Rect::from_min_max(pos2(x(from), top + 2.0), pos2(x(to) - 1.0, top + place.h - 3.0));
            if !r.intersects(lanes) {
                continue;
            }
            crate::mediapanel::stripes(&d.lane_clip, r, accent.gamma_multiply(0.2), 6.0, 16.0);
            let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            d.lane_clip.extend(Shape::dashed_line(&corners, Stroke::new(1.0, accent), 4.0, 3.0));
        }
    }
}
