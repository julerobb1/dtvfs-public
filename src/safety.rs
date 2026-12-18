/// Printed by the CLI and shown in the desktop UI.
pub const SAFETY_NOTICE: &str = "\
dtvfs is a read-only inspection and carving toolkit.
It never writes to the source disk or image.
It does not unwrap DRM or decrypt recordings.
It does not plant files or firmware on a live set-top box.
It does not spoof authentication, pairing, or RVU / whole-home protocols.";

pub const SAFETY_BULLETS: &[&str] = &[
    "Work on a raw image (ddrescue / .img / .dd), not the live DVR drive, whenever you can.",
    "Read-only: images and devices are opened without write access. Output files go elsewhere.",
    "Windows: never click Initialize / format in Disk Management — that destroys the DVR layout.",
    "No DRM unwrap: p2 is the XFS rtdev for p1; HR-class recordings are typically encrypted.",
    "No live-STB planting: nothing is installed onto a receiver.",
    "No auth spoof / RVU: no pairing, credentials, or whole-home impersonation.",
];

pub const IMAGE_FIRST: &str = "\
Safety-first workflow:
  1. Do not let Windows initialize or format the DVR disk.
  2. Image it read-only (ddrescue recommended) to a .img / .dd on another drive.
  3. Point dtv at the image — not at the original platter.
  4. dtv info IMAGE           # layout, XFSB, p2 rtdev pairing
  5. dtv scan IMAGE           # entropy + MPEG-TS / JPEG / PNG signatures
  6. dtv carve IMAGE -o out   # extract hits that look like real media
  7. Check output with ffprobe / VLC. High-entropy p2 data usually will not play.";
