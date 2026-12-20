"""The alias by which a disk image's .DS_Store names the picture behind its window (`icvp`'s backgroundImageAlias): a
classic Mac OS alias record, version 2. When the image is opened, Finder finds the picture through it by the volume's
name and creation date, then by the file's catalog number or its path on the volume. The fields are those the
`mac_alias` module writes for `dmgbuild`, which Finder wrote before them.

It is made while the image is mounted and writable, from the file's and the volume's own numbers, and stays right in
the compressed image because `hdiutil convert` keeps the file system as it is.
"""
from __future__ import annotations

import os
import struct
from pathlib import Path

# Seconds from 1904-01-01 (the Mac's epoch) to 1970-01-01 (the Unix one).
MAC_EPOCH_OFFSET = 2082844800

KIND_FILE = 0
FIXED_DISK = 0
TAG_FOLDER_NAME = 0
TAG_CARBON_PATH = 2
TAG_UNICODE_FILE_NAME = 14
TAG_UNICODE_VOLUME_NAME = 15
TAG_PRECISE_VOLUME_DATE = 16
TAG_PRECISE_FILE_DATE = 17
TAG_POSIX_PATH = 18
TAG_MOUNT_POINT = 19
TAG_END = -1


def tag(number: int, data: bytes) -> bytes:
    """A tagged item: its number, its length and its data, padded to an even length."""
    return struct.pack(">hh", number, len(data)) + data + (b"\0" if len(data) & 1 else b"")


def unicode_tag(number: int, text: str) -> bytes:
    utf16 = text.encode("utf-16-be")
    return tag(number, struct.pack(">h", len(utf16) // 2) + utf16)


def record(volume_name: str, volume_date: float, folder_id: int, file_name: str, file_id: int,
           file_date: float) -> bytes:
    """The alias of the file `file_name` in the top folder (catalog number `folder_id`) of the volume `volume_name`,
    with both dates in seconds since 1904."""
    fixed = struct.pack(
        ">h28pI2shI64pII4s4shhI2s10s",
        KIND_FILE,
        volume_name.replace(":", "/").encode("utf-8"),
        int(volume_date),
        b"H+",
        FIXED_DISK,
        folder_id,
        file_name.replace(":", "/").encode("utf-8"),
        file_id,
        int(file_date),
        b"\0\0\0\0",
        b"\0\0\0\0",
        -1,
        -1,
        0,
        b"\0\0",
        b"\0" * 10,
    )
    items = b"".join([
        tag(TAG_FOLDER_NAME, volume_name.encode("utf-8")),
        tag(TAG_PRECISE_VOLUME_DATE, struct.pack(">Q", int(volume_date * 65536))),
        tag(TAG_PRECISE_FILE_DATE, struct.pack(">Q", int(file_date * 65536))),
        tag(TAG_CARBON_PATH, f"{volume_name}:{file_name}".encode("utf-8")),
        unicode_tag(TAG_UNICODE_FILE_NAME, file_name),
        unicode_tag(TAG_UNICODE_VOLUME_NAME, volume_name),
        tag(TAG_POSIX_PATH, f"/{file_name}".encode("utf-8")),
        tag(TAG_MOUNT_POINT, f"/Volumes/{volume_name}".encode("utf-8")),
        struct.pack(">hh", TAG_END, 0),
    ])
    body = fixed + items
    return struct.pack(">4shh", b"\0\0\0\0", 8 + len(body), 2) + body


def for_file(path: Path, volume: Path, volume_name: str) -> bytes:
    """The alias of `path`, a file in the top folder of the volume mounted at `volume`. The volume opens for people at
    /Volumes/<volume_name>, wherever it is mounted while the image is made."""
    if path.parent != volume:
        raise ValueError("the picture must be in the volume's top folder")
    file_stat = os.stat(path)
    volume_stat = os.stat(volume)
    return record(
        volume_name,
        volume_stat.st_birthtime + MAC_EPOCH_OFFSET,
        volume_stat.st_ino,
        path.name,
        file_stat.st_ino,
        file_stat.st_birthtime + MAC_EPOCH_OFFSET,
    )
