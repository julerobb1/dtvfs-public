use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::device::{effective_len, looks_like_block_device};
use crate::error::{Error, Result};
use crate::mbr::{MasterBootRecord, Partition, SECTOR_SIZE};

/// Maximum hexdump request. Use `dtv extract` for larger windows.
pub const MAX_HEXDUMP_BYTES: usize = 16 * 1024 * 1024;

/// Read-only handle to a disk image or block device.
///
/// The file is opened without write access. This type never writes.
#[derive(Debug)]
pub struct ReadOnlyDisk {
    path: PathBuf,
    file: File,
    /// `None` when the OS does not report a size (some raw devices).
    len: Option<u64>,
}

impl ReadOnlyDisk {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let mut file = open_read_only(&path).map_err(|e| Error::io(&path, e))?;
        let meta_len = file.metadata().map(|m| m.len()).unwrap_or(0);
        let seek_end = file.seek(SeekFrom::End(0));
        let len = effective_len(meta_len, seek_end);
        let _ = file.seek(SeekFrom::Start(0));

        if len.is_none() && !looks_like_block_device(&path) && meta_len == 0 {
            return Err(Error::EmptyImage(path));
        }

        Ok(Self { path, file, len })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn len(&self) -> Option<u64> {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == Some(0)
    }

    pub fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if let Some(len) = self.len {
            if offset > len {
                return Err(Error::OutOfRange {
                    offset,
                    len: buf.len(),
                    image_len: Some(len),
                });
            }
            if offset == len {
                return Ok(0);
            }
            let available = (len - offset) as usize;
            let want = buf.len().min(available);
            self.file
                .seek(SeekFrom::Start(offset))
                .map_err(|e| Error::io(&self.path, e))?;
            self.file
                .read_exact(&mut buf[..want])
                .map_err(|e| Error::io(&self.path, e))?;
            Ok(want)
        } else {
            self.file
                .seek(SeekFrom::Start(offset))
                .map_err(|e| Error::io(&self.path, e))?;
            let n = self
                .file
                .read(buf)
                .map_err(|e| Error::io(&self.path, e))?;
            Ok(n)
        }
    }

    pub fn read_exact_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        let n = self.read_at(offset, buf)?;
        if n != buf.len() {
            return Err(Error::OutOfRange {
                offset,
                len: buf.len(),
                image_len: self.len,
            });
        }
        Ok(())
    }

    pub fn read_mbr(&mut self) -> Result<MasterBootRecord> {
        let mut sector = [0u8; SECTOR_SIZE as usize];
        self.read_exact_at(0, &mut sector)?;
        MasterBootRecord::parse(&sector)
    }

    pub fn read_partition_prefix(&mut self, part: &Partition, len: usize) -> Result<Vec<u8>> {
        if part.is_empty() {
            return Err(Error::MissingPartition(0));
        }
        let mut buf = vec![0u8; len];
        let n = self.read_at(part.start_offset(), &mut buf)?;
        buf.truncate(n);
        Ok(buf)
    }
}

fn open_read_only(path: &Path) -> std::io::Result<File> {
    let mut opts = File::options();
    opts.read(true).write(false).create(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 0x1;
        const FILE_SHARE_WRITE: u32 = 0x2;
        // Other processes (Explorer, Disk Management) often hold a write share.
        opts.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
    }
    opts.open(path)
}

/// Format a byte count as a short human string (binary units).
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const TIB: f64 = 1024.0 * 1024.0 * 1024.0 * 1024.0;
    let n = bytes as f64;
    if n >= TIB {
        format!("{:.1} TiB", n / TIB)
    } else if n >= GIB {
        format!("{:.1} GiB", n / GIB)
    } else if n >= MIB {
        format!("{:.1} MiB", n / MIB)
    } else if n >= KIB {
        format!("{:.1} KiB", n / KIB)
    } else {
        format!("{bytes} B")
    }
}
