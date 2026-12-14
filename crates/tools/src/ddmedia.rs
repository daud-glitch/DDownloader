//! Dependency-free DDMedia container inspection. No decoding or transcoding.
use std::io::{self, Read};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    IsoBmff,
    MatroskaFamily,
    Wave,
    Flac,
    Ogg,
    Unknown,
}

/// Inspect a bounded prefix without allocating or trusting filename extensions.
pub fn detect(mut reader: impl Read) -> io::Result<Container> {
    let mut prefix = [0u8; 16];
    let mut len = 0;
    while len < prefix.len() {
        match reader.read(&mut prefix[len..]) {
            Ok(0) => break,
            Ok(n) => len += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    let b = &prefix[..len];
    Ok(if b.get(4..8) == Some(b"ftyp") && len >= 12 {
        Container::IsoBmff
    } else if b.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        Container::MatroskaFamily
    } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WAVE") {
        Container::Wave
    } else if b.starts_with(b"fLaC") {
        Container::Flac
    } else if b.starts_with(b"OggS") {
        Container::Ogg
    } else {
        Container::Unknown
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_container_signatures() {
        assert_eq!(detect(&b"\0\0\0\x18ftypisom"[..]).unwrap(), Container::IsoBmff);
        assert_eq!(detect(&[0x1a, 0x45, 0xdf, 0xa3][..]).unwrap(), Container::MatroskaFamily);
        assert_eq!(detect(&b"RIFF\0\0\0\0WAVE"[..]).unwrap(), Container::Wave);
        assert_eq!(detect(&b"fLaC"[..]).unwrap(), Container::Flac);
        assert_eq!(detect(&b"OggS"[..]).unwrap(), Container::Ogg);
    }

    #[test]
    fn unknown_and_truncated_inputs() {
        for b in [&b""[..], &b"RIFF"[..], &b"\0\0\0\x18ftyp"[..], &b"random"[..]] {
            assert_eq!(detect(b).unwrap(), Container::Unknown);
        }
    }
}
