# DirecTV blob/lore pass (read-only) — complement to Jeff Disk 2 hunt

**Machine:** analyst workstation  
**Scope:** firmware repo + XFS swdl / mw_data / apg_data / viewer. No DRM, no key unwrap, no p2 decrypt. Disk 2 / p2: Jeff confirmed p2 is the XFS `rtdev` — see [`blob-hunt-notes.md`](./blob-hunt-notes.md) and [`p0-p3-layout.md`](./p0-p3-layout.md) §4.  
**Date:** 2026-09-08 (America/Chicago)

---

## Executive summary (for Jeff)

| Item | Result |
|------|--------|
| **.csw count** | **7** (+ `bonk.pcm`) |
| **Magic / header families** | Two CSW container flavors: **type `0x04`** (fixed ~0x19c hdr) and **type `0x05`** (multi-section / larger hdr). ASCII mfr/model/ver/date in header. |
| **swdl emptiness** | **Nearly empty** — no staged images under `images/` / `images/drf/`; only CSV header `imagedb.dat` (143 B) + UTF-16BE timestamp `rafCompliant2.txt` (86 B). |
| **Top largest blobs outside apg_data** | 7× `.csw` ~12–15 MB; viewer `messages.log.01` ~10.4 MB; `messages.log` ~2.2 MB; `mw_data/apgdata.dat` 65535 B (`APG\x02`); `adevents.db` 71 KB (SQLite). |
| **Firmware vs config vs opaque** | **Firmware:** `.csw` set (clear mfr/mdl/ver lore). **Config/text:** `*.properties`, viewer VERSION/stb/zip/reformat, swdl CSV header. **Java-serialized middleware:** `aced 0005` blobs in mw_data. **Guide DBs (opaque pages):** apg `*.dbs` 32–64 MB. **Empty shells:** viewer `recording`/`indexfile`/`segments`; most mw_data subdirs; swdl image dirs. |
| **Second firmware copy** | Not reached this pass (alternate drive letter blocked). Treat as unchecked vs the primary `.csw` set. |

**STB identity crumbs (viewer):** `RID:[redacted RID]`, boot `v1b5152_0x1420_d0473ba`, zip `[redacted zip]`, reformat note on `/dev/sda` NTFS 1 TB.

---

## 1. FIRMWARE REPO (`extract-tree/FIRMWARE REPO`)

### 1.1 Inventory

| File | Size (bytes) |
|------|-------------|
| `image_mfr-55_mdl-2b_ver-10d1_tar-ffff.csw` | 13,750,400 |
| `image_mfr-55_mdl-2b_ver-a35_tar-ffff.csw` | 13,324,416 |
| `image_mfr-55_mdl-4c_ver-1863_tar-ffff.csw` | 14,827,420 |
| `image_mfr-78_mdl-2f_ver-1263_tar-ffff.csw` | 13,115,520 |
| `image_mfr-7d_mdl-2b_ver-1263_tar-ffff.csw` | 12,161,152 |
| `image_mfr-7d_mdl-35_ver-10d1_tar-ffff.csw` | 15,204,252 |
| `image_mfr-7d_mdl-35_ver-11fd_tar-ffff.csw` | 15,474,588 |
| `bonk.pcm` | 37,874 |

**Count: 7 `.csw`.**

### 1.2 Filename decode scheme

Pattern: `image_mfr-{mfr}_mdl-{mdl}_ver-{ver}_tar-ffff.csw`

| Token | Meaning (from name ⊕ header cross-check) |
|-------|------------------------------------------|
| `mfr` | Manufacturer ID (hex). **0x55 → Humax**, **0x78 → Pace**, **0x7d → TMM** (Technicolor; build tags `*_tch`). |
| `mdl` | Model ID (hex). **0x2b → C41**, **0x2f → C51**, **0x35 → C61**, **0x4c → C61R2**. |
| `ver` | Software version (hex), matches header `0x….` string and/or embedded u16. |
| `tar-ffff` | Target wildcard / “all targets” (ffff). |

### 1.3 Per-image lore table

| Filename decode | Header type | Date stamp | Mfr string | Model / product | Build / tag | Ver string |
|-----------------|-------------|------------|------------|-----------------|-------------|------------|
| mfr=55 Humax, mdl=2b C41, ver=10d1 | **0x04** hdr=0x19c | 2018:07:10-18:23:00 | Humax | C41 | `c41x_v1b0004_hum` | 0x10d1 |
| mfr=55 Humax, mdl=2b C41, ver=a35 | **0x04** | 2017:08:01-17:25:35 | Humax | C41 | `R7_41_msbb` | 0xa35 |
| mfr=55 Humax, mdl=4c C61R2, ver=1863 | **0x05** | 2022:10:04-14:39:37 | Samsung (+Humax in trailer slots) | **C61R2** | `PI25_R53_V3` | 0x1863 |
| mfr=78 Pace, mdl=2f C51, ver=1263 | **0x04** | 2019:09:04-14:30:33 | Pace | C51 | `c51_v1b0002_pac` | 0x1263 |
| mfr=7d TMM, mdl=2b C41, ver=1263 | **0x04** | 2019:09:04-14:26:27 | TMM | C41 | `c41x_v1b0005_tch` | 0x1263 |
| mfr=7d TMM, mdl=35 C61, ver=10d1 | **0x05** | 2018:07:11-13:17:57 | TMM (+Pace/Humax slots) | **C61** | `R53_21-130-g05504a5ec` | 0x10d1 |
| mfr=7d TMM, mdl=35 C61, ver=11fd | **0x05** | 2019:06:05-16:47:01 | TMM (+Pace/Humax slots) | **C61** | `R53_21-130-g05504a5ec` | 0x11fd |

### 1.4 Header magic / layout notes

**Family A — `u32BE[0] = 0x00000004`** (4 of 7 images):

```
0000: 00 00 00 04 | 00 00 01 9c | <size-ish> | ...
      type=4        hdr_len≈0x19c
```

Typical ASCII field map (first ~0x160):

- ~0x14: build datetime `YYYY:MM:DD-HH:MM:SS`
- ~0x54: manufacturer (`Humax` / `Pace` / `TMM`)
- ~0x94: model short (`C41` / `C51`)
- ~0xd4: `"1.0"`
- ~0x114: build tag (`c41x_v1b0004_hum`, `c51_v1b0002_pac`, …)
- ~0x154: version as ASCII hex (`0x10d1`, …)

Example first 64 B (`…ver-10d1…`):

```
0000: 00 00 00 04 00 00 01 9c 00 d1 d0 80 00 00 10 00
0010: 00 04 ea 74 32 30 31 38 3a 30 37 3a 31 30 2d 31  → …t2018:07:10-1…
```

**Family B — `u32BE[0] = 0x00000005`** (3 of 7: C61 / C61R2):

```
0000: 00 00 00 05 | <large length fields…> | product ASCII @ ~0x1c (C61 / C61R2)
```

- ~0x5c: datetime  
- ~0x9c: `0xvvvv` version string  
- ~0xe4: primary mfr (`TMM` / `Samsung`)  
- Later slots still list Humax/Pace + shared R53 git-ish tag on C61 images  

`u32BE[6]` on type-5 looks like section/image count (**2** on C61R2, **3** on C61).

**Classification:** clear **firmware image containers** (not config). Payload after header not dissected (no unwrap).

### 1.5 `bonk.pcm`

- Size 37,874. First ~2190 bytes **zeros**; then 16-bit-looking sample pattern (`ff ff` / `00 00`) — UI/alert PCM, **not** firmware. No useful ASCII magic in first 4K (noise fragments only).

---

## 2. `XFS\swdl\` — software download staging

| Path | Size | Note |
|------|------|------|
| `imagedb.dat` | 143 | **CSV header only** — columns: IsClient, MfrId, ModelId, TargetSwVersion, State, SwVersion, FilePath, ImageType, … **No image rows.** |
| `rafCompliant2.txt` | 86 | UTF-16**BE** text: `9/18/20 8:14 PM Coordinated Universal Time` |
| `images/` | dir | **empty of files** |
| `images/drf/` | dir | **empty of files** |

**Verdict: swdl is empty of firmware blobs** — download DB never populated / images stripped. Matches “repo holds the `.csw` set; live XFS swdl does not.”

---

## 3. `XFS\mw_data\` — middleware data

### 3.1 File list (all non-dir)

| Path | Size | Class |
|------|------|-------|
| `apgdata.dat` | **65535** | Opaque APG cache — magic **`APG\x02`** |
| `agpl/hisMRVDeviceInfo` | 793 | Java serialization (`ac ed 00 05`) — MRV device history |
| `mw.properties` | 228 | **Config text** (CC708, CCS, ad counters, …) |
| `DHN.properties` | 110 | **Config text** (PHY/rate thresholds) |
| `rf4cerc/slotDataConf` | 105 | Java ser — `com.directv.plugins.rf4cerc…SlotData` |
| `client/client_db_entries` | 55 | Java ser — mostly `null` lines |
| `filer` | 53 | Opaque ASCII-ish garbage string (not properties) |
| `schedule` | 12 | Java ser stub (`ac ed 00 05`…) |
| `agpl/hplaylist0`, `hplaylist1` | 8 each | `55 55 55 55 00 00 00 00` |
| `filerb` | 8 | `ff`×8 |
| `agpl/agpl`, `agpl/uids3` | 0 | empty |

### 3.2 Empty directories (no files)

`ad`, `bbv_recordings`, `clientItvAppVideo`, `db`, `findByHistory`, `gvh`, `history`, `purHistory`, `remote_rec`, `scheduled_req`, `temp`, `todo_list`, `transcodings`

### 3.3 Size / type notes

- **Largest mw blob:** `apgdata.dat` (64 KiB−1). Header:

```
0000: 41 50 47 02 00 00 00 0c …   → "APG" + 0x02
```

  Treat as **guide/APG side-cache**, not firmware.

- **`.properties`:** plain config (small).
- **Most other non-empty files:** **Java ObjectOutputStream** (`aced 0005`) — middleware state, not firmware.
- `hisMRVDeviceInfo` lore: `uuid:DIRECTV2PC-Media-Server1_0-RID-[redacted RID]`, IPs `[redacted LAN IP]` / `[redacted link-local IP]`, name `[redacted STB name]`, timestamps **2020-09-18** — aligns with `rafCompliant2` / booking log date.

---

## 4. `XFS\network\apg_data\` — guide DBs (sizes only)

| File | Size |
|------|------|
| `internal/apgdb.dbs` | **67,108,864** (64 MiB) |
| `extgdb_internal/extdb.dbs` | **67,108,864** (64 MiB) |
| `extgdb_internal/dvrdatadb.dbs` | **33,554,432** (32 MiB) |
| `internal/apgdb.log` | 69,632 |
| `internal/apgdb.dct` | 52,440 |
| `extgdb_internal/dvrdatadb.log` | 45,056 |
| `extgdb_internal/dvrdatadb.dct` | 30,861 |
| `extgdb_internal/extdb.log` | 28,672 |
| `extgdb_internal/extdb.dct` | 11,733 |
| `*/apgdb.txt`, `extdb.txt`, `dvrdatadb.txt` | 55 each |

**Schema crumbs (from `.txt` sidecars):**

| DB | Schema version | Page size | Cache page size |
|----|----------------|-----------|-----------------|
| apgdb | 5101 | 128 | 4096 |
| extdb | 4001 | 128 | 4096 |
| dvrdatadb | 1202 | 128 | 4096 |

`.dbs` head of `apgdb.dbs` is **0x00 then 0xFF fill** (preallocated / page store) — **opaque guide DB pages**, not firmware.

**Empty dirs:** `extgdb_objs_go_hd`, `objs_ho_hd.5f651565`, `internal/GOTable`.

---

## 5. `XFS\viewer\` — emptiness vs non-empty

### 5.1 Recording / index / segment shells — **EMPTY**

| Dir | Status |
|-----|--------|
| `viewer/recording` | **empty** (no files) |
| `viewer/indexfile` | **empty** |
| `viewer/segments` | **empty** |
| `viewer/diagnostic775` | **empty** |
| `viewer/adBackup` | **empty** |
| `viewer/metadata/addata`, `metadata/transcoding` | empty dirs |
| `viewer/CHD/IVDataStore` | empty dir |

→ Recording/index/segment **shells present, content gone** (wiped, never used on this extract, or live on another volume Jeff may see on Disk 2).

### 5.2 Non-empty files (notable)

| File | Size | Class |
|------|------|-------|
| `messages.log.01` | 10,386,643 | log |
| `messages.log` | 2,172,390 | log |
| `adreporter/adevents.db` | 71,680 | **SQLite** (`SQLite format 3`) |
| `watchdog_deadlock_stack_trace_startup` | 66,216 | crash/stack dump |
| `mtdoops.dump` | 16,384 | kernel oops dump |
| `netevt.log`, `ams.log`, `ads_event.log`, disk_errors* | small | logs |
| `hdbmSMART.dat` / `smart.dat` | 4423 / 306 | SMART blobs |
| `nvram_storage/nv*` | 4–4096 | nvram stubs (`nvhdmi` 4096 largest) |
| `VERSION_bootup.txt` | 23 | `v1b5152_0x1420_d0473ba` |
| `stb_info.txt` | 17 | `RID:[redacted RID]` |
| `zipcode.txt` | 6 | `[redacted zip]` |
| `reformat_details.txt` | 359 | system reformat / NTFS 1 TB `/dev/sda` |

### 5.3 Empty zero-byte files

`boot.log`, `cron`, `drm.log`, `maillog`, `push.log`, `rebooting_from_idle`, `secure`, `spooler`, `ulimit.txt`, `ulimit.txt.prevboot`, `wtmp`, `wvbmanager/WVBList`

---

## 6. Second firmware copy (names-only)

**Not completed.** Attempts to list a duplicate `FIRMWARE REPO` on another volume were blocked in-session. **No name delta vs the primary set is available here.**

---

## 7. Classification cheat-sheet

| Kind | Where |
|------|--------|
| **Firmware images** | `FIRMWARE REPO/*.csw` (7) — typed headers, mfr/mdl/ver lore |
| **UI audio** | `bonk.pcm` |
| **Config (text)** | `mw.properties`, `DHN.properties`, viewer VERSION/stb/zip/reformat, swdl CSV header |
| **Java middleware state** | mw_data `aced` blobs (schedule, SlotData, MRV, client_db) |
| **APG/guide opaque** | `mw_data/apgdata.dat` (`APG\x02`); `apg_data/**/*.dbs` 32–64 MB |
| **SQLite / logs / dumps** | viewer `adevents.db`, messages.log*, mtdoops, watchdog |
| **Empty shells** | swdl `images`/`drf`; viewer recording/index/segments; most mw_data feature dirs |

---

## 8. Return metrics (requested)

- **`.csw` count:** 7  
- **Magic found:** CSW type **0x04** / **0x05**; ASCII Humax/Pace/TMM/Samsung, C41/C51/C61/C61R2; `APG\x02`; Java `aced 0005`; SQLite `SQLite format 3`  
- **swdl emptiness:** yes — **no image payloads**, header-only DB  
- **Top largest outside apg_data:** `.csw` set (~12–15 MB each) ≫ `messages.log.01` (~10.4 MB) ≫ `messages.log` (~2.2 MB) ≫ `apgdata.dat` (64K) / `adevents.db` (70K)  
- **Firmware vs config vs opaque:** as §7  

*Read-only pass complete. No DRM / unwrap / p2 work performed.*
