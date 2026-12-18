# Carving guide — recover what you can from a DirecTV DVR disk

This is the practical walkthrough for someone who has a DirecTV HR-class DVR hard drive (or a raw image of one) and wants to **inspect the layout and copy off anything that is actually recoverable**.

**Read this first:** `dtvfs` will **not** decrypt DirecTV recordings. On typical HR-class disks the program media lives on **p2**, the XFS realtime device (`rtdev`) for the p1 catalog. That payload is usually **high-entropy / content-protected**. Signature carving can still find MPEG-TS *structure*, but `ffprobe` / VLC will not play scrambled video. There is no DRM / VideoGuard unwrap in this toolkit, by design.

What you *can* do:

1. Image the drive safely (never let Windows initialize it).
2. Confirm it is a DirecTV four-slot MBR (`0x82 / 0x83 / 0x83 / 0xAB`).
3. Read the **p1** XFS catalog (names, guide DBs, logs) — on Linux, via a read-only loop mount.
4. Scan **p2** for media signatures and copy byte ranges that look real.
5. Check output with `ffprobe` or VLC; treat high-entropy hits as encrypted.

---

## 0. Safety (do this before anything else)

Work from a **read-only raw image** whenever you can. The original DVR platter should be touched as little as possible.

| Do | Do not |
| --- | --- |
| Image with `ddrescue` (or `dd if=… of=… conv=noerror,sync` if `ddrescue` is unavailable) onto a **different** disk | Plug the DVR drive into Windows and click **Initialize**, **GPT**, or **Format** in Disk Management |
| Open the `.img` / `.dd` with `dtv` | Write recovered files back onto the DVR drive |
| Use Administrator / root only to image or to open `\\.\PhysicalDriveN` / `/dev/sdX` read-only | Run disk repair, `chkdsk`, or “initialize unknown disk” |
| Keep a `ddrescue` map file so you can resume a bad drive | Assume p2 “MPEG-TS hits” are playable |

Windows is the dangerous part: an unrecognized MBR (Linux types `0x82`/`0x83` plus `0xAB`) often pops **Initialize Disk**. **Cancel.** Initializing writes a new partition table and destroys the DirecTV layout.

### Image on Linux

Identify the disk (`lsblk`, `sudo fdisk -l`). Then, with the DVR drive **unmounted**:

```bash
sudo ddrescue -n /dev/sdX dvr.img dvr.map    # first pass, no retries
sudo ddrescue /dev/sdX dvr.img dvr.map       # optional retry of bad spots
ls -lh dvr.img
```

`-n` skips slow retries on the first pass so you get a usable image quickly.

### Image on Windows

Prefer Linux/WSL or a boot USB for imaging. If you must image on Windows:

1. Connect the drive. If Disk Management asks to initialize, **Cancel**.
2. Note the disk number in Disk Management (e.g. Disk 2 → `\\.\PhysicalDrive2`).
3. Use a read-only imager (FTK Imager, `dd` for Windows, or `ddrescue` in WSL **if** WSL can see the disk). Save a raw `.img` / `.dd` to another drive.

You *can* point `dtv` at `\\.\PhysicalDriveN` (Administrator, read-only). Prefer the image.

---

## 1. Build `dtv`

Requires **Rust 1.85+** (`rustup update stable`).

```bash
git clone https://github.com/julerobb1/dtvfs-public.git
cd dtvfs-public
cargo build --release
cargo test
```

Binaries:

- `target/release/dtv` — CLI (default)
- `target/release/dtv-ui` — optional desktop UI (`cargo build --release --features ui --bin dtv-ui`)

On Windows, use the same commands from `cmd` or PowerShell after installing Rust from https://rustup.rs/.

Smoke-test without a real DVR:

```bash
cargo run --release -- fixture --out dtv-synth.img
cargo run --release -- info dtv-synth.img
cargo run --release -- fixture --mpeg-ts --out dtv-ts.img
cargo run --release -- scan dtv-ts.img -p 2
```

---

## 2. Inspect the image

```bash
# Linux
./target/release/dtv info dvr.img
./target/release/dtv info --brief dvr.img
./target/release/dtv partitions dvr.img

# Windows (PowerShell, image)
.\target\release\dtv.exe info D:\images\dvr.img

# Windows physical disk — Administrator — last resort
.\target\release\dtv.exe info \\.\PhysicalDrive2
```

`info` (alias `inspect`) prints:

- Safety banner and a **block-device warning** if you pointed at `/dev/sdX` or `\\.\PhysicalDriveN`
- Image size
- Four MBR slots: type, role, LBA, size
- p1 `XFSB` superblock (`sb_rblocks` / `sb_rextents`) and whether p2 is labeled `xfs-realtime`

Typical ~1 TB HR-class map:

| Slot | Type | Size | Role |
| --- | --- | --- | --- |
| p0 | `0x82` | ~0.5G | Linux swap |
| p1 | `0x83` | ~15G | XFS catalog (`XFSB`) — names / index shells |
| p2 | `0x83` | ~916G | XFS realtime device for p1 — **opaque media extents** |
| p3 | `0xAB` | ~130M | Small reserved slice |

If types match but sizes differ, you still have a DirecTV-like disk; proceed, but do not assume the 1 TB sample LBAs.

Hexdump the start of p1 (should show `XFSB`):

```bash
./target/release/dtv hexdump dvr.img -p 1 --length 256
```

Offsets and lengths accept `K`/`M`/`G` (binary) or `0x…` hex. Hexdump is capped at 16 MiB; for a large window use `extract`.

---

## 3. Catalog on p1 (names, not video)

Recording **titles / index shells** live on p1. The video bytes they name live on p2.

`dtv catalog` only prints the documented browse order (VERSION.TXT, APG, `mw_data`, …). It does not walk the live XFS tree yet.

To **copy the p1 filesystem** on Linux (read-only), use the start offset from `dtv info` (Start LBA × 512):

```bash
# Example: p1 starts at LBA 1060296 → offset 1060296*512 = 542871552
mkdir -p /mnt/dtv-p1
sudo mount -o loop,ro,offset=542871552,norecovery dvr.img /mnt/dtv-p1
ls /mnt/dtv-p1
cp -a /mnt/dtv-p1 ~/dtv-p1-copy
sudo umount /mnt/dtv-p1
```

`norecovery` matters: the XFS log may be dirty because the receiver was not unmounted cleanly.

**Windows:** there is no in-box XFS driver. Copy p1 as a raw range and mount it in WSL, or use a Linux live USB.

```bash
./target/release/dtv extract dvr.img -p 1 --offset 0 --length 15G -o p1.xfs --force
```

Useful things on p1 (when present): `VERSION.TXT`, `viewer/` logs, `network/apg_data/` guide DBs, empty `viewer/recording|segments|indexfile` shells. Firmware `.csw` files, if you have them, usually sit in a **sibling folder from a prior extract**, not on p2.

---

## 4. Scan p2 (entropy + signatures)

```bash
# Sample entropy + signature scan of p2 (the default partition)
./target/release/dtv scan dvr.img

# First 1 GiB only (faster preview on a 1 TB disk)
./target/release/dtv scan dvr.img -p 2 --max-bytes 1G

# Every partition
./target/release/dtv scan dvr.img --all
```

A long scan of ~916 GiB can take a long time. Progress goes to **stderr** (percent, bytes, speed, ETA) when stderr is a TTY.

Read the **median entropy** line first:

- **H ≥ 7.5** — looks encrypted or random. Playable files are unlikely.
- **H ~ 6–7.5** — mixed; carving might still find islands.
- **H low** — structured data; carving is worth it.

Signature kinds: `mpeg-ts`, `mpeg-ps`, `jpeg`, `png`, `riff`. Hits tagged `skip` are almost certainly false positives in random data (typical for 2-byte JPEG markers inside ciphertext). MPEG-TS hits with high entropy are labeled `ts-scrambled?` — the packet sync is real-looking, the payload probably is not playable.

---

## 5. Carve / extract

Copy a known range (for example the first 64 MiB of p2 for a hex editor):

```bash
./target/release/dtv extract dvr.img -p 2 --offset 0 --length 64M -o p2-head.bin
```

Carve signature hits that pass the heuristics (MPEG-TS runs; JPEG/PNG/RIFF only if they are large enough and not high-entropy):

```bash
mkdir -p carved
./target/release/dtv carve dvr.img -o carved
# optional: include high-entropy still-image hits (usually junk)
./target/release/dtv carve dvr.img -o carved --include-high-entropy --force
```

Output files look like `001_mpeg-ts_0x….ts`. **`carve` never writes to the source disk.** It refuses paths that look like `/dev/sdX` or `\\.\PhysicalDriveN`.

---

## 6. Check output

```bash
# Linux / macOS / WSL
ffprobe carved/*.ts
ffprobe -hide_banner -show_format -show_streams carved/001_mpeg-ts_*.ts

# Play (will fail or show snow if scrambled)
vlc carved/001_mpeg-ts_*.ts
```

On Windows, install FFmpeg and VLC the usual way, then:

```text
ffprobe carved\001_mpeg-ts_….ts
```

Interpretation:

| Result | Meaning |
| --- | --- |
| `ffprobe` says `mpegts` with real audio/video codecs | You likely have an unencrypted (or only lightly framed) stream — keep it |
| `mpegts` but no codecs / “invalid data” / entropy was ~7.9 | Scrambled or false-positive TS; this toolkit cannot unwrap it |
| JPEG/PNG opens in an image viewer | Real still (rare on p2; more likely from a false magic) |
| Empty `carved/` directory | Expected on many HR-class disks |

---

## 7. Troubleshooting

**`Access is denied` / `Permission denied` on a physical disk**  
Windows: run an **elevated** prompt. Linux: `sudo` or add your user to the `disk` group. Prefer imaging so you do not need those rights later.

**`Path not found` for `\\.\PhysicalDrive2`**  
Use that exact prefix from an elevated prompt. Disk numbers start at 0. Confirm in Disk Management. PowerShell may need `"\\.\PhysicalDrive2"`.

**`invalid MBR: missing 0x55AA`**  
You probably pointed `dtv` at a **partition dump** (p1 XFS only) or a truncated file, not a whole-disk image. Use the parent `.img`.

**Image size is 0 or “unknown”**  
Fixed for most block devices via `seek(End)`. If it is still unknown, `dtv` can still read the MBR and partitions from the table; scanning uses the MBR sizes.

**Scan finds MPEG-TS everywhere on p2**  
Unlikely with the 8-packet + header check. If it happens, look at entropy: H≈7.9 means “do not bother playing.”

**Offsets look huge**  
p2 on a 1 TB sample starts around LBA 32 531 632 → byte offset `0x3E0000000`. That is normal. `dtv extract -p 2 --offset 0` is relative to the **partition start**, not the disk.

**Encrypted vs unencrypted**  
DirecTV satellite recordings are typically protected. Home-video style files are not what this disk stores. Do not expect iTunes-style MP4s on p2.

**UI vs CLI**  
`dtv-ui` inspects and can run a **bounded 8 MiB** p2 scan. Full-disk `scan` / `carve` is CLI-only so progress and long I/O stay in a terminal.

**Need more layout lore**  
[p0-p3-layout.md](./p0-p3-layout.md), [xfs-catalog.md](./xfs-catalog.md), [blob-hunt-notes.md](./blob-hunt-notes.md). Those notes are from a sample HR-class 1 TB Seagate ST1000VM002 layout — your LBAs may differ.

---

## What this toolkit will never do

- Decrypt VideoGuard / DRM / recording keys
- Install firmware or “recovered” images onto a live set-top box
- Spoof pairing, Whole-Home, or RVU
- Write to the source image or device
