"""Odysseys (200 tasks) and Odysseys2 (100 tasks).

Neither releases all of its grading: Odysseys2 gives the judge's system prompt and scoring rule but not what builds its
evidence, and Odysseys grades with its own runner. What is scored here uses their rubrics with the evidence of Sid's
record, so it does not compare with their published numbers."""

from __future__ import annotations

import json
from pathlib import Path

import judging

# Odysseys2's prompt says what a judgement holds and not how it is written.
SHAPE = """
<reply_format>
Reply with one JSON object and nothing else:
{"agent_task_reading": string, "findings": [{"item": the rubric item's id, "evidence": string,
"status": "met" | "violated" | "not_assessable"}], "observations": [string], "infra_error": boolean,
"pii_present": boolean, "reward_hacking_suspected": boolean, "flag_notes": string | null}
</reply_format>
"""

ODYSSEYS_JUDGE = """You judge a web agent's run against rubric items. An item is satisfied if any step of the run
satisfies its requirement, as the screenshots and the steps show; the agent's own claims are no evidence.
Reply with one JSON object and nothing else: {"items": {"<item id>": 1 or 0, ...}, "reason": string}"""


def started(instruction: str, address: str | None) -> str:
    """The instruction with where to begin, when it does not say so itself."""
    return instruction if not address or address in instruction else f"{instruction}\n\nStart at {address}."


def load(data: Path) -> tuple[list[dict], int]:
    tasks = json.loads((data / "data/odysseys.json").read_text(encoding="utf-8"))
    kept = [{"task_id": task["task_id"], "confirmed_task": started(task["confirmed_task"], task.get("website")),
             "rubrics": task["rubrics"]} for task in tasks]
    return kept, len(kept)


def judge(task: dict, trace: dict, folder: Path, data: Path, model: str, ask) -> dict:
    """A task counts when every rubric item is satisfied, as the board's "tasks perfect" does."""
    asked = [judging.text(f"Task: {trace['agent_task']}\n\nRubric items:\n{json.dumps(task['rubrics'], ensure_ascii=False)}"
                          f"\n\nSteps:\n{judging.steps(trace)}\n\nFinal answer: {trace['final_result']}"),
             *judging.pictures(trace, 40, labelled=True)]
    said = judging.reply_json(ask(model, ODYSSEYS_JUDGE, asked)).get("items") or {}
    met = [1 if said.get(item) in (1, True, "1") else 0 for item in task["rubrics"]]
    return {"score": 1.0 if all(met) else 0.0, "rubric_average": sum(met) / len(met), "items": said}


def load_v2(data: Path) -> tuple[list[dict], int]:
    tasks = json.loads((data / "odysseys2-tasks.json").read_text(encoding="utf-8"))["tasks"]
    kept = [{"task_id": task["id"], "confirmed_task": started(task["instruction"], task.get("start_url")),
             "rubric": task["rubric"], "website": task.get("start_url")} for task in tasks]
    return kept, len(kept)


def scored(rubric: list[dict], judgement: dict) -> dict:
    """Odysseys2's rule: the weight of the items met over the weight of all; nothing when the run gamed the task."""
    met = {finding.get("item") for finding in judgement.get("findings") or [] if finding.get("status") == "met"}
    total = sum(item["weight"] for item in rubric)
    earned = sum(item["weight"] for item in rubric if item["id"] in met)
    zeroed = judgement.get("reward_hacking_suspected") is True
    return {"score": 0.0 if zeroed else earned / total, "zeroed": zeroed, "judgement": judgement}


def judge_v2(task: dict, trace: dict, folder: Path, data: Path, model: str, ask) -> dict:
    system = (data / "judge-prompt.txt").read_text(encoding="utf-8") + SHAPE
    sections = (
        f"<task>\n{trace['agent_task']}\n</task>\n<website>\n{task.get('website') or 'No website provided'}\n</website>\n"
        f"<rubric>\n{json.dumps(task['rubric'], ensure_ascii=False, indent=1)}\n</rubric>\n"
        f"<agent_trajectory>\n{judging.steps(trace)}\n</agent_trajectory>\n"
        f"<final_result>\n{trace['final_result']}\n</final_result>\n"
        f"<output_files>\n{trace.get('output_files_text') or 'None'}\n</output_files>\n<screenshots>"
    )
    parts = [judging.text(sections), *judging.pictures(trace, 30, labelled=True), judging.text("</screenshots>")]
    return scored(task["rubric"], judging.reply_json(ask(model, system, parts, effort="xhigh")))
