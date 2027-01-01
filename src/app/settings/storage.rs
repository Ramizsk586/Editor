use crate::app::ai::AiModel;
use crate::app::ai::local::{LocalBackend, LocalModelFile};
use eframe::egui::Color32;
use crate::app::settings::*;
impl EditorSettings {
    pub(in crate::app::settings) fn settings_path() -> Option<std::path::PathBuf> {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let dir = std::path::PathBuf::from(appdata).join("Editor");
            let _ = std::fs::create_dir_all(&dir);
            return Some(dir.join("settings.txt"));
        }
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("settings.txt")))
    }

    pub fn load() -> Self {
        let mut s = Self::default();
        let Some(path) = Self::settings_path() else {
            return s;
        };
        let Ok(content) = std::fs::read_to_string(path) else {
            return s;
        };
        for line in content.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "font_size" => {
                    if let Ok(n) = v.parse::<f32>() {
                        if n.is_finite() {
                            s.font_size = n.clamp(10.0, 24.0);
                        }
                    }
                }
                "tab_size" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.tab_size = n.clamp(1, 8);
                    }
                }
                "show_line_numbers" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_line_numbers = b;
                    }
                }
                "show_indent_guides" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_indent_guides = b;
                    }
                }
                "auto_pairs" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.auto_pairs = b;
                    }
                }
                "match_brackets" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.match_brackets = b;
                    }
                }
                "word_wrap" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.word_wrap = b;
                    }
                }
                "auto_save" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.auto_save = b;
                    }
                }
                "auto_save_delay_ms" => {
                    if let Ok(n) = v.parse::<u64>() {
                        s.auto_save_delay_ms = n.clamp(100, 10_000);
                    }
                }
                "auto_save_on_focus_loss" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.auto_save_on_focus_loss = b;
                    }
                }
                "format_on_save" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.format_on_save = b;
                    }
                }
                "show_hover_docs" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_hover_docs = b;
                    }
                }
                "show_hidden_files" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_hidden_files = b;
                    }
                }
                "show_minimap" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_minimap = b;
                    }
                }
                "show_btn_split" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_btn_split = b;
                    }
                }
                "show_btn_md_edit" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_btn_md_edit = b;
                    }
                }
                "show_btn_md_split" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_btn_md_split = b;
                    }
                }
                "show_btn_md_preview" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_btn_md_preview = b;
                    }
                }
                "show_btn_run" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_btn_run = b;
                    }
                }
                "show_btn_debug" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.show_btn_debug = b;
                    }
                }
                "line_highlight_alpha" => {
                    if let Ok(n) = v.parse::<f32>() {
                        if n.is_finite() {
                            s.line_highlight_alpha = n.clamp(0.0, 0.30);
                        }
                    }
                }
                "diagnostics_enabled" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.diagnostics_enabled = b;
                    }
                }
                "term_font_size" => {
                    if let Ok(n) = v.parse::<f32>() {
                        if n.is_finite() {
                            s.term_font_size = n.clamp(9.0, 24.0);
                        }
                    }
                }
                "term_autocomplete" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.term_autocomplete = b;
                    }
                }
                "term_clear_on_run" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.term_clear_on_run = b;
                    }
                }
                "term_shell" => {
                    if matches!(v, "powershell" | "pwsh" | "cmd") {
                        s.term_shell = v.to_string();
                    }
                }
                "term_tab_style" => {
                    if matches!(v, "modern" | "classic") {
                        s.term_tab_style = v.to_string();
                    }
                }
                "theme_mode" => match v {
                    "light" => s.theme_mode = ThemeMode::Light,
                    "dark" => s.theme_mode = ThemeMode::Dark,
                    "system" => s.theme_mode = ThemeMode::System,
                    _ => {}
                },
                "color_theme_idx" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.color_theme_idx = n.min(COLOR_THEMES.len() - 1);
                    }
                }
                "light_theme_idx" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.light_theme_idx = n.min(LIGHT_THEMES.len() - 1);
                    }
                }
                "accent_idx" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.accent_idx = n.min(ACCENT_SWATCHES.len() - 1);
                    }
                }
                "ui_density" => {
                    if matches!(v, "compact" | "comfortable" | "spacious") {
                        s.ui_density = v.to_string();
                    }
                }
                "trim_trailing_whitespace" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.trim_trailing_whitespace = b;
                    }
                }
                "insert_final_newline" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.insert_final_newline = b;
                    }
                }
                "sec_workspace_sandbox" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.sec_workspace_sandbox = b;
                    }
                }
                "sec_confirm_shell_cmds" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.sec_confirm_shell_cmds = b;
                    }
                }
                "sec_confirm_recursive_delete" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.sec_confirm_recursive_delete = b;
                    }
                }
                "sec_block_unsafe_urls" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.sec_block_unsafe_urls = b;
                    }
                }
                "sec_block_external_css" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.sec_block_external_css = b;
                    }
                }
                "sec_mask_api_keys_in_ui" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.sec_mask_api_keys_in_ui = b;
                    }
                }
                "sec_persist_api_keys" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.sec_persist_api_keys = b;
                    }
                }
                "diff_highlight_intensity" => {
                    if let Ok(n) = v.parse::<f32>() {
                        if n.is_finite() {
                            s.diff_highlight_intensity = n.clamp(0.1, 1.0);
                        }
                    }
                }
                "diff_anim_speed" => {
                    s.diff_anim_speed = crate::app::editor::review::DiffAnimSpeed::from_str_key(v)
                        .as_str_key()
                        .to_string();
                }
                _ => {}
            }
        }
        s.last_saved_sig = s.compute_settings_sig();
        s
    }

    pub(in crate::app::settings) fn compute_settings_sig(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.font_size.to_bits().hash(&mut h);
        self.tab_size.hash(&mut h);
        self.show_line_numbers.hash(&mut h);
        self.show_indent_guides.hash(&mut h);
        self.auto_pairs.hash(&mut h);
        self.match_brackets.hash(&mut h);
        self.word_wrap.hash(&mut h);
        self.auto_save.hash(&mut h);
        self.auto_save_delay_ms.hash(&mut h);
        self.auto_save_on_focus_loss.hash(&mut h);
        self.format_on_save.hash(&mut h);
        self.show_hover_docs.hash(&mut h);
        self.show_hidden_files.hash(&mut h);
        self.show_minimap.hash(&mut h);
        self.show_btn_split.hash(&mut h);
        self.show_btn_md_edit.hash(&mut h);
        self.show_btn_md_split.hash(&mut h);
        self.show_btn_md_preview.hash(&mut h);
        self.show_btn_run.hash(&mut h);
        self.show_btn_debug.hash(&mut h);
        self.line_highlight_alpha.to_bits().hash(&mut h);
        self.diff_highlight_intensity.to_bits().hash(&mut h);
        self.diff_anim_speed.hash(&mut h);
        self.diagnostics_enabled.hash(&mut h);
        self.term_font_size.to_bits().hash(&mut h);
        self.term_autocomplete.hash(&mut h);
        self.term_clear_on_run.hash(&mut h);
        self.term_shell.hash(&mut h);
        self.term_tab_style.hash(&mut h);
        (self.theme_mode as u8).hash(&mut h);
        self.color_theme_idx.hash(&mut h);
        self.light_theme_idx.hash(&mut h);
        self.accent_idx.hash(&mut h);
        self.ui_density.hash(&mut h);
        self.trim_trailing_whitespace.hash(&mut h);
        self.insert_final_newline.hash(&mut h);
        self.sec_workspace_sandbox.hash(&mut h);
        self.sec_confirm_shell_cmds.hash(&mut h);
        self.sec_confirm_recursive_delete.hash(&mut h);
        self.sec_block_unsafe_urls.hash(&mut h);
        self.sec_block_external_css.hash(&mut h);
        self.sec_mask_api_keys_in_ui.hash(&mut h);
        self.sec_persist_api_keys.hash(&mut h);
        h.finish()
    }

    pub fn security_score(&self) -> (usize, usize) {
        let mut score = 0usize;
        if self.sec_workspace_sandbox { score += 1; }
        if self.sec_confirm_shell_cmds { score += 1; }
        if self.sec_confirm_recursive_delete { score += 1; }
        if self.sec_block_unsafe_urls { score += 1; }
        if self.sec_block_external_css { score += 1; }
        if self.sec_mask_api_keys_in_ui { score += 1; }
        if !self.local_ai.config.serve_lan { score += 1; }
        (score, 7)
    }

    pub fn save_ai_config(&self) {
        self.ai_config.save_with_keys(self.sec_persist_api_keys);
    }

    pub fn save(&self) {
        let Some(path) = Self::settings_path() else {
            return;
        };
        let mode = match self.theme_mode {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::System => "system",
        };
        let data = format!(
            "font_size={}\ntab_size={}\nshow_line_numbers={}\nshow_indent_guides={}\nauto_pairs={}\nmatch_brackets={}\nword_wrap={}\nauto_save={}\nauto_save_delay_ms={}\nauto_save_on_focus_loss={}\nformat_on_save={}\nshow_hover_docs={}\nshow_hidden_files={}\nshow_minimap={}\nshow_btn_split={}\nshow_btn_md_edit={}\nshow_btn_md_split={}\nshow_btn_md_preview={}\nshow_btn_run={}\nshow_btn_debug={}\nline_highlight_alpha={}\ndiff_highlight_intensity={}\ndiff_anim_speed={}\ndiagnostics_enabled={}\nterm_font_size={}\nterm_autocomplete={}\nterm_clear_on_run={}\nterm_shell={}\nterm_tab_style={}\ntheme_mode={}\ncolor_theme_idx={}\nlight_theme_idx={}\naccent_idx={}\nui_density={}\ntrim_trailing_whitespace={}\ninsert_final_newline={}\nsec_workspace_sandbox={}\nsec_confirm_shell_cmds={}\nsec_confirm_recursive_delete={}\nsec_block_unsafe_urls={}\nsec_block_external_css={}\nsec_mask_api_keys_in_ui={}\nsec_persist_api_keys={}\n",
            self.font_size,
            self.tab_size,
            self.show_line_numbers,
            self.show_indent_guides,
            self.auto_pairs,
            self.match_brackets,
            self.word_wrap,
            self.auto_save,
            self.auto_save_delay_ms,
            self.auto_save_on_focus_loss,
            self.format_on_save,
            self.show_hover_docs,
            self.show_hidden_files,
            self.show_minimap,
            self.show_btn_split,
            self.show_btn_md_edit,
            self.show_btn_md_split,
            self.show_btn_md_preview,
            self.show_btn_run,
            self.show_btn_debug,
            self.line_highlight_alpha,
            self.diff_highlight_intensity,
            self.diff_anim_speed,
            self.diagnostics_enabled,
            self.term_font_size,
            self.term_autocomplete,
            self.term_clear_on_run,
            self.term_shell,
            self.term_tab_style,
            mode,
            self.color_theme_idx,
            self.light_theme_idx,
            self.accent_idx,
            self.ui_density,
            self.trim_trailing_whitespace,
            self.insert_final_newline,
            self.sec_workspace_sandbox,
            self.sec_confirm_shell_cmds,
            self.sec_confirm_recursive_delete,
            self.sec_block_unsafe_urls,
            self.sec_block_external_css,
            self.sec_mask_api_keys_in_ui,
            self.sec_persist_api_keys,
        );
        let tmp_path = path.with_extension("txt.tmp");
        if std::fs::write(&tmp_path, data).is_ok() {
            if std::fs::rename(&tmp_path, &path).is_err() {
                let _ = std::fs::remove_file(&tmp_path);
            }
        }
    }

    pub fn accent_color(&self) -> Color32 {
        ACCENT_SWATCHES
            .get(self.accent_idx)
            .copied()
            .unwrap_or(ACCENT_SWATCHES[7])
    }

    pub fn reset_defaults(&mut self) {
        let q = std::mem::take(&mut self.search_query);
        let cat = self.category;
        let ai = std::mem::take(&mut self.ai_config);
        let local = std::mem::take(&mut self.local_ai);
        *self = Self::default();
        self.search_query = q;
        self.category = cat;
        self.ai_config = ai;
        self.local_ai = local;
        self.save();
    }

    pub(in crate::app::settings) fn activate_local_in_ai_config(&mut self, model: &LocalModelFile, endpoint: &str) {
        let prov_name = match self.local_ai.config.backend {
            LocalBackend::LmStudio => "LM Studio (Local)",
            LocalBackend::Ollama => "Ollama (Local)",
            LocalBackend::LlamaCpp => "Local (llama.cpp)",
        };
        let fmt = if self.local_ai.config.backend == LocalBackend::Ollama {
            "ollama"
        } else {
            "openai"
        };
        let entry = AiModel {
            provider: prov_name.to_string(),
            endpoint: endpoint.to_string(),
            api_key: String::new(),
            model: model.model_key.clone(),
            api_format: fmt.to_string(),
            reasoning: false,
            images: false,
        };
        if let Some(idx) = self
            .ai_config
            .models
            .iter()
            .position(|m| m.provider == prov_name)
        {
            self.ai_config.models[idx] = entry;
            self.ai_config.active_idx = Some(idx);
        } else {
            self.ai_config.models.push(entry);
            self.ai_config.active_idx = Some(self.ai_config.models.len() - 1);
        }
        self.save_ai_config();
    }

    pub fn open_add_model_modal(&mut self) {
        self.model_modal_open = true;
        self.editing_model_idx = None;
        self.draft_provider.clear();
        self.draft_api_format = "openai".to_string();
        self.draft_endpoint.clear();
        self.draft_api_key.clear();
        self.draft_model_input.clear();
        self.draft_reasoning = false;
        self.draft_images = false;
        self.draft_models.clear();
        self.draft_show_key = false;
        self.draft_error = None;
    }

    pub(in crate::app::settings) fn open_edit_model_modal(&mut self, idx: usize) {
        if let Some(m) = self.ai_config.models.get(idx) {
            self.model_modal_open = true;
            self.editing_model_idx = Some(idx);
            self.draft_provider = m.provider.clone();
            self.draft_api_format = if m.api_format.is_empty() {
                "openai".to_string()
            } else {
                m.api_format.clone()
            };
            self.draft_endpoint = m.endpoint.clone();
            self.draft_api_key = m.api_key.clone();
            self.draft_model_input.clear();
            self.draft_reasoning = false;
            self.draft_images = false;
            self.draft_models = vec![StagedModel {
                id: m.model.clone(),
                reasoning: m.reasoning,
                images: m.images,
            }];
            self.draft_show_key = false;
            self.draft_error = None;
        }
    }

}
