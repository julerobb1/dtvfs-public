# Blob-hunt notes (read-only TLDR)

**Worker:** Jeff · 2026-09-08 · `analyst-workstation`  
**Mode:** Read-only forensic notes. No DRM / VideoGuard unwrap, no CSW body decrypt, no auth spoof, no live-box writes.

Long form: [`blob-hunt-report.md`](./blob-hunt-report.md) (Disk 2 + p2) · [`blob-lore.md`](./blob-lore.md) (`.csw` headers) · layout [`p0-p3-layout.md`](./p0-p3-layout.md).

---

## TLDR

1. **p2 is the XFS realtime device (`rtdev`) for p1**, not a separate filesystem.
2. Evidence: p1 `XFSB` has **`rblocks ≈ 240 089 416`** / **`rextents = 937 849`**. Check: `p2_sectors × 512 / 4096 = rblocks` exactly (`1 920 715 328 × 512 / 4096 = 240 089 416`).
3. p2 payload entropy **~7.97**; no useful needles. Treat as **opaque / protected media extents**. Document only — **no unwrap**.
4. Recording **names / index shells** on **p1**; **extent payloads** on **p2**. That is why extract `viewer/recording|segments|indexfile` trees are empty.
5. **Drive mismatch:** extract SMART / `hardDisk.dat` = **ST1000VM002-1SD102** serial **SERIAL-EXTRACT**. Live Disk 2 = **ST1000VM002-1ET162** serial **SERIAL-LIVE**. Same layout class, different disks.
6. **p3 is not mostly zeros** — first nonzero at **+0x201**.
7. dtvfs follow-up (labeling only): surface `sb_rblocks` / `sb_rextents` in `info` / `xfs-ls`; label p2 **`XfsRealtime`** (still opaque).

---

## `.csw` manufacturer lore (headers only)

Sibling tree `FIRMWARE REPO\` — 7× `image_mfr-*_mdl-*_ver-*_tar-ffff.csw` plus `bonk.pcm`. Filename `mfr` IDs match plaintext OEM strings in the container header:

| `mfr` (hex) | OEM |
|-------------|-----|
| **0x55** | Humax |
| **0x78** | Pace |
| **0x7d** | TMM (Technicolor; build tags `*_tch`) |

Two header families (first `u32BE`):

| Type | Count (this set) | Notes |
|------|------------------|-------|
| **`0x04`** | 4 | Fixed ~`0x19c` header (Humax C41, Pace C51, TMM C41) |
| **`0x05`** | 3 | Larger / multi-section (Samsung C61R2, TMM C61) |

ASCII in-header: OEM, model (`C41` / `C51` / `C61` / `C61R2`), version, build timestamp. Firmware browser = list + header parse. **Do not unwrap CSW bodies.**

---

## Constraints

- Read-only · owner-decommissioned drives  
- No decrypt, key unwrap, or auth spoof  
- p2 / CSW payloads stay opaque in the toolkit
