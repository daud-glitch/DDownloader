//! ffmpeg for merging video and audio (D-011, user 2026-10-30): BtbN's LGPL "shared" Windows
//! build of the newest stable line (`ffmpeg-nX.Y-latest-win64-lgpl-shared-X.Y.zip`), downloaded
//! on first need, checked against the release's `checksums.sha256` and GitHub's own digest of the
//! asset, its `bin/` unpacked into `tools/ffmpeg/<version>/`, switched to atomically, the previous
//! version kept.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Error, Installed, make_current, mark_downloaded, newer, sum_for};

/// BtbN's newest releases. Not `releases/latest`: BtbN publishes a dated build each day
/// (`autobuild-…`) and then remakes its `latest` release with simpler names, and meanwhile
/// GitHub's "latest" is the dated one, or a release still uploading its files.
const RELEASES: &str = "https://api.github.com/repos/BtbN/FFmpeg-Builds/releases?per_page=5";

#[derive(Deserialize)]
struct Release {
    published_at: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    /// `sha256:<hex>` (GitHub's digest of the upload).
    digest: Option<String>,
}

/// The stable line of an LGPL shared win64 asset, named as BtbN's `latest` release names it
/// (`ffmpeg-n9.0-latest-win64-lgpl-shared-9.0.zip`) or as a dated build does
/// (`ffmpeg-n9.0.2-47-gb204e94e90-win64-lgpl-shared-9.0.zip`) → `9.0`. Never the development
/// (`master`, `ffmpeg-N-…`) builds.
fn stable_line(name: &str) -> Option<&str> {
    let rest = name.strip_prefix("ffmpeg-n")?.strip_suffix(".zip")?;
    let (head, line) = rest.rsplit_once("-win64-lgpl-shared-")?;
    let numeric = |v: &str| !v.is_empty() && v.split('.').all(|p| p.parse::<u32>().is_ok());
    let (version, build) = head.split_once('-')?;
    let of_line = version == line || version.starts_with(&format!("{line}."));
    let build_ok = build == "latest"
        || build.split_once("-g").is_some_and(|(n, hash)| {
            n.parse::<u32>().is_ok() && hash.chars().all(|c| c.is_ascii_hexdigit())
        });
    (numeric(line) && numeric(version) && of_line && build_ok).then_some(line)
}

/// The release's LGPL shared win64 build of the newest stable line.
fn best_build(release: &Release) -> Option<&Asset> {
    let parts = |v: &str| -> Vec<u32> { v.split('.').filter_map(|p| p.parse().ok()).collect() };
    release
        .assets
        .iter()
        .filter_map(|a| stable_line(&a.name).map(|l| (parts(l), a)))
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, a)| a)
}

/// The documented order: an explicitly chosen FFmpeg, a compatible system installation, a complete
/// managed full build (a previous fallback's), then the bundled Lite build. A system copy that
/// already lacked a capability (`mark_incompatible`) is skipped, so the managed full build is used
/// instead of failing and falling back again. Its exe is ffmpeg(.exe); yt-dlp is given its folder.
pub fn installed(dir: &Path) -> Option<Installed> {
    let chosen = crate::chosen::chosen(dir, crate::chosen::Helper::Ffmpeg);
    #[cfg(any(unix, windows))]
    {
        let system = crate::system::installed("ffmpeg").filter(|i| !is_incompatible(dir, &i.exe));
        pick(chosen, system, own(dir), bundled())
    }
    #[cfg(not(any(unix, windows)))]
    chosen.or_else(|| own(dir))
}

/// [`installed`]'s order, each copy already found and checked.
fn pick(
    chosen: Option<Installed>,
    system: Option<Installed>,
    own: Option<Installed>,
    bundled: Option<Installed>,
) -> Option<Installed> {
    chosen.or(system).or(own).or(bundled)
}

/// Installer-provided tools, kept separate from the optional full managed build.
#[cfg(any(unix, windows))]
fn bundled() -> Option<Installed> {
    if !cfg!(windows) {
        return None;
    }
    let folder = std::env::current_exe().ok()?.parent()?.join("ffmpeg-lite");
    let exe = folder.join("ffmpeg.exe");
    (exe.is_file() && folder.join("ffprobe.exe").is_file()).then(|| Installed {
        version: "7.1.3".into(),
        exe,
    })
}

/// The already downloaded full build, independent of normal selection priority.
pub fn full_installed(dir: &Path) -> Option<Installed> {
    own(dir)
}

/// DDownloader's own install in `dir`.
fn own(dir: &Path) -> Option<Installed> {
    std::fs::read(dir.join("ffmpeg").join("current.json"))
        .ok()
        .and_then(|text| serde_json::from_slice::<Installed>(&text).ok())
        .filter(|i| i.exe.is_file() && i.exe.with_file_name("ffprobe.exe").is_file())
}

/// The system FFmpegs already known to lack a capability, beside the managed install.
const INCOMPATIBLE: &str = "incompatible.json";

#[derive(Default, Serialize, Deserialize)]
struct IncompatibleList {
    #[serde(default)]
    incompatible: Vec<PathBuf>,
}

/// A path as the file system names it, so two spellings of one program match.
fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The system FFmpegs recorded as lacking a capability.
pub fn incompatible(dir: &Path) -> Vec<PathBuf> {
    std::fs::read(dir.join("ffmpeg").join(INCOMPATIBLE))
        .ok()
        .and_then(|b| serde_json::from_slice::<IncompatibleList>(&b).ok())
        .map(|l| l.incompatible)
        .unwrap_or_default()
}

/// Whether `exe` is one of them.
pub fn is_incompatible(dir: &Path, exe: &Path) -> bool {
    let exe = canonical(exe);
    incompatible(dir)
        .iter()
        .any(|known| canonical(known) == exe)
}

/// Record that `exe` lacked a capability a conversion needed, so it is not selected again (a
/// chosen FFmpeg still is: the person's choice comes first, and a fallback never runs with one).
pub fn mark_incompatible(dir: &Path, exe: &Path) -> Result<(), Error> {
    let root = dir.join("ffmpeg");
    std::fs::create_dir_all(&root)?;
    let exe = canonical(exe);
    let mut list = incompatible(dir);
    if list.iter().any(|known| canonical(known) == exe) {
        return Ok(());
    }
    list.push(exe);
    let text = serde_json::to_vec_pretty(&IncompatibleList { incompatible: list })
        .map_err(|e| Error::BadRelease(e.to_string()))?;
    let tmp = root.join(format!("{INCOMPATIBLE}.tmp"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, root.join(INCOMPATIBLE))?;
    Ok(())
}

// Serialize managed installs across conversion, video and helper workers in this process.
static INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn stopped(stop: Option<&AtomicBool>) -> bool {
    stop.is_some_and(|s| s.load(Ordering::Relaxed))
}

fn cancelled() -> Error {
    Error::Download(mdm_engine::Error::Cancelled)
}

/// Reuse a complete managed full build, or download one. Never overwrites a user-chosen FFmpeg.
pub async fn ensure_full(
    dir: &Path,
    net: &mdm_engine::Options,
    progress: Option<&crate::update::Progress>,
    stop: Option<&AtomicBool>,
) -> Result<Installed, Error> {
    if let Some(full) = full_installed(dir) {
        return Ok(full);
    }
    if stopped(stop) {
        return Err(cancelled());
    }
    install_latest_cancellable(dir, net, progress, stop).await
}

/// Install the newest stable LGPL build into `dir` unless the installed one is as new, the zip
/// downloaded with DDownloader's engine (`net`), counted into `progress`.
pub async fn install_latest(
    dir: &Path,
    net: &mdm_engine::Options,
    progress: Option<&crate::update::Progress>,
) -> Result<Installed, Error> {
    install_latest_cancellable(dir, net, progress, None).await
}

/// Like [`install_latest`], stopped when `stop` is set (conversion or video Stop).
pub async fn install_latest_cancellable(
    dir: &Path,
    net: &mdm_engine::Options,
    progress: Option<&crate::update::Progress>,
    stop: Option<&AtomicBool>,
) -> Result<Installed, Error> {
    let _guard = INSTALL_LOCK.lock().await;
    if stopped(stop) {
        return Err(cancelled());
    }
    // The person's own copy: theirs to update (#51).
    if let Some(mine) = crate::chosen::chosen(dir, crate::chosen::Helper::Ffmpeg) {
        return Ok(mine);
    }
    if !cfg!(windows) {
        return Err(Error::Missing(
            "ffmpeg build for this system (install ffmpeg)".into(),
        ));
    }
    let client = crate::release_client(net, RELEASES)?;
    if stopped(stop) {
        return Err(cancelled());
    }
    let body = client
        .get(RELEASES)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    if stopped(stop) {
        return Err(cancelled());
    }
    let mut releases: Vec<Release> =
        serde_json::from_slice(&body).map_err(|e| Error::BadRelease(e.to_string()))?;
    // Newest first (RFC 3339 times sort as text); the first with a build and its checksums.
    releases.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    let (release, asset) = releases
        .iter()
        .find_map(|r| {
            let has_sums = r.assets.iter().any(|a| a.name == "checksums.sha256");
            best_build(r).filter(|_| has_sums).map(|a| (r, a))
        })
        .ok_or_else(|| Error::Missing("LGPL Windows build".into()))?;
    let line = stable_line(&asset.name).unwrap_or_default();
    // `9.0.20261028`: the line, then the build date (the release is rebuilt daily).
    let date: String = release
        .published_at
        .chars()
        .take(10)
        .filter(char::is_ascii_digit)
        .collect();
    let version = format!("{line}.{date}");
    if let Some(current) = own(dir)
        && !newer(&version, &current.version)
    {
        return Ok(current);
    }
    let sums = release
        .assets
        .iter()
        .find(|a| a.name == "checksums.sha256")
        .ok_or_else(|| Error::Missing("checksums.sha256".into()))?;
    if stopped(stop) {
        return Err(cancelled());
    }
    let sums = client
        .get(&sums.browser_download_url)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let expected = sum_for(&sums, &asset.name)
        .ok_or_else(|| Error::Missing(format!("checksum for {}", asset.name)))?;
    if let Some(d) = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        && hex::decode(d).ok().as_deref() != Some(&expected[..])
    {
        return Err(Error::BadChecksum);
    }

    // Download to a file beside the install (about 80 MB), checked against the checksum.
    let root = dir.join("ffmpeg");
    std::fs::create_dir_all(&root)?;
    // Across separate DDownloader processes: only one download/unpack at a time; waiters re-check.
    let _cross = acquire_install_lock(&root, stop).await?;
    if let Some(current) = own(dir)
        && !newer(&version, &current.version)
    {
        return Ok(current);
    }
    if stopped(stop) {
        return Err(cancelled());
    }
    // Named by its checksum: one release's cut-off download resumes, never another's.
    let zip_path = root.join(format!("ffmpeg-{}.zip", hex::encode(&expected[..8])));
    crate::fetch_verified_cancellable(
        &asset.browser_download_url,
        &zip_path,
        expected,
        net,
        progress,
        stop,
    )
    .await?;
    if stopped(stop) {
        return Err(cancelled());
    }
    let res = unpack(&zip_path, &root, &version, &asset.browser_download_url);
    let _ = std::fs::remove_file(&zip_path);
    let exe = match res {
        Ok(exe) => exe,
        Err(e) => {
            let _ = std::fs::remove_dir_all(root.join(&version));
            return Err(e);
        }
    };
    make_current(&root, Installed { version, exe })
}

/// Exclusive lock file under `tools/ffmpeg/` so two DDownloader processes never unpack together.
struct InstallFileLock {
    _file: std::fs::File,
}

async fn acquire_install_lock(
    root: &Path,
    stop: Option<&AtomicBool>,
) -> Result<InstallFileLock, Error> {
    let path = root.join("install.lock");
    let mut wait = Duration::from_millis(50);
    loop {
        if stopped(stop) {
            return Err(cancelled());
        }
        match try_lock_file(&path) {
            Ok(file) => return Ok(InstallFileLock { _file: file }),
            Err(e) if is_lock_busy(&e) => {
                tokio::time::sleep(wait).await;
                wait = (wait * 2).min(Duration::from_secs(1));
            }
            Err(e) => return Err(e.into()),
        }
    }
}

fn try_lock_file(path: &Path) -> std::io::Result<std::fs::File> {
    #[cfg(windows)]
    {
        use std::fs::OpenOptions;
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_NONE: another process holding install.lock gets a sharing violation.
        OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .share_mode(0)
            .open(path)
    }
    #[cfg(not(windows))]
    {
        // FFmpeg full installs are Windows-only; keep a placeholder file for tests.
        std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(path)
    }
}

fn is_lock_busy(err: &std::io::Error) -> bool {
    matches!(
        err.kind(),
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::WouldBlock
    ) || err.raw_os_error() == Some(32) // ERROR_SHARING_VIOLATION
}

/// Unpack the zip's `bin/` (ffmpeg.exe, ffprobe.exe and their DLLs) into `root/<version>/`.
fn unpack(zip_path: &Path, root: &Path, version: &str, from: &str) -> Result<PathBuf, Error> {
    if version.is_empty() || version.contains(['/', '\\', ':']) || version.starts_with('.') {
        return Err(Error::BadRelease(format!("version {version:?}")));
    }
    let folder = root.join(version);
    std::fs::create_dir_all(&folder)?;
    let mut zip = zip::ZipArchive::new(std::fs::File::open(zip_path)?)
        .map_err(|e| Error::BadRelease(e.to_string()))?;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| Error::BadRelease(e.to_string()))?;
        // Only plain files directly in a `bin` folder, by their own name (nothing can climb out).
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        let in_bin = path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|p| p == "bin");
        let Some(name) = path.file_name().map(|n| n.to_owned()) else {
            continue;
        };
        if !entry.is_file() || !in_bin {
            continue;
        }
        // ffplay is not used by the downloader. Keep both command-line tools
        // and every shared library to preserve conversion and probing support.
        let lower = name.to_string_lossy().to_ascii_lowercase();
        if lower == "ffplay.exe" {
            continue;
        }
        let dest = folder.join(&name);
        let mut out = std::fs::File::create(&dest)?;
        std::io::copy(&mut entry, &mut out)?;
        if Path::new(&name).extension().is_some_and(|e| e == "exe") {
            mark_downloaded(&dest, from);
        }
    }
    let exe = folder.join("ffmpeg.exe");
    if !exe.is_file() {
        return Err(Error::Missing("ffmpeg.exe in the build".into()));
    }
    if !folder.join("ffprobe.exe").is_file() {
        return Err(Error::Missing("ffprobe.exe in the build".into()));
    }
    Ok(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_stable_lgpl_shared_builds_only() {
        assert_eq!(
            stable_line("ffmpeg-n9.0-latest-win64-lgpl-shared-9.0.zip"),
            Some("9.0")
        );
        assert_eq!(stable_line("ffmpeg-n9.0-latest-win64-lgpl-9.0.zip"), None);
        assert_eq!(
            stable_line("ffmpeg-master-latest-win64-lgpl-shared.zip"),
            None
        );
        assert_eq!(
            stable_line("ffmpeg-n9.0-latest-win64-gpl-shared-9.0.zip"),
            None
        );
        assert_eq!(
            stable_line("ffmpeg-n8.1-latest-win64-lgpl-shared-9.0.zip"),
            None
        );
        // A dated build's names (what GitHub calls "latest" while BtbN remakes its own).
        assert_eq!(
            stable_line("ffmpeg-n9.0.2-47-gb204e94e90-win64-lgpl-shared-9.0.zip"),
            Some("9.0")
        );
        assert_eq!(
            stable_line("ffmpeg-n8.1.3-34-ga35157abb9-win64-lgpl-shared-8.1.zip"),
            Some("8.1")
        );
        for other in [
            "ffmpeg-N-128406-g1fe6854fd9-win64-lgpl-shared.zip",
            "ffmpeg-n9.0.2-47-gb204e94e90-win64-lgpl-9.0.zip",
            "ffmpeg-n9.0.2-47-gb204e94e90-win64-gpl-shared-9.0.zip",
            "ffmpeg-n9.0.2-47-gb204e94e90-linux64-lgpl-shared-9.0.tar.xz",
            "ffmpeg-n8.1.3-34-ga35157abb9-win64-lgpl-shared-9.0.zip",
            "ffmpeg-n9.0.2-x-gzz-win64-lgpl-shared-9.0.zip",
        ] {
            assert_eq!(stable_line(other), None, "{other}");
        }
    }

    /// Today's case: the newest release is a dated build; and a release still uploading (no
    /// checksums yet) is passed over for the one before.
    #[test]
    fn the_newest_release_with_a_build_and_its_checksums() {
        let asset = |name: &str| Asset {
            name: name.into(),
            browser_download_url: format!("https://x/{name}"),
            digest: None,
        };
        let dated = Release {
            published_at: "2026-11-04T12:53:43Z".into(),
            assets: vec![
                asset("ffmpeg-n8.1.3-34-ga35157abb9-win64-lgpl-shared-8.1.zip"),
                asset("ffmpeg-n9.0.2-47-gb204e94e90-win64-lgpl-shared-9.0.zip"),
                asset("checksums.sha256"),
            ],
        };
        assert_eq!(
            best_build(&dated).map(|a| a.name.as_str()),
            Some("ffmpeg-n9.0.2-47-gb204e94e90-win64-lgpl-shared-9.0.zip")
        );
        let uploading = Release {
            published_at: "2026-11-05T12:50:00Z".into(),
            assets: vec![asset("ffmpeg-n9.0-latest-win64-lgpl-shared-9.0.zip")],
        };
        let mut releases = [dated, uploading];
        releases.sort_by(|a, b| b.published_at.cmp(&a.published_at));
        let pick = releases.iter().find_map(|r| {
            let has_sums = r.assets.iter().any(|a| a.name == "checksums.sha256");
            best_build(r).filter(|_| has_sums).map(|a| a.name.clone())
        });
        assert_eq!(
            pick.as_deref(),
            Some("ffmpeg-n9.0.2-47-gb204e94e90-win64-lgpl-shared-9.0.zip")
        );
    }

    #[test]
    fn incomplete_managed_install_is_not_reused() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("ffmpeg");
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("ffmpeg.exe");
        std::fs::write(&exe, b"fixture").unwrap();
        let installed = Installed {
            version: "9.0".into(),
            exe,
        };
        std::fs::write(
            root.join("current.json"),
            serde_json::to_vec(&installed).unwrap(),
        )
        .unwrap();
        assert!(full_installed(dir.path()).is_none());
        std::fs::write(root.join("ffprobe.exe"), b"fixture").unwrap();
        assert!(full_installed(dir.path()).is_some());
    }

    #[test]
    fn the_selection_order_is_chosen_system_managed_then_bundled() {
        let i = |v: &str| Installed {
            version: v.into(),
            exe: PathBuf::from(format!("C:\\{v}\\ffmpeg.exe")),
        };
        let order = |c, s, o, b| pick(c, s, o, b).map(|i| i.version);
        assert_eq!(
            order(
                Some(i("mine")),
                Some(i("sys")),
                Some(i("full")),
                Some(i("lite"))
            ),
            Some("mine".into())
        );
        assert_eq!(
            order(None, Some(i("sys")), Some(i("full")), Some(i("lite"))),
            Some("sys".into())
        );
        assert_eq!(
            order(None, None, Some(i("full")), Some(i("lite"))),
            Some("full".into())
        );
        assert_eq!(
            order(None, None, None, Some(i("lite"))),
            Some("lite".into())
        );
        assert_eq!(order(None, None, None, None), None);
    }

    #[test]
    fn a_complete_managed_build_is_found_by_its_own_path() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("ffmpeg");
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("ffmpeg.exe");
        std::fs::write(&exe, b"full").unwrap();
        std::fs::write(root.join("ffprobe.exe"), b"probe").unwrap();
        let managed = Installed {
            version: "9.0.20260101".into(),
            exe: exe.clone(),
        };
        std::fs::write(
            root.join("current.json"),
            serde_json::to_vec(&managed).unwrap(),
        )
        .unwrap();
        let got = full_installed(dir.path()).expect("managed full");
        assert_eq!(got.exe, exe);
        assert_eq!(got.version, "9.0.20260101");
    }

    #[test]
    fn a_system_build_that_lacked_a_capability_is_skipped_from_then_on() {
        let dir = tempfile::tempdir().unwrap();
        let sys = dir.path().join("system-ffmpeg.exe");
        std::fs::write(&sys, b"thin").unwrap();
        assert!(!is_incompatible(dir.path(), &sys));
        mark_incompatible(dir.path(), &sys).expect("marked");
        assert!(sys.is_file());
        assert!(is_incompatible(dir.path(), &sys));
        // Marking again changes nothing (one entry, not two).
        mark_incompatible(dir.path(), &sys).expect("marked again");
        assert_eq!(incompatible(dir.path()).len(), 1);
        // The filter `installed` uses: a marked system copy is not chosen.
        let thin = Installed {
            version: crate::SYSTEM.into(),
            exe: sys.clone(),
        };
        let system = Some(thin).filter(|i| !is_incompatible(dir.path(), &i.exe));
        assert_eq!(system, None);
    }

    #[test]
    fn ensure_full_reuses_complete_install_without_network() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("ffmpeg");
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("ffmpeg.exe");
        std::fs::write(&exe, b"full").unwrap();
        std::fs::write(root.join("ffprobe.exe"), b"probe").unwrap();
        let installed = Installed {
            version: "9.0.20260101".into(),
            exe: exe.clone(),
        };
        std::fs::write(
            root.join("current.json"),
            serde_json::to_vec(&installed).unwrap(),
        )
        .unwrap();
        let net = mdm_engine::Options {
            route: mdm_engine::Route::Down {
                label: "offline".into(),
            },
            ..Default::default()
        };
        let rt = tokio::runtime::Runtime::new().unwrap();
        let got = rt
            .block_on(ensure_full(dir.path(), &net, None, None))
            .expect("reuse");
        assert_eq!(got.exe, exe);
    }

    #[test]
    fn ensure_full_respects_stop_before_download() {
        let dir = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(true);
        let net = mdm_engine::Options {
            route: mdm_engine::Route::Down {
                label: "offline".into(),
            },
            ..Default::default()
        };
        let rt = tokio::runtime::Runtime::new().unwrap();
        let err = rt
            .block_on(ensure_full(dir.path(), &net, None, Some(&stop)))
            .expect_err("stopped");
        assert!(matches!(err, Error::Download(mdm_engine::Error::Cancelled)));
    }

    #[test]
    fn cross_process_lock_serializes_holders() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("ffmpeg");
        std::fs::create_dir_all(&root).unwrap();
        let first = try_lock_file(&root.join("install.lock")).expect("first lock");
        let second = try_lock_file(&root.join("install.lock"));
        #[cfg(windows)]
        {
            let err = second.expect_err("second lock blocked");
            assert!(is_lock_busy(&err), "{err}");
        }
        #[cfg(not(windows))]
        {
            // Non-Windows install path is unused; open still succeeds without share_mode.
            let _ = second.expect("posix open");
        }
        drop(first);
        try_lock_file(&root.join("install.lock")).expect("lock free again");
    }

    #[test]
    fn unpacks_only_bin_files() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("b.zip");
        {
            use std::io::Write;
            let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            for (name, data) in [
                ("ffmpeg-n9.0/bin/ffmpeg.exe", "exe"),
                ("ffmpeg-n9.0/bin/avcodec-62.dll", "dll"),
                ("ffmpeg-n9.0/bin/ffprobe.exe", "probe"),
                ("ffmpeg-n9.0/bin/ffplay.exe", "player"),
                ("ffmpeg-n9.0/doc/readme.txt", "doc"),
                ("ffmpeg-n9.0/LICENSE.txt", "lic"),
            ] {
                w.start_file(name, opts).unwrap();
                w.write_all(data.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
        let exe = unpack(&zip_path, dir.path(), "9.0.20261028", "https://x/").unwrap();
        let folder = exe.parent().unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "exe");
        assert!(folder.join("avcodec-62.dll").is_file());
        assert!(folder.join("ffprobe.exe").is_file());
        assert!(!folder.join("ffplay.exe").exists());
        assert!(!folder.join("readme.txt").exists());
        assert!(!folder.join("LICENSE.txt").exists());
    }
}
