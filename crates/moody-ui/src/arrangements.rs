//! Arrangements as the window offers them (O-3, O-4; DESIGN §15): a palette line and a
//! Song menu line per arrangement to play it, the arrangements and sections to choose from
//! where an action asks for one, and the route the engine is given. The arrangements and
//! the actions on them are moody-core's (`arrangements.rs`).

use crate::app::App;
use crate::commands::Entry;
use crate::palette::Choice;
use crate::plugins::keep;
use moody_model::{Arrangement, Leg};
use serde_json::json;

/// The id of the palette line that plays an arrangement: this, then the arrangement's id.
pub(crate) const ARRANGEMENT_LINE: &str = "arrangement:";

/// Minutes and seconds, as a length is said beside a name.
fn length(secs: f64) -> String {
    let secs = secs.round().max(0.0) as u64;
    format!("{}:{:02}", secs / 60, secs % 60)
}

impl App {
    /// The arrangement chosen to play, while it is there.
    pub(crate) fn arrangement(&self) -> Option<&Arrangement> {
        let chosen = self.session.view().arrangement?;
        self.session.project().props.arrangements.iter().find(|a| a.id == chosen)
    }

    /// What the Arrangement window shows: the arrangement that plays, unless another (or
    /// the timeline) was chosen to be shown.
    pub(crate) fn arrangement_on_show(&self) -> Option<moody_model::ArrangementId> {
        let view = self.session.view();
        let shown = view.arrangement_shown.unwrap_or(view.arrangement)?;
        self.session.project().props.arrangements.iter().any(|a| a.id == shown).then_some(shown)
    }

    /// The arrangement the window shows, while it is there.
    pub(crate) fn shown_arrangement(&self) -> Option<&Arrangement> {
        let shown = self.arrangement_on_show()?;
        self.session.project().props.arrangements.iter().find(|a| a.id == shown)
    }

    /// The arrangement shown, as the entry actions name it.
    pub(crate) fn shown_arg(&self) -> String {
        self.arrangement_on_show().map_or(String::new(), |id| id.to_string())
    }

    /// The stretches the arrangement chosen plays; none without one, or with nothing in it.
    pub(crate) fn legs(&self) -> Vec<Leg> {
        self.arrangement().map(|a| a.legs(&self.session.project().props.sections)).unwrap_or_default()
    }

    /// Where playback starts from `cursor` with an arrangement chosen: there, when a
    /// stretch of it holds the place, else at the start of the first.
    pub(crate) fn arrangement_start(&self, cursor: f64) -> Option<f64> {
        let legs = self.legs();
        let first = legs.first()?.start;
        let held = legs.iter().any(|l| cursor >= l.start - 1e-9 && cursor < l.end - 1e-9);
        Some(if held { cursor } else { first })
    }

    /// A line per arrangement of the project, in their order: "Play arrangement “Live”".
    pub(crate) fn arrangement_entries(&self) -> Vec<Entry> {
        let project = self.session.project();
        let list = project.props.arrangements.iter();
        list.map(|a| Entry {
            id: keep(format!("{ARRANGEMENT_LINE}{}", a.id)),
            title: keep(format!("Play arrangement “{}”", a.name)),
            also: "song structure, setlist, order of sections, switch arrangement",
            params: &[],
            enabled: true,
            via: None,
        })
        .collect()
    }

    /// Runs a line of `arrangement_entries`; false when `id` is not one.
    pub(crate) fn choose_arrangement_line(&mut self, id: &str) -> bool {
        let Some(arrangement) = id.strip_prefix(ARRANGEMENT_LINE) else { return false };
        self.act("arrangement.choose", json!({ "arrangement": arrangement }));
        true
    }

    /// What the palette offers for the arrangement an action names, and for the section
    /// that becomes an entry.
    pub(crate) fn arrangement_choices(&self, id: &str, param: &str) -> Option<Vec<Choice>> {
        let project = self.session.project();
        let sections = &project.props.sections;
        match (id.starts_with("arrangement."), param) {
            (true, "arrangement") => {
                let line = |a: &Arrangement| {
                    let played = a.played(sections).len();
                    let note = format!("{played} section{} · {}", if played == 1 { "" } else { "s" }, length(a.secs(sections)));
                    Choice::new(a.name.clone(), a.id.to_string()).noted(&note)
                };
                Some(project.props.arrangements.iter().map(line).collect())
            }
            (true, "section") => {
                let regions = sections.iter().filter(|s| !s.is_marker());
                Some(regions.map(|s| Choice::new(s.name.clone(), s.id.to_string()).noted(&length(s.len))).collect())
            }
            _ => None,
        }
    }

    /// What the bar at the top says of the arrangement that plays: its name, and while it
    /// plays which of its sections it is in, as "Live · 2 of 5".
    pub(crate) fn arrangement_status(&self) -> Option<String> {
        // Round a loop, and while a take is made, the timeline plays as it lies.
        let a = self.arrangement().filter(|_| !self.loop_on() && !self.recording())?;
        let count = a.played(&self.session.project().props.sections).len();
        Some(match self.entry_now.filter(|n| self.playing && *n < count) {
            Some(n) => format!("{} · {} of {count}", a.name, n + 1),
            None => a.name.clone(),
        })
    }

    /// The places of a section among the entries of the arrangement chosen, counted from
    /// 1, as its block in the Sections lane says them ("2·4", and "2×3" for an entry that
    /// plays three times); none while the timeline plays as it lies, and empty for a
    /// section the arrangement leaves out.
    pub(crate) fn entry_places(&self, section: moody_model::SectionId) -> Option<String> {
        let a = self.arrangement()?;
        let place = |(n, e): (usize, &moody_model::Entry)| match e.times {
            1 => (n + 1).to_string(),
            times => format!("{}×{times}", n + 1),
        };
        let places: Vec<String> = a.entries.iter().enumerate().filter(|(_, e)| e.section == section).map(place).collect();
        Some(places.join("·"))
    }
}
