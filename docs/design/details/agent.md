# Talk to Moody

Builder details for the design page's `#agent`. A proposal: nothing is built. The mock is `mock/47-agent.js`.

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

## In the code

What there is to build on: `moody-assistant` (`connection.rs`, `wire.rs`, `tools.rs` with `describe`, `analyse`, `actions`,
`propose`, `ask.rs` for what the model is told), `Session::fork` and `Session::proposed` (`moody-core/src/session/comments.rs`),
the asking, the audition and the ghost in `moody-ui/src/assistant.rs` (`Work`, `Audition`, `Ghost`), and `moody mcp`
(`outside.rs`), whose tools are the same.

## To build

1. **The conversation, typed**, with what it does at once: the window (`agent.window`, ⌘6), `agent.ask` with `text`, a tool
   `run` that runs an action as part of the sentence's undo step. The rig, with a stand-in client: *Bass 2 dB down* is one
   undo step and its *Undo* takes it back; an action that removes files is asked first. (Mock: *The conversation*.)
2. **Jobs** on forks, side by side, their place on the lanes, *Listen*, *Keep it*, *Drop it*, variants (`job.listen`,
   `job.next`, `job.keep`, `job.drop`, `job.stop`). The rig: the project is untouched until *Keep it*, which is one undo
   step; a job whose item was deleted meanwhile does not apply. The listening pack: the switch between with and without
   does not click. (Mock: *Four jobs at once*.)
3. **Spoken**, after `#voice`: the line at the foot of the lanes, the four words, holding a sentence during a take. The
   rig: with a recording running nothing is sent and nothing is drawn but the held sentence. (Mock: *Hands free*, *Asked
   during a take*.)
