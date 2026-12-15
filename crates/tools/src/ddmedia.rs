//! Dependency-free DDownloaderedia container inspection. No decoding or transcoding.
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
        assert_eq!(
            detect(&b"\0\0\0\x18ftypisom"[..]).unwrap(),
            Container::IsoBmff
        );
        assert_eq!(
            detect(&[0x1a, 0x45, 0xdf, 0xa3][..]).unwrap(),
            Container::MatroskaFamily
        );
        assert_eq!(detect(&b"RIFF\0\0\0\0WAVE"[..]).unwrap(), Container::Wave);
        assert_eq!(detect(&b"fLaC"[..]).unwrap(), Container::Flac);
        assert_eq!(detect(&b"OggS"[..]).unwrap(), Container::Ogg);
    }

    #[test]
    fn unknown_and_truncated_inputs() {
        for b in [
            &b""[..],
            &b"RIFF"[..],
            &b"\0\0\0\x18ftyp"[..],
            &b"random"[..],
        ] {
            assert_eq!(detect(b).unwrap(), Container::Unknown);
        }
    }
}

pub mod mp4 {
    use std::io::{self, Read, Seek, SeekFrom};

    #[derive(Debug, PartialEq, Eq)]
    pub struct Track {
        pub id: u32,
        pub handler: [u8; 4],
    }

    fn invalid() -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, "invalid MP4 box")
    }

    struct Atom {
        kind: [u8; 4],
        body: u64,
        end: u64,
    }

    fn atom(r: &mut (impl Read + Seek), pos: u64, limit: u64) -> io::Result<Atom> {
        if limit.saturating_sub(pos) < 8 {
            return Err(invalid());
        }
        r.seek(SeekFrom::Start(pos))?;
        let mut h = [0; 8];
        r.read_exact(&mut h)?;
        let size = u32::from_be_bytes(h[..4].try_into().unwrap());
        let (size, header) = match size {
            0 => (limit - pos, 8),
            1 => {
                if limit - pos < 16 {
                    return Err(invalid());
                }
                r.read_exact(&mut h[..4])?;
                let mut tail = [0; 4];
                r.read_exact(&mut tail)?;
                let high = u32::from_be_bytes(h[..4].try_into().unwrap());
                (
                    (u64::from(high) << 32) | u64::from(u32::from_be_bytes(tail)),
                    16,
                )
            }
            n => (u64::from(n), 8),
        };
        if size < header || size > limit - pos {
            return Err(invalid());
        }
        Ok(Atom {
            kind: h[4..].try_into().unwrap(),
            body: pos + header,
            end: pos + size,
        })
    }

    fn field<const N: usize>(
        r: &mut (impl Read + Seek),
        a: &Atom,
        offset: u64,
    ) -> io::Result<[u8; N]> {
        if offset > a.end - a.body || N as u64 > a.end - a.body - offset {
            return Err(invalid());
        }
        r.seek(SeekFrom::Start(a.body + offset))?;
        let mut bytes = [0; N];
        r.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    /// Decode time in media timescale units, not wall-clock time.
    #[derive(Debug, PartialEq, Eq)]
    pub struct Timing {
        pub timescale: u32,
        pub duration: u64,
    }

    fn timing(r: &mut (impl Read + Seek), a: &Atom) -> io::Result<Timing> {
        let (scale_offset, duration_offset, wide) = match field::<1>(r, a, 0)?[0] {
            0 => (12, 16, false),
            1 => (20, 24, true),
            _ => return Err(invalid()),
        };
        let timescale = u32::from_be_bytes(field(r, a, scale_offset)?);
        if timescale == 0 {
            return Err(invalid());
        }
        let duration = if wide {
            u64::from_be_bytes(field(r, a, duration_offset)?)
        } else {
            u64::from(u32::from_be_bytes(field(r, a, duration_offset)?))
        };
        Ok(Timing {
            timescale,
            duration,
        })
    }

    /// Read the media-header timing of each track, preserving integer precision.
    pub fn track_timings(mut r: impl Read + Seek) -> io::Result<Vec<(u32, Timing)>> {
        let limit = r.seek(SeekFrom::End(0))?;
        let mut pos = 0;
        let mut result = Vec::new();
        while pos < limit {
            let a = atom(&mut r, pos, limit)?;
            if &a.kind == b"moov" {
                let mut p = a.body;
                while p < a.end {
                    let t = atom(&mut r, p, a.end)?;
                    if &t.kind == b"trak" {
                        let info = track(&mut r, &t)?;
                        let mut q = t.body;
                        let mut found = None;
                        while q < t.end {
                            let m = atom(&mut r, q, t.end)?;
                            if &m.kind == b"mdia" {
                                let mut z = m.body;
                                while z < m.end {
                                    let h = atom(&mut r, z, m.end)?;
                                    if &h.kind == b"mdhd"
                                        && found.replace(timing(&mut r, &h)?).is_some()
                                    {
                                        return Err(invalid());
                                    }
                                    z = h.end;
                                }
                            }
                            q = m.end;
                        }
                        if result.len() >= 1024 || result.iter().any(|(id, _)| *id == info.id) {
                            return Err(invalid());
                        }
                        result.push((info.id, found.ok_or_else(invalid)?));
                    }
                    p = t.end;
                }
            }
            pos = a.end;
        }
        if result.is_empty() {
            return Err(invalid());
        }
        Ok(result)
    }

    /// Validate a decoding-time table and return sample count and total ticks.
    /// Entries are (sample_count, sample_delta), as in an MP4 stts box.
    pub fn decode_timing(entries: &[(u32, u32)]) -> io::Result<(u64, u64)> {
        let mut count = 0u64;
        let mut ticks = 0u64;
        for &(samples, delta) in entries {
            if samples == 0 {
                return Err(invalid());
            }
            count = count.checked_add(u64::from(samples)).ok_or_else(invalid)?;
            ticks = ticks
                .checked_add(u64::from(samples) * u64::from(delta))
                .ok_or_else(invalid)?;
        }
        Ok((count, ticks))
    }

    /// Convert ticks between timescales without floating point drift.
    pub fn rescale(ticks: u64, source: u32, target: u32) -> io::Result<u64> {
        if source == 0 || target == 0 {
            return Err(invalid());
        }
        let value = u128::from(ticks) * u128::from(target) / u128::from(source);
        u64::try_from(value).map_err(|_| invalid())
    }

    /// Read an stts box payload (FullBox header and entries), with bounded memory.
    pub fn read_stts(mut r: impl Read, payload_size: u64) -> io::Result<(u64, u64)> {
        let mut header = [0; 8];
        if payload_size < 8 {
            return Err(invalid());
        }
        r.read_exact(&mut header)?;
        let entries = u32::from_be_bytes(header[4..].try_into().unwrap());
        if header[..4] != [0; 4] || payload_size != 8 + u64::from(entries) * 8 {
            return Err(invalid());
        }
        let mut count = 0u64;
        let mut ticks = 0u64;
        for _ in 0..entries {
            let mut entry = [0; 8];
            r.read_exact(&mut entry)?;
            let samples = u32::from_be_bytes(entry[..4].try_into().unwrap());
            let delta = u32::from_be_bytes(entry[4..].try_into().unwrap());
            let (c, t) = decode_timing(&[(samples, delta)])?;
            count = count.checked_add(c).ok_or_else(invalid)?;
            ticks = ticks.checked_add(t).ok_or_else(invalid)?;
        }
        Ok((count, ticks))
    }

    /// Read stsz sample count and total payload bytes without allocating a table.
    pub fn read_stsz(mut r: impl Read, payload_size: u64) -> io::Result<(u32, u64)> {
        if payload_size < 12 {
            return Err(invalid());
        }
        let mut header = [0; 12];
        r.read_exact(&mut header)?;
        let fixed = u32::from_be_bytes(header[4..8].try_into().unwrap());
        let count = u32::from_be_bytes(header[8..12].try_into().unwrap());
        let expected = 12 + if fixed == 0 { u64::from(count) * 4 } else { 0 };
        if header[..4] != [0; 4] || payload_size != expected {
            return Err(invalid());
        }
        if fixed != 0 {
            return Ok((count, u64::from(fixed) * u64::from(count)));
        }
        let mut total = 0u64;
        for _ in 0..count {
            let mut size = [0; 4];
            r.read_exact(&mut size)?;
            total += u64::from(u32::from_be_bytes(size));
        }
        Ok((count, total))
    }

    /// Visit chunk offsets in stco/co64 without allocating the entire table.
    pub fn chunk_offsets(
        mut r: impl Read,
        payload_size: u64,
        wide: bool,
        mut visit: impl FnMut(u64) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut header = [0; 8];
        if payload_size < 8 {
            return Err(invalid());
        }
        r.read_exact(&mut header)?;
        let count = u32::from_be_bytes(header[4..].try_into().unwrap());
        let width = if wide { 8 } else { 4 };
        if header[..4] != [0; 4] || payload_size != 8 + u64::from(count) * width {
            return Err(invalid());
        }
        for _ in 0..count {
            let offset = if wide {
                let mut bytes = [0; 8];
                r.read_exact(&mut bytes)?;
                u64::from_be_bytes(bytes)
            } else {
                let mut bytes = [0; 4];
                r.read_exact(&mut bytes)?;
                u64::from(u32::from_be_bytes(bytes))
            };
            visit(offset)?;
        }
        Ok(())
    }

    /// Visit sample-to-chunk runs: first chunk, samples per chunk, description index.
    pub fn sample_to_chunk(
        mut r: impl Read,
        payload_size: u64,
        mut visit: impl FnMut(u32, u32, u32) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut header = [0; 8];
        if payload_size < 8 {
            return Err(invalid());
        }
        r.read_exact(&mut header)?;
        let count = u32::from_be_bytes(header[4..].try_into().unwrap());
        if header[..4] != [0; 4] || payload_size != 8 + u64::from(count) * 12 {
            return Err(invalid());
        }
        let mut previous = 0;
        for _ in 0..count {
            let mut entry = [0; 12];
            r.read_exact(&mut entry)?;
            let first = u32::from_be_bytes(entry[..4].try_into().unwrap());
            let samples = u32::from_be_bytes(entry[4..8].try_into().unwrap());
            let description = u32::from_be_bytes(entry[8..].try_into().unwrap());
            if first <= previous
                || (previous == 0 && first != 1)
                || samples == 0
                || description == 0
            {
                return Err(invalid());
            }
            visit(first, samples, description)?;
            previous = first;
        }
        Ok(())
    }

    /// Visit composition-time runs, preserving signed offsets in version 1.
    pub fn composition_offsets(
        mut r: impl Read,
        payload_size: u64,
        mut visit: impl FnMut(u32, i64) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut header = [0; 8];
        if payload_size < 8 {
            return Err(invalid());
        }
        r.read_exact(&mut header)?;
        let count = u32::from_be_bytes(header[4..].try_into().unwrap());
        if header[0] > 1 || header[1..4] != [0; 3] || payload_size != 8 + u64::from(count) * 8 {
            return Err(invalid());
        }
        for _ in 0..count {
            let mut entry = [0; 8];
            r.read_exact(&mut entry)?;
            let samples = u32::from_be_bytes(entry[..4].try_into().unwrap());
            let raw: [u8; 4] = entry[4..].try_into().unwrap();
            if samples == 0 {
                return Err(invalid());
            }
            let offset = if header[0] == 1 {
                i64::from(i32::from_be_bytes(raw))
            } else {
                i64::from(u32::from_be_bytes(raw))
            };
            visit(samples, offset)?;
        }
        Ok(())
    }

    /// Write a compact or extended ISO BMFF box header.
    pub fn write_box_header(
        mut out: impl std::io::Write,
        kind: [u8; 4],
        payload: u64,
    ) -> io::Result<u64> {
        if payload <= u64::from(u32::MAX) - 8 {
            out.write_all(&((payload + 8) as u32).to_be_bytes())?;
            out.write_all(&kind)?;
            Ok(8)
        } else {
            let size = payload.checked_add(16).ok_or_else(invalid)?;
            out.write_all(&1u32.to_be_bytes())?;
            out.write_all(&kind)?;
            out.write_all(&size.to_be_bytes())?;
            Ok(16)
        }
    }

    /// Copy exactly one media payload with bounded memory.
    /// The caller must discard the partial output on error.
    pub fn write_mdat(
        input: impl Read,
        mut out: impl std::io::Write,
        payload: u64,
    ) -> io::Result<u64> {
        let header = write_box_header(&mut out, *b"mdat", payload)?;
        let copied = io::copy(&mut input.take(payload), &mut out)?;
        if copied != payload {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "short media payload",
            ));
        }
        Ok(header + copied)
    }

    /// Write absolute chunk offsets after relocating a contiguous media payload.
    /// Always use co64 so relocation cannot change the size of the offset table.
    pub fn write_relocated_offsets(
        mut out: impl std::io::Write,
        offsets: &[u64],
        old_start: u64,
        old_end: u64,
        new_start: u64,
    ) -> io::Result<()> {
        let count = u32::try_from(offsets.len()).map_err(|_| invalid())?;
        let relocate = |offset: u64| {
            if offset < old_start || offset >= old_end {
                return Err(invalid());
            }
            new_start
                .checked_add(offset - old_start)
                .ok_or_else(invalid)
        };
        for &offset in offsets {
            relocate(offset)?;
        }
        write_box_header(&mut out, *b"co64", 8 + u64::from(count) * 8)?;
        out.write_all(&[0; 4])?;
        out.write_all(&count.to_be_bytes())?;
        for &offset in offsets {
            out.write_all(&relocate(offset)?.to_be_bytes())?;
        }
        Ok(())
    }

    /// Write a version-1 movie header with a 64-bit duration and identity matrix.
    pub fn write_movie_header(
        mut out: impl std::io::Write,
        timescale: u32,
        duration: u64,
        next_track: u32,
    ) -> io::Result<()> {
        if timescale == 0 || next_track == 0 {
            return Err(invalid());
        }
        let mut body = [0u8; 112];
        body[0] = 1;
        body[20..24].copy_from_slice(&timescale.to_be_bytes());
        body[24..32].copy_from_slice(&duration.to_be_bytes());
        body[32..36].copy_from_slice(&0x10000u32.to_be_bytes());
        body[36..38].copy_from_slice(&0x100u16.to_be_bytes());
        body[48..52].copy_from_slice(&0x10000u32.to_be_bytes());
        body[64..68].copy_from_slice(&0x10000u32.to_be_bytes());
        body[80..84].copy_from_slice(&0x40000000u32.to_be_bytes());
        body[108..112].copy_from_slice(&next_track.to_be_bytes());
        write_box_header(&mut out, *b"mvhd", body.len() as u64)?;
        out.write_all(&body)
    }

    /// Write a version-one media header. Duration is in media ticks.
    pub fn write_media_header(
        mut out: impl std::io::Write,
        timescale: u32,
        duration: u64,
    ) -> io::Result<()> {
        if timescale == 0 {
            return Err(invalid());
        }
        let mut body = [0u8; 36];
        body[0] = 1;
        body[20..24].copy_from_slice(&timescale.to_be_bytes());
        body[24..32].copy_from_slice(&duration.to_be_bytes());
        // ISO 639-2 "und" (undetermined).
        body[32..34].copy_from_slice(&0x55c4u16.to_be_bytes());
        write_box_header(&mut out, *b"mdhd", 36)?;
        out.write_all(&body)
    }

    /// Write a version-one track header for an unrotated audio or video track.
    /// Duration is in movie ticks; dimensions are integer pixels.
    pub fn write_track_header(
        mut out: impl std::io::Write,
        id: u32,
        duration: u64,
        dimensions: Option<(u16, u16)>,
    ) -> io::Result<()> {
        if id == 0 || dimensions.is_some_and(|(w, h)| w == 0 || h == 0) {
            return Err(invalid());
        }
        let mut body = [0u8; 96];
        body[0] = 1;
        body[3] = 7;
        body[20..24].copy_from_slice(&id.to_be_bytes());
        body[28..36].copy_from_slice(&duration.to_be_bytes());
        if let Some((w, h)) = dimensions {
            body[88..92].copy_from_slice(&(u32::from(w) << 16).to_be_bytes());
            body[92..96].copy_from_slice(&(u32::from(h) << 16).to_be_bytes());
        } else {
            body[48..50].copy_from_slice(&0x100u16.to_be_bytes());
        }
        body[52..56].copy_from_slice(&0x10000u32.to_be_bytes());
        body[68..72].copy_from_slice(&0x10000u32.to_be_bytes());
        body[84..88].copy_from_slice(&0x40000000u32.to_be_bytes());
        write_box_header(&mut out, *b"tkhd", 96)?;
        out.write_all(&body)
    }

    /// Preserve complete sample entries, including codec configuration boxes.
    /// Entries must be supplied as complete ISO BMFF boxes, not raw codec data.
    pub fn write_sample_descriptions(
        mut out: impl std::io::Write,
        entries: &[&[u8]],
    ) -> io::Result<()> {
        let count = u32::try_from(entries.len()).map_err(|_| invalid())?;
        if count == 0 {
            return Err(invalid());
        }
        let mut size = 8u64;
        for &entry in entries {
            let len = entry.len() as u64;
            let a = atom(&mut std::io::Cursor::new(entry), 0, len)?;
            if a.end != len || len - a.body < 8 || entry[..4] == [0; 4] {
                return Err(invalid());
            }
            size = size.checked_add(len).ok_or_else(invalid)?;
        }
        write_box_header(&mut out, *b"stsd", size)?;
        out.write_all(&[0; 4])?;
        out.write_all(&count.to_be_bytes())?;
        for entry in entries {
            out.write_all(entry)?;
        }
        Ok(())
    }

    /// Assemble a container from complete child boxes without modifying their payloads.
    /// Callers are responsible for the semantic validity of the child boxes.
    pub fn write_container(
        mut out: impl std::io::Write,
        kind: [u8; 4],
        children: &[&[u8]],
    ) -> io::Result<()> {
        if !matches!(
            &kind,
            b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"dinf"
        ) {
            return Err(invalid());
        }
        let mut size = 0u64;
        for &child in children {
            let len = child.len() as u64;
            let a = atom(&mut std::io::Cursor::new(child), 0, len)?;
            if a.end != len || child[..4] == [0; 4] {
                return Err(invalid());
            }
            size = size.checked_add(len).ok_or_else(invalid)?;
        }
        write_box_header(&mut out, kind, size)?;
        for child in children {
            out.write_all(child)?;
        }
        Ok(())
    }

    /// Validate that a candidate pair contains exactly one video and one audio track.
    /// This is a preflight only: codec compatibility and sample extents must still
    /// be checked before a native merge is attempted.
    pub fn merge_preflight(
        mut video: impl Read + Seek,
        mut audio: impl Read + Seek,
    ) -> io::Result<(Timing, Timing)> {
        fn single(r: &mut (impl Read + Seek), handler: [u8; 4]) -> io::Result<Timing> {
            let tracks = tracks(&mut *r)?;
            if tracks.len() != 1 || tracks[0].handler != handler {
                return Err(invalid());
            }
            let mut timings = track_timings(r)?;
            if timings.len() != 1 || timings[0].0 != tracks[0].id {
                return Err(invalid());
            }
            Ok(timings.remove(0).1)
        }
        Ok((single(&mut video, *b"vide")?, single(&mut audio, *b"soun")?))
    }

    /// Stream two media payloads into one mdat, returning the payload offsets.
    /// The caller must relocate both tracks' chunk tables to these offsets.
    pub fn write_combined_media(
        mut video: impl Read,
        video_len: u64,
        mut audio: impl Read,
        audio_len: u64,
        mut out: impl std::io::Write,
        start: u64,
    ) -> io::Result<(u64, u64)> {
        if video_len == 0 || audio_len == 0 {
            return Err(invalid());
        }
        let total = video_len.checked_add(audio_len).ok_or_else(invalid)?;
        let header = if total <= u64::from(u32::MAX) - 8 {
            8
        } else {
            16
        };
        let first = start.checked_add(header).ok_or_else(invalid)?;
        let second = first.checked_add(video_len).ok_or_else(invalid)?;
        second.checked_add(audio_len).ok_or_else(invalid)?;
        write_box_header(&mut out, *b"mdat", total)?;
        if io::copy(&mut (&mut video).take(video_len), &mut out)? != video_len
            || io::copy(&mut (&mut audio).take(audio_len), &mut out)? != audio_len
        {
            return Err(invalid());
        }
        Ok((first, second))
    }

    fn track(r: &mut (impl Read + Seek), a: &Atom) -> io::Result<Track> {
        let mut pos = a.body;
        let mut id = None;
        let mut handler = None;
        while pos < a.end {
            let child = atom(r, pos, a.end)?;
            match &child.kind {
                b"tkhd" => {
                    let offset = match field::<1>(r, &child, 0)?[0] {
                        0 => 12,
                        1 => 20,
                        _ => return Err(invalid()),
                    };
                    let value = u32::from_be_bytes(field(r, &child, offset)?);
                    if value == 0 || id.replace(value).is_some() {
                        return Err(invalid());
                    }
                }
                b"mdia" => {
                    let mut p = child.body;
                    while p < child.end {
                        let sub = atom(r, p, child.end)?;
                        if &sub.kind == b"hdlr" && handler.replace(field(r, &sub, 8)?).is_some() {
                            return Err(invalid());
                        }
                        p = sub.end;
                    }
                }
                _ => {}
            }
            pos = child.end;
        }
        Ok(Track {
            id: id.ok_or_else(invalid)?,
            handler: handler.ok_or_else(invalid)?,
        })
    }

    /// Inspect movie track headers without reading media payloads into memory.
    pub fn tracks(mut r: impl Read + Seek) -> io::Result<Vec<Track>> {
        let limit = r.seek(SeekFrom::End(0))?;
        let mut pos = 0;
        let mut result = Vec::new();
        let mut movie = false;
        while pos < limit {
            let a = atom(&mut r, pos, limit)?;
            if &a.kind == b"moov" {
                if movie {
                    return Err(invalid());
                }
                movie = true;
                let mut p = a.body;
                while p < a.end {
                    let child = atom(&mut r, p, a.end)?;
                    if &child.kind == b"trak" {
                        if result.len() >= 1024 {
                            return Err(invalid());
                        }
                        let t = track(&mut r, &child)?;
                        if result.iter().any(|old: &Track| old.id == t.id) {
                            return Err(invalid());
                        }
                        result.push(t);
                    }
                    p = child.end;
                }
            }
            pos = a.end;
        }
        if !movie || result.is_empty() {
            return Err(invalid());
        }
        Ok(result)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::io::Cursor;

        fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
            let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
            v.extend(kind);
            v.extend(body);
            v
        }

        fn sample(id: u32, handler: &[u8; 4]) -> Vec<u8> {
            let mut tkhd = [0; 16];
            tkhd[12..].copy_from_slice(&id.to_be_bytes());
            let mut hdlr = [0; 12];
            hdlr[8..].copy_from_slice(handler);
            let mut body = boxed(b"tkhd", &tkhd);
            body.extend(boxed(b"mdia", &boxed(b"hdlr", &hdlr)));
            boxed(b"trak", &body)
        }

        #[test]
        fn reads_mapping_and_composition() {
            let mapping = [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0, 1];
            sample_to_chunk(&mapping[..], 20, |first, samples, description| {
                assert_eq!((first, samples, description), (1, 3, 1));
                Ok(())
            })
            .unwrap();
            let mut invalid_mapping = mapping;
            invalid_mapping[11] = 2;
            assert!(sample_to_chunk(&invalid_mapping[..], 20, |_, _, _| Ok(())).is_err());
            let composition = [1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2, 255, 255, 255, 254];
            composition_offsets(&composition[..], 16, |count, offset| {
                assert_eq!((count, offset), (2, -2));
                Ok(())
            })
            .unwrap();
        }

        #[test]
        fn reads_chunk_offsets() {
            let bytes = [0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 12, 0, 0, 0, 30];
            let mut offsets = Vec::new();
            chunk_offsets(&bytes[..], 16, false, |offset| {
                offsets.push(offset);
                Ok(())
            })
            .unwrap();
            assert_eq!(offsets, [12, 30]);
            assert!(chunk_offsets(&bytes[..], 16, true, |_| Ok(())).is_err());
        }

        #[test]
        fn writes_media_boxes() {
            let mut out = Vec::new();
            assert_eq!(write_mdat(&b"abc"[..], &mut out, 3).unwrap(), 11);
            assert_eq!(out, b"\0\0\0\x0bmdatabc");
            assert!(write_mdat(&b"a"[..], Vec::new(), 2).is_err());
            let mut large = Vec::new();
            assert_eq!(write_box_header(&mut large, *b"mdat", 1 << 32).unwrap(), 16);
            assert_eq!(&large[..8], b"\0\0\0\x01mdat");
            assert_eq!(
                u64::from_be_bytes(large[8..].try_into().unwrap()),
                (1 << 32) + 16
            );
            assert!(write_box_header(Vec::new(), *b"mdat", u64::MAX).is_err());
        }

        #[test]
        fn relocates_chunk_offsets() {
            let mut out = Vec::new();
            write_relocated_offsets(&mut out, &[100, 120], 100, 140, 1 << 32).unwrap();
            assert_eq!(&out[4..8], b"co64");
            let mut offsets = Vec::new();
            chunk_offsets(&out[8..], 24, true, |offset| {
                offsets.push(offset);
                Ok(())
            })
            .unwrap();
            assert_eq!(offsets, [1 << 32, (1 << 32) + 20]);
            assert!(write_relocated_offsets(Vec::new(), &[140], 100, 140, 0).is_err());
            assert!(write_relocated_offsets(Vec::new(), &[101], 100, 140, u64::MAX).is_err());
        }

        #[test]
        fn writes_movie_header() {
            let mut out = Vec::new();
            write_movie_header(&mut out, 1000, 1 << 40, 3).unwrap();
            assert_eq!(out.len(), 120);
            assert_eq!(&out[4..8], b"mvhd");
            let mut reader = Cursor::new(out);
            let a = atom(&mut reader, 0, 120).unwrap();
            assert_eq!(
                timing(&mut reader, &a).unwrap(),
                Timing {
                    timescale: 1000,
                    duration: 1 << 40,
                }
            );
            assert!(write_movie_header(Vec::new(), 0, 1, 2).is_err());
        }

        #[test]
        fn writes_track_and_media_headers() {
            let mut out = Vec::new();
            write_media_header(&mut out, 48000, 96000).unwrap();
            let mut reader = Cursor::new(out);
            let a = atom(&mut reader, 0, 44).unwrap();
            assert_eq!(a.kind, *b"mdhd");
            assert_eq!(timing(&mut reader, &a).unwrap().duration, 96000);
            let mut out = Vec::new();
            write_track_header(&mut out, 2, 2000, Some((1920, 1080))).unwrap();
            assert_eq!(out.len(), 104);
            assert_eq!(&out[4..8], b"tkhd");
            assert_eq!(&out[28..32], &2u32.to_be_bytes());
            assert_eq!(&out[96..100], &(1920u32 << 16).to_be_bytes());
            assert!(write_track_header(Vec::new(), 0, 1, None).is_err());
        }

        #[test]
        fn preserves_sample_entry_bytes() {
            let entry = boxed(b"mp4a", &[0, 0, 0, 0, 0, 0, 0, 1]);
            let mut out = Vec::new();
            write_sample_descriptions(&mut out, &[&entry]).unwrap();
            assert_eq!(&out[4..8], b"stsd");
            assert_eq!(&out[12..16], &1u32.to_be_bytes());
            assert_eq!(&out[16..], entry.as_slice());
            assert!(write_sample_descriptions(Vec::new(), &[]).is_err());
            assert!(write_sample_descriptions(Vec::new(), &[&entry[..7]]).is_err());
        }

        #[test]
        fn assembles_container_children() {
            let mut header = Vec::new();
            write_movie_header(&mut header, 1000, 2000, 2).unwrap();
            let track = sample(1, b"vide");
            let mut movie = Vec::new();
            write_container(&mut movie, *b"moov", &[&header, &track]).unwrap();
            assert_eq!(tracks(Cursor::new(movie)).unwrap()[0].id, 1);
            assert!(write_container(Vec::new(), *b"moov", &[&track[..7]]).is_err());
            assert!(write_container(Vec::new(), *b"mdat", &[]).is_err());
        }

        #[test]
        fn merge_preflight_checks_track_roles() {
            fn timed_track(id: u32, handler: &[u8; 4]) -> Vec<u8> {
                let mut tkhd = [0; 16];
                tkhd[12..].copy_from_slice(&id.to_be_bytes());
                let mut hdlr = [0; 12];
                hdlr[8..].copy_from_slice(handler);
                let mut media = Vec::new();
                write_media_header(&mut media, 1000, 2000).unwrap();
                media.extend(boxed(b"hdlr", &hdlr));
                let mut track = boxed(b"tkhd", &tkhd);
                track.extend(boxed(b"mdia", &media));
                boxed(b"moov", &boxed(b"trak", &track))
            }
            let video = timed_track(1, b"vide");
            let audio = timed_track(1, b"soun");
            let (v, a) = merge_preflight(Cursor::new(&video), Cursor::new(&audio)).unwrap();
            assert_eq!(v, a);
            assert_eq!(v.duration, 2000);
            assert!(merge_preflight(Cursor::new(&audio), Cursor::new(&video)).is_err());
        }

        #[test]
        fn combines_media_payloads() {
            let mut out = Vec::new();
            let offsets =
                write_combined_media(&b"abc"[..], 3, &b"de"[..], 2, &mut out, 24).unwrap();
            assert_eq!(offsets, (32, 35));
            assert_eq!(&out, b"\x00\x00\x00\x0dmdatabcde");
            assert!(write_combined_media(&b"a"[..], 2, &b"b"[..], 1, Vec::new(), 0).is_err());
        }

        #[test]
        fn reads_sample_sizes() {
            let fixed = [0, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 3];
            assert_eq!(read_stsz(&fixed[..], 12).unwrap(), (3, 30));
            let variable = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 5, 0, 0, 0, 9];
            assert_eq!(read_stsz(&variable[..], 20).unwrap(), (2, 14));
            assert!(read_stsz(&variable[..16], 20).is_err());
        }

        #[test]
        fn reads_stts_payload() {
            let bytes = [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0, 10];
            assert_eq!(read_stts(&bytes[..], 16).unwrap(), (3, 30));
            assert!(read_stts(&bytes[..], 15).is_err());
            assert!(read_stts(&bytes[..12], 16).is_err());
        }

        #[test]
        fn timing_arithmetic() {
            assert_eq!(decode_timing(&[(30, 1000), (2, 500)]).unwrap(), (32, 31000));
            assert!(decode_timing(&[(0, 1)]).is_err());
            assert!(decode_timing(&[(u32::MAX, u32::MAX); 2]).is_err());
            assert_eq!(rescale(48000, 48000, 90000).unwrap(), 90000);
            assert!(rescale(1, 0, 1).is_err());
            assert!(rescale(u64::MAX, 1, 2).is_err());
        }

        #[test]
        fn reads_audio_and_video_tracks() {
            let mut body = sample(1, b"vide");
            body.extend(sample(2, b"soun"));
            let found = tracks(Cursor::new(boxed(b"moov", &body))).unwrap();
            assert_eq!(
                found,
                vec![
                    Track {
                        id: 1,
                        handler: *b"vide"
                    },
                    Track {
                        id: 2,
                        handler: *b"soun"
                    }
                ]
            );
        }

        #[test]
        fn rejects_truncation_and_duplicate_ids() {
            let mut body = sample(1, b"vide");
            body.extend(sample(1, b"soun"));
            assert!(tracks(Cursor::new(boxed(b"moov", &body))).is_err());
            let mut bytes = boxed(b"moov", &sample(1, b"vide"));
            bytes.pop();
            assert!(tracks(Cursor::new(bytes)).is_err());
        }
    }
}
