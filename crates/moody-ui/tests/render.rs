//! The Render panel (`⌘3`): ticking sources under ranges, the names it will write, its
//! settings, rendering in the background with a bar per job, cancel, the files it wrote and
//! presets saved and loaded. Nothing plays and no device is opened.

mod rig;
use eframe::egui::{Key, Pos2, Rect};
use moody_engine::render::{Channels, Depth, Format, Outcome, Range, Source};
use moody_ui::{Control, Field, RenderLayout};
use rig::*;
use serde_json::json;
use std::time::{Duration, Instant};

impl Rig {
    /// A window with the tracks "Drums" (a folder holding "Kick") and "Bass", and the
    /// sections "Verse" (0–2 s) and "Chorus" (2–4 s), the Render panel open.
    fn for_render(test: &str) -> Rig {
        let mut rig = Rig::with_tracks(test, &["kick", "bass"]);
        let ids = rig.track_ids();
        let session = rig.app.session_mut();
        session.view_mut().selection.tracks = [ids[0]].into();
        session.run("track.add", json!({})).unwrap();
        let folder = *session.view().selection.tracks.iter().next().unwrap();
        session.run("track.rename", json!({ "name": "Drums" })).unwrap();
        session.run("track.move_to", json!({ "index": 0 })).ok();
        session.view_mut().selection.tracks = [ids[0]].into();
        session.run("track.move_into", json!({ "parent": folder.to_string() })).unwrap();
        session.view_mut().selection.tracks = [ids[0]].into();
        session.run("track.rename", json!({ "name": "Kick" })).unwrap();
        session.view_mut().selection.tracks = [ids[1]].into();
        session.run("track.rename", json!({ "name": "Bass" })).unwrap();
        session.run("section.add", json!({ "name": "Verse", "at_bar": 1, "bars": 1 })).unwrap();
        session.run("section.add", json!({ "name": "Chorus", "at_bar": 2, "bars": 1 })).unwrap();
        session.view_mut().selection.tracks.clear();
        rig.key(Key::Num3, CMD);
        assert!(rig.app.render_shown());
        rig.frame(vec![], NONE);
        rig
    }

    fn panel(&self) -> RenderLayout {
        self.app.render_layout().expect("the Render panel is not shown")
    }

    fn id_of(&self, name: &str) -> Source {
        let project = self.app.session().project();
        let tracks = project.compositions[0].tracks_flat();
        Source::Track(tracks.iter().find(|(t, _)| t.props.name == name).unwrap_or_else(|| panic!("no track {name}")).0.id)
    }

    fn section(&self, name: &str) -> Range {
        Range::Section(self.sections().iter().find(|s| s.name == name).unwrap().id)
    }

    fn cell(&self, source: Source, range: Range) -> Pos2 {
        self.panel().cell(source, range).expect("no such cell").center()
    }

    /// Lets frames pass until no render runs, for at most a while.
    fn rendered(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while self.app.rendering() {
            assert!(Instant::now() < deadline, "the render never ended");
            std::thread::sleep(Duration::from_millis(5));
            self.frame(vec![], NONE);
        }
        self.frame(vec![], NONE);
    }

    /// Runs `title` from the palette, with `answers` typed into what it asks, Enter after each.
    fn palette(&mut self, title: &str, answers: &[&str]) {
        self.key(Key::K, CMD);
        self.text(title);
        self.key(Key::Enter, NONE);
        for answer in answers {
            self.text(answer);
            self.key(Key::Enter, NONE);
        }
    }
}

fn names(rig: &Rig, rect: Rect) -> Vec<String> {
    rig.texts_in(rect)
}

#[test]
fn the_render_panel_lists_sources_down_and_ranges_across_and_ticks_cells_rows_and_columns() {
    let mut rig = Rig::for_render("render-matrix");
    let panel = rig.panel();
    let rows: Vec<String> = panel.rows.iter().flat_map(|(_, _, r)| rig.texts_in(*r)).collect();
    assert_eq!(rows, ["Master", "Drums", "Kick", "Bass"]);
    let depths: Vec<usize> = panel.rows.iter().map(|(_, d, _)| *d).collect();
    assert_eq!(depths, [0, 0, 1, 0], "a folder's tracks are indented under it");
    let columns: Vec<String> = panel.columns.iter().flat_map(|(_, r)| rig.texts_in(*r)).collect();
    assert_eq!(columns, ["Song", "Selection", "Verse", "Chorus"]);
    // The master over the song is ticked to begin with.
    assert_eq!(rig.app.render_ticks(), vec![(Source::Master, Range::Song)]);

    let (bass, verse) = (rig.id_of("Bass"), rig.section("Verse"));
    rig.click(rig.cell(bass, verse), NONE);
    rig.click(rig.cell(Source::Master, Range::Song), NONE);
    assert_eq!(rig.app.render_ticks(), vec![(bass, verse)]);
    // A column's head ticks it down, a row's name across; again, untick.
    let chorus = rig.panel().column(rig.section("Chorus")).unwrap().center();
    rig.click(chorus, NONE);
    assert_eq!(rig.app.render_ticks().len(), 5);
    rig.click(chorus, NONE);
    assert_eq!(rig.app.render_ticks(), vec![(bass, verse)]);
    let kick = rig.panel().row(rig.id_of("Kick")).unwrap().center();
    rig.click(kick, NONE);
    assert_eq!(rig.app.render_ticks().len(), 5);

    // The names it will write, as the pattern makes them, and how many.
    let preview = names(&rig, rig.panel().preview);
    let project = rig.app.store().unwrap().name();
    let want: Vec<String> =
        ["Kick - Song", "Kick - Verse", "Kick - Chorus", "Bass - Verse"].iter().map(|n| format!("{project} - {n}.wav")).collect();
    assert_eq!(preview[0], "Into Renders");
    // In the matrix's order, with what cannot be rendered said where it would be.
    let named: Vec<String> = preview[1..].iter().filter(|n| n.ends_with(".wav")).cloned().collect();
    assert_eq!(named, want);
    assert_eq!(preview[2], "Kick · Selection: there is no time selection");
    assert_eq!(names(&rig, rig.panel().render), ["Render 4 files"]);
    // ⌘3 again closes it, and the view keeps which panel was open.
    rig.key(Key::Num3, CMD);
    assert!(!rig.app.render_shown());
}

#[test]
fn the_settings_and_the_name_pattern_change_what_will_be_written() {
    let mut rig = Rig::for_render("render-settings");
    rig.click(rig.panel().button(Control::Format(Format::Flac)).unwrap().center(), NONE);
    assert_eq!(rig.app.render_settings().format, Format::Flac);
    assert!(rig.panel().button(Control::Bits(Depth::Float32)).is_none(), "FLAC has no float");
    rig.click(rig.panel().button(Control::Bits(Depth::Int16)).unwrap().center(), NONE);
    rig.click(rig.panel().button(Control::Rate(Some(44_100))).unwrap().center(), NONE);
    rig.click(rig.panel().button(Control::Channels(Channels::Mono)).unwrap().center(), NONE);
    rig.click(rig.panel().button(Control::Through(true)).unwrap().center(), NONE);
    let s = rig.app.render_settings().clone();
    assert_eq!(
        (s.format, s.depth, s.rate, s.channels, s.through_master),
        (Format::Flac, Depth::Int16, Some(44_100), Channels::Mono, true)
    );

    rig.click(rig.panel().field(Field::Pattern).unwrap().center(), NONE);
    rig.text("{source} {rate} {bits}");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.render_settings().pattern, "{source} {rate} {bits}");
    assert_eq!(names(&rig, rig.panel().preview)[1], "Master 44.1k 16.flac");
    // The tail: typed, then back to what the fx say.
    rig.click(rig.panel().field(Field::Tail).unwrap().center(), NONE);
    rig.text("1,5");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.render_settings().tail, Some(1.5));
    assert!(names(&rig, rig.panel().settings).contains(&"1.5 s".to_string()));
    rig.click(rig.panel().button(Control::TailAuto).unwrap().center(), NONE);
    assert_eq!(rig.app.render_settings().tail, None);
    // Escape leaves a field as it was.
    rig.click(rig.panel().field(Field::Pattern).unwrap().center(), NONE);
    rig.text("nope");
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.app.render_settings().pattern, "{source} {rate} {bits}");
}

#[test]
fn rendering_from_the_panel_writes_what_it_named_and_lists_each_file_to_reveal() {
    let mut rig = Rig::for_render("render-run");
    let bass = rig.id_of("Bass");
    rig.click(rig.cell(bass, rig.section("Chorus")), NONE);
    let preview: Vec<String> = names(&rig, rig.panel().preview)[1..].to_vec();
    rig.click(rig.panel().render.center(), NONE);
    assert!(rig.app.rendering() || !rig.app.render_results().is_empty());
    rig.frame(vec![], NONE);
    assert_eq!(rig.panel().jobs.len(), 1, "a bar for the job");
    rig.rendered();
    let results = rig.app.render_results();
    assert_eq!(results.len(), 1);
    let written: Vec<String> = results[0].iter().map(|r| r.name.clone()).collect();
    assert_eq!(written, preview, "what was written is what was named");
    let renders = rig.app.store().unwrap().dir().join("Renders");
    for result in &results[0] {
        assert_eq!(result.outcome, Outcome::Wrote);
        assert_eq!(result.path.parent().unwrap(), renders);
        let wav = hound_free_frames(&result.path);
        assert!(wav > 0);
    }
    // Each file is listed, and a click shows it in the Finder (only noted here).
    let panel = rig.panel();
    assert_eq!(panel.files.len(), 2);
    let listed = names(&rig, panel.output);
    assert!(listed.iter().any(|t| t.contains("done")), "{listed:?}");
    assert!(listed.iter().filter(|t| *t == "Reveal").count() == 2, "{listed:?}");
    rig.click(panel.files[1].1.center(), NONE);
    assert_eq!(rig.app.revealed(), [panel.files[1].0.clone()]);
    assert!(rig.app.message().contains("rendered 2 files"), "{}", rig.app.message());
    // The names that are taken now go on to the next number.
    assert_eq!(names(&rig, rig.panel().preview)[1], preview[0].replace(".wav", " 2.wav"));
}

/// The length of a WAV file in frames, from its header.
fn hound_free_frames(path: &std::path::Path) -> u64 {
    moody_engine::Audio::probe_wav(path).unwrap().2
}

#[test]
fn render_commands_reach_the_master_the_selected_tracks_and_a_preset_from_the_menus() {
    let mut rig = Rig::for_render("render-commands");
    let file = rig.app.menus().into_iter().find(|m| m.title == "File").unwrap();
    let titles: Vec<String> = file
        .items
        .iter()
        .filter_map(|i| match i {
            moody_ui::MenuItem::Action { title, .. } => Some(title.clone()),
            _ => None,
        })
        .collect();
    for title in ["Render…", "Render master", "Render stems of selected tracks", "Render with preset…", "Save render preset as…"]
    {
        assert!(titles.iter().any(|t| t == title), "{title} is not in {titles:?}");
    }
    assert_eq!(rig.app.shortcut("render.panel").as_deref(), Some("⌘3"));
    rig.app.run_menu("render.master");
    rig.rendered();
    let ids = rig.track_ids();
    rig.app.session_mut().view_mut().selection.tracks = [ids[1], ids[2]].into();
    rig.app.run_menu("render.selected_stems");
    rig.rendered();
    rig.palette("Render with preset", &["Stems"]);
    rig.rendered();
    let results = rig.app.render_results();
    let names: Vec<Vec<String>> = results.iter().map(|job| job.iter().map(|r| r.name.clone()).collect()).collect();
    let project = rig.app.store().unwrap().name();
    let n = |s: &str| format!("{project} - {s} - Song.wav");
    assert_eq!(names[0], [n("Master")]);
    assert_eq!(names[1], [n("Kick"), n("Bass")]);
    assert_eq!(names[2], [n("Drums"), n("Bass").replace(".wav", " 2.wav")]);
    assert!(results.iter().flatten().all(|r| r.outcome == Outcome::Wrote));
}

#[test]
fn a_preset_saved_from_the_panel_brings_back_its_ticks_and_settings() {
    let mut rig = Rig::for_render("render-preset");
    let (verse, chorus) = (rig.section("Verse"), rig.section("Chorus"));
    rig.click(rig.panel().column(verse).unwrap().center(), NONE);
    rig.click(rig.cell(Source::Master, Range::Song), NONE);
    rig.click(rig.cell(Source::Master, verse), NONE);
    rig.click(rig.cell(rig.id_of("Kick"), verse), NONE);
    rig.click(rig.panel().button(Control::Format(Format::Flac)).unwrap().center(), NONE);
    let ticks = rig.app.render_ticks();
    assert_eq!(ticks.len(), 2);
    rig.click(rig.panel().save.center(), NONE);
    rig.text("Verses");
    rig.key(Key::Enter, NONE);

    let file = rig.app.store().unwrap().dir().join("presets/render/Verses.toml");
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}: {}", rig.app.message()));
    assert!(text.contains("sources = [\"all-stems\"]"), "every top-level track is all the stems: {text}");
    assert!(text.contains("ranges = [\"section:Verse\"]"), "{text}");
    assert!(text.contains("format = \"flac\""));
    assert_eq!(names(&rig, rig.panel().settings).iter().filter(|t| *t == "Verses").count(), 1, "the preset's name is shown");

    // Changed, then loaded back.
    rig.click(rig.cell(Source::Master, chorus), NONE);
    rig.click(rig.panel().button(Control::Format(Format::Wav)).unwrap().center(), NONE);
    rig.click(rig.panel().load.center(), NONE);
    rig.text("Verses");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.render_settings().format, Format::Flac);
    let mut back = rig.app.render_ticks();
    back.sort();
    let mut ticks = ticks;
    ticks.sort();
    assert_eq!(back, ticks);
}

#[test]
fn a_render_is_cancelled_from_its_bar_and_leaves_no_partial_file() {
    let mut rig = Rig::for_render("render-cancel");
    // Ten minutes of tail: long enough to be stopped in.
    rig.click(rig.panel().field(Field::Tail).unwrap().center(), NONE);
    rig.text("600");
    rig.key(Key::Enter, NONE);
    rig.click(rig.cell(rig.id_of("Bass"), Range::Song), NONE);
    rig.click(rig.panel().render.center(), NONE);
    rig.frame(vec![], NONE);
    let cancel = rig.panel().jobs[0].1.expect("a running job can be cancelled");
    rig.click(cancel.center(), NONE);
    rig.rendered();
    let results = &rig.app.render_results()[0];
    assert!(results.iter().any(|r| r.outcome == Outcome::Cancelled), "{results:?}");
    let renders = rig.app.store().unwrap().dir().join("Renders");
    let left: Vec<String> = std::fs::read_dir(&renders)
        .map(|d| d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    assert!(left.iter().all(|n| !n.ends_with(".part")), "{left:?}");
    for result in results.iter().filter(|r| r.outcome == Outcome::Cancelled) {
        assert!(!result.path.exists());
    }
    assert!(names(&rig, rig.panel().output).iter().any(|t| t.contains("cancelled")));
}

#[test]
fn edits_made_while_it_renders_do_not_change_the_render() {
    let mut rig = Rig::for_render("render-snapshot");
    rig.click(rig.panel().field(Field::Tail).unwrap().center(), NONE);
    rig.text("20");
    rig.key(Key::Enter, NONE);
    rig.click(rig.panel().render.center(), NONE);
    // Muted at once, while the render has only just begun.
    let ids = rig.track_ids();
    rig.app.session_mut().view_mut().selection.tracks = ids.iter().copied().collect();
    rig.app.session_mut().run("track.toggle_mute", json!({})).unwrap();
    rig.rendered();
    let result = &rig.app.render_results()[0][0];
    assert_eq!(result.outcome, Outcome::Wrote);
    let audio = moody_engine::Audio::load_wav(&result.path).unwrap();
    assert!(audio.channels[0][..48_000].iter().any(|x| x.abs() > 0.1), "it rendered the project as it was");
}
