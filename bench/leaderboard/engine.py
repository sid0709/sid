#!/usr/bin/env python3
"""The engine behind the web app (`bench/web`): it keeps the runs, downloads a benchmark's data when asked
and starts what carries the tasks out. It speaks JSON, and to this computer only.

    python bench/leaderboard/engine.py

Runs are of the Sid app (`bench/sid_runner.py`), and they are paid. Data and scores are kept under `--out`
(`sid-bench` beside this checkout), which may not lie in a repository. The keys are read from `keys.env` there, or from
this process's environment."""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]

import boards  # noqa: E402
import bu_bench  # noqa: E402
import catalog  # noqa: E402
import fetch  # noqa: E402
import keys  # noqa: E402
import runs as stored  # noqa: E402

# A model as a provider names it.
MODEL = re.compile(r"[\w~][\w./:~-]{0,99}")
POSTS = ("/api/run", "/api/stop", "/api/continue", "/api/data")


def settings(asked: dict, suite: catalog.Suite) -> dict:
    """What a run is asked for, checked."""

    def count(name: str, default: int | None, most: int) -> int | None:
        value = asked.get(name)
        if value in (None, ""):
            return default
        if not re.fullmatch(r"\d{1,5}", str(value)) or not 1 <= int(value) <= most:
            raise ValueError(f"{name} must be a number from 1 to {most}.")
        return int(value)

    def model(name: str, default: str) -> str:
        value = str(asked.get(name) or default).strip()
        if value and not MODEL.fullmatch(value):
            raise ValueError(f"{value!r} is not a model's name.")
        return value

    # One Sid at a time unless more are asked for: each is a window of the app on this computer.
    return {"tasks": count("tasks", None, 100_000), "parallel": count("parallel", 1, 12),
            "driving": model("driving", "~deepseek/deepseek-flash-latest"),
            "judge": model("judge", suite.model) if suite.model else ""}


class Site:
    """What the web app asks and is told."""

    def __init__(self, root: Path, runs: stored.Runs | None = None, get=fetch.fetch, env=os.environ):
        self.root, self.env, self.get = root, env, get
        self.keys = keys.Keys(root / "keys.env", env, keys.sid_keys_file(env), keys.stored)
        self.runs = runs or stored.Runs(root)
        self.fetching: dict[str, str] = {}
        self.lock = threading.Lock()

    def state(self) -> dict:
        self.keys.load()
        suites = {}
        for suite in catalog.SUITES:
            suites[suite.family] = {
                "id": suite.id, "board": suite.board, "name": suite.name, "judge": suite.judge, "model": suite.model,
                "note": suite.note, "source": catalog.source(suite), "size": suite.size,
                "data": catalog.present(suite, self.root), "fetching": self.fetching.get(suite.data, ""),
                "needs": catalog.needs(suite, self.root, dict(self.env)),
            }
        return {"suites": suites, "blocked": catalog.BLOCKED, "runs": self.runs.listed(), "out": str(self.root)}

    def fetch(self, suite: catalog.Suite) -> None:
        with self.lock:
            if self.fetching.get(suite.data) == "going":
                return
            self.fetching[suite.data] = "going"

        def work() -> None:
            try:
                self.get(suite, self.root, dict(self.env))
                self.fetching.pop(suite.data, None)
            except Exception as error:  # Told on the page; the server goes on.
                self.fetching[suite.data] = str(error)[:300]

        threading.Thread(target=work, daemon=True).start()

    def act(self, path: str, asked: dict) -> None:
        self.keys.load()
        if path == "/api/stop":
            self.runs.stop(str(asked.get("run")))
            return
        suite = catalog.BY_ID.get(str(asked.get("suite")))
        if not suite:
            raise ValueError("There is no such benchmark.")
        if path == "/api/data":
            self.fetch(suite)
            return
        missing = catalog.needs(suite, self.root, dict(self.env))
        if missing:
            raise ValueError(" ".join(need["what"] for need in missing))
        if path == "/api/run":
            self.runs.start(suite, settings(asked, suite))
        else:
            self.runs.start(suite, {}, resume=str(asked.get("run")))


def handler(site: Site) -> type[BaseHTTPRequestHandler]:
    class Handler(BaseHTTPRequestHandler):
        def local(self) -> bool:
            """Asked by this computer by its own name: another site's name pointed here is turned away."""
            port = self.server.server_address[1]
            return self.headers.get("Host") in (f"127.0.0.1:{port}", f"localhost:{port}")

        def json(self, status: int, value: dict) -> None:
            body = json.dumps(value, ensure_ascii=False).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self) -> None:
            if not self.local():
                return self.json(403, {"error": "The engine answers this computer only."})
            if self.path == "/api/state":
                return self.json(200, site.state())
            if self.path.startswith("/api/runs/"):
                run = site.runs.detail(self.path.removeprefix("/api/runs/"))
                return self.json(200, run) if run else self.json(404, {"error": "There is no such run."})
            self.json(404, {"error": "Nothing is here."})

        def body(self) -> bytes:
            """What was sent, read before anything is refused: Windows resets a connection closed on unread bytes, and
            the refusal is lost with it."""
            length = self.headers.get("Content-Length") or "0"
            return self.rfile.read(min(int(length), 10_000)) if length.isdigit() else b""

        def do_POST(self) -> None:
            sent = self.body()
            # A header of the app's own, which another site cannot send without the server's leave, keeps the runs from
            # being started by anything else open in the browser.
            origin = self.headers.get("Origin")
            own = origin in (None, f"http://{self.headers.get('Host')}")
            if not (self.local() and own and self.headers.get("X-Sid-Bench") == "1"):
                return self.json(403, {"error": "The engine answers this computer only."})
            if self.path not in POSTS:
                return self.json(404, {"error": "Nothing is here."})
            try:
                asked = json.loads(sent or b"{}")
                if not isinstance(asked, dict):
                    raise ValueError("The request is not an object.")
                site.act(self.path, asked)
            except ValueError as error:
                return self.json(400, {"error": str(error)})
            self.json(200, {})

        def log_message(self, *args) -> None:
            pass

    return Handler


def arguments(given: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--port", type=int, default=8787)
    parser.add_argument("--out", type=Path, default=catalog.DATA_HOME, help="where data and scores are kept")
    return parser.parse_args(given)


def main(asked: argparse.Namespace) -> int:
    root = asked.out.expanduser().resolve()
    if bu_bench.in_repository(root):
        print(f"{root} lies in a repository, and the benchmarks ask not to publish their tasks.")
        return 1
    boards.load()  # A broken table fails here and not in the page.
    site = Site(root)
    site.keys.prepare()
    server = ThreadingHTTPServer(("127.0.0.1", asked.port), handler(site))
    print(f"Sid Bench engine on 127.0.0.1:{server.server_address[1]}; scores are kept in {root}.", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        site.runs.close()
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main(arguments()))
