"""What the open-data suites share when they score a run: a judge model reached through OpenRouter, the run's pictures
made ready for it, and the prompts a benchmark's own code holds."""

from __future__ import annotations

import ast
import json
import os
import time
import urllib.error
import urllib.request
import warnings
from pathlib import Path

URL = "https://openrouter.ai/api/v1/chat/completions"
TRIES = 3
# What a judge is given of a run's steps: the start and the end of a longer record. It is more than `evidence.ALL_STEPS`,
# as BU Bench's judge is: a record built to fit is not cut a second time.
MOST_STEPS = 700_000


def text(words: str) -> dict:
    return {"type": "text", "text": words}


def image(encoded: str) -> dict:
    """One picture of the screen, given as base64. A run keeps JPEG and PNG."""
    kind = "png" if encoded.startswith("iVBOR") else "jpeg"
    return {"type": "image_url", "image_url": {"url": f"data:image/{kind};base64,{encoded}"}}


def spread(items: list, most: int) -> list:
    """At most `most` of the items, evenly spaced, with the last one always kept."""
    if len(items) <= most:
        return items
    if most == 1:
        return items[-1:]
    return [items[round(at * (len(items) - 1) / (most - 1))] for at in range(most)]


def steps(trace: dict) -> str:
    """The run's steps, numbered as the judge is told of them."""
    whole = "\n".join(f"[step {number}]\n{step}" for number, step in enumerate(trace["agent_steps"], 1))
    if len(whole) <= MOST_STEPS:
        return whole
    half = MOST_STEPS // 2
    return f"{whole[:half]}\n[{len(whole) - MOST_STEPS} characters left out]\n{whole[-half:]}"


def pictures(trace: dict, most: int, labelled: bool = False) -> list[dict]:
    """The run's pictures as message parts, each with its step's number before it when `labelled`."""
    held = trace.get("screenshots_b64") or []
    places = trace.get("screenshot_steps") or [None] * len(held)
    parts = []
    for encoded, place in spread(list(zip(held, places)), most):
        if labelled:
            parts.append(text(f"[step {place}]"))
        parts.append(image(encoded))
    return parts


def ask(model: str, system: str | None, parts: list[dict] | str, *, effort: str | None = None,
        send=urllib.request.urlopen, wait=time.sleep) -> str:
    """One question to the judge, and its reply's text. A busy or failing server is asked again."""
    content = [text(parts)] if isinstance(parts, str) else parts
    messages = [{"role": "system", "content": system}] if system else []
    body = {"model": model, "messages": [*messages, {"role": "user", "content": content}]}
    if effort:
        body["reasoning"] = {"effort": effort}
    request = urllib.request.Request(
        URL, json.dumps(body).encode(),
        {"Authorization": f"Bearer {os.environ['OPENROUTER_API_KEY']}", "Content-Type": "application/json"},
    )
    for attempt in range(1, TRIES + 1):
        try:
            with send(request, timeout=600) as reply:
                said = json.load(reply)
            if said.get("choices"):
                return said["choices"][0]["message"]["content"] or ""
            failure = str(said.get("error") or said)[:300]
        except urllib.error.HTTPError as error:
            failure = f"HTTP {error.code}: {error.read().decode(errors='replace')[:300]}"
            if error.code != 429 and error.code < 500:
                break
        except (urllib.error.URLError, TimeoutError) as error:
            failure = str(error)
        if attempt < TRIES:
            wait(10 * attempt)
    raise RuntimeError(f"the judge did not answer: {failure}")


def reply_json(reply: str) -> dict:
    """The first JSON object in a reply, which may stand in words or a code fence."""
    decoder = json.JSONDecoder()
    at = reply.find("{")
    while at >= 0:
        try:
            value, _ = decoder.raw_decode(reply[at:])
            return value
        except json.JSONDecodeError:
            at = reply.find("{", at + 1)
    raise ValueError(f"the judge's reply holds no JSON: {reply[:200]}")


def constants(path: Path) -> dict[tuple[str, str], str]:
    """The texts a Python file assigns to a name, by (function, name); the function is empty at the top of the file.

    A benchmark's prompts are read this way from its own code, which is not run."""
    found: dict[tuple[str, str], str] = {}

    def literal(node: ast.expr) -> str | None:
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute) and node.func.attr == "strip" and not node.args:
            inner = literal(node.func.value)
            return None if inner is None else inner.strip()
        if isinstance(node, ast.Constant) and isinstance(node.value, str):
            return node.value
        return None

    def keep(where: str, nodes) -> None:
        for node in nodes:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                keep(node.name, node.body)
                continue
            if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name):
                value = literal(node.value)
                if value is not None:
                    found.setdefault((where, node.targets[0].id), value)
            keep(where, [child for child in ast.iter_child_nodes(node) if isinstance(child, ast.stmt)])

    with warnings.catch_warnings():
        # Another project's escapes are not this one's to report.
        warnings.simplefilter("ignore", SyntaxWarning)
        tree = ast.parse(path.read_text(encoding="utf-8"))
    keep("", tree.body)
    return found
