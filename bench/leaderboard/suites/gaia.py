"""GAIA's validation set, scored by the leaderboard's rule: the final answer matches or it does not.

The data is gated on Hugging Face and may not be shared again. The runner takes no attached file, so tasks that come with
one are left out, and a run is therefore never the whole set."""

from __future__ import annotations

import re
import string
from pathlib import Path

ASKED = "\n\nEnd your answer with one line that reads `FINAL ANSWER: <answer>`, the answer as short as it can be."


def rows(path: Path) -> list[dict]:
    import pyarrow.parquet

    return pyarrow.parquet.read_table(path).to_pylist()


def load(data: Path) -> tuple[list[dict], int]:
    held = rows(data / "metadata.parquet")
    tasks = [{"task_id": row["task_id"], "confirmed_task": row["Question"] + ASKED, "answer": row["Final answer"]}
             for row in held if not row.get("file_name")]
    return tasks, len(held)


def normal(words: str, punctuation: bool = True) -> str:
    held = re.sub(r"\s", "", words).lower()
    return held.translate(str.maketrans("", "", string.punctuation)) if punctuation else held


def number(words: str) -> float | None:
    for mark in "$%,":
        words = words.replace(mark, "")
    try:
        return float(words)
    except ValueError:
        return None


def matches(said: str, truth: str) -> bool:
    """A number as a number, a list item by item, and words without spaces, case or punctuation."""
    try:
        return number(said) == float(truth)
    except ValueError:
        pass
    if not any(mark in truth for mark in ",;"):
        return normal(said) == normal(truth)
    wanted, given = re.split("[,;]", truth), re.split("[,;]", said)

    def same(mine: str, theirs: str) -> bool:
        try:
            return number(mine) == float(theirs)
        except ValueError:
            return normal(mine, False) == normal(theirs, False)

    return len(wanted) == len(given) and all(map(same, given, wanted))


def final(answer: str) -> str:
    """What stands after the last `FINAL ANSWER:`, else the whole answer."""
    found = re.findall(r"FINAL ANSWER:\s*(.+)", answer)
    return found[-1].strip().strip("*`") if found else answer.strip()


def judge(task: dict, trace: dict, folder: Path, data: Path, model: str, ask) -> dict:
    said = final(trace["final_result"])
    return {"score": 1.0 if matches(said, task["answer"]) else 0.0, "said": said}
