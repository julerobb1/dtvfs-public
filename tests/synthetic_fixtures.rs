use std::io::Write;

use dtvfs::fixtures::{
    canonical_mbr, compact_directv_image, compact_directv_image_with_rtdev,
    compact_image_with_mpeg_ts, compact_image_without_xfsb, compact_mbr, compact_rtdev_p2_bytes,
    compact_rtdev_rblocks, synthetic_xfs_superblock, COMPACT_P1_LBA, COMPACT_P2_LBA,
};
use dtvfs::hexdump::hexdump;
use dtvfs::inspect::InspectReport;
use dtvfs::layout::{assess_layout, PartitionRole};
use dtvfs::mbr::{MasterBootRecord, SECTOR_SIZE};
use dtvfs::xfs::{has_xfsb_magic, XfsProbe, XfsSuperblock};
use dtvfs::{MEDIA_NOTE, UI_PRIORITY};

fn write_temp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "dtvfs-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut f = std::fs::File::create(&path).unwrap();
    f.write_all(bytes).unwrap();
    path
}

#[test]
fn canonical_mbr_roundtrip_and_layout() {
    let mbr = canonical_mbr();
    let bytes = mbr.to_bytes();
    assert_eq!(&bytes[510..512], &[0x55, 0xAA]);

    let parsed = MasterBootRecord::parse(&bytes).unwrap();
    assert_eq!(parsed.partitions[0].type_id, 0x82);
    assert_eq!(parsed.partitions[1].type_id, 0x83);
    assert_eq!(parsed.partitions[2].type_id, 0x83);
    assert_eq!(parsed.partitions[3].type_id, 0xAB);

    let layout = assess_layout(&parsed);
    assert!(layout.types_match);
    assert!(layout.sizes_match);
    assert!(layout.is_canonical());
    assert_eq!(layout.partitions[0].role, PartitionRole::Swap);
    assert_eq!(layout.partitions[1].role, PartitionRole::XfsCatalog);
    assert_eq!(layout.partitions[2].role, PartitionRole::OpaqueMedia);
    assert_eq!(layout.partitions[3].role, PartitionRole::AbReserved);

    let p0 = parsed.partitions[0].size_bytes();
    let p1 = parsed.partitions[1].size_bytes();
    let p2 = parsed.partitions[2].size_bytes();
    let p3 = parsed.partitions[3].size_bytes();
    assert!((400 * 1024 * 1024..700 * 1024 * 1024).contains(&p0));
    assert!((12 * 1024 * 1024 * 1024..18 * 1024 * 1024 * 1024).contains(&p1));
    assert!(p2 > 800 * 1024 * 1024 * 1024);
    assert!((100 * 1024 * 1024..200 * 1024 * 1024).contains(&p3));
}

#[test]
fn compact_image_detects_xfsb_on_p1() {
    let img = compact_directv_image();
    let mbr = compact_mbr();
    assert_eq!(mbr.partitions[1].start_lba, COMPACT_P1_LBA);

    let p1 = COMPACT_P1_LBA as usize * SECTOR_SIZE as usize;
    assert!(has_xfsb_magic(&img[p1..]));

    let sb = XfsSuperblock::parse(&img[p1..]).unwrap();
    assert_eq!(&sb.magic, b"XFSB");
    assert_eq!(sb.blocksize, 4096);
    assert_eq!(sb.label(), "dtvfs-test");

    let path = write_temp("with-xfsb.img", &img);
    let report = InspectReport::open(&path).unwrap();
    std::fs::remove_file(&path).ok();

    assert!(matches!(report.xfs, Some(XfsProbe::Detected(_))));
    assert!(report.hexdump.contains("58 46 53 42"));
    assert!(report.hexdump.contains("|XFSB"));
    assert!(report.render().contains("XFSB detected"));
    assert!(report.render().contains("sb_rblocks"));
    assert!(report.render().contains("sb_rextents"));
    assert_eq!(report.layout.partitions[2].role, PartitionRole::OpaqueMedia);
}

#[test]
fn compact_rtdev_image_labels_p2() {
    let img = compact_directv_image_with_rtdev();
    let p1 = COMPACT_P1_LBA as usize * SECTOR_SIZE as usize;
    let sb = XfsSuperblock::parse(&img[p1..]).unwrap();
    assert_eq!(sb.rblocks, compact_rtdev_rblocks());
    assert_eq!(sb.rextents, 1);
    assert!(sb.matches_rtdev(compact_rtdev_p2_bytes()));

    let path = write_temp("with-rtdev.img", &img);
    let report = InspectReport::open(&path).unwrap();
    std::fs::remove_file(&path).ok();

    assert_eq!(report.layout.partitions[2].role, PartitionRole::XfsRealtime);
    let rendered = report.render();
    assert!(rendered.contains("xfs-realtime"));
    assert!(rendered.contains("sb_rblocks"));
    assert!(rendered.contains("sb_rextents"));
    assert!(rendered.contains("realtime device"));
}

#[test]
fn compact_image_without_xfsb_is_reported() {
    let img = compact_image_without_xfsb();
    let p1 = COMPACT_P1_LBA as usize * SECTOR_SIZE as usize;
    assert!(!has_xfsb_magic(&img[p1..]));

    let path = write_temp("no-xfsb.img", &img);
    let report = InspectReport::open(&path).unwrap();
    std::fs::remove_file(&path).ok();

    assert!(matches!(report.xfs, Some(XfsProbe::NotXfs { .. })));
    assert!(report.render().contains("not XFSB"));
}

#[test]
fn hexdump_formats_synthetic_superblock() {
    let sb = synthetic_xfs_superblock();
    let dump = hexdump(&sb[..16], 0);
    assert!(dump.starts_with("00000000"));
    assert!(dump.contains("58 46 53 42"));
    assert!(dump.contains("|XFSB"));
}

#[test]
fn catalog_priority_order() {
    assert_eq!(
        UI_PRIORITY,
        [
            "VERSION.TXT",
            "network/apg_data",
            "mw_data",
            "viewer",
            "swdl",
            "mw_registry",
            "shef/dvr",
            "druid_data",
            "td_data",
        ]
    );
    assert!(MEDIA_NOTE.contains("p2"));
}

#[test]
fn rejects_truncated_and_unsigned_mbr() {
    assert!(MasterBootRecord::parse(&[0u8; 64]).is_err());
    assert!(MasterBootRecord::parse(&[0u8; 512]).is_err());
}

#[test]
fn cli_inspect_compact_fixture() {
    let path = write_temp("cli.img", &compact_directv_image());
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_dtv"))
        .args(["inspect", path.to_str().unwrap()])
        .output()
        .expect("run dtv inspect");
    std::fs::remove_file(&path).ok();

    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("read-only"));
    assert!(stdout.contains("XFSB"));
    assert!(stdout.contains("0x82"));
    assert!(stdout.contains("0xAB"));
    assert!(stdout.contains("VERSION.TXT"));
    assert!(stdout.contains("sb_rblocks"));
}

#[test]
fn cli_info_labels_p2_as_xfs_realtime() {
    let path = write_temp("cli-rtdev.img", &compact_directv_image_with_rtdev());
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_dtv"))
        .args(["info", path.to_str().unwrap()])
        .output()
        .expect("run dtv info");
    std::fs::remove_file(&path).ok();

    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("xfs-realtime"));
    assert!(stdout.contains("sb_rblocks"));
    assert!(stdout.contains("sb_rextents"));
    assert!(stdout.contains("rtdev"));
}

#[test]
fn cli_catalog_and_hexdump() {
    let cat = std::process::Command::new(env!("CARGO_BIN_EXE_dtv"))
        .arg("catalog")
        .output()
        .unwrap();
    assert!(cat.status.success());
    let text = String::from_utf8_lossy(&cat.stdout);
    assert!(text.contains("shef/dvr"));
    assert!(text.contains("empty placeholders"));

    let path = write_temp("hex.img", &compact_directv_image());
    let dump = std::process::Command::new(env!("CARGO_BIN_EXE_dtv"))
        .args(["hexdump", path.to_str().unwrap(), "-p", "1", "-l", "16"])
        .output()
        .unwrap();
    std::fs::remove_file(&path).ok();
    assert!(dump.status.success());
    let stdout = String::from_utf8_lossy(&dump.stdout);
    assert!(stdout.contains("58 46 53 42"));
}

#[test]
fn empty_image_is_a_clear_error() {
    let path = write_temp("empty.img", &[]);
    let err = dtvfs::ReadOnlyDisk::open(&path).unwrap_err();
    std::fs::remove_file(&path).ok();
    assert!(matches!(err, dtvfs::Error::EmptyImage(_)));
    assert!(err.to_string().contains("empty"));
}

#[test]
fn scan_finds_planted_mpeg_ts_on_p2() {
    use dtvfs::mbr::SECTOR_SIZE;
    use dtvfs::scan::{scan_range, HitKind, ScanOptions};

    let img = compact_image_with_mpeg_ts();
    let path = write_temp("ts.img", &img);
    let mut disk = dtvfs::ReadOnlyDisk::open(&path).unwrap();
    let p2 = u64::from(COMPACT_P2_LBA) * SECTOR_SIZE;
    let hits = scan_range(
        &mut disk,
        &ScanOptions {
            start: p2,
            length: 2048,
            progress: false,
            ..ScanOptions::default()
        },
    )
    .unwrap();
    std::fs::remove_file(&path).ok();
    assert!(
        hits.iter().any(|h| h.kind == HitKind::MpegTs && h.length >= 188 * 8),
        "hits={hits:?}"
    );
}

#[test]
fn extract_copies_range_and_refuses_device_output() {
    let img = compact_directv_image();
    let path = write_temp("src.img", &img);
    let dest = path.with_extension("chunk");
    let mut disk = dtvfs::ReadOnlyDisk::open(&path).unwrap();
    let n = dtvfs::extract_range(&mut disk, 0, 512, &dest, true, false).unwrap();
    assert_eq!(n, 512);
    assert_eq!(std::fs::read(&dest).unwrap().len(), 512);

    let err = dtvfs::extract_range(
        &mut disk,
        0,
        16,
        std::path::Path::new("/dev/null"),
        true,
        false,
    )
    .unwrap_err();
    assert!(matches!(err, dtvfs::Error::OutputIsDevice(_)));

    std::fs::remove_file(&path).ok();
    std::fs::remove_file(&dest).ok();
}

#[test]
fn cli_scan_and_carve_planted_ts() {
    let path = write_temp("cli-ts.img", &compact_image_with_mpeg_ts());
    let scan = std::process::Command::new(env!("CARGO_BIN_EXE_dtv"))
        .args(["scan", path.to_str().unwrap(), "-p", "2"])
        .output()
        .unwrap();
    assert!(
        scan.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&scan.stderr)
    );
    let text = String::from_utf8_lossy(&scan.stdout);
    assert!(text.contains("mpeg-ts") || text.contains("entropy"), "{text}");

    let out_dir = std::env::temp_dir().join(format!("dtvfs-carve-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out_dir);
    let carve = std::process::Command::new(env!("CARGO_BIN_EXE_dtv"))
        .args([
            "carve",
            path.to_str().unwrap(),
            "-p",
            "2",
            "-o",
            out_dir.to_str().unwrap(),
            "--force",
        ])
        .output()
        .unwrap();
    assert!(
        carve.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&carve.stderr)
    );
    let carved = String::from_utf8_lossy(&carve.stdout);
    assert!(carved.contains("carved"), "{carved}");
    std::fs::remove_file(&path).ok();
    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn cli_info_brief_and_partitions() {
    let path = write_temp("brief.img", &compact_directv_image());
    let brief = std::process::Command::new(env!("CARGO_BIN_EXE_dtv"))
        .args(["info", "--brief", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(brief.status.success());
    let stdout = String::from_utf8_lossy(&brief.stdout);
    assert!(stdout.contains("Layout:"));
    assert!(!stdout.contains("p1 hexdump"), "{stdout}");

    let parts = std::process::Command::new(env!("CARGO_BIN_EXE_dtv"))
        .args(["partitions", path.to_str().unwrap()])
        .output()
        .unwrap();
    std::fs::remove_file(&path).ok();
    assert!(parts.status.success());
    let p = String::from_utf8_lossy(&parts.stdout);
    assert!(p.contains("0x82"));
    assert!(p.contains("0xAB"));
}

#[test]
fn cli_help_mentions_safety_workflow() {
    let help = std::process::Command::new(env!("CARGO_BIN_EXE_dtv"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    let text = String::from_utf8_lossy(&help.stdout);
    assert!(text.contains("ddrescue") || text.contains("read-only"));
    assert!(text.contains("scan"));
    assert!(text.contains("carve"));
}
