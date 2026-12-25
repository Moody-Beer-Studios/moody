# Talk to Moody

Builder details for the design page's `#agent`, decided 2026-12-25, built in three steps: all three are built. The mock is `mock/47-agent.js`.

## The conversation and its jobs

- **One conversation a project**, with one agent, the one spoken to. It answers, does what it can in one go, and starts
  jobs. It never does long work itself, so it can always answer.
- **At once:** the transport, the view, and an action asked for in so many words that ⌘Z takes back. One undo step for each
  sentence, whatever it took. The answer is the action's own line, with *Undo*.
- **A job** is a request of its own to the model: its task, in the agent's words, the part of the song it is about, and the
  tools. It works on a fork of the session, so it can run several actions and read what they came to, which a proposal in a
  comment (one action) cannot. It ends with a line that says what it did, or with up to a few variants, each a fork.
- **Who does what:** the agent gives jobs places that do not overlap when it can (the tightening leaves bars 17 and 18 to
  the fill). A later sentence about a running job (*a bit softer*) goes to that job.
- **How many:** four at a time, the rest wait their turn. On a local connection one at a time, since most local servers
  answer one request at a time.
- **Kept:** the actions of the job run on the song as it is then, as one undo step. If something they are on is gone or was
  changed since, the job is done again on the song as it is and says so; it is not merged.
- **Asked first, always:** what undo does not bring back (files removed, a render over a file, anything sent).
- **Stop** ends a job; nothing of it stays. Closing the project ends them all, and the conversation says which were not done.

## Heard

- *Listen* puts the range around the place, a bar before and after, at most eight bars, loops it, and plays the fork. Again:
  the song without it, from the same place in the bar. *Keep it* and *Drop it* put the range, the loop and the playhead back
  where they were.
- The lanes show it as a proposal's ghost (`#comments`): what it would put there, with a label (*fill 2 of 3*).
- A result with no place (a balance) plays the section at the playhead.

## Spoken

- Shared with `#voice`, which has the listening switch, the microphone sign beside record, the recogniser and the fixed
  commands. Commands are matched first, on this computer, with no model. A sentence that starts with *Moody* comes here as
  text. Everything else heard is ignored.
- While a result waits, *listen*, *next one*, *keep it* and *drop it* are commands of that same list; where one means
  something for the take being recorded, the take wins.
- While recording, a sentence for Moody is kept and sent when the take stops. No result opens and nothing is said aloud
  until then.
- The line at the foot of the lanes: 780 points wide, the answer at 23 points, its words at 17, your own words above it at
  15 as they are heard. An answer with nothing to choose goes after 3.5 s, or with Esc. It is drawn over the window and
  takes no part of the layout.

## What is sent, and kept

- The connection *@Moody* uses (Settings › Assistant), with its question before a hosted one is first used. Text only.
- With each sentence: what *this* is, the playhead, whether it plays, the jobs and results open, the conversation so far
  (older parts shortened).
- The conversation is kept in `.moody/`, with the view: on this computer, not in `comments.jsonl`, not in a project sent on.

## As built (step 1, typed)

- **The window** (`agent.window`, ⌘6, View menu): 360 by 600 points, a window of its own, or drawn at the right of the
  lanes where the system gives no second one. ⌘6 opens it and gives its field the keys; from the song it gives them again;
  while typing it hides the window. Return sends, Esc or a press in the song gives the keys back.
- **A sentence** goes with the song described, *this*, the playhead, the range and the last 40 lines (older ones cut short).
  The model has four tools: `describe`, `analyse`, `actions` and `run`, 16 rounds at most.
- **`run`** takes an action, its arguments, the items or tracks it is on (selected meanwhile, then your selection comes
  back) and a few words saying what it does, which is the line under your sentence. Allowed: the session's actions but
  those on comments, macros, the transport, the view, saving, freezing. Everything a sentence did is one undo step.
- **Asked first**, with a button that says what it does and *Leave it*: renders, *Collect files*, removing a track preset,
  saving a version.
- ***Undo*** takes back the sentence: as ⌘Z when it is the newest step, else that step alone (`edit.undo_alone`), which may
  be refused when later edits build on it.
- **Held** while a take is recorded, a proposal is auditioned or something is dragged; the message line says *Moody answers
  after this take*.
- **Kept** in `.moody/agent.json`, the last 400 lines. The undo steps are not: after opening the project again there is
  no *Undo* under the old lines, though the history still has the steps.
- **The status line** says *Moody is at work*, and *Moody answered* when an answer came with the window closed.
- **Differs from the mock:** the sentences to try are there only while the conversation is empty.

## As built (step 2, jobs)

- **Handed out** by the conversation's model with the tool `job` (a name, the task, a track, bars); `tell_job` takes a later
  sentence to one at work. A job has `describe`, `analyse`, `actions`, `run` and `version` (what was done so far is one
  version, the next starts from the song again), 48 rounds at most.
- **At work** they stand in a strip at the top of the window with what they are doing and *Stop*, and their place on the
  lanes has slanting stripes. Four at once, one with a connection on this computer; while a take is recorded none goes on.
- **Done**, the conversation has a card: what it says, its versions, *Listen* (*Without it* while it is heard), *Keep it*,
  *Drop it*. The lanes show the ghost of the version chosen, with its name (*The bass · 1 of 2*). The same are commands
  (`job.listen`, `job.next`, `job.keep`, `job.drop`, `job.stop`; Song › Moody), and typed as words they need no model.
- **Heard:** its bars, else those of the items it changed, with a bar before and after, at most eight, looped; with
  no place at all (a balance), eight bars from the playhead's. Keep, drop, stopping and a take put the range, the loop and the playhead back.
- **Kept** as one undo step of what the job changed, no more. A place changed since: the job is done again and says so.
- **Closing the project** ends them; the conversation keeps a line that says which were not kept.
- **The status line** with the window closed: *Moody: 1 at work · 1 to hear*.
- **Known:** the switch between with and without glides for levels and pans, but where an item lies elsewhere under the
  playhead it is a cut, as any edit made while playing (a step of about −43 dB above 2 kHz on a sine at its worst). To
  soften it is work on the engine's change of plan, for every edit.

## As built (step 3, spoken)

- **On a Mac only** (macOS 11 on): the system's `SFSpeechRecognizer`, English, with `requiresOnDeviceRecognition`, so no
  sound leaves the Mac. The names of tracks and sections go along as words to expect. The system asks once whether it may,
  when voice commands are turned on and there is a connection. A `moody` run from a terminal has no Info.plist, which
  macOS would end it for, so there it is left out; the message says why whenever it cannot be used.
- **Begun** by "Moody" as the commands' network spells it (`Listener::called`), with the sound from a quarter of a second
  before it: that is quick to be wrong, so what is written has to begin with the name, or a near spelling (*Muddy*), or it
  is shown nowhere and goes nowhere. A command (*Moody, stop*) lets go of the sentence.
- **Over** when nothing new was written for 1.3 s, 4 s after the name alone, 30 s at most: not when it is quiet, since a
  guitar may be playing.
- **At the foot of the lanes** (`kit::spoken`), in place of the strip with the words that count; above that strip during a
  take and while it says what it heard. An answer stays 3.5 s, and 60 ms for each character past the 40th, at most 15 s.
  Escape or its cross sends it away, a press on it opens the conversation, its words can be pressed. A result is there
  while voice commands listen and the conversation's window is closed.
- **What it asks first** takes *Moody, yes* and *Moody, no*. The question before a hosted connection is first used opens
  the window: that one is read and pressed.
- **Differs from the mock:** of several results the oldest is shown, with no *Kept … Next:* line between them.
- **Not tried:** the recognition itself with a voice, a guitar beside it, and the names of a song. It compiles for a Mac
  and everything around it is tested with a stand-in.

## In the code

- `moody-ui/src/agent.rs` (`Agent`, `Line`, `Wish`; `ask_agent`, `poll_agent`, `agent_does`, `undo_sentence`; `AT_ONCE`,
  `AT_ONCE_WHOLE` and `ASKED` say what it may do and what is asked first), `agentwindow.rs` (the window, `AgentLayout`),
  `panelwindow.rs` (`Second::Agent`), `gestures/overlays.rs` (`AGENT_*`, `STATUS_AGENT`), `pointer.rs` (`Part::Agent`).
- `moody-ui/src/jobs.rs` (`Job`, `Version`, `Hearing`; `hand_out`, `poll_jobs`, `listen`, `keep_job`, `again`, `said`),
  the ghosts and stripes in `timeline/proposal.rs`, `heard_instead` in the sync of `app/mod.rs`.
- `moody-core/src/session/draft.rs`: `begin_work`, `add_work`, `with_work`, `put_in`, on the changes as `alone.rs` finds them.
- `moody-core/src/session/sentence.rs`: `join_since` makes the steps of a sentence one, `step_is` says what became of it.
- `moody-assistant`: `ask::sentence` and its system prompt, `tools::agent_tools`.
- `moody-ui/src/spoken.rs` (the sentence, what is shown), `speech.rs` (`Dictation`) and `speech/mac.rs`, `voice.rs`
  (`Ears`), `moody-draw/src/kit/spoken.rs`.
- Tests: `moody-ui/tests/it/window/agent.rs`, `agent_jobs.rs` and `aloud.rs`, with stand-ins for the model and the recogniser;
  `moody-core/tests/it/draft.rs`; the listening pack's `listen-with-and-without`.

## To build

Nothing of the three steps. Open: an answer said aloud, another model for the jobs, a sentence typed in the palette (the
card's open questions).
