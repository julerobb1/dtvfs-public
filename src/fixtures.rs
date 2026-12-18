use crate::layout::{AB_TARGET_BYTES, MEDIA_TARGET_BYTES, SWAP_TARGET_BYTES, XFS_TARGET_BYTES};
use crate::mbr::{MasterBootRecord, Partition, SECTOR_SIZE};
use crate::xfs::{XFSB_MAGIC, XFS_RT_BLOCKSIZE};

/// Compact fixture geometry (not a full 1 TB image).
///
/// p0 swap, p1 XFS catalog with an `XFSB` superblock, p2 XFS rtdev (or opaque
/// when `rblocks` is zero), p3 `0xAB`.
pub const COMPACT_P0_LBA: u32 = 1;
pub const COMPACT_P0_SECTORS: u32 = 2;
pub const COMPACT_P1_LBA: u32 = 3;
pub const COMPACT_P1_SECTORS: u32 = 4;
pub const COMPACT_P2_LBA: u32 = 7;
pub const COMPACT_P2_SECTORS: u32 = 4;
pub const COMPACT_P3_LBA: u32 = 11;
pub const COMPACT_P3_SECTORS: u32 = 2;

/// p2 sized to an exact number of 4096-byte XFS blocks so `sb_rblocks` can match.
pub const COMPACT_RTDEV_P2_SECTORS: u32 = 8;
pub const COMPACT_RTDEV_P3_LBA: u32 = 15;

fn slot(type_id: u8, start_lba: u32, sectors: u32) -> Partition {
    Partition {
        status: 0,
        type_id,
        start_lba,
        sectors,
    }
}

/// 512-byte MBR with canonical DirecTV types and ~0.5G / ~15G / ~916G / ~130M sizes.
pub fn canonical_mbr() -> MasterBootRecord {
    let swap_sectors = (SWAP_TARGET_BYTES / SECTOR_SIZE) as u32;
    let xfs_sectors = (XFS_TARGET_BYTES / SECTOR_SIZE) as u32;
    let media_sectors = (MEDIA_TARGET_BYTES / SECTOR_SIZE) as u32;
    let ab_sectors = (AB_TARGET_BYTES / SECTOR_SIZE) as u32;

    let p0 = 2048u32;
    let p1 = p0 + swap_sectors;
    let p2 = p1 + xfs_sectors;
    let p3 = p2 + media_sectors;

    MasterBootRecord {
        disk_signature: 0x4454_5653,
        partitions: [
            slot(0x82, p0, swap_sectors),
            slot(0x83, p1, xfs_sectors),
            slot(0x83, p2, media_sectors),
            slot(0xAB, p3, ab_sectors),
        ],
    }
}

/// Compact 4-slot MBR used inside the small synthetic disk image.
pub fn compact_mbr() -> MasterBootRecord {
    MasterBootRecord {
        disk_signature: 0x4454_5653,
        partitions: [
            slot(0x82, COMPACT_P0_LBA, COMPACT_P0_SECTORS),
            slot(0x83, COMPACT_P1_LBA, COMPACT_P1_SECTORS),
            slot(0x83, COMPACT_P2_LBA, COMPACT_P2_SECTORS),
            slot(0xAB, COMPACT_P3_LBA, COMPACT_P3_SECTORS),
        ],
    }
}

/// Minimal big-endian XFS superblock with `XFSB` at offset 0 (`rblocks` = 0).
pub fn synthetic_xfs_superblock() -> [u8; 256] {
    synthetic_xfs_superblock_rt(0, 0)
}

/// Synthetic XFS superblock with explicit realtime fields (`sb_rblocks` / `sb_rextents`).
pub fn synthetic_xfs_superblock_rt(rblocks: u64, rextents: u64) -> [u8; 256] {
    let mut sb = [0u8; 256];
    sb[0..4].copy_from_slice(XFSB_MAGIC);
    sb[4..8].copy_from_slice(&4096u32.to_be_bytes());
    sb[8..16].copy_from_slice(&3_932_160u64.to_be_bytes());
    sb[16..24].copy_from_slice(&rblocks.to_be_bytes());
    sb[24..32].copy_from_slice(&rextents.to_be_bytes());
    sb[32..48].copy_from_slice(&[
        0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        0x01,
    ]);
    sb[56..64].copy_from_slice(&128u64.to_be_bytes());
    sb[84..88].copy_from_slice(&8192u32.to_be_bytes());
    sb[88..92].copy_from_slice(&4u32.to_be_bytes());
    sb[102..104].copy_from_slice(&512u16.to_be_bytes());
    sb[104..106].copy_from_slice(&256u16.to_be_bytes());
    let label = b"dtvfs-test";
    sb[108..108 + label.len()].copy_from_slice(label);
    sb
}

/// Compact 4-slot MBR whose p2 is an exact multiple of the XFS block size.
pub fn compact_rtdev_mbr() -> MasterBootRecord {
    MasterBootRecord {
        disk_signature: 0x4454_5653,
        partitions: [
            slot(0x82, COMPACT_P0_LBA, COMPACT_P0_SECTORS),
            slot(0x83, COMPACT_P1_LBA, COMPACT_P1_SECTORS),
            slot(0x83, COMPACT_P2_LBA, COMPACT_RTDEV_P2_SECTORS),
            slot(0xAB, COMPACT_RTDEV_P3_LBA, COMPACT_P3_SECTORS),
        ],
    }
}

/// p2 size in bytes for the compact rtdev fixture (`== rblocks × 4096`).
pub fn compact_rtdev_p2_bytes() -> u64 {
    u64::from(COMPACT_RTDEV_P2_SECTORS) * SECTOR_SIZE
}

/// `sb_rblocks` that pairs the compact rtdev p2 (`p2_bytes / 4096`).
pub fn compact_rtdev_rblocks() -> u64 {
    compact_rtdev_p2_bytes() / XFS_RT_BLOCKSIZE
}

/// Small disk image: MBR + `XFSB` at the start of p1.
pub fn compact_directv_image() -> Vec<u8> {
    let end = (COMPACT_P3_LBA + COMPACT_P3_SECTORS) as usize * SECTOR_SIZE as usize;
    let mut img = vec![0u8; end];
    img[..512].copy_from_slice(&compact_mbr().to_bytes());
    let p1 = COMPACT_P1_LBA as usize * SECTOR_SIZE as usize;
    let sb = synthetic_xfs_superblock();
    img[p1..p1 + sb.len()].copy_from_slice(&sb);
    img
}

/// Same compact geometry, but p1 starts with zeros (no XFSB).
pub fn compact_image_without_xfsb() -> Vec<u8> {
    let end = (COMPACT_P3_LBA + COMPACT_P3_SECTORS) as usize * SECTOR_SIZE as usize;
    let mut img = vec![0u8; end];
    img[..512].copy_from_slice(&compact_mbr().to_bytes());
    img
}

/// Build `count` MPEG-TS packets (sync 0x47, payload-only, low-entropy body).
pub fn plant_mpeg_ts_packets(count: usize) -> Vec<u8> {
    let mut out = vec![0u8; count * 188];
    for i in 0..count {
        let off = i * 188;
        out[off] = 0x47;
        out[off + 1] = 0x00;
        out[off + 2] = 0x11;
        out[off + 3] = 0x10;
        out[off + 4] = (i % 16) as u8;
    }
    out
}

/// Compact image with a low-entropy MPEG-TS run planted at the start of p2.
pub fn compact_image_with_mpeg_ts() -> Vec<u8> {
    let mut img = compact_directv_image();
    let p2 = COMPACT_P2_LBA as usize * SECTOR_SIZE as usize;
    let ts = plant_mpeg_ts_packets(10);
    img[p2..p2 + ts.len()].copy_from_slice(&ts);
    img
}

/// Compact image whose p1 `sb_rblocks` equals p2 size / 4096 (XFS rtdev pairing).
pub fn compact_directv_image_with_rtdev() -> Vec<u8> {
    let rblocks = compact_rtdev_rblocks();
    let end = (COMPACT_RTDEV_P3_LBA + COMPACT_P3_SECTORS) as usize * SECTOR_SIZE as usize;
    let mut img = vec![0u8; end];
    img[..512].copy_from_slice(&compact_rtdev_mbr().to_bytes());
    let p1 = COMPACT_P1_LBA as usize * SECTOR_SIZE as usize;
    let sb = synthetic_xfs_superblock_rt(rblocks, 1);
    img[p1..p1 + sb.len()].copy_from_slice(&sb);
    img
}
