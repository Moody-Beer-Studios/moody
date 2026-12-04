//! The Listen tool (the design page's `items`): a press in the lanes plays from the pointer,
//! the track under it alone (the whole mix with ⇧), until it is let go; then the transport
//! is as it was. Dragging sideways starts it again from the pointer.

use super::Frame;
use crate::app::App;
use crate::gestures::{Kind, LISTEN, lanes};
use eframe::egui::Pos2;
use moody_model::{Project, Track, TrackId};

/// How far the pointer goes before the listening starts again from it.
const RESTART_AFTER: f32 = 4.0;

/// A press of the Listen tool, held.
pub(crate) struct Listen {
    /// The track heard alone, or the whole mix.
    pub track: Option<TrackId>,
    /// Where the playhead was, and whether it played.
    cursor: f64,
    playing: bool,
    /// Where it last started from, and whether it moved since the press.
    at: Pos2,
    moved: bool,
}

impl App {
    /// A press in the lanes with the Listen tool: plays from the pointer at once.
    pub(super) fn press_listen(&mut self, f: &Frame, p: Pos2) -> bool {
        if self.tool != LISTEN || !f.lanes.contains(p) {
            return false;
        }
        let track = f.track_at(self, p);
        if track.is_none() && !f.mods.shift {
            return false;
        }
        self.press_on(lanes::LISTENED);
        self.start_listen(f, p, track.filter(|_| !f.mods.shift));
        true
    }

    /// Plays from under `p` until let go: `track` alone, or the whole mix.
    pub(super) fn start_listen(&mut self, f: &Frame, p: Pos2, track: Option<TrackId>) {
        let (cursor, playing) = (self.cursor(), self.playing());
        self.listen = Some(Listen { track, cursor, playing, at: p, moved: false });
        self.listen_from(f, p);
        if !self.playing() {
            self.toggle_play();
        }
    }

    /// Plays from under `p`, snapped as the playhead is.
    fn listen_from(&mut self, f: &Frame, p: Pos2) {
        let at = self.place_near(self.time_of(f.lanes, p.x), f.snap, &self.snap_points(false, false)).max(0.0);
        self.session.view_mut().cursor = at;
        self.seek(at);
    }

    /// A drag while held: it starts again from the pointer once it has gone far enough.
    pub(super) fn drag_listen(&mut self, f: &Frame, p: Pos2) {
        let Some(listen) = &mut self.listen else { return };
        if (p.x - listen.at.x).abs() < RESTART_AFTER {
            return;
        }
        (listen.at, listen.moved) = (p, true);
        self.listen_from(f, p);
    }

    /// Let go: the transport goes back to where it was, stopped or playing.
    pub(super) fn release_listen(&mut self) {
        let Some(listen) = self.listen.take() else { return };
        self.does(if listen.moved { Kind::Drag } else { Kind::Click });
        if !listen.playing && self.playing() {
            self.stop(false);
        }
        self.session.view_mut().cursor = listen.cursor;
        self.seek(listen.cursor);
    }

    /// The track the Listen tool holds alone, if it holds one.
    pub fn listening(&self) -> Option<Option<TrackId>> {
        self.listen.as_ref().map(|l| l.track)
    }
}

/// `project` as the engine hears it while `track` is listened to: that track alone soloed.
pub(crate) fn heard_alone(mut project: Project, track: TrackId) -> Project {
    fn walk(tracks: &mut [Track], track: TrackId) {
        for t in tracks {
            t.props.solo = t.id == track;
            walk(&mut t.children, track);
        }
    }
    walk(&mut project.tracks, track);
    project
}
