#!/usr/bin/env python3
"""Recount the comparison's scores from the tables in features/*.md.

Prints each category's score, the coverage table (platform category excluded) and any
category whose written Score row disagrees. Yes = 1, Partial or Extension = 0.5, others 0.
Run it after changing a cell: `python3 docs/browser-comparison/score.py`.
"""
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
MARKS = {"✅": "yes", "🟡": "partial", "🧩": "extension", "🖼️": "ui", "—": "no", "❔": "unknown"}
EXCLUDED = "01-platform-and-basics.md"


def cells(line):
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


MAJORS = ("Chrome", "Edge", "Safari", "Firefox", "Brave")


def table(path, named=False):
    """The browsers, the feature rows and the written scores of one category file. With
    `named`, each row starts with its feature's name."""
    browsers, rows, written = None, [], None
    for line in path.read_text().splitlines():
        if line.startswith("| Feature |"):
            browsers = cells(line)[1:]
        elif browsers and line.startswith("| **Score**"):
            written = [int(cell.strip("*")) for cell in cells(line)[1:]]
            break
        elif browsers and line.startswith("| [") and len(cells(line)) == len(browsers) + 1:
            rows.append(cells(line) if named else cells(line)[1:])
    return browsers, rows, written


def gaps():
    """The features at least 4 of the five major browsers have and Sid lacks, by Sid's mark."""
    found = {}
    for path in sorted((HERE / "features").glob("*.md")):
        browsers, rows, _ = table(path, named=True)
        if not browsers:
            continue
        for row in rows:
            marks = dict(zip(browsers, (mark(cell) for cell in row[1:])))
            if sum(marks[b] == "yes" for b in MAJORS) >= 4 and marks["Sid"] != "yes":
                found.setdefault(marks["Sid"], []).append(row[0].split("](")[0].strip("["))
    for sid, names in found.items():
        print(f"\nSid {sid}: {len(names)}")
        for name in names:
            print(f"- {name}")


def mark(cell):
    for symbol, name in MARKS.items():
        if cell.startswith(symbol):
            return name
    return "unknown"


def score(marks):
    points = sum(1 if m == "yes" else 0.5 if m in ("partial", "extension") else 0 for m in marks)
    return points, len(marks)


def percent(points, total):
    # Round half up, as the written tables do.
    return int(points * 100 / total + 0.5) if total else 0


def main():
    totals, counts, problems = {}, {}, []
    for path in sorted((HERE / "features").glob("*.md")):
        browsers, rows, written = table(path)
        if not browsers:
            continue
        scores = []
        for column, browser in enumerate(browsers):
            marks = [mark(row[column]) for row in rows]
            points, total = score(marks)
            scores.append(percent(points, total))
            if path.name != EXCLUDED:
                kept = totals.setdefault(browser, [0, 0])
                kept[0] += points
                kept[1] += total
                tally = counts.setdefault(browser, dict.fromkeys(MARKS.values(), 0))
                for m in marks:
                    tally[m] += 1
        print(f"{path.name} ({len(rows)}): " + ", ".join(
            f"{browser} {value}" for browser, value in zip(browsers, scores)))
        if written and written != scores:
            problems.append(f"{path.name}: written {written}, counted {scores}")
    print("\nCoverage (platform excluded):")
    print("| Browser | ✅ Yes | 🟡 Partial | 🧩 Extension | 🖼️ UI only | — No | ❔ Unknown | Score |")
    for browser, (points, total) in totals.items():
        t = counts[browser]
        print(f"| {browser} | {t['yes']} | {t['partial']} | {t['extension']} | {t['ui']} | "
              f"{t['no']} | {t['unknown']} | {percent(points, total)} |")
    for problem in problems:
        print("MISMATCH", problem, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--gaps"]:
        gaps()
        sys.exit(0)
    sys.exit(main())
