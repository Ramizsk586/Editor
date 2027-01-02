use crate::app::editor::python::silent_command;
use crate::app::ui::theme;
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, FontId, Frame, Layout, Margin, Pos2, Rect, RichText,
    Rounding, ScrollArea, Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    Icon,
    Pdf,
}

impl MediaKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Image => "Image",
            Self::Icon => "Icon",
            Self::Pdf => "PDF",
        }
    }
}

pub fn is_image_or_icon(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "ico" | "tif" | "tiff" | "tga"
    )
}

pub fn is_pdf(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

pub fn is_media_file(path: &Path) -> bool {
    is_image_or_icon(path) || is_pdf(path)
}

enum MediaLoadResult {
    Ready {
        rgba: Vec<u8>,
        width: usize,
        height: usize,
        page: usize,
        page_count: usize,
        ico_sizes: Vec<(u32, u32)>,
    },
    Error(String),
}

pub struct MediaPreviewState {
    pub path: PathBuf,
    pub kind: MediaKind,
    texture: Option<TextureHandle>,
    dimensions: (usize, usize),
    file_size: u64,
    ico_sizes: Vec<(u32, u32)>,
    zoom: f32,
    fit_mode: bool,
    page: usize,
    page_count: usize,
    loading: bool,
    error: Option<String>,
    rx: Option<Receiver<MediaLoadResult>>,
}

impl MediaPreviewState {
    pub fn new(path: PathBuf) -> Self {
        let kind = if is_pdf(&path) {
            MediaKind::Pdf
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("ico"))
        {
            MediaKind::Icon
        } else {
            MediaKind::Image
        };
        let file_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let mut s = Self {
            path,
            kind,
            texture: None,
            dimensions: (0, 0),
            file_size,
            ico_sizes: Vec::new(),
            zoom: 1.0,
            fit_mode: true,
            page: 1,
            page_count: 1,
            loading: false,
            error: None,
            rx: None,
        };
        s.start_load(1);
        s
    }

    fn start_load(&mut self, page: usize) {
        self.loading = true;
        self.error = None;
        let path = self.path.clone();
        let kind = self.kind;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        thread::spawn(move || {
            let res = match kind {
                MediaKind::Pdf => load_pdf_page(&path, page),
                MediaKind::Icon => load_icon_largest(&path),
                MediaKind::Image => load_image_file(&path),
            };
            let _ = tx.send(res);
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else {
            return;
        };
        match rx.try_recv() {
            Ok(MediaLoadResult::Ready {
                rgba,
                width,
                height,
                page,
                page_count,
                ico_sizes,
            }) => {
                let img = ColorImage::from_rgba_unmultiplied([width, height], &rgba);
                let name = format!("media_preview_{}_{}", self.path.display(), page);
                self.texture = Some(ctx.load_texture(name, img, TextureOptions::LINEAR));
                self.dimensions = (width, height);
                self.page = page.max(1);
                self.page_count = page_count.max(1);
                self.ico_sizes = ico_sizes;
                self.loading = false;
                self.error = None;
                self.rx = None;
            }
            Ok(MediaLoadResult::Error(msg)) => {
                self.loading = false;
                self.error = Some(msg);
                self.rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.loading = false;
                if self.error.is_none() {
                    self.error = Some("Preview loader stopped unexpectedly.".to_string());
                }
                self.rx = None;
            }
        }
    }

    pub fn draw(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.poll(ctx);
        let pal = theme::palette();

        // Refined top toolbar with custom vector icons and balanced padding
        Frame::none()
            .fill(pal.bg_tab_bar)
            .inner_margin(Margin::symmetric(14.0, 7.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                    let pill_bg = if pal.is_light {
                        theme::mix_color(pal.bg_card, pal.bg_hover, 0.7)
                    } else {
                        theme::mix_color(pal.bg_card, pal.border_strong, 0.35)
                    };
                    let btn_h = 24.0_f32;

                    // Format badge pill (IMAGE / ICON / PDF)
                    Frame::none()
                        .fill(pill_bg)
                        .stroke(Stroke::new(0.8_f32, pal.border))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(self.kind.label().to_ascii_uppercase())
                                    .size(9.5)
                                    .strong()
                                    .color(pal.text_muted),
                            );
                        });

                    let mut meta = format_bytes(self.file_size);
                    if self.dimensions.0 > 0 && self.dimensions.1 > 0 && self.kind != MediaKind::Pdf {
                        meta.push_str(&format!("   ·   {} × {} px", self.dimensions.0, self.dimensions.1));
                    }
                    if self.kind == MediaKind::Icon && self.ico_sizes.len() > 1 {
                        let sizes_str = self
                            .ico_sizes
                            .iter()
                            .map(|(w, _)| w.to_string())
                            .collect::<Vec<_>>()
                            .join(", ");
                        meta.push_str(&format!("   ·   Sizes: {sizes_str}"));
                    }
                    ui.label(RichText::new(meta).size(10.8).color(pal.text_muted));

                    let draw_icon_pill = |ui: &mut egui::Ui,
                                          enabled: bool,
                                          tip: &str,
                                          draw: &dyn Fn(&egui::Painter, Pos2, Color32)|
                     -> bool {
                        let (r, resp) = ui.allocate_exact_size(
                            Vec2::new(26.0, btn_h),
                            if enabled { Sense::click() } else { Sense::hover() },
                        );
                        ui.painter().rect_filled(
                            r,
                            Rounding::same(5.5),
                            if enabled && resp.hovered() { pal.bg_hover } else { pill_bg },
                        );
                        ui.painter().rect_stroke(
                            r,
                            Rounding::same(5.5),
                            Stroke::new(
                                0.8_f32,
                                if enabled && resp.hovered() { pal.border_strong } else { pal.border },
                            ),
                        );
                        let col = if !enabled {
                            pal.text_dim
                        } else if resp.hovered() {
                            pal.text_bright
                        } else {
                            pal.text_primary
                        };
                        draw(ui.painter(), r.center(), col);
                        if enabled && resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        enabled && resp.on_hover_text(tip).clicked()
                    };
                    let draw_text_pill = |ui: &mut egui::Ui, label: &str, min_w: f32, active: bool, tip: &str| -> bool {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(min_w, btn_h), Sense::click());
                        ui.painter().rect_filled(
                            r,
                            Rounding::same(5.5),
                            if resp.hovered() || active { pal.bg_hover } else { pill_bg },
                        );
                        ui.painter().rect_stroke(
                            r,
                            Rounding::same(5.5),
                            Stroke::new(
                                0.8_f32,
                                if resp.hovered() || active { pal.border_strong } else { pal.border },
                            ),
                        );
                        ui.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            label,
                            FontId::proportional(10.6),
                            if resp.hovered() || active { pal.text_bright } else { pal.text_primary },
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        resp.on_hover_text(tip).clicked()
                    };

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);

                        // Open Externally pill with custom vector icon
                        let (or, oresp) = ui.allocate_exact_size(Vec2::new(62.0, btn_h), Sense::click());
                        ui.painter().rect_filled(
                            or,
                            Rounding::same(5.5),
                            if oresp.hovered() { pal.bg_hover } else { pill_bg },
                        );
                        ui.painter().rect_stroke(
                            or,
                            Rounding::same(5.5),
                            Stroke::new(0.8_f32, if oresp.hovered() { pal.border_strong } else { pal.border }),
                        );
                        let oc = if oresp.hovered() { pal.text_bright } else { pal.text_primary };
                        draw_external_link_icon(ui.painter(), Pos2::new(or.left() + 13.0, or.center().y), oc);
                        ui.painter().text(
                            Pos2::new(or.left() + 24.0, or.center().y),
                            Align2::LEFT_CENTER,
                            "Open",
                            FontId::proportional(10.8),
                            oc,
                        );
                        if oresp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if oresp.on_hover_text("Open with default Windows app").clicked() {
                            let _ = silent_command("cmd")
                                .args(["/c", "start", "", &self.path.to_string_lossy()])
                                .spawn();
                        }

                        ui.add_space(4.0);
                        let (dv, _) = ui.allocate_exact_size(Vec2::new(1.0, 16.0), Sense::hover());
                        ui.painter().line_segment([dv.center_top(), dv.center_bottom()], Stroke::new(1.0_f32, pal.border));
                        ui.add_space(4.0);

                        if draw_text_pill(ui, "Fit", 34.0, self.fit_mode, "Fit to view") {
                            self.fit_mode = true;
                        }
                        if draw_icon_pill(ui, true, "Zoom In", &draw_plus_vec_icon) {
                            self.fit_mode = false;
                            self.zoom = (self.zoom * 1.25).min(8.0);
                        }
                        let zoom_lbl = if self.fit_mode {
                            "100%".to_string()
                        } else {
                            format!("{}%", (self.zoom * 100.0).round() as i32)
                        };
                        if draw_text_pill(ui, &zoom_lbl, 46.0, false, "Reset to 100%") {
                            self.fit_mode = false;
                            self.zoom = 1.0;
                        }
                        if draw_icon_pill(ui, true, "Zoom Out", &draw_minus_vec_icon) {
                            self.fit_mode = false;
                            self.zoom = (self.zoom / 1.25).max(0.1);
                        }

                        if self.kind == MediaKind::Pdf && self.page_count > 0 {
                            ui.add_space(4.0);
                            let (dv2, _) = ui.allocate_exact_size(Vec2::new(1.0, 16.0), Sense::hover());
                            ui.painter().line_segment([dv2.center_top(), dv2.center_bottom()], Stroke::new(1.0_f32, pal.border));
                            ui.add_space(4.0);

                            if draw_icon_pill(
                                ui,
                                !self.loading && self.page < self.page_count,
                                "Next page",
                                &draw_chevron_right_icon,
                            ) {
                                let next = self.page + 1;
                                self.start_load(next);
                            }
                            ui.label(
                                RichText::new(format!("{} / {}", self.page, self.page_count))
                                    .size(11.0)
                                    .monospace()
                                    .color(pal.text_primary),
                            );
                            if draw_icon_pill(
                                ui,
                                !self.loading && self.page > 1,
                                "Previous page",
                                &draw_chevron_left_icon,
                            ) {
                                let prev = self.page - 1;
                                self.start_load(prev);
                            }
                        }
                    });
                });
            });

        let sep = ui.available_rect_before_wrap();
        ui.painter().line_segment(
            [sep.left_top(), sep.right_top()],
            Stroke::new(1.0_f32, pal.border),
        );

        let body_rect = ui.available_rect_before_wrap();
        // Ctrl + MouseWheel zoom inside preview
        if ui.rect_contains_pointer(body_rect) {
            let (ctrl, scroll_y) = ctx.input(|i| {
                (i.modifiers.ctrl || i.modifiers.command, i.raw_scroll_delta.y)
            });
            if ctrl && scroll_y.abs() > 0.5 {
                let factor = if scroll_y > 0.0 { 1.12 } else { 1.0 / 1.12 };
                self.fit_mode = false;
                self.zoom = (self.zoom * factor).clamp(0.1, 8.0);
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("wheel_zoom_consumed"), true));
            }
        }

        if let Some(err) = &self.error {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(format!("Could not preview file: {err}"))
                            .size(12.2)
                            .color(theme::ACCENT_RED),
                    );
                    ui.add_space(8.0);
                    if ui.button("Open Externally").clicked() {
                        let _ = silent_command("cmd")
                            .args(["/c", "start", "", &self.path.to_string_lossy()])
                            .spawn();
                    }
                });
            });
            return;
        }

        if self.loading && self.texture.is_none() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(if self.kind == MediaKind::Pdf {
                        "Rendering PDF page..."
                    } else {
                        "Loading preview..."
                    })
                    .size(12.2)
                    .color(pal.text_muted),
                );
            });
            return;
        }

        let Some(tex) = &self.texture else {
            return;
        };
        let (tw, th) = (self.dimensions.0.max(1) as f32, self.dimensions.1.max(1) as f32);
        let pad = 24.0_f32;
        let max_w = (body_rect.width() - pad * 2.0).max(32.0);
        let max_h = (body_rect.height() - pad * 2.0).max(32.0);
        let disp_scale = if self.fit_mode {
            let fit = (max_w / tw).min(max_h / th);
            if self.kind == MediaKind::Icon && fit > 4.0 {
                // Keep tiny icons crisply visible without blowing up absurdly huge
                (max_w / tw).min(max_h / th).min(4.0)
            } else if self.kind == MediaKind::Image && fit > 1.0 {
                1.0
            } else {
                fit.max(0.05)
            }
        } else {
            self.zoom
        };
        let draw_size = Vec2::new((tw * disp_scale).max(1.0), (th * disp_scale).max(1.0));

        ScrollArea::both()
            .id_salt(("media_preview_scroll", &self.path))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let area_w = ui.available_width().max(draw_size.x + pad * 2.0);
                let area_h = ui.available_height().max(draw_size.y + pad * 2.0);
                let (canvas_r, _) = ui.allocate_exact_size(Vec2::new(area_w, area_h), Sense::hover());
                let img_r = Rect::from_center_size(canvas_r.center(), draw_size);

                // Subtle checkerboard for transparent images & icons (white page behind PDF)
                if self.kind == MediaKind::Pdf {
                    ui.painter().rect_filled(img_r, Rounding::same(2.0), Color32::WHITE);
                } else {
                    draw_checkerboard(ui.painter(), img_r, pal.is_light);
                }
                ui.painter().rect_stroke(
                    img_r,
                    Rounding::same(2.0),
                    Stroke::new(1.0_f32, pal.border),
                );
                ui.painter().image(
                    tex.id(),
                    img_r,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                if self.loading {
                    ui.painter().text(
                        img_r.center(),
                        Align2::CENTER_CENTER,
                        "Rendering...",
                        FontId::proportional(13.0),
                        Color32::from_gray(80),
                    );
                }
            });
    }
}

fn draw_checkerboard(painter: &egui::Painter, rect: Rect, is_light: bool) {
    let cell = 8.0_f32;
    let c1 = if is_light {
        Color32::from_rgb(238, 238, 238)
    } else {
        Color32::from_rgb(46, 46, 42)
    };
    let c2 = if is_light {
        Color32::from_rgb(214, 214, 214)
    } else {
        Color32::from_rgb(36, 36, 32)
    };
    painter.rect_filled(rect, Rounding::ZERO, c1);
    let cp = painter.with_clip_rect(rect);
    let cols = (rect.width() / cell).ceil() as usize;
    let rows = (rect.height() / cell).ceil() as usize;
    // Cap tile count so huge zoomed images stay silky fast
    if cols.saturating_mul(rows) > 8_000 {
        return;
    }
    for r in 0..rows {
        for c in 0..cols {
            if (r + c) % 2 == 1 {
                let tr = Rect::from_min_size(
                    Pos2::new(rect.left() + c as f32 * cell, rect.top() + r as f32 * cell),
                    Vec2::splat(cell),
                );
                cp.rect_filled(tr, Rounding::ZERO, c2);
            }
        }
    }
}

fn load_image_file(path: &Path) -> MediaLoadResult {
    match image::open(path) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            MediaLoadResult::Ready {
                rgba: rgba.into_raw(),
                width: w as usize,
                height: h as usize,
                page: 1,
                page_count: 1,
                ico_sizes: Vec::new(),
            }
        }
        Err(e) => MediaLoadResult::Error(e.to_string()),
    }
}

fn load_icon_largest(path: &Path) -> MediaLoadResult {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => return MediaLoadResult::Error(e.to_string()),
    };
    // Parse ICO directory entries to report embedded sizes and select the largest frame
    let mut sizes = Vec::new();
    if bytes.len() >= 6 && bytes[0] == 0 && bytes[1] == 0 && bytes[2] == 1 && bytes[3] == 0 {
        let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
        for i in 0..count {
            let off = 6 + i * 16;
            if off + 16 > bytes.len() {
                break;
            }
            let w = if bytes[off] == 0 { 256u32 } else { bytes[off] as u32 };
            let h = if bytes[off + 1] == 0 { 256u32 } else { bytes[off + 1] as u32 };
            sizes.push((w, h));
        }
    }
    sizes.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1)));
    sizes.dedup();

    match image::load_from_memory_with_format(&bytes, image::ImageFormat::Ico) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            MediaLoadResult::Ready {
                rgba: rgba.into_raw(),
                width: w as usize,
                height: h as usize,
                page: 1,
                page_count: 1,
                ico_sizes: sizes,
            }
        }
        Err(_) => match image::load_from_memory(&bytes) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                MediaLoadResult::Ready {
                    rgba: rgba.into_raw(),
                    width: w as usize,
                    height: h as usize,
                    page: 1,
                    page_count: 1,
                    ico_sizes: sizes,
                }
            }
            Err(e) => MediaLoadResult::Error(e.to_string()),
        },
    }
}

fn load_pdf_page(path: &Path, page: usize) -> MediaLoadResult {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_png = std::env::temp_dir().join(format!("rusty_coder_pdf_{}_{}.png", std::process::id(), ts));
    let ps_script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Data.Pdf.PdfDocument,Windows.Data.Pdf,ContentType=WindowsRuntime]
$null = [Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
$null = [Windows.Storage.Streams.InMemoryRandomAccessStream,Windows.Storage.Streams,ContentType=WindowsRuntime]
$null = [Windows.Data.Pdf.PdfPageRenderOptions,Windows.Data.Pdf,ContentType=WindowsRuntime]

function Await($op, $resultType) {
    $m = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
        $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Count -eq 1 -and
        $_.GetParameters()[0].ParameterType.Name -like 'IAsyncOperation*'
    } | Select-Object -First 1
    $t = $m.MakeGenericMethod($resultType).Invoke($null, @($op))
    $t.Wait()
    return $t.Result
}
function AwaitAction($op) {
    $m = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
        $_.Name -eq 'AsTask' -and -not $_.IsGenericMethod -and $_.GetParameters().Count -eq 1 -and
        $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction'
    } | Select-Object -First 1
    $t = $m.Invoke($null, @($op))
    $t.Wait()
}

$pdfPath = $env:RUSTY_PDF_PATH
$outPath = $env:RUSTY_PDF_OUT
$pageNum = [int]$env:RUSTY_PDF_PAGE

$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($pdfPath)) ([Windows.Storage.StorageFile])
$doc = Await ([Windows.Data.Pdf.PdfDocument]::LoadFromFileAsync($file)) ([Windows.Data.Pdf.PdfDocument])
$count = [int]$doc.PageCount
if ($count -lt 1) { throw 'PDF has no pages.' }
$idx = [Math]::Max(0, [Math]::Min($count - 1, $pageNum - 1))
$pdfPage = $doc.GetPage([uint32]$idx)
$stream = New-Object Windows.Storage.Streams.InMemoryRandomAccessStream
$opts = New-Object Windows.Data.Pdf.PdfPageRenderOptions
$opts.DestinationWidth = 1400
AwaitAction ($pdfPage.RenderToStreamAsync($stream, $opts))
$stream.Seek(0)
$reader = [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($stream)
$fs = [System.IO.File]::Create($outPath)
$reader.CopyTo($fs)
$fs.Dispose()
$reader.Dispose()
$stream.Dispose()
$pdfPage.Dispose()
Write-Output ("PAGE_COUNT=" + $count)
Write-Output ("PAGE_NUM=" + ($idx + 1))
"#;

    let out = silent_command("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", ps_script])
        .env("RUSTY_PDF_PATH", path)
        .env("RUSTY_PDF_OUT", &tmp_png)
        .env("RUSTY_PDF_PAGE", page.max(1).to_string())
        .output();

    let out = match out {
        Ok(o) => o,
        Err(e) => {
            let _ = fs::remove_file(&tmp_png);
            return MediaLoadResult::Error(format!("Failed to run PDF renderer: {e}"));
        }
    };
    if !out.status.success() {
        let _ = fs::remove_file(&tmp_png);
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return MediaLoadResult::Error(if stderr.is_empty() {
            "Windows PDF renderer failed.".to_string()
        } else {
            stderr.lines().next().unwrap_or("PDF render failed").to_string()
        });
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut page_count = 1usize;
    let mut actual_page = page.max(1);
    for line in stdout.lines() {
        if let Some(v) = line.strip_prefix("PAGE_COUNT=") {
            if let Ok(n) = v.trim().parse::<usize>() {
                page_count = n.max(1);
            }
        } else if let Some(v) = line.strip_prefix("PAGE_NUM=") {
            if let Ok(n) = v.trim().parse::<usize>() {
                actual_page = n.max(1);
            }
        }
    }

    let png_bytes = match fs::read(&tmp_png) {
        Ok(b) => b,
        Err(e) => {
            let _ = fs::remove_file(&tmp_png);
            return MediaLoadResult::Error(format!("Failed to read rendered page: {e}"));
        }
    };
    let _ = fs::remove_file(&tmp_png);

    match image::load_from_memory(&png_bytes) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            MediaLoadResult::Ready {
                rgba: rgba.into_raw(),
                width: w as usize,
                height: h as usize,
                page: actual_page,
                page_count,
                ico_sizes: Vec::new(),
            }
        }
        Err(e) => MediaLoadResult::Error(format!("Failed to decode rendered page: {e}")),
    }
}

fn draw_chevron_left_icon(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.5_f32, col);
    p.line_segment([c + Vec2::new(2.0, -4.0), c + Vec2::new(-2.0, 0.0)], st);
    p.line_segment([c + Vec2::new(-2.0, 0.0), c + Vec2::new(2.0, 4.0)], st);
}

fn draw_chevron_right_icon(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.5_f32, col);
    p.line_segment([c + Vec2::new(-2.0, -4.0), c + Vec2::new(2.0, 0.0)], st);
    p.line_segment([c + Vec2::new(2.0, 0.0), c + Vec2::new(-2.0, 4.0)], st);
}

fn draw_minus_vec_icon(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.5_f32, col);
    p.line_segment([c + Vec2::new(-4.0, 0.0), c + Vec2::new(4.0, 0.0)], st);
}

fn draw_plus_vec_icon(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.5_f32, col);
    p.line_segment([c + Vec2::new(-4.0, 0.0), c + Vec2::new(4.0, 0.0)], st);
    p.line_segment([c + Vec2::new(0.0, -4.0), c + Vec2::new(0.0, 4.0)], st);
}

fn draw_external_link_icon(p: &egui::Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.25_f32, col);
    // Open box
    p.line_segment([c + Vec2::new(-1.0, -3.5), c + Vec2::new(-4.5, -3.5)], st);
    p.line_segment([c + Vec2::new(-4.5, -3.5), c + Vec2::new(-4.5, 4.0)], st);
    p.line_segment([c + Vec2::new(-4.5, 4.0), c + Vec2::new(3.0, 4.0)], st);
    p.line_segment([c + Vec2::new(3.0, 4.0), c + Vec2::new(3.0, 0.5)], st);
    // Diagonal arrow pointing up-right
    p.line_segment([c + Vec2::new(-0.5, 0.5), c + Vec2::new(4.2, -4.2)], st);
    p.line_segment([c + Vec2::new(1.0, -4.2), c + Vec2::new(4.2, -4.2)], st);
    p.line_segment([c + Vec2::new(4.2, -4.2), c + Vec2::new(4.2, -1.0)], st);
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
