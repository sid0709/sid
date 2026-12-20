"""A .DS_Store file: what Finder keeps about how a folder looks. The disk image writes one so that its window opens at
the right size, with no toolbar or sidebar, its picture behind the icons and each icon in its place (packaging/macos/
dmg.py), without asking Finder to arrange it and without a third-party module.

The format is the one Mark Mentovai and Wim Lewis described and the `ds_store` Python module reads and writes: a
"buddy allocator" file whose blocks are found through the table in its root block. The table of contents names one
B-tree of records ("DSDB"), and a record is a file name, a four-letter code and a typed value. The image's few records
fit in one page, so the tree here is a single leaf, as Finder's own file for a small folder is.
"""
from __future__ import annotations

import plistlib
import struct
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Sequence, Union

PAGE_SIZE = 4096
# The sixteen bytes Finder writes after the root block's address; `ds_store` copies them as well.
HEADER_TAIL = bytes.fromhex("0000100c000000870000200b00000000")

# Where the blocks stand in the allocator's space (file offset = allocator offset + 4): the header takes the first
# 32 bytes, the B-tree's head the next 32, the root block 2048 bytes at 2048 and the leaf a page at 4096. Every other
# piece of the 2 GiB space is free, one block of each width that the splitting left over.
HEADER_BLOCK = (0, 5)
TREE_HEAD = (32, 5)
ROOT = (2048, 11)
LEAF = (4096, 12)
FREE_WIDTHS = (6, 7, 8, 9, 10) + tuple(range(13, 31))

Value = Union[int, bool, bytes, str]


@dataclass(frozen=True)
class Record:
    """One record: the file it is about ("." for the folder itself), its code, its type and its value."""

    name: str
    code: bytes
    kind: bytes
    value: Value

    def key(self):
        """Finder keeps records in the order of their file names, case aside, then their codes."""
        return (self.name.lower(), self.code)

    def encode(self) -> bytes:
        name = self.name.encode("utf-16-be")
        head = struct.pack(">I", len(name) // 2) + name + self.code + self.kind
        if self.kind == b"long":
            return head + struct.pack(">I", self.value)
        if self.kind == b"bool":
            return head + struct.pack(">?", self.value)
        if self.kind == b"type":
            return head + self.value
        if self.kind == b"blob":
            return head + struct.pack(">I", len(self.value)) + self.value
        if self.kind == b"ustr":
            text = self.value.encode("utf-16-be")
            return head + struct.pack(">I", len(text) // 2) + text
        raise ValueError(f"a .DS_Store record cannot be of type {self.kind!r}")


def plist_record(name: str, code: bytes, value: Dict[str, object]) -> Record:
    """A record whose value is a property list, kept as a binary plist in a blob (bwsp, icvp)."""
    return Record(name, code, b"blob", plistlib.dumps(value, fmt=plistlib.FMT_BINARY))


def icon_location(name: str, x: int, y: int) -> Record:
    """Where the icon of `name` stands: the centre of the icon, in points from the window's top left."""
    return Record(name, b"Iloc", b"blob", struct.pack(">IIII", x, y, 0xFFFFFFFF, 0xFFFF0000))


def address(block) -> int:
    """A block's entry in the root table: its offset with log2 of its size in the low five bits."""
    offset, width = block
    return offset | width


def leaf(records: Sequence[Record]) -> bytes:
    """The one page of the tree: a leaf (no child pointer) with the records in Finder's order."""
    body = b"".join(record.encode() for record in sorted(records, key=Record.key))
    page = struct.pack(">II", 0, len(records)) + body
    if len(page) > PAGE_SIZE:
        raise ValueError("these records do not fit in one page of a .DS_Store")
    return page.ljust(PAGE_SIZE, b"\0")


def root_block() -> bytes:
    """The allocator's table of blocks (the root itself, the tree's head, the leaf), its table of contents and its free
    lists, one per width."""
    offsets = [address(ROOT), address(TREE_HEAD), address(LEAF)]
    data = struct.pack(">II", len(offsets), 0)
    data += struct.pack(">256I", *(offsets + [0] * (256 - len(offsets))))
    data += struct.pack(">IB4sI", 1, 4, b"DSDB", 1)
    for width in range(32):
        free = [1 << width] if width in FREE_WIDTHS else []
        data += struct.pack(f">I{len(free)}I", len(free), *free)
    if len(data) > 1 << ROOT[1]:
        raise ValueError("the root block does not fit its place")
    return data


def contents(records: Sequence[Record]) -> bytes:
    """The bytes of a .DS_Store holding `records`."""
    blocks = {
        HEADER_BLOCK: b"",
        TREE_HEAD: struct.pack(">IIIII", 2, 0, len(records), 1, PAGE_SIZE),
        ROOT: root_block(),
        LEAF: leaf(records),
    }
    end = LEAF[0] + (1 << LEAF[1])
    data = bytearray(4 + end)
    for (offset, _), block in blocks.items():
        data[4 + offset:4 + offset + len(block)] = block
    root_offset, root_width = ROOT
    data[0:36] = struct.pack(">I4sIII16s", 1, b"Bud1", root_offset, 1 << root_width, root_offset, HEADER_TAIL)
    return bytes(data)


def write(path: Path, records: List[Record]) -> None:
    path.write_bytes(contents(records))
