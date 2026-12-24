"""Online-Mind2Web (300 tasks), judged by WebJudge's three steps with the prompts of its own code, read from the
downloaded copy: the task's key points, then each picture scored from 1 to 5, then one verdict on those that matter."""

from __future__ import annotations

import base64
import json
import re
from pathlib import Path

import judging

PROMPTS = "webjudge_online_mind2web.py"
# `script/eval.sh`: a picture scored this or higher is shown to the final judge, fifty at most.
THRESHOLD = 3
MOST = 50


def load(data: Path) -> tuple[list[dict], int]:
    entries = json.loads((data / "Online_Mind2Web.json").read_text(encoding="utf-8"))
    kept = [{"task_id": entry["task_id"],
             "confirmed_task": f"{entry['confirmed_task']}\n\nStart at {entry['website']}.",
             "question": entry["confirmed_task"]} for entry in entries]
    return kept, len(kept)


def record(folder: Path) -> tuple[list[str], list[str]]:
    """The run's actions in words, one to a line, and its pictures."""
    import evidence  # `bu_bench.py`'s neighbour, on the path once a suite is run

    outcome = json.loads((folder / "outcome.json").read_text(encoding="utf-8"))
    actions, pictures = [], []
    for leg in evidence.legs(outcome):
        for entry in evidence.entries(leg):
            step = json.loads(entry.read_text(encoding="utf-8"))
            for action in step.get("actions") or []:
                words = [action.get(key) for key in ("kind", "label", "text", "url")]
                actions.append(" ".join(str(word) for word in words if word))
            pictures += [path for path in (entry.with_suffix(".jpg"), entry.with_suffix(".png")) if path.exists()]
        closing = leg / "closing.jpg"
        if closing.exists():
            pictures.append(closing)
    return actions, [base64.b64encode(path.read_bytes()).decode() for path in judging.spread(pictures, MOST)]


def key_points(reply: str) -> str:
    held = reply.split("**Key Points**:")[-1] if "**Key Points**:" in reply else reply.split("Key Points:")[-1]
    return "\n".join(line.lstrip() for line in held.splitlines() if line.strip())


def picture_score(reply: str) -> tuple[int, str]:
    """The score a picture was given and the judge's reason for it."""
    after = reply.split("Score", 1)
    found = re.findall(r"[1-5]", after[1]) if len(after) > 1 else []
    reason = reply.split("**Reasoning**:")[-1].strip().split("\n\n")[0].replace("\n", " ")
    return (int(found[0]) if found else 0), reason


def judge(task: dict, trace: dict, folder: Path, data: Path, model: str, ask) -> dict:
    prompts = judging.constants(data / PROMPTS)

    def asked(function: str, name: str) -> str:
        return prompts[(function, name)]

    points = key_points(ask(model, asked("identify_key_points", "system_msg"),
                            asked("identify_key_points", "prompt").format(task=task["question"])))
    actions, held = record(folder)
    kept, reasons = [], []
    for encoded in held:
        words = asked("judge_image", "prompt").format(task=task["question"], key_points=points)
        reply = ask(model, asked("judge_image", "system_msg"), [judging.text(words), judging.image(encoded)])
        score, reason = picture_score(reply)
        if score >= THRESHOLD:
            kept.append(judging.image(encoded))
            if reason:
                reasons.append(reason)
    numbered = lambda lines: "\n".join(f"{at}. {line}" for at, line in enumerate(lines, 1))
    words = asked("WebJudge_Online_Mind2Web_eval", "prompt").format(
        task=task["question"], key_points=points, last_actions=numbered(actions), thoughts=numbered(reasons))
    reply = ask(model, asked("WebJudge_Online_Mind2Web_eval", "system_msg"), [judging.text(words), *kept])
    status = re.findall(r"status:\W*(success|failure)", reply, re.I)
    if not status:
        raise ValueError(f"the judge gave no verdict: {reply[-200:]}")
    return {"score": 1.0 if status[-1].lower() == "success" else 0.0, "reply": reply, "key_points": points}
