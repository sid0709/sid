"""The published boards: `published/boards.json` describes each one, `published/families.json` explains each benchmark, and
`published/<id>.psv` holds a board's rows as read from the source, one per line, `|` between the columns the first line
names. Every row names its `model` and `harness`: empty where the source states none, `n/a` where there is none."""

from __future__ import annotations

import json
from pathlib import Path

PUBLISHED = Path(__file__).resolve().parent / "published"
NUMBERS = frozenset(
    "score cost minutes perfect zeroed oldJudge easy medium hard intermediate utility precision recall balanced refusals "
    "accuracy falsePositives seed answer state intercepted".split()
)
# Which maker a row's card is tinted as, by a word in its maker or name. The first that fits wins.
MAKERS = (
    ("browseruse", ("browser use", "browser-use", "browsercode", "bu fast")),
    ("anthropic", ("anthropic", "claude", "opus", "sonnet", "haiku", "fable")),
    ("openai", ("openai", "gpt", "o1", "o3", "o4-mini")),
    ("google", ("google", "gemini", "gemma", "deepmind")),
    ("deepseek", ("deepseek",)),
    ("moonshot", ("moonshot", "kimi")),
    ("xai", ("xai", "x-ai", "grok")),
    ("alibaba", ("alibaba", "qwen")),
    ("zai", ("z.ai", "zhipu", "glm")),
    ("microsoft", ("microsoft",)),
)


def provider(row: dict) -> str:
    """The maker of a row's model, or else of the row itself, or `other`."""
    for named in (row.get("model", ""), f"{row.get('org', '')} {row.get('harness', '')}"):
        words = f" {named} ".lower().replace("/", " ").replace("(", " ")
        for maker, marks in MAKERS:
            if any(f" {mark}" in words for mark in marks):
                return maker
    return "other"


def parsed(text: str) -> list[dict]:
    """The rows of one `.psv` file. An empty column is left out of its row."""
    lines = [line for line in text.splitlines() if line]
    names = lines[0].split("|")
    rows = []
    for number, line in enumerate(lines[1:], 2):
        values = line.split("|")
        if len(values) != len(names):
            raise ValueError(f"line {number} has {len(values)} columns, not {len(names)}: {line}")
        row = {}
        for name, value in zip(names, values):
            if name in ("model", "harness"):
                row[name] = value
            elif not value:
                continue
            elif name == "self":
                row["selfReported"] = True
            elif name == "unranked":
                row["unranked"] = True
            else:
                row[name] = float(value) if name in NUMBERS else value
        rows.append(row)
    return rows


def load(folder: Path = PUBLISHED) -> dict:
    """Every board with its rows."""
    published = json.loads((folder / "boards.json").read_text(encoding="utf-8"))
    published["families"] = json.loads((folder / "families.json").read_text(encoding="utf-8"))
    for board in published["boards"]:
        rows = parsed((folder / f"{board['id']}.psv").read_text(encoding="utf-8"))
        board["rows"] = [{**row, "provider": provider(row), "id": f"{board['id']}:{at}"} for at, row in enumerate(rows)]
    return published
