use std::path::{Path, PathBuf};

use crate::catalog::{catalog_entries, MEDIA_NOTE, UI_PRIORITY};
use crate::device::device_warning;
use crate::disk::{format_bytes, ReadOnlyDisk};
use crate::error::{Error, Result};
use crate::hexdump::hexdump;
use crate::layout::{assess_layout, LayoutAssessment};
use crate::mbr::MasterBootRecord;
use crate::safety::SAFETY_NOTICE;
use crate::xfs::XfsProbe;

/// Default hexdump window at the start of p1.
pub const DEFAULT_HEXDUMP_LEN: usize = 256;

/// Structured inspect result shared by `dtv` and `dtv-ui`.
#[derive(Debug, Clone)]
pub struct InspectReport {
    pub path: PathBuf,
    pub image_len: Option<u64>,
    pub block_device: bool,
    pub device_warning: Option<String>,
    pub mbr: MasterBootRecord,
    pub layout: LayoutAssessment,
    pub xfs: Option<XfsProbe>,
    pub hexdump: String,
    pub hexdump_offset: u64,
}

impl InspectReport {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let mut disk = ReadOnlyDisk::open(path)?;
        Self::from_disk(&mut disk)
    }

    pub fn from_disk(disk: &mut ReadOnlyDisk) -> Result<Self> {
        let mbr = disk.read_mbr()?;
        let mut layout = assess_layout(&mbr);
        let p1 = mbr
            .partitions
            .get(1)
            .copied()
            .filter(|p| !p.is_empty())
            .ok_or(Error::MissingPartition(1))?;

        let prefix = disk.read_partition_prefix(&p1, DEFAULT_HEXDUMP_LEN)?;
        let xfs = if prefix.is_empty() {
            None
        } else {
            Some(XfsProbe::from_bytes(&prefix))
        };
        if let Some(XfsProbe::Detected(sb)) = &xfs {
            layout.apply_xfs_rtdev(sb);
        }
        let hexdump = hexdump(&prefix, p1.start_offset());
        let path = disk.path().to_path_buf();

        Ok(Self {
            image_len: disk.len(),
            block_device: crate::device::looks_like_block_device(&path),
            device_warning: device_warning(&path),
            path,
            mbr,
            layout,
            xfs,
            hexdump,
            hexdump_offset: p1.start_offset(),
        })
    }

    pub fn render(&self) -> String {
        self.render_with(true)
    }

    pub fn render_brief(&self) -> String {
        self.render_with(false)
    }

    pub fn render_partitions(&self) -> String {
        let mut out = String::new();
        self.write_header(&mut out);
        self.write_partition_table(&mut out);
        out.push_str(&format!("\nLayout: {}\n", self.layout.summary()));
        out
    }

    fn render_with(&self, verbose: bool) -> String {
        let mut out = String::new();
        self.write_header(&mut out);
        self.write_partition_table(&mut out);
        out.push_str(&format!("\nLayout: {}\n", self.layout.summary()));
        self.write_xfs(&mut out);

        if verbose {
            out.push_str(&format!(
                "\np1 hexdump (first {DEFAULT_HEXDUMP_LEN} bytes at offset {:#x}):\n",
                self.hexdump_offset
            ));
            out.push_str(&self.hexdump);

            out.push_str("\nXFS catalog UI priority (see docs/xfs-catalog.md):\n");
            for (i, path) in UI_PRIORITY.iter().enumerate() {
                let note = catalog_entries().get(i).map(|e| e.note).unwrap_or("");
                out.push_str(&format!("  {}. {path}  — {note}\n", i + 1));
            }
            out.push('\n');
            out.push_str(MEDIA_NOTE);
            out.push('\n');
        } else {
            out.push('\n');
            out.push_str(MEDIA_NOTE);
            out.push('\n');
            out.push_str("Next: `dtv scan IMAGE` (entropy + signatures) then `dtv carve IMAGE -o DIR`.\n");
        }
        out
    }

    fn write_header(&self, out: &mut String) {
        out.push_str("dtvfs info — read-only\n\n");
        out.push_str(SAFETY_NOTICE);
        out.push_str("\n\n");
        if let Some(w) = &self.device_warning {
            out.push_str(w);
            out.push_str("\n\n");
        }
        out.push_str(&format!("Image: {}\n", self.path.display()));
        match self.image_len {
            Some(n) => out.push_str(&format!("Size:  {} ({})\n", n, format_bytes(n))),
            None => out.push_str("Size:  unknown (block device did not report a length)\n"),
        }
        out.push_str(&format!(
            "MBR:   valid (disk signature {:08x})\n\n",
            self.mbr.disk_signature
        ));
    }

    fn write_partition_table(&self, out: &mut String) {
        out.push_str(" p  Type   Role            Start LBA        Sectors             Size\n");
        out.push_str(" -- ------ --------------- ------------ ------------ ----------------\n");
        for slot in &self.layout.partitions {
            let p = slot.partition;
            out.push_str(&format!(
                " p{idx} 0x{ty:02X}   {role:<15} {lba:>12} {sec:>12} {size:>16}\n",
                idx = slot.index,
                ty = p.type_id,
                role = slot.role.as_str(),
                lba = p.start_lba,
                sec = p.sectors,
                size = format_bytes(p.size_bytes()),
            ));
        }
    }

    fn write_xfs(&self, out: &mut String) {
        match &self.xfs {
            Some(XfsProbe::Detected(sb)) => {
                out.push_str("\np1 XFS superblock: XFSB detected\n");
                out.push_str(&format!("  blocksize:    {}\n", sb.blocksize));
                out.push_str(&format!("  dblocks:      {}\n", sb.dblocks));
                out.push_str(&format!("  sb_rblocks:   {}\n", sb.rblocks));
                out.push_str(&format!("  sb_rextents:  {}\n", sb.rextents));
                if let Some(rt_bytes) = sb.rtdev_size_bytes() {
                    out.push_str(&format!(
                        "  rtdev size:   {} ({})\n",
                        rt_bytes,
                        format_bytes(rt_bytes)
                    ));
                }
                out.push_str(&format!("  sectsize:     {}\n", sb.sectsize));
                out.push_str(&format!("  inodesize:    {}\n", sb.inodesize));
                out.push_str(&format!("  agcount:      {}\n", sb.agcount));
                out.push_str(&format!("  rootino:      {}\n", sb.rootino));
                out.push_str(&format!("  uuid:         {}\n", sb.uuid_hyphenated()));
                let label = sb.label();
                if !label.is_empty() {
                    out.push_str(&format!("  label:        {label}\n"));
                }
                if let Some(p2) = self.layout.by_index(2) {
                    if p2.role == crate::layout::PartitionRole::XfsRealtime {
                        out.push_str(
                            "\np2 is the XFS realtime device (rtdev) for p1; payload is typically opaque / encrypted (no unwrap).\n",
                        );
                    }
                }
            }
            Some(XfsProbe::NotXfs { head }) => {
                out.push_str(&format!(
                    "\np1 XFS superblock: not XFSB (head {:02x} {:02x} {:02x} {:02x})\n",
                    head[0], head[1], head[2], head[3]
                ));
            }
            None => out.push_str("\np1 XFS superblock: unavailable\n"),
        }
    }
}
