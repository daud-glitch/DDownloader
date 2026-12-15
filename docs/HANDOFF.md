# Handoff

## Objective

Extension **1.0.1** only: lighter video-button load in empty iframes, without changing capture or native-host hand-off. App stays **1.0.0**.

## Latest

| Item | Value |
|---|---|
| Extension | **1.0.1** — manifests + `target/extension` packs |
| Opt | `extension/video/lazy.js` first in video content_scripts; `video.js` boots only when not deferred (or after media/`ddm-media`) |
| Unchanged | `page.js` / `media.js` / background / native messaging — still every frame |
| Pack | `tools/extension/pack.ps1 -Version 1.0.1 -AllowVersionMismatch` → `target/extension` (Cargo still 1.0.0) |
| Tests | `node tools/extension/test.mjs` → **136 checks passed** (one prior flaky `players.mjs` order assert; re-run clean) |

### Why

Empty child frames (ads/trackers) were running the full video-button stack. Top frame and frames that already have `<video>`/`<audio>` are unchanged. Connection to the app is untouched.

**Next (optional):** ship extension 1.0.1 to stores / host ZIP; do not bump app until a full set rebuild.
