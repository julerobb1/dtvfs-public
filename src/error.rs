use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::device::io_hint;

/// Errors from read-only disk inspection and carving.
#[derive(Debug)]
pub enum Error {
    Io {
        path: Option<PathBuf>,
        source: io::Error,
    },
    InvalidMbr(&'static str),
    InvalidXfs(&'static str),
    OutOfRange {
        offset: u64,
        len: usize,
        image_len: Option<u64>,
    },
    MissingPartition(usize),
    EmptyImage(PathBuf),
    RequestTooLarge {
        requested: u64,
        max: u64,
        what: &'static str,
    },
    OutputIsDevice(PathBuf),
    OutputExists(PathBuf),
    InvalidSize(String),
    SameSourceAndDest,
}

impl Error {
    pub fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io {
            path: Some(path.into()),
            source,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                if let Some(p) = path {
                    write!(f, "I/O error on {}: {source}", p.display())?;
                    if let Some(hint) = io_hint(p, source) {
                        write!(f, "\n{hint}")?;
                    }
                    Ok(())
                } else {
                    write!(f, "I/O error: {source}")
                }
            }
            Self::InvalidMbr(msg) => write!(
                f,
                "invalid MBR: {msg}. This does not look like a whole-disk DirecTV image \
(need a 512-byte sector with 0x55AA at offset 510). If you passed a partition dump, \
try the parent whole-disk .img instead."
            ),
            Self::InvalidXfs(msg) => write!(f, "invalid XFS superblock: {msg}"),
            Self::OutOfRange {
                offset,
                len,
                image_len,
            } => match image_len {
                Some(image_len) => write!(
                    f,
                    "read out of range: offset {offset} length {len} (image is {image_len} bytes). \
Offsets this large usually mean the wrong partition or a decimal/hex mix-up — try `dtv info`."
                ),
                None => write!(
                    f,
                    "read out of range: offset {offset} length {len} (device size unknown)"
                ),
            },
            Self::MissingPartition(idx) => write!(
                f,
                "partition p{idx} is empty or missing. Use `dtv info` / `dtv partitions` to list slots."
            ),
            Self::EmptyImage(path) => write!(
                f,
                "{} is empty (0 bytes). Point dtv at a raw whole-disk image or a block device, \
not an empty file.",
                path.display()
            ),
            Self::RequestTooLarge {
                requested,
                max,
                what,
            } => write!(
                f,
                "{what} requests {requested} bytes; the limit is {max}. Use a smaller window \
or `dtv extract` for large ranges."
            ),
            Self::OutputIsDevice(path) => write!(
                f,
                "refusing to write to {}: that path looks like a block device. \
Carved files go to an ordinary folder on a different disk, never back to the DVR drive.",
                path.display()
            ),
            Self::OutputExists(path) => write!(
                f,
                "{} already exists (pass --force to overwrite).",
                path.display()
            ),
            Self::InvalidSize(msg) => write!(f, "invalid size: {msg}"),
            Self::SameSourceAndDest => write!(
                f,
                "source image and output path resolve to the same file; refusing to clobber the image."
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(value: io::Error) -> Self {
        Self::Io {
            path: None,
            source: value,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
