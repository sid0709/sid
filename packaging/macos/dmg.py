"""The disk image people open to install Sid: SID.app, a link to /Applications, and README-FIRST.txt.

`build_dmg` makes a writable image, copies the app into it with `ditto` (which keeps the signature, the symlinks and the
extended attributes), adds the link after the image is mounted (hdiutil -srcfolder would follow it and copy all of
/Applications), writes README-FIRST.txt, and converts the image to a compressed read-only one. Signing and notarizing the
image is packaging/macos/signing.py's job and happens after.
"""
from __future__ import annotations

import subprocess
import tempfile
from pathlib import Path
from typing import Callable, List, Sequence

VOLUME_NAME = "Sid"
README_NAME = "README-FIRST.txt"

ENGLISH_NOTARIZED = """Sid {version}

Drag Sid onto the Applications folder, then open it from there.

The first time, macOS says Sid was downloaded from the Internet: click Open. Sid is signed with the Developer ID of its
publisher and checked by Apple, so nothing more is needed.

To check the download itself, compare its checksum with SHA256SUMS on the release page:
    shasum -a 256 SID-macos-arm64.dmg
"""

ENGLISH_UNSIGNED = """Sid {version}

Drag Sid onto the Applications folder. Before you open it, read this: it takes a minute.

This build of Sid is not signed with an Apple Developer ID yet, so Apple has not checked it, and macOS refuses to open it
the first time ("Sid cannot be opened because Apple cannot check it for malicious software", or "Sid is damaged"). That
is expected for this build. If you got it from Sid's official release page and its checksum matches, open it one of these
ways, once. After that it opens like any other app.

  macOS 15 and later:
    1. Open Sid from Applications. macOS blocks it; click Done.
    2. Open System Settings > Privacy & Security, scroll down to Security, and click "Open Anyway" next to Sid.
    3. Confirm with your password or Touch ID.

  macOS 14 and earlier:
    Control-click (right-click) Sid in Applications, choose Open, and click Open in the box that appears.

  Any macOS, from Terminal (this takes away the mark that makes macOS check the download):
    xattr -dr com.apple.quarantine /Applications/SID.app

To check the download first, compare its checksum with SHA256SUMS on the release page:
    shasum -a 256 SID-macos-arm64.dmg
"""

KOREAN_NOTARIZED = """Sid {version}

Sid를 응용 프로그램 폴더로 끌어다 놓은 뒤, 그곳에서 여세요.

처음 열 때 macOS가 인터넷에서 받은 앱이라고 알려 주면 '열기'를 누르세요. Sid는 게시자의 Developer ID로 서명되어
있고 Apple의 확인을 거쳤으므로 더 할 일은 없습니다.
"""

KOREAN_UNSIGNED = """Sid {version}

Sid를 응용 프로그램 폴더로 끌어다 놓으세요. 열기 전에 아래를 읽어 주세요. 1분이면 됩니다.

이 Sid는 아직 Apple Developer ID로 서명되지 않아 Apple의 확인을 받지 않았고, 그래서 macOS가 처음 열 때 막습니다
("Apple에서 악성 코드가 있는지 확인할 수 없기 때문에 열 수 없습니다" 또는 "손상되었기 때문에 열 수 없습니다").
이 빌드에서는 정상적인 동작입니다. Sid 공식 릴리스 페이지에서 받았고 체크섬이 일치한다면, 아래 방법 중 하나로
한 번만 여세요. 그 뒤에는 다른 앱처럼 열립니다.

  macOS 15 이상:
    1. 응용 프로그램에서 Sid를 엽니다. macOS가 막으면 '완료'를 누릅니다.
    2. 시스템 설정 > 개인정보 보호 및 보안에서 아래쪽 '보안' 항목의 Sid 옆 '그래도 열기'를 누릅니다.
    3. 암호 또는 Touch ID로 확인합니다.

  macOS 14 이하:
    응용 프로그램에서 Sid를 Control 키를 누른 채 클릭(또는 오른쪽 클릭)하고 '열기'를 선택한 뒤, 나타나는 창에서
    다시 '열기'를 누릅니다.

  모든 macOS, 터미널에서 (macOS가 내려받은 파일을 확인하게 만드는 표시를 지웁니다):
    xattr -dr com.apple.quarantine /Applications/SID.app
"""


def readme_first(version: str, notarized: bool) -> str:
    """The text of README-FIRST.txt: English, then Korean. A notarized build needs only a line; an unsigned one says how to
    open an app macOS has not checked."""
    english = ENGLISH_NOTARIZED if notarized else ENGLISH_UNSIGNED
    korean = KOREAN_NOTARIZED if notarized else KOREAN_UNSIGNED
    return english.format(version=version).rstrip() + "\n\n" + "-" * 70 + "\n\n" + korean.format(version=version).rstrip() + "\n"


def megabytes_for(bundle_kilobytes: int) -> int:
    """The size of the writable image: the app, a tenth more for the file system, and a margin."""
    return bundle_kilobytes // 1024 + bundle_kilobytes // 10240 + 64


def hdiutil_create_command(writable: Path, megabytes: int) -> List[str]:
    return ["hdiutil", "create", "-size", f"{megabytes}m", "-fs", "HFS+", "-volname", VOLUME_NAME, str(writable)]


def hdiutil_attach_command(writable: Path, mount: Path) -> List[str]:
    return ["hdiutil", "attach", str(writable), "-nobrowse", "-noautoopen", "-mountpoint", str(mount)]


def hdiutil_convert_command(writable: Path, archive: Path) -> List[str]:
    return ["hdiutil", "convert", str(writable), "-format", "UDZO", "-o", str(archive)]


def build_dmg(bundle: Path, archive: Path, version: str, notarized: bool,
              run: Callable[[Sequence[str]], object] = lambda command: subprocess.run(list(command), check=True)) -> None:
    usage = subprocess.run(["du", "-sk", str(bundle)], check=True, stdout=subprocess.PIPE, universal_newlines=True)
    megabytes = megabytes_for(int(usage.stdout.split()[0]))
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        writable = folder / "writable.dmg"
        mount = folder / "mount"
        mount.mkdir()
        run(hdiutil_create_command(writable, megabytes))
        run(hdiutil_attach_command(writable, mount))
        try:
            run(["ditto", str(bundle), str(mount / bundle.name)])
            (mount / "Applications").symlink_to("/Applications")
            (mount / README_NAME).write_text(readme_first(version, notarized), encoding="utf-8")
        finally:
            subprocess.run(["sync"], check=False)
            detached = subprocess.run(["hdiutil", "detach", str(mount)])
            if detached.returncode != 0:
                subprocess.run(["hdiutil", "detach", "-force", str(mount)], check=True)
        archive.unlink(missing_ok=True)
        run(hdiutil_convert_command(writable, archive))
    run(["hdiutil", "verify", str(archive)])
