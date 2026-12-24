"""WebVoyager (643 tasks), judged with the prompt of its own `evaluation/auto_eval.py`, read from the downloaded copy.

The paper judged with GPT-4V, which is retired, so the model differs."""

from __future__ import annotations

import json
from pathlib import Path

import judging

# `evaluation/run_eval.sh` attaches the last 15 pictures.
PICTURES = 15


def load(data: Path) -> tuple[list[dict], int]:
    lines = (data / "data/WebVoyager_data.jsonl").read_text(encoding="utf-8").splitlines()
    tasks = [json.loads(line) for line in lines if line.strip()]
    kept = [{"task_id": task["id"], "confirmed_task": f"{task['ques']}\n\nStart at {task['web']}.", "question": task["ques"]}
            for task in tasks]
    return kept, len(kept)


def verdict(reply: str) -> float:
    if "NOT SUCCESS" in reply:
        return 0.0
    if "SUCCESS" in reply:
        return 1.0
    raise ValueError(f"the judge gave no verdict: {reply[-200:]}")


def judge(task: dict, trace: dict, folder: Path, data: Path, model: str, ask) -> dict:
    prompts = judging.constants(data / "evaluation/auto_eval.py")
    held = trace.get("screenshots_b64") or []
    shown = [judging.image(encoded) for encoded in held[-PICTURES:]]
    words = (prompts[("", "USER_PROMPT")].replace("<task>", task["question"])
             .replace("<answer>", trace["final_result"]).replace("<num>", str(len(shown))))
    parts = [judging.text(words), *shown, judging.text("Your verdict:\n")]
    reply = ask(model, prompts[("", "SYSTEM_PROMPT")], parts)
    return {"score": verdict(reply), "reply": reply}
