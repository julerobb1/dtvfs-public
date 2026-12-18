/// Browse order for a future XFS catalog UI (p1). See `docs/xfs-catalog.md`.
pub const UI_PRIORITY: &[&str] = &[
    "VERSION.TXT",
    "network/apg_data",
    "mw_data",
    "viewer",
    "swdl",
    "mw_registry",
    "shef/dvr",
    "druid_data",
    "td_data",
];

/// One catalog path the desktop UI should surface first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogEntry {
    pub path: &'static str,
    pub note: &'static str,
}

pub fn catalog_entries() -> &'static [CatalogEntry] {
    CATALOG
}

const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        path: "VERSION.TXT",
        note: "receiver / image version banner",
    },
    CatalogEntry {
        path: "network/apg_data",
        note: "APG / guide network cache",
    },
    CatalogEntry {
        path: "mw_data",
        note: "middleware recording shells (titles, not media)",
    },
    CatalogEntry {
        path: "viewer",
        note: "viewer index / segment metadata",
    },
    CatalogEntry {
        path: "swdl",
        note: "software download payloads",
    },
    CatalogEntry {
        path: "mw_registry",
        note: "middleware registry",
    },
    CatalogEntry {
        path: "shef/dvr",
        note: "SHEF DVR control state",
    },
    CatalogEntry {
        path: "druid_data",
        note: "Druid application data",
    },
    CatalogEntry {
        path: "td_data",
        note: "TD / tuner-adjacent data",
    },
];

/// Recording directory entries on p1 are shells; transport media lives on p2 (XFS rtdev).
pub const MEDIA_NOTE: &str =
    "Recording shells on the p1 XFS catalog are empty placeholders. Program media is on p2, the XFS realtime device (rtdev) for p1. The p2 payload is opaque; this toolkit does not unwrap DRM.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_matches_docs() {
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
        assert_eq!(catalog_entries().len(), UI_PRIORITY.len());
    }
}
