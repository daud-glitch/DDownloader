"""Build the official static hosting bundle from production release artifacts.

Run only after signed installers are built. The supplied OpenPGP key must match
the application's pinned update key. Never include private keys in the bundle.
"""
import datetime
import hashlib
import html
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
SITE = "https://www.ddownloader.tech"


def gpg(home, *args, capture=False):
    return subprocess.run(
        ["gpg", "--batch", "--homedir", str(home), *map(str, args)],
        check=True, text=True, capture_output=capture
    )


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    if len(sys.argv) != 3:
        raise SystemExit("usage: hosting_feed.py DIST OUTPUT")
    dist, output = (Path(v).resolve() for v in sys.argv[1:])
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise SystemExit("Only stable numeric releases can be published")
    tag = "v" + version
    pin = ROOT / "crates/tools/keys/mdm-release.asc"
    private = os.environ.get("MDM_RELEASE_KEY")
    if not private:
        raise SystemExit("Configure the desktop release signing key")
    target = output / "files" / tag
    target.mkdir(parents=True, exist_ok=False)
    for f in sorted(dist.iterdir()):
        if not f.is_file() or f.name.startswith("SHA256SUMS"):
            continue
        if not re.fullmatch(r"[A-Za-z0-9._-]+", f.name):
            raise SystemExit("Unexpected release filename")
        if f.name.startswith(("DDownloader-", "DannexDownloadManager-")):
            shutil.copy2(f, target / f.name)
    if not (target / f"DDownloader-{version}-setup.exe").is_file():
        raise SystemExit("Missing production Windows installer")
    status_file = dist / "windows-signing-status.txt"
    status = status_file.read_text(encoding="ascii").strip()
    if status not in {"not-authenticode-signed", "authenticode-verified"}:
        raise SystemExit("Missing or invalid Windows signing status")
    disclosure = (
        "Windows executables are not Authenticode signed. Windows may show Unknown Publisher "
        "or SmartScreen warnings. OpenPGP signatures verify release integrity, not Windows publisher trust."
        if status == "not-authenticode-signed"
        else "Windows Authenticode signatures and timestamps were verified during the build."
    )
    shutil.copy2(status_file, target / status_file.name)
    assets = sorted(target.iterdir())
    sums = target / "SHA256SUMS.txt"
    sums.write_text("".join(f"{digest(f)}  {f.name}\n" for f in assets), encoding="ascii")
    date = datetime.datetime.now(datetime.timezone.utc).isoformat()
    changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    section = re.search(r"(?ms)^## \[" + re.escape(version) + r"\][^\n]*\n(.*?)(?=^## |\Z)", changelog)
    notes = section.group(1).strip() if section else "Performance improvements and bug fixes."
    notes = "**Windows signing status:** " + disclosure + "\n\n" + notes
    # Preserve full changelog and source notices; update UI includes signing disclosure.
    feed_dir = output / "updates"
    feed_dir.mkdir(parents=True, exist_ok=True)
    feed = feed_dir / "latest.json"
    page_url = f"{SITE}/releases/tag/{tag}/"
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp) / "gnupg"
        home.mkdir(mode=0o700)
        gpg(home, "--import", pin)
        public = gpg(home, "--with-colons", "--list-keys", capture=True).stdout
        fingerprint = next(l.split(":")[9] for l in public.splitlines() if l.startswith("fpr:"))
        secret_path = Path(tmp) / "secret.asc"
        secret_path.write_text(private, encoding="ascii")
        secret_path.chmod(0o600)
        gpg(home, "--import", secret_path)
        secret_path.unlink()
        def sign(file):
            gpg(home, "--yes", "--local-user", fingerprint, "--output",
                str(file) + ".sig", "--detach-sign", file)
            gpg(home, "--verify", str(file) + ".sig", file)
        sign(sums)
        listed = assets + [sums, Path(str(sums) + ".sig")]
        feed.write_text(json.dumps({
            "tag_name": tag, "published_at": date, "html_url": page_url,
            "body": notes, "windows_signing": status, "assets": [
                {"name": f.name, "browser_download_url": f"{SITE}/files/{tag}/{f.name}",
                 "size": f.stat().st_size} for f in listed]
        }, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
        sign(feed)
        # Verify in a separate keyring that contains only the application's pinned public key.
        verify_home = Path(tmp) / "verify"
        verify_home.mkdir(mode=0o700)
        gpg(verify_home, "--import", pin)
        for file in (sums, feed):
            gpg(verify_home, "--verify", str(file) + ".sig", file)
    shutil.copy2(ROOT / "CHANGELOG.md", target / "CHANGELOG.md")
    page = output / "releases" / "tag" / tag
    page.mkdir(parents=True, exist_ok=True)
    links = "".join(f'<li><a href="{SITE}/files/{tag}/{f.name}">{html.escape(f.name)}</a></li>' for f in assets)
    (page / "index.html").write_text(
        '<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
        f'<title>DDownloader {version}</title><h1>DDownloader {version}</h1>'
        f'<p>Official release downloads</p><p>{html.escape(disclosure)}</p><ul>{links}</ul>'
        f'<p><a href="{SITE}/">DDownloader home</a></p></html>', encoding="utf-8")
    print("Verified hosting bundle:", output)


if __name__ == "__main__":
    main()
