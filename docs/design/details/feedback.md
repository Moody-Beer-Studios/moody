# Feedback and crash reports

Builder details for the design page's `#feedback` (What a tester can tell Moody's makers, and what goes with it). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

23c · Feedback and crash reports

## What a tester can tell Moody's makers, and what goes with it

For a first release to a few people: a log of each run, a report kept when Moody crashes, and one window that shows what will be sent before anything goes. Nothing leaves the computer unless the person presses Send.

as built

**As built.**

- **The log.** Each run of the window writes `moody.log` in `~/Library/Logs/Moody`, the four runs before it kept as `moody.1.log` to `moody.4.log`. Its first line names the version, the commit of a release build and the system; then, when the feedback window opens, what a frame and the start took; a line for each thing Moody said in the status line (*said: …*), a plug-in helper that crashed, and the warnings of the parts Moody is built on. Started from the Finder, what Moody and its plug-ins print goes in too. *Show Moody's logs* (Help, palette, `logs.show`) shows the file in the Finder.
- **A crash** leaves a report in `Reports` beside the logs: a panic with its backtrace, or what macOS wrote of a crash that ended Moody at once (a plug-in in its process, a stack overflow), each with the end of that run's log. The home folder is written `~` in all of it, and the computer's name is left out.
- **At the next start** the window below opens on the report (with `crash_reports = "ask"`, the default). While a report waits, Help also has *Send the crash report* and *Discard the crash report* (`reports.send`, `reports.discard`); they are not offered while nothing waits. Sending goes on a thread of its own and the status line says *the crash report was sent: thank you*, or why it was not (it then waits for another try).
- **Where it goes:** Moody's project at Sentry, in the EU. The release workflow sends Sentry the macOS builds' debug info, kept out of the app, so that a backtrace has files and lines.

**One window for both, as built.** Try *Send feedback* and *After a crash* above.

- **It opens** from Help → *Send feedback…* and the palette (`feedback.open`; *bug*, *idea*, *problem* and *suggestion* find it), and by itself at the start after a crash left a report, in place of the status line's sentence. Opening it closes the palette, Settings and About, as they close each other.
- **The frame** is the About window's: 560 wide, as tall as it needs, in the middle of the window over the scrim, radius 8. A click beside it does nothing: what was typed is not lost by a slip.
- **The head** is 46 tall: *Send feedback* or *Moody quit unexpectedly* in 13 points, the version beside it in 10-point mono, faint.
- **Feedback** starts with three buttons in the form's style, one on: *Something went wrong* (on at first), *An idea*, *Something else*. They tag the report, and change the text box's hint.
- **After a crash** the head is followed by what went wrong, in 11.5-point mono on the groove's ground (the panic's message, or *EXC_BAD_ACCESS (SIGSEGV) in process_block, Surge XT*), and under it, 11-point faint, when it happened (*just now*, *2 hours ago*). *As built, the project and what was recovered are not named there; opening the project says the latter in the status line.*
- **The text box**, 132 tall, takes the typing at once (after a crash it waits for a click: it is not needed). Hint: *What did you do, what did you expect, and what happened instead?*, *What would you like Moody to do?* for an idea, *What were you doing when it happened? (not needed)* after a crash. Under it a one-line field, *Your email, if you would like an answer*; left empty, nothing names the sender.
- **Two checks**, each with a line under it in 11-point faint: *Send the log of this run* (on; *The last 400 lines: what Moody did and said. Your home folder is written ~.*) and, for feedback, *Send a picture of the window* (off; as it was when the window opened, without it: egui's screenshot of the viewport, taken in the frame before the window is drawn). After a crash the second is *Send crash reports from now on without asking* (off), which sets `crash_reports = "send"`.
- **What is sent**, folded at first: a line per thing that goes, in 10.5-point mono, ending with what does not go (*the project, its audio, the computer's name, your name*).
- **The foot** is 46 tall: *Goes to Moody's makers through Sentry, in the EU* in 11-point faint at the left, or what went wrong in the armed red; *Cancel* (*Don't send* after a crash, which throws the report away) and *Send* in the accent at the right. Send rests, and does nothing, while feedback has no words. After a crash it can go without words.
- **Sent**, the window closes and the status line says *your feedback was sent: thank you* or *the crash report was sent: thank you*. Not sent (no network, Sentry refused it), the window stays with what was typed and the foot says *not sent, kept for the next Send: …*; feedback is then kept as a report like a crash's and goes with the next Send.
- **A setting**, `crash_reports`: *ask* (the window opens after a crash), *send* (the report goes at the start and the status line says so) or *never* (none is kept). A new section of Settings, *Reports*, holds it. *Not built: a line there that opens the Reports folder (Show Moody's logs shows the folder beside it).*

| Input                                       | Does                                                                                                                                                                          |
|---------------------------------------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Click on a kind                             | Chooses it.                                                                                                                                                                   |
| Click in the text box or the email field    | Puts the caret there.                                                                                                                                                         |
| Click on a check or its words               | Turns it on or off.                                                                                                                                                           |
| Click on *What is sent*                     | Unfolds or folds the list.                                                                                                                                                    |
| Click on Send, Cancel, Don't send           | As they say.                                                                                                                                                                  |
| Click elsewhere in the window, or beside it | Nothing.                                                                                                                                                                      |
| Typing                                      | Goes to the text box or the field that has the caret. Tab goes from one to the other; ↩ in the text box starts a new line. *As built, ↑ and ↓ do not move between its lines.* |
| ⌘↩                                          | Send.                                                                                                                                                                         |
| Esc                                         | Cancel, or Don't send.                                                                                                                                                        |

**Why one window**

- A tester who saw a crash usually has a sentence to add, and a tester with a sentence often has a log worth sending: the same form serves both, and the person sees the same *What is sent* list each time.
- The picture of the window is off at first: a project's names are the person's own.

**In the code**

- `crates/moody-log`: the file, its place, `KEPT`. `crates/moody-report`: `DSN`, `LOG_LINES`, keeping a report (`Keep`), `keep_feedback`, `amend` (a crash's report with the words and the address), `pending`, `send`, `discard`, `pick_up_system_crashes`. No sessions, release health or tracing: the Sentry client only writes to disk, and `send` posts a report when the person says so.
- `crates/moody-ui/src/feedback.rs`: the window, `WIDTH`, `HEAD_H`, `TEXT_H`, `FIELD_H`, `CHECK_H`, `FOOT_H`, `KINDS`, the *What is sent* lines. `reports.rs`: `SEND`, `DISCARD`, what the start does with the setting. `kit/form.rs`: `check`, `text_box`. `gestures/overlays.rs`: the `FEEDBACK_*` places. `settings.rs`: `crash_reports`. `about.rs`: `SHOW_LOGS`. `menu.rs`: the Help menu.
- The rig: `tests/it/window/reports.rs`, with a stand-in for sending.
