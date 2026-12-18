# dtvfs blob hunt report — DirecTV Disk 2 + extracts

**Worker:** Jeff (analyst workstation)  
**When:** 2026-09-08 ~17:49–17:51 CT (UTC-5)  
**Mode:** READ-ONLY. No writes to PhysicalDrive2. No DRM/VideoGuard decrypt. No planted code.  
**Sources:** `XFS/`, `...\FIRMWARE REPO\`, bounded peeks on `\\.\PhysicalDrive2`  
**Cross-ref:** [`xfs-catalog.md`](./xfs-catalog.md), [`p0-p3-layout.md`](./p0-p3-layout.md), short TLDR [`blob-hunt-notes.md`](./blob-hunt-notes.md)

---

## TLDR

1. **p1 is XFS v4 with a live realtime volume.** Superblock: `dblocks≈15.0 GiB`, **`rblocks≈915.9 GiB` / `rextents=937849`** — byte-exact match to p2 size. **p2 is the XFS realtime device (rtdev), not a separate filesystem.**
2. **p2 payload is uniformly high-entropy (~7.97)** across first 64 MB and peeks at +128 MB / +256 MB / +1 GB / +10 GB. No ASCII needles (`DIRECTV`, `MPEG`, …). Apparent gzip/JPEG/TS hits are almost certainly **false positives in random/encrypted data**. Treat as opaque media extents (likely content-protected) — **no unwrap**.
3. **XFS extract (~175 MB, 2088 files)** holds runtime/config/APG shells, **not** A/V. Largest blobs: APG `*.dbs` (preallocated / sparse-looking), IVG `vnv_flash_file*`, custom `uFNT` font caches, one SQLite ad DB, Java-serialized mw stubs.
4. **FIRMWARE REPO:** 7× `.csw` (~12–15 MB) with clear plaintext headers (OEM, model, version, build timestamp) + `bonk.pcm`. Two header families (v4 Humax/Pace/TMM vs v5 Samsung/TMM C61*). Headers only — no decrypt.
5. **Drive mismatch:** extract `hardDisk.dat` / SMART log describe **ST1000VM002-1SD102 · SERIAL-EXTRACT**; live **PhysicalDrive2** is **ST1000VM002-1ET162 · SERIAL-LIVE**. Same layout class; extract is from a **different** (prior) disk.
6. **p3 (0xAB)** is **not** all zeros: first 64 KB has substantial non-zero structure from `+0x201`. Revisit catalog “mostly zeros” claim.

---

## 1. Live disk identity & MBR

| Field | Value |
|-------|-------|
| Device | `\\.\PhysicalDrive2` |
| Model (IDENTIFY strings in MBR preamble) | `ST1000VM002-1ET162` (ASCII appears byte-reversed as `TS0100MV00-2E11T26`) |
| Serial | `SERIAL-LIVE` |
| Signature | `55 AA` @ 510 |
| Style | DOS MBR, 4 primaries |

| Slot | Type | Start LBA | Sectors | Size | Role |
|------|------|-----------|--------:|-----:|------|
| p0 | `0x82` | 64 | 1 060 226 | ~517.7 MiB | Empty at start (all-zero 1 KiB peek) — swap/scratch |
| p1 | `0x83` | 1 060 296 | 31 471 329 | ~15.0 GiB | **XFSB** runtime |
| p2 | `0x83` | 32 531 632 | 1 920 715 328 | ~916 GiB | **XFS realtime extents** (opaque payload) |
| p3 | `0xAB` | 1 953 246 960 | 273 105 | ~133.4 MiB | Small; **non-zero** in first 64 KiB |

MBR bytes `0x000–0x1BD` are non-standard (entropy ~3.4) and embed drive identity / vendor fields rather than a classic bootstrap; partition table at `0x1BE` is intact.

---

## 2. Smoking gun — p1 XFS superblock ↔ p2

Read-only peek at p1 LBA start (`byte 0x205B9000`):

| Field | Value | Notes |
|-------|------:|-------|
| Magic | `XFSB` | Confirmed |
| `blocksize` | 4096 | |
| `dblocks` | 3 933 916 | ≈ **15.007 GiB** (matches p1) |
| **`rblocks`** | **240 089 416** | ≈ **915.868 GiB** |
| **`rextents`** | **937 849** | |

Check: `p2_sectors × 512 / 4096 = 1 920 715 328 × 512 / 4096 = 240 089 416` = **`rblocks` exactly**.  
Also: `p2_sectors / 2048?` — `rextents=937849` equals p2 size in MiB (`1920715328×512/1MiB ≈ 937849.3`).

**Interpretation:** DirecTV pairs p1 (metadata XFS) with p2 as **`rtdev=` realtime volume**. Recording *names/index shells* live on p1; *extent payloads* on p2. This matches the davefs-style “indexes vs opaque media” pattern and the empty `viewer/recording|segments|indexfile` trees in the extract.

**dtvfs follow-up (done):** `dtv info` prints `sb_rblocks` / `sb_rextents` (and rtdev size) and labels p2 `XfsRealtime` when p2 size / 4096 equals `sb_rblocks`. Payload stays opaque; no decrypt.

---

## 3. p2 structure hunt (bounded)

**Scope:** first 64 MB (1 MB stride, 64 KiB samples; full 1 MB at +0), plus +128 MB, +256 MB, +1 GB, +10 GB. **Did not** scan the whole 916 GB.

| Probe | Entropy | Needles | Notes |
|-------|---------:|---------|-------|
| p2+0 (1 MB) | **7.972** | none | No FS magic; looks random/encrypted |
| MB+1…63 | 7.67–7.98 (typ. ~7.97) | none | One dip MB+33≈7.475 — still high |
| +128 MB / +256 MB | ~7.97 | none | |
| +1 GB / +10 GB | ~7.96–7.98 | none | |

**Magic scanner** reported many `gzip` `1F 8B` and rare `JPEG`/`bzip2`/`MPEG-TS` hits inside high-entropy buffers. At H≈7.97 these are **expected false positives** (2-byte gzip appears ~once per 64 KiB of random). **No** ELF / XFSB / squashfs / uImage / zip / xz at structured offsets. **No** ASCII `DIRECTV` / `MPEG` / `recording` / `swdl`.

**Hypothesis:** realtime extents hold scrambled or service-encrypted A/V (out of scope). Optionally later: document extent-size alignment vs `rextents` — still no unwrap.

---

## 4. p0 / p3 peeks

| Part | Finding |
|------|---------|
| **p0** | First 1 KiB all zeros. Consistent with unused Linux swap. |
| **p3** | First nonzero @ **`+0x201`**. Per-4 KiB nonzero counts 1887–4080/4096 over first 64 KiB; entropy 3.9→**7.96** by +60 KiB. **Not** “mostly zeros” in the prefix we sampled. Type `0xAB` remains mysterious (Darwin-boot label is misleading). |

**Follow-up:** map nonzero regions of p3 with a coarse 1 MiB zero/nonzero bitmap (still bounded); string scan those windows only.

---

## 5. XFS extract inventory

**Root:** `XFS/`  
**Totals:** 2088 files · **184 016 628 bytes** (~175.5 MiB)

### By extension (payload-bearing)

| Ext | Count | Bytes | Notes |
|-----|------:|------:|-------|
| `.dbs` | 3 | 167 772 160 | APG guide DBs (power-of-two sizes) |
| `.01` | 1 | 10 386 643 | `viewer\messages.log.01` — rotated **text** syslog |
| `(none)` | 993 | 3 250 304 | fonts, IVG, nvram, registry stubs |
| `.log` | 12 | 2 323 441 | includes APG `.log` companions |
| `.dct` | 3 | 95 034 | APG **dictionary/schema** sidecars (ASCII table names) |
| `.db` | 1 | 71 680 | SQLite `adevents.db` |
| `.dat` | 9 | 70 972 | mw/ams/dms/swdl small state |
| `.dump` | 1 | 16 384 | `mtdoops.dump` kernel oops ring |
| others | — | small | `.properties`, `.txt`, empty diagnostic stubs |

No `.bin` / `.img` / `.csw` / `.zip` / `.gz` / ELF inside this extract. Firmware lives in sibling `FIRMWARE REPO\`.

### Highest-value blobs

| Path | Size | Magic / head | Entropy (hdr) | Hypothesis |
|------|-----:|--------------|---------------|------------|
| `network\apg_data\internal\apgdb.dbs` | 64 MiB | `00…` / `FF…` bitmap-ish | ~0.9 | Preallocated APG DB; mid-file peeks @1/16/32 MiB were **all zero** on this dump |
| `network\apg_data\extgdb_internal\extdb.dbs` | 64 MiB | same | ~0.4 | Extended guide; sparse/empty body here |
| `network\apg_data\extgdb_internal\dvrdatadb.dbs` | 32 MiB | same | ~0.6 | DVR guide companion; sparse here |
| `*\*.dct` | 11–52 KiB | proprietary hdr + **ASCII schema** | ~3.9 | Table names: `UniqueId`, `Boot`, `WatchedContent`, `BiographicalInformation`, `ParentalGuidance`, … |
| `ivg_data\vnv_flash_file{0,1,2}` | 230 416 each | **`55 AA`** + slot `01/02/03` | 0.15–0.36 | IVG NVRAM image; bulk `0xFF` (erased flash) |
| `network\font_cache\ClearviewATT_*` | ~44–211 KiB | **`uFNT`** … **`TEXL`** | ~3.3–4.0 | Custom GPU font/texture cache (“ClearviewATT” Book/Bold) |
| `viewer\adreporter\adevents.db` | 71 680 | **`SQLite format 3`** | ~1.85 | Ad events DB — safe to surface in UI |
| `mw_data\apgdata.dat` | 65 535 | **`APG\x02`** | ~0.89 | APG middleware blob companion |
| `viewer\messages.log.01` | ~10 MiB | syslog text | — | Humax glue / `mxl5xx` tuner / TD RF — good for about/debug |
| `viewer\mtdoops.dump` | 16 KiB | binary + ASCII oops | ~5.1 | Kernel oops buffer (`hmx_*`, `rfmicro_*`) |
| `viewer\hdbmSMART.dat` | 4423 | ASCII SMART log | — | **Different disk**: ST1000VM002-**1SD102** · **SERIAL-EXTRACT** |
| `dms_data\hardDisk.dat` | 226 | `key=value` text | — | Same alternate serial; `diskReformats=1` in `dmsinfo.dat` |
| `ams\EventQ.dat` | 158 | small BE records | ~3.5 | AMS event queue |
| `swdl\imagedb.dat` | 143 | ASCII CSV header only | — | SWDL image index **empty of rows** |
| `mw_data\schedule` | 12 | **`AC ED 00 05`** Java ser | — | Empty/near-empty serialized schedule |
| `mw_data\agpl\hisMRVDeviceInfo` | 793 | Java `TreeMap` ser | — | Contains `uuid:DIRECTV2PC-Media-Server…RID-[redacted RID]` |
| `viewer\nvram_storage\*` | 4–4096 | mostly zeros | 0 | Placeholders (`nvswdlev`, `nvhdmi`, …) |
| `mw_data\filer` | 53 | high-entropy ASCII-ish | ~4.6 | Opaque token/password-looking — **do not display raw in UI** |
| `shef\htdocs\rvu\Icon*.jpg\|png` | 51 B | stubs | — | Not real images |

**Not found in extract:** ELF, uImage, squashfs, gzip/xz/zip containers, MPEG-TS files, recording media.

---

## 6. FIRMWARE REPO `.csw`

**Path:** `FIRMWARE REPO/`

| File | Size | Header family | OEM (ASCII) | Model | Version / date (from header) |
|------|-----:|---------------|-------------|-------|------------------------------|
| `image_mfr-55_mdl-2b_ver-10d1_tar-ffff.csw` | 13 750 400 | v4 (`00 00 00 04`) | **Humax** | **C41** | `2018:07:10-18:23:00` · ver field `0x10d1` in name |
| `image_mfr-55_mdl-2b_ver-a35_tar-ffff.csw` | 13 324 416 | v4 | Humax | C41 | `2017:08:01-17:25:35` |
| `image_mfr-55_mdl-4c_ver-1863_tar-ffff.csw` | 14 827 420 | **v5** (`00 00 00 05`) | **Samsung** | **C61R2** | `2022:10:04-14:39:37` · `0x1863` |
| `image_mfr-78_mdl-2f_ver-1263_tar-ffff.csw` | 13 115 520 | v4 | **Pace** | **C51** | `2019:09:04-14:30:33` |
| `image_mfr-7d_mdl-2b_ver-1263_tar-ffff.csw` | 12 161 152 | v4 | **TMM** | C41 | `2019:09:04-14:26:27` |
| `image_mfr-7d_mdl-35_ver-10d1_tar-ffff.csw` | 15 204 252 | v5 | TMM | **C61** | `2018:07:11-13:17:57` · `0x10d1` |
| `image_mfr-7d_mdl-35_ver-11fd_tar-ffff.csw` | 15 474 588 | v5 | TMM | C61 | `2019:06:05-16:47:01` · `0x11fd` |
| `bonk.pcm` | 37 874 | zeros @0; PCM-like @`0x1000` | — | — | UI sound sample |

**Header notes (no decrypt):**
- v4: early fields + padded OEM/model/`1.0` strings; `@0x1000` often shows repeating `10 00 02 xx` patterns (TOC/chunk table?) on Humax/TMM-C41 images; Pace C51 `@0x1000` zeros in sample.
- v5: different layout; model string near start (`C61R2` / `C61`); OEM later; version ASCII `0x….`
- Header entropy low (~1.0–1.6 over first 256 B) → **structured**, not raw ciphertext at offset 0.
- Filename pattern `mfr-XX_mdl-YY_ver-ZZZZ_tar-ffff` aligns with SWDL `imagedb.dat` column names (`MfrId,ModelId,TargetSwVersion,…`).

**dtvfs:** Firmware browser = list + header parse (OEM/model/ver/date/size). Do **not** attempt CSW body unwrap.

---

## 7. Signature scan summary

| Magic | Where found | Verdict |
|-------|-------------|---------|
| `XFSB` | p1 LBA 0 | Real — runtime FS |
| `SQLite format 3` | `adevents.db` | Real |
| `APG\x02` | `mw_data\apgdata.dat` | Real proprietary |
| `55 AA` | IVG flash files (and MBR end) | IVG image marker / MBR sig |
| `uFNT` / `TEXL` | font_cache | Real custom font |
| `AC ED 00 05` | Java serialization (`schedule`, `hisMRVDeviceInfo`) | Real |
| ELF / uImage / squashfs / xz / zip / 7z | — | **Not** in extract; not at p2 start |
| gzip / JPEG / MPEG-TS | p2 high-entropy samples only | **False positives** |
| CSW | FIRMWARE REPO | Structured proprietary container (header plaintext) |
| PNG/JPEG | shef icons | 51 B stubs only |

---

## 8. Findings table (for dtvfs wiring)

| What | Path / offset | Magic | Size | Interpretation | Follow-up |
|------|---------------|-------|-----:|----------------|-----------|
| XFS + realtime SB | p1 @ LBA 1060296 | XFSB | ~15 GiB | Metadata FS; **rtdev sized to p2** | Print `rblocks`/`rextents` in CLI; role=`XfsRealtime` for p2 |
| Opaque extents | p2 @ LBA 32531632 | none (H≈7.97) | ~916 GiB | Realtime media store; likely protected | Hexdump-only; no decrypt; optional extent-align docs |
| APG DBs | `network/apg_data/**/*.dbs` | opaque/sparse | 32–64 MiB | Guide storage; body empty on this dump | UI: size + `.dct` schema names; don’t pretreat as SQLite |
| APG dictionaries | `*.dct` | proprietary + ASCII | ~12–52 KiB | Schema for guide tables | Parse string table for UI labels |
| IVG NVRAM | `ivg_data/vnv_flash_file*` | `55 AA` | 230 KiB×3 | Flash images, mostly erased | Surface as “IVG slots”; no key parse |
| Fonts | `network/font_cache/*` | `uFNT` | ~3 MiB total | UI fonts | Optional thumbnail/ignore |
| Ad SQLite | `viewer/adreporter/adevents.db` | SQLite3 | 71 KiB | Ad reporter | Standard SQLite browser |
| CSW firmware | `FIRMWARE REPO/*.csw` | DTV CSW hdr | ~12–15 MiB×7 | OEM images Humax/Pace/TMM/Samsung | Header metadata browser |
| Syslog | `viewer/messages.log.01` | text | ~10 MiB | Boot/tuner diagnostics | Grep-friendly debug pane |
| Disk identity (extract) | `dms_data/hardDisk.dat` | text | 226 B | **SERIAL-EXTRACT / 1SD102** | Warn if ≠ live drive serial |
| Live disk | PhysicalDrive2 | MBR 82/83/83/AB | 1 TB | **SERIAL-LIVE / 1ET162** | Primary probe target |
| p3 blob | p3 +0x201… | unknown | ~133 MiB | Non-zero structured prefix | Bounded nonzero map |
| p0 | p0 +0 | zeros | ~0.5 GiB | Empty swap | Ignore |

---

## 9. Constraints honored / out of scope

- Read-only analysis only; scripts opened `PhysicalDrive2` with **Read** share.
- No CSW/body decrypt, no VideoGuard/DRM unwrap, no key material from `key_dumpstack` (empty anyway).
- No full 916 GB scan.
- `mw_data\filer` looks secret-ish — catalog as opaque; don’t echo into UI chrome.

---

## 10. Suggested next dtvfs tasks (Jeff)

1. **Confirm rtdev wiring in code/docs** — use measured `rblocks`/`rextents`; update layout doc §4 hypothesis #1 to **confirmed on this disk**.
2. **Firmware header parser** — v4 vs v5 field offsets from samples above.
3. **APG `.dct` string extractor** for guide schema chrome; keep `.dbs` as opaque blobs.
4. **p3 coarse bitmap** (1 MiB zero/nonzero) — only if still curious; low priority vs rtdev docs.
5. **UI badge:** “XFS extract disk ≠ live PhysicalDrive2 serial” when both are shown.
6. Still never: decrypt p2 extents, CSW payloads, or DRM.

---

*Raw probe outputs archived on box: `dtvfs_blob_hunt{1,2,3,4}_out.txt`.*
