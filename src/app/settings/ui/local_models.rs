use crate::app::ai::local::{self, LocalBackend, LocalModelFile, ServerStatus};
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Pos2, Rect,
    RichText, Rounding, Sense, Stroke, Vec2,
};
use crate::app::settings::*;
use crate::app::settings::ui::*;
impl EditorSettings {
    pub(in crate::app::settings) fn draw_local_models_panel(
        &mut self,
        ui: &mut egui::Ui,
        body_w: f32,
        bg_card: Color32,
        card_border: Color32,
        divider_col: Color32,
        accent: Color32,
    ) {
        let dark_fg = theme::contrast_fg(accent);
        let backend = self.local_ai.config.backend;

        // ---------- Per-Model Load Configuration Sub-View ----------
        if let Some(target_model) = self.local_ai.configuring_model.clone() {
            Frame::none()
                .fill(bg_card)
                .stroke(Stroke::new(1.0_f32, card_border))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::symmetric(18.0, 14.0))
                .show(ui, |ui| {
                    ui.set_width(body_w - 36.0);
                    ui.horizontal(|ui| {
                        let (br, bresp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        if bresp.hovered() {
                            ui.painter().rect_filled(br, Rounding::same(6.0), theme::palette().bg_hover);
                        }
                        icons::draw_arrow_left_icon(ui, br.center(), theme::palette().text_primary);
                        if bresp.on_hover_text("Back to Local Models").clicked() {
                            self.local_ai.configuring_model = None;
                        }
                        ui.label(
                            RichText::new(&target_model.display_name)
                                .size(14.5)
                                .strong()
                                .color(theme::palette().text_bright),
                        );
                        ui.label(
                            RichText::new(backend.label())
                                .size(11.0)
                                .color(accent),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(local::format_bytes(target_model.size_bytes))
                                    .size(11.4)
                                    .monospace()
                                    .color(theme::palette().text_primary),
                            );
                        });
                    });

                    ui.add_space(10.0);
                    draw_row_divider(ui, divider_col);
                    ui.add_space(8.0);

                    if backend == LocalBackend::Ollama {
                        ui.label(
                            RichText::new(format!(
                                "Ollama will serve '{}' at http://127.0.0.1:{}/v1/chat/completions.",
                                target_model.model_key, self.local_ai.config.ollama_port
                            ))
                            .size(12.0)
                            .color(theme::palette().text_muted),
                        );
                    } else if backend == LocalBackend::LmStudio {
                        let max_c = target_model.max_ctx.max(4096).min(131072);
                        self.local_ai.config.ctx_size = self.local_ai.config.ctx_size.clamp(512, max_c);
                        draw_setting_row(
                            ui,
                            "Context Length",
                            "Passed to `lms load --context-length`.",
                            |ui| {
                                draw_log_u32_slider(
                                    ui,
                                    "lms_ctx_bar",
                                    &mut self.local_ai.config.ctx_size,
                                    512,
                                    max_c,
                                    accent,
                                );
                            },
                        );
                        draw_row_divider(ui, divider_col);
                        draw_setting_row(
                            ui,
                            "GPU Offload",
                            "Passed to `lms load --gpu` (0% = CPU, 100% = max).",
                            |ui| {
                                let label = if self.local_ai.config.lms_gpu_ratio <= 0.01 {
                                    "off".to_string()
                                } else if self.local_ai.config.lms_gpu_ratio >= 0.99 {
                                    "max".to_string()
                                } else {
                                    format!("{:.0}%", self.local_ai.config.lms_gpu_ratio * 100.0)
                                };
                                draw_value_pill(ui, &label, 58.0);
                                ui.add_space(10.0);
                                if let Some(f) = draw_modern_slider_bar(
                                    ui,
                                    "lms_gpu_bar",
                                    190.0,
                                    self.local_ai.config.lms_gpu_ratio,
                                    accent,
                                ) {
                                    self.local_ai.config.lms_gpu_ratio = (f * 10.0).round() / 10.0;
                                }
                            },
                        );
                    } else {
                        draw_setting_row(
                            ui,
                            "Context Length",
                            "Tokens kept in memory during generation (-c).",
                            |ui| {
                                draw_log_u32_slider(
                                    ui,
                                    "llama_ctx_bar",
                                    &mut self.local_ai.config.ctx_size,
                                    512,
                                    32768,
                                    accent,
                                );
                            },
                        );
                        draw_row_divider(ui, divider_col);
                        draw_setting_row(
                            ui,
                            "GPU Offload",
                            "Layers offloaded to Vulkan/CUDA GPU (-ngl).",
                            |ui| {
                                let lbl = self.local_ai.config.gpu_layers.to_string();
                                draw_value_pill(ui, &lbl, 58.0);
                                ui.add_space(10.0);
                                let frac = (self.local_ai.config.gpu_layers as f32 / 99.0).clamp(0.0, 1.0);
                                if let Some(f) = draw_modern_slider_bar(ui, "llama_gpu_bar", 190.0, frac, accent) {
                                    self.local_ai.config.gpu_layers = (f * 99.0).round() as i32;
                                }
                            },
                        );
                        draw_row_divider(ui, divider_col);
                        draw_setting_row(
                            ui,
                            "CPU Thread Pool Size",
                            "Threads used during inference (-t).",
                            |ui| {
                                let lbl = self.local_ai.config.cpu_threads.to_string();
                                draw_value_pill(ui, &lbl, 58.0);
                                ui.add_space(10.0);
                                let frac = ((self.local_ai.config.cpu_threads.saturating_sub(1)) as f32 / 31.0).clamp(0.0, 1.0);
                                if let Some(f) = draw_modern_slider_bar(ui, "llama_cpu_bar", 190.0, frac, accent) {
                                    self.local_ai.config.cpu_threads = 1 + (f * 31.0).round() as u32;
                                }
                            },
                        );
                        draw_row_divider(ui, divider_col);
                        draw_setting_row(
                            ui,
                            "Evaluation Batch Size",
                            "Logical batch size for prompt processing (-b).",
                            |ui| {
                                ui.horizontal(|ui| {
                                    for b in [256_u32, 512, 1024, 2048] {
                                        ui.selectable_value(&mut self.local_ai.config.batch_size, b, b.to_string());
                                    }
                                });
                            },
                        );
                        draw_row_divider(ui, divider_col);
                        draw_setting_row(
                            ui,
                            "Physical Batch Size",
                            "Micro-batch size (-ub).",
                            |ui| {
                                ui.horizontal(|ui| {
                                    for b in [128_u32, 256, 512, 1024] {
                                        ui.selectable_value(&mut self.local_ai.config.ubatch_size, b, b.to_string());
                                    }
                                });
                            },
                        );
                        if self.local_ai.show_advanced {
                            draw_row_divider(ui, divider_col);
                            draw_setting_row(ui, "Flash Attention", "Enable -fa on for faster attention.", |ui| {
                                draw_pill_toggle(ui, "local_fa", &mut self.local_ai.config.flash_attn, accent);
                            });
                            draw_row_divider(ui, divider_col);
                            draw_setting_row(ui, "K Cache Quantization", "Reduce VRAM usage.", |ui| {
                                egui::ComboBox::from_id_salt("kv_k_combo")
                                    .selected_text(&self.local_ai.config.kv_cache_k)
                                    .width(86.0)
                                    .show_ui(ui, |ui| {
                                        for opt in ["f16", "q8_0", "q4_0"] {
                                            ui.selectable_value(&mut self.local_ai.config.kv_cache_k, opt.to_string(), opt);
                                        }
                                    });
                            });
                            draw_row_divider(ui, divider_col);
                            draw_setting_row(ui, "V Cache Quantization", "Requires Flash Attention.", |ui| {
                                egui::ComboBox::from_id_salt("kv_v_combo")
                                    .selected_text(&self.local_ai.config.kv_cache_v)
                                    .width(86.0)
                                    .show_ui(ui, |ui| {
                                        for opt in ["f16", "q8_0", "q4_0"] {
                                            ui.selectable_value(&mut self.local_ai.config.kv_cache_v, opt.to_string(), opt);
                                        }
                                    });
                            });
                            draw_row_divider(ui, divider_col);
                            draw_setting_row(ui, "Keep Model in Memory", "Lock model in RAM (--mlock).", |ui| {
                                draw_pill_toggle(ui, "local_mlock", &mut self.local_ai.config.mlock, accent);
                            });
                            draw_row_divider(ui, divider_col);
                            draw_setting_row(ui, "Try mmap()", "Memory-map GGUF for faster loads.", |ui| {
                                draw_pill_toggle(ui, "local_mmap", &mut self.local_ai.config.mmap, accent);
                            });
                            draw_row_divider(ui, divider_col);
                            ui.add_space(6.0);
                            ui.label(RichText::new("Extra llama.cpp Arguments").size(12.0).color(theme::palette().text_bright));
                            ui.add_space(4.0);
                            draw_modal_input(
                                ui,
                                "local_extra_args",
                                &mut self.local_ai.config.extra_args,
                                "Optional flags, e.g. --temp 0.2",
                                (body_w - 40.0).max(200.0),
                                false,
                                accent,
                            );
                        }
                    }

                    ui.add_space(14.0);
                    draw_row_divider(ui, divider_col);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if backend == LocalBackend::LlamaCpp {
                            draw_pill_toggle(ui, "local_adv_toggle", &mut self.local_ai.show_advanced, accent);
                            ui.label(RichText::new("Show advanced settings").size(12.0).color(theme::palette().text_primary));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let load_lbl = match backend {
                                LocalBackend::LmStudio => "Load in LM Studio",
                                LocalBackend::Ollama => "Use Model",
                                LocalBackend::LlamaCpp => "Load Model",
                            };
                            let load_btn = egui::Button::new(
                                RichText::new(load_lbl).size(12.2).strong().color(dark_fg),
                            )
                            .fill(accent)
                            .rounding(Rounding::same(8.0));
                            if ui.add_sized([132.0, 30.0], load_btn).clicked() {
                                match self.local_ai.load_model(target_model.clone()) {
                                    Ok(ep) => {
                                        self.activate_local_in_ai_config(&target_model, &ep);
                                        self.local_ai.configuring_model = None;
                                    }
                                    Err(err) => {
                                        self.local_ai.status_msg = Some(err.clone());
                                        self.local_ai.push_log(format!("[Error] {err}"));
                                        self.local_ai.show_logs = true;
                                    }
                                }
                            }
                            ui.add_space(8.0);
                            let cancel_btn = egui::Button::new(
                                RichText::new("Cancel").size(12.0).color(theme::palette().text_primary),
                            )
                            .fill(theme::palette().bg_hover)
                            .stroke(Stroke::new(1.0_f32, card_border))
                            .rounding(Rounding::same(8.0));
                            if ui.add_sized([74.0, 30.0], cancel_btn).clicked() {
                                self.local_ai.configuring_model = None;
                            }
                        });
                    });
                });
            return;
        }

        // ---------- 1. Three Sleek Auto-Detected Engine Selector Cards ----------
        ui.label(
            RichText::new("Choose a local runtime. The editor auto-detects LM Studio, Ollama, and Vulkan llama.cpp.")
                .size(12.0)
                .color(theme::palette().text_muted),
        );
        ui.add_space(10.0);

        let gap = 12.0_f32;
        let card_w = ((body_w - gap * 2.0) / 3.0).max(150.0);
        let det = self.local_ai.detected.clone();
        let mut pick_backend: Option<LocalBackend> = None;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
            let engines = [
                (
                    LocalBackend::LmStudio,
                    "LM Studio",
                    "Recommended",
                    det.lms_exe.is_some(),
                    if det.lms_server_on {
                        "Detected • Server ON".to_string()
                    } else if det.lms_exe.is_some() {
                        "Detected • Ready".to_string()
                    } else {
                        "Not detected".to_string()
                    },
                ),
                (
                    LocalBackend::Ollama,
                    "Ollama",
                    "CLI + API",
                    det.ollama_exe.is_some() || det.ollama_running,
                    if det.ollama_running {
                        "Detected • Running".to_string()
                    } else if det.ollama_exe.is_some() {
                        "Detected • Ready".to_string()
                    } else {
                        "Not detected".to_string()
                    },
                ),
                (
                    LocalBackend::LlamaCpp,
                    "llama.cpp",
                    "Direct GGUF",
                    det.llama_exe.is_some(),
                    if let Some(_) = det.llama_exe {
                        if det.llama_variant.is_empty() {
                            "Detected".to_string()
                        } else {
                            format!("Detected • {}", det.llama_variant)
                        }
                    } else {
                        "Not found".to_string()
                    },
                ),
            ];
            for (kind, name, badge, ok, sub_txt) in engines {
                let sel = backend == kind;
                let (cr, cresp) = ui.allocate_exact_size(Vec2::new(card_w, 68.0), Sense::click());
                ui.painter().rect_filled(
                    cr,
                    Rounding::same(10.0),
                    if sel {
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 20)
                    } else if cresp.hovered() {
                        theme::palette().bg_input
                    } else {
                        bg_card
                    },
                );
                ui.painter().rect_stroke(
                    cr,
                    Rounding::same(10.0),
                    Stroke::new(
                        if sel { 1.5_f32 } else { 1.0_f32 },
                        if sel { accent } else { card_border },
                    ),
                );
                // Top row: dot + name + badge
                let dot_col = if ok { accent } else { theme::palette().text_dim };
                ui.painter().circle_filled(
                    Pos2::new(cr.left() + 16.0, cr.top() + 22.0),
                    4.0,
                    dot_col,
                );
                ui.painter().text(
                    Pos2::new(cr.left() + 26.0, cr.top() + 22.0),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(13.0),
                    theme::palette().text_bright,
                );
                ui.painter().text(
                    Pos2::new(cr.right() - 12.0, cr.top() + 22.0),
                    Align2::RIGHT_CENTER,
                    badge,
                    FontId::proportional(9.8),
                    if sel { accent } else { theme::palette().text_dim },
                );
                // Bottom status text clipped neatly
                let sub_clip = Rect::from_min_max(
                    Pos2::new(cr.left() + 14.0, cr.top() + 34.0),
                    Pos2::new(cr.right() - 10.0, cr.bottom() - 8.0),
                )
                .intersect(ui.clip_rect());
                ui.painter().with_clip_rect(sub_clip).text(
                    Pos2::new(cr.left() + 16.0, cr.top() + 46.0),
                    Align2::LEFT_CENTER,
                    &sub_txt,
                    FontId::proportional(10.8),
                    if ok {
                        theme::palette().text_primary
                    } else {
                        theme::palette().text_dim
                    },
                );
                if cresp.clicked() {
                    pick_backend = Some(kind);
                }
            }
        });
        if let Some(b) = pick_backend {
            self.local_ai.set_backend(b);
        }

        ui.add_space(12.0);

        // ---------- 2. Active Engine Status & Controls Strip ----------
        let (st_label, st_col) = match self.local_ai.status {
            ServerStatus::Stopped => ("Stopped", theme::palette().text_muted),
            ServerStatus::Starting => ("Starting...", theme::ACCENT_YELLOW),
            ServerStatus::Running => ("Running", accent),
            ServerStatus::Installing => ("Installing...", theme::ACCENT_BLUE),
        };
        Frame::none()
            .fill(bg_card)
            .stroke(Stroke::new(1.0_f32, card_border))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(14.0, 10.0))
            .show(ui, |ui| {
                ui.set_width(body_w - 28.0);
                ui.horizontal(|ui| {
                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 4.2, st_col);
                    ui.label(
                        RichText::new(format!("{} • {}", backend.label(), st_label))
                            .size(12.0)
                            .strong()
                            .color(theme::palette().text_bright),
                    );
                    let port_num = if backend == LocalBackend::Ollama {
                        self.local_ai.config.ollama_port
                    } else {
                        self.local_ai.config.port
                    };
                    ui.label(
                        RichText::new(format!(":{port_num}"))
                            .size(11.0)
                            .monospace()
                            .color(theme::palette().text_dim),
                    );
                    if matches!(self.local_ai.status, ServerStatus::Running | ServerStatus::Starting) {
                        if ui.small_button("Stop").clicked() {
                            self.local_ai.stop_server();
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if backend == LocalBackend::LlamaCpp {
                            let imp = egui::Button::new(
                                RichText::new("+ Load GGUF").size(11.2).strong().color(dark_fg),
                            )
                            .fill(accent)
                            .rounding(Rounding::same(6.0));
                            if ui.add_sized([94.0, 25.0], imp).clicked() {
                                if let Some(file) = rfd::FileDialog::new()
                                    .add_filter("GGUF Model", &["gguf"])
                                    .pick_file()
                                {
                                    let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
                                    let name = file
                                        .file_stem()
                                        .map(|s| s.to_string_lossy().to_string())
                                        .unwrap_or_else(|| "local-model".to_string());
                                    self.local_ai.configuring_model = Some(LocalModelFile {
                                        display_name: name.clone(),
                                        model_key: name,
                                        path: file,
                                        size_bytes: size,
                                        meta_label: "local".to_string(),
                                        params_hint: "GGUF".to_string(),
                                        quant: String::new(),
                                        arch: "gguf".to_string(),
                                        max_ctx: 32768,
                                    });
                                }
                            }
                        }

                        let ref_btn = egui::Button::new(
                            RichText::new(if self.local_ai.scanning { "Scanning..." } else { "Refresh" })
                                .size(11.0)
                                .color(theme::palette().text_primary),
                        )
                        .fill(theme::palette().bg_input)
                        .stroke(Stroke::new(1.0_f32, card_border))
                        .rounding(Rounding::same(6.0));
                        if ui.add_sized([68.0, 25.0], ref_btn).clicked() {
                            self.local_ai.refresh_all();
                        }

                        let ss_btn = egui::Button::new(
                            RichText::new("Server Settings").size(11.0).color(theme::palette().text_primary),
                        )
                        .fill(if self.local_ai.show_server_settings {
                            Color32::from_rgb(56, 56, 49)
                        } else {
                            theme::palette().bg_input
                        })
                        .stroke(Stroke::new(1.0_f32, card_border))
                        .rounding(Rounding::same(6.0));
                        if ui.add_sized([102.0, 25.0], ss_btn).clicked() {
                            self.local_ai.show_server_settings = !self.local_ai.show_server_settings;
                        }
                    });
                });

                // Backend binary detail line
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    match backend {
                        LocalBackend::LmStudio => {
                            if let Some(lms) = &det.lms_exe {
                                ui.label(
                                    RichText::new(format!("Using LM Studio engine: {lms}"))
                                        .size(10.6)
                                        .color(theme::palette().text_dim),
                                );
                            } else {
                                ui.label(
                                    RichText::new("LM Studio CLI (lms.exe) not found. Install LM Studio or switch to llama.cpp.")
                                        .size(10.8)
                                        .color(theme::ACCENT_YELLOW),
                                );
                            }
                        }
                        LocalBackend::Ollama => {
                            if let Some(ol) = &det.ollama_exe {
                                ui.label(
                                    RichText::new(format!("Using Ollama: {ol}"))
                                        .size(10.6)
                                        .color(theme::palette().text_dim),
                                );
                            } else {
                                ui.label(
                                    RichText::new("Ollama not found on this device. Install Ollama or switch to LM Studio.")
                                        .size(10.8)
                                        .color(theme::ACCENT_YELLOW),
                                );
                            }
                        }
                        LocalBackend::LlamaCpp => {
                            if let Some(exe) = &det.llama_exe {
                                let short_exe = shorten_executable_path(exe);
                                let label = if det.llama_variant.is_empty() {
                                    format!("Binary: {short_exe}")
                                } else {
                                    format!("{} • {}", det.llama_variant, short_exe)
                                };
                                ui.label(RichText::new(label).size(10.6).color(accent))
                                    .on_hover_text(exe);
                            } else {
                                ui.label(
                                    RichText::new("llama-server.exe not found.")
                                        .size(10.8)
                                        .color(theme::ACCENT_YELLOW),
                                );
                                if self.local_ai.status != ServerStatus::Installing {
                                    let inst = egui::Button::new(
                                        RichText::new("Install llama.cpp").size(10.6).strong().color(dark_fg),
                                    )
                                    .fill(accent)
                                    .rounding(Rounding::same(5.0));
                                    if ui.add(inst).clicked() {
                                        self.local_ai.install_llama_cpp();
                                    }
                                }
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let set_p = egui::Button::new(
                                    RichText::new("Set Path...").size(10.6).color(theme::palette().text_primary),
                                )
                                .fill(theme::palette().bg_hover)
                                .stroke(Stroke::new(1.0_f32, card_border))
                                .rounding(Rounding::same(5.0));
                                if ui.add(set_p).clicked() {
                                    if let Some(file) = rfd::FileDialog::new()
                                        .add_filter("llama-server", &["exe"])
                                        .pick_file()
                                    {
                                        self.local_ai.config.llama_server_path =
                                            file.to_string_lossy().to_string();
                                        self.local_ai.config.save();
                                        self.local_ai.refresh_all();
                                    }
                                }
                            });
                        }
                    }
                });

                if self.local_ai.show_server_settings {
                    ui.add_space(8.0);
                    draw_row_divider(ui, divider_col);
                    draw_setting_row(ui, "Server Port", "Local OpenAI-compatible HTTP port.", |ui| {
                        let port_id = Id::new(("local_port_draft", backend as u8));
                        let current_val = if backend == LocalBackend::Ollama {
                            self.local_ai.config.ollama_port
                        } else {
                            self.local_ai.config.port
                        };
                        let mut port_str = ui
                            .ctx()
                            .data(|d| d.get_temp::<String>(port_id))
                            .unwrap_or_else(|| current_val.to_string());
                        let resp = ui.add_sized([74.0, 24.0], egui::TextEdit::singleline(&mut port_str));
                        if resp.changed() {
                            if let Ok(p) = port_str.trim().parse::<u16>() {
                                if p > 0 {
                                    if backend == LocalBackend::Ollama {
                                        self.local_ai.config.ollama_port = p;
                                    } else {
                                        self.local_ai.config.port = p;
                                    }
                                    self.local_ai.config.save();
                                }
                            }
                        }
                        if resp.has_focus() {
                            ui.ctx().data_mut(|d| d.insert_temp(port_id, port_str));
                        } else if resp.lost_focus() {
                            ui.ctx().data_mut(|d| d.remove::<String>(port_id));
                        } else {
                            ui.ctx().data_mut(|d| d.insert_temp(port_id, current_val.to_string()));
                        }
                    });
                    if backend != LocalBackend::Ollama {
                        draw_row_divider(ui, divider_col);
                        draw_setting_row(ui, "Serve on Local Network", "Bind 0.0.0.0 instead of 127.0.0.1.", |ui| {
                            draw_pill_toggle(ui, "local_lan_toggle", &mut self.local_ai.config.serve_lan, accent);
                        });
                        draw_row_divider(ui, divider_col);
                        draw_setting_row(ui, "Enable CORS", "Allow cross-origin local requests.", |ui| {
                            draw_pill_toggle(ui, "local_cors", &mut self.local_ai.config.enable_cors, accent);
                        });
                    }
                }
            });

        if let Some(msg) = &self.local_ai.status_msg {
            ui.add_space(6.0);
            ui.label(RichText::new(msg).size(11.0).color(theme::palette().text_muted));
        }

        ui.add_space(14.0);

        // ---------- 3. Models Library Header + Search ----------
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} Models", backend.label()))
                    .size(13.2)
                    .strong()
                    .color(theme::palette().text_bright),
            );
            ui.label(
                RichText::new(format!("({})", self.local_ai.models.len()))
                    .size(11.6)
                    .color(theme::palette().text_dim),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let fw = 210.0_f32.min(body_w * 0.42);
                draw_modal_input(
                    ui,
                    "local_models_filter",
                    &mut self.local_ai.filter_query,
                    "Filter models...",
                    fw,
                    false,
                    accent,
                );
            });
        });
        ui.add_space(8.0);

        let filter_low = self.local_ai.filter_query.trim().to_lowercase();
        let visible: Vec<LocalModelFile> = self
            .local_ai
            .models
            .iter()
            .filter(|m| {
                filter_low.is_empty()
                    || m.display_name.to_lowercase().contains(&filter_low)
                    || m.model_key.to_lowercase().contains(&filter_low)
                    || m.params_hint.to_lowercase().contains(&filter_low)
            })
            .cloned()
            .collect();

        let mut load_direct: Option<LocalModelFile> = None;
        let mut open_cfg: Option<LocalModelFile> = None;
        let mut stop_clicked = false;

        // ---------- 4. Clean Non-Overlapping Table ----------
        Frame::none()
            .fill(bg_card)
            .stroke(Stroke::new(1.0_f32, card_border))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(14.0, 8.0))
            .show(ui, |ui| {
                let table_w = body_w - 28.0;
                ui.set_width(table_w);
                if visible.is_empty() {
                    ui.add_space(12.0);
                    let empty_msg = match backend {
                        LocalBackend::LmStudio => "No LM Studio models found. Make sure LM Studio has downloaded models, then click Refresh.",
                        LocalBackend::Ollama => "No Ollama models found. Run `ollama pull <model>` and click Refresh.",
                        LocalBackend::LlamaCpp => "No .gguf models found in the selected folder. Click '+ Load GGUF' or pick a folder below.",
                    };
                    ui.label(RichText::new(empty_msg).size(11.6).color(theme::palette().text_muted));
                    ui.add_space(12.0);
                } else {
                    // Explicit non-overlapping column positions anchored from right edge
                    let (th, _) = ui.allocate_exact_size(Vec2::new(table_w, 24.0), Sense::hover());
                    let col_act_r = th.right() - 4.0;
                    let col_meta_r = col_act_r - 102.0; // dedicated 84px for "128K ctx" / "10d ago"
                    let col_size_r = col_meta_r - 82.0; // dedicated 72px for "697.0 MB"
                    let col_param_c = col_size_r - 104.0; // dedicated 60px pill
                    let col_model_r = (col_param_c - 38.0).max(th.left() + 140.0);

                    ui.painter().text(Pos2::new(th.left() + 6.0, th.center().y), Align2::LEFT_CENTER, "Model", FontId::proportional(10.6), theme::palette().text_dim);
                    ui.painter().text(Pos2::new(col_param_c, th.center().y), Align2::CENTER_CENTER, "Params", FontId::proportional(10.6), theme::palette().text_dim);
                    ui.painter().text(Pos2::new(col_size_r, th.center().y), Align2::RIGHT_CENTER, "Size", FontId::proportional(10.6), theme::palette().text_dim);
                    ui.painter().text(
                        Pos2::new(col_meta_r, th.center().y),
                        Align2::RIGHT_CENTER,
                        if backend == LocalBackend::LmStudio { "Context" } else { "Modified" },
                        FontId::proportional(10.6),
                        theme::palette().text_dim,
                    );
                    ui.painter().text(Pos2::new(col_act_r, th.center().y), Align2::RIGHT_CENTER, "Actions", FontId::proportional(10.6), theme::palette().text_dim);

                    for (mi, m) in visible.iter().enumerate() {
                        draw_row_divider(ui, divider_col);
                        let is_loaded = self
                            .local_ai
                            .loaded_model
                            .as_ref()
                            .map(|lm| lm.model_key == m.model_key)
                            .unwrap_or(false);
                        let (rr, rresp) = ui.allocate_exact_size(Vec2::new(table_w, 44.0), Sense::hover());
                        if is_loaded {
                            ui.painter().rect_filled(
                                rr.shrink2(Vec2::new(0.0, 2.0)),
                                Rounding::same(6.0),
                                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 20),
                            );
                        } else if rresp.hovered() {
                            ui.painter().rect_filled(
                                rr.shrink2(Vec2::new(0.0, 2.0)),
                                Rounding::same(6.0),
                                theme::palette().bg_hover,
                            );
                        }

                        // Model name + subtitle (quant / arch / key) strictly clipped inside col_model_r
                        let name_clip = Rect::from_min_max(
                            Pos2::new(rr.left() + 4.0, rr.top()),
                            Pos2::new(col_model_r, rr.bottom()),
                        )
                        .intersect(ui.clip_rect());
                        ui.painter().with_clip_rect(name_clip).text(
                            Pos2::new(rr.left() + 6.0, rr.center().y - 6.5),
                            Align2::LEFT_CENTER,
                            &m.display_name,
                            FontId::proportional(12.4),
                            if is_loaded { accent } else { theme::palette().text_bright },
                        );
                        let sub_info = match (m.quant.is_empty(), m.arch.is_empty()) {
                            (false, false) => format!("{}  •  {}  •  {}", m.model_key, m.quant, m.arch),
                            (false, true) => format!("{}  •  {}", m.model_key, m.quant),
                            _ => m.model_key.clone(),
                        };
                        ui.painter().with_clip_rect(name_clip).text(
                            Pos2::new(rr.left() + 6.0, rr.center().y + 9.0),
                            Align2::LEFT_CENTER,
                            sub_info,
                            FontId::proportional(10.0),
                            theme::palette().text_dim,
                        );

                        // Params pill
                        let badge = Rect::from_center_size(Pos2::new(col_param_c, rr.center().y), Vec2::new(50.0, 19.0));
                        ui.painter().rect_filled(badge, Rounding::same(5.0), theme::palette().bg_hover);
                        ui.painter().rect_stroke(badge, Rounding::same(5.0), Stroke::new(1.0_f32, Color32::from_rgb(72, 72, 64)));
                        ui.painter().text(badge.center(), Align2::CENTER_CENTER, &m.params_hint, FontId::monospace(9.8), theme::palette().text_primary);

                        // Size (right-aligned, never collides!)
                        ui.painter().text(
                            Pos2::new(col_size_r, rr.center().y),
                            Align2::RIGHT_CENTER,
                            local::format_bytes(m.size_bytes),
                            FontId::proportional(11.0),
                            theme::palette().text_primary,
                        );

                        // Context / Modified (right-aligned with generous 20px gap before Actions!)
                        let meta_clip = Rect::from_min_max(
                            Pos2::new(col_size_r + 8.0, rr.top()),
                            Pos2::new(col_meta_r + 2.0, rr.bottom()),
                        )
                        .intersect(ui.clip_rect());
                        ui.painter().with_clip_rect(meta_clip).text(
                            Pos2::new(col_meta_r, rr.center().y),
                            Align2::RIGHT_CENTER,
                            &m.meta_label,
                            FontId::proportional(10.6),
                            theme::palette().text_dim,
                        );

                        // Actions: Load/Stop pill + Settings gear icon
                        let gear_r = Rect::from_center_size(Pos2::new(col_act_r - 12.0, rr.center().y), Vec2::splat(24.0));
                        let gear_resp = ui.interact(gear_r, Id::new(("local_m_cfg", mi)), Sense::click());
                        if gear_resp.hovered() {
                            ui.painter().rect_filled(gear_r, Rounding::same(5.0), theme::palette().bg_hover);
                        }
                        icons::draw_settings_icon(
                            ui,
                            gear_r.center(),
                            if gear_resp.hovered() { theme::palette().text_bright } else { theme::palette().text_muted },
                        );
                        if gear_resp.on_hover_text("Load Settings").clicked() {
                            open_cfg = Some(m.clone());
                        }

                        let act_r = Rect::from_min_max(
                            Pos2::new(col_act_r - 82.0, rr.center().y - 12.0),
                            Pos2::new(col_act_r - 30.0, rr.center().y + 12.0),
                        );
                        let act_resp = ui.interact(act_r, Id::new(("local_m_load", mi)), Sense::click());
                        ui.painter().rect_filled(
                            act_r,
                            Rounding::same(6.0),
                            if is_loaded {
                                Color32::from_rgb(86, 48, 44)
                            } else if act_resp.hovered() {
                                accent
                            } else {
                                theme::palette().border
                            },
                        );
                        ui.painter().text(
                            act_r.center(),
                            Align2::CENTER_CENTER,
                            if is_loaded { "Stop" } else { "Load" },
                            FontId::proportional(10.8),
                            if is_loaded {
                                theme::palette().text_bright
                            } else if act_resp.hovered() {
                                dark_fg
                            } else {
                                theme::palette().text_primary
                            },
                        );
                        if act_resp.clicked() {
                            if is_loaded {
                                stop_clicked = true;
                            } else {
                                load_direct = Some(m.clone());
                            }
                        }
                    }
                }
            });

        if stop_clicked {
            self.local_ai.stop_server();
        }
        if let Some(m) = open_cfg {
            self.local_ai.configuring_model = Some(m);
        }
        if let Some(m) = load_direct {
            match self.local_ai.load_model(m.clone()) {
                Ok(ep) => self.activate_local_in_ai_config(&m, &ep),
                Err(err) => {
                    self.local_ai.status_msg = Some(err.clone());
                    self.local_ai.push_log(format!("[Error] {err}"));
                    self.local_ai.show_logs = true;
                }
            }
        }

        // ---------- 5. Disk Usage & Models Folder Footer ----------
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} model(s)  •  {} total",
                    self.local_ai.models.len(),
                    local::format_bytes(self.local_ai.total_models_size())
                ))
                .size(11.0)
                .color(theme::palette().text_dim),
            );
            if backend == LocalBackend::LlamaCpp {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let dir_lbl = self.local_ai.config.models_dir.clone();
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(dir_lbl).size(10.4).color(theme::palette().text_muted),
                            )
                            .fill(theme::palette().bg_input)
                            .stroke(Stroke::new(1.0_f32, card_border))
                            .rounding(Rounding::same(5.0)),
                        )
                        .on_hover_text("Change GGUF models folder")
                        .clicked()
                    {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            self.local_ai.config.models_dir = folder.to_string_lossy().to_string();
                            self.local_ai.config.save();
                            self.local_ai.refresh_all();
                        }
                    }
                });
            }
        });

        // ---------- 6. Collapsible Server Logs ----------
        ui.add_space(12.0);
        Frame::none()
            .fill(bg_card)
            .stroke(Stroke::new(1.0_f32, card_border))
            .rounding(Rounding::same(9.0))
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(body_w - 24.0);
                ui.horizontal(|ui| {
                    let (row_rect, row) =
                        ui.allocate_exact_size(Vec2::new(150.0, 24.0), Sense::click());
                    if row.hovered() {
                        ui.painter()
                            .rect_filled(row_rect, Rounding::same(4.0), theme::palette().bg_hover);
                    }
                    icons::draw_chevron(
                        ui,
                        Pos2::new(row_rect.left() + 7.0, row_rect.center().y),
                        self.local_ai.show_logs,
                        theme::palette().text_primary,
                    );
                    ui.painter().text(
                        Pos2::new(row_rect.left() + 18.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        "Server Logs",
                        FontId::proportional(11.6),
                        theme::palette().text_primary,
                    );
                    if row.clicked() {
                        self.local_ai.show_logs = !self.local_ai.show_logs;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Clear").clicked() {
                            self.local_ai.logs.clear();
                        }
                    });
                });
                if self.local_ai.show_logs {
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("local_server_logs_scroll")
                        .max_height(140.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            if self.local_ai.logs.is_empty() {
                                ui.label(
                                    RichText::new("No logs yet.")
                                        .size(10.8)
                                        .monospace()
                                        .color(theme::palette().text_dim),
                                );
                            } else {
                                for line in &self.local_ai.logs {
                                    ui.label(
                                        RichText::new(line)
                                            .size(10.6)
                                            .monospace()
                                            .color(theme::palette().text_muted),
                                    );
                                }
                            }
                        });
                }
            });
    }

}
