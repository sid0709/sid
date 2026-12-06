"""List desktop UI literals that may bypass Korean translation."""

import re
from pathlib import Path


SRC = Path(__file__).resolve().parents[1] / "crates" / "desktop" / "src"
TEXT = r'"[A-Za-z][^"\n]*"'
PATTERNS = (
    rf"\b(?:tip|hint|context_error|button_label)\(\s*{TEXT}",
    rf"\b(?:MenuItem::(?:os_action|action)|Entry::(?:item|disabled|Submenu))\(\s*{TEXT}",
    rf"\bPromptLevel::\w+,\s*(?:&format!\(\s*)?{TEXT}",
    rf"\bSome\(\s*{TEXT}\s*\),\s*&\[",
    rf'\bprompt:\s*Some\(\s*{TEXT}\.into\(\)',
)
UI_LITERAL = re.compile("|".join(PATTERNS))


def main():
    for path in sorted(SRC.rglob("*.rs")):
        relative = path.relative_to(SRC)
        if relative.parts[0] == "locale" or path.name == "locale.rs":
            continue
        source = path.read_text(encoding="utf-8").split("#[cfg(test)]\nmod", 1)[0]
        for match in UI_LITERAL.finditer(source):
            line = source.count("\n", 0, match.start()) + 1
            candidate = " ".join(match.group().split())
            print(f"{relative}:{line}: {candidate}")


if __name__ == "__main__":
    main()
