// Apple Live Photos pairing: metadata parsers, classification and the
// blueprint (CreateMediaItems) upload path. Ported from xob0t/gotohp
// (core/livephoto*.go, core/create_media_items.go); see README limitations.

use crate::uploader::{hash_check_key, upload_component_raw, Credential};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const MAX_PHOTO_SCAN: u64 = 64 << 20;
const MAX_ID_LEN: usize = 256;
const MAX_DEPTH: u32 = 32;

// ---------- generic byte helpers ----------

fn read_at(file: &File, offset: u64, buf: &mut [u8]) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileExt;
        let mut filled = 0;
        while filled < buf.len() {
            let n = file
                .read_at(&mut buf[filled..], offset + filled as u64)
                .map_err(|e| format!("read metadata: {e}"))?;
            if n == 0 {
                return Err("unexpected EOF in metadata".into());
            }
            filled += n;
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let mut f = file
            .try_clone()
            .map_err(|e| format!("read metadata: {e}"))?;
        f.seek(SeekFrom::Start(offset))
            .map_err(|e| format!("read metadata: {e}"))?;
        f.read_exact(buf).map_err(|e| format!("read metadata: {e}"))
    }
}

fn read_range(path: &Path, start: u64, len: usize) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(|e| format!("open metadata: {e}"))?;
    let mut buf = vec![0u8; len];
    read_at(&file, start, &mut buf)?;
    Ok(buf)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

pub fn is_canonical_uuid(value: &str) -> bool {
    if value.len() != 36 {
        return false;
    }
    value.bytes().enumerate().all(|(i, c)| {
        if matches!(i, 8 | 13 | 18 | 23) {
            c == b'-'
        } else {
            c.is_ascii_hexdigit()
        }
    })
}

// ---------- photo content identifier (Apple MakerNote tag 17) ----------

fn parse_maker_note(data: &[u8]) -> Result<Option<String>, String> {
    const HEADER: &[u8] = b"Apple iOS\x00";
    if data.len() < 16 || &data[..HEADER.len()] != HEADER {
        return Err("invalid Apple Maker Note header".into());
    }
    let little = match &data[12..14] {
        b"II" => true,
        b"MM" => false,
        _ => return Err("invalid Apple Maker Note byte order".into()),
    };
    let u16at = |pos: usize| -> u16 {
        let b = [data[pos], data[pos + 1]];
        if little { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) }
    };
    let u32at = |pos: usize| -> u32 {
        let b = [data[pos], data[pos + 1], data[pos + 2], data[pos + 3]];
        if little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }
    };
    let count = u16at(14) as usize;
    if count == 0 || 16 + count * 12 > data.len() {
        return Err("invalid Apple Maker Note entry table".into());
    }
    for idx in 0..count {
        let e = 16 + idx * 12;
        if u16at(e) != 17 {
            continue;
        }
        if u16at(e + 2) != 2 {
            return Err("Apple content identifier has unexpected type".into());
        }
        let vlen = u32at(e + 4) as usize;
        if vlen == 0 || vlen > MAX_ID_LEN {
            return Err("Apple content identifier has invalid length".into());
        }
        let value: &[u8] = if vlen <= 4 {
            &data[e + 8..e + 8 + vlen]
        } else {
            let off = u32at(e + 8) as usize;
            if off > data.len() || vlen > data.len() - off {
                return Err("Apple content identifier points outside Maker Note".into());
            }
            &data[off..off + vlen]
        };
        let text = String::from_utf8_lossy(value);
        let id = text.trim_matches(['\0', ' ', '\t', '\r', '\n']);
        if !is_canonical_uuid(id) {
            return Err("Apple content identifier is not a canonical UUID".into());
        }
        return Ok(Some(id.to_string()));
    }
    Ok(None)
}

pub fn read_photo_identifier(path: &Path) -> Result<Option<String>, String> {
    let size = std::fs::metadata(path).map_err(|e| format!("stat photo metadata: {e}"))?.len();
    if size == 0 {
        return Ok(None);
    }
    let scan_len = size.min(MAX_PHOTO_SCAN) as usize;
    let data = read_range(path, 0, scan_len)?;
    let marker = b"Apple iOS\x00";
    let mut search_from = 0usize;
    let mut last_err: Option<String> = None;
    while search_from < data.len() {
        let Some(rel) = find_subslice(&data[search_from..], marker) else { break };
        let at = search_from + rel;
        match parse_maker_note(&data[at..]) {
            Ok(Some(id)) => return Ok(Some(id)),
            Ok(None) => {}
            Err(e) => last_err = Some(e),
        }
        search_from = at + marker.len();
    }
    match last_err {
        Some(e) => Err(e),
        None => Ok(None),
    }
}

// ---------- video metadata (MP4/QuickTime boxes) ----------

#[derive(Clone, Copy)]
struct Mp4Box {
    typ: [u8; 4],
    payload_start: u64,
    end: u64,
}

fn read_box(file: &File, offset: u64, parent_end: u64) -> Result<Mp4Box, String> {
    if parent_end.saturating_sub(offset) < 8 {
        return Err(format!("truncated QuickTime box header at {offset}"));
    }
    let mut header = [0u8; 16];
    read_at(file, offset, &mut header[..8])?;
    let mut box_size = u32::from_be_bytes(header[..4].try_into().unwrap()) as u64;
    let mut header_size = 8u64;
    if box_size == 1 {
        if parent_end - offset < 16 {
            return Err(format!("truncated extended QuickTime box header at {offset}"));
        }
        read_at(file, offset + 8, &mut header[8..16])?;
        box_size = u64::from_be_bytes(header[8..16].try_into().unwrap());
        header_size = 16;
    } else if box_size == 0 {
        box_size = parent_end - offset;
    }
    if box_size < header_size || box_size > parent_end - offset {
        return Err(format!("invalid QuickTime box size at {offset}"));
    }
    let mut typ = [0u8; 4];
    typ.copy_from_slice(&header[4..8]);
    Ok(Mp4Box {
        typ,
        payload_start: offset + header_size,
        end: offset + box_size,
    })
}

fn is_container(typ: &[u8; 4]) -> bool {
    matches!(
        typ,
        b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"udta" | b"meta"
    )
}

fn meta_children_start(file: &File, b: &Mp4Box) -> Result<u64, String> {
    let payload_size = b.end - b.payload_start;
    if payload_size < 8 {
        return Err("truncated QuickTime meta box".into());
    }
    let mut header = [0u8; 8];
    read_at(file, b.payload_start, &mut header)?;
    let first_child_size = u32::from_be_bytes(header[..4].try_into().unwrap()) as u64;
    if (8..=payload_size).contains(&first_child_size) {
        Ok(b.payload_start)
    } else if payload_size < 12 {
        Err("truncated ISO meta box".into())
    } else {
        Ok(b.payload_start + 4)
    }
}

fn read_direct_boxes(file: &File, start: u64, end: u64) -> Result<Vec<Mp4Box>, String> {
    let mut boxes = Vec::new();
    let mut offset = start;
    while offset < end {
        let b = read_box(file, offset, end)?;
        offset = b.end;
        boxes.push(b);
    }
    Ok(boxes)
}

fn read_payload(file: &File, b: &Mp4Box, max: u64) -> Result<Vec<u8>, String> {
    let size = b.end - b.payload_start;
    if size > max {
        return Err(format!("{} box payload is too large", String::from_utf8_lossy(&b.typ)));
    }
    let mut buf = vec![0u8; size as usize];
    if size > 0 {
        read_at(file, b.payload_start, &mut buf)?;
    }
    Ok(buf)
}

fn read_keys(file: &File, b: &Mp4Box) -> Result<Vec<String>, String> {
    let payload = read_payload(file, b, 4 << 20)?;
    if payload.len() < 8 {
        return Err("truncated QuickTime keys box".into());
    }
    let count = u32::from_be_bytes(payload[4..8].try_into().unwrap()) as usize;
    if count > (payload.len() - 8) / 8 {
        return Err("invalid QuickTime metadata key count".into());
    }
    let mut keys = Vec::with_capacity(count);
    let mut off = 8usize;
    for _ in 0..count {
        if payload.len() - off < 8 {
            return Err("truncated QuickTime metadata key".into());
        }
        let entry_size = u32::from_be_bytes(payload[off..off + 4].try_into().unwrap()) as usize;
        if entry_size < 8 || entry_size > payload.len() - off {
            return Err("invalid QuickTime metadata key size".into());
        }
        if &payload[off + 4..off + 8] != b"mdta" {
            keys.push(String::new());
        } else {
            keys.push(
                String::from_utf8_lossy(&payload[off + 8..off + entry_size]).into_owned(),
            );
        }
        off += entry_size;
    }
    Ok(keys)
}

fn read_item_value(
    file: &File,
    ilst: &Mp4Box,
    wanted_index: u32,
) -> Result<Option<String>, String> {
    let items = read_direct_boxes(file, ilst.payload_start, ilst.end)?;
    for item in items {
        if u32::from_be_bytes(item.typ) != wanted_index {
            continue;
        }
        let values = read_direct_boxes(file, item.payload_start, item.end)?;
        for value in values {
            if &value.typ != b"data" || value.end - value.payload_start < 8 {
                continue;
            }
            let payload = read_payload(file, &value, (MAX_ID_LEN + 8) as u64)?;
            return Ok(Some(
                String::from_utf8_lossy(&payload[8..]).into_owned(),
            ));
        }
    }
    Ok(None)
}

fn read_content_identifier(file: &File, meta: &Mp4Box) -> Result<Option<String>, String> {
    let start = meta_children_start(file, meta)?;
    let children = read_direct_boxes(file, start, meta.end)?;
    let (mut keys_box, mut ilst_box) = (None, None);
    for c in &children {
        match &c.typ {
            b"keys" => keys_box = Some(*c),
            b"ilst" => ilst_box = Some(*c),
            _ => {}
        }
    }
    let (Some(keys_box), Some(ilst_box)) = (keys_box, ilst_box) else {
        return Ok(None);
    };
    let keys = read_keys(file, &keys_box)?;
    let Some(pos) = keys
        .iter()
        .position(|k| k == "com.apple.quicktime.content.identifier")
    else {
        return Ok(None);
    };
    let Some(raw) = read_item_value(file, &ilst_box, (pos + 1) as u32)? else {
        return Ok(None);
    };
    let id = raw.trim_matches(['\0', ' ', '\t', '\r', '\n']);
    if !is_canonical_uuid(id) {
        return Err("QuickTime content identifier is not a canonical UUID".into());
    }
    Ok(Some(id.to_string()))
}

fn be32(data: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(data[at..at + 4].try_into().unwrap())
}

fn sample_description_has_still_time(file: &File, b: &Mp4Box) -> Result<bool, String> {
    let payload = read_payload(file, b, 4 << 20)?;
    if payload.len() < 8 {
        return Err("truncated sample description".into());
    }
    let count = be32(&payload, 4) as usize;
    let needle = b"com.apple.quicktime.still-image-time";
    let mut off = 8usize;
    for _ in 0..count {
        if payload.len() - off < 8 {
            return Err("truncated sample description entry".into());
        }
        let entry_size = be32(&payload, off) as usize;
        if entry_size < 8 || entry_size > payload.len() - off {
            return Err("invalid sample description entry size".into());
        }
        if &payload[off + 4..off + 8] == b"mebx"
            && find_subslice(&payload[off + 8..off + entry_size], needle).is_some()
        {
            return Ok(true);
        }
        off += entry_size;
    }
    Ok(false)
}

fn first_sample_size(file: &File, b: &Mp4Box) -> Result<u32, String> {
    let payload = read_payload(file, b, 1 << 20)?;
    if payload.len() < 12 {
        return Err("truncated sample size box".into());
    }
    let fixed = be32(&payload, 4);
    if be32(&payload, 8) == 0 {
        return Err("still-image-time track has no samples".into());
    }
    if fixed != 0 {
        return Ok(fixed);
    }
    if payload.len() < 16 {
        return Err("truncated variable sample size box".into());
    }
    Ok(be32(&payload, 12))
}

fn first_chunk_offset(file: &File, b: &Mp4Box) -> Result<u64, String> {
    let payload = read_payload(file, b, 1 << 20)?;
    if payload.len() < 12 || be32(&payload, 4) == 0 {
        return Err("still-image-time track has no chunks".into());
    }
    if &b.typ == b"co64" {
        if payload.len() < 16 {
            return Err("truncated 64-bit chunk offset box".into());
        }
        Ok(u64::from_be_bytes(payload[8..16].try_into().unwrap()))
    } else {
        Ok(be32(&payload, 8) as u64)
    }
}

fn sample_contains_still_time(sample: &[u8]) -> Result<bool, String> {
    let mut off = 0usize;
    while off < sample.len() {
        if sample.len() - off < 8 {
            return Err("truncated timed metadata value".into());
        }
        let value_size = be32(sample, off) as usize;
        if value_size < 9 || value_size > sample.len() - off {
            return Err("invalid timed metadata value size".into());
        }
        if be32(sample, off + 4) == 1 && sample[off + 8] == 0xff {
            return Ok(true);
        }
        off += value_size;
    }
    Ok(false)
}

fn still_image_time_track(file: &File, stbl: &Mp4Box) -> Result<bool, String> {
    let children = read_direct_boxes(file, stbl.payload_start, stbl.end)?;
    let (mut stsd, mut stsz, mut stco) = (None, None, None);
    for c in &children {
        match &c.typ {
            b"stsd" => stsd = Some(*c),
            b"stsz" => stsz = Some(*c),
            b"stco" | b"co64" => stco = Some(*c),
            _ => {}
        }
    }
    let (Some(stsd), Some(stsz), Some(stco)) = (stsd, stsz, stco) else {
        return Ok(false);
    };
    if !sample_description_has_still_time(file, &stsd)? {
        return Ok(false);
    }
    let sample_size = first_sample_size(file, &stsz)?;
    let sample_offset = first_chunk_offset(file, &stco)?;
    if !(9..=(1 << 20)).contains(&sample_size) {
        return Ok(false);
    }
    let sample = read_range_at(file, sample_offset, sample_size as usize)?;
    sample_contains_still_time(&sample)
}

fn read_range_at(file: &File, offset: u64, len: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; len];
    read_at(file, offset, &mut buf)?;
    Ok(buf)
}

#[derive(Default, Debug)]
pub struct VideoMeta {
    pub identifier: Option<String>,
    pub has_still_time: bool,
}

fn walk_boxes(
    file: &File,
    start: u64,
    end: u64,
    depth: u32,
    out: &mut VideoMeta,
) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(format!("QuickTime box nesting exceeds {MAX_DEPTH} levels"));
    }
    let mut offset = start;
    while offset < end {
        let b = read_box(file, offset, end)?;
        match &b.typ {
            b"meta" => {
                if let Some(id) = read_content_identifier(file, &b)? {
                    out.identifier = Some(id);
                }
            }
            b"stbl" => {
                if still_image_time_track(file, &b)? {
                    out.has_still_time = true;
                }
            }
            _ => {}
        }
        if is_container(&b.typ) {
            let child_start = if &b.typ == b"meta" {
                meta_children_start(file, &b)?
            } else {
                b.payload_start
            };
            if child_start > b.end {
                return Err(format!("invalid {} container", String::from_utf8_lossy(&b.typ)));
            }
            walk_boxes(file, child_start, b.end, depth + 1, out)?;
        }
        offset = b.end;
    }
    Ok(())
}

pub fn read_video_metadata(path: &Path) -> Result<VideoMeta, String> {
    let size = std::fs::metadata(path).map_err(|e| format!("stat video metadata: {e}"))?.len();
    if size < 8 {
        return Err("invalid QuickTime file size".into());
    }
    let file = File::open(path).map_err(|e| format!("open video metadata: {e}"))?;
    let mut out = VideoMeta::default();
    walk_boxes(&file, 0, size, 0, &mut out)?;
    Ok(out)
}

// ---------- classification ----------

#[derive(Debug, Clone)]
pub struct Warning {
    pub code: String,
    pub message: String,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub enum Work {
    Single(PathBuf),
    Pair { photo: PathBuf, video: PathBuf },
}

#[derive(Default)]
pub struct Classified {
    pub work: Vec<Work>,
    pub warnings: Vec<Warning>,
}

fn ext_lower(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn is_photo_candidate(path: &Path) -> bool {
    matches!(ext_lower(path).as_str(), "heic" | "heif" | "jpg" | "jpeg")
}

fn is_video_candidate(path: &Path) -> bool {
    matches!(ext_lower(path).as_str(), "mov" | "mp4")
}

struct Cand {
    idx: usize,
    path: PathBuf,
    is_photo: bool,
}

fn finish(mut items: Vec<(usize, Work)>, warnings: Vec<Warning>) -> Classified {
    items.sort_by_key(|(k, _)| *k);
    Classified {
        work: items.into_iter().map(|(_, w)| w).collect(),
        warnings,
    }
}

pub fn classify(files: &[PathBuf], ignore_metadata: bool, skip_incomplete: bool) -> Classified {
    if ignore_metadata {
        classify_by_filename(files)
    } else {
        classify_by_metadata(files, skip_incomplete)
    }
}

fn classify_by_metadata(files: &[PathBuf], skip_incomplete: bool) -> Classified {
    let mut warnings: Vec<Warning> = Vec::new();
    let mut singles: Vec<(usize, Work)> = Vec::new();
    let mut groups: Vec<(String, Vec<Cand>)> = Vec::new();
    let mut push_group = |id: &str, cand: Cand, groups: &mut Vec<(String, Vec<Cand>)>| {
        if let Some(g) = groups.iter_mut().find(|(k, _)| k == id) {
            g.1.push(cand);
        } else {
            groups.push((id.to_string(), vec![cand]));
        }
    };

    for (idx, f) in files.iter().enumerate() {
        if is_photo_candidate(f) {
            match read_photo_identifier(f) {
                Ok(Some(id)) => push_group(
                    &id.to_lowercase(),
                    Cand { idx, path: f.clone(), is_photo: true },
                    &mut groups,
                ),
                Ok(None) => singles.push((idx, Work::Single(f.clone()))),
                Err(e) => {
                    warnings.push(Warning {
                        code: "metadata-read-failed".into(),
                        message: e,
                        paths: vec![f.clone()],
                    });
                    singles.push((idx, Work::Single(f.clone())));
                }
            }
        } else if is_video_candidate(f) {
            match read_video_metadata(f) {
                Ok(meta) => match meta.identifier {
                    Some(id) if meta.has_still_time => push_group(
                        &id.to_lowercase(),
                        Cand { idx, path: f.clone(), is_photo: false },
                        &mut groups,
                    ),
                    Some(_) => {
                        warnings.push(Warning {
                            code: "missing-still-image-time".into(),
                            message: "video has a Live Photo identifier but no still-image-time marker".into(),
                            paths: vec![f.clone()],
                        });
                        singles.push((idx, Work::Single(f.clone())));
                    }
                    None => singles.push((idx, Work::Single(f.clone()))),
                },
                Err(e) => {
                    warnings.push(Warning {
                        code: "metadata-read-failed".into(),
                        message: e,
                        paths: vec![f.clone()],
                    });
                    singles.push((idx, Work::Single(f.clone())));
                }
            }
        } else {
            singles.push((idx, Work::Single(f.clone())));
        }
    }

    let mut items = singles;
    for (_id, mut group) in groups {
        group.sort_by_key(|c| c.idx);
        let photos: Vec<&Cand> = group.iter().filter(|c| c.is_photo).collect();
        let videos: Vec<&Cand> = group.iter().filter(|c| !c.is_photo).collect();
        if photos.len() == 1 && videos.len() == 1 {
            let sort_key = photos[0].idx.min(videos[0].idx);
            items.push((
                sort_key,
                Work::Pair {
                    photo: photos[0].path.clone(),
                    video: videos[0].path.clone(),
                },
            ));
        } else if photos.is_empty() || videos.is_empty() {
            if skip_incomplete {
                warnings.push(Warning {
                    code: "incomplete-live-photo-skipped".into(),
                    message: "Live Photo half without its pair — skipped".into(),
                    paths: group.iter().map(|c| c.path.clone()).collect(),
                });
            } else {
                for c in group {
                    items.push((c.idx, Work::Single(c.path)));
                }
            }
        } else {
            warnings.push(Warning {
                code: "ambiguous-identifier".into(),
                message: "multiple photos or videos share one Live Photo identifier — uploaded as singles".into(),
                paths: group.iter().map(|c| c.path.clone()).collect(),
            });
            for c in group {
                items.push((c.idx, Work::Single(c.path)));
            }
        }
    }
    finish(items, warnings)
}

fn classify_by_filename(files: &[PathBuf]) -> Classified {
    let mut warnings: Vec<Warning> = Vec::new();
    let mut singles: Vec<(usize, Work)> = Vec::new();
    let mut groups: Vec<(String, Vec<Cand>)> = Vec::new();
    for (idx, f) in files.iter().enumerate() {
        let (is_photo, is_video) = (is_photo_candidate(f), is_video_candidate(f));
        if !is_photo && !is_video {
            singles.push((idx, Work::Single(f.clone())));
            continue;
        }
        let stem = f
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let dir = f.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let key = format!("{dir}\u{1}{stem}");
        let cand = Cand { idx, path: f.clone(), is_photo };
        if let Some(g) = groups.iter_mut().find(|(k, _)| *k == key) {
            g.1.push(cand);
        } else {
            groups.push((key, vec![cand]));
        }
    }

    let mut items = singles;
    for (_key, mut group) in groups {
        group.sort_by_key(|c| c.idx);
        let photos: Vec<&Cand> = group.iter().filter(|c| c.is_photo).collect();
        let videos: Vec<&Cand> = group.iter().filter(|c| !c.is_photo).collect();
        if photos.len() > 1 || videos.len() > 1 {
            warnings.push(Warning {
                code: "ambiguous-filename-stem".into(),
                message: "multiple files share one Live Photo filename stem — skipped".into(),
                paths: group.iter().map(|c| c.path.clone()).collect(),
            });
            continue;
        }
        if photos.len() == 1 && videos.len() == 1 {
            let video = videos[0].path.clone();
            let still = read_video_metadata(&video).map(|m| m.has_still_time).unwrap_or(false);
            if still {
                let sort_key = photos[0].idx.min(videos[0].idx);
                items.push((
                    sort_key,
                    Work::Pair { photo: photos[0].path.clone(), video },
                ));
            } else {
                warnings.push(Warning {
                    code: "missing-still-image-time".into(),
                    message: "video matches a photo by filename but has no Live Photo still-image-time marker".into(),
                    paths: vec![video.clone()],
                });
                items.push((photos[0].idx, Work::Single(photos[0].path.clone())));
                items.push((videos[0].idx, Work::Single(video)));
            }
        } else {
            for c in group {
                items.push((c.idx, Work::Single(c.path)));
            }
        }
    }
    finish(items, warnings)
}

// ---------- pair upload orchestration ----------

pub struct PairOpts {
    pub update_existing: bool,
    pub delete: bool,
    pub saver: bool,
    pub quota: bool,
    pub timestamp_override: Option<i64>,
}

pub enum PairOutcome {
    Created(String),
    SkippedExisting(String),
}

fn photo_timestamp(path: &Path, opts: &PairOpts) -> (i64, u32) {
    if let Some(v) = opts.timestamp_override {
        return (v, 0);
    }
    if let Ok(m) = std::fs::metadata(path) {
        if let Ok(t) = m.modified() {
            if let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) {
                return (d.as_secs() as i64, d.subsec_nanos());
            }
        }
    }
    (0, 0)
}

pub fn upload_pair(
    cred: &Credential,
    cache: &mut Option<(String, i64)>,
    photo: &Path,
    video: &Path,
    opts: &PairOpts,
) -> Result<PairOutcome, String> {
    let (storage_policy, model) = if opts.quota {
        (3i64, "Pixel 8")
    } else if opts.saver {
        (1i64, "Pixel 2")
    } else {
        (3i64, "Pixel XL")
    };
    let photo_sha = crate::uploader::sha1_file(photo).map_err(|e| format!("cannot hash photo: {e}"))?;
    let video_sha = crate::uploader::sha1_file(video).map_err(|e| format!("cannot hash video: {e}"))?;
    let photo_existing = hash_check_key(cred, cache, &photo_sha).unwrap_or_default();
    let video_existing = hash_check_key(cred, cache, &video_sha).unwrap_or_default();
    let (secs, nanos) = photo_timestamp(photo, opts);

    let delete_both = |opts: &PairOpts| {
        if opts.delete {
            let _ = std::fs::remove_file(video);
            let _ = std::fs::remove_file(photo);
        }
    };

    if !photo_existing.is_empty() {
        if opts.update_existing {
            let (vraw, vsha) = upload_component_raw(cred, cache, video)?;
            let vname = video
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "video".into());
            let body = crate::uploader::build_live_photo_reconcile(
                &vraw, &vsha, &vname, &photo_sha, secs, nanos, storage_policy, model,
            );
            let key = crate::uploader::commit_blueprint(cred, cache, &body)?;
            delete_both(opts);
            return Ok(PairOutcome::Created(key));
        }
        return Ok(PairOutcome::SkippedExisting(photo_existing));
    }
    if !video_existing.is_empty() {
        // VIDEO_ORIGINAL direction was never recovered upstream; skip pair.
        return Ok(PairOutcome::SkippedExisting(video_existing));
    }

    let (praw, psha) = upload_component_raw(cred, cache, photo)?;
    let (vraw, vsha) = upload_component_raw(cred, cache, video)?;
    let pname = photo
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "photo".into());
    let body = crate::uploader::build_live_photo_create(
        &praw, &psha, &pname, secs, nanos, storage_policy, &vraw, &vsha, model,
    );
    let key = crate::uploader::commit_blueprint(cred, cache, &body)?;
    delete_both(opts);
    Ok(PairOutcome::Created(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gphotos-livephoto-{tag}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn maker_note_file(dir: &Path) -> PathBuf {
        let uuid = b"12345678-1234-1234-1234-1234567890ab";
        let mut data = Vec::new();
        data.extend_from_slice(b"Apple iOS\x00\x00\x00");
        data.extend_from_slice(b"II");
        data.extend_from_slice(&1u16.to_le_bytes());
        // entry: tag 17, type 2, count 36, value offset 28
        data.extend_from_slice(&17u16.to_le_bytes());
        data.extend_from_slice(&2u16.to_le_bytes());
        data.extend_from_slice(&36u32.to_le_bytes());
        data.extend_from_slice(&28u32.to_le_bytes());
        assert_eq!(data.len(), 28);
        data.extend_from_slice(uuid);
        data.push(0);
        let path = dir.join("IMG_0001.heic");
        std::fs::write(&path, &data).unwrap();
        path
    }

    fn mp4_box(typ: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
        out.extend_from_slice(typ);
        out.extend_from_slice(payload);
        out
    }

    fn sample_mp4() -> (Vec<u8>, String) {
        let uuid = "12345678-1234-1234-1234-1234567890ab";
        // keys box: ver/flags + count + one mdta entry
        let key_str = b"com.apple.quicktime.content.identifier";
        let mut key_entry = Vec::new();
        key_entry.extend_from_slice(&((8 + key_str.len()) as u32).to_be_bytes());
        key_entry.extend_from_slice(b"mdta");
        key_entry.extend_from_slice(key_str);
        let mut keys_payload = vec![0u8; 4];
        keys_payload.extend_from_slice(&1u32.to_be_bytes());
        keys_payload.extend_from_slice(&key_entry);
        let keys_box = mp4_box(b"keys", &keys_payload);
        // ilst: item box type = index 1 containing a data box
        let mut data_payload = vec![0u8; 8];
        data_payload.extend_from_slice(uuid.as_bytes());
        let data_box = mp4_box(b"data", &data_payload);
        let item_box = mp4_box(&[0, 0, 0, 1], &data_box);
        let ilst_box = mp4_box(b"ilst", &item_box);
        let mut meta_payload = keys_box;
        meta_payload.extend_from_slice(&ilst_box);
        let meta_box = mp4_box(b"meta", &meta_payload);
        // stbl under moov>trak>mdia>minf; sample appended after moov
        let sample: Vec<u8> = {
            let mut s = Vec::new();
            s.extend_from_slice(&9u32.to_be_bytes());
            s.extend_from_slice(&1u32.to_be_bytes());
            s.push(0xff);
            s
        };
        // stsd with one mebx entry containing the still-image-time needle
        let needle = b"com.apple.quicktime.still-image-time";
        let mut entry = Vec::new();
        entry.extend_from_slice(&((8 + needle.len()) as u32).to_be_bytes());
        entry.extend_from_slice(b"mebx");
        entry.extend_from_slice(needle);
        let mut stsd_payload = vec![0u8; 4];
        stsd_payload.extend_from_slice(&1u32.to_be_bytes());
        stsd_payload.extend_from_slice(&entry);
        let stsd_box = mp4_box(b"stsd", &stsd_payload);
        // stsz: ver + fixed size + count
        let mut stsz_payload = vec![0u8; 4];
        stsz_payload.extend_from_slice(&(sample.len() as u32).to_be_bytes());
        stsz_payload.extend_from_slice(&1u32.to_be_bytes());
        let stsz_box = mp4_box(b"stsz", &stsz_payload);
        // stco filled later once moov length is known: build placeholder then patch
        let mut stco_payload = vec![0u8; 4];
        stco_payload.extend_from_slice(&1u32.to_be_bytes());
        stco_payload.extend_from_slice(&0u32.to_be_bytes());
        let stco_placeholder = mp4_box(b"stco", &stco_payload);
        let stbl = mp4_box(
            b"stbl",
            &[stsd_box, stsz_box, stco_placeholder].concat(),
        );
        let minf = mp4_box(b"minf", &stbl);
        let mdia = mp4_box(b"mdia", &minf);
        let trak = mp4_box(b"trak", &mdia);
        let mut moov_payload = meta_box;
        moov_payload.extend_from_slice(&trak);
        let mut moov = mp4_box(b"moov", &moov_payload);
        // sample offset = moov total length
        let sample_offset = moov.len() as u32;
        // find stco payload count+offset: locate b"stco" then patch ver(4)+count(4) already zero; offset at +8 from payload start (header 8 + ver4 + count4)
        let pos = moov.windows(4).position(|w| w == b"stco").unwrap();
        moov[pos + 4 + 8..pos + 4 + 12].copy_from_slice(&sample_offset.to_be_bytes());
        let mut file = moov;
        file.extend_from_slice(&sample);
        (file, uuid.to_string())
    }

    #[test]
    fn photo_maker_note_identifier() {
        let dir = temp_dir("maker");
        let f = maker_note_file(&dir);
        assert_eq!(
            read_photo_identifier(&f).unwrap().as_deref(),
            Some("12345678-1234-1234-1234-1234567890ab")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn video_metadata_identifier_and_still_time() {
        let dir = temp_dir("video");
        let (bytes, uuid) = sample_mp4();
        let f = dir.join("IMG_0001.mov");
        std::fs::write(&f, &bytes).unwrap();
        let meta = read_video_metadata(&f).unwrap();
        assert_eq!(meta.identifier.as_deref(), Some(uuid.as_str()));
        assert!(meta.has_still_time);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn classify_filename_mode_pairs_same_stem() {
        let dir = temp_dir("classify");
        let (bytes, _uuid) = sample_mp4();
        let photo = dir.join("IMG_0002.jpg");
        let video = dir.join("IMG_0002.mov");
        std::fs::write(&photo, b"x").unwrap();
        std::fs::write(&video, &bytes).unwrap();
        let c = classify(&[photo.clone(), video.clone()], true, true);
        assert_eq!(c.work.len(), 1);
        assert!(matches!(c.work[0], Work::Pair { .. }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn classify_metadata_orphan_skipped_when_requested() {
        let dir = temp_dir("orphan");
        let photo = maker_note_file(&dir);
        let c = classify(&[photo], false, true);
        assert!(c.work.is_empty());
        assert!(c.warnings.iter().any(|w| w.code == "incomplete-live-photo-skipped"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
