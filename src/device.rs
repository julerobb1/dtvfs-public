use std::io;
use std::path::Path;

/// True when `path` looks like a raw disk / block device rather than a file image.
///
/// Used for warnings and for size discovery (`metadata().len()` is often 0 on
/// `/dev/sdX` and `\\.\PhysicalDriveN`).
pub fn looks_like_block_device(path: &Path) -> bool {
    let s = path.to_string_lossy();
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("/dev/") {
        return true;
    }
    // Windows raw volumes: \\.\PhysicalDriveN, \\.\C:, \\?\PhysicalDriveN
    if lower.starts_with(r"\\.\") || lower.starts_with(r"\\?\") {
        return true;
    }
    lower.contains("physicaldrive")
}

/// Read-only warning printed when a CLI/UI path is a live disk.
pub fn device_warning(path: &Path) -> Option<String> {
    if !looks_like_block_device(path) {
        return None;
    }
    Some(format!(
        "Warning: {} looks like a live block device. dtvfs opens it read-only, but \
Windows Disk Management can still initialize an unrecognized disk and destroy the \
DVR layout. Prefer a raw image (ddrescue / .img / .dd) and never click Initialize.",
        path.display()
    ))
}

pub fn io_hint(path: &Path, err: &io::Error) -> Option<String> {
    let device = looks_like_block_device(path);
    match err.kind() {
        io::ErrorKind::PermissionDenied => Some(if device {
            "Opening a physical disk needs elevated rights (Administrator on Windows; \
root or membership in the `disk` group on Linux). Prefer a read-only raw image \
created with ddrescue. If Windows Disk Management asks to initialize the disk, \
click Cancel — initializing wipes the DVR partition table."
                .into()
        } else {
            "Permission denied. Check that the image is readable, or run from an \
account that can read the file."
                .into()
        }),
        io::ErrorKind::NotFound => Some(
            "Path not found. On Windows physical disks use \\\\.\\PhysicalDriveN \
(Administrator). On Linux use /dev/sdX or /dev/nvmeXnY. Images are ordinary files \
(.img / .dd / .raw)."
                .into(),
        ),
        _ => {
            if device {
                Some(
                    "If this is a Windows physical drive, run an elevated prompt and use \
\\\\.\\PhysicalDriveN. Prefer imaging with ddrescue instead of scanning the live disk."
                        .into(),
                )
            } else {
                None
            }
        }
    }
}

/// Combine `metadata().len()` with `seek(End)` — block devices often report 0 from metadata.
pub fn effective_len(meta_len: u64, seek_end: io::Result<u64>) -> Option<u64> {
    if meta_len > 0 {
        Some(meta_len)
    } else {
        seek_end.ok().filter(|&n| n > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn detects_linux_and_windows_devices() {
        assert!(looks_like_block_device(Path::new("/dev/sdb")));
        assert!(looks_like_block_device(Path::new("/dev/nvme0n1")));
        assert!(looks_like_block_device(Path::new(r"\\.\PhysicalDrive2")));
        assert!(looks_like_block_device(Path::new(r"\\?\PhysicalDrive0")));
        assert!(!looks_like_block_device(Path::new("/tmp/dvr.img")));
        assert!(!looks_like_block_device(Path::new(r"C:\images\dvr.dd")));
        assert!(device_warning(&PathBuf::from("/dev/sdb")).is_some());
        assert!(device_warning(&PathBuf::from("dvr.img")).is_none());
    }

    #[test]
    fn prefers_metadata_len_then_seek() {
        assert_eq!(effective_len(100, Ok(0)), Some(100));
        assert_eq!(effective_len(0, Ok(4096)), Some(4096));
        assert_eq!(effective_len(0, Ok(0)), None);
        assert_eq!(
            effective_len(0, Err(io::Error::other("no seek"))),
            None
        );
    }
}
