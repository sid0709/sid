"""The release zip that Sid's setup program carries (crates/windows-setup): appended to the program after its last
section, as `SIDSETUP`, the zip's length (8 bytes, little endian) and the zip. An Authenticode signature goes after it.
crates/windows-setup/src/payload.rs reads it."""
from __future__ import annotations

import hashlib
import shutil
import struct
from pathlib import Path

MAGIC = b"SIDSETUP"
HEAD = 64 * 1024


def program_end(head: bytes) -> int:
    """Where the last section of the program that starts with `head` ends."""
    try:
        pe = struct.unpack_from("<I", head, 0x3C)[0]
        if head[:2] != b"MZ" or head[pe:pe + 4] != b"PE\0\0":
            raise ValueError("this is not a Windows program")
        sections, optional = struct.unpack_from("<H", head, pe + 6)[0], struct.unpack_from("<H", head, pe + 20)[0]
        table = pe + 24 + optional
        return max((sum(struct.unpack_from("<II", head, table + index * 40 + 16)) for index in range(sections)),
                   default=0)
    except struct.error as error:
        raise ValueError("this is not a whole Windows program") from error


def append(program: Path, archive: Path) -> None:
    """Puts `archive` into `program`, which must be the bare built program: nothing after its last section."""
    program, archive = Path(program), Path(archive)
    with program.open("rb") as built:
        end = program_end(built.read(HEAD))
    if program.stat().st_size != end:
        raise ValueError(f"{program.name} already has something after its last section")
    with program.open("ab") as out, archive.open("rb") as payload:
        out.write(MAGIC + struct.pack("<Q", archive.stat().st_size))
        shutil.copyfileobj(payload, out, 1 << 20)


def payload_sha256(setup: Path) -> str:
    """The digest of the zip `setup` carries, so that it can be compared with the release's zip."""
    with Path(setup).open("rb") as file:
        file.seek(program_end(file.read(HEAD)))
        mark = file.read(16)
        if len(mark) != 16 or mark[:8] != MAGIC:
            raise ValueError("it does not carry a zip")
        left = struct.unpack("<Q", mark[8:])[0]
        digest = hashlib.sha256()
        while left:
            data = file.read(min(left, 1 << 20))
            if not data:
                raise ValueError("the zip it carries is cut short")
            digest.update(data)
            left -= len(data)
    return digest.hexdigest()
