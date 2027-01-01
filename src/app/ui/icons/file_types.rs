use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Stroke, Vec2};
use std::f32::consts::TAU;
use std::path::Path;

pub fn draw_autocomplete_kind_icon(ui: &egui::Ui, center: Pos2, kind: &str) {
    let p = ui.painter();
    match kind {
        "method" | "fn" => {
            // Purple/blue 3D cube like VS Code method icon
            let c = if kind == "method" {
                Color32::from_rgb(177, 128, 215)
            } else {
                Color32::from_rgb(78, 201, 176)
            };
            let s = Stroke::new(1.15_f32, c);
            let pts = [
                center + Vec2::new(0.0, -5.0),
                center + Vec2::new(4.5, -2.5),
                center + Vec2::new(4.5, 2.5),
                center + Vec2::new(0.0, 5.0),
                center + Vec2::new(-4.5, 2.5),
                center + Vec2::new(-4.5, -2.5),
                center + Vec2::new(0.0, -5.0),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], s);
            }
            p.line_segment([center, center + Vec2::new(0.0, 5.0)], s);
            p.line_segment([center, center + Vec2::new(-4.5, -2.5)], s);
            p.line_segment([center, center + Vec2::new(4.5, -2.5)], s);
        }
        "kw" | "preproc" => {
            let c = if kind == "preproc" {
                Color32::from_rgb(220, 150, 235)
            } else {
                Color32::from_rgb(197, 134, 192)
            };
            let s = Stroke::new(1.15_f32, c);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.5, 7.5)),
                Rounding::same(1.5),
                s,
            );
            p.line_segment(
                [center + Vec2::new(-2.8, 0.0), center + Vec2::new(2.8, 0.0)],
                s,
            );
        }
        "type" | "reg" => {
            let c = if kind == "reg" {
                Color32::from_rgb(235, 190, 110)
            } else {
                Color32::from_rgb(78, 201, 176)
            };
            let s = Stroke::new(1.15_f32, c);
            p.circle_stroke(center, 4.4, s);
            p.circle_filled(center, 1.3, c);
        }
        "macro" | "cmd" => {
            let c = Color32::from_rgb(220, 200, 120);
            let s = Stroke::new(1.15_f32, c);
            p.line_segment([center + Vec2::new(-4.0, 0.0), center + Vec2::new(4.0, 0.0)], s);
            p.line_segment([center + Vec2::new(0.0, -4.0), center + Vec2::new(0.0, 4.0)], s);
        }
        "prop" | "tag" | "const" => {
            let c = match kind {
                "tag" => Color32::from_rgb(86, 156, 214),
                "const" => Color32::from_rgb(206, 145, 120),
                _ => Color32::from_rgb(156, 220, 254),
            };
            let s = Stroke::new(1.15_f32, c);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(8.5, 8.5)),
                Rounding::same(1.5),
                s,
            );
        }
        _ => {
            // Variable icon (light blue box)
            let s = Stroke::new(1.15_f32, Color32::from_rgb(117, 190, 255));
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.5, 7.0)),
                Rounding::same(1.0),
                s,
            );
            p.line_segment(
                [center + Vec2::new(-2.5, 0.0), center + Vec2::new(2.5, 0.0)],
                s,
            );
        }
    }
}

pub fn draw_file_type_icon(ui: &egui::Ui, center: Pos2, path: &Path) {
    let p = ui.painter();
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    // Special filenames first (exact visual icons, zero text)
    if fname == ".gitignore" || fname == ".gitattributes" || fname == ".gitmodules" {
        let col = Color32::from_rgb(240, 80, 50);
        let s = Stroke::new(1.25_f32, col);
        p.line_segment(
            [
                center + Vec2::new(-2.8, -3.6),
                center + Vec2::new(-2.8, 3.6),
            ],
            s,
        );
        p.line_segment(
            [center + Vec2::new(-2.8, 0.2), center + Vec2::new(2.8, -2.6)],
            s,
        );
        p.circle_filled(center + Vec2::new(-2.8, -3.6), 1.4, col);
        p.circle_filled(center + Vec2::new(-2.8, 3.6), 1.4, col);
        p.circle_filled(center + Vec2::new(2.8, -2.6), 1.4, col);
        return;
    }
    if fname == "dockerfile" || fname.starts_with("dockerfile.") {
        let blue = Color32::from_rgb(36, 150, 237);
        for (dx, dy) in [
            (-3.0, -1.5),
            (0.0, -1.5),
            (3.0, -1.5),
            (-1.5, 1.0),
            (1.5, 1.0),
        ] {
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(dx, dy), Vec2::new(2.4, 2.0)),
                Rounding::same(0.3),
                blue,
            );
        }
        p.line_segment(
            [center + Vec2::new(-5.0, 3.2), center + Vec2::new(5.0, 3.2)],
            Stroke::new(1.6_f32, blue),
        );
        return;
    }
    if fname == "license" || fname.starts_with("license.") {
        let gold = Color32::from_rgb(228, 185, 68);
        let s = Stroke::new(1.2_f32, gold);
        p.circle_stroke(center + Vec2::new(0.0, -1.6), 3.4, s);
        p.circle_filled(center + Vec2::new(0.0, -1.6), 1.3, gold);
        p.line_segment(
            [center + Vec2::new(-1.8, 1.5), center + Vec2::new(-2.4, 5.2)],
            s,
        );
        p.line_segment(
            [center + Vec2::new(1.8, 1.5), center + Vec2::new(2.4, 5.2)],
            s,
        );
        return;
    }

    match ext.as_str() {
        "ipynb" => {
            // Improved Jupyter notebook icon: elegant blue cover with ruled lines
            let nb_blue = Color32::from_rgb(33, 150, 243);
            let nb_light_blue = Color32::from_rgb(200, 220, 255);
            let ruled_gray = Color32::from_rgb(180, 180, 180);
            let _paper_warm = Color32::from_rgb(255, 245, 220);

            // Notebook cover spine (left side) - blue accent
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(-4.5, 0.0), Vec2::new(3.5, 9.0)),
                Rounding::same(0.8),
                nb_blue,
            );

            // Notebook cover front (right side) - light blue
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(1.0, 0.0), Vec2::new(5.5, 9.0)),
                Rounding::same(0.8),
                nb_light_blue,
            );

            // Spine stitching holes
            let spine_col = Color32::from_rgb(25, 80, 140);
            for i in 0..5u32 {
                let y = -2.0 + (i as f32) * 2.2;
                p.circle_filled(center + Vec2::new(-4.65, y), 0.35, spine_col);
            }

            // Ruled lines inside the notebook
            let line_col = Color32::from_rgb(200, 200, 200);
            let line_width = 1.0_f32;
            for line_idx in 0..=5u32 {
                let y_offset = -3.5 + (line_idx as f32) * 1.9;
                // Left rule line (dashed style with small gaps)
                p.line_segment(
                    [
                        center + Vec2::new(-5.0, y_offset),
                        center + Vec2::new(-1.5, y_offset),
                    ],
                    Stroke::new(line_width, line_col),
                );
                // Right rule line
                p.line_segment(
                    [
                        center + Vec2::new(1.5, y_offset),
                        center + Vec2::new(5.0, y_offset),
                    ],
                    Stroke::new(line_width, line_col),
                );
            }

            // Top margin line
            p.line_segment(
                [
                    center + Vec2::new(-5.0, -4.5),
                    center + Vec2::new(5.0, -4.5),
                ],
                Stroke::new(1.2_f32, ruled_gray),
            );

            // Small decorative dot near top-right of cover
            p.circle_filled(center + Vec2::new(4.8, -0.8), 0.4, ruled_gray);

            // Subtle shadow/giveaway effect at bottom-right
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(6.8, -1.5), Vec2::new(2.5, 1.8)),
                Rounding::same(0.5),
                Color32::from_rgba_unmultiplied(0, 0, 0, 30),
            );
        }
        "py" | "pyw" | "pyi" => {
            // Dual-snake Python icon
            let blue = Color32::from_rgb(56, 128, 186);
            let yellow = Color32::from_rgb(255, 212, 59);
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(0.0, -3.3), Vec2::new(5.8, 3.8)),
                Rounding::same(1.6),
                blue,
            );
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(-2.5, -0.8), Vec2::new(4.2, 4.6)),
                Rounding::same(1.4),
                blue,
            );
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(0.0, 3.3), Vec2::new(5.8, 3.8)),
                Rounding::same(1.6),
                yellow,
            );
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(2.5, 0.8), Vec2::new(4.2, 4.6)),
                Rounding::same(1.4),
                yellow,
            );
            let eye = Color32::from_rgb(32, 32, 28);
            p.circle_filled(center + Vec2::new(-1.3, -3.9), 0.75, eye);
            p.circle_filled(center + Vec2::new(1.3, 3.9), 0.75, eye);
        }
        "rs" => {
            // Rust cogwheel / gear
            let orange = Color32::from_rgb(222, 118, 72);
            let s = Stroke::new(1.35_f32, orange);
            let teeth = 8;
            for i in 0..teeth {
                let a = i as f32 * TAU / teeth as f32;
                p.line_segment(
                    [
                        center + Vec2::new(a.cos() * 3.6, a.sin() * 3.6),
                        center + Vec2::new(a.cos() * 5.6, a.sin() * 5.6),
                    ],
                    Stroke::new(1.5_f32, orange),
                );
            }
            p.circle_stroke(center, 3.6, s);
            p.circle_filled(center, 1.5, orange);
        }
        "bat" | "cmd" => {
            // Windows batch script: amber/slate terminal frame with `>_` prompt
            let col = Color32::from_rgb(195, 224, 92);
            let s = Stroke::new(1.15_f32, col);
            let r = Rect::from_center_size(center, Vec2::new(11.0, 9.0));
            p.rect_stroke(r, Rounding::same(1.5), s);
            p.line_segment(
                [
                    r.left_top() + Vec2::new(0.0, 2.2),
                    r.right_top() + Vec2::new(0.0, 2.2),
                ],
                Stroke::new(0.9_f32, col),
            );
            // `>` chevron
            p.line_segment(
                [
                    center + Vec2::new(-3.4, -0.8),
                    center + Vec2::new(-1.2, 1.0),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-1.2, 1.0), center + Vec2::new(-3.4, 2.8)],
                s,
            );
            // `_` cursor
            p.line_segment(
                [center + Vec2::new(0.2, 2.6), center + Vec2::new(3.4, 2.6)],
                s,
            );
        }
        "ps1" | "psm1" => {
            // PowerShell blue terminal prompt
            let col = Color32::from_rgb(86, 156, 214);
            let s = Stroke::new(1.2_f32, col);
            let r = Rect::from_center_size(center, Vec2::new(11.0, 9.0));
            p.rect_filled(
                r,
                Rounding::same(1.5),
                Color32::from_rgba_unmultiplied(86, 156, 214, 48),
            );
            p.rect_stroke(r, Rounding::same(1.5), s);
            p.line_segment(
                [
                    center + Vec2::new(-3.0, -2.0),
                    center + Vec2::new(-0.2, 0.2),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-0.2, 0.2), center + Vec2::new(-3.0, 2.4)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(0.8, 2.2), center + Vec2::new(3.4, 2.2)],
                s,
            );
        }
        "sh" | "bash" | "zsh" => {
            // Shell script green terminal prompt
            let col = Color32::from_rgb(106, 195, 114);
            let s = Stroke::new(1.2_f32, col);
            let r = Rect::from_center_size(center, Vec2::new(11.0, 9.0));
            p.rect_stroke(r, Rounding::same(1.5), s);
            p.line_segment(
                [
                    center + Vec2::new(-3.2, -1.8),
                    center + Vec2::new(-0.6, 0.2),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-0.6, 0.2), center + Vec2::new(-3.2, 2.2)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(0.5, 2.2), center + Vec2::new(3.4, 2.2)],
                s,
            );
        }
        "html" | "htm" => {
            // Orange HTML shield with crisp `< >` angle brackets
            let col = Color32::from_rgb(227, 79, 38);
            let s = Stroke::new(1.3_f32, col);
            p.line_segment(
                [
                    center + Vec2::new(-2.0, -3.4),
                    center + Vec2::new(-5.0, 0.0),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-5.0, 0.0), center + Vec2::new(-2.0, 3.4)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(2.0, -3.4), center + Vec2::new(5.0, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(5.0, 0.0), center + Vec2::new(2.0, 3.4)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(1.0, -4.0), center + Vec2::new(-1.0, 4.0)],
                Stroke::new(1.15_f32, col),
            );
        }
        "xml" => {
            // Amber-orange XML angled tag
            let col = Color32::from_rgb(229, 138, 62);
            let s = Stroke::new(1.25_f32, col);
            p.line_segment(
                [
                    center + Vec2::new(-2.2, -3.2),
                    center + Vec2::new(-5.0, 0.0),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-5.0, 0.0), center + Vec2::new(-2.2, 3.2)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(2.2, -3.2), center + Vec2::new(5.0, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(5.0, 0.0), center + Vec2::new(2.2, 3.2)],
                s,
            );
            p.circle_filled(center, 1.1, col);
        }
        "svg" => {
            // Vector node / bezier curve icon
            let col = Color32::from_rgb(255, 177, 59);
            let s = Stroke::new(1.1_f32, col);
            p.line_segment(
                [center + Vec2::new(-4.0, 3.2), center + Vec2::new(0.0, -3.6)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(0.0, -3.6), center + Vec2::new(4.0, 3.2)],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-4.0, -3.6),
                    center + Vec2::new(4.0, -3.6),
                ],
                Stroke::new(0.9_f32, col),
            );
            p.circle_filled(center + Vec2::new(-4.0, 3.2), 1.3, col);
            p.circle_filled(center + Vec2::new(4.0, 3.2), 1.3, col);
            p.circle_filled(center + Vec2::new(0.0, -3.6), 1.4, col);
        }
        "css" | "scss" | "sass" | "less" => {
            // Blue `#` hashtag icon
            let col = if ext == "scss" || ext == "sass" {
                Color32::from_rgb(207, 100, 154)
            } else {
                Color32::from_rgb(66, 165, 245)
            };
            let s = Stroke::new(1.3_f32, col);
            p.line_segment(
                [
                    center + Vec2::new(-1.8, -4.6),
                    center + Vec2::new(-2.4, 4.6),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(2.4, -4.6), center + Vec2::new(1.8, 4.6)],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-4.6, -1.8),
                    center + Vec2::new(4.6, -1.8),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-4.6, 1.8), center + Vec2::new(4.6, 1.8)],
                s,
            );
        }
        "js" | "mjs" | "cjs" => {
            // Yellow rounded square with abstract JS wave
            let c = Color32::from_rgb(240, 219, 79);
            let dark = Color32::from_rgb(32, 32, 28);
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(10.0)),
                Rounding::same(1.8),
                c,
            );
            p.line_segment(
                [center + Vec2::new(-2.6, 1.8), center + Vec2::new(-1.2, 3.0)],
                Stroke::new(1.35_f32, dark),
            );
            p.line_segment(
                [center + Vec2::new(-1.2, 3.0), center + Vec2::new(0.0, 1.8)],
                Stroke::new(1.35_f32, dark),
            );
            p.line_segment(
                [center + Vec2::new(0.0, 1.8), center + Vec2::new(0.0, -2.8)],
                Stroke::new(1.35_f32, dark),
            );
            p.line_segment(
                [center + Vec2::new(1.4, -1.6), center + Vec2::new(3.2, -1.6)],
                Stroke::new(1.2_f32, dark),
            );
            p.line_segment(
                [center + Vec2::new(1.4, 2.2), center + Vec2::new(3.2, 2.2)],
                Stroke::new(1.2_f32, dark),
            );
        }
        "ts" | "mts" | "cts" => {
            // Blue rounded square with abstract geometric T-bar
            let c = Color32::from_rgb(49, 120, 198);
            let white = Color32::WHITE;
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(10.0)),
                Rounding::same(1.8),
                c,
            );
            p.line_segment(
                [
                    center + Vec2::new(-3.2, -1.8),
                    center + Vec2::new(2.2, -1.8),
                ],
                Stroke::new(1.4_f32, white),
            );
            p.line_segment(
                [
                    center + Vec2::new(-0.5, -1.8),
                    center + Vec2::new(-0.5, 3.0),
                ],
                Stroke::new(1.4_f32, white),
            );
        }
        "jsx" | "tsx" => {
            // Cyan React atom rings
            let col = if ext == "tsx" {
                Color32::from_rgb(49, 120, 198)
            } else {
                Color32::from_rgb(97, 218, 251)
            };
            let s = Stroke::new(1.0_f32, col);
            for angle in [0.0_f32, TAU / 3.0, 2.0 * TAU / 3.0] {
                let mut pts = Vec::with_capacity(17);
                for i in 0..=16 {
                    let t = i as f32 * TAU / 16.0;
                    let ex = t.cos() * 5.0;
                    let ey = t.sin() * 2.1;
                    let rx = ex * angle.cos() - ey * angle.sin();
                    let ry = ex * angle.sin() + ey * angle.cos();
                    pts.push(center + Vec2::new(rx, ry));
                }
                p.add(egui::Shape::line(pts, s));
            }
            p.circle_filled(center, 1.25, col);
        }
        "json" | "jsonc" => {
            // Yellow curly braces `{ }`
            let s = Stroke::new(1.25_f32, Color32::from_rgb(203, 203, 65));
            p.line_segment(
                [
                    center + Vec2::new(-1.5, -4.5),
                    center + Vec2::new(-3.8, -2.5),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-3.8, -2.5),
                    center + Vec2::new(-3.8, -0.5),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-3.8, -0.5),
                    center + Vec2::new(-5.0, 0.0),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-5.0, 0.0), center + Vec2::new(-3.8, 0.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-3.8, 0.5), center + Vec2::new(-3.8, 2.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-3.8, 2.5), center + Vec2::new(-1.5, 4.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(1.5, -4.5), center + Vec2::new(3.8, -2.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(3.8, -2.5), center + Vec2::new(3.8, -0.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(3.8, -0.5), center + Vec2::new(5.0, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(5.0, 0.0), center + Vec2::new(3.8, 0.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(3.8, 0.5), center + Vec2::new(3.8, 2.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(3.8, 2.5), center + Vec2::new(1.5, 4.5)],
                s,
            );
        }
        "toml" | "yaml" | "yml" | "ini" | "cfg" => {
            // Config sliders
            let col = match ext.as_str() {
                "yaml" | "yml" => Color32::from_rgb(203, 96, 119),
                "toml" => Color32::from_rgb(156, 163, 175),
                _ => Color32::from_rgb(168, 168, 158),
            };
            let s = Stroke::new(1.2_f32, col);
            p.line_segment(
                [
                    center + Vec2::new(-4.5, -3.2),
                    center + Vec2::new(4.5, -3.2),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-4.5, 0.0), center + Vec2::new(4.5, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-4.5, 3.2), center + Vec2::new(4.5, 3.2)],
                s,
            );
            p.circle_filled(center + Vec2::new(-1.5, -3.2), 1.4, col);
            p.circle_filled(center + Vec2::new(2.0, 0.0), 1.4, col);
            p.circle_filled(center + Vec2::new(-0.5, 3.2), 1.4, col);
        }
        "env" => {
            // Amber key icon for environment secrets
            let col = Color32::from_rgb(234, 179, 8);
            let s = Stroke::new(1.25_f32, col);
            p.circle_stroke(center + Vec2::new(-2.4, 0.0), 2.5, s);
            p.line_segment(
                [center + Vec2::new(0.1, 0.0), center + Vec2::new(4.8, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(3.0, 0.0), center + Vec2::new(3.0, 2.4)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(4.6, 0.0), center + Vec2::new(4.6, 1.8)],
                s,
            );
        }
        "lock" => {
            // Padlock icon for lockfiles
            let col = Color32::from_rgb(180, 150, 95);
            let s = Stroke::new(1.15_f32, col);
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(0.0, 1.8), Vec2::new(7.4, 5.4)),
                Rounding::same(1.2),
                col,
            );
            p.line_segment(
                [
                    center + Vec2::new(-2.1, -0.8),
                    center + Vec2::new(-2.1, -3.2),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-2.1, -3.2),
                    center + Vec2::new(2.1, -3.2),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(2.1, -3.2), center + Vec2::new(2.1, -0.8)],
                s,
            );
        }
        "md" | "markdown" | "rst" => {
            // Sky-blue Markdown frame with geometric down-arrow + zigzag peak
            let col = Color32::from_rgb(88, 175, 232);
            let s = Stroke::new(1.15_f32, col);
            let r = Rect::from_center_size(center, Vec2::new(11.4, 8.2));
            p.rect_stroke(r, Rounding::same(1.3), s);
            // Left zigzag
            p.line_segment(
                [
                    center + Vec2::new(-4.0, 2.0),
                    center + Vec2::new(-4.0, -2.0),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-4.0, -2.0),
                    center + Vec2::new(-2.3, 0.0),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-2.3, 0.0),
                    center + Vec2::new(-0.6, -2.0),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-0.6, -2.0),
                    center + Vec2::new(-0.6, 2.0),
                ],
                s,
            );
            // Right down-arrow
            p.line_segment(
                [center + Vec2::new(2.8, -2.2), center + Vec2::new(2.8, 2.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(1.4, 0.6), center + Vec2::new(2.8, 2.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(4.2, 0.6), center + Vec2::new(2.8, 2.0)],
                s,
            );
        }
        "txt" | "log" => {
            // Soft gray lined document
            let col = Color32::from_rgb(175, 178, 185);
            let s = Stroke::new(1.05_f32, col);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.2, 11.2)),
                Rounding::same(1.2),
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-2.8, -2.6),
                    center + Vec2::new(2.8, -2.6),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-2.8, 0.0), center + Vec2::new(2.8, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-2.8, 2.6), center + Vec2::new(1.4, 2.6)],
                s,
            );
        }
        "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "cs" => {
            // Blue hexagon badge with pure vector `+` bars for C++/C#
            let col = if ext == "cs" {
                Color32::from_rgb(132, 94, 194)
            } else if matches!(ext.as_str(), "cpp" | "cc" | "cxx" | "hpp") {
                Color32::from_rgb(0, 118, 198)
            } else {
                Color32::from_rgb(86, 156, 214)
            };
            let s = Stroke::new(1.3_f32, col);
            let mut pts = Vec::with_capacity(7);
            for i in 0..=6 {
                let a = i as f32 * TAU / 6.0 - TAU / 12.0;
                pts.push(center + Vec2::new(a.cos() * 5.2, a.sin() * 5.2));
            }
            p.add(egui::Shape::line(pts, s));
            if matches!(ext.as_str(), "cpp" | "cc" | "cxx" | "hpp" | "cs") {
                p.line_segment(
                    [center + Vec2::new(-2.0, 0.0), center + Vec2::new(2.0, 0.0)],
                    s,
                );
                p.line_segment(
                    [center + Vec2::new(0.0, -2.0), center + Vec2::new(0.0, 2.0)],
                    s,
                );
            } else {
                p.circle_filled(center, 1.8, col);
            }
        }
        "sql" | "db" | "sqlite" => {
            // Database cylinder stack
            let col = Color32::from_rgb(230, 162, 60);
            let s = Stroke::new(1.1_f32, col);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(8.6, 8.6)),
                Rounding::same(2.6),
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-4.3, -1.3),
                    center + Vec2::new(4.3, -1.3),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-4.3, 1.6), center + Vec2::new(4.3, 1.6)],
                s,
            );
        }
        "java" | "kt" | "kts" => {
            // Coffee cup (Java) / geometric diamond (Kotlin)
            if ext == "java" {
                let col = Color32::from_rgb(229, 108, 66);
                let s = Stroke::new(1.15_f32, col);
                p.rect_stroke(
                    Rect::from_center_size(center + Vec2::new(-0.5, 1.6), Vec2::new(6.8, 5.4)),
                    Rounding::same(1.5),
                    s,
                );
                p.line_segment(
                    [
                        center + Vec2::new(-1.8, -4.4),
                        center + Vec2::new(-1.8, -2.0),
                    ],
                    s,
                );
                p.line_segment(
                    [center + Vec2::new(0.8, -4.4), center + Vec2::new(0.8, -2.0)],
                    s,
                );
                p.line_segment(
                    [center + Vec2::new(3.0, 0.2), center + Vec2::new(4.4, 1.6)],
                    s,
                );
                p.line_segment(
                    [center + Vec2::new(4.4, 1.6), center + Vec2::new(3.0, 3.0)],
                    s,
                );
            } else {
                let col = Color32::from_rgb(169, 123, 255);
                let r = Rect::from_center_size(center, Vec2::splat(8.8));
                p.rect_stroke(r, Rounding::same(1.0), Stroke::new(1.15_f32, col));
                p.line_segment([r.right_top(), r.left_bottom()], Stroke::new(1.25_f32, col));
                p.line_segment([r.center(), r.right_bottom()], Stroke::new(1.25_f32, col));
            }
        }
        "go" => {
            // Cyan horizontal speed capsule + dot
            let col = Color32::from_rgb(0, 173, 216);
            let s = Stroke::new(1.3_f32, col);
            p.circle_stroke(center + Vec2::new(1.0, 0.0), 3.8, s);
            p.line_segment(
                [
                    center + Vec2::new(-5.2, -1.6),
                    center + Vec2::new(-2.8, -1.6),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-4.8, 1.6), center + Vec2::new(-2.4, 1.6)],
                s,
            );
        }
        "rb" => {
            // Ruby red gem polygon
            let col = Color32::from_rgb(204, 52, 45);
            let s = Stroke::new(1.2_f32, col);
            let pts = [
                center + Vec2::new(-3.0, -3.5),
                center + Vec2::new(3.0, -3.5),
                center + Vec2::new(5.0, -0.8),
                center + Vec2::new(0.0, 4.4),
                center + Vec2::new(-5.0, -0.8),
                center + Vec2::new(-3.0, -3.5),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], s);
            }
            p.line_segment(
                [
                    center + Vec2::new(-5.0, -0.8),
                    center + Vec2::new(5.0, -0.8),
                ],
                s,
            );
        }
        "lua" => {
            // Deep blue crescent moon + satellite dot
            let col = Color32::from_rgb(90, 120, 220);
            p.circle_filled(center + Vec2::new(-0.6, 0.4), 4.0, col);
            p.circle_filled(center + Vec2::new(3.8, -3.6), 1.3, col);
        }
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" => {
            // Picture frame with mountain & sun
            let col = Color32::from_rgb(138, 198, 130);
            let s = Stroke::new(1.1_f32, col);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(10.8, 9.0)),
                Rounding::same(1.3),
                s,
            );
            p.circle_filled(center + Vec2::new(-2.4, -1.6), 1.15, col);
            p.line_segment(
                [
                    center + Vec2::new(-3.8, 3.0),
                    center + Vec2::new(-0.5, -0.2),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-0.5, -0.2), center + Vec2::new(1.8, 1.8)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(1.8, 1.8), center + Vec2::new(3.8, 0.2)],
                s,
            );
        }
        "exe" | "dll" | "so" | "bin" | "msi" => {
            // Binary/executable steel-blue chip icon
            let col = Color32::from_rgb(120, 175, 225);
            let s = Stroke::new(1.15_f32, col);
            let core = Rect::from_center_size(center, Vec2::splat(6.6));
            p.rect_stroke(core, Rounding::same(1.1), s);
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(2.8)),
                Rounding::same(0.5),
                col,
            );
            for d in [-1.8_f32, 1.8] {
                p.line_segment(
                    [center + Vec2::new(d, -3.3), center + Vec2::new(d, -5.0)],
                    s,
                );
                p.line_segment([center + Vec2::new(d, 3.3), center + Vec2::new(d, 5.0)], s);
                p.line_segment(
                    [center + Vec2::new(-3.3, d), center + Vec2::new(-5.0, d)],
                    s,
                );
                p.line_segment([center + Vec2::new(3.3, d), center + Vec2::new(5.0, d)], s);
            }
        }
        "zip" | "rar" | "7z" | "tar" | "gz" => {
            // Archive box with zipper teeth
            let col = Color32::from_rgb(218, 172, 76);
            let s = Stroke::new(1.15_f32, col);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.6, 10.6)),
                Rounding::same(1.2),
                s,
            );
            for (idx, dy) in [-3.4_f32, -1.2, 1.0, 3.2].into_iter().enumerate() {
                let dx = if idx % 2 == 0 { -1.0 } else { 1.0 };
                p.rect_filled(
                    Rect::from_center_size(center + Vec2::new(dx * 0.6, dy), Vec2::new(2.4, 1.1)),
                    Rounding::ZERO,
                    col,
                );
            }
        }
        "pdf" => {
            // Crimson document with folded corner and accent band
            let col = Color32::from_rgb(220, 68, 62);
            let s = Stroke::new(1.15_f32, col);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.4, 11.2)),
                Rounding::same(1.2),
                s,
            );
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(0.0, 1.4), Vec2::new(6.8, 2.8)),
                Rounding::same(0.7),
                col,
            );
        }
        _ => {
            // Generic folded document icon
            let s = Stroke::new(1.1_f32, Color32::from_rgb(155, 155, 148));
            let r = Rect::from_center_size(center, Vec2::new(9.5, 11.5));
            let fold = 3.0;
            let pts = [
                r.left_top(),
                Pos2::new(r.right() - fold, r.top()),
                Pos2::new(r.right(), r.top() + fold),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], s);
            }
            p.line_segment(
                [
                    Pos2::new(r.right() - fold, r.top()),
                    Pos2::new(r.right() - fold, r.top() + fold),
                ],
                s,
            );
            p.line_segment(
                [
                    Pos2::new(r.right() - fold, r.top() + fold),
                    Pos2::new(r.right(), r.top() + fold),
                ],
                s,
            );
        }
    }
}

