//! Read-only toolkit for inspecting and carving DirecTV DVR disk images.
//!
//! `dtvfs` parses the classic 4-slot MBR (`0x82` ~0.5G, `0x83` XFS ~15G,
//! `0x83` XFS rtdev ~916G, `0xAB` ~130M), probes `XFSB` on **p1**, hexdumps
//! partition prefixes, and can signature-scan / carve byte ranges from **p2**.
//! When `sb_rblocks` matches p2 size / 4096, p2 is labeled as the XFS realtime
//! device — not a separate filesystem. HR-class p2 payloads are typically
//! high-entropy (encrypted). This crate never opens the source for write, never
//! unwraps DRM, and does not implement live set-top planting or RVU / auth spoofing.

pub mod bytesize;
pub mod catalog;
pub mod device;
pub mod disk;
pub mod error;
pub mod extract;
pub mod fixtures;
pub mod hexdump;
pub mod inspect;
pub mod layout;
pub mod mbr;
pub mod progress;
pub mod safety;
pub mod scan;
pub mod xfs;

pub use bytesize::parse_byte_size;
pub use catalog::{catalog_entries, CatalogEntry, MEDIA_NOTE, UI_PRIORITY};
pub use device::{device_warning, looks_like_block_device};
pub use disk::{format_bytes, ReadOnlyDisk, MAX_HEXDUMP_BYTES};
pub use error::{Error, Result};
pub use extract::{carve_hits, extract_range};
pub use hexdump::{hexdump, hexdump_width};
pub use inspect::InspectReport;
pub use layout::{assess_layout, LayoutAssessment, PartitionRole};
pub use mbr::{MasterBootRecord, Partition, SECTOR_SIZE};
pub use safety::{IMAGE_FIRST, SAFETY_BULLETS, SAFETY_NOTICE};
pub use scan::{
    entropy_verdict, median_entropy, sample_entropy, scan_range, shannon_entropy, HitKind,
    ScanHit, ScanOptions,
};
pub use xfs::{has_xfsb_magic, XfsProbe, XfsSuperblock, XFSB_MAGIC, XFS_RT_BLOCKSIZE};
