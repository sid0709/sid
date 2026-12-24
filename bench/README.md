# Sid Bench

How well the Sid app does on public web-agent benchmarks, as a page on this computer: the published scores of each
benchmark, a Run bar for those that can be run, and Sid's own scores on the same tables.

## Start it

```sh
python packaging/build.py        # the Sid that is tested (or name one with SID_EXE)
cd bench/web
npm install
npm run dev                      # http://127.0.0.1:3000
```

Runs are paid. `OPENROUTER_API_KEY` pays for Sid's model calls and for the judges. It is the one saved in Sid's Settings:
enter it once, in the app, and a bench-mode Sid reads it too. `HF_TOKEN`, to download gated data, goes in `keys.env` in the
data folder. BU Bench's judge is asked at its maker's instead when Sid has an OpenAI key, and the bot-protection judge when
`GOOGLE_API_KEY` is in `keys.env`. A key set in the environment is used as it is. Each benchmark's page says what it still
needs. Data, scores and keys are kept in `sid-bench` at the root of the checkout's drive (`~/sid-bench` on macOS and
Linux), outside every repository, because they hold the benchmarks' task text.

`history/` keeps what was tested, one file a run: each task's id, verdict, ruling, cost and time, and none of its words.
After runs or rulings, write it again with `python bench/leaderboard/history.py <data folder>/runs`.

## Several tasks in one window

`python bench/together.py --root <data folder> --at-once 10 <benchmark>:<id>,<id> ...` has one Sid carry up to ten tasks, a tab
and an agent for each, and judges them when it ends. A task in a tab behind the front one is worked without pictures, so
its score is not the same measure as a Sid of its own.

A task cut because it was handed to a person, and nobody came, is left out of the score; its cost and time are kept.

## What a run is

For each task, `sid_runner.py` starts Sid as a program's own, with a new, empty data folder, and in bench mode
(`crates/desktop/src/app/bench.rs`): Sid types the task into its agent panel, writes how it went and quits. Nobody is at
the keyboard: a question that needs a yes is answered no, a detail is skipped, and a page handed over is left. The
agent's CAPTCHA skills are off, as in a new profile, but it may still tick a page's "verify you are human" box. The
person's own Sid, profile and logins are never used, and bench mode does nothing without `SID_AUTOMATION=1` and a data
folder of its own.

## Parts

| Folder | What it holds |
|---|---|
| `web/` | The Next.js app. It takes its look, data and row logic from `leaderboard/` at every build. |
| `leaderboard/` | The published scores, the design they are shown in, and the engine that runs and scores benchmarks. |
| `sid_runner.py` | One task in one Sid. |
| `bu_bench.py`, `evidence.py` | BU Bench, scored by its own judge; what a judge is told of a run. |

## Checks

```sh
python -B -m unittest discover -s bench
python -B -m unittest discover -s bench/leaderboard
cd bench/web && npm run typecheck && npm test
```

## Tasks and verdicts put right

`leaderboard/fixes.py` rewords, at the time of a run, tasks that cannot be done as written: booking dates that have
passed, "Reserve" tasks that would need a person's details, and one ambiguous ESPN question. The downloaded data is not
changed, the day used is kept with the run (`asof.txt`), and each result says what was reworded. Scores of reworded
tasks do not compare with other harnesses' published ones.

A verdict is changed by hand with a `review.json` in the run's folder, such as
`{"Apple--10": {"score": 1, "why": {"en": "..."}}, "Amazon--19": {"ignore": true, "why": {"en": "..."}}}`.
The judge's own verdict stays in the run's records.

Tasks run again later are put into the earlier record with `leaderboard/merge.py`, and marked as run again. A score made
of a first try for some tasks and a second for the failed ones, or of verdicts looked at again only where a task failed,
can only go up: it does not compare with a score of one run judged once.

