# Handoff

## Objective

Build one Windows **1.0.0** installer: **rebrand-binaries** UI baseline + **main** FFmpeg Lite /
automatic fallback. Do not publish tags or website deploys without approval.

## Version

- Workspace / installer: **1.0.0** (explicit maintainer choice).
- Note: live feed at `https://ddownloader.tech/updates/latest.json` currently advertises
  **v1.0.1**; publishing 1.0.0 publicly may confuse update clients until the feed is replaced.

## Branch

- `integrate/rebrand-media` from `origin/rebrand-binaries` @ `45e7851`
- Backup of previous main tip: `backup/main-ffmpeg-work` (`8725080`)

## Completed

- Preserved Remote toolbar, Edge integration, branding, Finish website, retired player,
  torrent selection safety, hosting workflows from rebrand.
- Ported FFmpeg Lite / `ensure_full` / defer-helpers / media tests / installer LiteDir from main.
- Cargo.toml + `mdm.iss` AppVersion set to **1.0.0**.

## GitHub build

- Branch pushed: `integrate/rebrand-media` (`fc37acc`)
- Release `workflow_dispatch` (artifacts only, no publish): run `49457380529`
- URL: https://github.com/daud-glitch/DDownloader/actions/runs/49457380529
- Expect: `DDownloader-1.0.0-setup.exe` (+ portable/x64) with FFmpeg Lite when Lite job succeeds

## Next

1. Wait for Release run success; download `windows` artifacts.
2. Install/launch and confirm Remote toolbar button.
3. No public tag/publish without approval.
