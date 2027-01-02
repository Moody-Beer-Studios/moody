//! What a recording says of what went wrong with it (GitHub issue 430), on the simulated device:
//! 120 BPM in 4/4, a bar every two seconds.

use super::*;

/// Records on the first track from bar 3 for four seconds, `during` in the middle of them, and
/// returns what the status line says.
fn record(rig: &mut Rig, during: impl FnOnce(&mut Rig)) -> String {
    rig.app.session_mut().view_mut().cursor = 4.0;
    rig.frame(vec![], NONE);
    rig.key(Key::R, NONE);
    assert!(rig.app.recording(), "{}", rig.app.message());
    rig.wait(0.5);
    rig.wait(2.0);
    during(rig);
    rig.wait(0.5);
    rig.wait(1.0);
    rig.key(Key::R, NONE);
    rig.wait(0.02);
    assert!(!rig.app.recording());
    rig.app.message().to_string()
}

fn armed(name: &str) -> Rig {
    let drive = Some(moody_engine::Drive::Stepped);
    let settings = Some("pre_roll_bars = 0\npost_roll = 0\n");
    let mut rig = Rig::open_on(name, vec![flat(&format!("{name}.wav"), 0.1)], None, settings, drive);
    rig.arm(0, 1);
    rig.wait(0.5);
    rig
}

#[test]
fn a_clean_take_says_its_level_and_that_the_devices_reported_the_round_trip() {
    let mut rig = armed("trouble-none");
    let said = record(&mut rig, |_| {});
    assert!(said.starts_with("peak -6.") && said.ends_with(" dB · round trip 12.0 ms, as the devices report"), "{said}");
}

#[test]
fn a_take_that_clipped_says_how_often_and_where_first() {
    let mut rig = armed("trouble-clip");
    let said = record(&mut rig, |rig| {
        rig.app.simulate_input_level(4.0);
        rig.wait(0.5);
        rig.app.simulate_input_level(1.0);
    });
    assert!(said.starts_with("clipped at bar 4 · peak 0.0 dB"), "{said}");
}

#[test]
fn a_dropout_of_the_input_says_where_and_what_comes_after_it_keeps_its_place() {
    let mut rig = armed("trouble-input");
    let said = record(&mut rig, |rig| rig.app.simulate_input_xrun());
    assert!(said.starts_with("the input dropped out at bar 4 · peak"), "{said}");
    let take = rig.items(0).last().unwrap().clone();
    assert!((take.start - 4.0).abs() < 1e-6, "{take:?}");
}

#[test]
fn a_dropout_of_the_playback_is_told_apart_from_one_of_the_input() {
    let mut rig = armed("trouble-output");
    let said = record(&mut rig, |rig| rig.app.simulate_xrun());
    assert!(said.starts_with("playback dropped out at bar 4 · peak"), "{said}");
    // The next take has none of its own.
    let said = record(&mut rig, |_| {});
    assert!(said.starts_with("peak"), "{said}");
}

#[test]
fn an_input_that_goes_away_while_recording_still_says_where_the_take_clipped() {
    let mut rig = armed("trouble-gone");
    let mut gone = String::new();
    rig.app.session_mut().view_mut().cursor = 4.0;
    rig.frame(vec![], NONE);
    rig.app.simulate_input_level(4.0);
    rig.key(Key::R, NONE);
    rig.wait(0.3);
    rig.app.run_menu("sim.unplug_input");
    rig.wait(0.1);
    gone.push_str(rig.app.message());
    assert!(gone.starts_with("the audio input went away; the recording so far was kept · clipped at bar 3"), "{gone}");
}

/// The ticks on the upper edges of the takes in row `row`, left to right: their middles. Each is
/// drawn as a tall red piece with a wide one over it.
fn ticks(rig: &Rig, row: usize) -> Vec<f32> {
    ticks_in(rig, rig.row_rect(row))
}

fn ticks_in(rig: &Rig, rect: egui::Rect) -> Vec<f32> {
    ticks_of(rig, rect, "armed")
}

/// The grey ones, where a place is touched up.
fn grey(rig: &Rig) -> usize {
    ticks_of(rig, rig.row_rect(0), "faint").len()
}

fn ticks_of(rig: &Rig, rect: egui::Rect, ink: &str) -> Vec<f32> {
    let red = egui::Color32::from_hex(&rig.app.theme_token(ink).unwrap()).unwrap();
    let mut out = Vec::new();
    for clipped in &rig.output.shapes {
        let egui::Shape::Mesh(mesh) = &clipped.shape else { continue };
        for quad in mesh.vertices.windows(4).filter(|q| q.iter().all(|v| v.color == red)) {
            let r = egui::Rect::from_points(&quad.iter().map(|v| v.pos).collect::<Vec<_>>());
            let tall = (r.width() - 3.0).abs() < 0.01 && (r.height() - 4.0).abs() < 0.01;
            if tall && rect.contains(r.center()) {
                out.push(r.center().x);
            }
        }
    }
    out.sort_by(f32::total_cmp);
    out.dedup();
    out
}

fn count(rig: &Rig) -> Vec<String> {
    rig.app.layout().status_piece("trouble").map(|r| rig.texts_in(r)).unwrap_or_default()
}

#[test]
fn a_clip_is_marked_and_counted_while_it_still_records_and_stays_on_the_take() {
    let mut rig = armed("trouble-live");
    rig.app.session_mut().view_mut().cursor = 4.0;
    rig.frame(vec![], NONE);
    rig.key(Key::R, NONE);
    rig.wait(1.0);
    assert!(ticks(&rig, 0).is_empty() && count(&rig).is_empty());
    rig.app.simulate_input_level(4.0);
    rig.wait(0.1);
    rig.app.simulate_input_level(1.0);
    rig.wait(0.5);
    let live = ticks(&rig, 0);
    assert!(!live.is_empty(), "marked as it happens");
    assert_eq!(count(&rig), ["1"]);
    let x = rig.at(5.0, 0, 0.5).x;
    assert!((live[0] - x).abs() < 12.0, "{live:?} near {x}");
    rig.key(Key::R, NONE);
    rig.wait(0.02);
    assert!(!rig.app.recording());
    assert!((ticks(&rig, 0)[0] - live[0]).abs() < 2.0, "while its file is read: {:?} {live:?}", ticks(&rig, 0));
    rig.media_done();
    rig.frame(vec![], NONE);
    assert!((ticks(&rig, 0)[0] - live[0]).abs() < 2.0, "where it was: {:?} {live:?}", ticks(&rig, 0));
    assert_eq!(count(&rig), ["1"]);
    let flaws = &rig.app.session().project().flaws;
    assert_eq!(flaws.keys().copied().collect::<Vec<_>>(), [rig.items(0).last().unwrap().source().unwrap()]);
}

#[test]
fn the_list_says_what_happened_shows_a_place_and_clears_the_marks_in_one_step() {
    let mut rig = armed("trouble-list");
    record(&mut rig, |rig| {
        rig.app.simulate_input_level(4.0);
        rig.wait(0.1);
        rig.app.simulate_input_level(1.0);
        rig.wait(0.4);
        rig.app.simulate_input_xrun();
        rig.wait(0.3);
        rig.app.simulate_xrun();
    });
    rig.media_done();
    rig.frame(vec![], NONE);
    assert_eq!(count(&rig), ["3"]);
    let piece = rig.app.layout().status_piece("trouble").unwrap().center();
    rig.click(piece, NONE);
    rig.frame(vec![], NONE);
    let card = rig.app.trouble_card().unwrap().clone();
    let said = rig.texts_in(card.rect).join(" | ");
    for words in ["ARMED", "clipped", "12.0 ms", "as the devices report, not measured", "Clipped", "The input dropped out"] {
        assert!(said.contains(words), "{words}: {said}");
    }
    assert!(said.contains("silence, 5 ms") && said.contains("the take is whole"), "{said}");

    // A place out of sight comes into view.
    rig.app.session_mut().view_mut().cursor = 0.0;
    rig.click(card.places[1].center(), NONE);
    rig.frame(vec![], NONE);
    assert!(rig.app.trouble_card().is_some(), "the list stays");

    rig.click(card.clear.unwrap().center(), NONE);
    rig.frame(vec![], NONE);
    assert!(ticks(&rig, 0).is_empty() && count(&rig).is_empty());
    assert_eq!(rig.undo_title().as_deref(), Some("Clear the marks"));
    rig.click(piece, NONE);
    rig.frame(vec![], NONE);
    assert!(rig.app.trouble_card().is_none(), "the piece folds it");
    rig.key(Key::Z, CMD);
    rig.frame(vec![], NONE);
    assert_eq!(count(&rig), ["3"]);
    assert!(!ticks(&rig, 0).is_empty());
}

#[test]
fn the_marks_show_on_a_take_that_does_not_play_too() {
    let mut rig = armed("trouble-lanes");
    record(&mut rig, |rig| {
        rig.app.simulate_input_level(4.0);
        rig.wait(0.1);
        rig.app.simulate_input_level(1.0);
    });
    record(&mut rig, |_| {});
    rig.media_done();
    rig.frame(vec![], NONE);
    assert!(count(&rig).is_empty(), "the last one is clean");
    assert!(ticks(&rig, 0).is_empty(), "and plays");
    rig.app.run_menu("lanes.toggle");
    rig.frame(vec![], NONE);
    let lanes: Vec<Vec<bool>> = rig.tracks()[0].lanes.iter().map(|l| l.items.iter().map(|i| i.mute).collect()).collect();
    let all = ticks_in(&rig, egui::Rect::EVERYTHING);
    assert!(!all.is_empty(), "{lanes:?}");
}

#[test]
fn a_right_click_on_a_marked_take_offers_to_clear_it_and_on_another_does_not() {
    let mut rig = armed("trouble-menu");
    record(&mut rig, |rig| {
        rig.app.simulate_input_level(4.0);
        rig.wait(0.1);
        rig.app.simulate_input_level(1.0);
    });
    rig.media_done();
    rig.right_click(rig.at(5.0, 0, 0.7), NONE);
    assert!(rig.menu_ids().contains(&"item.clear_marks"));
    rig.click(rig.menu_row("Clear the marks"), NONE);
    rig.frame(vec![], NONE);
    assert!(ticks(&rig, 0).is_empty());
    rig.right_click(rig.at(5.0, 0, 0.7), NONE);
    assert!(!rig.menu_ids().contains(&"item.clear_marks"));
}

#[test]
fn a_place_chosen_in_the_list_is_brought_into_view() {
    let mut rig = armed("trouble-view");
    record(&mut rig, |rig| {
        rig.app.simulate_input_level(4.0);
        rig.wait(0.5);
        rig.app.simulate_input_level(1.0);
    });
    rig.media_done();
    rig.scroll_by(60.0);
    assert!(ticks(&rig, 0).is_empty());
    let piece = rig.app.layout().status_piece("trouble").unwrap().center();
    rig.click(piece, NONE);
    let place = rig.app.trouble_card().unwrap().places[0].center();
    rig.click(place, NONE);
    rig.frame(vec![], NONE);
    let (seen, lanes) = (ticks(&rig, 0), rig.app.layout().lanes);
    assert!(seen.iter().any(|x| lanes.x_range().contains(*x)), "{seen:?} in {lanes:?}");
}

#[test]
fn round_a_loop_a_clip_is_on_the_pass_it_was_in_and_a_dropped_try_brings_its_marks_back() {
    let mut rig = armed("trouble-loop");
    rig.app.session_mut().view_mut().range = Some((4.0, 6.0));
    rig.frame(vec![], NONE);
    rig.key(Key::L, NONE);
    rig.key(Key::R, NONE);
    let run = |rig: &mut Rig, secs: f64| (0..(secs / 0.25).round() as usize).for_each(|_| rig.wait(0.25));
    // 4 s of pre-roll and two passes, then a hard strum in the third.
    run(&mut rig, 8.5);
    rig.app.simulate_input_level(4.0);
    run(&mut rig, 0.5);
    rig.app.simulate_input_level(1.0);
    run(&mut rig, 0.5);
    rig.key(Key::Period, CMD);
    assert_eq!(count(&rig), Vec::<String>::new(), "the new try is clean so far");
    rig.app.run_menu("transport.bring_back");
    settle(&mut rig);
    let project = rig.app.session().project();
    let marked: Vec<(f64, f64, usize)> = rig.tracks()[0]
        .lanes
        .iter()
        .flat_map(|lane| &lane.items)
        .map(|i| (i.start, i.end(), moody_core::flaws::marks(project, i).len()))
        .collect();
    // Its start may be fitted to an attack by now.
    let (marked, clean): (Vec<_>, Vec<_>) = marked.into_iter().partition(|(.., n)| *n > 0);
    assert!(matches!(marked[..], [(start, end, _)] if (start - 4.0f64).abs() < 0.05 && end < 6.0), "{marked:?}");
    assert!(clean.iter().filter(|(start, end, _)| (*start, *end) == (4.0, 6.0)).count() >= 2, "{clean:?}");
    assert_eq!(count(&rig), ["1"]);
}

/// A take that clipped at bar 4, and lost its input and the playback after that.
fn troubled(name: &str) -> Rig {
    let mut rig = armed(name);
    record(&mut rig, |rig| {
        rig.app.simulate_input_level(2.2);
        rig.wait(0.1);
        rig.app.simulate_input_level(1.0);
        rig.wait(0.4);
        rig.app.simulate_input_xrun();
        rig.wait(0.3);
        rig.app.simulate_xrun();
    });
    rig.media_done();
    rig.frame(vec![], NONE);
    rig
}

fn open_list(rig: &mut Rig) -> moody_ui::TroubleCard {
    let piece = rig.app.layout().status_piece("trouble").unwrap().center();
    rig.click(piece, NONE);
    rig.frame(vec![], NONE);
    rig.app.trouble_card().unwrap().clone()
}

/// What the recording of the last take is heard as, and as it lies in its file.
fn samples(rig: &Rig) -> (Vec<f32>, Vec<f32>) {
    let id = rig.items(0).last().unwrap().source().unwrap();
    let media = rig.app.media();
    (media.get(id).unwrap().channels[0].to_vec(), media.recorded(id).unwrap().channels[0].to_vec())
}

#[test]
fn a_place_is_touched_up_from_the_list_and_put_back_as_it_was_recorded() {
    let mut rig = troubled("touchup-list");
    let red = ticks(&rig, 0).len();
    assert_eq!(count(&rig), ["3"]);
    let card = open_list(&mut rig);
    assert_eq!(
        card.buttons.iter().map(|b| b.is_some()).collect::<Vec<_>>(),
        [true, true, false],
        "the take is whole at the last"
    );
    assert!(rig.texts_in(card.places[2]).contains(&"nothing to do".to_string()));
    rig.look_at("list", card.rect);

    rig.click(card.buttons[0].unwrap().center(), NONE);
    rig.frame(vec![], NONE);
    assert!(rig.app.message().starts_with("What clipped in bar 4 is touched up; "), "{}", rig.app.message());
    assert_eq!((count(&rig), rig.undo_title().as_deref()), (vec!["2".to_string()], Some("Touch up")));
    assert!(grey(&rig) > 0 && ticks(&rig, 0).len() < red);
    let (now, was) = samples(&rig);
    assert!(now.iter().any(|s| s.abs() > 1.02) && was.iter().all(|s| s.abs() <= 1.0), "its peaks are over full scale again");
    let card = rig.app.trouble_card().unwrap().clone();
    assert!(rig.texts_in(card.places[0]).contains(&"As recorded".to_string()), "{:?}", rig.texts_in(card.places[0]));
    rig.look_at("one-touched-up", card.rect);

    rig.click(card.all.unwrap().center(), NONE);
    rig.frame(vec![], NONE);
    assert_eq!(count(&rig), ["1"], "what there is nothing to do about");
    let card = rig.app.trouble_card().unwrap().clone();
    let said = rig.texts_in(card.rect).join(" | ");
    assert!(said.contains("All as recorded") && said.contains("6 peaks redrawn") && said.contains("filled in, 5 ms"), "{said}");
    rig.look_at("all-touched-up", card.rect);
    rig.click(card.buttons[0].unwrap().center(), NONE);
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.message(), "As it was recorded, in bar 4");
    assert_eq!(rig.undo_title().as_deref(), Some("As recorded"));
    let card = rig.app.trouble_card().unwrap().clone();
    rig.click(card.buttons[1].unwrap().center(), NONE);
    rig.frame(vec![], NONE);
    let (now, was) = samples(&rig);
    assert!(now == was);
    assert_eq!((count(&rig), ticks(&rig, 0).len(), grey(&rig)), (vec!["3".to_string()], red, 0));
}

#[test]
fn a_right_click_on_a_take_touches_it_up_and_brings_it_back() {
    let mut rig = troubled("touchup-menu");
    rig.right_click(rig.at(5.0, 0, 0.7), NONE);
    let ids = rig.menu_ids();
    assert!(ids.contains(&"item.touch_up") && !ids.contains(&"item.as_recorded") && !ids.contains(&"range.touch_up"), "{ids:?}");
    rig.click(rig.menu_row("Touch up"), NONE);
    rig.frame(vec![], NONE);
    assert!(rig.app.message().contains("2 places touched up"), "{}", rig.app.message());
    rig.look_at("take", rig.row_rect(0));
    rig.right_click(rig.at(5.0, 0, 0.7), NONE);
    assert!(!rig.menu_ids().contains(&"item.touch_up"));
    rig.click(rig.menu_row("As recorded"), NONE);
    rig.frame(vec![], NONE);
    let (now, was) = samples(&rig);
    assert!(now == was && grey(&rig) == 0);
}

#[test]
fn a_short_range_without_a_mark_is_touched_up_and_gets_a_grey_one() {
    let mut rig = armed("touchup-range");
    record(&mut rig, |_| {});
    rig.media_done();
    rig.app.session_mut().view_mut().range = Some((5.0, 5.2));
    rig.app.run_menu("range.touch_up");
    assert!(
        rig.app.message().starts_with("Too long to touch up: 50 ms at most, and this range is 0.2 s"),
        "{}",
        rig.app.message()
    );
    rig.app.session_mut().view_mut().range = Some((5.0, 5.02));
    rig.frame(vec![], NONE);
    rig.right_click(rig.at(5.5, 0, 0.7), NONE);
    rig.click(rig.menu_row("Touch up the range"), NONE);
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.message(), "The range is touched up: 20 ms drawn again from what is around it");
    assert_eq!((grey(&rig), count(&rig)), (1, vec![]));
    let (now, was) = samples(&rig);
    let other = now.iter().zip(&was).filter(|(a, b)| a != b).count();
    assert!(other > 400 && other < 1_200, "{other}");
    rig.app.session_mut().view_mut().cursor = 5.01;
    (0..40).for_each(|_| rig.app.run_menu("view.zoom_in"));
    rig.app.session_mut().view_mut().range = None;
    rig.frame(vec![], NONE);
    rig.look_at("close-in", rig.row_rect(0));
}
