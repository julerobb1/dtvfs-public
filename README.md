# dtvfs

Read-only toolkit for **DirecTV DVR** disks: a Rust library, the `dtv` CLI, and an optional `dtv-ui` desktop app.

It is for **offline** whole-disk images (or, if you must, a read-only block device) from a DVR the owner already pulled. Typical target: HR-class ~1 TB Seagate ST1000VM002-style MBR layouts.

| Piece | What it does |
| --- | --- |
| **library** (`dtvfs`) | Parse the four-slot MBR, classify swap / XFS catalog / XFS realtime / reserved, probe `XFSB` on p1, hexdump, entropy-sample, signature-scan, copy byte ranges |
| **`dtv` CLI** | `info`, `partitions`, `hexdump`, `scan`, `extract`, `carve`, `catalog`, `fixture` |
| **`dtv-ui`** | Same inspect view plus a bounded 8 MiB p2 scan. Full-disk carving is CLI-only |

**It does not decrypt recordings.** On these disks, program media sits on **p2** (the XFS realtime device for p1). That payload is usually high-entropy / content-protected. Carving can still copy MPEG-TS *structure* if the sync bytes are intact; `ffprobe` / VLC will not play scrambled video. There is no VideoGuard unwrap, no live-STB write, and no RVU / pairing spoof.

For the step-by-step recover-a-drive walkthrough, see **[docs/carving.md](docs/carving.md)**.

## Safety-first workflow

**Image the drive. Work on the image. Never let Windows initialize the disk.**

DirecTV’s MBR types (`0x82` / `0x83` / `0x83` / `0xAB`) look “unknown” to Windows. Disk Management will offer **Initialize**. Click **Cancel**. Initializing writes a new partition table and destroys the layout.

| Rule | Meaning |
| --- | --- |
| Prefer a raw image | `ddrescue` (or `dd`) to a `.img` / `.dd` on **another** disk. Keep the map file. |
| Read-only source | `dtv` opens images and devices with write access disabled. Carved files go to a normal folder, never back to the DVR. |
| No DRM unwrap | p2 is treated as opaque. High entropy ≈ encrypted. |
| No live-STB planting | Nothing is installed onto a receiver. |
| No auth spoof / RVU | No pairing, credentials, or Whole-Home impersonation. |

Linux imaging (DVR drive **unmounted**, `/dev/sdX` is the DVR — check `lsblk`):

```bash
sudo ddrescue -n /dev/sdX dvr.img dvr.map
sudo ddrescue /dev/sdX dvr.img dvr.map     # optional retries
```

Then point `dtv` at `dvr.img`, not at `/dev/sdX`.

Windows: image with a forensic imager or from WSL/Linux if you can. Opening `\\.\PhysicalDriveN` requires **Administrator**; `dtv` still opens it read-only, but Windows can wreck the disk *outside* this tool. Prefer the `.img`.

## Disk layout

Typical ~1 TB HR-class MBR (512-byte sectors), 0-based slots:

| Slot | Type | Size | Role |
| --- | --- | --- | --- |
| p0 | `0x82` | ~0.5G | Linux swap |
| **p1** | `0x83` | ~15G | XFS catalog (`XFSB` at the partition start) — names / index shells |
| **p2** | `0x83` | ~916G | **XFS realtime device (`rtdev`) for p1**, not a separate filesystem. Opaque / high-entropy extents; no unwrap |
| p3 | `0xAB` | ~130M | Small reserved slice |

`dtv info` (alias: `inspect`) reports whether the type sequence and sizes match this map, prints `sb_rblocks` / `sb_rextents`, and labels p2 as `xfs-realtime` when p2 size / 4096 equals `sb_rblocks`. **XFSB is probed on p1 only.** Recording *names* live on p1; *extent payloads* live on p2.

Other capacities exist; if the **type sequence** matches but sizes do not, `dtv` still inspects — it will say “DirecTV type sequence, non-canonical sizes.”

Layout notes: [docs/p0-p3-layout.md](docs/p0-p3-layout.md), [docs/xfs-catalog.md](docs/xfs-catalog.md). Blob-hunt TLDR: [docs/blob-hunt-notes.md](docs/blob-hunt-notes.md).

## Build

Requires **Rust 1.85+** (`rustup update stable`). Same commands on Windows (PowerShell / cmd) and Linux after [rustup](https://rustup.rs/).

CLI and library (default):

```bash
cargo build --release
cargo test
```

The CLI binary is `dtv` (`dtv.exe` on Windows):

```bash
# Linux
./target/release/dtv info /path/to/dvr.img

# Windows
.\target\release\dtv.exe info D:\images\dvr.img
```

Desktop UI (egui / eframe), feature `ui`:

```bash
cargo build --release --features ui --bin dtv-ui
cargo run --release --features ui --bin dtv-ui
```

Tiny synthetic image (MBR + `XFSB` on p1) for local experiments — **not** a real DVR:

```bash
cargo run --release -- fixture --out dtv-synth.img
cargo run --release -- fixture --rtdev --out dtv-rtdev.img
cargo run --release -- fixture --mpeg-ts --out dtv-ts.img
cargo run --release -- info dtv-rtdev.img
```

## CLI

`dtv --help` prints the safety banner and the workflow. Every command that takes an image opens it **read-only**.

```bash
dtv info dvr.img                 # full report (hexdump + catalog list)
dtv info --brief dvr.img         # layout + XFS only
dtv partitions dvr.img           # table only (alias: parts)
dtv inspect dvr.img              # alias of info

dtv hexdump dvr.img -p 1 -l 256
dtv hexdump dvr.img -p 2 --offset 0 --length 1K

dtv scan dvr.img                 # p2 entropy samples + MPEG-TS/JPEG/PNG/RIFF
dtv scan dvr.img -p 2 --max-bytes 1G
dtv scan dvr.img --all

dtv extract dvr.img -p 2 --offset 0 --length 64M -o p2-head.bin
dtv carve dvr.img -o ./carved    # write hits that look like real media

dtv catalog                      # documented p1 browse order (no disk I/O)
dtv fixture --out /tmp/dtv.img
```

Lengths and offsets accept `K`/`M`/`G`/`T` (1024-based) or `0x` hex (`--length 1.5M`, `--offset 0x1000`).

**Physical disks (last resort):**

```bash
# Linux
sudo ./target/release/dtv info --brief /dev/sdb

# Windows (elevated PowerShell)
.\target\release\dtv.exe info --brief \\.\PhysicalDrive2
```

`dtv` prints a warning when the path looks like a block device. Prefer the image.

### Checking carved files

```bash
ffprobe carved/*.ts
vlc carved/001_mpeg-ts_*.ts
```

If `ffprobe` sees `mpegts` but no real codecs, or VLC shows nothing useful, the payload is almost certainly scrambled. That is expected on HR-class p2. Details: [docs/carving.md](docs/carving.md).

## Troubleshooting

| Symptom | What to do |
| --- | --- |
| Windows Disk Management says Initialize | **Cancel.** Image the disk from Linux/WSL or a read-only imager. |
| `Access is denied` / `Permission denied` on `PhysicalDriveN` / `/dev/sdX` | Administrator on Windows; `sudo` or `disk` group on Linux. Then image so you do not need those rights. |
| `Path not found` for `\\.\PhysicalDrive2` | Elevated prompt; quote the path in PowerShell; disk numbers start at 0. |
| `invalid MBR: missing 0x55AA` | You passed a partition dump or a truncated file. Use a **whole-disk** `.img`. |
| `partition p2 is empty` | `dtv partitions IMAGE` — some images are p1-only XFS extracts. |
| Scan of 916 GiB is slow | `--max-bytes 1G` for a preview. Progress is on stderr when it is a TTY. |
| Offsets in the tens of billions | Normal. p2 starts at a high LBA. `extract -p 2 --offset 0` is relative to **p2**, not the disk. |
| Everything on p2 has entropy ~7.9 | Encrypted / random. Carving will not yield playable shows. |
| UI only scanned 8 MiB | By design. Use `dtv scan` / `dtv carve` in a terminal for the full partition. |

## Library

```rust
use dtvfs::{InspectReport, has_xfsb_magic};

let report = InspectReport::open("dvr.img")?;
assert!(report.layout.types_match);
if let Some(probe) = &report.xfs {
    assert!(probe.is_xfsb() || !has_xfsb_magic(b"NOPE"));
}
println!("{}", report.render_brief());
```

Source images are never opened for write. `extract_range` / `carve_hits` refuse destinations that look like block devices.

## Tests

`cargo test` builds compact in-memory fixtures (canonical type bytes, `XFSB` on p1, rtdev pairing, and a planted MPEG-TS run) and checks MBR parse, layout classification, scan/carve, hexdump formatting, and the CLI. No live DVR disk is required.

```bash
cargo test
cargo build --release --features ui --bin dtv-ui
```

## License

MIT.
