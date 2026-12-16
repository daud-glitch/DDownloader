# Handoff

## Objective

Installer rebrand leftovers + video Helpers hidden + install destination page.

## Latest

| Item | Value |
|---|---|
| Installer tasks | `TaskTorrents` / `TaskStartup`: **DDM → DDownloader** (`mdm.iss` + 85 `.isl`) |
| Destination | `DisableDirPage=no` — user always picks install folder |
| Helpers | Hidden on **Download video** and gallery dialogs (`videodlg/body.rs`, `gallerydlg.rs`); `/show video-helpers` still works |
| App / extension | Still **1.0.0** |

### Next

Rebuild Windows setup (`tools/installer/build.ps1` or Release) so the new `.iss` ships. App rebuild needed for Helpers hide.
