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

## Remaining

1. **Phase 3** — Performance benchmarks with before/after measurements.
2. **Phase 4** — Inno Setup installer (Lite + ffprobe, no DPlayer, Finish opens website).
3. **Phase 5** — Release artifacts + checksums + notes (prepare only; do not publish).
4. **Phase 6** — Hold (LAN/mobile transfer).

## Next concrete step

Phase 3: inventory existing bench docs/scripts, measure baseline on CI or lab scripts, apply small non-rewrite optimizations only with measured gains.
