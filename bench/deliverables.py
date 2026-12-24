"""The files a run left as its result, as text a judge can read.

Sid keeps what an agent writes, saves or downloads in the chat's own folder. A judge opens no file: it is given the names and
the words, and a long file is cut in its middle with the cut said."""

from __future__ import annotations

import re
import shutil
import zipfile
from pathlib import Path
from xml.etree import ElementTree

# Of one file, and of all of them: what a judge is given beside the steps of the run.
MOST_OF_ONE, MOST_OF_ALL = 60_000, 200_000
# A larger file is named and not kept: a download is no result to be read.
LARGEST = 50_000_000
WORDS = {".txt", ".md", ".csv", ".tsv", ".json", ".jsonl", ".html", ".htm", ".xml", ".yaml", ".yml", ".py", ".js", ".sql"}
SHEET = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
DOCUMENT = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"


def keep(chats: Path, into: Path) -> Path | None:
    """Copies the files of the chats of a profile that is about to be removed. None when there is none."""
    folders = [folder for folder in chats.iterdir() if folder.is_dir()] if chats.is_dir() else []
    files = [(folder, path) for folder in folders for path in folder.rglob("*") if path.is_file() and path.stat().st_size <= LARGEST]
    for folder, path in files:
        to = into / path.relative_to(folder)
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, to)
    return into if files else None


def text(folder: Path | None) -> str | None:
    """Every kept file with its words, as far as they fit. None when the run left no file."""
    files = sorted(path for path in folder.rglob("*") if path.is_file()) if folder and folder.is_dir() else []
    parts, left = [], MOST_OF_ALL
    for path in files:
        words = read(path)
        body = cut(words, min(MOST_OF_ONE, max(left, 0))) if words is not None else "[not text; its name and size only]"
        left -= len(body)
        parts.append(f"=== {path.relative_to(folder).as_posix()} ({path.stat().st_size} bytes)\n{body}")
    return "\n\n".join(parts) or None


def cut(words: str, most: int) -> str:
    if len(words) <= most:
        return words
    half = most // 2
    return f"{words[:half]}\n[{len(words) - 2 * half} characters left out]\n{words[len(words) - half:]}"


def read(path: Path) -> str | None:
    """A file's words, or None for a kind that holds none here (a picture, a PDF, an archive)."""
    kind = path.suffix.lower()
    try:
        if kind == ".xlsx":
            return workbook(path)
        if kind == ".docx":
            return document(path)
        return path.read_text(encoding="utf-8-sig", errors="replace") if kind in WORDS else None
    except (OSError, KeyError, zipfile.BadZipFile, ElementTree.ParseError) as error:
        return f"[could not be read: {type(error).__name__}]"


def workbook(path: Path) -> str:
    """Each sheet by its name, a row to a line with tabs between the cells; a cell with a formula says it."""
    with zipfile.ZipFile(path) as book:
        names = set(book.namelist())
        shared = []
        if "xl/sharedStrings.xml" in names:
            shared = ["".join(part.text or "" for part in item.iter(f"{SHEET}t")) for item in ElementTree.fromstring(book.read("xl/sharedStrings.xml"))]
        titles = [sheet.get("name", "") for sheet in ElementTree.fromstring(book.read("xl/workbook.xml")).iter(f"{SHEET}sheet")]
        sheets = sorted((name for name in names if re.fullmatch(r"xl/worksheets/sheet\d+\.xml", name)), key=lambda name: int(re.findall(r"\d+", name)[-1]))
        out = []
        for at, name in enumerate(sheets):
            out.append(f"[sheet {titles[at] if at < len(titles) else at + 1}]")
            for row in ElementTree.fromstring(book.read(name)).iter(f"{SHEET}row"):
                out.append("\t".join(cell(one, shared) for one in row.iter(f"{SHEET}c")))
    return "\n".join(out)


def cell(one: ElementTree.Element, shared: list[str]) -> str:
    value, formula = one.findtext(f"{SHEET}v"), one.findtext(f"{SHEET}f")
    if one.get("t") == "s" and value is not None and value.isdigit() and int(value) < len(shared):
        value = shared[int(value)]
    elif one.get("t") == "inlineStr":
        value = "".join(part.text or "" for part in one.iter(f"{SHEET}t"))
    return f"{value or ''} (={formula})" if formula else value or ""


def document(path: Path) -> str:
    with zipfile.ZipFile(path) as held:
        body = ElementTree.fromstring(held.read("word/document.xml"))
    return "\n".join("".join(part.text or "" for part in paragraph.iter(f"{DOCUMENT}t")) for paragraph in body.iter(f"{DOCUMENT}p"))
