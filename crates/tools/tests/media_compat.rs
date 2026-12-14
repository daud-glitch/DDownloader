//! Phase 2 media compatibility matrix against a real ffmpeg (`MDM_TEST_FFMPEG` or PATH).
//! On GitHub Actions (`CI=true`) ffmpeg must be present: soft-skip is only for local machines
//! without a helper. Fixtures are lavfi-generated (no third-party media).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use mdm_tools::convert::{ConvertError, Job, Target, convert, probe};

fn require_ffmpeg() -> PathBuf {
    if let Some(p) = std::env::var_os("MDM_TEST_FFMPEG").map(PathBuf::from)
        && p.is_file()
    {
        return p;
    }
    let name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    if let Some(found) = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|d| d.join(name))
            .find(|p| p.is_file())
    }) {
        return found;
    }
    if std::env::var_os("CI").is_some() {
        panic!("CI requires ffmpeg (MDM_TEST_FFMPEG or PATH); install it in the workflow");
    }
    eprintln!("no ffmpeg: media_compat soft-skipped locally");
    // Soft-skip without panicking: exit the process from the caller via Option.
    PathBuf::new()
}

fn ffmpeg_or_skip() -> Option<PathBuf> {
    let p = require_ffmpeg();
    (!p.as_os_str().is_empty()).then_some(p)
}

fn run(ffmpeg: &Path, args: &[&str]) {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let status = cmd.status().expect("spawn ffmpeg");
    assert!(status.success(), "ffmpeg {:?}: {status}", args);
}

/// Encode a short H.264+AAC clip, trying encoders common on CI builds.
fn make_h264_aac(ffmpeg: &Path, out: &Path, size: &str, seconds: u32) {
    let video_tries: &[&[&str]] = &[
        &["-c:v", "libx264", "-preset", "ultrafast", "-crf", "28"],
        &["-c:v", "libopenh264", "-b:v", "1M"],
        &["-c:v", "mpeg4", "-q:v", "8"],
    ];
    let mut last = None;
    for video in video_tries {
        let mut args: Vec<String> = vec![
            "-f".into(),
            "lavfi".into(),
            "-i".into(),
            format!("testsrc2=size={size}:rate=24:duration={seconds}"),
            "-f".into(),
            "lavfi".into(),
            "-i".into(),
            format!("sine=frequency=440:duration={seconds}"),
        ];
        args.extend(video.iter().map(|s| (*s).to_owned()));
        args.extend(["-c:a".into(), "aac".into(), "-shortest".into()]);
        args.push(out.to_string_lossy().into_owned());
        let mut cmd = Command::new(ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
        cmd.args(&args);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        match cmd.status() {
            Ok(s) if s.success() => return,
            Ok(s) => last = Some(format!("status {s}")),
            Err(e) => last = Some(e.to_string()),
        }
    }
    panic!("could not make H.264/AAC fixture {out:?}: {last:?}");
}

fn make_vp9_opus(ffmpeg: &Path, out: &Path, size: &str, seconds: u32) {
    run(
        ffmpeg,
        &[
            "-f",
            "lavfi",
            "-i",
            &format!("testsrc2=size={size}:rate=24:duration={seconds}"),
            "-f",
            "lavfi",
            "-i",
            &format!("sine=frequency=440:duration={seconds}"),
            "-c:v",
            "libvpx-vp9",
            "-b:v",
            "400k",
            "-deadline",
            "realtime",
            "-cpu-used",
            "8",
            "-c:a",
            "libopus",
            "-shortest",
            out.to_str().unwrap(),
        ],
    );
}

fn job(ffmpeg: &Path, input: &Path, target: Target) -> Job {
    Job {
        ffmpeg: ffmpeg.to_owned(),
        input: input.to_owned(),
        target,
        dir: input.parent().unwrap().to_owned(),
        hardware: false,
    }
}

#[test]
fn remux_extract_and_mp3_rates() {
    let Some(ff) = ffmpeg_or_skip() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let mp4 = dir.path().join("clip.mp4");
    make_h264_aac(&ff, &mp4, "640x360", 2);
    let media = probe(&ff, &mp4).unwrap();
    assert_eq!(media.video.as_ref().unwrap().codec, "h264");
    assert_eq!(media.audio.as_ref().unwrap().codec, "aac");

    // Remux into MKV and MOV (stream copy).
    let mkv = dir.path().join("clip.mkv");
    run(
        &ff,
        &[
            "-i",
            mp4.to_str().unwrap(),
            "-c",
            "copy",
            mkv.to_str().unwrap(),
        ],
    );
    assert_eq!(probe(&ff, &mkv).unwrap().video.unwrap().codec, "h264");

    let mov = dir.path().join("clip.mov");
    run(
        &ff,
        &[
            "-i",
            mp4.to_str().unwrap(),
            "-c",
            "copy",
            mov.to_str().unwrap(),
        ],
    );
    assert!(mov.is_file());

    // AVI remux may re-encode audio on some builds; accept either success or a clear failure.
    let avi = dir.path().join("clip.avi");
    let mut avi_cmd = Command::new(&ff);
    avi_cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-i",
        mp4.to_str().unwrap(),
        "-c",
        "copy",
        avi.to_str().unwrap(),
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        avi_cmd.creation_flags(0x0800_0000);
    }
    let _ = avi_cmd.status();

    let stop = AtomicBool::new(false);
    let progress = |_f: f32| {};

    // Phone remux from MP4 and from MKV.
    let phone = convert(&job(&ff, &mp4, Target::Phone), &progress, &stop).unwrap();
    assert!(phone.remuxed);
    let phone_mkv = convert(&job(&ff, &mkv, Target::Phone), &progress, &stop).unwrap();
    assert!(
        phone_mkv.remuxed,
        "H.264+AAC in MKV should remux to phone MP4"
    );

    // M4A extract (stream copy of AAC).
    let m4a = convert(&job(&ff, &mp4, Target::M4a), &progress, &stop).unwrap();
    assert!(m4a.remuxed);
    assert_eq!(probe(&ff, &m4a.path).unwrap().audio.unwrap().codec, "aac");

    // MP3 at every product rate.
    for rate in [128u32, 192, 320] {
        let done = convert(&job(&ff, &mp4, Target::Mp3(rate)), &progress, &stop).unwrap();
        assert_eq!(probe(&ff, &done.path).unwrap().audio.unwrap().codec, "mp3");
        assert!(done.path.is_file(), "mp3-{rate}");
        // Keep the original for every conversion.
        assert!(mp4.is_file());
    }
}

#[test]
fn separate_streams_merge_and_webm_phone_encode() {
    let Some(ff) = ffmpeg_or_skip() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let video = dir.path().join("v.mp4");
    let audio = dir.path().join("a.m4a");
    // Video-only and audio-only parts, then merge like a yt-dlp post-process.
    make_h264_aac(&ff, &dir.path().join("full.mp4"), "320x240", 2);
    run(
        &ff,
        &[
            "-i",
            dir.path().join("full.mp4").to_str().unwrap(),
            "-map",
            "0:v:0",
            "-c",
            "copy",
            "-an",
            video.to_str().unwrap(),
        ],
    );
    run(
        &ff,
        &[
            "-i",
            dir.path().join("full.mp4").to_str().unwrap(),
            "-map",
            "0:a:0",
            "-c",
            "copy",
            "-vn",
            audio.to_str().unwrap(),
        ],
    );
    let merged = dir.path().join("merged.mp4");
    run(
        &ff,
        &[
            "-i",
            video.to_str().unwrap(),
            "-i",
            audio.to_str().unwrap(),
            "-c",
            "copy",
            "-shortest",
            merged.to_str().unwrap(),
        ],
    );
    let m = probe(&ff, &merged).unwrap();
    assert!(m.video.is_some() && m.audio.is_some());

    // WebM VP9+Opus → phone encode (needs a software H.264 encoder on the ffmpeg under test).
    let webm = dir.path().join("pattern.webm");
    make_vp9_opus(&ff, &webm, "320x240", 2);
    let stop = AtomicBool::new(false);
    let progress = |_f: f32| {};
    match convert(&job(&ff, &webm, Target::Phone), &progress, &stop) {
        Ok(done) => {
            assert!(!done.remuxed);
            assert_eq!(probe(&ff, &done.path).unwrap().video.unwrap().codec, "h264");
            assert!(webm.is_file(), "original WebM kept after convert");
        }
        Err(ConvertError::Failed(msg)) if mdm_tools::convert::missing_capability(&msg) => {
            // Lite-like builds without libx264/openh264: capability fallback is Phase 1's job.
            eprintln!("phone encode needs another FFmpeg build: {msg}");
        }
        Err(e) => panic!("unexpected phone encode failure: {e:?}"),
    }
}

#[test]
fn local_hls_and_dash_reconstruct_without_network() {
    let Some(ff) = ffmpeg_or_skip() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src.mp4");
    make_h264_aac(&ff, &src, "320x240", 2);

    let hls = dir.path().join("hls");
    std::fs::create_dir_all(&hls).unwrap();
    let playlist = hls.join("index.m3u8");
    run(
        &ff,
        &[
            "-i",
            src.to_str().unwrap(),
            "-c",
            "copy",
            "-f",
            "hls",
            "-hls_time",
            "1",
            "-hls_list_size",
            "0",
            playlist.to_str().unwrap(),
        ],
    );
    let from_hls = dir.path().join("from-hls.mp4");
    run(
        &ff,
        &[
            "-protocol_whitelist",
            "file,crypto,data",
            "-i",
            playlist.to_str().unwrap(),
            "-c",
            "copy",
            from_hls.to_str().unwrap(),
        ],
    );
    assert!(from_hls.metadata().unwrap().len() > 0);

    let dash = dir.path().join("dash");
    std::fs::create_dir_all(&dash).unwrap();
    let mpd = dash.join("index.mpd");
    // Single-stream DASH package (audio+video in one AdaptationSet when the build allows).
    let mut dash_cmd = Command::new(&ff);
    dash_cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-i",
        src.to_str().unwrap(),
        "-c",
        "copy",
        "-f",
        "dash",
        "-seg_duration",
        "1",
        mpd.to_str().unwrap(),
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        dash_cmd.creation_flags(0x0800_0000);
    }
    if dash_cmd.status().map(|s| s.success()).unwrap_or(false) {
        let from_dash = dir.path().join("from-dash.mp4");
        let mut recon = Command::new(&ff);
        recon.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-protocol_whitelist",
            "file,crypto,data",
            "-i",
            mpd.to_str().unwrap(),
            "-c",
            "copy",
            from_dash.to_str().unwrap(),
        ]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            recon.creation_flags(0x0800_0000);
        }
        // Some chocolatey/shared builds package DASH but fail to remux the MPD with -c copy;
        // HLS already covers local playlist reconstruct. Keep DASH best-effort here.
        if recon.status().map(|s| s.success()).unwrap_or(false) {
            assert!(from_dash.metadata().unwrap().len() > 0);
        } else {
            eprintln!("DASH reconstruct skipped on this ffmpeg; HLS path still covered");
        }
    } else {
        eprintln!("DASH mux not available on this ffmpeg; HLS path still covered");
    }
}

#[test]
fn failed_conversion_keeps_the_original_file() {
    let Some(ff) = ffmpeg_or_skip() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let junk = dir.path().join("notes.bin");
    std::fs::write(&junk, b"not a media file").unwrap();
    let before = std::fs::read(&junk).unwrap();
    let stop = AtomicBool::new(false);
    let err = convert(&job(&ff, &junk, Target::Mp3(192)), &|_f| {}, &stop).unwrap_err();
    assert!(matches!(err, ConvertError::Unreadable(_)));
    assert_eq!(std::fs::read(&junk).unwrap(), before);
}
