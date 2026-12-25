//! The jobs Moody hands out (the design page's `agent`, step 2): on copies of the song, heard,
//! then kept or dropped.

use super::agent::{connected, connected_at, drawn, layout, name, press, run, say, says, until, until_button};
use crate::rig::*;
use eframe::egui::Key;
use moody_assistant::{Failure, Method, Request, StandIn};
use moody_ui::AgentButton;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub(crate) type Calls = Vec<(&'static str, Value)>;

/// A turn of the model's: calls, or the words that end it.
#[derive(Clone)]
pub(crate) enum Turn {
    Does(Calls),
    Says(&'static str),
}
use Turn::{Does, Says};

/// A service that plays both parts: to a sentence it answers with the turns of its words, to
/// a job with those of its name; each request gets the turn after those it carries. A job's
/// answers wait while `held` is set.
pub(crate) fn crew(
    parts: Vec<(&'static str, Vec<Turn>)>,
    held: Arc<AtomicBool>,
) -> impl Fn(&Request) -> Result<Value, Failure> + Send + Sync + 'static {
    move |request| {
        if request.method == Method::Get {
            return Ok(json!({ "data": [{ "id": "m" }] }));
        }
        let messages = request.body.as_ref().unwrap()["messages"].as_array().unwrap().clone();
        let asked = messages[1]["content"].as_str().unwrap().to_string();
        let is_job = asked.contains("Your job, \"");
        let deadline = Instant::now() + Duration::from_secs(10);
        while is_job && held.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        let part = |words: &str| match is_job {
            true => asked.contains(&format!("Your job, \"{words}\"")),
            false => asked.ends_with(&format!("Now they say: {words}")),
        };
        let (_, turns) = parts.iter().find(|(words, _)| part(words)).unwrap_or_else(|| panic!("nobody answers: {asked}"));
        let n = messages.iter().filter(|m| m["role"] == "assistant").count();
        let message = match &turns[n] {
            Says(text) => json!({ "role": "assistant", "content": text }),
            Does(calls) => {
                let call = |(k, (name, args)): (usize, &(&str, Value))| {
                    json!({ "id": format!("call_{n}_{k}"), "type": "function",
                        "function": { "name": name, "arguments": args.to_string() } })
                };
                json!({ "role": "assistant", "content": null,
                    "tool_calls": calls.iter().enumerate().map(call).collect::<Vec<_>>() })
            }
        };
        Ok(json!({ "choices": [{ "finish_reason": "stop", "message": message }] }))
    }
}

/// Tracks called what their names say.
fn tracks(test: &str, names: &[&str]) -> Rig {
    let mut rig = Rig::with_tracks(test, names);
    for (row, name) in names.iter().enumerate() {
        rig.on_track(row, "track.rename", json!({ "name": name }));
    }
    rig
}

fn free() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

pub(crate) fn job(name: &str, track: &str) -> (&'static str, Value) {
    ("job", json!({ "name": name, "task": "do it", "track": track, "from_bar": 2, "to_bar": 3 }))
}

fn gain(rig: &Rig, row: usize) -> f64 {
    rig.app.session().project().tracks[row].props.gain_db
}

pub(crate) fn louder(track: &str, db: f64) -> Turn {
    Does(vec![run("track.set_gain", json!({ "db": db }), &[track], "The level")])
}

/// The posts of a job called `name`, oldest first.
fn posts(service: &StandIn, name: &str) -> Vec<String> {
    let bodies = service.requests().into_iter().filter(|r| r.method == Method::Post).filter_map(|r| r.body);
    bodies.map(|b| b["messages"].to_string()).filter(|m| m.contains(&format!("Your job, \\\"{name}\\\""))).collect()
}

#[test]
fn a_job_leaves_the_song_alone_until_it_is_kept_as_one_undo_step() {
    let mut rig = Rig::new("job-keep");
    let track = name(&rig, 0);
    let held = Arc::new(AtomicBool::new(true));
    let turns = vec![
        louder(&track, -4.0),
        Does(vec![run("track.set_pan", json!({ "pan": 0.5 }), &[&track], "Right")]),
        Says("It sits better now. Down 4 dB and to the right."),
    ];
    let parts = vec![("balance it", vec![Does(vec![job("A balance", &track)]), Says("On it.")]), ("A balance", turns)];
    connected(&mut rig, crew(parts, held.clone()));
    let before = (rig.app.session().project().clone(), rig.app.session().undo_len());
    say(&mut rig, "balance it");
    until(&mut rig, "On it.");
    assert!(rig.texts_in(layout(&rig).jobs).contains(&"A balance".to_string()), "{:?}", rig.texts_in(layout(&rig).jobs));
    held.store(false, Ordering::SeqCst);
    until(&mut rig, "It sits better now.");
    assert_eq!(layout(&rig).jobs.height(), 0.0, "nothing is at work any more");
    assert_eq!((rig.app.session().project(), rig.app.session().undo_len()), (&before.0, before.1), "not in the song yet");
    press(&mut rig, AgentButton::Keep(1));
    assert_eq!((gain(&rig, 0), rig.app.session().undo_len()), (-4.0, before.1 + 1));
    assert_eq!(rig.undo_title().as_deref(), Some("A balance"));
    assert!(says(&rig, "Kept: A balance"), "{:?}", drawn(&rig));
    // Kept, it is a line as any other: its Undo takes it back whole.
    let undo = layout(&rig).buttons.iter().map(|(b, _)| *b).find(|b| matches!(b, AgentButton::Undo(_))).unwrap();
    press(&mut rig, undo);
    assert_eq!(rig.app.session().project(), &before.0);
    assert!(says(&rig, "taken back"));
}

#[test]
fn listen_plays_the_song_with_it_and_without_it_and_puts_everything_back() {
    let mut rig = Rig::simulated("job-listen", vec![flat(concat!("job-listen", ".wav"), 0.5)]);
    rig.app.session_mut().run("tempo.set_bpm", json!({ "bpm": 240.0 })).ok();
    let track = name(&rig, 0);
    let turns = vec![Does(vec![run("track.toggle_mute", json!({}), &[&track], "Silence")]), Says("Nothing left.")];
    let work = json!({ "name": "Silence", "task": "mute it", "track": track });
    let parts = vec![("quiet", vec![Does(vec![("job", work)]), Says("On it.")]), ("Silence", turns)];
    connected(&mut rig, crew(parts, free()));
    say(&mut rig, "quiet");
    until(&mut rig, "Nothing left.");
    rig.app.session_mut().view_mut().range = Some((0.5, 0.75));
    let (project, steps) = (rig.app.session().project().clone(), rig.app.session().undo_len());
    let at = rig.cursor();
    let loudest = |x: Vec<f32>| x.iter().skip(x.len() / 2).fold(0.0f32, |m, v| m.max(v.abs()));

    press(&mut rig, AgentButton::Listen(1));
    assert!(rig.app.playing() && rig.app.looping(), "{}", rig.app.message());
    assert!(loudest(rig.listen(0.3)) < 0.01, "with it there is silence");
    assert_eq!((rig.app.session().project(), rig.app.session().undo_len()), (&project, steps), "the song is untouched");
    press(&mut rig, AgentButton::Listen(1));
    assert!(loudest(rig.listen(0.3)) > 0.1, "without it the song as it is");
    press(&mut rig, AgentButton::Listen(1));
    assert!(loudest(rig.listen(0.3)) < 0.01);
    rig.app.run_menu("transport.toggle_play");
    rig.wait(0.1);
    assert_eq!((range(&rig), rig.app.looping(), rig.cursor()), (Some((0.5, 0.75)), false, at), "all is as it was");
    assert_eq!(rig.app.session().project(), &project);
    assert!(says(&rig, "Nothing left."), "it still waits");

    // Dropped while it is heard: playback stops, and the song is what is played.
    press(&mut rig, AgentButton::Listen(1));
    press(&mut rig, AgentButton::Drop(1));
    assert!(!rig.app.playing());
    assert!(says(&rig, "Dropped."), "{:?}", drawn(&rig));
    rig.app.run_menu("transport.toggle_play");
    assert!(loudest(rig.listen(0.3)) > 0.1);
}

#[test]
fn of_several_ideas_the_words_go_through_them_and_keep_the_one_heard() {
    let mut rig = Rig::simulated("job-versions", vec![wav(concat!("job-versions", ".wav"))]);
    let track = name(&rig, 0);
    let version = |name: &str| Does(vec![("version", json!({ "name": name }))]);
    let turns =
        vec![louder(&track, -1.0), version("A little"), louder(&track, -6.0), version("A lot"), Says("Two to choose from.")];
    let parts = vec![("ideas", vec![Does(vec![job("Levels", &track)]), Says("On it.")]), ("Levels", turns)];
    connected(&mut rig, crew(parts, free()));
    say(&mut rig, "ideas");
    until(&mut rig, "Two to choose from.");
    assert!(says(&rig, "1  A little") && says(&rig, "2  A lot"), "{:?}", drawn(&rig));
    say(&mut rig, "listen");
    assert!(rig.app.message().contains("A little"), "{}", rig.app.message());
    say(&mut rig, "Next one.");
    assert!(rig.app.message().contains("A lot"), "{}", rig.app.message());
    assert_eq!(gain(&rig, 0), 0.0);
    say(&mut rig, "Moody, keep it");
    assert_eq!(gain(&rig, 0), -6.0, "the second, begun on the song as it was");
    assert_eq!(rig.undo_title().as_deref(), Some("A lot"));
    assert!(!rig.app.playing());
}

#[test]
fn a_result_goes_along_with_edits_beside_it_and_is_done_again_when_its_place_changed() {
    let mut rig = tracks("job-again", &["Drums", "Bass"]);
    let turns = vec![louder("Drums", -4.0), Says("Quieter drums.")];
    let parts = vec![("softer", vec![Does(vec![job("Softer", "Drums")]), Says("On it.")]), ("Softer", turns)];
    let service = connected(&mut rig, crew(parts, free()));
    say(&mut rig, "softer");
    until(&mut rig, "Quieter drums.");
    rig.on_track(1, "track.set_gain", json!({ "db": 2.0 }));
    rig.on_track(0, "track.set_gain", json!({ "db": 1.0 }));
    press(&mut rig, AgentButton::Keep(1));
    assert_eq!((gain(&rig, 0), gain(&rig, 1)), (1.0, 2.0), "nothing is merged");
    assert!(says(&rig, "I do it again"), "{:?}", drawn(&rig));
    until_button(&mut rig, AgentButton::Keep(1));
    assert!(posts(&service, "Softer").last().unwrap().contains("+1.0 dB"), "it was told the song as it is now");
    rig.on_track(1, "track.set_pan", json!({ "pan": 0.25 }));
    press(&mut rig, AgentButton::Keep(1));
    assert_eq!((gain(&rig, 0), gain(&rig, 1)), (-4.0, 2.0));
}

#[test]
fn hosted_jobs_work_side_by_side_and_local_ones_in_turn() {
    for (at, both) in [("OpenAI", true), ("Ollama", false)] {
        let mut rig = tracks(&format!("job-many-{at}"), &["Drums", "Bass"]);
        let held = Arc::new(AtomicBool::new(true));
        let parts = vec![
            ("both", vec![Does(vec![job("One", "Drums"), job("Two", "Bass")]), Says("On it.")]),
            ("One", vec![louder("Drums", -4.0), Says("One is done.")]),
            ("Two", vec![louder("Bass", -5.0), Says("Two is done.")]),
        ];
        let service = connected_at(&mut rig, at, crew(parts, held.clone()));
        say(&mut rig, "both");
        if both {
            until(&mut rig, "This sends what you say");
            press(&mut rig, AgentButton::Send);
        }
        until(&mut rig, "On it.");
        rig.wait(0.1);
        let lines = rig.texts_in(layout(&rig).jobs);
        assert_eq!(lines.iter().any(|t| t == "waits for its turn"), !both, "{at}: {lines:?}");
        // Both ask at once, each on a thread of its own; the second of the local ones does not.
        let deadline = Instant::now() + Duration::from_secs(10);
        while both && posts(&service, "Two").is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(posts(&service, "Two").len(), both as usize);
        held.store(false, Ordering::SeqCst);
        until(&mut rig, "One is done.");
        until(&mut rig, "Two is done.");
        press(&mut rig, AgentButton::Keep(2));
        press(&mut rig, AgentButton::Keep(1));
        assert_eq!((gain(&rig, 0), gain(&rig, 1)), (-4.0, -5.0));
    }
}

#[test]
fn a_word_about_a_result_goes_on_from_what_it_made() {
    let mut rig = Rig::new("job-tell");
    let track = name(&rig, 0);
    let more = json!({ "job": 1, "text": "a bit softer still" });
    let parts = vec![
        ("softer", vec![Does(vec![job("Softer", &track)]), Says("On it.")]),
        ("more of that", vec![Does(vec![("tell_job", more)]), Says("I will.")]),
        (
            "Softer",
            vec![
                louder(&track, -2.0),
                Says("Softer."),
                Does(vec![run("track.adjust_gain", json!({ "db": -1.5 }), &[&track], "Softer still")]),
                Says("Softer still."),
            ],
        ),
    ];
    let service = connected(&mut rig, crew(parts, free()));
    say(&mut rig, "softer");
    until(&mut rig, "Softer.");
    say(&mut rig, "more of that");
    until(&mut rig, "Softer still.");
    assert!(posts(&service, "Softer").last().unwrap().contains("a bit softer still"));
    press(&mut rig, AgentButton::Keep(1));
    assert_eq!(gain(&rig, 0), -3.5);
}

#[test]
fn a_job_stands_still_during_a_take_and_stop_leaves_the_song_as_it_was() {
    let mut rig = Rig::simulated("job-take", vec![wav(concat!("job-take", ".wav"))]);
    let track = name(&rig, 0);
    let held = Arc::new(AtomicBool::new(true));
    let parts = vec![
        ("softer", vec![Does(vec![job("Softer", &track), job("Later", &track)]), Says("On it.")]),
        ("Softer", vec![louder(&track, -2.0), Says("Softer.")]),
        ("Later", vec![Says("Never said.")]),
    ];
    let service = connected(&mut rig, crew(parts, held.clone()));
    say(&mut rig, "softer");
    until(&mut rig, "On it.");
    press(&mut rig, AgentButton::StopJob(2));
    assert!(says(&rig, "Stopped “Later”"), "{:?}", drawn(&rig));
    rig.key(Key::Escape, NONE);
    rig.app.session_mut().view_mut().selection.tracks = [rig.app.session().project().tracks[0].id].into();
    rig.key(Key::R, NONE);
    assert!(rig.app.recording(), "{}", rig.app.message());
    held.store(false, Ordering::SeqCst);
    rig.wait(0.2);
    assert_eq!(posts(&service, "Softer").len(), 1, "it is sent nothing more during the take");
    assert!(rig.texts_in(layout(&rig).jobs).iter().any(|t| t == "goes on after this take"));
    rig.key(Key::R, NONE);
    until(&mut rig, "Softer.");
    assert!(posts(&service, "Later").is_empty());
}

#[test]
fn a_job_that_fails_says_so_and_what_is_left_at_the_close_is_named() {
    let mut rig = Rig::new("job-fails");
    let track = name(&rig, 0);
    let parts = vec![
        ("two", vec![Does(vec![job("Nothing", &track), job("Something", &track)]), Says("On it.")]),
        ("Nothing", vec![Does(vec![run("no.such", json!({}), &[], "?")]), Says("It cannot be done.")]),
        ("Something", vec![louder(&track, -2.0), Says("Something.")]),
    ];
    let service = connected(&mut rig, crew(parts, free()));
    say(&mut rig, "two");
    until(&mut rig, "nothing to hear. It cannot be done.");
    until(&mut rig, "Something.");
    assert!(posts(&service, "Nothing").last().unwrap().contains("is not something a job can do"));
    rig.app.write();
    let project = rig.app.store().unwrap().dir().to_path_buf();
    rig.app.run_menu("project.new");
    let kept = std::fs::read_to_string(project.join(".moody/agent.json")).unwrap();
    assert!(kept.contains("Not kept, the project was closed first: “Something”."), "{kept}");
}

/// Two jobs in the window: one at work with its place striped on the lanes, one to be heard with
/// what it would put there.
#[test]
fn a_look_at_the_jobs() {
    let mut rig = tracks("jobs-look", &["Drums", "Bass", "Vocal"]);
    rig.app.session_mut().run("range.set", json!({ "start": 0.0, "end": 0.0 })).ok();
    let held = Arc::new(AtomicBool::new(false));
    let made = |action: &'static str, args: Value| {
        let id = rig.items(1)[0].id.to_string();
        let mut call = run(action, args, &[], "It");
        call.1["items"] = json!([id]);
        Does(vec![call])
    };
    let version = |name: &str| Does(vec![("version", json!({ "name": name }))]);
    let turns = vec![
        made("item.trim_by", json!({ "end": -0.5 })),
        version("Shorter, with room for the kick"),
        made("item.move_by", json!({ "seconds": 0.25 })),
        version("Half a beat later"),
        Says("Two ideas for the bass. The first stops before the snare, the second leans back. Neither changes a note."),
    ];
    let work =
        |name: &str, track: &str| ("job", json!({ "name": name, "task": "x", "track": track, "from_bar": 1, "to_bar": 2 }));
    let parts = vec![
        ("two ideas for the bass", vec![Does(vec![work("The bass", "Bass")]), Says("On it.")]),
        ("tighten the drums", vec![Does(vec![work("Tighten the drums", "Drums")]), Says("On it. Play on if you like.")]),
        ("The bass", turns),
        ("Tighten the drums", vec![Says("x")]),
    ];
    connected(&mut rig, crew(parts, held.clone()));
    say(&mut rig, "two ideas for the bass");
    until(&mut rig, "Two ideas for the bass.");
    held.store(true, Ordering::SeqCst);
    say(&mut rig, "tighten the drums");
    until(&mut rig, "Play on if you like.");
    rig.wait(0.1);
    assert!(
        rig.texts().iter().any(|(_, t)| t.starts_with("The bass · 1 of 2")),
        "the lanes say which is shown: {:?}",
        rig.texts()
    );
    let l = layout(&rig);
    for (button, rect) in &l.buttons {
        assert!(l.messages.contains_rect(*rect) || l.jobs.contains_rect(*rect), "{button:?} runs out of its place");
    }
    rig.look("window");
    rig.look_at("talk", l.rect);
    held.store(false, Ordering::SeqCst);
}
