use crate::app::ai::AiModel;
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Order, Pos2, Rect,
    RichText, Rounding, Sense, Stroke, Vec2,
};
use crate::app::settings::*;
use crate::app::settings::ui::*;
impl EditorSettings {
const PROVIDER_PRESETS: [(&str, &str, &str); 15] = [
    ("OpenCode", "https://opencode.ai/inference/openai/v1", "opencode"),
    ("OpenAI", "https://api.openai.com/v1", "openai"),
    ("Anthropic", "https://api.anthropic.com/v1", "anthropic"),
    ("Google Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "openai"),
    ("OpenRouter", "https://openrouter.ai/api/v1", "openai"),
    ("DeepSeek", "https://api.deepseek.com/v1", "openai"),
    ("Groq", "https://api.groq.com/openai/v1", "openai"),
    ("Mistral", "https://api.mistral.ai/v1", "openai"),
    ("xAI (Grok)", "https://api.x.ai/v1", "openai"),
    ("Together AI", "https://api.together.xyz/v1", "openai"),
    ("Fireworks AI", "https://api.fireworks.ai/inference/v1", "openai"),
    ("Perplexity", "https://api.perplexity.ai", "openai"),
    ("Ollama (Local)", "http://localhost:11434/v1", "ollama"),
    ("LM Studio (Local)", "http://localhost:1234/v1", "openai"),
    ("vLLM (Local)", "http://localhost:8000/v1", "openai"),
];

/// Default free OpenCode models: `(model_id, enabled_by_default, reasoning, images)`.
const OPENCODE_FREE_MODELS: [(&str, bool, bool, bool); 10] = [
    ("big-pickle", true, true, false),
    ("deepseek-v4.1-flash-free", true, true, true),
    ("flint-v1.1-free", false, true, false),
    ("hy4-flash-free", false, true, true),
    ("iceman-free", false, true, false),
    ("jev-1.13-free", false, false, true),
    ("mimo-v2.6-flash-free", false, true, false),
    ("muse-ember-1.1-free", false, true, false),
    ("nemotron-3.5-lightning-free", false, false, false),
    ("nemotron-3.5-super-vl-free", false, false, true),
];

    /// Renders the centered "Add custom AI provider" modal matching the user's screenshot.
    pub fn draw_model_modal(&mut self, ctx: &egui::Context) {
        if !self.model_modal_open {
            return;
        }
        if let Some(rx) = &self.detected_models_rx {
            match rx.try_recv() {
                Ok(Ok(models)) => {
                    self.detecting_models = false;
                    for m in models {
                        if !self.draft_models.iter().any(|dm| dm.id == m) {
                            let (reasoning, images) = if self.draft_api_format == "opencode" {
                                Self::OPENCODE_FREE_MODELS
                                    .iter()
                                    .find(|(mid, _, _, _)| *mid == m.as_str())
                                    .map(|(_, _, r, im)| (*r, *im))
                                    .unwrap_or((self.draft_reasoning, self.draft_images))
                            } else {
                                (self.draft_reasoning, self.draft_images)
                            };
                            self.draft_models.push(StagedModel {
                                id: m,
                                reasoning,
                                images,
                            });
                        }
                    }
                    self.detected_models.clear();
                    self.detected_models_rx = None;
                    self.draft_error = None;
                }
                Ok(Err(err)) => {
                    self.detecting_models = false;
                    self.detected_models_rx = None;
                    self.draft_error = Some(err);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.detecting_models = false;
                    self.detected_models_rx = None;
                }
            }
        }
        let popup_flag_id_esc = Id::new("provider_suggest_open");
        let suggest_open_now = ctx.data(|d| d.get_temp::<bool>(popup_flag_id_esc).unwrap_or(false));
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if suggest_open_now {
                ctx.data_mut(|d| d.insert_temp(popup_flag_id_esc, false));
            } else {
                self.model_modal_open = false;
                self.detecting_models = false;
                self.detected_models_rx = None;
                self.draft_api_key.clear();
                ctx.data_mut(|d| d.insert_temp(popup_flag_id_esc, false));
                return;
            }
        }

        let accent = self.accent_color();
        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("ai_model_modal_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen.left_top())
            .show(ctx, |ui| {
                let (br, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    br,
                    Rounding::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 145),
                );
            });

        let modal_w = 520.0_f32.min(screen.width() - 48.0);
        let is_edit = self.editing_model_idx.is_some();
        let mut close_modal = false;
        let mut save_provider = false;

        egui::Area::new(Id::new("ai_model_modal_card"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(theme::palette().bg_popup)
                    .stroke(Stroke::new(1.0_f32, theme::palette().border_strong))
                    .rounding(Rounding::same(14.0))
                    .shadow(egui::Shadow {
                        offset: Vec2::new(0.0, 10.0),
                        blur: 28.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(if theme::palette().is_light { 60 } else { 150 }),
                    })
                    .inner_margin(Margin::symmetric(24.0, 20.0))
                    .show(ui, |ui| {
                        ui.set_width(modal_w);

                        // Header
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(if is_edit {
                                        "Edit custom AI provider"
                                    } else {
                                        "Add custom AI provider"
                                    })
                                    .size(16.0)
                                    .strong()
                                    .color(theme::palette().text_bright),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new("Connect OpenAI, Responses, Anthropic, OpenCode, or Ollama endpoints.")
                                        .size(11.5)
                                        .color(theme::palette().text_muted),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                let (xr, xresp) =
                                    ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                                if xresp.hovered() {
                                    ui.painter().rect_filled(
                                        xr,
                                        Rounding::same(5.0),
                                        theme::palette().bg_hover,
                                    );
                                }
                                icons::draw_close_x(
                                    ui,
                                    xr.center(),
                                    4.4,
                                    if xresp.hovered() {
                                        theme::palette().text_bright
                                    } else {
                                        theme::palette().text_muted
                                    },
                                );
                                if xresp.clicked() {
                                    close_modal = true;
                                }
                            });
                        });

                        ui.add_space(14.0);

                        // Row 1: Provider name with inline code-suggestion-style popup
                        ui.label(
                            RichText::new("Provider name")
                                .size(11.8)
                                .strong()
                                .color(theme::palette().text_bright),
                        );
                        ui.add_space(4.0);
                        let pname_id = Id::new("modal_provider_name");
                        let pname_resp = draw_modal_input(
                            ui,
                            "modal_provider_name",
                            &mut self.draft_provider,
                            "Type or pick a provider (e.g. OpenCode, OpenAI, Groq)...",
                            modal_w,
                            false,
                            accent,
                        );
                        let popup_flag_id = Id::new("provider_suggest_open");
                        let mut popup_open = ui.ctx().data(|d| d.get_temp::<bool>(popup_flag_id).unwrap_or(false));
                        if !is_edit && (pname_resp.has_focus() || pname_resp.clicked()) {
                            popup_open = true;
                        }
                        if is_edit || ui.input(|i| i.key_pressed(Key::Escape)) {
                            popup_open = false;
                        }
                        if popup_open && !is_edit {
                            let q = self.draft_provider.trim().to_lowercase();
                            let matches: Vec<_> = Self::PROVIDER_PRESETS
                                .iter()
                                .filter(|(name, _, _)| q.is_empty() || name.to_lowercase().contains(&q))
                                .collect();
                            if !matches.is_empty() {
                                let enter_pick = pname_resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                                let mut picked: Option<(&str, &str, &str)> = None;
                                if enter_pick {
                                    picked = Some(*matches[0]);
                                }
                                let pop_pos = Pos2::new(
                                    pname_resp.rect.left() - 10.0,
                                    pname_resp.rect.bottom() + 10.0,
                                );
                                // Match outer width of draw_modal_input exactly:
                                // modal_w = stroke (1.0*2) + inner_margin (4.0*2) + pop_inner_w.
                                let pop_inner_w = (modal_w - 10.0).max(120.0);
                                let row_w = (pop_inner_w - 12.0).max(80.0);
                                let pop_resp = egui::Area::new(Id::new("provider_suggest_popup"))
                                    .order(Order::Tooltip)
                                    .fixed_pos(pop_pos)
                                    .show(ctx, |ui| {
                                        Frame::none()
                                            .fill(theme::palette().bg_popup)
                                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(72, 72, 62)))
                                            .rounding(Rounding::same(8.0))
                                            .shadow(egui::Shadow {
                                                offset: Vec2::new(0.0, 6.0),
                                                blur: 16.0,
                                                spread: 0.0,
                                                color: Color32::from_black_alpha(130),
                                            })
                                            .inner_margin(Margin::symmetric(4.0, 4.0))
                                            .show(ui, |ui| {
                                                ui.set_min_width(pop_inner_w);
                                                ui.set_max_width(pop_inner_w);
                                                egui::ScrollArea::vertical()
                                                    .id_salt("provider_presets_scroll")
                                                    .max_height(160.0)
                                                    .show(ui, |ui| {
                                                        ui.set_max_width(pop_inner_w);
                                                        for (idx, &(name, url, fmt)) in matches.iter().enumerate() {
                                                            let is_first = idx == 0;
                                                            let (rr, rresp) = ui.allocate_exact_size(
                                                                Vec2::new(row_w, 26.0),
                                                                Sense::click(),
                                                            );
                                                            if rresp.hovered() || is_first {
                                                                ui.painter().rect_filled(
                                                                    rr,
                                                                    Rounding::same(5.0),
                                                                    if rresp.hovered() {
                                                                        theme::palette().bg_hover
                                                                    } else {
                                                                        Color32::from_rgb(42, 42, 36)
                                                                    },
                                                                );
                                                            }
                                                            ui.painter().text(
                                                                Pos2::new(rr.left() + 10.0, rr.center().y),
                                                                Align2::LEFT_CENTER,
                                                                name,
                                                                FontId::proportional(12.2),
                                                                if rresp.hovered() || is_first {
                                                                    theme::palette().text_bright
                                                                } else {
                                                                    theme::palette().text_primary
                                                                },
                                                            );
                                                            if is_first && pname_resp.has_focus() {
                                                                ui.painter().text(
                                                                    Pos2::new(rr.right() - 10.0, rr.center().y),
                                                                    Align2::RIGHT_CENTER,
                                                                    "Enter",
                                                                    FontId::proportional(10.0),
                                                                    theme::palette().text_dim,
                                                                );
                                                            }
                                                            if rresp.clicked() {
                                                                picked = Some((name, url, fmt));
                                                            }
                                                        }
                                                    });
                                            });
                                    });
                                ctx.move_to_top(pop_resp.response.layer_id);
                                if let Some((name, url, fmt)) = picked {
                                    self.draft_provider = name.to_string();
                                    self.draft_endpoint = url.to_string();
                                    self.draft_api_format = fmt.to_string();
                                    self.detected_models.clear();
                                    if fmt == "opencode" {
                                        for &(id, enabled, reasoning, images) in &Self::OPENCODE_FREE_MODELS {
                                            if enabled && !self.draft_models.iter().any(|dm| dm.id == id) {
                                                self.draft_models.push(StagedModel {
                                                    id: id.to_string(),
                                                    reasoning,
                                                    images,
                                                });
                                            }
                                        }
                                    }
                                    self.draft_error = None;
                                    popup_open = false;
                                    ui.ctx().memory_mut(|m| m.surrender_focus(pname_id));
                                }
                            } else {
                                popup_open = false;
                            }
                        }
                        ui.ctx().data_mut(|d| d.insert_temp(popup_flag_id, popup_open));

                        ui.add_space(12.0);

                        // Row 2: Base URL / Endpoint
                        ui.label(
                            RichText::new("Base URL")
                                .size(11.8)
                                .strong()
                                .color(theme::palette().text_bright),
                        );
                        ui.add_space(4.0);
                        let url_hint = match self.draft_api_format.as_str() {
                            "anthropic" => "https://api.anthropic.com/v1",
                            "ollama" | "ollama-generate" => "http://localhost:11434",
                            "opencode" => "https://opencode.ai/inference/openai/v1",
                            _ => "https://api.example.com/v1",
                        };
                        draw_modal_input(
                            ui,
                            "modal_base_url",
                            &mut self.draft_endpoint,
                            url_hint,
                            modal_w,
                            false,
                            accent,
                        );
                        ui.add_space(3.0);
                        let suffix_hint = match self.draft_api_format.as_str() {
                            "openai-responses" => "Appends /responses if not already present.",
                            "anthropic" => "Appends /messages if not already present.",
                            "ollama" => "Appends /api/chat if not already present.",
                            "ollama-generate" => "Appends /api/generate if not already present.",
                            _ => "Appends /chat/completions if not already present.",
                        };
                        ui.label(
                            RichText::new(suffix_hint)
                                .size(10.8)
                                .color(theme::palette().text_dim),
                        );

                        ui.add_space(12.0);

                        // Row 3: API key + Required pill + Eye icon inside right
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("API key")
                                    .size(11.8)
                                    .strong()
                                    .color(theme::palette().text_bright),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let is_local_fmt = matches!(
                                    self.draft_api_format.as_str(),
                                    "ollama" | "ollama-generate"
                                ) || self.draft_endpoint.contains("127.0.0.1")
                                    || self.draft_endpoint.contains("localhost");
                                let badge_txt = if is_local_fmt { "Optional" } else { "Required" };
                                let badge_col = if is_local_fmt { theme::palette().text_muted } else { accent };
                                let og = ui.painter().layout_no_wrap(
                                    badge_txt.to_string(),
                                    FontId::proportional(10.5),
                                    badge_col,
                                );
                                let (or, _) = ui.allocate_exact_size(
                                    Vec2::new(og.size().x + 14.0, 18.0),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    or,
                                    Rounding::same(9.0),
                                    Color32::from_rgba_unmultiplied(badge_col.r(), badge_col.g(), badge_col.b(), 28),
                                );
                                ui.painter().rect_stroke(
                                    or,
                                    Rounding::same(9.0),
                                    Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(badge_col.r(), badge_col.g(), badge_col.b(), 90),
                                    ),
                                );
                                ui.painter().galley(
                                    Pos2::new(
                                        or.center().x - og.size().x * 0.5,
                                        or.center().y - og.size().y * 0.5,
                                    ),
                                    og,
                                    badge_col,
                                );
                            });
                        });
                        ui.add_space(4.0);
                        {
                            let fid = Id::new("modal_api_key");
                            let has_focus = ui.memory(|m| m.has_focus(fid));
                            let (kr, _) = ui.allocate_exact_size(
                                Vec2::new(modal_w, 34.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                kr,
                                Rounding::same(8.0),
                                theme::palette().bg_input,
                            );
                            ui.painter().rect_stroke(
                                kr,
                                Rounding::same(8.0),
                                Stroke::new(
                                    1.0_f32,
                                    if has_focus {
                                        accent
                                    } else {
                                        theme::palette().border_strong
                                    },
                                ),
                            );
                            let inner = Rect::from_min_max(
                                Pos2::new(kr.left() + 10.0, kr.top() + 2.0),
                                Pos2::new(kr.right() - 32.0, kr.bottom() - 2.0),
                            );
                            let mut sub = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(inner)
                                    .layout(Layout::left_to_right(Align::Center)),
                            );
                            sub.set_clip_rect(inner);
                            let show_plain = self.draft_show_key && !self.sec_mask_api_keys_in_ui;
                            sub.add_sized(
                                [inner.width(), 20.0],
                                egui::TextEdit::singleline(&mut self.draft_api_key)
                                    .id(fid)
                                    .desired_width(inner.width())
                                    .clip_text(true)
                                    .password(!show_plain)
                                    .hint_text("Enter an API key")
                                    .frame(false),
                            );
                            let eye_r = Rect::from_center_size(
                                Pos2::new(kr.right() - 16.0, kr.center().y),
                                Vec2::splat(22.0),
                            );
                            let eye_resp =
                                ui.interact(eye_r, Id::new("modal_api_eye"), Sense::click());
                            if self.sec_mask_api_keys_in_ui {
                                icons::draw_lock_icon(
                                    ui,
                                    eye_r.center(),
                                    theme::palette().text_dim,
                                );
                                eye_resp.on_hover_text("API key reveal disabled (Security & Privacy)");
                            } else {
                                icons::draw_eye_icon(
                                    ui,
                                    eye_r.center(),
                                    show_plain,
                                    if eye_resp.hovered() {
                                        theme::palette().text_bright
                                    } else {
                                        theme::palette().text_muted
                                    },
                                );
                                if eye_resp.on_hover_text("Show / Hide API key").clicked() {
                                    self.draft_show_key = !self.draft_show_key;
                                }
                            }
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let btn_lbl = if self.detecting_models {
                                "Detecting models..."
                            } else {
                                "Detect Models"
                            };
                            let detect_btn = egui::Button::new(
                                RichText::new(btn_lbl).size(11.5).color(theme::palette().text_bright),
                            )
                            .fill(theme::palette().bg_input)
                            .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.6)))
                            .rounding(Rounding::same(6.0));
                            if ui
                                .add_enabled(!self.detecting_models && !self.draft_endpoint.trim().is_empty(), detect_btn)
                                .clicked()
                            {
                                self.detecting_models = true;
                                self.draft_error = None;
                                let endpoint = self.draft_endpoint.trim().trim_end_matches('/').to_string();
                                let api_key = self.draft_api_key.trim().to_string();
                                let fmt = self.draft_api_format.clone();
                                let (tx, rx) = std::sync::mpsc::channel();
                                self.detected_models_rx = Some(rx);
                                std::thread::spawn(move || {
                                    let url = format!("{endpoint}/models");
                                    let low_url = url.to_ascii_lowercase();
                                    let res = if !(low_url.starts_with("http://") || low_url.starts_with("https://")) {
                                        Err("Endpoint URL must start with http:// or https://".to_string())
                                    } else {
                                        let esc = |s: &str| {
                                            s.replace('\\', "\\\\")
                                                .replace('"', "\\\"")
                                                .replace(['\r', '\n', '\0'], "")
                                        };
                                        let mut cfg = format!("url = \"{}\"\nmax-time = 12\nsilent\nshow-error\n", esc(&url));
                                        if !api_key.is_empty() {
                                            if fmt == "anthropic" {
                                                cfg.push_str(&format!("header = \"x-api-key: {}\"\n", esc(&api_key)));
                                                cfg.push_str("header = \"anthropic-version: 2023-06-01\"\n");
                                            } else {
                                                cfg.push_str(&format!("header = \"Authorization: Bearer {}\"\n", esc(&api_key)));
                                            }
                                        }
                                        let spawned = crate::app::editor::python::silent_command("curl.exe")
                                            .args(["-K", "-"])
                                            .stdin(std::process::Stdio::piped())
                                            .stdout(std::process::Stdio::piped())
                                            .stderr(std::process::Stdio::piped())
                                            .spawn()
                                            .and_then(|mut ch| {
                                                use std::io::Write;
                                                if let Some(mut stdin) = ch.stdin.take() {
                                                    let _ = stdin.write_all(cfg.as_bytes());
                                                }
                                                ch.wait_with_output()
                                            });
                                        match spawned {
                                        Ok(out) if out.status.success() => {
                                            let body = String::from_utf8_lossy(&out.stdout);
                                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                                                let mut ids = Vec::new();
                                                if let Some(arr) = v.get("data").and_then(|d| d.as_array()) {
                                                    for item in arr {
                                                        if let Some(id) = item.get("id").and_then(|s| s.as_str()) {
                                                            ids.push(id.to_string());
                                                        }
                                                    }
                                                } else if let Some(arr) = v.get("models").and_then(|d| d.as_array()) {
                                                    for item in arr {
                                                        if let Some(id) = item.get("name").or_else(|| item.get("id")).and_then(|s| s.as_str()) {
                                                            ids.push(id.trim_start_matches("models/").to_string());
                                                        }
                                                    }
                                                }
                                                if ids.is_empty() {
                                                    Err("No models found in response.".to_string())
                                                } else {
                                                    ids.sort();
                                                    Ok(ids)
                                                }
                                            } else {
                                                Err("Invalid JSON response from /models".to_string())
                                            }
                                        }
                                        Ok(out) => Err(format!("HTTP/curl error: {}", String::from_utf8_lossy(&out.stderr))),
                                        Err(e) => Err(format!("Failed to run curl.exe: {e}")),
                                        }
                                    };
                                    let _ = tx.send(res);
                                });
                            }
                            if !self.detected_models.is_empty() {
                                if ui.small_button("Select All").clicked() {
                                    for (_, c) in &mut self.detected_models {
                                        *c = true;
                                    }
                                }
                                if ui.small_button("None").clicked() {
                                    for (_, c) in &mut self.detected_models {
                                        *c = false;
                                    }
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Required for external API providers.")
                                .size(11.0)
                                .color(theme::palette().text_dim),
                        );

                        ui.add_space(12.0);
                        draw_row_divider(ui, theme::palette().divider);
                        ui.add_space(12.0);

                        // Models section table card (matching reference screenshot 3!)
                        ui.label(
                            RichText::new("Models")
                                .size(12.2)
                                .strong()
                                .color(theme::palette().text_bright),
                        );
                        ui.label(
                            RichText::new("Add each model ID exposed by this endpoint.")
                                .size(11.2)
                                .color(theme::palette().text_dim),
                        );
                        ui.add_space(8.0);

                        Frame::none()
                            .fill(theme::palette().bg_card)
                            .stroke(Stroke::new(1.0_f32, theme::palette().border))
                            .rounding(Rounding::same(9.0))
                            .inner_margin(Margin::symmetric(12.0, 10.0))
                            .show(ui, |ui| {
                                ui.set_width(modal_w - 24.0);
                                // Table header
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [modal_w - 220.0, 18.0],
                                        egui::Label::new(
                                            RichText::new("Model ID")
                                                .size(11.2)
                                                .strong()
                                                .color(theme::palette().text_primary),
                                        ),
                                    );
                                    ui.add_sized(
                                        [62.0, 18.0],
                                        egui::Label::new(
                                            RichText::new("Reasoning")
                                                .size(11.0)
                                                .color(theme::palette().text_muted),
                                        ),
                                    );
                                    ui.add_sized(
                                        [48.0, 18.0],
                                        egui::Label::new(
                                            RichText::new("Images")
                                                .size(11.0)
                                                .color(theme::palette().text_muted),
                                        ),
                                    );
                                });
                                ui.add_space(4.0);

                                // Existing staged models (scrollable so large provider lists stay usable)
                                let mut remove_staged: Option<usize> = None;
                                egui::ScrollArea::vertical()
                                    .id_salt("modal_draft_models_scroll")
                                    .max_height(220.0)
                                    .show(ui, |ui| {
                                        for (si, sm) in self.draft_models.iter().enumerate() {
                                            ui.horizontal(|ui| {
                                                ui.add_sized(
                                                    [modal_w - 220.0, 22.0],
                                                    egui::Label::new(
                                                        RichText::new(&sm.id)
                                                            .size(11.6)
                                                            .monospace()
                                                            .color(accent),
                                                    ),
                                                );
                                                ui.add_sized(
                                                    [62.0, 22.0],
                                                    egui::Label::new(
                                                        RichText::new(if sm.reasoning { "Yes" } else { "—" })
                                                            .size(11.0)
                                                            .color(theme::palette().text_muted),
                                                    ),
                                                );
                                                ui.add_sized(
                                                    [48.0, 22.0],
                                                    egui::Label::new(
                                                        RichText::new(if sm.images { "Yes" } else { "—" })
                                                            .size(11.0)
                                                            .color(theme::palette().text_muted),
                                                    ),
                                                );
                                                if ui.small_button("×").clicked() {
                                                    remove_staged = Some(si);
                                                }
                                            });
                                        }
                                    });
                                if let Some(si) = remove_staged {
                                    self.draft_models.remove(si);
                                }

                                // Add new model ID row
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    let iw = (modal_w - 226.0).max(120.0);
                                    draw_modal_input(
                                        ui,
                                        "modal_model_id_input",
                                        &mut self.draft_model_input,
                                        "e.g. gpt-4o-mini",
                                        iw,
                                        false,
                                        accent,
                                    );
                                    ui.add_space(10.0);
                                    let draw_vis_check = |ui: &mut egui::Ui, val: &mut bool, tip: &str| {
                                        let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                                        let fill = if *val {
                                            accent
                                        } else if cresp.hovered() {
                                            theme::palette().bg_hover
                                        } else {
                                            theme::palette().bg_input
                                        };
                                        let stroke_col = if *val {
                                            accent
                                        } else if cresp.hovered() {
                                            theme::palette().text_muted
                                        } else {
                                            Color32::from_rgb(86, 86, 76)
                                        };
                                        ui.painter().rect_filled(cr, Rounding::same(4.0), fill);
                                        ui.painter().rect_stroke(cr, Rounding::same(4.0), Stroke::new(1.0_f32, stroke_col));
                                        if *val {
                                            let p = ui.painter();
                                            let s = Stroke::new(2.0_f32, Color32::from_rgb(20, 20, 18));
                                            p.line_segment(
                                                [Pos2::new(cr.left() + 4.5, cr.center().y + 0.5), Pos2::new(cr.center().x - 1.0, cr.bottom() - 4.5)],
                                                s,
                                            );
                                            p.line_segment(
                                                [Pos2::new(cr.center().x - 1.0, cr.bottom() - 4.5), Pos2::new(cr.right() - 4.0, cr.top() + 5.0)],
                                                s,
                                            );
                                        }
                                        if cresp.on_hover_text(tip).clicked() {
                                            *val = !*val;
                                        }
                                    };
                                    draw_vis_check(ui, &mut self.draft_reasoning, "Supports reasoning");
                                    ui.add_space(34.0);
                                    draw_vis_check(ui, &mut self.draft_images, "Supports images");
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let add_btn = egui::Button::new(
                                            RichText::new("+ Add")
                                                .size(11.4)
                                                .color(theme::palette().text_bright),
                                        )
                                        .fill(theme::palette().bg_hover)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            theme::palette().border_strong,
                                        ))
                                        .rounding(Rounding::same(6.0));
                                        if ui.add_sized([58.0, 28.0], add_btn).clicked() {
                                            let mid = self.draft_model_input.trim().to_string();
                                            if !mid.is_empty() && !self.draft_models.iter().any(|dm| dm.id == mid) {
                                                self.draft_models.push(StagedModel {
                                                    id: mid,
                                                    reasoning: self.draft_reasoning,
                                                    images: self.draft_images,
                                                });
                                                self.draft_model_input.clear();
                                                self.draft_reasoning = false;
                                                self.draft_images = false;
                                                self.draft_error = None;
                                            }
                                        }
                                    });
                                });
                            });

                        if let Some(err) = &self.draft_error {
                            ui.add_space(8.0);
                            ui.label(RichText::new(err).size(11.4).color(theme::ACCENT_RED));
                        }

                        ui.add_space(16.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let dark_fg = theme::contrast_fg(accent);
                            let save_btn = egui::Button::new(
                                RichText::new(if is_edit {
                                    "Save Provider"
                                } else {
                                    "Add AI Provider"
                                })
                                .size(12.4)
                                .strong()
                                .color(dark_fg),
                            )
                            .fill(accent)
                            .rounding(Rounding::same(8.0));
                            if ui.add_sized([124.0, 32.0], save_btn).clicked() {
                                save_provider = true;
                            }
                            ui.add_space(8.0);
                            let back_btn = egui::Button::new(
                                RichText::new("Back")
                                    .size(12.2)
                                    .color(theme::palette().text_primary),
                            )
                            .fill(theme::palette().bg_input)
                            .stroke(Stroke::new(1.0_f32, theme::palette().border_strong))
                            .rounding(Rounding::same(8.0));
                            if ui.add_sized([68.0, 32.0], back_btn).clicked() {
                                close_modal = true;
                            }
                        });
                    });
            });

        if save_provider {
            let provider = self.draft_provider.trim().to_string();
            let endpoint = self.draft_endpoint.trim().to_string();
            let api_key = self.draft_api_key.trim().to_string();
            let api_format = self.draft_api_format.clone();
            for (id, checked) in &self.detected_models {
                if *checked && !self.draft_models.iter().any(|m| m.id == *id) {
                    let (reasoning, images) = if api_format == "opencode" {
                        Self::OPENCODE_FREE_MODELS
                            .iter()
                            .find(|(mid, _, _, _)| *mid == id.as_str())
                            .map(|(_, _, r, im)| (*r, *im))
                            .unwrap_or((self.draft_reasoning, self.draft_images))
                    } else {
                        (self.draft_reasoning, self.draft_images)
                    };
                    self.draft_models.push(StagedModel {
                        id: id.clone(),
                        reasoning,
                        images,
                    });
                }
            }
            let typed_model = self.draft_model_input.trim().to_string();
            if !typed_model.is_empty() {
                self.draft_models.push(StagedModel {
                    id: typed_model,
                    reasoning: self.draft_reasoning,
                    images: self.draft_images,
                });
                self.draft_model_input.clear();
            }

            if provider.is_empty() || endpoint.is_empty() || self.draft_models.is_empty() {
                self.draft_error = Some(
                    "Please enter a Provider name, Base URL, and at least one Model ID."
                        .to_string(),
                );
            } else {
                if let Some(idx) = self.editing_model_idx {
                    let first = self.draft_models.remove(0);
                    if let Some(slot) = self.ai_config.models.get_mut(idx) {
                        *slot = AiModel {
                            provider: provider.clone(),
                            endpoint: endpoint.clone(),
                            api_key: api_key.clone(),
                            model: first.id,
                            api_format: api_format.clone(),
                            reasoning: first.reasoning,
                            images: first.images,
                        };
                    }
                    for extra in self.draft_models.drain(..) {
                        self.ai_config.models.push(AiModel {
                            provider: provider.clone(),
                            endpoint: endpoint.clone(),
                            api_key: api_key.clone(),
                            model: extra.id,
                            api_format: api_format.clone(),
                            reasoning: extra.reasoning,
                            images: extra.images,
                        });
                    }
                } else {
                    for sm in self.draft_models.drain(..) {
                        self.ai_config.models.push(AiModel {
                            provider: provider.clone(),
                            endpoint: endpoint.clone(),
                            api_key: api_key.clone(),
                            model: sm.id,
                            api_format: api_format.clone(),
                            reasoning: sm.reasoning,
                            images: sm.images,
                        });
                    }
                    self.ai_config.active_idx = Some(self.ai_config.models.len().saturating_sub(1));
                }
                self.save_ai_config();
                self.model_modal_open = false;
                self.detecting_models = false;
                self.detected_models_rx = None;
                self.draft_api_key.clear();
                ctx.data_mut(|d| d.insert_temp(Id::new("provider_suggest_open"), false));
            }
        } else if close_modal {
            self.model_modal_open = false;
            self.detecting_models = false;
            self.detected_models_rx = None;
            self.draft_api_key.clear();
            ctx.data_mut(|d| d.insert_temp(Id::new("provider_suggest_open"), false));
        }
    }
}

