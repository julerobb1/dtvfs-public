use dtvfs::catalog::catalog_entries;
use dtvfs::device::device_warning;
use dtvfs::disk::{format_bytes, ReadOnlyDisk};
use dtvfs::extract::default_scan_options;
use dtvfs::inspect::InspectReport;
use dtvfs::safety::{SAFETY_BULLETS, SAFETY_NOTICE};
use dtvfs::scan::{
    entropy_verdict, median_entropy, sample_entropy, scan_range,
};
use dtvfs::xfs::XfsProbe;
use dtvfs::{MEDIA_NOTE, UI_PRIORITY};
use eframe::egui::{self, Color32, FontId, RichText, TextEdit, TextStyle};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 760.0])
            .with_title("dtvfs — read-only DirecTV DVR inspector"),
        ..Default::default()
    };
    eframe::run_native(
        "dtvfs",
        options,
        Box::new(|cc| Ok(Box::new(DtvUi::new(cc)))),
    )
}

struct DtvUi {
    path: String,
    status: String,
    report: Option<InspectReport>,
    scan_text: String,
}

impl DtvUi {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(Color32::from_rgb(220, 224, 216));
        visuals.panel_fill = Color32::from_rgb(18, 22, 20);
        visuals.window_fill = Color32::from_rgb(18, 22, 20);
        cc.egui_ctx.set_visuals(visuals);
        Self {
            path: String::new(),
            status: "Open a raw disk image (.img / .dd). Files are opened read-only.".into(),
            report: None,
            scan_text: String::new(),
        }
    }

    fn inspect(&mut self) {
        let path = self.path.trim();
        if path.is_empty() {
            self.status = "Enter a path to a disk image (prefer a ddrescue .img, not the live drive).".into();
            return;
        }
        match InspectReport::open(path) {
            Ok(report) => {
                if let Some(w) = device_warning(std::path::Path::new(path)) {
                    self.status = format!("Inspected {} — {w}", report.path.display());
                } else {
                    self.status = format!("Inspected {}", report.path.display());
                }
                self.report = Some(report);
                self.scan_text.clear();
            }
            Err(err) => {
                self.status = format!("Error: {err}");
                self.report = None;
                self.scan_text.clear();
            }
        }
    }

    fn scan_media(&mut self) {
        let path = self.path.trim();
        if path.is_empty() {
            self.status = "Inspect an image first.".into();
            return;
        }
        match self.scan_media_inner(path) {
            Ok(text) => {
                self.status = "Finished bounded p2 scan (8 MiB). Use `dtv scan` / `dtv carve` for a full pass.".into();
                self.scan_text = text;
            }
            Err(err) => {
                self.status = format!("Scan error: {err}");
            }
        }
    }

    fn scan_media_inner(&self, path: &str) -> Result<String, dtvfs::Error> {
        let mut disk = ReadOnlyDisk::open(path)?;
        let mbr = disk.read_mbr()?;
        let part = mbr
            .partitions
            .get(2)
            .copied()
            .filter(|p| !p.is_empty())
            .ok_or(dtvfs::Error::MissingPartition(2))?;
        let start = part.start_offset();
        let window = (8 * 1024 * 1024u64).min(part.size_bytes());
        let samples = sample_entropy(&mut disk, start, window, 4)?;
        let mut out = String::new();
        out.push_str("Bounded p2 scan (first 8 MiB). Full-disk carving: `dtv carve IMAGE -o DIR`.\n\n");
        for s in &samples {
            out.push_str(&format!(
                "entropy +{}  H={:.3}\n",
                format_bytes(s.offset.saturating_sub(start)),
                s.entropy
            ));
        }
        if let Some(median) = median_entropy(&samples) {
            out.push_str(&format!(
                "median H={median:.3} — {}\n\n",
                entropy_verdict(median)
            ));
        }
        let mut opts = default_scan_options(start, window, false);
        opts.max_hits = 32;
        let hits = scan_range(&mut disk, &opts)?;
        if hits.is_empty() {
            out.push_str("No signatures in this window.\n");
        } else {
            out.push_str(&format!("{} signature hit(s):\n", hits.len()));
            for h in hits {
                out.push_str(&format!(
                    "  {:#x}  {}  H={:.3}  {}  {}\n",
                    h.offset,
                    format_bytes(h.length),
                    h.entropy,
                    h.kind.as_str(),
                    h.note
                ));
            }
        }
        Ok(out)
    }
}

impl eframe::App for DtvUi {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("banner").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.label(
                RichText::new("dtvfs")
                    .font(FontId::proportional(22.0))
                    .color(Color32::from_rgb(232, 196, 96)),
            );
            ui.label(RichText::new(SAFETY_NOTICE).small().weak());
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("status").weak());
                ui.label(&self.status);
            });
        });

        egui::SidePanel::left("catalog")
            .resizable(true)
            .default_width(280.0)
            .show(ctx, |ui| {
                ui.heading("Catalog priority");
                ui.label(RichText::new("UI browse order on p1 XFS").small().weak());
                ui.add_space(6.0);
                for (i, entry) in catalog_entries().iter().enumerate() {
                    ui.label(RichText::new(format!("{}. {}", i + 1, entry.path)).strong());
                    ui.label(RichText::new(entry.note).small().weak());
                    ui.add_space(4.0);
                }
                ui.separator();
                ui.label(RichText::new(MEDIA_NOTE).small());
                let _ = UI_PRIORITY;
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Image");
                let edit = TextEdit::singleline(&mut self.path)
                    .desired_width(560.0)
                    .hint_text("dvr.img  —  or  \\\\.\\PhysicalDrive2  /  /dev/sdb");
                let resp = ui.add(edit);
                if ui.button("Inspect").clicked()
                    || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.inspect();
                }
                if ui
                    .button("Scan p2 (8 MiB)")
                    .on_hover_text("Read-only entropy + signature scan of the first 8 MiB of p2")
                    .clicked()
                {
                    self.scan_media();
                }
            });

            ui.add_space(8.0);
            ui.collapsing("Safety / workflow", |ui| {
                for bullet in SAFETY_BULLETS {
                    ui.label(format!("• {bullet}"));
                }
                ui.separator();
                ui.label("1. Image the drive with ddrescue (never Initialize in Windows Disk Management).");
                ui.label("2. Inspect the .img, then scan/carve with the dtv CLI for a full p2 pass.");
                ui.label("3. Check carved files with ffprobe or VLC. Encrypted recordings will not play.");
            });

            ui.add_space(8.0);
            if let Some(report) = &self.report {
                if let Some(w) = &report.device_warning {
                    ui.label(RichText::new(w).color(Color32::from_rgb(220, 160, 80)));
                    ui.add_space(6.0);
                }
                ui.label(
                    RichText::new(report.layout.summary()).color(Color32::from_rgb(120, 200, 140)),
                );
                match report.image_len {
                    Some(n) => ui.label(format!("Size {} ({})", n, format_bytes(n))),
                    None => ui.label("Size unknown (block device)"),
                };

                egui::Grid::new("parts")
                    .striped(true)
                    .num_columns(6)
                    .show(ui, |ui| {
                        ui.strong("p");
                        ui.strong("type");
                        ui.strong("role");
                        ui.strong("LBA");
                        ui.strong("sectors");
                        ui.strong("size");
                        ui.end_row();
                        for slot in &report.layout.partitions {
                            ui.label(format!("p{}", slot.index));
                            ui.label(format!("0x{:02X}", slot.partition.type_id));
                            ui.label(slot.role.as_str());
                            ui.label(slot.partition.start_lba.to_string());
                            ui.label(slot.partition.sectors.to_string());
                            ui.label(format_bytes(slot.partition.size_bytes()));
                            ui.end_row();
                        }
                    });

                ui.add_space(10.0);
                match &report.xfs {
                    Some(XfsProbe::Detected(sb)) => {
                        ui.label(
                            RichText::new("p1 XFSB detected")
                                .color(Color32::from_rgb(120, 200, 140))
                                .strong(),
                        );
                        ui.monospace(format!(
                            "blocksize {}  dblocks {}  sb_rblocks {}  sb_rextents {}  label {:?}  uuid {}",
                            sb.blocksize,
                            sb.dblocks,
                            sb.rblocks,
                            sb.rextents,
                            sb.label(),
                            sb.uuid_hyphenated()
                        ));
                        if let Some(rt_bytes) = sb.rtdev_size_bytes() {
                            ui.monospace(format!(
                                "rtdev size {} ({})",
                                rt_bytes,
                                format_bytes(rt_bytes)
                            ));
                        }
                        if report
                            .layout
                            .by_index(2)
                            .is_some_and(|p| p.role == dtvfs::PartitionRole::XfsRealtime)
                        {
                            ui.label(
                                RichText::new(
                                    "p2 is the XFS realtime device (rtdev) for p1 — payload is typically encrypted; no unwrap",
                                )
                                .color(Color32::from_rgb(180, 200, 160))
                                .small(),
                            );
                        }
                    }
                    Some(XfsProbe::NotXfs { head }) => {
                        ui.label(
                            RichText::new(format!(
                                "p1 is not XFSB ({:02x} {:02x} {:02x} {:02x})",
                                head[0], head[1], head[2], head[3]
                            ))
                            .color(Color32::from_rgb(220, 140, 90)),
                        );
                    }
                    None => {
                        ui.label("p1 XFS probe unavailable");
                    }
                }

                if !self.scan_text.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("p2 scan").strong());
                    egui::ScrollArea::vertical()
                        .id_salt("scan")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            ui.monospace(&self.scan_text);
                        });
                }

                ui.add_space(8.0);
                ui.label(RichText::new("p1 hexdump").strong());
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.style_mut().override_text_style = Some(TextStyle::Monospace);
                    ui.monospace(&report.hexdump);
                });
            } else {
                ui.label(
                    RichText::new(
                        "No image loaded. Prefer a raw ddrescue dump of the whole disk. \
Synthetic fixture: `dtv fixture --out /tmp/dtv-synth.img`. \
Carving playable video from HR-class p2 usually fails because recordings are encrypted.",
                    )
                    .weak(),
                );
            }
        });
    }
}
