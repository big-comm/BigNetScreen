//! An MP4 subtitle track read through the sample table in the file's
//! header, without reading the film around it.
//!
//! Every MP4 lists where each sample of each track lies (`stco`/`co64`,
//! `stsc`, `stsz`) and when it plays (`stts`), so a track of a thousand lines
//! is a thousand small reads. A fragmented file keeps its tables in the
//! fragments instead and gives `None`, for a reader that goes through the
//! whole file.

#![deny(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::indexing_slicing
)]

use std::fs::File;
use std::os::unix::fs::FileExt;

use super::cues::{Cue, MAX_CUES, plain_text};

/// The largest `moov` read whole: its tables run to a few megabytes for a
/// long film.
const MAX_MOOV_BYTES: u64 = 64 << 20;
/// The largest sample read: one line with its style records.
const MAX_SAMPLE_BYTES: u32 = 64 << 10;
/// How many top-level boxes are looked through for `moov`.
const MAX_TOP_LEVEL_BOXES: usize = 64;

/// The lines of the `place`-th subtitle track, counted in the order the file
/// lists its tracks. `None` when the file is not an MP4, the track is not
/// `tx3g` text, or its samples are not in the header's tables.
pub(super) fn mp4_cues(file: &File, place: u32) -> Option<Vec<Cue>> {
    let moov = moov(file)?;
    if boxes(&moov).any(|(kind, _)| kind == *b"mvex") {
        return None;
    }
    let track = boxes(&moov)
        .filter(|(kind, _)| kind == b"trak")
        .filter(|(_, trak)| is_subtitle(trak))
        .nth(usize::try_from(place).ok()?)?
        .1;
    let media = child(track, b"mdia")?;
    let timescale = media_timescale(child(media, b"mdhd")?)?;
    let table = child(child(media, b"minf")?, b"stbl")?;
    let description = child(table, b"stsd")?;
    if description.get(12..16)? != b"tx3g" {
        return None;
    }
    let durations = time_to_sample(child(table, b"stts")?)?;
    let sizes = sample_sizes(child(table, b"stsz")?)?;
    let offsets = sample_offsets(table, &sizes)?;
    if offsets.len() != sizes.len() || durations.len() < sizes.len() {
        return None;
    }
    let mut lines = Vec::with_capacity(sizes.len());
    let mut ticks = 0u64;
    for ((offset, size), duration) in offsets.iter().zip(&sizes).zip(&durations) {
        let start = nanoseconds(ticks, timescale)?;
        ticks = ticks.checked_add(u64::from(*duration))?;
        let end = nanoseconds(ticks, timescale)?;
        if *size > MAX_SAMPLE_BYTES {
            return None;
        }
        let mut sample = vec![0; usize::try_from(*size).ok()?];
        file.read_exact_at(&mut sample, *offset).ok()?;
        let length = usize::from(u16::from_be_bytes([*sample.first()?, *sample.get(1)?]));
        let text = sample.get(2..length.checked_add(2)?)?;
        lines.push(Cue {
            start,
            end: Some(end),
            text: plain_text(&String::from_utf8_lossy(text)),
        });
    }
    Some(lines)
}

/// The `moov` box's contents, found among the top-level boxes by their
/// headers alone.
fn moov(file: &File) -> Option<Vec<u8>> {
    let length = file.metadata().ok()?.len();
    let mut at = 0u64;
    let mut ftyp = false;
    for _ in 0..MAX_TOP_LEVEL_BOXES {
        let mut header = [0; 16];
        let read = file.read_at(&mut header, at).ok()?;
        let (kind, body, size) = box_header(header.get(..read)?, length.checked_sub(at)?)?;
        match &kind {
            b"ftyp" => ftyp = true,
            b"moov" if ftyp => {
                let body_length = size.checked_sub(body)?;
                if body_length > MAX_MOOV_BYTES {
                    return None;
                }
                let mut moov = vec![0; usize::try_from(body_length).ok()?];
                file.read_exact_at(&mut moov, at.checked_add(body)?).ok()?;
                return Some(moov);
            }
            _ if !ftyp => return None,
            _ => {}
        }
        at = at.checked_add(size)?;
    }
    None
}

/// A box's type, header length and whole size, from its first bytes;
/// `remaining` is what is left of its container, where a size of 0 runs.
fn box_header(header: &[u8], remaining: u64) -> Option<([u8; 4], u64, u64)> {
    let size = u32::from_be_bytes(header.get(..4)?.try_into().ok()?);
    let kind: [u8; 4] = header.get(4..8)?.try_into().ok()?;
    let (body, size) = match size {
        0 => (8, remaining),
        1 => (16, u64::from_be_bytes(header.get(8..16)?.try_into().ok()?)),
        size => (8, u64::from(size)),
    };
    (size >= body && size <= remaining).then_some((kind, body, size))
}

/// The boxes inside a box's contents, stopping at the first that does not fit.
fn boxes(data: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    let mut rest = data;
    std::iter::from_fn(move || {
        let (kind, body, size) = box_header(rest, rest.len() as u64)?;
        let contents = rest.get(usize::try_from(body).ok()?..usize::try_from(size).ok()?)?;
        rest = rest.get(usize::try_from(size).ok()?..)?;
        Some((kind, contents))
    })
}

fn child<'a>(data: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(data)
        .find(|(found, _)| found == kind)
        .map(|(_, contents)| contents)
}

/// Whether a track's handler is one of subtitles: `sbtl` (3GPP timed text),
/// `text` (QuickTime) or `subt` (MPEG-4 Part 30).
fn is_subtitle(trak: &[u8]) -> bool {
    child(trak, b"mdia")
        .and_then(|media| child(media, b"hdlr"))
        .and_then(|handler| handler.get(8..12))
        .is_some_and(|kind| matches!(kind, b"sbtl" | b"text" | b"subt"))
}

/// Ticks a second, from `mdhd` of version 0 or 1.
fn media_timescale(header: &[u8]) -> Option<u32> {
    let at: usize = match *header.first()? {
        0 => 12,
        1 => 20,
        _ => return None,
    };
    let timescale = u32::from_be_bytes(header.get(at..at.checked_add(4)?)?.try_into().ok()?);
    (timescale > 0).then_some(timescale)
}

fn nanoseconds(ticks: u64, timescale: u32) -> Option<u64> {
    let nanoseconds = u128::from(ticks)
        .checked_mul(1_000_000_000)?
        .checked_div(u128::from(timescale))?;
    u64::try_from(nanoseconds).ok()
}

/// The big-endian `u32` at `at`.
fn word(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        data.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// Each sample's duration in ticks, from `stts`.
fn time_to_sample(stts: &[u8]) -> Option<Vec<u32>> {
    let entries = word(stts, 4)?;
    let mut durations = Vec::new();
    for entry in 0..usize::try_from(entries).ok()? {
        let at = entry.checked_mul(8)?.checked_add(8)?;
        let (count, delta) = (word(stts, at)?, word(stts, at.checked_add(4)?)?);
        let total = durations.len().checked_add(usize::try_from(count).ok()?)?;
        if total > MAX_CUES {
            return None;
        }
        durations.resize(total, delta);
    }
    Some(durations)
}

/// Each sample's size in bytes, from `stsz`.
fn sample_sizes(stsz: &[u8]) -> Option<Vec<u32>> {
    let (fixed, count) = (word(stsz, 4)?, usize::try_from(word(stsz, 8)?).ok()?);
    if count > MAX_CUES {
        return None;
    }
    if fixed != 0 {
        return Some(vec![fixed; count]);
    }
    (0..count)
        .map(|sample| word(stsz, sample.checked_mul(4)?.checked_add(12)?))
        .collect()
}

/// Each sample's place in the file, from its chunk's offset (`stco` or
/// `co64`), the samples per chunk (`stsc`) and the sizes before it.
fn sample_offsets(table: &[u8], sizes: &[u32]) -> Option<Vec<u64>> {
    let chunks: Vec<u64> = match (child(table, b"stco"), child(table, b"co64")) {
        (Some(stco), _) => (0..usize::try_from(word(stco, 4)?).ok()?)
            .map(|chunk| word(stco, chunk.checked_mul(4)?.checked_add(8)?).map(u64::from))
            .collect::<Option<_>>()?,
        (None, Some(co64)) => (0..usize::try_from(word(co64, 4)?).ok()?)
            .map(|chunk| {
                let at = chunk.checked_mul(8)?.checked_add(8)?;
                Some(u64::from_be_bytes(
                    co64.get(at..at.checked_add(8)?)?.try_into().ok()?,
                ))
            })
            .collect::<Option<_>>()?,
        (None, None) => return None,
    };
    let stsc = child(table, b"stsc")?;
    let runs: Vec<(u32, u32)> = (0..usize::try_from(word(stsc, 4)?).ok()?)
        .map(|run| {
            let at = run.checked_mul(12)?.checked_add(8)?;
            Some((word(stsc, at)?, word(stsc, at.checked_add(4)?)?))
        })
        .collect::<Option<_>>()?;
    let mut offsets = Vec::with_capacity(sizes.len());
    let mut sizes = sizes.iter();
    for (index, chunk_offset) in chunks.iter().enumerate() {
        let chunk = u32::try_from(index.checked_add(1)?).ok()?;
        let per_chunk = runs
            .iter()
            .take_while(|(first, _)| *first <= chunk)
            .last()
            .map(|(_, samples)| *samples)?;
        let mut offset = *chunk_offset;
        for _ in 0..per_chunk {
            let Some(size) = sizes.next() else {
                return Some(offsets);
            };
            offsets.push(offset);
            offset = offset.checked_add(u64::from(*size))?;
        }
    }
    Some(offsets)
}
