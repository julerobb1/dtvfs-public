use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::device::looks_like_block_device;
use crate::disk::ReadOnlyDisk;
use crate::error::{Error, Result};
use crate::progress::StderrProgress;
use crate::scan::{ScanHit, ScanOptions};

const COPY_CHUNK: usize = 8 * 1024 * 1024;

/// Copy `[offset, offset+length)` from a read-only source into a new file.
///
/// Never writes to the source image or to a path that looks like a block device.
pub fn extract_range(
    disk: &mut ReadOnlyDisk,
    offset: u64,
    length: u64,
    dest: &Path,
    force: bool,
    progress: bool,
) -> Result<u64> {
    refuse_device_output(dest)?;
    if same_path(disk.path(), dest) {
        return Err(Error::SameSourceAndDest);
    }
    open_output(dest, force)?;

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(dest)
        .map_err(|e| Error::io(dest, e))?;

    let mut buf = vec![0u8; COPY_CHUNK];
    let mut copied = 0u64;
    let mut bar = if progress {
        Some(StderrProgress::new("extract"))
    } else {
        None
    };

    while copied < length {
        if let Some(p) = bar.as_mut() {
            p.report(copied, length);
        }
        let want = ((length - copied) as usize).min(buf.len());
        let n = disk.read_at(offset + copied, &mut buf[..want])?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| Error::io(dest, e))?;
        copied += n as u64;
    }
    file.flush().map_err(|e| Error::io(dest, e))?;
    if let Some(p) = bar.as_mut() {
        p.report(length, length);
    }
    Ok(copied)
}

pub fn refuse_device_output(path: &Path) -> Result<()> {
    if looks_like_block_device(path) {
        Err(Error::OutputIsDevice(path.to_path_buf()))
    } else {
        Ok(())
    }
}

fn open_output(dest: &Path, force: bool) -> Result<()> {
    if dest.exists() && !force {
        return Err(Error::OutputExists(dest.to_path_buf()));
    }
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
    }
    Ok(())
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

pub struct CarveResult {
    pub hits: Vec<ScanHit>,
    pub written: Vec<PathBuf>,
    pub skipped: usize,
}

/// Write scan hits that look like real media into `out_dir`.
pub fn carve_hits(
    disk: &mut ReadOnlyDisk,
    hits: &[ScanHit],
    out_dir: &Path,
    include_high_entropy: bool,
    force: bool,
    progress: bool,
) -> Result<CarveResult> {
    refuse_device_output(out_dir)?;
    fs::create_dir_all(out_dir).map_err(|e| Error::io(out_dir, e))?;

    let mut written = Vec::new();
    let mut skipped = 0usize;
    let keep: Vec<&ScanHit> = hits
        .iter()
        .filter(|h| {
            if h.likely_false_positive() {
                skipped += 1;
                return false;
            }
            if h.high_entropy() && !include_high_entropy && !matches!(h.kind, crate::scan::HitKind::MpegTs) {
                skipped += 1;
                return false;
            }
            true
        })
        .collect();

    for (i, hit) in keep.iter().enumerate() {
        let name = format!(
            "{:03}_{}_{:#x}_{}.{}",
            i + 1,
            hit.kind.as_str(),
            hit.offset,
            hit.length,
            hit.kind.extension()
        );
        let dest = out_dir.join(name);
        extract_range(disk, hit.offset, hit.length, &dest, force, progress)?;
        written.push(dest);
    }

    Ok(CarveResult {
        hits: hits.to_vec(),
        written,
        skipped,
    })
}

pub fn default_scan_options(start: u64, length: u64, progress: bool) -> ScanOptions {
    ScanOptions {
        start,
        length,
        progress,
        ..ScanOptions::default()
    }
}
