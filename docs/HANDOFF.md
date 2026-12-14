# DDownloader development handoff

## Current objective

Ship a stable Windows 1.0.0 release through Phases 1–5. Do not publish releases or deploy the website without explicit approval. Prefer GitHub Actions for build/test verification when the local machine lacks a full MSVC + Windows SDK toolchain.

## Completed

### Phase 1 — Media engine stability (commit `0e1b75f`)

- Cross-process FFmpeg install lock (`install.lock`, exclusive share mode on Windows).
- Cancellable managed install (`install_latest_cancellable` / `fetch_verified_cancellable` + stop flag).
- `ensure_full` reuses a complete managed full build before downloading.
- System FFmpeg that failed a capability check is recorded (`incompatible.json`) and skipped so fallback is not repeated every job; user-chosen FFmpeg is still preferred.
- Convert UI status: `Getting full FFmpeg...` while fallback installs.
- Video merge and convert paths both use `ensure_full` with cancellation.
- Incomplete unpack cleans the version folder; incomplete managed pairs are not reused.
- Integration tests: `crates/tools/tests/ffmpeg_fallback.rs` plus unit coverage in `ffmpeg.rs` / `update/download.rs`.

**Verified:** GitHub Actions CI run https://github.com/daud-glitch/DDownloader/actions/runs/49349023348 — lint, test, browser extension all success.

## Important decisions

- Local Windows SDK/linker was incomplete; verification is done on GitHub Actions (windows-latest) instead of forcing a local VS/SDK install.
- Selection order remains: chosen → compatible system → managed full → bundled Lite. “Compatible” means not listed in `incompatible.json`.
- Version stays **1.0.0**. No public release tags without approval.

## Completed (continued)

### Phase 2 — Advanced media compatibility (commits `be3294b`, `cf997c8`)

- FFmpeg Lite `--disable-network` kept: engine owns HTTP/HLS/DASH; documented in `docs/ARCHITECTURE.md`.
- CI test job installs ffmpeg (`MDM_TEST_FFMPEG`); convert/media soft-skip forbidden when `CI=true`.
- `crates/tools/tests/media_compat.rs`: remux MP4/MKV/MOV, A/V merge, MP3 128/192/320, M4A, local HLS (DASH best-effort), original preserved on failure.
- `convert_e2e` runs for real on CI (OpenH264 then x264 fixture encode).

**Verified:** https://github.com/daud-glitch/DDownloader/actions/runs/49356571394 — lint + test + extension success.

### Phase 3 — Performance inventory

- Matrix of measured vs unmeasured goals: `docs/bench/phase3-matrix.md`.
- No speculative hot-path rewrites without new before/after numbers.

### Phase 4 — Installer alignment (in progress)

- Docs/header match deferred helpers (`mdm.iss`, `ARCHITECTURE.md`).
- `build.ps1` / release.yml require Lite package integrity (no ffplay, LGPL + runtime-licenses).
- `test-setup.ps1` drops removed Player task; expects `--defer-helpers`.

### Phase 5 — Release preparation (in progress)

- Checklist: `docs/release/1.0.0-checklist.md`
- Changelog `## [1.0.0] - 2026-12-14` expanded for FFmpeg Lite / deferred helpers
- Build via Release `workflow_dispatch` (artifacts only; **no** `v1.0.0` tag until approved)

## Remaining

1. Download and verify Release workflow artifacts (setup, portable, SHA256SUMS, hosting package).
2. Maintainer approval for `v1.0.0` tag + GitHub Release + website deploy.
3. **Phase 6** — Hold (LAN/mobile transfer).
4. Confirm Android package URL for site linking (separate repo).

## Next concrete step

Run Release workflow by hand; store artifacts; wait for explicit publish approval.
