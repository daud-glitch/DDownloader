# Handoff

## Objective

Windows **1.0.0** package live; finish remaining UI rebrand (DDM → DDownloader) without bumping version.

## Done

| Item | Value |
|---|---|
| Branch | `integrate/rebrand-media` |
| Commit | `44d0123bfa570c5daee55bff6fb850b46d0a4ae8` |
| Release run | https://github.com/daud-glitch/DDownloader/actions/runs/49487214785 (**success**) |
| Hosting | User already uploaded binaries / feed (v1.0.0) |
| Website source | `E:\Downloaders\ddownloader-site\` |
| Website ZIP | `E:\Downloaders\DDownloader-website-1.0.0.zip` (~1.7 MiB, site only) |

### Website changes in the ZIP

- Theme + navbar + browser SVG icons; CSS cache `?v=11`
- `/extension`: browser install cards at top (same grid as Downloads)
- Screenshots: removed Dannex-titled docs shots; use `app-*.png` / `ext-video-*.png` (DDownloader title bar)
- Crash shot rebranded to DDownloader; video menu “Open in DDownloader…”
- Note: `docs/images/*` in the app repo still has some Dannex-era captures — site ZIP no longer ships those
- Help docs enhanced; CSS `?v=13`
- Fresh screenshots from installed `C:\Program Files\DDownloader` (sample downloads + `/show` dialogs via `cap-own.ps1`)
- All site raster images converted to WebP for performance
- Removed `/features/library` (Library + DDownloader Player) — page deleted; cards, feat-more links, help/FAQ/Android player claims cleaned; “All 27 features” → “All features”
- Private download counter: `/dl.php?f=…` + password page `/private-stats/` (default password `ChangeMeNow!` — change after upload); data in `/data/download-counts.json`
- Release poster (PC + Android): `E:\Downloaders\DDownloader-1.0.0-release-poster.jpg` (also `docs/release/` and site `assets/img/release-poster-1.0.0.jpg`)
- Contact page: `/contact-send.php` → To/From `daud@ddownloader.tech`; honeypot + rate limit; success/error banners
- Nav icons + contact mail + private-stats; CSS `?v=17`
- **Hosting gotcha:** live `/` was served by stale `index.php` (v=7) while new `index.html` was ignored — ZIP now includes `index.php` + folder `index.php` mirrors + `.htaccess`
- Upload ZIP: `E:\Downloaders\DDownloader-website-UPLOAD-NOW.zip`

### App rebrand (this session)

- User-facing **DDM → DDownloader** across `i18n/*.tsv`, app Rust UI strings, extension locales/JS, remote web, Android strings (569 files). Version remains **1.0.0**.
- Protected identifiers left alone: `DDM-test-*`, `Program Files/DDM`, `/opt/DDM` (legacy paths/tests).
- Script: `tools/rebrand_ddm_ui.py`

## Next

1. Rebuild Windows **1.0.0** (GitHub Release) so Options → Remote etc. show DDownloader; then re-sign/hosting if needed (user approval before public tag/deploy).
2. Upload website ZIP if not already live with `index.php` overwrite.
3. Linux / macOS still deferred.
