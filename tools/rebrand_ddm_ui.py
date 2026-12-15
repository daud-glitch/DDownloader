# -*- coding: utf-8 -*-
"""Replace user-facing DDM branding with DDownloader. Version untouched."""
from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

PROTECT = [
    ("DDM-test-", "\0PROT0\0"),
    ("Program Files/DDM", "\0PROT1\0"),
    ("Program Files\\DDM", "\0PROT2\0"),
    ("/opt/DDM", "\0PROT3\0"),
    ("/opt/apps/DDM", "\0PROT4\0"),
    ("apps/DDM.AppImage", "\0PROT5\0"),
    ("unpacked/DDM", "\0PROT6\0"),
]


def rebrand(text: str) -> str:
    for a, b in PROTECT:
        text = text.replace(a, b)
    # Order matters
    text = text.replace("DDMs", "DDownloader apps")
    text = text.replace("DDM's", "DDownloader's")
    text = text.replace("DDM", "DDownloader")
    for a, b in PROTECT:
        text = text.replace(b, a)
    return text


def should_skip(path: Path) -> bool:
    parts = {p.lower() for p in path.parts}
    if "target" in parts or "node_modules" in parts:
        return True
    if "docs" in parts and "bench" in parts:
        return True
    # historical run data
    if path.suffix == ".json" and "bench" in path.as_posix():
        return True
    return False


CHANGED: list[str] = []


def write_if_changed(path: Path, new: str, old: str) -> None:
    if new != old:
        path.write_text(new, encoding="utf-8", newline="\n" if "\r" not in old else None)
        # preserve newlines: use original style
        path.write_bytes(new.encode("utf-8"))
        CHANGED.append(str(path.relative_to(ROOT)))


def process_file(path: Path) -> None:
    if should_skip(path):
        return
    try:
        raw = path.read_bytes()
    except OSError:
        return
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        return
    if "DDM" not in text:
        return
    new = rebrand(text)
    if new == text:
        return
    # Keep original newline convention
    if b"\r\n" in raw:
        new = new.replace("\n", "\r\n") if "\r\n" not in new else new
    path.write_bytes(new.encode("utf-8"))
    CHANGED.append(str(path.relative_to(ROOT)).replace("\\", "/"))


def main() -> None:
    # 1) i18n catalogs (source of UI English + translations)
    for path in sorted((ROOT / "i18n").glob("*.tsv")):
        process_file(path)

    # 2) Extension locales + user-facing extension JS/HTML (not only comments — full file OK with protect)
    ext = ROOT / "extension"
    for path in ext.rglob("*"):
        if not path.is_file():
            continue
        if path.suffix.lower() not in {".json", ".js", ".html", ".css"}:
            continue
        process_file(path)

    # 3) Rust UI string sources (t("…") keys must match en.tsv)
    for path in (ROOT / "crates").rglob("*.rs"):
        process_file(path)

    # 4) Android user strings if present
    android = ROOT / "android"
    if android.is_dir():
        for path in android.rglob("*"):
            if path.is_file() and path.suffix.lower() in {".xml", ".kt", ".kts", ".properties"}:
                process_file(path)

    # 5) Remote web UI
    remote = ROOT / "crates" / "remote" / "web"
    if remote.is_dir():
        for path in remote.rglob("*"):
            if path.is_file() and path.suffix.lower() in {".js", ".html", ".css"}:
                process_file(path)

    print(f"changed {len(CHANGED)} files")
    for p in CHANGED[:40]:
        print(" ", p)
    if len(CHANGED) > 40:
        print(f"  … +{len(CHANGED) - 40} more")

    # sanity: version still 1.0.0
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    assert 'version = "1.0.0"' in cargo, "version changed unexpectedly"
    # en.tsv remote strings
    en = (ROOT / "i18n" / "en.tsv").read_text(encoding="utf-8")
    assert "control DDownloader" in en
    assert "Pair with DDownloader" in en
    assert "Support DDownloader" in en
    assert "other DDownloader apps" in en
    assert "reach DDownloader" in en
    # no leftover bare DDM in en.tsv data rows (allow DDownloader)
    leftovers = []
    for i, line in enumerate(en.splitlines(), 1):
        if line.startswith("#"):
            continue
        # strip DDownloader then look for DDM
        probe = line.replace("DDownloader", "")
        if re.search(r"\bDDM\b", probe):
            leftovers.append(i)
    print("en.tsv leftover DDM data lines:", leftovers[:20], "count=", len(leftovers))


if __name__ == "__main__":
    main()
