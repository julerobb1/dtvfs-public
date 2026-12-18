use crate::error::{Error, Result};

/// Classic 512-byte sector size used by DirecTV DVR MBRs.
pub const SECTOR_SIZE: u64 = 512;

const MBR_SIZE: usize = 512;
const PARTITION_TABLE_OFFSET: usize = 446;
const PARTITION_ENTRY_SIZE: usize = 16;
const PARTITION_COUNT: usize = 4;
const SIGNATURE_OFFSET: usize = 510;

/// One MBR partition slot (CHS fields are ignored; LBA is authoritative).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Partition {
    pub status: u8,
    pub type_id: u8,
    pub start_lba: u32,
    pub sectors: u32,
}

impl Partition {
    pub fn is_empty(&self) -> bool {
        self.type_id == 0 && self.start_lba == 0 && self.sectors == 0
    }

    pub fn start_offset(&self) -> u64 {
        u64::from(self.start_lba) * SECTOR_SIZE
    }

    pub fn size_bytes(&self) -> u64 {
        u64::from(self.sectors) * SECTOR_SIZE
    }

    pub fn type_name(&self) -> &'static str {
        partition_type_name(self.type_id)
    }
}

/// Parsed Master Boot Record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterBootRecord {
    pub disk_signature: u32,
    pub partitions: [Partition; PARTITION_COUNT],
}

impl MasterBootRecord {
    pub fn parse(sector: &[u8]) -> Result<Self> {
        if sector.len() < MBR_SIZE {
            return Err(Error::InvalidMbr("sector shorter than 512 bytes"));
        }
        if sector[SIGNATURE_OFFSET] != 0x55 || sector[SIGNATURE_OFFSET + 1] != 0xAA {
            return Err(Error::InvalidMbr("missing 0x55AA boot signature"));
        }

        let disk_signature =
            u32::from_le_bytes(sector[440..444].try_into().expect("disk signature slice"));

        let mut partitions = [Partition {
            status: 0,
            type_id: 0,
            start_lba: 0,
            sectors: 0,
        }; PARTITION_COUNT];

        for (i, part) in partitions.iter_mut().enumerate() {
            let off = PARTITION_TABLE_OFFSET + i * PARTITION_ENTRY_SIZE;
            let entry = &sector[off..off + PARTITION_ENTRY_SIZE];
            *part = Partition {
                status: entry[0],
                type_id: entry[4],
                start_lba: u32::from_le_bytes(entry[8..12].try_into().unwrap()),
                sectors: u32::from_le_bytes(entry[12..16].try_into().unwrap()),
            };
        }

        Ok(Self {
            disk_signature,
            partitions,
        })
    }

    /// Encode this table back to a 512-byte sector (for synthetic fixtures).
    pub fn to_bytes(&self) -> [u8; MBR_SIZE] {
        let mut buf = [0u8; MBR_SIZE];
        buf[440..444].copy_from_slice(&self.disk_signature.to_le_bytes());
        for (i, part) in self.partitions.iter().enumerate() {
            let off = PARTITION_TABLE_OFFSET + i * PARTITION_ENTRY_SIZE;
            buf[off] = part.status;
            buf[off + 4] = part.type_id;
            buf[off + 8..off + 12].copy_from_slice(&part.start_lba.to_le_bytes());
            buf[off + 12..off + 16].copy_from_slice(&part.sectors.to_le_bytes());
        }
        buf[SIGNATURE_OFFSET] = 0x55;
        buf[SIGNATURE_OFFSET + 1] = 0xAA;
        buf
    }

    pub fn used_partitions(&self) -> impl Iterator<Item = (usize, &Partition)> {
        self.partitions
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.is_empty())
    }
}

/// Human label for a DOS/MBR type byte. `0xAB` is listed as reserved here
/// because DirecTV uses that code for a small trailing slice, not Darwin boot.
pub fn partition_type_name(type_id: u8) -> &'static str {
    match type_id {
        0x00 => "empty",
        0x82 => "Linux swap",
        0x83 => "Linux",
        0xAB => "reserved (0xAB)",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_short_buffer() {
        let err = MasterBootRecord::parse(&[0u8; 100]).unwrap_err();
        assert!(matches!(err, Error::InvalidMbr(_)));
    }

    #[test]
    fn rejects_bad_signature() {
        let err = MasterBootRecord::parse(&[0u8; 512]).unwrap_err();
        assert!(matches!(err, Error::InvalidMbr(_)));
    }
}
