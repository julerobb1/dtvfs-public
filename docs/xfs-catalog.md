# dtvfs — DirecTV XFS dump catalog (read-only inventory)

**For:** Jeff / UI wiring (DirecTV twin of davefs)  
**Scope:** Path + metadata inventory only. No DRM unwrap, no key material, no auth spoof.  
**Machine:** analyst workstation  
**Primary root:** `XFS/`  
**Inventoried:** 2026-09-08 (CT)

Layout: this tree is the **p1 XFS catalog**. **p2 is the XFS realtime device (`rtdev`) for that filesystem**, not a second FS — see [`p0-p3-layout.md`](./p0-p3-layout.md) §4 and [`blob-hunt-notes.md`](./blob-hunt-notes.md).

**Drive mismatch:** extract `dms_data/hardDisk.dat` / SMART name **ST1000VM002-1SD102** serial **SERIAL-EXTRACT**. Live Disk 2 is **ST1000VM002-1ET162** serial **SERIAL-LIVE**. Same layout class; different platters.

---

## Quick facts

| Item | Value |
|------|-------|
| Build / VERSION.TXT | `v1b5152_0x1420_d0473ba` |
| Boot version echo | `viewer\VERSION_bootup.txt` same string |
| TD git-ish stamp | `td_data\VERSION.TXT` = `d0473baa3fa5ae6bf5b72cd360d9a39b9c0760cc` |
| STB RID | `[redacted RID]` (`viewer\stb_info.txt`) |
| Zip code | `[redacted zip]` |
| cman mode | `production` |
| XFS tree size | **~175.5 MB** · **2088 files** · **343 dirs** |
| Bulk of bytes | `network\apg_data\` guide DBs (~168 MB combined) |
| Media on this XFS? | **No** — recording/index/segment shells empty |

### Sibling trees (same parent)

| Path | Role |
|------|------|
| `XFS/` | Full extracted runtime XFS (primary) |
| `DIRECTV/` | Smaller subset: `mw_registry`, `network`, `nr`, `pms_data`, `shef`, `ssh`, `swdl`, `td_data`, `watchdog` (no full `viewer` / no root `VERSION.TXT`) |
| `FIRMWARE REPO/` | **7× `.csw` firmware images** + `bonk.pcm` |

### Duplicate extract tree

A second copy of the extract (`DIRECTV`, `FIRMWARE REPO`, `XFS`) matched the primary tree at top level. Treat as a mirror; **do not deep-scan both**.

---

## 1. Top-level XFS dirs (UI labels)

| Path | Kind | Items | UI label (purpose guess) |
|------|------|------:|--------------------------|
| `ams/` | runtime | 1 | Ad Management — event queue (`EventQ.dat`) |
| `backup/` | runtime | 3 | Flash-backup snapshot of `mw_data` + `viewer` shells |
| `bob/` | runtime | 1 | Ads BoB controller payloads |
| `bsi/` | opaque/empty | 0 | BSI stub (empty) |
| `dms_data/` | runtime | 5 | Device/disk mgmt state (`.dat` files) |
| `druid_data/` | runtime | 2 | Guide/UI preferences (`druid.properties`) |
| `etc/` | runtime | 2 | System config (`cman_mode.txt`, `resolv.conf`) |
| `flag_for_backup_data_to_flash` | flag file | 0 B | Backup-to-flash flag (empty) |
| `hdisk_ivg_data/` | empty | 0 | IVG hard-disk data (empty) |
| `iFrameCache/` | empty | 0 | iFrame cache (empty) |
| `ita_data/` | runtime shell | 3 | Interactive TV apps / asset_index (dirs empty) |
| `itv_data/` | runtime | 2 | ITV cookies / var |
| `ivg_data/` | opaque | 3 | IVG NVRAM flash images (~230 KB × 3) |
| `key_dumpstack/` | **note only** | 0 | Folder exists, **empty** — do not surface key contents |
| `lib/` | runtime | 4 | Lib stubs (avahi/tftp/dhcp/pcmcia) |
| `lock` `log` `pcmcia` `run` `spool` `tmp` | placeholders | ~4 B ea | Likely former symlinks / mount points |
| `log4j.properties` | config | 3419 B | Java logging (AMS / PUSH / ADS / NETEVT) |
| `mem_fd_logs/` | empty | 0 | Memory FD logs (empty) |
| `moca/` | runtime | 1 | MoCA daemon pid |
| `mw_data/` | **high value** | 22 | Middleware data — schedule, APG blob, recording stubs |
| `mw_registry/` | **high value** | 2 | Component registry (Ucentric + DirecTV services) |
| `network/` | **high value** | 5 | Network + **APG guide databases** (largest payload) |
| `nr/` | runtime | 2 | Network-recorder events |
| `pms_data/` | runtime | 4 | Partner mgmt configs (ATT/Qwest) |
| `shef/` | **high value** | 6 | SHEF HTTP/API surface (DVR playlists, RVU icons) |
| `ssh/` | runtime | 1 | `known_hosts` only |
| `ssm_data/` | empty | 0 | SSM data (empty) |
| `swdl/` | firmware/update | 3 | Software download staging (mostly empty) |
| `syslog.conf` | config | 1414 B | Syslog routes (viewer/drm/ads/netevt) |
| `td_data/` | runtime | 3 | Tuner/driver settings + history |
| `VERSION.TXT` | **high value** | 23 B | Build identity string |
| `viewer/` | **high value** | 40 | Runtime logs + recording/metadata/index shells |
| `watchdog/` | empty | 0 | Watchdog stub (empty) |

---

## 2. High-value paths — surface first in dtvfs

**Top 10 UI-priority paths**

1. `XFS\VERSION.TXT` — build label for chrome / about  
2. `XFS\network\apg_data\` — guide DBs (`apgdb.dbs` 64 MB, extgdb ~96 MB)  
3. `XFS\mw_data\` — middleware: `apgdata.dat`, `mw.properties`, `schedule`, recording stub dirs  
4. `XFS\viewer\` — STB info, logs, recording/metadata/index **structure**  
5. `XFS\viewer\stb_info.txt` + `zipcode.txt` + `VERSION_bootup.txt` — identity strip  
6. `XFS\swdl\` — SWDL staging (`imagedb.dat`, `images\drf\`)  
7. `XFS\mw_registry\Registry\` — service component tree (Guide, RecordingService, SWDL, …)  
8. `XFS\shef\dvr\` — playlist API folders (`playList`, `getPlayList`, …) currently empty  
9. `XFS\druid_data\druid.properties` — guide/UI prefs + last SWDL date  
10. `XFS\td_data\` — tuner production settings + `history.xml`

**Also surface (secondary):**

- `viewer\recording\`, `viewer\indexfile\`, `viewer\segments\`, `viewer\metadata\` — show as “index shells (empty on this dump)”  
- `mw_data\bbv_recordings\`, `backup\` — backup/recording placeholders  
- Sibling: `FIRMWARE REPO\*.csw` — real firmware blobs (not inside XFS)  
- `dms_data\hardDisk.dat` — disk identity snippet  
- `viewer\reformat_details.txt` — explains why media may be missing (`/dev/sda` reformat / bad partition table)

---

## 3. Firmware / update vs runtime vs opaque

### Clearly firmware / update
- **`FIRMWARE REPO\`** (sibling): 7× `image_mfr-*_mdl-*_ver-*_tar-ffff.csw` (~12–15 MB each) + `bonk.pcm`  
- **`swdl\`**: update staging — `imagedb.dat` (143 B), `rafCompliant2.txt` (UTF-16 timestamp `9/18/20 8:14 PM`), `images\drf\` **empty**  
- Registry: `mw_registry\Registry\directv.SWDL\`  
- NVRAM markers: `viewer\nvram_storage\nvswdlev`, `nvswdlht`  
- `druid_data`: `dateSWLastDownloaded=10-08-2020-02:20`

### Clearly runtime
- `viewer\` logs (`messages.log`, `boot.log`, `ams.log`, `push.log`, `drm.log` name-only — do not parse DRM)  
- `mw_data\`, `druid_data\`, `dms_data\`, `td_data\`, `pms_data\`, `shef\`, `network\` (non-APG), `etc\`, `log4j.properties`, `syslog.conf`  
- `mw_registry\` service registrations  
- `ams\`, `bob\`, `nr\`, `moca\`, `itv_data\`, `ita_data\` shells

### Opaque / binary / skip-deep
- `network\apg_data\**\apgdb.dbs` (+ extgdb siblings) — large opaque guide DBs (surface path + size; don’t pretend text)  
- `ivg_data\vnv_flash_file{0,1,2}` — ~230 KB opaque flash images  
- `viewer\CHD\IVDataStore\` — present, empty  
- `viewer\nvram_storage\*` — small binary NVRAM blobs  
- **`key_dumpstack\`** — exists, **0 items**; catalog note only, **no key dump**  
- Tiny 4-byte placeholders (`lock`, `run`, `tmp`, …) — treat as symlink remnants

---

## 4. Recording indexes vs media

### Looks like recording / playlist / metadata **indexes** (structure present)
| Path | Status on this dump |
|------|---------------------|
| `viewer\recording\` | **empty** (0) |
| `viewer\indexfile\` | **empty** (0) |
| `viewer\segments\` | **empty** (0) |
| `viewer\metadata\` | `addata\`, `transcoding\` only (no program metadata files) |
| `mw_data\bbv_recordings\` | **empty** |
| `mw_data\db\`, `history\`, `remote_rec\`, `scheduled_req\`, `todo_list\` | **empty** |
| `shef\dvr\playList` (+ getPlayList*) | dirs exist, **empty** |
| `mw_data\agpl\` | tiny playlist stubs (`hplaylist0/1` 8 B) |
| `backup\viewer\indexfile|metadata` | empty shells in backup tree |
| `network\apg_data\` | **guide** databases (not user recordings) — still index-class for UI |

### Media (A/V payloads)
**Not present on this XFS extract.**  
Evidence: empty `viewer/recording|segments|indexfile` shells; `reformat_details.txt` reports `/dev/sda` reformat / invalid partition table (1 TB NTFS layout noted).

**Why the shells are empty:** recording *names / index shells* live on **p1**; *extent payloads* live on **p2**, which is the XFS **realtime device (`rtdev`)** for p1 (p1 `sb_rblocks` byte-matches p2 size). p2 has no FS magic of its own and is high-entropy / opaque — document only, **no unwrap**. Same pattern as davefs (indexes vs large media volume). Wire UI: “Indexes on p1 XFS · Media extents on p2 `rtdev` (not in this dump).”

### Guide data (largest useful payload here)
- `network\apg_data\internal\apgdb.dbs` — 64 MB  
- `network\apg_data\extgdb_internal\` — ~96 MB across 8 files  
- `mw_data\apgdata.dat` — 65535 B companion blob  

---

## 5. Notable one-level detail (swdl / shef / viewer / backup)

### `swdl/`
```
images/drf/     (empty)
imagedb.dat     143 B
rafCompliant2.txt
```

### `shef/`
```
archive/   (empty)
data/      (empty)
dvr/       GEOPlayList, getPlayList, getPlayListPrivate, playList  (all empty)
htdocs/rvu/  Icon*.jpg|png (51 B stubs)
post/, postdata/
```

### `viewer/` (selected)
**Dirs:** `adBackup`, `adreporter`, `CHD`, `diagnostic775`, `indexfile`, `metadata`, `nvram_storage`, `recording`, `segments`, `wvbmanager`, `secure`  
**Useful text:** `stb_info.txt`, `VERSION_bootup.txt`, `zipcode.txt`, `reformat_details.txt`, `NvramFSErrorCounter.txt`  
**Logs (names only for UI):** `messages.log`, `boot.log`, `ams.log`, `push.log`, `booking.log.20200918`, `disk_errors*.log`, `netevt.log`, `drm.log`  
**adreporter:** `adevents.db` (71 KB)

### `backup/`
```
lock/
mw_data/{ad,bbv_recordings,gvh}/
viewer/{indexfile,metadata}/
```
Mirror shells for flash backup — empty of media.

---

## 6. FIRMWARE REPO (sibling — label as Firmware)

| File | Size |
|------|-----:|
| `image_mfr-55_mdl-2b_ver-10d1_tar-ffff.csw` | 13.1 MB |
| `image_mfr-55_mdl-2b_ver-a35_tar-ffff.csw` | 12.7 MB |
| `image_mfr-55_mdl-4c_ver-1863_tar-ffff.csw` | 14.1 MB |
| `image_mfr-78_mdl-2f_ver-1263_tar-ffff.csw` | 12.5 MB |
| `image_mfr-7d_mdl-2b_ver-1263_tar-ffff.csw` | 11.6 MB |
| `image_mfr-7d_mdl-35_ver-10d1_tar-ffff.csw` | 14.5 MB |
| `image_mfr-7d_mdl-35_ver-11fd_tar-ffff.csw` | 14.8 MB |
| `bonk.pcm` | 37 KB |

UI: separate “Firmware (.csw)” browser, not mixed into XFS runtime tree.

---

## 7. Suggested dtvfs nav chrome

```
DirecTV XFS
├── About          → VERSION.TXT, stb_info, zipcode, td VERSION
├── Guide (APG)    → network/apg_data (+ mw_data/apgdata.dat)
├── Middleware     → mw_data, mw_registry
├── Recordings*    → viewer/{recording,indexfile,segments,metadata}  [*empty shells]
├── SHEF / DVR API → shef/dvr
├── SWDL           → swdl
├── Tuner / TD     → td_data
├── Device / DMS   → dms_data, druid_data
├── Logs           → viewer/*.log (read-only text)
├── Firmware       → ../FIRMWARE REPO/*.csw
└── (hidden)       → key_dumpstack  [exists, empty — omit or lock]
```

\* Badge: “No media in dump — extents on p2 XFS rtdev (opaque)”

---

## Inventory notes / constraints honored

- Read-only listing + small text reads only  
- `key_dumpstack` noted as present/empty — **no key material dumped**  
- `drm.log` listed by name only  
- I: confirmed duplicate at top level — not deep-scanned  
- Counts: **2088 files / 343 dirs / ~175.5 MB** under XFS  

