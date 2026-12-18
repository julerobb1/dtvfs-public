use crate::mbr::{MasterBootRecord, Partition};
use crate::xfs::XfsSuperblock;

/// Observed DirecTV DVR MBR type sequence.
pub const DTV_TYPE_SEQUENCE: [u8; 4] = [0x82, 0x83, 0x83, 0xAB];

/// Canonical sizes from a ~1 TB HR-class drive (binary GiB / MiB).
pub const SWAP_TARGET_BYTES: u64 = 512 * 1024 * 1024;
pub const XFS_TARGET_BYTES: u64 = 15 * 1024 * 1024 * 1024;
pub const MEDIA_TARGET_BYTES: u64 = 916 * 1024 * 1024 * 1024;
pub const AB_TARGET_BYTES: u64 = 130 * 1024 * 1024;

/// Role of a slot on a typical DirecTV DVR disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionRole {
    Swap,
    XfsCatalog,
    /// p2 before an XFS superblock confirms it as p1's realtime device.
    OpaqueMedia,
    /// p2 when `sb_rblocks × 4096` equals the partition size (XFS `rtdev=`).
    XfsRealtime,
    AbReserved,
    Unknown,
}

impl PartitionRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Swap => "linux-swap",
            Self::XfsCatalog => "xfs-catalog",
            Self::OpaqueMedia => "opaque-media",
            Self::XfsRealtime => "xfs-realtime",
            Self::AbReserved => "reserved-0xab",
            Self::Unknown => "unknown",
        }
    }
}

/// One classified MBR slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassifiedPartition {
    pub index: usize,
    pub partition: Partition,
    pub role: PartitionRole,
}

/// Assessment of whether an MBR matches the 4-slot DirecTV layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutAssessment {
    pub partitions: Vec<ClassifiedPartition>,
    pub types_match: bool,
    pub sizes_match: bool,
}

impl LayoutAssessment {
    pub fn is_canonical(&self) -> bool {
        self.types_match && self.sizes_match
    }

    pub fn summary(&self) -> &'static str {
        match (self.types_match, self.sizes_match) {
            (true, true) => "canonical DirecTV DVR (4-partition)",
            (true, false) => "DirecTV type sequence, non-canonical sizes",
            (false, _) => "not the canonical DirecTV type sequence",
        }
    }

    pub fn by_index(&self, index: usize) -> Option<&ClassifiedPartition> {
        self.partitions.iter().find(|p| p.index == index)
    }

    /// If p1's XFS superblock `sb_rblocks` matches p2's size, label p2 as `XfsRealtime`.
    ///
    /// Payload on p2 stays opaque — this only classifies the rtdev pairing.
    pub fn apply_xfs_rtdev(&mut self, sb: &XfsSuperblock) {
        let Some(p2) = self.partitions.iter_mut().find(|p| p.index == 2) else {
            return;
        };
        if sb.matches_rtdev(p2.partition.size_bytes()) {
            p2.role = PartitionRole::XfsRealtime;
        }
    }
}

/// Classify the four MBR slots against the known DirecTV DVR map:
/// p0 `0x82` ~0.5G swap, p1 `0x83` ~15G XFS, p2 `0x83` ~916G XFS rtdev (opaque
/// payload), p3 `0xAB` ~130M. p2 stays `OpaqueMedia` until `apply_xfs_rtdev`.
pub fn assess_layout(mbr: &MasterBootRecord) -> LayoutAssessment {
    let types_match = mbr
        .partitions
        .iter()
        .zip(DTV_TYPE_SEQUENCE.iter())
        .all(|(part, ty)| part.type_id == *ty);

    let classified: Vec<ClassifiedPartition> = mbr
        .partitions
        .iter()
        .enumerate()
        .map(|(index, partition)| ClassifiedPartition {
            index,
            partition: *partition,
            role: classify_slot(index, partition),
        })
        .collect();

    let sizes_match = classified
        .iter()
        .all(|slot| size_fits(slot.role, slot.partition.size_bytes()));

    LayoutAssessment {
        partitions: classified,
        types_match,
        sizes_match,
    }
}

fn classify_slot(index: usize, partition: &Partition) -> PartitionRole {
    if partition.is_empty() {
        return PartitionRole::Unknown;
    }
    match (index, partition.type_id) {
        (0, 0x82) => PartitionRole::Swap,
        (1, 0x83) => PartitionRole::XfsCatalog,
        (2, 0x83) => PartitionRole::OpaqueMedia,
        (3, 0xAB) => PartitionRole::AbReserved,
        _ => PartitionRole::Unknown,
    }
}

fn size_fits(role: PartitionRole, bytes: u64) -> bool {
    match role {
        PartitionRole::Swap => in_range(bytes, SWAP_TARGET_BYTES, 0.40),
        PartitionRole::XfsCatalog => in_range(bytes, XFS_TARGET_BYTES, 0.30),
        PartitionRole::OpaqueMedia | PartitionRole::XfsRealtime => {
            in_range(bytes, MEDIA_TARGET_BYTES, 0.35)
        }
        PartitionRole::AbReserved => in_range(bytes, AB_TARGET_BYTES, 0.40),
        PartitionRole::Unknown => false,
    }
}

fn in_range(actual: u64, target: u64, slack: f64) -> bool {
    if target == 0 {
        return actual == 0;
    }
    let lo = (target as f64 * (1.0 - slack)) as u64;
    let hi = (target as f64 * (1.0 + slack)) as u64;
    actual >= lo && actual <= hi
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mbr::MasterBootRecord;

    fn part(type_id: u8, start_lba: u32, sectors: u32) -> crate::mbr::Partition {
        crate::mbr::Partition {
            status: 0,
            type_id,
            start_lba,
            sectors,
        }
    }

    #[test]
    fn canonical_types_and_sizes() {
        let mbr = MasterBootRecord {
            disk_signature: 0x4454_5653,
            partitions: [
                part(0x82, 2048, (SWAP_TARGET_BYTES / 512) as u32),
                part(0x83, 1_060_864, (XFS_TARGET_BYTES / 512) as u32),
                part(0x83, 32_518_144, (MEDIA_TARGET_BYTES / 512) as u32),
                part(0xAB, 1_953_148_928, (AB_TARGET_BYTES / 512) as u32),
            ],
        };
        let layout = assess_layout(&mbr);
        assert!(layout.is_canonical());
        assert_eq!(layout.partitions[1].role, PartitionRole::XfsCatalog);
        assert_eq!(layout.partitions[2].role, PartitionRole::OpaqueMedia);
    }

    #[test]
    fn rtdev_pairing_upgrades_p2() {
        let p2_bytes = MEDIA_TARGET_BYTES;
        let mbr = MasterBootRecord {
            disk_signature: 0x4454_5653,
            partitions: [
                part(0x82, 2048, (SWAP_TARGET_BYTES / 512) as u32),
                part(0x83, 1_060_864, (XFS_TARGET_BYTES / 512) as u32),
                part(0x83, 32_518_144, (p2_bytes / 512) as u32),
                part(0xAB, 1_953_148_928, (AB_TARGET_BYTES / 512) as u32),
            ],
        };
        let mut layout = assess_layout(&mbr);
        assert_eq!(layout.partitions[2].role, PartitionRole::OpaqueMedia);

        let sb = crate::xfs::XfsSuperblock {
            magic: *crate::xfs::XFSB_MAGIC,
            blocksize: 4096,
            dblocks: 1,
            rblocks: p2_bytes / 4096,
            rextents: 1,
            uuid: [0; 16],
            rootino: 128,
            agblocks: 8192,
            agcount: 4,
            sectsize: 512,
            inodesize: 256,
            fname: [0; 12],
        };
        layout.apply_xfs_rtdev(&sb);
        assert_eq!(layout.partitions[2].role, PartitionRole::XfsRealtime);
        assert_eq!(layout.partitions[2].role.as_str(), "xfs-realtime");

        let mut unchanged = assess_layout(&mbr);
        let zero_rt = crate::xfs::XfsSuperblock {
            rblocks: 0,
            rextents: 0,
            ..sb.clone()
        };
        unchanged.apply_xfs_rtdev(&zero_rt);
        assert_eq!(unchanged.partitions[2].role, PartitionRole::OpaqueMedia);
    }
}
