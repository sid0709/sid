"""Downloads a benchmark's data from its own source, only when the page's "Get data" asks for it.

It goes into a folder of its own, which counts as there only once its download has finished."""

from __future__ import annotations

import os
import shutil
import stat
import subprocess
import urllib.request
from pathlib import Path

import catalog

# No benchmark's files come near this.
MOST_BYTES = 200_000_000


def clear(folder: Path) -> None:
    """Removes a half-made download, if there is one. Git marks its objects read-only, which Windows does not let be removed."""

    def writable(function, path, _):
        os.chmod(path, stat.S_IWRITE)
        function(path)

    if folder.exists():
        shutil.rmtree(folder, onexc=writable)


class NoKeyElsewhere(urllib.request.HTTPRedirectHandler):
    """A redirect to another host does not take the key with it."""

    def redirect_request(self, request, fp, code, message, headers, address):
        moved = super().redirect_request(request, fp, code, message, headers, address)
        if moved and moved.host != request.host:
            moved.remove_header("Authorization")
        return moved


def download(address: str, to: Path, token: str | None, open_url=None) -> None:
    request = urllib.request.Request(address, headers={"User-Agent": "sid-bench"})
    if token and address.startswith("https://huggingface.co/"):
        request.add_header("Authorization", f"Bearer {token}")
    open_url = open_url or urllib.request.build_opener(NoKeyElsewhere).open
    with open_url(request, timeout=120) as reply, open(to, "wb") as file:
        held = 0
        while part := reply.read(1 << 20):
            held += len(part)
            if held > MOST_BYTES:
                raise RuntimeError(f"{address} is larger than any benchmark's data")
            file.write(part)


def fetch(suite: catalog.Suite, root: Path, env: dict[str, str], run=subprocess.run, get=download) -> None:
    """Downloads into the benchmark's own folder and marks it complete last. Nothing is renamed afterwards: Windows
    refuses to rename a folder that any program is looking into."""
    if catalog.present(suite, root):
        return
    target = catalog.data_folder(suite, root)
    clear(target)
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        if suite.clone:
            done = run(["git", "clone", "--depth", "1", suite.clone, str(target)], capture_output=True, text=True)
            if done.returncode:
                raise RuntimeError(f"git clone failed: {done.stderr.strip()[-300:]}")
        else:
            target.mkdir()
            for name, address in suite.files.items():
                get(address, target / name, env.get("HF_TOKEN"))
        if not (target / suite.marker).is_file():
            raise RuntimeError(f"what was downloaded from {catalog.source(suite)} has no {suite.marker}")
        (target / catalog.COMPLETE).write_text(catalog.source(suite), encoding="utf-8")
    except BaseException:
        clear(target)
        raise
