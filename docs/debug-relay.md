# Debug relay: running the agent from the command line

A task the agent failed at is run again exactly as the person ran it: the request goes into the agent panel of Sid's
front window as if typed there, the run works on the person's own profile, and its records are saved for reading. The
relay is for finding out why a task fails, and for checking a fix by running the task again instead of saying it works.

It is the control socket Sid already has for other programs (`sid` and `sid mcp`, `crates/desktop/src/control/`), with
agent commands that answer only in debug mode.

## Turning it on

1. Settings > Command Line > **Let other programs use Sid**: on.
2. Settings > Command Line > **Debug mode: let these programs run the agent**: on. It is kept in `control.json` beside
   the approvals (`agent`); it is off until turned on, and every agent command is refused while it is off.
3. The first time a program connects, Sid asks whether it may use Sid. **Always Allow** keeps the answer.

A Sid that a program started for itself (`sid launch`, its own data folder) lets that program run the agent without the
switch.

## Commands

The `sid` command is Sid's own binary: `SID.app/Contents/MacOS/SID agent …` works where `sid` is not installed.

| Command | What it does |
|---|---|
| `sid agent run "<request>" [--url ADDRESS]` | Opens `ADDRESS` in a new tab when given, opens the panel, says in the chat that the run came from the command line, and sends the request as typed. |
| `sid agent run "<request>" --wait [--timeout SECONDS] [--out FOLDER]` | The same, then prints each line of the run as it comes until the run ends or waits for the person (15 minutes at most by default), saves the logs (Downloads, or `FOLDER`) and prints where. |
| `sid agent state` | How the agent stands: the run's state (`idle`, `working`, `awaiting`, `handoff`), its open questions with their ids (`leg:id`), how it ended, and its run folders. |
| `sid agent say "<words>"` | Words into the panel: they answer the run's question, or the run goes on with them. |
| `sid agent answer <leg:id> "<answer>"` | Answers a question card (one of its options, or words). |
| `sid agent skip <leg:id>` | Skips a question. |
| `sid agent continue` / `sid agent stop` | The panel's Continue and Stop. |
| `sid agent logs [--out FOLDER]` | Saves the chat's logs as the panel's button does, without showing Finder, and prints the folder. |
| `sid quit` | Quits Sid, as in a Sid a program started (`status` says `"debug": true`): in debug mode the program that builds Sid anew can put the new build in place and start it again. The data folder stays. |

`--json` prints Sid's answers as they come (the mission is the harness's `MissionSnapshot`). A command that fails exits
with the `sid` command's codes: 2 usage, 5 timeout, 6 Sid not reachable or not allowing programs, 1 anything else (the
debug switch off, no regular window, a refused request).

## Reading what a run did

The logs folder holds `conversation.md`, `thread.jsonl`, `info.txt` and each run's folder: `timeline.txt` (each step:
what the model planned and did), `diagnostics.jsonl` and `diagnostics-summary.json` (every look and action with its
failures), `frames.jsonl` (each picture and what the page held, `otherFrames` for frames of other sites), the pictures
and page maps the model saw, `ending.json` (how and why it ended: `waiting`, `stalled`, …). Sid's own log of the launch
is `~/Library/Application Support/SID/chromium/diagnostics.log` (docs/diagnostics.md).

## What it can reach, and what it cannot

- Only programs the person allowed, only while both switches are on, and only Sid's regular windows: private windows
  stay out of reach, as for every other command.
- It does what the person could do in the panel, through the same code (`sidebar/relay.rs` calls the panel's own
  `act_on_mission`): the run asks the person what it always asks, holds what it always holds, and keeps the autonomy
  mode, Read only and the approvals the person set. A run started this way is said so in the chat.
- The socket is in Sid's data folder, which only the person's user can open; the kernel names each connecting program,
  and Sid asks about every program it has not been told to always allow (`control/server.rs`).
