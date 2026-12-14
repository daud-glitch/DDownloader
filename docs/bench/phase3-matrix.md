# Phase 3 performance matrix

What is already measured, what is not, and how to re-run baselines. Do not claim improvements without new numbers in this tree.

## Already measured

| Goal | Baseline | How to re-run |
|---|---|---|
| Download throughput vs IDM (lab) | [run5/REPORT.md](run5/REPORT.md) | `tools/bench/bench.py` |
| Engine vs curl/aria2c | [speed-2026-11-27.md](speed-2026-11-27.md) | `tools/bench/others.py` |
| Multi-source | [multisource-2026-11-28.md](multisource-2026-11-28.md) | `cargo test -p mdm-engine --release --test multisource_bench -- --ignored --nocapture` |
| LAN Boost | [lan-boost-2026-11-28.md](lan-boost-2026-11-28.md) | `cargo test -p mdm-lan --release --test bench -- --ignored --nocapture` |
| Browser → first bytes | lab script | `tools/lab/start-latency.ps1` |
| Linux first-frame | lab script | `tools/lab/linux-vm/measure.sh` |
| FFmpeg Lite merge (stream-copy) | CI | `.github/workflows/ffmpeg-lite.yml` (1080p / 4K / 8K smokes) |

Representative lab peaks from run5 (DDM, not guarantees): small 256 KiB ~30 ms e2e / ~98 MB peak WS; 1 GiB local ~1.0 s median e2e / ~106 MB peak WS.

## Not yet measured (Phase 3 gaps)

| Goal | Notes |
|---|---|
| Windows app cold/warm startup | Need first-frame + Working Set after settle |
| Idle RAM vs active download RAM | Idle snapshot before a `bench.py` transfer |
| UI responsiveness (large list) | `MDM_FRAME_STATS` / framestats if present |
| Concurrent download CPU/disk | Multi-download lab scenario |
| Audio conversion wall time | `convert_e2e` / `media_compat` with timing |
| Large merge via app path | Beyond Lite CI stream-copy |

## Policy

1. Record before numbers in `docs/bench/` before changing hot paths.
2. Prefer protecting existing engine wins (HTTP/2 lanes, stall reconnect, small-file path) over speculative rewrites.
3. CI may gate a **deterministic** microcheck; flaky wall-clock thresholds on shared runners are not regressions.
