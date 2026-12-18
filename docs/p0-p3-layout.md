# DirecTV Disk 2 — p0–p3 forensic layout (dtvfs)

**Scope:** Read-only layout inventory for owner-decommissioned DirecTV DVR drives.  
**Note:** Host names, paths, drive serials, and STB identity from the original lab notes are redacted in this copy.  
**Not in scope:** DRM / VideoGuard key unwrap, stream decrypt, auth spoof, live-box writes, or “make it play on a PC.”  
**Audience:** Jeff (merge into `docs/`). Twin of davefs layout notes for Dish/Echostar.

Cross-ref:

- Bob’s extracted XFS dump catalog → [`xfs-catalog.md`](./xfs-catalog.md)
- Jeff’s Disk 2 blob hunt → [`blob-hunt-report.md`](./blob-hunt-report.md) · short TLDR [`blob-hunt-notes.md`](./blob-hunt-notes.md)

---

## 1. Physical disk identity

**Live probe (sample Disk 2, Windows `\\.\PhysicalDriveN`):**

| Field | Value |
|-------|-------|
| Host (inventory) | analyst workstation · live probe (`\\.\PhysicalDriveN`) |
| Model | Seagate **ST1000VM002-1ET162** |
| Serial | **SERIAL-LIVE** (redacted) |
| Capacity | 1 TB (≈ 1 000 204 886 016 bytes / 1 953 525 168 × 512 B sectors) |
| Partition style | Classic **DOS MBR** (four primary slots; no GPT observed) |
| Logical sector | 512 B |

**Drive mismatch — extract ≠ live Disk 2.** The XFS extract’s SMART / `dms_data/hardDisk.dat` (and `viewer/hdbmSMART.dat`) describe Seagate **ST1000VM002-1SD102** serial **SERIAL-EXTRACT**. Live Disk 2 is **ST1000VM002-1ET162** serial **SERIAL-LIVE**. Same MBR type-sequence / LBA class (`0x82 / 0x83 / 0x83 / 0xAB`), **different physical disks**. Treat the extract as a prior HR-class drive, not as this platter.

Related extract: `XFS/` (p1 catalog dump) — runtime tree from **p1** of the *extract* disk, not whole-disk and not necessarily this live serial.

Same type-ID / LBA profile as the published ST1000VM002-1CT1 sample used in the dtvfs scaffold (`KnownLayout::DirectvTypeSequence`).

---

## 2. MBR partition table (p0–p3)

Starts / sizes from Jeff’s live LBA table (matches scaffold `ST1000VM002-1CT1` profile). Sizes rounded for humans; sector math is authoritative.

| Slot | Type | Start LBA | Sectors (approx) | Size | Role (confirmed / observed) | dtvfs **today** | **Later** (research only) |
|------|------|-----------|------------------|------|-----------------------------|-----------------|---------------------------|
| **p0** | `0x82` | 64 | ~1 060 226 | ~0.5 GiB (~517.7 MiB) | Linux swap / empty scratch (first 1 KiB zeros) | Report type + bounds; note empty/swap | Ignore unless swap signature appears |
| **p1** | `0x83` | 1 060 296 | ~31 471 329 | ~15 GiB | **XFS v4** metadata / runtime (`XFSB`); names + index shells | Detect `XFSB`; `info` / `partitions` / `xfs-ls` (superblock + hints); hexdump; strings | Deeper XFS dir walk (AGI/inode btree); optional RO mount notes (`xfs_db -r`) |
| **p2** | `0x83` | 32 531 632 | ~1 920 715 328 | ~916 GiB | **XFS realtime device (`rtdev`) for p1** — not a separate filesystem. No FS magic at start; high-entropy opaque extents | Classify `XfsRealtime` when `sb_rblocks` matches; size + entropy note; hexdump only; **do not unwrap** | Format RE *documentation*; **no** unwrap/decrypt |
| **p3** | `0xAB` | 1 953 246 960 | ~273 105 | ~130 MiB (~133.4 MiB) | Small reserved slice; **not mostly zeros** (first nonzero at **+0x201**) | Classify small reserved; hexdump prefix | Bounded nonzero map; fdisk “Darwin boot” label is misleading |

**Signature:** type sequence `0x82 / 0x83 / 0x83 / 0xAB` → DirecTV-like layout for `dtv` / library probe.

---

## 3. How Bob’s XFS tree maps to p1

Extracted dump: `XFS/` (p1 catalog)  
Build: **`v1b5152_0x1420_d0473ba`** · ~**175.5 MB** · **2088 files** / 343 dirs.

| On-disk (p1) | In the extract | UI / dtvfs note |
|--------------|----------------|-----------------|
| XFS root runtime | Top-level dirs (`viewer/`, `mw_data/`, `network/`, `swdl/`, …) | Primary browse surface |
| Guide / APG | `network/apg_data/` (~168 MB of the dump) | Largest useful payload on this extract |
| Recording **names / index shells** | `viewer/{recording,indexfile,segments,metadata}/`, `mw_data/bbv_recordings/`, `shef/dvr/` | Structure present; **empty of media** on this dump — payloads are p2 realtime extents |
| Firmware staging | `swdl/` (mostly empty) | Point sibling `FIRMWARE REPO\*.csw` as separate Firmware browser |
| Identity | `VERSION.TXT`, `viewer/stb_info.txt`, `zipcode.txt` | About chrome |
| Reformat note | `viewer/reformat_details.txt` | Explains missing media / prior bad partition table on `/dev/sda` |

**Mapping rule:** Recording *names / index shells* live on **p1** (this XFS dump). *Extent payloads* live on **p2** as the XFS realtime volume. That split explains empty `viewer/recording|segments|indexfile` trees in extracts — the directory shells are on the metadata FS; the bytes they name are on `rtdev`. Same pattern as davefs (indexes vs large media volume).

Sibling trees (same parent, not inside XFS): `DIRECTV/` (subset), `FIRMWARE REPO/` (7× `.csw` + `bonk.pcm`). A second copy of the extract tree was a duplicate — do not deep-scan both.

---

## 4. p2 is the XFS realtime device (confirmed)

**p2 is the XFS realtime device (`rtdev`) for p1, not a separate filesystem.**

Jeff’s read-only peek of the p1 superblock (`XFSB` at LBA 1 060 296 / byte `0x205B9000`) measured:

| Field | Value | Notes |
|-------|------:|-------|
| Magic | `XFSB` | Confirmed XFS v4 |
| `blocksize` | 4096 | |
| `dblocks` | 3 933 916 | ≈ **15.007 GiB** (matches p1) |
| **`rblocks` (`sb_rblocks`)** | **240 089 416** | ≈ **915.868 GiB** |
| **`rextents` (`sb_rextents`)** | **937 849** | |

**Byte-exact size check:**

```text
p2_sectors × 512 / 4096
  = 1_920_715_328 × 512 / 4096
  = 240_089_416
  = sb_rblocks
```

`rextents=937849` also equals p2 size in MiB (`1_920_715_328 × 512 / 1 MiB ≈ 937849.3`).

No FS magic (`XFSB` / etc.) at p2 start — expected: realtime data has no superblock of its own; the controlling superblock is on p1.

### Payload character (document only)

Bounded peeks (first 64 MB plus +128 MB / +256 MB / +1 GB / +10 GB): Shannon entropy **~7.97**, no useful ASCII needles (`DIRECTV`, `MPEG`, `recording`, `swdl`). Apparent gzip / JPEG / MPEG-TS hits inside those buffers are almost certainly **false positives in random or content-protected data**. Treat p2 as **opaque / protected media extents**.

**dtvfs stance:** hexdump and size only. Research notes stay documentary. **No DRM / VideoGuard / key unwrap, no stream decrypt, no “make it play.”**

### Labeling (implemented)

`dtv info` (and the library probe / UI) prints **`sb_rblocks` / `sb_rextents`** (and rtdev size) and labels p2 **`XfsRealtime`** / `xfs-realtime` when p2 size / 4096 equals `sb_rblocks`. Payload remains **opaque** — the label is layout classification, not a decrypt path.

---

## 5. p3 is not mostly zeros

Earlier notes called p3 “mostly zeros.” Jeff’s prefix peek revises that:

| Probe | Finding |
|-------|---------|
| First nonzero | **`+0x201`** |
| First 64 KiB | Substantial non-zero structure; per-4 KiB nonzero counts 1887–4080 / 4096 |
| Entropy | ~3.9 rising to **~7.96** by +60 KiB |

Type `0xAB` is still unexplained (fdisk’s “Darwin boot” name is misleading here). Optional later work: coarse 1 MiB zero/nonzero bitmap — still read-only, still no unwrap.

The **synthetic fixture** `p3` *is* zeros (`fixtures/synthetic-directv.img`); that is CI fill, not a claim about the live 1 TB slice.

---

## 6. Fixture notes — `synthetic-directv.img`

From dtvfs scaffold (`dtv fixture` / `dtvfs::fixture`):

| Item | Value |
|------|-------|
| Path | `fixtures/synthetic-directv.img` |
| Size | **32 KiB** (64 × 512 B sectors) — not a mountable XFS |
| Types | Same sequence: `0x82, 0x83, 0x83, 0xAB` |
| p1 | Fake `XFSB` v4 superblock (`fname` `directv`, realtime fields set) + planted strings (`DIRECTV`, MPEG, `swdl`, recording/metadata, Linux 2.6.22 UPnP) |
| p2 | Deterministic high-entropy fill (LCG) — **no** FS magic (stands in for opaque `rtdev` extents) |
| p3 | Zeros (fixture only; live p3 is **not** mostly zeros — see §5) |
| Purpose | Prove MBR scan + magic/role probe in `cargo test`; regenerate via `./target/release/dtv fixture fixtures/synthetic-directv.img` |

Scaled LBAs on the fixture are compact (p0@1, p1@8, p2@32, p3@48) — **not** the real 1 TB starts. Real profile LBAs stay in code/docs as `ST1000VM002-*`.

---

## 7. Suggested README blurb (drop-in)

```text
dtvfs is a read-only userspace library/CLI for offline DirecTV DVR disks the
owner already pulled from a decommissioned receiver (DirecTV twin of davefs).
Typical 1 TB Seagate ST1000VM002 MBR layout: p0 swap (~0.5G), p1 XFS v4
(~15G runtime/config/APG + recording names/index shells), p2 XFS realtime
device / rtdev (~916G opaque extents; no unwrap), p3 ~130M reserved (0xAB;
not mostly zeros). Point dtv at a whole-disk image or an XFS partition dump;
use fixtures/synthetic-directv.img for CI. Extracted XFS trees hold indexes
and guide DBs — media extents are on p2 (rtdev), not in the dump.
Extract SMART/hardDisk.dat may name a different ST1000VM002 serial than the
live Disk 2 (same layout class, different platters).
No live-box writes, no DRM/key circumvention.
```

---

## Constraints honored

- Read-only forensic notes only  
- Owner-decommissioned drives  
- No DRM / key unwrap / decrypt procedures  
- `key_dumpstack` / `drm.log` remain catalog-name-only (see XFS catalog)
