//! Talking to Moody (`#agent`): what a sentence does to the song, over a stand-in service.
//! No test reaches the network or the keychain.

use super::*;
use moody_assistant::{Client, Failure, MemoryKeys, Method, Request, StandIn};
use moody_ui::{AgentButton, AgentLayout};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

type Answer = Result<Value, Failure>;

/// A sentence's answer: the rounds of calls, then the words.
type Said = (Vec<Vec<(&'static str, Value)>>, &'static str);

/// A service that answers each sentence with the next of `answers`: the rounds of calls it
/// makes, each the tools' names and arguments, then its words.
pub(crate) fn answers(answers: Vec<Said>) -> impl Fn(&Request) -> Answer + Send + Sync {
    let asked = std::sync::Mutex::new((0, 0));
    move |request| {
        if request.method == Method::Get {
            return Ok(json!({ "data": [{ "id": "m" }] }));
        }
        let mut asked = asked.lock().unwrap();
        let (sentence, round) = *asked;
        let (rounds, text) = &answers[sentence];
        let message = match rounds.get(round) {
            Some(calls) => {
                *asked = (sentence, round + 1);
                let call = |(n, (name, args)): (usize, &(&str, Value))| {
                    json!({ "id": format!("call_{round}_{n}"), "type": "function",
                        "function": { "name": name, "arguments": args.to_string() } })
                };
                json!({ "role": "assistant", "content": null,
                    "tool_calls": calls.iter().enumerate().map(call).collect::<Vec<_>>() })
            }
            None => {
                *asked = (sentence + 1, 0);
                json!({ "role": "assistant", "content": text })
            }
        };
        Ok(json!({ "choices": [{ "finish_reason": "stop", "message": message }] }))
    }
}

/// Moody connected to a stand-in on this computer, with `answer` for every request.
pub(crate) fn connected(rig: &mut Rig, answer: impl Fn(&Request) -> Answer + Send + Sync + 'static) -> Arc<StandIn> {
    connected_at(rig, "Ollama", answer)
}

pub(crate) fn connected_at(rig: &mut Rig, at: &str, answer: impl Fn(&Request) -> Answer + Send + Sync + 'static) -> Arc<StandIn> {
    let service = Arc::new(StandIn::new(answer));
    rig.app.use_assistant(Client::new(service.clone(), Arc::new(MemoryKeys::default())));
    rig.palette("New assistant connection", &[at]);
    rig.palette("Choose the assistant connection's model", &["m"]);
    service
}

pub(crate) fn layout(rig: &Rig) -> AgentLayout {
    rig.app.agent_layout().expect("the window is shown")
}

/// The words drawn in the conversation.
pub(crate) fn drawn(rig: &Rig) -> Vec<String> {
    rig.texts_in(layout(rig).messages)
}

pub(crate) fn says(rig: &Rig, words: &str) -> bool {
    drawn(rig).iter().any(|t| t.contains(words))
}

/// Frames until `words` are drawn in the conversation.
pub(crate) fn until(rig: &mut Rig, words: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !says(rig, words) {
        assert!(Instant::now() < deadline, "{words:?} never came: {:?}", drawn(rig));
        rig.frame(vec![], NONE);
        std::thread::sleep(Duration::from_millis(5));
    }
    // What it made is laid out in the next frame.
    rig.frame(vec![], NONE);
}

/// Frames until `button` is drawn: an action's line is there before the answer it is part of.
pub(crate) fn until_button(rig: &mut Rig, button: AgentButton) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !layout(rig).buttons.iter().any(|(b, _)| *b == button) {
        assert!(Instant::now() < deadline, "{button:?} never came: {:?}", layout(rig).buttons);
        rig.frame(vec![], NONE);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Opens the window and says `text`.
pub(crate) fn say(rig: &mut Rig, text: &str) {
    if rig.app.agent_layout().is_none() {
        rig.key(Key::Num6, CMD);
    }
    rig.text(text);
    rig.key(Key::Enter, NONE);
}

pub(crate) fn press(rig: &mut Rig, button: AgentButton) {
    let found = layout(rig).buttons.into_iter().find(|(b, _)| *b == button);
    let (_, rect) = found.unwrap_or_else(|| panic!("{button:?} is not drawn: {:?}", layout(rig).buttons));
    rig.click(rect.center(), NONE);
    rig.frame(vec![], NONE);
}

pub(crate) fn run(action: &str, args: Value, tracks: &[&str], says: &str) -> (&'static str, Value) {
    ("run", json!({ "action": action, "args": args, "tracks": tracks, "says": says }))
}

fn gain(rig: &Rig, row: usize) -> f64 {
    rig.app.session().project().tracks[row].props.gain_db
}

pub(crate) fn name(rig: &Rig, row: usize) -> String {
    rig.app.session().project().tracks[row].props.name.clone()
}

/// The text of the `n`th request's message.
fn told(service: &StandIn, n: usize) -> String {
    let posts: Vec<Value> = service.requests().into_iter().filter(|r| r.method == Method::Post).filter_map(|r| r.body).collect();
    posts[n]["messages"][1]["content"].as_str().unwrap().to_string()
}

#[test]
fn a_sentence_is_done_at_once_as_one_undo_step_and_its_undo_takes_it_back() {
    let mut rig = Rig::new("agent-at-once");
    let track = name(&rig, 0);
    let rounds = vec![
        vec![("actions", json!({ "find": "track gain" }))],
        vec![run("track.set_gain", json!({ "db": -2.0 }), &[&track], "The first track to -2 dB")],
        vec![run("track.set_pan", json!({ "pan": -0.5 }), &[&track], "And to the left")],
    ];
    let service = connected(&mut rig, answers(vec![(rounds, "")]));
    let before = rig.app.session().undo_len();
    rig.click(rig.at(1.0, 0, 0.6), NONE);
    let selected = rig.app.session().view().selection.clone();
    say(&mut rig, "First track 2 dB down and to the left");
    until(&mut rig, "And to the left");
    assert!((gain(&rig, 0) + 2.0).abs() < 1e-9);
    assert_eq!(rig.app.session().undo_len(), before + 1, "two actions, one step");
    assert_eq!(rig.undo_title().as_deref(), Some("First track 2 dB down and to the left"));
    assert_eq!(rig.app.session().view().selection, selected, "what was selected is again");

    // It was told the song and what "this" is, with the tools to do things.
    let first = told(&service, 0);
    assert!(first.contains(&format!("- {track} (")) && first.contains("\"This\" is the item"), "{first}");
    assert!(first.ends_with("Now they say: First track 2 dB down and to the left"), "{first}");

    until_button(&mut rig, AgentButton::Undo(1));
    press(&mut rig, AgentButton::Undo(1));
    assert_eq!((gain(&rig, 0), rig.app.session().undo_len()), (0.0, before));
    assert!(says(&rig, "taken back"), "{:?}", drawn(&rig));
}

#[test]
fn undo_takes_back_only_that_sentence_when_something_was_done_since() {
    let mut rig = Rig::with_tracks("agent-undo-alone", &["one", "two"]);
    let (one, two) = (name(&rig, 0), name(&rig, 1));
    let first = vec![vec![run("track.set_gain", json!({ "db": -3.0 }), &[&one], "One down")]];
    let second = vec![vec![run("track.set_gain", json!({ "db": -5.0 }), &[&two], "Two down")]];
    connected(&mut rig, answers(vec![(first, "Done one."), (second, "Done two.")]));
    say(&mut rig, "one down");
    until(&mut rig, "Done one.");
    say(&mut rig, "two down");
    until(&mut rig, "Done two.");
    assert_eq!((gain(&rig, 0), gain(&rig, 1)), (-3.0, -5.0));
    press(&mut rig, AgentButton::Undo(1));
    assert_eq!((gain(&rig, 0), gain(&rig, 1)), (0.0, -5.0));
    // ⌘Z goes past the field: the song's own undo.
    rig.key(Key::Z, CMD);
    assert_eq!(gain(&rig, 0), -3.0, "it brings back what was taken back alone");
}

#[test]
fn what_undo_does_not_bring_back_is_asked_first() {
    let mut rig = Rig::new("agent-asks-first");
    let rounds = vec![vec![run("media.collect", json!({}), &[], "Copy the audio files into the project")]];
    let again = rounds.clone();
    let service = connected(&mut rig, answers(vec![(rounds, "Shall I?"), (again, "Shall I now?")]));
    say(&mut rig, "collect the files");
    until(&mut rig, "Shall I?");
    assert!(rig.app.message().contains("asks first"), "nothing was collected: {}", rig.app.message());
    press(&mut rig, AgentButton::Answer(1, 0, false));
    assert!(says(&rig, "Left: Copy the audio files"), "{:?}", drawn(&rig));
    let mut posts = service.requests().into_iter().filter(|r| r.method == Method::Post).filter_map(|r| r.body);
    assert!(posts.next_back().unwrap()["messages"].to_string().contains("It has not been done"));

    say(&mut rig, "do collect them");
    until(&mut rig, "Shall I now?");
    press(&mut rig, AgentButton::Answer(3, 0, true));
    assert!(!says(&rig, "Not done") && !says(&rig, "Leave it"), "{:?}", drawn(&rig));
    assert!(!rig.app.message().contains("asks first"), "it ran: {}", rig.app.message());
}

#[test]
fn what_it_may_not_do_and_what_fails_is_told_to_it_and_changes_nothing() {
    let mut rig = Rig::new("agent-refused");
    let rounds = vec![vec![
        run("settings.open", json!({}), &[], "Open the settings"),
        run("track.set_gain", json!({}), &[], "No level"),
        run("track.set_gain", json!({ "db": -3.0 }), &["Tuba"], "No such track"),
    ]];
    let service = connected(&mut rig, answers(vec![(rounds, "I could not.")]));
    let before = rig.app.session().undo_len();
    say(&mut rig, "try things");
    until(&mut rig, "I could not.");
    assert_eq!(rig.app.session().undo_len(), before);
    assert!(rig.app.settings_layout().is_none());
    let posts: Vec<Value> = service.requests().into_iter().filter(|r| r.method == Method::Post).filter_map(|r| r.body).collect();
    let results: Vec<String> = (posts[1]["messages"].as_array().unwrap().iter())
        .filter(|m| m["role"] == "tool")
        .map(|m| m["content"].to_string())
        .collect();
    assert!(results[0].contains("is not something Moody can do here"), "{results:?}");
    assert!(results[1].contains("db"), "{results:?}");
    assert!(results[2].contains("there is no track"), "{results:?}");
}

#[test]
fn the_transport_and_the_view_follow_a_sentence_without_an_undo_step() {
    let mut rig = Rig::simulated("agent-transport", vec![wav(concat!("agent-transport", ".wav"))]);
    let rounds = vec![vec![
        run("range.set", json!({ "start": 0.0, "end": 2.0 }), &[], "The first two seconds"),
        run("transport.toggle_loop", json!({}), &[], "Loop them"),
    ]];
    connected(&mut rig, answers(vec![(rounds, "Looping.")]));
    let before = rig.app.session().undo_len();
    say(&mut rig, "loop the start");
    until(&mut rig, "Looping.");
    assert_eq!(rig.app.session().view().range, Some((0.0, 2.0)));
    assert_eq!(rig.app.session().undo_len(), before);
    assert!(!layout(&rig).buttons.iter().any(|(b, _)| matches!(b, AgentButton::Undo(_))), "there is nothing to undo");
}

#[test]
fn a_sentence_said_during_a_take_waits_until_the_take_stops() {
    let mut rig = Rig::simulated("agent-take", vec![wav(concat!("agent-take", ".wav"))]);
    let service = connected(&mut rig, answers(vec![(vec![], "You were early.")]));
    rig.app.session_mut().view_mut().selection.tracks = [rig.app.session().project().tracks[0].id].into();
    rig.key(Key::R, NONE);
    assert!(rig.app.recording(), "{}", rig.app.message());
    say(&mut rig, "was I early?");
    for _ in 0..5 {
        rig.frame(vec![], NONE);
    }
    assert!(service.requests().iter().all(|r| r.method == Method::Get), "nothing is sent during a take");
    assert!(says(&rig, "Answered after this take."), "{:?}", drawn(&rig));
    rig.key(Key::Escape, NONE);
    rig.key(Key::R, NONE);
    until(&mut rig, "You were early.");
}

#[test]
fn a_hosted_connection_is_agreed_to_before_it_is_sent_a_sentence() {
    let mut rig = Rig::new("agent-hosted");
    let service = connected_at(&mut rig, "OpenAI", answers(vec![(vec![], "Hello.")]));
    say(&mut rig, "hello");
    until(&mut rig, "This sends what you say");
    press(&mut rig, AgentButton::NotNow);
    assert!(says(&rig, "Nothing was sent."));
    assert!(service.requests().iter().all(|r| r.method == Method::Get));
    say(&mut rig, "hello again");
    until(&mut rig, "This sends what you say");
    press(&mut rig, AgentButton::Send);
    until(&mut rig, "Hello.");
}

#[test]
fn stop_lets_go_of_the_answer_and_no_connection_says_where_to_make_one() {
    let mut rig = Rig::new("agent-stop");
    say(&mut rig, "hello");
    until(&mut rig, "Moody has no connection yet.");
    press(&mut rig, AgentButton::Connect);
    assert!(rig.app.settings_layout().is_some());
    rig.key(Key::Escape, NONE);

    let gate = Arc::new(AtomicBool::new(false));
    let open = gate.clone();
    connected(&mut rig, move |request| {
        let deadline = Instant::now() + Duration::from_secs(10);
        while request.method == Method::Post && !open.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        answers(vec![(vec![], "Too late.")])(request)
    });
    say(&mut rig, "take your time");
    until(&mut rig, "Moody is thinking…");
    press(&mut rig, AgentButton::Stop);
    gate.store(true, Ordering::SeqCst);
    assert!(says(&rig, "Stopped."));
    rig.wait(0.2);
    assert!(!says(&rig, "Too late."));
}

#[test]
fn the_field_takes_the_typing_until_escape_and_the_window_key_shows_and_hides_it() {
    let mut rig = Rig::new("agent-keys");
    rig.key(Key::Num6, CMD);
    rig.key(Key::Space, NONE);
    rig.text("s and m");
    assert!(!rig.app.playing(), "Space is typed");
    assert!(rig.texts_in(layout(&rig).field).iter().any(|t| t.contains("s and m")));
    rig.key(Key::Escape, NONE);
    let items = rig.items(0).len();
    rig.click(rig.at(1.0, 0, 0.6), NONE);
    rig.key(Key::M, NONE);
    assert!(rig.items(0)[0].mute, "the keys are the song's again");
    assert_eq!(rig.items(0).len(), items);
    // With the field no longer typed in, the key goes back to it; then it hides the window.
    rig.key(Key::Num6, CMD);
    assert!(rig.app.agent_layout().is_some());
    rig.key(Key::Num6, CMD);
    assert!(rig.app.agent_layout().is_none());
}

#[test]
fn the_conversation_is_kept_on_this_computer_with_the_project() {
    let mut rig = Rig::new("agent-kept");
    let track = name(&rig, 0);
    let rounds = vec![vec![run("track.set_gain", json!({ "db": -2.0 }), &[&track], "Down 2 dB")]];
    connected(&mut rig, answers(vec![(rounds, "Quieter now.")]));
    say(&mut rig, "quieter");
    until(&mut rig, "Quieter now.");
    rig.key(Key::S, CMD);
    rig.app.write();
    rig.wait(0.5);
    rig.wait(1.5);
    let store = rig.app.store().unwrap().clone();
    let kept = std::fs::read_to_string(store.view_file().with_file_name("agent.json")).unwrap();
    assert!(kept.contains("Quieter now."), "{kept}");
    assert!(!store.comments_file().exists(), "it is no comment");

    let mut again = Rig::open("agent-kept-reopened", vec![store.dir().to_path_buf()]);
    if again.app.agent_layout().is_none() {
        again.key(Key::Num6, CMD);
    }
    again.frame(vec![], NONE);
    assert!(says(&again, "quieter") && says(&again, "Quieter now.") && says(&again, "Down 2 dB"), "{:?}", drawn(&again));
    assert!(!layout(&again).buttons.iter().any(|(b, _)| matches!(b, AgentButton::Undo(_))));
}

#[test]
fn an_answer_that_comes_while_the_window_is_closed_is_said_in_the_status_line() {
    let mut rig = Rig::new("agent-status");
    // It answers once the window is closed, not before.
    let gate = Arc::new(AtomicBool::new(false));
    let (open, answer) = (gate.clone(), answers(vec![(vec![], "In E minor.")]));
    connected(&mut rig, move |request| {
        let deadline = Instant::now() + Duration::from_secs(10);
        while request.method == Method::Post && !open.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        answer(request)
    });
    say(&mut rig, "what key is this?");
    rig.key(Key::Num6, CMD);
    gate.store(true, Ordering::SeqCst);
    let deadline = Instant::now() + Duration::from_secs(10);
    while rig.app.message() != "In E minor." {
        assert!(Instant::now() < deadline, "it never answered");
        rig.frame(vec![], NONE);
        std::thread::sleep(Duration::from_millis(5));
    }
    rig.frame(vec![], NONE);
    let piece = rig.app.layout().status_piece("agent").expect("the status line says it");
    rig.click(piece.center(), NONE);
    rig.frame(vec![], NONE);
    assert!(says(&rig, "In E minor."));
    assert!(rig.app.layout().status_piece("agent").is_none(), "it is seen");
}

#[test]
fn in_a_window_of_its_own_it_is_typed_in_and_answers_there() {
    let mut rig = Rig::new("agent-window");
    rig.own_windows();
    let track = name(&rig, 0);
    let rounds = vec![vec![run("track.set_gain", json!({ "db": -2.0 }), &[&track], "Down 2 dB")]];
    connected(&mut rig, answers(vec![(rounds, "Quieter now.")]));
    rig.key(Key::Num6, CMD);
    assert!(rig.windows().contains(&"Talk to Moody".to_string()), "{:?}", rig.windows());
    rig.enter("Talk to Moody");
    rig.text("quieter");
    rig.key(Key::Enter, NONE);
    until(&mut rig, "Quieter now.");
    press(&mut rig, AgentButton::Undo(1));
    assert_eq!(gain(&rig, 0), 0.0);
}

#[test]
fn how_the_conversation_looks() {
    let mut rig = Rig::with_tracks("agent-look", &["drums", "bass", "vocal"]);
    let track = name(&rig, 0);
    let first = vec![vec![
        run("track.set_gain", json!({ "db": -2.0 }), &[&track], "The first track to -2 dB"),
        run(
            "track.set_pan",
            json!({ "pan": -0.3 }),
            &[&track],
            "And a little to the left, so that it leaves the middle to the voice",
        ),
    ]];
    let asks = vec![vec![run("render.master", json!({}), &[], "Render the master over the file of yesterday")]];
    connected(
        &mut rig,
        answers(vec![
            (first, ""),
            (
                vec![],
                "I would move the late hits in bars 3 to 8 onto the grid and leave the ghost notes alone. Shall I begin with bar 3?",
            ),
            (asks, "There is a master from yesterday, and undo does not bring that back. Shall I?"),
        ]),
    );
    rig.key(Key::Num6, CMD);
    rig.look_at("empty", layout(&rig).rect);
    say(&mut rig, "First track 2 dB down and a bit to the left");
    until(&mut rig, "And a little");
    say(&mut rig, "Can you tighten the drums in the verse? They drag behind the bass, most of all in the second half");
    until(&mut rig, "Shall I begin");
    say(&mut rig, "Render the master");
    until(&mut rig, "Shall I?");
    let l = layout(&rig);
    for (button, rect) in &l.buttons {
        assert!(l.messages.contains_rect(*rect), "{button:?} runs out of the conversation");
    }
    rig.look_at("talk", l.rect);
}
