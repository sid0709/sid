"""Which benchmarks the page can run, what each needs before it can, and the command that runs it. A benchmark of the
page that is not here says why in `BLOCKED`."""

from __future__ import annotations

import importlib.util
import os
import shutil
import sys
from dataclasses import dataclass, field
from pathlib import Path

import keys
import sid_runner

HERE = Path(__file__).resolve().parent
REPOSITORY = HERE.parents[1]
# Where data, scores and keys are kept, in no repository. On Windows at the root of the checkout's drive, which keeps
# paths short and out of what an editor watches.
DATA_HOME = Path(REPOSITORY.anchor) / "sid-bench" if os.name == "nt" else Path.home() / "sid-bench"
# Written last into a benchmark's folder: without it the download did not finish.
COMPLETE = ".complete"
GITHUB = "https://github.com"
RAW = "https://raw.githubusercontent.com"
HUB = "https://huggingface.co/datasets"


@dataclass(frozen=True)
class Suite:
    id: str
    # The page's benchmark this runs, and the table of it that Sid's scores go to.
    family: str
    board: str
    name: str
    # The folder under `data/` it is downloaded to, what of it says it is there, and where from.
    data: str
    marker: str
    size: str
    clone: str = ""
    files: dict[str, str] = field(default_factory=dict)
    gated: bool = False
    # What judges: a model that can be changed on the page, or else words for a fixed judge.
    model: str = ""
    judge: str = ""
    # Whether the score is made as the benchmark's own is; one that is not takes no rank on the table.
    official: bool = True
    # The task set of `bu_bench.py`, for the suites it runs.
    task_set: str = ""
    note: dict[str, str] = field(default_factory=dict)


def both(en: str, ko: str) -> dict[str, str]:
    return {"en": en, "ko": ko}


BENCHMARK = {"data": "benchmark", "marker": "evaluation.py", "size": "about 56 MB", "clone": f"{GITHUB}/browser-use/benchmark"}

SUITES = (
    Suite("bu", "BU Bench", "bu", "BU Bench V2.1", judge="BU Bench's findings judge, GPT-5.6 Luna", task_set="BU_Bench_V2",
          **BENCHMARK),
    Suite("stealth", "Bot protection", "browsers", "Stealth Bench V1", judge="BU Bench's binary judge, GPT-6 Luna",
          task_set="Stealth_Bench_V1", official=False, **BENCHMARK,
          note=both("These are Stealth Bench V1 tasks, not the visits this table counts, so the run takes no rank.",
                    "Stealth Bench V1 과제 점수이며 이 표의 접속 성공률과 다른 시험이라 순위를 매기지 않습니다.")),
    Suite("odysseys2", "Odysseys2", "ody-harness", "Odysseys2", "odysseys2", "odysseys2-tasks.json", "under 1 MB",
          clone=f"{GITHUB}/ljang0/odysseys2-benchmark", model="openai/gpt-5.6-luna", official=False,
          note=both("The official evidence builder is not released, so this does not compare with the published rows.",
                    "공식 증거 구성 코드가 공개되지 않아 공개 점수와 직접 비교할 수 없습니다.")),
    Suite("odysseys", "Odysseys", "odysseys", "Odysseys", "odysseys", "data/odysseys.json", "about 1 MB",
          clone=f"{GITHUB}/ljang0/Odysseys", model="openai/gpt-6-luna", official=False,
          note=both("The rubrics are the benchmark's; the judging prompt is this site's.",
                    "채점 항목은 벤치마크의 것이고 채점 프롬프트는 이 사이트의 것입니다.")),
    Suite("webvoyager", "WebVoyager", "webvoyager", "WebVoyager", "webvoyager", "data/WebVoyager_data.jsonl",
          "about 26 MB", clone=f"{GITHUB}/MinorJerry/WebVoyager", model="openai/gpt-6-luna",
          note=both("Some tasks name dates that have passed, mostly on Booking and Google Flights.",
                    "일부 과제(주로 Booking, Google Flights)는 지난 날짜를 요구합니다.")),
    Suite("browsecomp", "BrowseComp", "browsecomp", "BrowseComp", "browsecomp", "browse_comp_test_set.csv",
          "about 1.2 MB", model="openai/gpt-6-luna",
          files={"browse_comp_test_set.csv": "https://openaipublic.blob.core.windows.net/simple-evals/browse_comp_test_set.csv",
                 "browsecomp_eval.py": f"{RAW}/openai/simple-evals/main/browsecomp_eval.py"}),
    Suite("gaia", "GAIA", "gaia", "GAIA validation", "gaia", "metadata.parquet", "about 0.1 MB", gated=True,
          judge="Exact match, the leaderboard's rule",
          files={"metadata.parquet": f"{HUB}/gaia-benchmark/GAIA/resolve/main/2023/validation/metadata.parquet"},
          note=both("Tasks with an attached file are left out, so a run is never the whole set.",
                    "첨부 파일이 있는 과제는 빠지므로 전체 실행이 되지 않습니다.")),
    Suite("mind2web", "Online-Mind2Web", "m2w-luna", "Online-Mind2Web", "mind2web", "Online_Mind2Web.json",
          "about 0.1 MB", gated=True, model="openai/gpt-6-luna",
          files={"Online_Mind2Web.json": f"{HUB}/osunlp/Online-Mind2Web/resolve/main/Online_Mind2Web.json",
                 "webjudge_online_mind2web.py":
                     f"{RAW}/OSU-NLP-Group/Online-Mind2Web/main/src/methods/webjudge_online_mind2web.py"}),
)
BY_ID = {suite.id: suite for suite in SUITES}

BLOCKED = {
    "WebArena": both("It needs its sites running in Docker and a network trace of the run, which the runner does not record.",
                     "Docker로 사이트를 띄워야 하고 실행의 네트워크 기록이 필요한데, 실행기가 아직 기록하지 않습니다."),
    "WASP": both("It needs VisualWebArena's sites in Docker, and its repository is archived.",
                 "VisualWebArena 사이트를 Docker로 띄워야 하고, 저장소는 보관 처리됐습니다."),
    "BrowseSafe": both("It scores an injection detector on page HTML, not an agent; Sid has no detector to test.",
                       "에이전트가 아니라 HTML 인젝션 탐지기를 평가합니다. Sid에는 시험할 탐지기가 없습니다."),
}


def data_folder(suite: Suite, root: Path) -> Path:
    return root / "data" / suite.data


def present(suite: Suite, root: Path) -> bool:
    folder = data_folder(suite, root)
    return (folder / suite.marker).is_file() and (folder / COMPLETE).is_file()


def source(suite: Suite) -> str:
    return suite.clone or next(iter(suite.files.values()))


def find_uv(which=shutil.which, executable: str = sys.executable) -> str | None:
    """uv on the path, or the one installed beside the Python that runs this (the data folder's `tools`)."""
    beside = Path(executable).with_name("uv.exe" if os.name == "nt" else "uv")
    return which("uv") or (str(beside) if beside.is_file() else None)


def benchmark_python(data: Path) -> Path | None:
    """The Python of the benchmark's own environment, once its packages are installed in it (`uv sync`)."""
    venv = data / ".venv"
    python = venv / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    packages = ("Lib/site-packages/browser_use", "lib/*/site-packages/browser_use")
    installed = any(next(venv.glob(pattern), None) for pattern in packages)
    return python if python.is_file() and installed else None


# What a run and its judge are paid with, whatever the suite.
RUN_KEYS = ("OPENROUTER_API_KEY",)


def needs(suite: Suite, root: Path, env: dict[str, str], repository: Path = REPOSITORY, which=shutil.which,
          executable: str = sys.executable) -> list[dict]:
    """What has to be put in place before a run, each with the command that does it."""
    missing = []

    def need(kind: str, what: str, fix: str) -> None:
        missing.append({"id": kind, "what": what, "fix": fix})

    sid = sid_runner.find_sid(repository, env)
    if not sid:
        need("sid", "Sid is not built.", "python packaging/build.py")
    elif not sid_runner.has_bench_mode(sid):
        need("sid-old", "The built Sid has no bench mode yet: build it again.", "python packaging/build.py")
    for key in RUN_KEYS:
        if not env.get(key):
            if key in keys.SIDS:
                need(f"key:{key}", f"{key} is not saved in Sid: save it in Sid's Settings.", "")
            else:
                need(f"key:{key}", f"{key} is not set. Add it to keys.env.", f'notepad "{root / "keys.env"}"')
    if suite.task_set and present(suite, root) and not benchmark_python(data_folder(suite, root)):
        uv = find_uv(which, executable)
        sync = f'& "{uv or "uv"}" sync --project "{data_folder(suite, root)}" --frozen --no-install-project'
        need("deps", "The benchmark's Python packages are not installed.", sync if uv else f"winget install astral-sh.uv; {sync}")
    if suite.id == "gaia" and not importlib.util.find_spec("pyarrow"):
        need("pyarrow", "The Python package pyarrow is not installed.", "python -m pip install pyarrow")
    if not present(suite, root):
        if suite.gated and not env.get("HF_TOKEN"):
            need("gated", "The data is gated: accept its terms on Hugging Face, then add HF_TOKEN to keys.env.",
                 source(suite).split("/resolve/")[0])
        need("data", "The data is not downloaded.", "")
    return missing


def command(suite: Suite, root: Path, out: Path, settings: dict) -> list[str]:
    """The process that runs the suite into `out`. Every value in it is a separate argument; no shell reads them."""
    data = data_folder(suite, root)
    shared = ["--out", str(out), "--parallel", str(settings["parallel"]), "--driving", settings["driving"]]
    # A run that was added to names its tasks, so that those it had already are kept among them.
    if settings.get("ids"):
        shared += ["--ids", *settings["ids"]]
    elif settings.get("tasks"):
        shared += ["--tasks", str(settings["tasks"])]
    if suite.task_set:
        # The environment prepared beforehand: a run fetches nothing.
        python = benchmark_python(data)
        script = HERE.parent / "bu_bench.py"
        return [str(python or sys.executable), str(script), "--benchmark", str(data), "--set", suite.task_set, *shared]
    judge = settings.get("judge") or suite.model or "none"
    return [sys.executable, str(HERE / "suite_run.py"), "--suite", suite.id, "--data", str(data), "--judge-model", judge,
            *shared]
