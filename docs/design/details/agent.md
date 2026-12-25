# Talk to Moody

Builder details for the design page's `#agent`, decided 2026-12-25, built in three steps: the first is built. The mock is `mock/47-agent.js`.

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
- Bigger work is not a job yet: until step 2 it is done at once too, as one undo step, or the model says what it would do.

## In the code

- `moody-ui/src/agent.rs` (`Agent`, `Line`, `Wish`; `ask_agent`, `poll_agent`, `agent_does`, `undo_sentence`; `AT_ONCE`,
  `AT_ONCE_WHOLE` and `ASKED` say what it may do and what is asked first), `agentwindow.rs` (the window, `AgentLayout`),
  `panelwindow.rs` (`Second::Agent`), `gestures/overlays.rs` (`AGENT_*`, `STATUS_AGENT`), `pointer.rs` (`Part::Agent`).
- `moody-core/src/session/sentence.rs`: `join_since` makes the steps of a sentence one, `step_is` says what became of it.
- `moody-assistant`: `ask::sentence` and its system prompt, `tools::agent_tools`.
- Tests: `moody-ui/tests/it/window/agent.rs`, with a stand-in for the model.

For the jobs: `Session::fork` and `Session::proposed` (`moody-core/src/session/comments.rs`), the asking, the audition and the ghost in `moody-ui/src/assistant.rs` (`Work`, `Audition`, `Ghost`), and `moody mcp`
(`outside.rs`), whose tools are the same.

## To build

1. **The conversation, typed**: built, see above.
2. **Jobs** on forks, side by side, their place on the lanes, *Listen*, *Keep it*, *Drop it*, variants (`job.listen`,
   `job.next`, `job.keep`, `job.drop`, `job.stop`). The rig: the project is untouched until *Keep it*, which is one undo
   step; a job whose item was deleted meanwhile does not apply. The listening pack: the switch between with and without
   does not click. (Mock: *Four jobs at once*.)
3. **Spoken**, after `#voice`: the line at the foot of the lanes, the four words, holding a sentence during a take. The
   rig: with a recording running nothing is sent and nothing is drawn but the held sentence. (Mock: *Hands free*, *Asked
   during a take*.)
