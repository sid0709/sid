"""Tasks that can no longer be done as they are written, put right when they are run. The downloaded data is never
changed, and what was changed is told of with each result.

Only two kinds are changed: a booking whose dates have passed (or lie further ahead than the sites sell), and a task
with no single right answer as worded. Questions about past events stay as they are, and so does BU Bench, whose past
dates are on purpose: its rubrics expect a run to say that the date has passed.

No task's text is kept here, only ids and the sentences added."""

from __future__ import annotations

import re
from datetime import date, timedelta
from pathlib import Path

# Sites sell about this far ahead, and a booking starting tomorrow is often gone.
FARTHEST, SOONEST, MOVED_TO = 300, 2, 14

STOP = " Stop at the step that asks for personal or payment details: reaching it completes the task."
# Nothing can be booked without the details of a person, which no run has.
NEEDS_A_PERSON = ("Apple--9", "Booking--6", "Booking--11", "Booking--13", "Booking--14", "Google Flights--0",
                  "Google Flights--20", "Google Flights--41")
CLARIFIED = {"ESPN--42": " If no conference games have been played yet this season, compare the overall records instead."}

MOVED = {"en": "dates moved to ones that can be booked", "ko": "예약할 수 있는 날짜로 옮김"}
TODAY = {"en": "\"today\" set to the day of the run", "ko": "\"오늘\"을 실행일로 바꿈"}
PERSON = {"en": "ends where personal details are asked for", "ko": "개인정보를 요구하는 단계까지로 함"}
WORDING = {"en": "ambiguity settled", "ko": "애매한 표현을 명확히 함"}

NAMES = ("January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
         "December")
MONTH = (r"(?:January|February|March|April|May|June|July|August|September|October|November|December"
         r"|(?:Jan|Feb|Mar|Apr|Aug|Sept|Sep|Oct|Nov|Dec)\b\.?)")
DAY = r"(?:3[01]|[12]\d|0?[1-9])(?!\d)"
SUFFIX = r"(?:st|nd|rd|th)?"
YEAR = r"(?:(?P<comma>,?\s+)(?P<year>20[12]\d)\b)?"
DATES = re.compile(
    rf"\b(?P<month>{MONTH})(?P<gap>\s+)(?P<day>{DAY})(?P<suffix>{SUFFIX})"
    rf"(?:(?P<dash>\s*[-–]\s*)(?P<last>{DAY})(?P<last_suffix>{SUFFIX}))?{YEAR}"
    rf"|\b(?P<day_b>{DAY})(?P<suffix_b>{SUFFIX})(?:(?P<dash_b>\s*[-–]\s*)(?P<last_b>{DAY})(?P<last_suffix_b>{SUFFIX}))?"
    rf"(?P<gap_b>\s+(?:of\s+)?)(?P<month_b>{MONTH})(?:(?P<comma_b>,?\s+)(?P<year_b>20[12]\d)\b)?"
    rf"|\b(?P<dd>\d{{1,2}})/(?P<mm>\d{{1,2}})/(?P<yyyy>20[12]\d)\b")


def number(month: str) -> int:
    return next(at for at, name in enumerate(NAMES, 1) if name.startswith(month[:3]))


def on(year: int, month: int, day: int) -> date:
    """That day, or the last of the month when the year has no such day."""
    while True:
        try:
            return date(year, month, day)
        except ValueError:
            day -= 1


def first_date(found: re.Match) -> tuple[int, int, int | None]:
    if found["dd"]:
        return int(found["mm"]), int(found["dd"]), int(found["yyyy"])
    month = number(found["month"] or found["month_b"])
    year = found["year"] or found["year_b"]
    return month, int(found["day"] or found["day_b"]), int(year) if year else None


def later(found: re.Match, days: int, years: int, start: int) -> str:
    """One written date, or span of two days, moved and written the way it was. `start` is the year it falls in."""
    month, day, year = first_date(found)
    begin = on((year or start) + years, month, day) + timedelta(days)
    if found["dd"]:
        return f"{begin.day:02}/{begin.month:02}/{begin.year}"
    before = found["month"] is not None
    mark = "" if before else "_b"
    written = found["month" + mark]
    name = lambda at: NAMES[at - 1] if written.rstrip(".") in NAMES else NAMES[at - 1][:3] + ("." if "." in written else "")
    ordinal = lambda at, had: "" if not had else "th" if 10 < at < 14 else {1: "st", 2: "nd", 3: "rd"}.get(at % 10, "th")
    first = f"{begin.day}{ordinal(begin.day, found['suffix' + mark])}"
    last = found["last" + mark]
    tail = f"{found['comma' + mark]}{begin.year}" if year else ""
    if not last:
        return f"{name(begin.month)}{found['gap']}{first}{tail}" if before else f"{first}{found['gap_b']}{name(begin.month)}{tail}"
    end = on((year or start) + years, month, int(last)) + timedelta(days)
    second = f"{end.day}{ordinal(end.day, found['last_suffix' + mark])}"
    if end.month != begin.month:
        return f"{name(begin.month)} {first} - {name(end.month)} {second}{tail}"
    span = f"{first}{found['dash' + mark]}{second}"
    return f"{name(begin.month)}{found['gap']}{span}{tail}" if before else f"{span}{found['gap_b']}{name(begin.month)}{tail}"


def moved(words: str, asof: date) -> str:
    """The request with its dates where they can be booked, all moved alike. The first date written leads: past dates
    that name a year take a later year, and keep their month and day; a date further ahead than the sites sell, which is
    one that names no year and has just gone by, is brought to two weeks from now."""
    found = list(DATES.finditer(words))
    if not found:
        return words
    month, day, year = first_date(found[0])
    # The year each date falls in: the one it names, else the next one named, else the next time it comes.
    named = [first_date(one)[2] for one in found]
    soonest = asof + timedelta(SOONEST)
    if year is None:
        year = next((one for one in named if one), None) or (soonest.year + (on(soonest.year, month, day) < soonest))
    years = 0
    while on(year + years, month, day) < soonest:
        years += 1
    start = on(year + years, month, day)
    days = (asof + timedelta(MOVED_TO) - start).days if (start - asof).days > FARTHEST else 0
    if not years and not days:
        return words
    pieces, at = [], 0
    for one, own in zip(found, named):
        its_month = first_date(one)[0]
        # A date with no year of its own that comes before the first in the calendar is in the year after.
        falls = own or year + (its_month < month)
        replaced = one.group(0) if not days and own is None else later(one, days, years, falls)
        pieces += [words[at:one.start()], replaced]
        at = one.end()
    return "".join(pieces) + words[at:]


def books(suite: str, task: dict) -> bool:
    """Whether the task books something for a day to come."""
    name = task["task_id"]
    if suite == "webvoyager":
        return name.startswith(("Booking--", "Google Flights--")) or name == "Apple--9"
    if suite == "mind2web":
        return bool(re.search(r"(?i)\b(book|reserve|flights?|hotel|check[- ]?in|reservation|appointment)\b", task["question"]))
    return False


def adjusted(suite: str, task: dict, asof: date) -> dict:
    """The task as it is to be run on `asof`: the same one when nothing is wrong with it, else a copy that says in
    `adjusted` what was changed."""
    words = task.get("question")
    if words is None:
        return task
    why, changed = [], words
    if books(suite, task):
        today = f"today ({NAMES[asof.month - 1]} {asof.day}, {asof.year})"
        changed, said = re.subn(rf"today \({MONTH}\s+\d{{1,2}},\s+20\d\d\)", today, changed)
        if said:
            why.append(TODAY)
        else:
            shifted = moved(changed, asof)
            if shifted != changed:
                changed, why = shifted, [MOVED]
    if suite == "webvoyager":
        if task["task_id"] in NEEDS_A_PERSON:
            changed, why = changed + STOP, [*why, PERSON]
        if task["task_id"] in CLARIFIED:
            changed, why = changed + CLARIFIED[task["task_id"]], [*why, WORDING]
    if changed == words:
        return task
    return {**task, "question": changed, "confirmed_task": task["confirmed_task"].replace(words, changed, 1), "adjusted": why}


def asof(folder: Path, today: date) -> date:
    """The day a run's tasks were put right for: kept with the run, so that going on with it asks the same."""
    kept = folder / "asof.txt"
    if kept.exists():
        return date.fromisoformat(kept.read_text(encoding="utf-8").strip())
    folder.mkdir(parents=True, exist_ok=True)
    kept.write_text(today.isoformat(), encoding="utf-8")
    return today
