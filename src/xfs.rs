use crate::error::{Error, Result};

/// On-disk XFS magic (`XFSB` / 0x58465342), big-endian at offset 0 of the FS.
pub const XFSB_MAGIC: &[u8; 4] = b"XFSB";

/// Default XFS block size used when pairing p2 as rtdev (`p2_bytes / 4096 == sb_rblocks`).
pub const XFS_RT_BLOCKSIZE: u64 = 4096;

const MIN_SUPERBLOCK: usize = 120;

/// Fields decoded from the primary XFS superblock (AG0, big-endian).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XfsSuperblock {
    pub magic: [u8; 4],
    pub blocksize: u32,
    pub dblocks: u64,
    /// `sb_rblocks` — realtime volume size in filesystem blocks.
    pub rblocks: u64,
    /// `sb_rextents` — number of realtime extents.
    pub rextents: u64,
    pub uuid: [u8; 16],
    pub rootino: u64,
    pub agblocks: u32,
    pub agcount: u32,
    pub sectsize: u16,
    pub inodesize: u16,
    pub fname: [u8; 12],
}

impl XfsSuperblock {
    pub fn parse(buf: &[u8]) -> Result<Self> {
        if buf.len() < MIN_SUPERBLOCK {
            return Err(Error::InvalidXfs("buffer shorter than superblock header"));
        }
        if !has_xfsb_magic(buf) {
            return Err(Error::InvalidXfs("magic is not XFSB"));
        }

        Ok(Self {
            magic: buf[0..4].try_into().unwrap(),
            blocksize: u32::from_be_bytes(buf[4..8].try_into().unwrap()),
            dblocks: u64::from_be_bytes(buf[8..16].try_into().unwrap()),
            rblocks: u64::from_be_bytes(buf[16..24].try_into().unwrap()),
            rextents: u64::from_be_bytes(buf[24..32].try_into().unwrap()),
            uuid: buf[32..48].try_into().unwrap(),
            rootino: u64::from_be_bytes(buf[56..64].try_into().unwrap()),
            agblocks: u32::from_be_bytes(buf[84..88].try_into().unwrap()),
            agcount: u32::from_be_bytes(buf[88..92].try_into().unwrap()),
            sectsize: u16::from_be_bytes(buf[102..104].try_into().unwrap()),
            inodesize: u16::from_be_bytes(buf[104..106].try_into().unwrap()),
            fname: buf[108..120].try_into().unwrap(),
        })
    }

    /// Block size used for rtdev pairing (superblock value, else 4096).
    pub fn rt_blocksize(&self) -> u64 {
        if self.blocksize == 0 {
            XFS_RT_BLOCKSIZE
        } else {
            u64::from(self.blocksize)
        }
    }

    /// Realtime device size in bytes (`sb_rblocks × blocksize`), if a realtime volume exists.
    pub fn rtdev_size_bytes(&self) -> Option<u64> {
        if self.rblocks == 0 {
            None
        } else {
            Some(self.rblocks.saturating_mul(self.rt_blocksize()))
        }
    }

    /// True when `device_bytes` is exactly the XFS realtime volume (`sb_rblocks × blocksize`).
    ///
    /// On Disk 2 this is p2: `p2_bytes / 4096 == sb_rblocks`.
    pub fn matches_rtdev(&self, device_bytes: u64) -> bool {
        self.rtdev_size_bytes() == Some(device_bytes)
    }

    pub fn label(&self) -> String {
        let end = self
            .fname
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.fname.len());
        String::from_utf8_lossy(&self.fname[..end]).into_owned()
    }

    pub fn uuid_hyphenated(&self) -> String {
        let u = &self.uuid;
        format!(
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            u[0], u[1], u[2], u[3], u[4], u[5], u[6], u[7], u[8], u[9], u[10], u[11], u[12], u[13],
            u[14], u[15]
        )
    }
}

pub fn has_xfsb_magic(buf: &[u8]) -> bool {
    buf.len() >= 4 && &buf[0..4] == XFSB_MAGIC
}

/// Result of probing the start of p1 (XFS catalog partition).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XfsProbe {
    Detected(XfsSuperblock),
    NotXfs { head: [u8; 4] },
}

impl XfsProbe {
    pub fn from_bytes(buf: &[u8]) -> Self {
        if has_xfsb_magic(buf) {
            match XfsSuperblock::parse(buf) {
                Ok(sb) => Self::Detected(sb),
                Err(_) => Self::NotXfs { head: first4(buf) },
            }
        } else {
            Self::NotXfs { head: first4(buf) }
        }
    }

    pub fn is_xfsb(&self) -> bool {
        matches!(self, Self::Detected(_))
    }
}

fn first4(buf: &[u8]) -> [u8; 4] {
    let mut head = [0u8; 4];
    let n = buf.len().min(4);
    head[..n].copy_from_slice(&buf[..n]);
    head
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_magic() {
        assert!(!has_xfsb_magic(b"NOPE"));
        assert!(matches!(
            XfsSuperblock::parse(&[0u8; 128]),
            Err(Error::InvalidXfs(_))
        ));
    }

    #[test]
    fn parses_rblocks_and_rextents() {
        let mut buf = [0u8; 128];
        buf[0..4].copy_from_slice(XFSB_MAGIC);
        buf[4..8].copy_from_slice(&4096u32.to_be_bytes());
        buf[16..24].copy_from_slice(&240_089_416u64.to_be_bytes());
        buf[24..32].copy_from_slice(&937_849u64.to_be_bytes());
        let sb = XfsSuperblock::parse(&buf).unwrap();
        assert_eq!(sb.rblocks, 240_089_416);
        assert_eq!(sb.rextents, 937_849);
        assert_eq!(sb.rtdev_size_bytes(), Some(240_089_416 * 4096));
        assert!(sb.matches_rtdev(240_089_416 * 4096));
        assert!(!sb.matches_rtdev(4096));
    }
}
