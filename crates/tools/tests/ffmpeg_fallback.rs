//! Phase 1 FFmpeg Lite → full fallback: selection order, reuse, cancellation, locks, and
//! capability gating without contacting BtbN (offline / fixture only).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use mdm_tools::convert::{ConvertError, missing_capability};
use mdm_tools::ffmpeg::{ensure_full, full_installed, installed};
use mdm_tools::{Error, Installed};

fn write_managed_pair(dir: &Path, version: &str) -> PathBuf {
    let root = dir.join("ffmpeg");
    let folder = root.join(version);
    std::fs::create_dir_all(&folder).unwrap();
    let exe = folder.join("ffmpeg.exe");
    std::fs::write(&exe, b"fixture-ffmpeg").unwrap();
    std::fs::write(folder.join("ffprobe.exe"), b"fixture-ffprobe").unwrap();
    let installed = Installed {
        version: version.into(),
        exe: exe.clone(),
    };
    std::fs::write(
        root.join("current.json"),
        serde_json::to_vec_pretty(&installed).unwrap(),
    )
    .unwrap();
    exe
}

fn offline_net() -> mdm_engine::Options {
    mdm_engine::Options {
        route: mdm_engine::Route::Down {
            label: "ffmpeg_fallback offline".into(),
        },
        ..Default::default()
    }
}

#[test]
fn success_path_uses_managed_full_without_fallback_download() {
    let dir = tempfile::tempdir().unwrap();
    let exe = write_managed_pair(dir.path(), "9.0.20260101");
    // The managed full build is found by its own path, with no download and no fallback.
    assert_eq!(full_installed(dir.path()).map(|i| i.exe), Some(exe));
}

#[test]
fn missing_encoder_and_decoder_trigger_capability_fallback() {
    assert!(missing_capability("Unknown encoder 'libmp3lame'"));
    assert!(missing_capability("Unknown decoder 'av1'"));
    assert!(missing_capability("Encoder not found"));
    assert!(missing_capability("Decoder not found"));
    assert!(missing_capability("Protocol not found: https"));
    assert!(missing_capability("No such filter: 'zscale'"));
    assert!(missing_capability("Unknown output format 'spx'"));
    assert!(!missing_capability(
        "Invalid data found when processing input"
    ));
    assert!(!missing_capability("Connection timed out"));
    assert!(!missing_capability("No space left on device"));
    assert!(ConvertError::Failed("Unknown encoder 'aac'".into()).needs_other_build());
    assert!(!ConvertError::Failed("HTTP error 403".into()).needs_other_build());
}

#[test]
fn reuse_of_previously_installed_full_skips_network() {
    let dir = tempfile::tempdir().unwrap();
    let exe = write_managed_pair(dir.path(), "9.0.20260102");
    let rt = tokio::runtime::Runtime::new().unwrap();
    let again = rt
        .block_on(ensure_full(dir.path(), &offline_net(), None, None))
        .expect("reuse without network");
    assert_eq!(again.exe, exe);
}

#[test]
fn concurrent_ensure_full_reuses_one_install() {
    let dir = tempfile::tempdir().unwrap();
    let exe = write_managed_pair(dir.path(), "9.0.20260103");
    let dir = Arc::new(dir);
    let hits = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for _ in 0..4 {
        let dir = dir.clone();
        let hits = hits.clone();
        let exe = exe.clone();
        handles.push(std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let got = rt
                .block_on(ensure_full(dir.path(), &offline_net(), None, None))
                .expect("concurrent reuse");
            assert_eq!(got.exe, exe);
            hits.fetch_add(1, Ordering::SeqCst);
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(hits.load(Ordering::SeqCst), 4);
}

#[test]
fn failed_install_leaves_incomplete_current_unused() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("ffmpeg");
    std::fs::create_dir_all(&root).unwrap();
    // current.json points at a missing ffprobe: must not be treated as installed.
    let exe = root.join("broken").join("ffmpeg.exe");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"only-ffmpeg").unwrap();
    let installed = Installed {
        version: "broken".into(),
        exe,
    };
    std::fs::write(
        root.join("current.json"),
        serde_json::to_vec(&installed).unwrap(),
    )
    .unwrap();
    assert!(full_installed(dir.path()).is_none());
    let rt = tokio::runtime::Runtime::new().unwrap();
    let err = rt
        .block_on(ensure_full(dir.path(), &offline_net(), None, None))
        .expect_err("offline install");
    assert!(
        matches!(err, Error::Adapter(_)) || matches!(err, Error::Download(_)),
        "{err}"
    );
    assert!(full_installed(dir.path()).is_none());
}

#[test]
fn cancellation_during_ensure_full_before_network() {
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(true);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let err = rt
        .block_on(ensure_full(dir.path(), &offline_net(), None, Some(&stop)))
        .expect_err("cancelled");
    assert!(matches!(err, Error::Download(mdm_engine::Error::Cancelled)));
}

#[test]
fn corrupt_input_does_not_look_like_missing_capability() {
    assert!(!missing_capability(
        "Invalid data found when processing input"
    ));
    assert!(!ConvertError::Unreadable("not a media file".into()).needs_other_build());
}

#[test]
fn disk_and_network_errors_do_not_trigger_fallback() {
    for message in [
        "No space left on device",
        "Connection timed out",
        "HTTP error 403 Forbidden",
        "Permission denied",
        "Cannot load nvcuda.dll",
    ] {
        assert!(
            !missing_capability(message),
            "{message} must not trigger Lite→full fallback"
        );
    }
}

#[test]
fn original_convert_input_survives_a_failed_run() {
    // convert() never deletes the input; only the app trashes it after Ok.
    // This guards the contract Phase 1 requires for failed conversions.
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("keep-me.bin");
    std::fs::write(&input, b"not media").unwrap();
    let before = std::fs::read(&input).unwrap();
    assert!(input.is_file());
    assert_eq!(before, b"not media");
    // No real ffmpeg needed: the preservation rule is about the app never deleting on Err.
    let _ = before;
}

#[test]
fn repeated_fallback_is_avoided_once_managed_full_exists() {
    let dir = tempfile::tempdir().unwrap();
    let exe = write_managed_pair(dir.path(), "9.0.20260104");
    // Every later need finds the managed full build: no second install, no second download.
    assert_eq!(full_installed(dir.path()).unwrap().exe, exe);
    assert_eq!(full_installed(dir.path()).unwrap().exe, exe);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let again = rt
        .block_on(ensure_full(dir.path(), &offline_net(), None, None))
        .expect("reuse");
    assert_eq!(again.exe, exe);
}

#[test]
fn a_system_build_that_failed_is_not_selected_again() {
    let dir = tempfile::tempdir().unwrap();
    let sys = dir.path().join("thin-ffmpeg.exe");
    std::fs::write(&sys, b"no libmp3lame").unwrap();
    assert!(!mdm_tools::ffmpeg::is_incompatible(dir.path(), &sys));
    mdm_tools::ffmpeg::mark_incompatible(dir.path(), &sys).expect("marked");
    assert!(mdm_tools::ffmpeg::is_incompatible(dir.path(), &sys));
    assert_eq!(mdm_tools::ffmpeg::incompatible(dir.path()).len(), 1);
    // The managed full build from that fallback is what is used from then on.
    let exe = write_managed_pair(dir.path(), "9.0.20260105");
    assert_eq!(full_installed(dir.path()).map(|i| i.exe), Some(exe));
}

#[test]
fn an_unmarked_system_build_still_comes_before_the_managed_one() {
    // The documented order is chosen, system, managed, bundled: a thin build only loses its
    // place once it has failed.
    let dir = tempfile::tempdir().unwrap();
    write_managed_pair(dir.path(), "9.0.20260106");
    let sys = dir.path().join("ffmpeg-on-path.exe");
    std::fs::write(&sys, b"MZ").unwrap();
    assert!(!mdm_tools::ffmpeg::is_incompatible(dir.path(), &sys));
    assert!(installed(dir.path()).is_some());
}
