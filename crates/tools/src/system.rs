//! Helpers installed by a Unix package manager or Homebrew (#452).

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::Installed;

/// The usual package-manager folders (Homebrew on Apple silicon and on Intel, then the system's):
/// an app opened from the Dock or Finder may not inherit the shell's PATH, so helpers are looked
/// for there too, and a helper found there gets them on its PATH for its own tools (#659).
#[cfg(unix)]
pub(crate) const PACKAGE_DIRS: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

/// PATH first, then the usual package directories on Unix. Discovery only reads metadata, never starts a helper on
/// the UI thread.
pub(crate) fn installed(name: &str) -> Option<Installed> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    #[cfg(unix)]
    let found = find_in(
        name,
        std::env::split_paths(&path).chain(PACKAGE_DIRS.map(PathBuf::from)),
    );
    #[cfg(windows)]
    let found = find_in(&format!("{name}.exe"), std::env::split_paths(&path));
    found.map(|exe| Installed {
        version: crate::SYSTEM.into(),
        exe,
    })
}

fn find_in(name: &str, dirs: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    dirs.into_iter()
        // Only absolute folders count: an empty or relative PATH entry names no fixed place.
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|exe| runnable(exe))
}

fn runnable(exe: &Path) -> bool {
    // metadata follows package-manager symlinks and rejects broken ones.
    #[cfg(unix)]
    return exe
        .metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    #[cfg(windows)]
    {
        pe_header(exe).unwrap_or(false)
    }
}

#[cfg(windows)]
fn pe_header(exe: &Path) -> std::io::Result<bool> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(exe)?;
    let len = file.metadata()?.len();
    let mut dos = [0; 64];
    file.read_exact(&mut dos)?;
    let offset = u64::from(u32::from_le_bytes(dos[60..64].try_into().unwrap()));
    if &dos[..2] != b"MZ" || offset < 64 || offset + 26 > len {
        return Ok(false);
    }
    file.seek(SeekFrom::Start(offset))?;
    let mut pe = [0; 26];
    file.read_exact(&mut pe)?;
    let machine = u16::from_le_bytes([pe[4], pe[5]]);
    let optional_size = u64::from(u16::from_le_bytes([pe[20], pe[21]]));
    let flags = u16::from_le_bytes([pe[22], pe[23]]);
    let magic = u16::from_le_bytes([pe[24], pe[25]]);
    Ok(&pe[..4] == b"PE\0\0"
        && matches!((machine, magic), (0x14c, 0x10b) | (0x8664, 0x20b))
        && flags & 2 != 0
        && flags & 0x2000 == 0
        && optional_size >= 96
        && offset + 24 + optional_size <= len)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn missing_or_non_executable_files_and_directories_are_not_helpers() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(find_in("yt-dlp", [root.path().to_owned()]), None);
        let exe = root.path().join("yt-dlp");
        std::fs::write(&exe, b"not executable").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(find_in("yt-dlp", [root.path().to_owned()]), None);
        std::fs::remove_file(&exe).unwrap();
        std::fs::create_dir(&exe).unwrap();
        assert_eq!(find_in("yt-dlp", [root.path().to_owned()]), None);
    }

    #[test]
    fn only_absolute_folders_count() {
        // Beside the working directory, so that the relative path really reaches a helper.
        let root = tempfile::tempdir_in(".").unwrap();
        let exe = root.path().join("yt-dlp");
        std::fs::write(&exe, b"#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let relative = PathBuf::from(root.path().file_name().unwrap());
        assert!(relative.is_relative() && runnable(&relative.join("yt-dlp")));
        assert_eq!(find_in("yt-dlp", [relative.clone()]), None);
        assert_eq!(find_in("yt-dlp", [PathBuf::new()]), None, "an empty entry");

        let absolute = std::fs::canonicalize(root.path()).unwrap();
        assert_eq!(
            find_in("yt-dlp", [PathBuf::new(), relative, absolute.clone()]),
            Some(absolute.join("yt-dlp"))
        );
    }

    #[test]
    fn the_first_runnable_helper_wins() {
        let root = tempfile::tempdir().unwrap();
        let dirs = [root.path().join("first"), root.path().join("second")];
        for dir in &dirs {
            std::fs::create_dir(dir).unwrap();
            let exe = dir.join("yt-dlp");
            std::fs::write(&exe, b"#!/bin/sh\nexit 0\n").unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(
            find_in("yt-dlp", dirs),
            Some(root.path().join("first/yt-dlp"))
        );
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    #[test]
    fn ignores_missing_and_non_pe_helpers() {
        let root = tempfile::tempdir().unwrap();
        let exe = root.path().join("ffmpeg.exe");
        assert_eq!(find_in("ffmpeg.exe", [root.path().to_owned()]), None);
        std::fs::write(&exe, b"invalid").unwrap();
        assert_eq!(find_in("ffmpeg.exe", [root.path().to_owned()]), None);
        std::fs::write(&exe, b"MZ").unwrap();
        assert_eq!(find_in("ffmpeg.exe", [root.path().to_owned()]), None);
        let mut pe = [0u8; 200];
        pe[..2].copy_from_slice(b"MZ");
        pe[60] = 64;
        pe[64..68].copy_from_slice(b"PE\0\0");
        pe[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
        pe[84] = 112;
        pe[86] = 2;
        pe[88..90].copy_from_slice(&0x20bu16.to_le_bytes());
        std::fs::write(&exe, pe).unwrap();
        assert_eq!(find_in("ffmpeg.exe", [root.path().to_owned()]), Some(exe));
    }
}
