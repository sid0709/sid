"""BrowseComp (1,266 questions), asked and graded with the templates of its own `browsecomp_eval.py`, read from the
downloaded copy. The questions come encrypted and are only written, decrypted, under the run's folder."""

from __future__ import annotations

import base64
import csv
import hashlib
import re
from pathlib import Path

import judging


def decrypt(encrypted: str, password: str) -> str:
    """The benchmark's own scheme: XOR with the SHA-256 of the row's canary, repeated."""
    held = base64.b64decode(encrypted)
    key = hashlib.sha256(password.encode()).digest()
    key = (key * (len(held) // len(key) + 1))[: len(held)]
    return bytes(a ^ b for a, b in zip(held, key)).decode()


def load(data: Path) -> tuple[list[dict], int]:
    template = judging.constants(data / "browsecomp_eval.py")[("", "QUERY_TEMPLATE")]
    csv.field_size_limit(10_000_000)
    with open(data / "browse_comp_test_set.csv", encoding="utf-8", newline="") as file:
        rows = list(csv.DictReader(file))
    tasks = []
    for number, row in enumerate(rows):
        question = decrypt(row["problem"], row["canary"])
        tasks.append({"task_id": f"bc-{number:04}", "confirmed_task": template.format(Question=question),
                      "question": question, "answer": decrypt(row["answer"], row["canary"])})
    return tasks, len(tasks)


def judge(task: dict, trace: dict, folder: Path, data: Path, model: str, ask) -> dict:
    template = judging.constants(data / "browsecomp_eval.py")[("", "GRADER_TEMPLATE")]
    prompt = template.format(question=task["question"], correct_answer=task["answer"], response=trace["final_result"])
    reply = ask(model, None, prompt)
    # The benchmark's own reading: anything but a plain yes is no.
    found = re.search(r"correct: (yes|no)", reply)
    return {"score": 1.0 if found and found.group(1) == "yes" else 0.0, "reply": reply}
