//! The assistant (O-5, O-6): its connections in Settings › Assistant, over a stand-in
//! service and keys kept in memory. No test reaches the network or the keychain.

use super::*;
use moody_assistant::{Client, Failure, Keys, MemoryKeys, Method, Request, StandIn};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

/// A stand-in service answering with `answer`, and the keys, given to the window.
fn serve(
    rig: &mut Rig,
    answer: impl Fn(&Request) -> Result<Value, Failure> + Send + Sync + 'static,
) -> (Arc<StandIn>, Arc<MemoryKeys>) {
    let (service, keys) = (Arc::new(StandIn::new(answer)), Arc::new(MemoryKeys::default()));
    rig.app.use_assistant(Client::new(service.clone(), keys.clone()));
    (service, keys)
}

/// Frames until `done`, for what a thread of its own works out.
fn until(rig: &mut Rig, what: &str, done: impl Fn(&Rig) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done(rig) {
        assert!(Instant::now() < deadline, "{what} never came");
        rig.frame(vec![], NONE);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn file(test: &str) -> String {
    std::fs::read_to_string(Rig::home(test).join("assistant.toml")).unwrap_or_default()
}

fn open_assistant(rig: &mut Rig) {
    rig.key(Key::Comma, CMD);
    rig.settings_show("Assistant");
}

fn line(rig: &Rig, id: &str) -> Vec<String> {
    rig.texts_in(rig.settings_row(id).rect)
}

#[test]
fn a_connection_made_in_settings_is_written_without_its_key_which_goes_to_the_keychain() {
    let test = "assistant-connection";
    let mut rig = Rig::new(test);
    let (_, keys) = serve(&mut rig, |_| Ok(json!({})));
    open_assistant(&mut rig);
    assert!(rig.texts_in(rig.app.settings_layout().unwrap().frame).iter().any(|said| said.starts_with("None yet")));

    rig.settings_choose("assistant.new", "Ollama");
    assert!(file(test).contains("name = \"Ollama\"") && file(test).contains("address = \"http://localhost:11434/v1\""));
    assert!(line(&rig, "assistant.connection").contains(&"Ollama · in use".to_string()), "the first is in use");
    assert!(line(&rig, "assistant.address").iter().any(|said| said.starts_with("On this computer or network")));

    // The key is typed in a field that shows dots, and kept in the keychain alone.
    rig.click(rig.settings_row("assistant.key").control.center(), NONE);
    rig.text("sk-secret-1234");
    let drawn = rig.texts_in(rig.app.settings_layout().unwrap().frame);
    assert!(!drawn.iter().any(|said| said.contains("secret")), "{drawn:?}");
    rig.key(Key::Enter, NONE);
    let written = file(test);
    let (connection_id, _) = written.split_once("id = \"").and_then(|(_, rest)| rest.split_once('"')).unwrap();
    assert_eq!(keys.get(connection_id).unwrap().as_deref(), Some("sk-secret-1234"));
    assert!(!file(test).contains("secret"), "{}", file(test));
    assert!(line(&rig, "assistant.key").contains(&"••••1234".to_string()));

    // A second is shown, and is not in use until it is made so.
    rig.settings_choose("assistant.new", "Anthropic");
    assert!(line(&rig, "assistant.used").contains(&"Not in use".to_string()));
    assert!(line(&rig, "assistant.address").iter().any(|said| said.starts_with("Hosted at api.anthropic.com")));
    rig.click(rig.settings_row("assistant.used").control.center(), NONE);
    assert!(line(&rig, "assistant.connection").contains(&"Anthropic · in use".to_string()));
    assert!(file(test).contains("format = \"anthropic\""));

    // Removing one takes its key from the keychain.
    rig.settings_choose("assistant.connection", "Ollama");
    // The search brings the line into sight.
    rig.text("remove");
    rig.click(rig.settings_row("assistant.remove").control.center(), NONE);
    assert!(!file(test).contains("Ollama"));
    assert_eq!(keys.get(connection_id).unwrap(), None);
}

#[test]
fn test_lists_the_models_of_the_service_and_takes_the_first_when_none_is_chosen() {
    let test = "assistant-test";
    let mut rig = Rig::new(test);
    let (service, _) = serve(&mut rig, |request| match request.method {
        Method::Get => Ok(json!({ "object": "list", "data": [{ "id": "first" }, { "id": "second" }] })),
        Method::Post => Err(Failure::Refused { status: 400, said: "not here".into() }),
    });
    open_assistant(&mut rig);
    rig.settings_choose("assistant.new", "LM Studio");
    assert!(line(&rig, "assistant.model").contains(&"None chosen".to_string()));
    rig.click(rig.settings_row("assistant.test").control.center(), NONE);
    until(&mut rig, "the models", |rig| {
        line(rig, "assistant.test").iter().any(|said| said.starts_with("2 models · answered in"))
    });
    let asked = service.requests();
    assert_eq!((asked[0].url.as_str(), asked[0].header("authorization")), ("http://localhost:1234/v1/models", None));
    assert!(line(&rig, "assistant.model").contains(&"first".to_string()));
    assert!(file(test).contains("model = \"first\""));
    // Now the model is one of the list.
    rig.settings_choose("assistant.model", "second");
    assert!(file(test).contains("model = \"second\""));
}

#[test]
fn a_test_that_fails_says_why_in_the_settings_window() {
    let test = "assistant-test-fails";
    let mut rig = Rig::new(test);
    serve(&mut rig, |_| Err(Failure::Refused { status: 401, said: "invalid x-api-key".into() }));
    open_assistant(&mut rig);
    rig.settings_choose("assistant.new", "Anthropic");
    assert!(rig.app.settings_note().contains("give it a key"), "{}", rig.app.settings_note());
    rig.click(rig.settings_row("assistant.test").control.center(), NONE);
    until(&mut rig, "the failure", |rig| rig.app.settings_note().contains("refused"));
    assert_eq!(rig.app.settings_note(), "Anthropic: The key was refused: invalid x-api-key");
    assert!(line(&rig, "assistant.test").contains(&"The key was refused: invalid x-api-key".to_string()));
}
