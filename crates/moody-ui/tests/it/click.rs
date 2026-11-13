//! The Click panel (M-5): the bars of the selected click region, a drag in a bar setting
//! its clicks in one undo step, a bar's own split, a double click giving it back to the
//! region, and the region's sound and split. Nothing plays and no device is opened.

use crate::rig::*;
use eframe::egui::{Pos2, pos2};
use moody_model::ClickSound;
use moody_ui::ClickLayout;

impl Rig {
    /// A window with one track and a click track above it, the Click panel open on the
    /// click's region.
    fn for_click(test: &str) -> Rig {
        let mut rig = Rig::open(test, vec![wav(&format!("{test}.wav"))]);
        rig.app.run_menu("click.toggle");
        rig.app.run_menu("click.panel");
        rig.frame(vec![], NONE);
        assert!(rig.app.click_shown());
        rig
    }

    fn click_panel(&self) -> ClickLayout {
        self.app.click_layout().expect("the Click panel is not shown")
    }

    /// The pattern of the click region.
    fn pattern(&self) -> moody_model::ClickPattern {
        self.items(0)[0].click_pattern().unwrap().clone()
    }

    /// A point in click `n` of `bar` (from 0), `up` of the way up its column.
    fn click_cell(&self, bar: u32, n: usize, up: f32) -> Pos2 {
        let c = self.click_panel().bar(bar).expect("the bar is not shown").cells[n];
        pos2(c.center().x, c.bottom() - c.height() * up)
    }
}

#[test]
fn the_click_panel_shows_the_bars_of_the_click_region_and_a_drag_sets_a_bar_in_one_undo_step() {
    let mut rig = Rig::for_click("click-panel");
    let panel = rig.click_panel();
    let texts = rig.texts_in(panel.strip);
    assert_eq!(&texts[..4], ["1", "4/4", "2", "3"], "{texts:?}");
    assert_eq!(panel.bar(0).unwrap().levels, [1.0, 0.6, 0.6, 0.6]);

    // A drag low across the second bar silences what it passes; the first click stays.
    let steps = rig.app.session().undo_title().map(str::to_string);
    rig.press(rig.click_cell(1, 1, 0.05), NONE);
    rig.move_to(rig.click_cell(1, 2, 0.05), NONE);
    rig.move_to(rig.click_cell(1, 3, 0.9), NONE);
    rig.release(rig.click_cell(1, 3, 0.9), NONE);
    assert_eq!(rig.click_panel().bar(1).unwrap().levels, [1.0, 0.0, 0.0, 1.0], "the last one up high: an accent");
    assert_eq!(rig.undo_title().as_deref(), Some("Set the click of a bar"));
    rig.app.session_mut().undo();
    assert_eq!(rig.app.session().undo_title().map(str::to_string), steps, "the drag was one step");
    rig.app.session_mut().redo();

    // ⌘ sets any level, not only the four steps.
    rig.drag(rig.click_cell(0, 2, 0.42), rig.click_cell(0, 2, 0.42), CMD);
    assert_eq!(rig.click_panel().bar(0).unwrap().levels[2], 0.4);

    // Its own split: eighths in the third bar.
    let two = rig.click_panel().bar(2).unwrap().splits[1].1.center();
    rig.click(two, NONE);
    assert_eq!(rig.click_panel().bar(2).unwrap().levels.len(), 8);
    assert_eq!(rig.pattern().bars.iter().map(|b| b.bar).collect::<Vec<_>>(), [0, 1, 2]);

    // A double click on its number gives a bar back to the region; a click moves the
    // playhead there.
    let head = rig.click_panel().bar(1).unwrap().head.center();
    rig.click(head, NONE);
    assert_eq!(rig.cursor(), 2.0);
    rig.click(head, NONE);
    assert_eq!(rig.pattern().bars.iter().map(|b| b.bar).collect::<Vec<_>>(), [0, 2]);
    assert_eq!(rig.click_panel().bar(1).unwrap().levels, [1.0, 0.6, 0.6, 0.6]);

    // The region's own sound and split, bars of their own kept.
    let rim = rig.click_panel().sounds.iter().find(|(s, _)| *s == ClickSound::Rim).unwrap().1.center();
    rig.click(rim, NONE);
    let three = rig.click_panel().splits[2].1.center();
    rig.click(three, NONE);
    let pattern = rig.pattern();
    assert_eq!((pattern.sound, pattern.subdivision, pattern.bars.len()), (ClickSound::Rim, 3, 2));
    assert_eq!(rig.click_panel().bar(3).unwrap().levels.len(), 12);
    // An own bar is outlined and its number in the accent; the panel says what it does.
    assert!(rig.texts_in(rig.click_panel().zone).iter().any(|t| t.starts_with("Drag in a bar")));
}

#[test]
fn without_a_click_the_panel_says_how_to_get_one() {
    let mut rig = Rig::new("click-none");
    rig.app.run_menu("click.panel");
    rig.frame(vec![], NONE);
    assert!(rig.click_panel().bars.is_empty());
    assert!(rig.shows("There is no click yet: C adds a click track"));
}
