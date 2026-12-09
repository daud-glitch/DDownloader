# Builds the browser extension for each browser family from extension/ (one background, its parts
# in background/: background.js loads them in Chromium, the other manifests list them):
#   target/extension/chromium/  - manifest.json (Chrome, Edge, Brave, Opera, Vivaldi; load unpacked)
#   target/extension/firefox/   - manifest.firefox.json as manifest.json
#   target/extension/safari/    - manifest.safari.json as manifest.json (a folder only: tools/safari
#                                 builds it into the app as Safari's extension, macOS)
#   target/extension/ddm-chromium.zip - the chromium folder, zipped (a release download: unzip it
#                                       and load the folder unpacked)
#   target/extension/ddm-firefox.xpi  - the firefox folder, zipped (Firefox needs it signed by AMO
#                                       to install for good; about:debugging loads it unsigned)
#   target/extension/ddm-chrome-store.zip - what is uploaded to the Chrome Web Store (see below)
# Both manifests get the app's version (Cargo.toml), so an extension and its app always match.
# Version rules (so a rebuild cannot silently make packs for the wrong shipped set):
#   -Version X packs version X instead of Cargo.toml's version. It warns when X differs.
#   If a shipped set sits beside this repository (latest-build/ downloads and
#   ddownloader-site's FILE_VERSION), its version is read first. Packing any other version
#   then fails, unless -AllowVersionMismatch is given (which warns). To bump the whole set:
#   rebuild the app downloads at the new version into latest-build/, set FILE_VERSION in
#   ddownloader-site/inc/config.php to it, refresh SHA256SUMS.txt, then pack.
param([string]$Version, [switch]$AllowVersionMismatch)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$src = Join-Path $root "extension"
# Joined part by part: .NET (the zips below) takes a backslash literally on Linux and macOS.
$out = Join-Path (Join-Path $root "target") "extension"
$cargo = Get-Content (Join-Path $root "Cargo.toml") -Raw
$cargoVersion = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $cargoVersion) { throw "no version in Cargo.toml" }
# The stores take one to four dot-separated numbers only (no "-rc.1").
if ($cargoVersion -notmatch '^\d+(\.\d+){0,3}$') { throw "version ${cargoVersion}: browsers take only numbers like 1.2.3" }
$version = if ($Version) { $Version } else { $cargoVersion }
if ($version -notmatch '^\d+(\.\d+){0,3}$') { throw "version ${version}: browsers take only numbers like 1.2.3" }
if (-not $Version) { $Version = $cargoVersion }
if ($version -ne $cargoVersion) {
  Write-Warning "packing version $version, but Cargo.toml says $cargoVersion (asked for with -Version)"
}
# The shipped set beside this repository, when there is one: the site's FILE_VERSION and the
# app downloads in latest-build/ must agree, and the packs must carry that same version.
# Without such a set (CI, another checkout) there is nothing to match, and packs follow
# Cargo.toml as before.
$shipRoot = Split-Path -Parent $root
$shipped = $null
$siteConfig = Join-Path $shipRoot "ddownloader-site\inc\config.php"
if (Test-Path -LiteralPath $siteConfig) {
  $m = [regex]::Match((Get-Content -LiteralPath $siteConfig -Raw), "const FILE_VERSION\s*=\s*'([^']+)'")
  if ($m.Success) { $shipped = $m.Groups[1].Value }
}
$latestBuild = Join-Path $shipRoot "latest-build"
if (Test-Path -LiteralPath $latestBuild) {
  $setup = Get-ChildItem -LiteralPath $latestBuild -Filter "DDownloader-*-setup.exe" -File | Select-Object -First 1
  if ($setup) {
    $setVersion = [regex]::Match($setup.Name, '^DDownloader-(.+)-setup\.exe$').Groups[1].Value
    if ($shipped -and $shipped -ne $setVersion) {
      throw "the shipped set disagrees with itself: ddownloader-site FILE_VERSION is $shipped but latest-build holds $($setup.Name). Fix the set first."
    }
    $shipped = $setVersion
  }
}
if ($shipped -and $shipped -ne $version) {
  if (-not $AllowVersionMismatch) {
    throw "refusing to pack version ${version} - the shipped set beside this repository is $shipped (latest-build/ and ddownloader-site FILE_VERSION). Bump the whole set first (rebuild the app downloads at $version into latest-build/, set FILE_VERSION to $version, refresh SHA256SUMS.txt), or pack the shipped version with -Version $shipped, or pass -AllowVersionMismatch to pack $version anyway."
  }
  Write-Warning "packing version $version while the shipped set beside this repository is $shipped (-AllowVersionMismatch)"
}
foreach ($kind in "chromium", "firefox", "safari") {
  $dir = Join-Path $out $kind
  if (Test-Path $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
  New-Item -ItemType Directory -Force $dir | Out-Null
  # The background part; the download button over videos and the Alt-click watcher (content
  # scripts in every page); the extension's pages: the toolbar button's panel, the options page and
  # the status page (what the panel opens while DDM can't be reached, and its menu's Help), and what
  # they share.
  $pages = "pages.js", "pages.css", "popup.html", "popup.js", "options.html", "options.js", "install.html", "install.js"
  # media.js runs in the page's own world (Chromium and Firefox; Safari's manifest leaves it out).
  foreach ($f in @("video.js", "page.js", "media.js") + $pages) {
    Copy-Item (Join-Path $src $f) $dir
  }
  # The video button's parts, which the manifests load in order before video.js.
  Copy-Item (Join-Path $src "video") (Join-Path $dir "video") -Recurse
  # The background's parts: Chromium's service worker is background.js, which imports them;
  # Firefox's and Safari's manifests list them themselves.
  Copy-Item (Join-Path $src "background") (Join-Path $dir "background") -Recurse
  if ($kind -eq "chromium") { Copy-Item (Join-Path $src "background.js") $dir }
  Copy-Item (Join-Path $src "icons") (Join-Path $dir "icons") -Recurse
  # Its texts in the browser's language (tools/extension/locales.py).
  Copy-Item (Join-Path $src "_locales") (Join-Path $dir "_locales") -Recurse
  # Norwegian: Chrome takes only "no", Firefox looks for "nb" (Bokmål) as its users' browsers say.
  if ($kind -eq "firefox" -and (Test-Path (Join-Path $dir "_locales/no"))) {
    Copy-Item (Join-Path $dir "_locales/no") (Join-Path $dir "_locales/nb") -Recurse
  }
  $manifest = switch ($kind) { "firefox" { "manifest.firefox.json" } "safari" { "manifest.safari.json" } default { "manifest.json" } }
  $json = Get-Content (Join-Path $src $manifest) -Raw
  # The first "version" only (the manifest's own).
  $json = ([regex]'("version"\s*:\s*)"[^"]*"').Replace($json, "`${1}`"$version`"", 1)
  [IO.File]::WriteAllText((Join-Path $dir "manifest.json"), $json, (New-Object Text.UTF8Encoding $false))
}
# The Chrome Web Store's copy of the chromium folder. The store signs it with its own key (it
# refuses a manifest that carries "key"; the native host knows both IDs).
$store = Join-Path $out "chrome-store"
if (Test-Path $store) { Remove-Item -LiteralPath $store -Recurse -Force }
Copy-Item (Join-Path $out "chromium") $store -Recurse
$manifest = Get-Content (Join-Path $store "manifest.json") -Raw | ConvertFrom-Json
$manifest.PSObject.Properties.Remove("key")
$json = $manifest | ConvertTo-Json -Depth 10
[IO.File]::WriteAllText((Join-Path $store "manifest.json"), $json, (New-Object Text.UTF8Encoding $false))
# Every folder's manifest must carry the packed version before anything is zipped: a pack
# with another version (a hand-edited manifest, a stale folder) fails here, not at upload.
foreach ($kind in "chromium", "chrome-store", "firefox", "safari") {
  $packed = (Get-Content (Join-Path (Join-Path $out $kind) "manifest.json") -Raw | ConvertFrom-Json).version
  if ($packed -ne $version) { throw "$kind`: manifest version is $packed, packing $version" }
}
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
# Their former names (DDownloader up to 0.6.5: mdm-*.zip, mdm-firefox.xpi) go, so no script or package
# picks up a stale one.
foreach ($old in "mdm-chromium.zip", "mdm-firefox.xpi", "mdm-chrome-store.zip") {
  $stale = Join-Path $out $old
  if (Test-Path $stale) { Remove-Item -LiteralPath $stale -Force }
}
# The zips have manifest.json at their root. Entries are named with "/" as zip requires
# (Windows PowerShell's CreateFromDirectory writes "\", which Firefox rejects).
foreach ($pair in @(@("chromium", "ddm-chromium.zip"), @("firefox", "ddm-firefox.xpi"), @("chrome-store", "ddm-chrome-store.zip"))) {
  $dir = (Resolve-Path (Join-Path $out $pair[0])).Path
  $zip = Join-Path $out $pair[1]
  if (Test-Path $zip) { Remove-Item -LiteralPath $zip -Force }
  $archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
  try {
    foreach ($f in Get-ChildItem -LiteralPath $dir -Recurse -File | Sort-Object FullName) {
      $name = $f.FullName.Substring($dir.Length).TrimStart('\', '/').Replace('\', '/')
      [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $f.FullName, $name)
    }
  } finally { $archive.Dispose() }
}
"built $out (chromium, firefox, safari, chrome-store, ddm-chromium.zip, ddm-firefox.xpi, ddm-chrome-store.zip; version $version)"
