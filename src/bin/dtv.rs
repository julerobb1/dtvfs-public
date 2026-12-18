use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use dtvfs::bytesize::parse_byte_size;
use dtvfs::device::device_warning;
use dtvfs::disk::{format_bytes, ReadOnlyDisk, MAX_HEXDUMP_BYTES};
use dtvfs::extract::{carve_hits, default_scan_options, extract_range};
use dtvfs::hexdump::hexdump;
use dtvfs::inspect::InspectReport;
use dtvfs::mbr::Partition;
use dtvfs::safety::{IMAGE_FIRST, SAFETY_NOTICE};
use dtvfs::scan::{
    entropy_verdict, median_entropy, sample_entropy, scan_range, HitKind,
};
use dtvfs::{catalog_entries, MEDIA_NOTE};

fn clap_size(s: &str) -> Result<u64, String> {
    parse_byte_size(s).map_err(|e| e.to_string())
}

#[derive(Parser)]
#[command(
    name = "dtv",
    version,
    about = "Read-only DirecTV DVR disk toolkit (inspect, scan, carve)",
    long_about = SAFETY_NOTICE,
    after_help = IMAGE_FIRST,
    arg_required_else_help = true,
    subcommand_required = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Parse MBR, classify layout (p2 as XFS rtdev when sb_rblocks matches), probe XFSB on p1
    #[command(visible_alias = "inspect")]
    Info {
        /// Disk image or block device (opened read-only)
        image: PathBuf,
        /// Skip p1 hexdump and catalog list
        #[arg(long)]
        brief: bool,
    },
    /// Print the partition table only
    #[command(visible_alias = "parts")]
    Partitions {
        /// Disk image or block device (opened read-only)
        image: PathBuf,
    },
    /// Hexdump bytes from an image (default: start of p1, the XFS catalog)
    Hexdump {
        /// Disk image or block device (opened read-only)
        image: PathBuf,
        /// 0-based partition index (default: 1, the XFS catalog)
        #[arg(short, long, default_value_t = 1)]
        partition: usize,
        /// Byte offset relative to the partition start (K/M/G suffixes OK)
        #[arg(short, long, default_value = "0", value_parser = clap_size)]
        offset: u64,
        /// Number of bytes to dump (max 16 MiB; use `extract` for larger windows)
        #[arg(short, long, default_value = "256", value_parser = clap_size)]
        length: u64,
    },
    /// Sample entropy and scan a partition for MPEG-TS / JPEG / PNG / RIFF signatures
    Scan {
        /// Disk image or block device (opened read-only)
        image: PathBuf,
        /// 0-based partition index (default: 2, the media rtdev)
        #[arg(short, long)]
        partition: Option<usize>,
        /// Byte offset relative to the partition start
        #[arg(short, long, default_value = "0", value_parser = clap_size)]
        offset: u64,
        /// Stop after this many bytes (default: whole partition). Example: `--max-bytes 1G`
        #[arg(long, value_parser = clap_size)]
        max_bytes: Option<u64>,
        /// Scan every non-empty partition
        #[arg(long)]
        all: bool,
        /// Maximum hits to report
        #[arg(long, default_value_t = 500)]
        max_hits: usize,
    },
    /// Copy a byte range from a partition to a file (source stays read-only)
    Extract {
        /// Disk image or block device (opened read-only)
        image: PathBuf,
        /// Output file (must not be a block device)
        #[arg(short, long)]
        out: PathBuf,
        /// 0-based partition index
        #[arg(short, long, default_value_t = 2)]
        partition: usize,
        /// Byte offset relative to the partition start
        #[arg(long, default_value = "0", value_parser = clap_size)]
        offset: u64,
        /// Number of bytes to copy (K/M/G suffixes OK)
        #[arg(short, long, value_parser = clap_size)]
        length: u64,
        /// Overwrite the output file if it exists
        #[arg(long)]
        force: bool,
    },
    /// Scan for media signatures and write likely-real hits to a directory
    Carve {
        /// Disk image or block device (opened read-only)
        image: PathBuf,
        /// Output directory for carved files (created if needed)
        #[arg(short, long)]
        out: PathBuf,
        /// 0-based partition index (default: 2, the media rtdev)
        #[arg(short, long)]
        partition: Option<usize>,
        /// Byte offset relative to the partition start
        #[arg(long, default_value = "0", value_parser = clap_size)]
        offset: u64,
        /// Stop after this many bytes (default: whole partition)
        #[arg(long, value_parser = clap_size)]
        max_bytes: Option<u64>,
        /// Also write high-entropy JPEG/PNG/RIFF hits (usually false positives)
        #[arg(long)]
        include_high_entropy: bool,
        /// Overwrite existing carved files
        #[arg(long)]
        force: bool,
        /// Maximum hits to consider
        #[arg(long, default_value_t = 200)]
        max_hits: usize,
    },
    /// Print the XFS catalog UI browse order
    Catalog,
    /// Write a small synthetic DirecTV-like image for tests
    Fixture {
        /// Output path
        #[arg(short, long)]
        out: PathBuf,
        /// Omit the XFSB magic on p1
        #[arg(long)]
        no_xfsb: bool,
        /// Set p1 `sb_rblocks` so p2 is the XFS realtime device
        #[arg(long)]
        rtdev: bool,
        /// Plant a short MPEG-TS run on p2 (for scan/carve tests)
        #[arg(long)]
        mpeg_ts: bool,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("dtv: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    match Cli::parse().command {
        Command::Info { image, brief } => {
            let report = InspectReport::open(&image)?;
            if brief {
                print!("{}", report.render_brief());
            } else {
                print!("{}", report.render());
            }
        }
        Command::Partitions { image } => {
            let report = InspectReport::open(&image)?;
            print!("{}", report.render_partitions());
        }
        Command::Hexdump {
            image,
            partition,
            offset,
            length,
        } => {
            if length as usize > MAX_HEXDUMP_BYTES || length > usize::MAX as u64 {
                return Err(dtvfs::Error::RequestTooLarge {
                    requested: length,
                    max: MAX_HEXDUMP_BYTES as u64,
                    what: "hexdump",
                }
                .into());
            }
            let mut disk = open_image(&image)?;
            let part = partition_of(&mut disk, partition)?;
            let abs = part.start_offset() + offset;
            let mut buf = vec![0u8; length as usize];
            let n = disk.read_at(abs, &mut buf)?;
            buf.truncate(n);
            if n < length as usize {
                eprintln!(
                    "dtv: short read ({n} of {length} bytes) — offset may be near the end of the partition"
                );
            }
            print!("{}", hexdump(&buf, abs));
        }
        Command::Scan {
            image,
            partition,
            offset,
            max_bytes,
            all,
            max_hits,
        } => {
            let mut disk = open_image(&image)?;
            let mbr = disk.read_mbr()?;
            let targets = if all {
                mbr.used_partitions()
                    .map(|(i, p)| (i, *p))
                    .collect::<Vec<_>>()
            } else {
                let idx = partition.unwrap_or(2);
                vec![(idx, partition_of_mbr(&mbr, idx)?)]
            };
            for (idx, part) in targets {
                run_scan(&mut disk, idx, &part, offset, max_bytes, max_hits)?;
            }
        }
        Command::Extract {
            image,
            out,
            partition,
            offset,
            length,
            force,
        } => {
            let mut disk = open_image(&image)?;
            let part = partition_of(&mut disk, partition)?;
            let abs = part.start_offset() + offset;
            if offset.saturating_add(length) > part.size_bytes() {
                eprintln!(
                    "dtv: warning: range extends past p{partition} ({}). Copying up to the partition end.",
                    format_bytes(part.size_bytes())
                );
            }
            let want = length.min(part.size_bytes().saturating_sub(offset));
            let n = extract_range(&mut disk, abs, want, &out, force, true)?;
            println!("wrote {n} bytes ({}) to {}", format_bytes(n), out.display());
        }
        Command::Carve {
            image,
            out,
            partition,
            offset,
            max_bytes,
            include_high_entropy,
            force,
            max_hits,
        } => {
            let mut disk = open_image(&image)?;
            let idx = partition.unwrap_or(2);
            let part = partition_of(&mut disk, idx)?;
            let start = part.start_offset() + offset;
            let avail = part.size_bytes().saturating_sub(offset);
            let length = max_bytes.unwrap_or(avail).min(avail);
            print_entropy_preview(&mut disk, idx, start, length)?;

            let mut opts = default_scan_options(start, length, true);
            opts.max_hits = max_hits;
            let hits = scan_range(&mut disk, &opts)?;
            print_hits(&hits, start);
            let result = carve_hits(
                &mut disk,
                &hits,
                &out,
                include_high_entropy,
                force,
                true,
            )?;
            println!(
                "carved {} file(s) into {} (skipped {} high-entropy / tiny hits)",
                result.written.len(),
                out.display(),
                result.skipped
            );
            for p in &result.written {
                println!("  {}", p.display());
            }
            if result.written.is_empty() {
                println!(
                    "No playable-looking files. HR-class p2 recordings are usually encrypted; \
this toolkit does not unwrap DRM. Check output with ffprobe/VLC only if files were written."
                );
            } else {
                println!("Check with: ffprobe <file>   or open in VLC");
            }
        }
        Command::Catalog => {
            println!("XFS catalog UI priority (p1):");
            for (i, entry) in catalog_entries().iter().enumerate() {
                println!("  {}. {}  — {}", i + 1, entry.path, entry.note);
            }
            println!();
            println!("{MEDIA_NOTE}");
        }
        Command::Fixture {
            out,
            no_xfsb,
            rtdev,
            mpeg_ts,
        } => {
            let bytes = if mpeg_ts {
                dtvfs::fixtures::compact_image_with_mpeg_ts()
            } else if no_xfsb {
                dtvfs::fixtures::compact_image_without_xfsb()
            } else if rtdev {
                dtvfs::fixtures::compact_directv_image_with_rtdev()
            } else {
                dtvfs::fixtures::compact_directv_image()
            };
            std::fs::write(&out, bytes)?;
            println!(
                "wrote synthetic image {} (read-only fixture)",
                out.display()
            );
        }
    }
    Ok(())
}

fn open_image(image: &PathBuf) -> Result<ReadOnlyDisk, Box<dyn std::error::Error>> {
    if let Some(w) = device_warning(image) {
        eprintln!("dtv: {w}");
    }
    Ok(ReadOnlyDisk::open(image)?)
}

fn partition_of(disk: &mut ReadOnlyDisk, index: usize) -> dtvfs::Result<Partition> {
    let mbr = disk.read_mbr()?;
    partition_of_mbr(&mbr, index)
}

fn partition_of_mbr(mbr: &dtvfs::MasterBootRecord, index: usize) -> dtvfs::Result<Partition> {
    mbr.partitions
        .get(index)
        .copied()
        .filter(|p| !p.is_empty())
        .ok_or(dtvfs::Error::MissingPartition(index))
}

fn run_scan(
    disk: &mut ReadOnlyDisk,
    idx: usize,
    part: &Partition,
    offset: u64,
    max_bytes: Option<u64>,
    max_hits: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let start = part.start_offset() + offset;
    let avail = part.size_bytes().saturating_sub(offset);
    let length = max_bytes.unwrap_or(avail).min(avail);
    println!(
        "scan p{idx}  {} at LBA {}  window {} from +{}",
        format_bytes(part.size_bytes()),
        part.start_lba,
        format_bytes(length),
        offset
    );
    print_entropy_preview(disk, idx, start, length)?;
    let mut opts = default_scan_options(start, length, true);
    opts.max_hits = max_hits;
    let hits = scan_range(disk, &opts)?;
    print_hits(&hits, start);
    if hits.iter().all(|h| h.likely_false_positive()) {
        println!(
            "No confident media hits on p{idx}. Encrypted HR-class recordings will not \
carve into playable files; this toolkit does not unwrap DRM."
        );
    }
    Ok(())
}

fn print_entropy_preview(
    disk: &mut ReadOnlyDisk,
    idx: usize,
    start: u64,
    length: u64,
) -> dtvfs::Result<()> {
    let samples = sample_entropy(disk, start, length, 8)?;
    if samples.is_empty() {
        return Ok(());
    }
    println!("p{idx} entropy samples (64 KiB windows):");
    for s in &samples {
        println!(
            "  {:>14}  H={:.3}",
            format!("+{}", format_bytes(s.offset.saturating_sub(start))),
            s.entropy
        );
    }
    if let Some(median) = median_entropy(&samples) {
        println!("  median H={median:.3} — {}", entropy_verdict(median));
    }
    Ok(())
}

fn print_hits(hits: &[dtvfs::ScanHit], window_start: u64) {
    if hits.is_empty() {
        println!("signatures: none");
        return;
    }
    println!("signatures: {} hit(s)", hits.len());
    for hit in hits {
        let flag = if hit.likely_false_positive() {
            "skip"
        } else if hit.kind == HitKind::MpegTs && hit.high_entropy() {
            "ts-scrambled?"
        } else {
            "keep"
        };
        println!(
            "  {:>12}  {:>10}  H={:.3}  {:<10}  {}  [{}]",
            format!("{:#x}", hit.offset),
            format_bytes(hit.length),
            hit.entropy,
            hit.kind.as_str(),
            hit.note,
            flag
        );
        let _ = window_start;
    }
}
