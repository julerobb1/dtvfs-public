use crate::disk::ReadOnlyDisk;
use crate::error::Result;
use crate::progress::StderrProgress;

/// MPEG-TS packet size.
pub const TS_PACKET: u64 = 188;
/// Default minimum consecutive TS packets before a hit is reported.
pub const MIN_TS_PACKETS: u64 = 8;
/// Cap a single carved hit so one long run cannot fill the disk.
pub const DEFAULT_MAX_HIT_BYTES: u64 = 64 * 1024 * 1024;
const CHUNK: u64 = 1024 * 1024;
const SAMPLE_WINDOW: usize = 64 * 1024;
const OVERLAP: u64 = 4096;

/// Kind of media / container signature found on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    MpegTs,
    MpegPs,
    Jpeg,
    Png,
    Riff,
}

impl HitKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MpegTs => "mpeg-ts",
            Self::MpegPs => "mpeg-ps",
            Self::Jpeg => "jpeg",
            Self::Png => "png",
            Self::Riff => "riff",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::MpegTs => "ts",
            Self::MpegPs => "mpg",
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Riff => "bin",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScanHit {
    pub offset: u64,
    pub length: u64,
    pub kind: HitKind,
    /// Shannon entropy of the first sample of the hit (0..=8).
    pub entropy: f64,
    pub note: &'static str,
}

impl ScanHit {
    /// High-entropy JPEG/PNG/RIFF hits in random/encrypted data are almost always noise.
    /// Structured MPEG-TS runs are kept even when the payload is scrambled.
    pub fn likely_false_positive(&self) -> bool {
        match self.kind {
            HitKind::MpegTs | HitKind::MpegPs => self.length < TS_PACKET * MIN_TS_PACKETS,
            HitKind::Jpeg | HitKind::Png | HitKind::Riff => {
                self.entropy >= 7.5 || self.length < 4096
            }
        }
    }

    pub fn high_entropy(&self) -> bool {
        self.entropy >= 7.5
    }
}

#[derive(Debug, Clone)]
pub struct EntropySample {
    pub offset: u64,
    pub entropy: f64,
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub start: u64,
    pub length: u64,
    pub min_ts_packets: u64,
    pub max_hit_bytes: u64,
    pub max_hits: usize,
    pub progress: bool,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            start: 0,
            length: 0,
            min_ts_packets: MIN_TS_PACKETS,
            max_hit_bytes: DEFAULT_MAX_HIT_BYTES,
            max_hits: 500,
            progress: true,
        }
    }
}

/// Shannon entropy in bits/byte (0 for constant data, ~8 for random).
pub fn shannon_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut counts = [0u32; 256];
    for &b in data {
        counts[b as usize] += 1;
    }
    let n = data.len() as f64;
    let mut h = 0.0;
    for c in counts {
        if c > 0 {
            let p = c as f64 / n;
            h -= p * p.log2();
        }
    }
    h
}

pub fn entropy_verdict(median: f64) -> &'static str {
    if median >= 7.5 {
        "payload looks encrypted or random — playable media is unlikely without DRM unwrap \
(this toolkit will not decrypt)"
    } else if median >= 6.0 {
        "payload is mixed; some regions may be compressed or scrambled"
    } else {
        "payload has structure; signature carving may recover files"
    }
}

/// Sample evenly spaced windows so a friend sees "encrypted vs structured" before a long scan.
pub fn sample_entropy(
    disk: &mut ReadOnlyDisk,
    start: u64,
    length: u64,
    windows: usize,
) -> Result<Vec<EntropySample>> {
    if length == 0 || windows == 0 {
        return Ok(Vec::new());
    }
    let win = SAMPLE_WINDOW.min(length as usize);
    let mut out = Vec::new();
    let mut buf = vec![0u8; win];
    for i in 0..windows {
        let offset = if windows == 1 || length <= win as u64 {
            start
        } else {
            start + (length - win as u64) * i as u64 / (windows as u64 - 1)
        };
        let n = disk.read_at(offset, &mut buf)?;
        if n == 0 {
            break;
        }
        out.push(EntropySample {
            offset,
            entropy: shannon_entropy(&buf[..n]),
        });
    }
    Ok(out)
}

pub fn median_entropy(samples: &[EntropySample]) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    let mut v: Vec<f64> = samples.iter().map(|s| s.entropy).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(v[v.len() / 2])
}

/// Scan `[start, start+length)` for media signatures. Read-only.
pub fn scan_range(disk: &mut ReadOnlyDisk, opts: &ScanOptions) -> Result<Vec<ScanHit>> {
    let start = opts.start;
    let end = start.saturating_add(opts.length);
    let mut hits = Vec::new();
    let mut pos = start;
    let mut buf = vec![0u8; CHUNK as usize];
    let mut progress = if opts.progress {
        Some(StderrProgress::new("scan"))
    } else {
        None
    };

    while pos < end && hits.len() < opts.max_hits {
        if let Some(p) = progress.as_mut() {
            p.report(pos.saturating_sub(start), opts.length);
        }
        let want = ((end - pos) as usize).min(buf.len());
        let n = disk.read_at(pos, &mut buf[..want])?;
        if n == 0 {
            break;
        }

        let mut skip_until = pos;
        let mut i = 0usize;
        while i + 3 < n && hits.len() < opts.max_hits {
            let abs = pos + i as u64;
            if abs < skip_until {
                i += 1;
                continue;
            }
            if let Some(hit) = classify_at(disk, abs, &buf[..n], i, end, opts)? {
                skip_until = hit.offset.saturating_add(hit.length);
                hits.push(hit);
                if skip_until >= pos + n as u64 {
                    break;
                }
                i = (skip_until - pos) as usize;
                continue;
            }
            i += 1;
        }

        if skip_until > pos + n as u64 {
            pos = skip_until;
            continue;
        }

        let next = (pos + n as u64).saturating_sub(OVERLAP.min(n as u64 / 2).max(TS_PACKET));
        pos = if next <= pos { pos + n as u64 } else { next };
    }

    if let Some(p) = progress.as_mut() {
        p.report(opts.length, opts.length);
    }
    Ok(hits)
}

fn classify_at(
    disk: &mut ReadOnlyDisk,
    abs: u64,
    slice: &[u8],
    i: usize,
    range_end: u64,
    opts: &ScanOptions,
) -> Result<Option<ScanHit>> {
    let remain = &slice[i..];
    if remain.len() < 4 {
        return Ok(None);
    }

    if remain[0] == 0x47 {
        let min_bytes = TS_PACKET * opts.min_ts_packets;
        if look_ahead_ts(remain, opts.min_ts_packets as usize) {
            let cap = opts.max_hit_bytes.min(range_end.saturating_sub(abs));
            let length = measure_ts_run(disk, abs, cap)?;
            if length >= min_bytes {
                let entropy = sample_hit_entropy(disk, abs, length)?;
                return Ok(Some(ScanHit {
                    offset: abs,
                    length,
                    kind: HitKind::MpegTs,
                    entropy,
                    note: if entropy >= 7.5 {
                        "MPEG-TS structure with high-entropy payload (likely scrambled)"
                    } else {
                        "MPEG-TS packet run"
                    },
                }));
            }
        }
    }

    if remain.starts_with(&[0x00, 0x00, 0x01, 0xBA]) {
        let cap = opts
            .max_hit_bytes
            .min(range_end.saturating_sub(abs))
            .max(1);
        let length = cap.min(1024 * 1024);
        let entropy = sample_hit_entropy(disk, abs, length)?;
        return Ok(Some(ScanHit {
            offset: abs,
            length,
            kind: HitKind::MpegPs,
            entropy,
            note: "MPEG program stream (00 00 01 BA)",
        }));
    }

    if remain.len() >= 3 && remain[0] == 0xFF && remain[1] == 0xD8 && remain[2] == 0xFF {
        let cap = opts
            .max_hit_bytes
            .min(range_end.saturating_sub(abs))
            .min(16 * 1024 * 1024);
        let length = measure_marker_end(disk, abs, cap, &[0xFF, 0xD9])?;
        let entropy = sample_hit_entropy(disk, abs, length)?;
        return Ok(Some(ScanHit {
            offset: abs,
            length,
            kind: HitKind::Jpeg,
            entropy,
            note: "JPEG SOI (FF D8 FF)",
        }));
    }

    if remain.starts_with(&[0x89, b'P', b'N', b'G']) {
        let cap = opts
            .max_hit_bytes
            .min(range_end.saturating_sub(abs))
            .min(16 * 1024 * 1024);
        let length = measure_marker_end(disk, abs, cap, b"IEND")?
            .saturating_add(8)
            .min(cap)
            .max(16);
        let entropy = sample_hit_entropy(disk, abs, length)?;
        return Ok(Some(ScanHit {
            offset: abs,
            length,
            kind: HitKind::Png,
            entropy,
            note: "PNG signature",
        }));
    }

    if remain.starts_with(b"RIFF") && remain.len() >= 8 {
        let declared = u32::from_le_bytes(remain[4..8].try_into().unwrap()) as u64 + 8;
        let cap = opts.max_hit_bytes.min(range_end.saturating_sub(abs));
        let length = declared.min(cap).max(12);
        let entropy = sample_hit_entropy(disk, abs, length.min(SAMPLE_WINDOW as u64))?;
        return Ok(Some(ScanHit {
            offset: abs,
            length,
            kind: HitKind::Riff,
            entropy,
            note: "RIFF container (AVI/WAV/…)",
        }));
    }

    Ok(None)
}

fn look_ahead_ts(buf: &[u8], min_packets: usize) -> bool {
    let need = TS_PACKET as usize * min_packets;
    if buf.len() < need {
        return false;
    }
    (0..min_packets).all(|p| {
        let off = p * TS_PACKET as usize;
        plausible_ts(&buf[off..off + TS_PACKET as usize])
    })
}

pub fn plausible_ts(pkt: &[u8]) -> bool {
    if pkt.len() < 4 || pkt[0] != 0x47 {
        return false;
    }
    let adaptation = (pkt[3] >> 4) & 0x3;
    adaptation != 0
}

fn measure_ts_run(disk: &mut ReadOnlyDisk, offset: u64, cap: u64) -> Result<u64> {
    let mut pos = offset;
    let mut remaining = cap;
    let mut total = 0u64;
    let mut buf = vec![0u8; CHUNK as usize];
    while remaining >= TS_PACKET {
        let want = remaining.min(buf.len() as u64) as usize;
        let n = disk.read_at(pos, &mut buf[..want])?;
        if n < TS_PACKET as usize {
            break;
        }
        let mut good = 0u64;
        let mut off = 0usize;
        while off + TS_PACKET as usize <= n {
            if !plausible_ts(&buf[off..off + TS_PACKET as usize]) {
                break;
            }
            good += TS_PACKET;
            off += TS_PACKET as usize;
        }
        total += good;
        if good == 0 || good < (n as u64 / TS_PACKET) * TS_PACKET && good < n as u64 {
            break;
        }
        if good < n as u64 {
            break;
        }
        pos += good;
        remaining -= good;
    }
    Ok(total)
}

fn measure_marker_end(
    disk: &mut ReadOnlyDisk,
    offset: u64,
    cap: u64,
    marker: &[u8],
) -> Result<u64> {
    let mut pos = offset;
    let mut buf = vec![0u8; 64 * 1024];
    let mut seen = 0u64;
    let mut tail: Vec<u8> = Vec::new();
    while seen < cap {
        let want = ((cap - seen) as usize).min(buf.len());
        let n = disk.read_at(pos, &mut buf[..want])?;
        if n == 0 {
            break;
        }
        let mut hay = tail.clone();
        hay.extend_from_slice(&buf[..n]);
        if let Some(idx) = hay.windows(marker.len()).position(|w| w == marker) {
            let abs_idx = seen.saturating_sub(tail.len() as u64) + idx as u64;
            return Ok((abs_idx + marker.len() as u64).min(cap).max(3));
        }
        let keep = marker.len().saturating_sub(1);
        tail = hay[hay.len().saturating_sub(keep)..].to_vec();
        seen += n as u64;
        pos += n as u64;
    }
    Ok(seen.min(cap).max(3))
}

fn sample_hit_entropy(disk: &mut ReadOnlyDisk, offset: u64, length: u64) -> Result<f64> {
    let want = SAMPLE_WINDOW.min(length as usize).max(1);
    let mut buf = vec![0u8; want];
    let n = disk.read_at(offset, &mut buf)?;
    Ok(shannon_entropy(&buf[..n]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_of_zeros_is_zero() {
        assert_eq!(shannon_entropy(&[0u8; 64]), 0.0);
        let mixed = (0u8..=255).collect::<Vec<_>>();
        assert!(shannon_entropy(&mixed) > 7.9);
    }

    #[test]
    fn ts_header_rejects_reserved_adaptation() {
        let mut pkt = [0u8; 188];
        pkt[0] = 0x47;
        pkt[3] = 0x00;
        assert!(!plausible_ts(&pkt));
        pkt[3] = 0x10;
        assert!(plausible_ts(&pkt));
    }

    #[test]
    fn high_entropy_jpeg_is_false_positive() {
        let hit = ScanHit {
            offset: 0,
            length: 100,
            kind: HitKind::Jpeg,
            entropy: 7.9,
            note: "",
        };
        assert!(hit.likely_false_positive());
        let ts = ScanHit {
            offset: 0,
            length: 188 * 16,
            kind: HitKind::MpegTs,
            entropy: 7.9,
            note: "",
        };
        assert!(!ts.likely_false_positive());
    }
}
