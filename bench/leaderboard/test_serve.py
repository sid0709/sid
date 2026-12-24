"""The server of the page, with processes, downloads and judges of the test's own: nothing is downloaded, run or paid.

    python -B -m unittest discover -s bench/leaderboard
"""

import contextlib
import http.client
import io
import json
import sys
import tempfile
import threading
import unittest
from http.server import ThreadingHTTPServer
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]

import catalog  # noqa: E402
import fetch  # noqa: E402
import keys  # noqa: E402
import bu_bench  # noqa: E402
import runs  # noqa: E402
import engine  # noqa: E402

SETTINGS = {"tasks": 5, "parallel": 3, "driving": "a/b", "judge": "c/d"}


class Process:
    """A run's process that ends when the test says so."""

    def __init__(self, command, **how):
        self.command, self.how, self.pid = command, how, 1
        self.ended, self.code = threading.Event(), 0

    def wait(self):
        self.ended.wait(5)
        return self.code

    def end(self, code=0):
        self.code = code
        self.ended.set()


def settle(check, tries=200):
    for _ in range(tries):
        if check():
            return True
        threading.Event().wait(0.01)
    return False


class Temporary(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(root.cleanup)
        self.root = Path(root.name)


class Catalog(Temporary):
    def test_every_benchmark_of_the_page_can_be_run_or_says_why_not(self):
        boards = json.loads((HERE / "published/boards.json").read_text(encoding="utf-8"))["boards"]
        families = {board["family"] for board in boards} - {"In-house"}
        self.assertEqual({suite.family for suite in catalog.SUITES} | set(catalog.BLOCKED), families)
        self.assertEqual({suite.family for suite in catalog.SUITES} & set(catalog.BLOCKED), set())
        for suite in catalog.SUITES:
            self.assertIn(suite.board, {board["id"] for board in boards if board["family"] == suite.family})

    def test_what_is_missing_is_named_with_what_to_do(self):
        told = catalog.needs(catalog.BY_ID["bu"], self.root, {}, repository=self.root, which=lambda name: None,
                             executable=str(self.root / "python.exe"))
        words = " ".join(need["what"] for need in told)
        for part in ("Sid is not built", "OPENROUTER_API_KEY", "not downloaded"):
            self.assertIn(part, words)
        self.assertEqual([need["id"] for need in told if need["id"].startswith("key:")], ["key:OPENROUTER_API_KEY"])
        # A model key is saved in Sid, so there is no command to give for it.
        self.assertTrue(all(need["fix"] for need in told if need["id"] not in ("data", "key:OPENROUTER_API_KEY")))

    def test_nothing_is_missing_once_all_is_in_place(self):
        suite = catalog.BY_ID["webvoyager"]
        app = self.root / "SID.exe"
        app.write_bytes(b"... SID_BENCH_TASK ...")
        marker = catalog.data_folder(suite, self.root) / suite.marker
        marker.parent.mkdir(parents=True)
        marker.write_text("")
        self.assertFalse(catalog.present(suite, self.root), "a download that did not finish is not there")
        (catalog.data_folder(suite, self.root) / catalog.COMPLETE).write_text("")
        env = {"OPENROUTER_API_KEY": "key", "SID_EXE": str(app)}
        self.assertEqual(catalog.needs(suite, self.root, env, repository=self.root, which=lambda name: name), [])

    def test_a_downloaded_benchmark_says_how_to_install_its_packages(self):
        suite = catalog.BY_ID["bu"]
        folder = catalog.data_folder(suite, self.root)
        folder.mkdir(parents=True)
        for name in (suite.marker, catalog.COMPLETE):
            (folder / name).write_text("")

        def missing():
            told = catalog.needs(suite, self.root, {}, repository=self.root, which=lambda name: "uv")
            return {need["id"]: need["fix"] for need in told}

        self.assertIn("sync --project", missing()["deps"])
        python = folder / ".venv" / ("Scripts/python.exe" if catalog.os.name == "nt" else "bin/python")
        python.parent.mkdir(parents=True)
        python.write_text("")
        (folder / ".venv/Lib/site-packages/browser_use").mkdir(parents=True)
        (folder / ".venv/lib/python3/site-packages/browser_use").mkdir(parents=True, exist_ok=True)
        self.assertNotIn("deps", missing())
        self.assertEqual(catalog.command(suite, self.root, self.root / "out", SETTINGS)[0], str(python))

    def test_a_command_holds_the_settings_as_arguments_of_their_own(self):
        out = self.root / "out"
        bu = catalog.command(catalog.BY_ID["stealth"], self.root, out, SETTINGS)
        self.assertTrue(bu[1].endswith("bu_bench.py"))
        self.assertEqual(bu[bu.index("--set") + 1], "Stealth_Bench_V1")
        other = catalog.command(catalog.BY_ID["odysseys2"], self.root, out, {**SETTINGS, "tasks": None})
        self.assertEqual((other[other.index("--suite") + 1], other[other.index("--judge-model") + 1]), ("odysseys2", "c/d"))
        self.assertNotIn("--tasks", other)


class Writing(Temporary):
    def test_a_file_held_open_a_moment_is_still_replaced(self):
        replace, tries = Path.replace, []

        def held(path, target):
            tries.append(target)
            if len(tries) < 3:
                raise PermissionError("in use")
            return replace(path, target)

        with mock.patch.object(Path, "replace", held):
            bu_bench.write(self.root / "results.json", {"score": 1})
        # Windows may refuse once more on its own, which is what the retry is for.
        self.assertGreaterEqual(len(tries), 3)
        self.assertEqual(bu_bench.read(self.root / "results.json"), {"score": 1})


class Keyed(Temporary):
    def test_the_files_keys_come_and_go_and_the_shells_stay(self):
        env = {"GOOGLE_API_KEY": "from the shell"}
        held = keys.Keys(self.root / "keys.env", env)
        held.prepare()
        held.load()
        self.assertEqual(env, {"GOOGLE_API_KEY": "from the shell"}, "an empty file gives nothing")
        self.assertNotIn("OPENROUTER_API_KEY=", held.path.read_text(encoding="utf-8"))
        held.path.write_text('HF_TOKEN="hf-1"\nGOOGLE_API_KEY=other\nOPENROUTER_API_KEY=not-taken\nPATH=x\n', encoding="utf-16")
        held.load()
        self.assertEqual(env, {"GOOGLE_API_KEY": "from the shell", "HF_TOKEN": "hf-1"})
        held.path.write_text("", encoding="utf-8")
        held.load()
        self.assertEqual(env, {"GOOGLE_API_KEY": "from the shell"})


class SidsKeys(Temporary):
    def test_the_model_keys_are_the_ones_saved_in_sid(self):
        sid = keys.sid_keys_file({"LOCALAPPDATA": str(self.root)}, "win32")
        self.assertEqual(sid, self.root / "SID/.env")
        sid.parent.mkdir()
        sid.write_text("OPENROUTER_API_KEY=from-sid\nHF_TOKEN=not-taken-from-sid\n", encoding="utf-8")
        env = {}
        keys.Keys(self.root / "keys.env", env, sid).load()
        self.assertEqual(env, {"OPENROUTER_API_KEY": "from-sid"})
        self.assertIsNone(keys.sid_keys_file({}, "win32"), "no environment, no file of anyone's is read")

    def test_a_key_in_the_credential_store_is_read_and_a_line_written_by_hand_comes_first(self):
        sid = self.root / "SID/.env"
        sid.parent.mkdir()
        env = {}
        store = {sid.parent: {"OPENROUTER_API_KEY": "stored"}}
        held = keys.Keys(self.root / "keys.env", env, sid, lambda folder: store.get(folder, {}))
        held.load()
        self.assertEqual(env, {"OPENROUTER_API_KEY": "stored"})
        sid.write_text("OPENROUTER_API_KEY=by-hand\n", encoding="utf-8")
        held.load()
        self.assertEqual(env, {"OPENROUTER_API_KEY": "by-hand"})


class Fetching(Temporary):
    def test_files_are_put_in_place_together_and_the_key_goes_only_where_it_is_asked_for(self):
        asked = []

        def get(address, to, token):
            asked.append((address, token))
            to.write_text("data")

        suite = catalog.BY_ID["mind2web"]
        fetch.fetch(suite, self.root, {"HF_TOKEN": "t"}, get=get)
        self.assertTrue(catalog.present(suite, self.root))
        self.assertEqual(len(asked), 2)
        fetch.fetch(suite, self.root, {}, get=get)
        self.assertEqual(len(asked), 2, "what is there is not downloaded again")

    def test_a_download_that_fails_leaves_nothing_that_looks_whole(self):
        def get(address, to, token):
            raise OSError("no network")

        suite = catalog.BY_ID["browsecomp"]
        with self.assertRaises(OSError):
            fetch.fetch(suite, self.root, {}, get=get)
        self.assertFalse(catalog.data_folder(suite, self.root).exists())

    def test_the_key_is_sent_to_hugging_face_alone(self):
        seen = {}

        def open_url(request, timeout):
            seen[request.host] = request.get_header("Authorization")
            return io.BytesIO(b"x")

        for address in ("https://huggingface.co/datasets/a", "https://raw.githubusercontent.com/b"):
            fetch.download(address, self.root / "file", "secret", open_url)
        self.assertEqual(seen, {"huggingface.co": "Bearer secret", "raw.githubusercontent.com": None})


class Stored(Temporary):
    def setUp(self):
        super().setUp()
        self.processes, self.stopped = [], []

        def launch(command, **how):
            self.processes.append(Process(command, **how))
            return self.processes[-1]

        self.launch = launch
        self.runs = runs.Runs(self.root, launch=launch, stop=lambda process: self.stopped.append(process))
        self.addCleanup(self.finish)

    def finish(self):
        """Ends the test's processes and waits for the threads that write what became of them."""
        for process in self.processes:
            process.end()
        settle(lambda: not self.runs.running)
        with self.runs.lock:
            pass

    def state(self):
        return self.runs.listed()[0]["state"]

    def test_a_run_is_kept_with_its_score_and_nothing_of_its_tasks(self):
        run = self.runs.start(catalog.BY_ID["webvoyager"], SETTINGS)
        self.assertEqual(self.processes[0].how["env"]["PYTHONUTF8"], "1")
        results = {"score": 50.0, "scored": 2, "tasks": 5, "results": [{"task_id": "a", "error": "no page"}]}
        (self.root / "runs" / run["id"] / "results.json").write_text(json.dumps(results), encoding="utf-8")
        self.processes[0].end()
        self.assertTrue(settle(lambda: self.state() == "done"))
        kept = self.runs.listed()[0]
        self.assertEqual((kept["summary"], kept["failed"], kept["problem"]),
                         ({"score": 50.0, "scored": 2, "tasks": 5}, 1, "no page"))
        self.assertEqual((kept["board"], kept["official"], kept["judge"]), ("webvoyager", True, "c/d"))
        self.assertEqual(kept["progress"], {"done": 1, "started": 0, "planned": 5})
        told = self.runs.detail(run["id"])
        self.assertEqual((told["results"][0]["task_id"], told["log"]), ("a", []))
        self.assertIsNone(self.runs.detail("../" + run["id"]))

    def test_one_run_of_a_benchmark_goes_at_a_time(self):
        self.runs.start(catalog.BY_ID["webvoyager"], SETTINGS)
        with self.assertRaises(ValueError):
            self.runs.start(catalog.BY_ID["webvoyager"], SETTINGS)
        self.runs.start(catalog.BY_ID["browsecomp"], SETTINGS)

    def test_a_stopped_run_stays_stopped_and_goes_on_in_its_own_folder(self):
        run = self.runs.start(catalog.BY_ID["webvoyager"], SETTINGS)
        self.runs.stop(run["id"])
        self.processes[0].end(1)
        self.assertTrue(settle(lambda: not self.runs.running))
        self.assertEqual((self.state(), self.stopped), ("stopped", [self.processes[0]]))
        again = self.runs.start(catalog.BY_ID["webvoyager"], {}, resume=run["id"])
        self.assertEqual(again["id"], run["id"])
        self.assertEqual(self.processes[1].command, self.processes[0].command)

    def test_a_run_that_fails_says_why_and_one_left_running_by_a_dead_server_is_stopped(self):
        run = self.runs.start(catalog.BY_ID["webvoyager"], SETTINGS)
        (self.root / "runs" / run["id"] / "log.txt").write_text("Traceback\nSystemExit: no key\n", encoding="utf-8")
        self.processes[0].end(1)
        self.assertTrue(settle(lambda: self.state() == "failed"))
        self.assertIn("no key", self.runs.listed()[0]["problem"])
        self.runs.start(catalog.BY_ID["browsecomp"], SETTINGS)
        later = runs.Runs(self.root, launch=self.launch)
        self.assertNotIn("running", [one["state"] for one in later.listed()])


class Server(Temporary):
    def setUp(self):
        super().setUp()
        self.started = []
        fake = type("Runs", (), {
            "listed": lambda _: [], "detail": lambda _, run: {"id": run} if run == "one" else None, "start": lambda _, *a, **k: self.started.append((a, k)), "stop": lambda _, run: None,
        })()
        site = engine.Site(self.root, runs=fake, env={}, get=lambda *a: None)
        self.site = site
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), engine.handler(site))
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        self.port = self.server.server_address[1]

    def ask(self, method, path, body=None, **headers):
        connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=5)
        given = {name.replace("_", "-"): value for name, value in headers.items()}
        connection.request(method, path, json.dumps(body) if body is not None else None, given)
        reply = connection.getresponse()
        said = reply.read().decode()
        connection.close()
        return reply.status, said

    def test_the_state_and_a_run_are_told(self):
        state = json.loads(self.ask("GET", "/api/state")[1])
        self.assertEqual((state["suites"]["GAIA"]["id"], state["suites"]["GAIA"]["board"]), ("gaia", "gaia"))
        self.assertIn("WASP", state["blocked"])
        self.assertEqual(self.ask("GET", "/api/runs/one"), (200, '{"id": "one"}'))
        self.assertEqual(self.ask("GET", "/api/runs/../../secret")[0], 404)
        self.assertEqual(self.ask("GET", "/")[0], 404)

    def test_no_other_site_can_read_or_press(self):
        self.assertEqual(self.ask("GET", "/api/state", Host="evil.example")[0], 403)
        body = {"suite": "bu"}
        self.assertEqual(self.ask("POST", "/api/data", body)[0], 403)
        self.assertEqual(self.ask("POST", "/api/data", body, X_Sid_Bench="1", Origin="http://evil.example")[0], 403)
        self.assertEqual(self.ask("POST", "/api/data", body, X_Sid_Bench="1", Host="evil.example")[0], 403)
        self.assertEqual(self.ask("POST", "/api/data", body, X_Sid_Bench="1")[0], 200)

    def test_a_run_is_not_started_while_something_is_missing(self):
        status, said = self.ask("POST", "/api/run", {"suite": "webvoyager"}, X_Sid_Bench="1")
        self.assertEqual((status, self.started), (400, []))
        self.assertIn("OPENROUTER_API_KEY", said)
        self.assertEqual(self.ask("POST", "/api/run", {"suite": "none"}, X_Sid_Bench="1")[0], 400)
        self.assertEqual(self.ask("POST", "/api/run", [1], X_Sid_Bench="1")[0], 400)

    def test_settings_are_checked(self):
        suite = catalog.BY_ID["webvoyager"]
        self.assertEqual(engine.settings({}, suite),
                         {"tasks": None, "parallel": 1, "driving": "~deepseek/deepseek-flash-latest", "judge": suite.model})
        for bad in ({"tasks": "0"}, {"tasks": "1; rm"}, {"parallel": "13"}, {"driving": "a b"}, {"judge": "--help"}):
            with self.assertRaises(ValueError, msg=str(bad)):
                engine.settings(bad, suite)

    def test_nothing_is_served_from_a_repository(self):
        (self.root / ".git").mkdir()
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            self.assertEqual(engine.main(engine.arguments(["--out", str(self.root / "out")])), 1)
        self.assertIn("lies in a repository", said.getvalue())


if __name__ == "__main__":
    unittest.main()
