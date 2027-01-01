use super::{
    ai::{AiConfig, AiModel},
    icons,
    local_ai::{self, LocalAiManager, LocalBackend, LocalModelFile, ServerStatus},
    theme,
};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Order, Pos2, Rect,
    RichText, Rounding, Sense, Stroke, Vec2,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SettingsCategory {
    About,
    Appearance,
    Editor,
    FilesPython,
    Terminal,
    Security,
    Shortcuts,
    AIProviders,
    LocalModels,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
    System,
}

const ACCENT_SWATCHES: [Color32; 10] = [
    Color32::from_rgb(138, 196, 250), // Sky Blue
    Color32::from_rgb(129, 140, 248), // Indigo
    Color32::from_rgb(208, 168, 252), // Lavender
    Color32::from_rgb(248, 152, 196), // Rose Pink
    Color32::from_rgb(244, 114, 114), // Crimson
    Color32::from_rgb(242, 158, 146), // Coral
    Color32::from_rgb(244, 190, 122), // Amber Gold
    Color32::from_rgb(122, 239, 160), // Mint Green (default)
    Color32::from_rgb(52, 211, 153),  // Emerald
    Color32::from_rgb(94, 214, 224),  // Teal Cyan
];

const ACCENT_NAMES: [&str; 10] = [
    "Sky Blue",
    "Indigo",
    "Lavender",
    "Rose Pink",
    "Crimson",
    "Coral",
    "Amber Gold",
    "Mint Green",
    "Emerald",
    "Teal Cyan",
];

const COLOR_THEMES: [&str; 8] = [
    "Kilo Warm Dark",
    "Charcoal Olive",
    "Midnight Slate",
    "Nord Frost",
    "Dracula Pro",
    "Catppuccin Mocha",
    "Tokyo Night",
    "Obsidian OLED",
];

const LIGHT_THEMES: [&str; 3] = ["Daylight Paper", "Solarized Light", "Cool Mist"];

fn shorten_executable_path(path: &str) -> String {
    use std::path::Path;

    let path = Path::new(path);
    let Some(file_name) = path.file_name().map(|name| name.to_string_lossy()) else {
        return path.to_string_lossy().to_string();
    };

    let separator = if path.to_string_lossy().contains('\\') {
        '\\'
    } else {
        '/'
    };
    let mut prefix = String::new();
    for component in path.components() {
        if let std::path::Component::Prefix(prefix_component) = component {
            prefix = prefix_component.as_os_str().to_string_lossy().to_string();
            break;
        }
    }

    if prefix.is_empty() {
        format!("...{}{}", separator, file_name)
    } else {
        format!("{}{}...{}{}", prefix, separator, separator, file_name)
    }
}
#[derive(Clone)]
struct StagedModel {
    id: String,
    reasoning: bool,
    images: bool,
}

pub struct EditorSettings {
    pub font_size: f32,
    pub tab_size: usize,
    pub show_line_numbers: bool,
    pub show_indent_guides: bool,
    pub auto_pairs: bool,
    pub match_brackets: bool,
    pub word_wrap: bool,
    pub auto_save: bool,
    pub auto_save_delay_ms: u64,
    pub auto_save_on_focus_loss: bool,
    pub format_on_save: bool,
    pub show_hover_docs: bool,
    pub show_hidden_files: bool,
    pub show_minimap: bool,
    pub show_btn_split: bool,
    pub show_btn_md_edit: bool,
    pub show_btn_md_split: bool,
    pub show_btn_md_preview: bool,
    pub show_btn_run: bool,
    pub show_btn_debug: bool,
    pub line_highlight_alpha: f32,
    pub diff_highlight_intensity: f32,
    pub diff_anim_speed: String,
    pub diagnostics_enabled: bool,
    pub term_font_size: f32,
    pub term_autocomplete: bool,
    pub term_clear_on_run: bool,
    pub term_shell: String,
    pub term_tab_style: String,
    pub search_query: String,
    pub category: SettingsCategory,
    pub theme_mode: ThemeMode,
    pub color_theme_idx: usize,
    pub light_theme_idx: usize,
    pub accent_idx: usize,
    pub ui_density: String,
    pub trim_trailing_whitespace: bool,
    pub insert_final_newline: bool,
    // Security & Privacy controls
    pub sec_workspace_sandbox: bool,
    pub sec_confirm_shell_cmds: bool,
    pub sec_confirm_recursive_delete: bool,
    pub sec_block_unsafe_urls: bool,
    pub sec_block_external_css: bool,
    pub sec_mask_api_keys_in_ui: bool,
    pub sec_persist_api_keys: bool,
    confirm_reset_all: bool,
    confirm_clear_keys: bool,
    settings_status_msg: Option<(String, bool)>,
    last_saved_sig: u64,
    pub ai_config: AiConfig,
    pub local_ai: LocalAiManager,
    pub model_modal_open: bool,
    editing_model_idx: Option<usize>,
    draft_provider: String,
    draft_api_format: String,
    draft_endpoint: String,
    draft_api_key: String,
    draft_model_input: String,
    draft_reasoning: bool,
    draft_images: bool,
    draft_models: Vec<StagedModel>,
    draft_show_key: bool,
    draft_error: Option<String>,
    detected_models: Vec<(String, bool)>,
    detecting_models: bool,
    detected_models_rx: Option<std::sync::mpsc::Receiver<Result<Vec<String>, String>>>,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_size: 13.5,
            tab_size: 4,
            show_line_numbers: true,
            show_indent_guides: false,
            auto_pairs: true,
            match_brackets: true,
            word_wrap: false,
            auto_save: true,
            auto_save_delay_ms: 600,
            auto_save_on_focus_loss: true,
            format_on_save: false,
            show_hover_docs: true,
            show_hidden_files: false,
            show_minimap: true,
            show_btn_split: true,
            show_btn_md_edit: true,
            show_btn_md_split: true,
            show_btn_md_preview: true,
            show_btn_run: true,
            show_btn_debug: true,
            line_highlight_alpha: 0.06,
            diff_highlight_intensity: 0.5,
            diff_anim_speed: "normal".to_string(),
            diagnostics_enabled: true,
            term_font_size: 12.0,
            term_autocomplete: true,
            term_clear_on_run: false,
            term_shell: "powershell".to_string(),
            term_tab_style: "modern".to_string(),
            search_query: String::new(),
            category: SettingsCategory::Appearance,
            theme_mode: ThemeMode::Dark,
            color_theme_idx: 0,
            light_theme_idx: 0,
            accent_idx: 7, // Mint green default
            ui_density: "comfortable".to_string(),
            trim_trailing_whitespace: false,
            insert_final_newline: false,
            sec_workspace_sandbox: true,
            sec_confirm_shell_cmds: true,
            sec_confirm_recursive_delete: true,
            sec_block_unsafe_urls: true,
            sec_block_external_css: true,
            sec_mask_api_keys_in_ui: true,
            sec_persist_api_keys: true,
            confirm_reset_all: false,
            confirm_clear_keys: false,
            settings_status_msg: None,
            last_saved_sig: 0,
            ai_config: AiConfig::load(),
            local_ai: LocalAiManager::default(),
            model_modal_open: false,
            editing_model_idx: None,
            draft_provider: String::new(),
            draft_api_format: "openai".to_string(),
            draft_endpoint: String::new(),
            draft_api_key: String::new(),
            draft_model_input: String::new(),
            draft_reasoning: false,
            draft_images: false,
            draft_models: Vec::new(),
            draft_show_key: false,
            draft_error: None,
            detected_models: Vec::new(),
            detecting_models: false,
            detected_models_rx: None,
        }
    }
}

impl EditorSettings {
    fn settings_path() -> Option<std::path::PathBuf> {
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
                    s.diff_anim_speed = crate::app::review::DiffAnimSpeed::from_str_key(v)
                        .as_str_key()
                        .to_string();
                }
                _ => {}
            }
        }
        s.last_saved_sig = s.compute_settings_sig();
        s
    }

    fn compute_settings_sig(&self) -> u64 {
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

    fn activate_local_in_ai_config(&mut self, model: &LocalModelFile, endpoint: &str) {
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

    fn open_edit_model_modal(&mut self, idx: usize) {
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

    /// Renders the redesigned modern Settings page inside the Editor bubble.
    /// Returns `true` if the user closed the Settings page.
    pub fn draw_page(&mut self, ui: &mut egui::Ui) -> bool {
        let mut close_page = false;
        let pal = theme::palette();
        let accent = self.accent_color();
        let accent_fg = theme::contrast_fg(accent);
        let bg_sidebar = pal.bg_nav;
        let bg_main = pal.bg_editor;
        let bg_card = pal.bg_card;
        let card_border = pal.border;
        let divider_col = pal.divider;
        let nav_active_bg = pal.bg_nav_active;
        let hover_bg = pal.bg_hover;
        let input_bg = pal.bg_input;
        let text_bright = pal.text_bright;
        let text_primary = pal.text_primary;
        let text_muted = pal.text_muted;
        let text_dim = pal.text_dim;
        let is_light = pal.is_light;
        let subtle_btn_bg = if is_light {
            theme::mix_color(pal.bg_card, pal.bg_hover, 0.7)
        } else {
            theme::mix_color(pal.bg_card, pal.border_strong, 0.35)
        };
        let row_pad_y = match self.ui_density.as_str() {
            "compact" => 6.0_f32,
            "spacious" => 12.0_f32,
            _ => 8.5_f32,
        };

        let full_rect = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(full_rect, Rounding::same(7.0), bg_main);

        let nav_w = 200.0_f32.min(full_rect.width() * 0.32).max(156.0);
        let nav_rect = Rect::from_min_max(
            full_rect.left_top(),
            Pos2::new(full_rect.left() + nav_w, full_rect.bottom()),
        );
        let content_rect = Rect::from_min_max(
            Pos2::new(full_rect.left() + nav_w + 1.0, full_rect.top()),
            full_rect.right_bottom(),
        );

        ui.painter().rect_filled(
            nav_rect,
            Rounding {
                nw: 7.0,
                ne: 0.0,
                sw: 7.0,
                se: 0.0,
            },
            bg_sidebar,
        );
        ui.painter().line_segment(
            [nav_rect.right_top(), nav_rect.right_bottom()],
            Stroke::new(1.0_f32, pal.border),
        );

        // ================= LEFT SETTINGS SIDEBAR =================
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(nav_rect), |ui| {
            ui.set_clip_rect(nav_rect);
            Frame::none()
                .inner_margin(Margin::symmetric(12.0, 14.0))
                .show(ui, |ui| {
                    // Search settings pill with clear button
                    let fid = Id::new("settings_search_input");
                    let has_focus = ui.memory(|m| m.has_focus(fid));
                    let (sr, _) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::hover());
                    ui.painter()
                        .rect_filled(sr, Rounding::same(8.0), input_bg);
                    ui.painter().rect_stroke(
                        sr,
                        Rounding::same(8.0),
                        Stroke::new(
                            1.0_f32,
                            if has_focus { accent } else { pal.border_strong },
                        ),
                    );
                    icons::draw_search_icon(
                        ui,
                        Pos2::new(sr.left() + 14.0, sr.center().y),
                        text_dim,
                    );
                    let right_pad = if self.search_query.is_empty() { 8.0 } else { 24.0 };
                    let inner_s = Rect::from_min_max(
                        Pos2::new(sr.left() + 26.0, sr.top() + 2.0),
                        Pos2::new(sr.right() - right_pad, sr.bottom() - 2.0),
                    );
                    let mut sub = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(inner_s)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    sub.set_clip_rect(inner_s);
                    sub.add_sized(
                        [inner_s.width(), 18.0],
                        egui::TextEdit::singleline(&mut self.search_query)
                            .id(fid)
                            .desired_width(inner_s.width())
                            .clip_text(true)
                            .hint_text("Search settings…")
                            .frame(false),
                    );
                    if !self.search_query.is_empty() {
                        let cr = Rect::from_center_size(
                            Pos2::new(sr.right() - 12.0, sr.center().y),
                            Vec2::splat(16.0),
                        );
                        let cresp = ui.interact(cr, Id::new("settings_search_clear"), Sense::click());
                        icons::draw_close_x(
                            ui,
                            cr.center(),
                            3.5,
                            if cresp.hovered() { text_bright } else { text_dim },
                        );
                        if cresp.on_hover_text("Clear search").clicked() {
                            self.search_query.clear();
                        }
                    }

                    ui.add_space(12.0);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);

                    let draw_nav_hdr = |ui: &mut egui::Ui, label: &str| {
                        ui.add_space(10.0);
                        ui.painter().text(
                            Pos2::new(ui.cursor().left() + 10.0, ui.cursor().top() + 7.0),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(9.8),
                            text_dim,
                        );
                        ui.add_space(16.0);
                    };

                    let draw_nav = |ui: &mut egui::Ui,
                                    cat: SettingsCategory,
                                    active: SettingsCategory,
                                    searching: bool,
                                    label: &str|
                     -> bool {
                        let is_sel = !searching && active == cat;
                        let (r, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 32.0),
                            Sense::click(),
                        );
                        if is_sel {
                            ui.painter()
                                .rect_filled(r, Rounding::same(7.0), nav_active_bg);
                            // Crisp accent indicator bar on the active tab
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(r.left() + 2.0, r.top() + 7.0),
                                    Vec2::new(3.0, r.height() - 14.0),
                                ),
                                Rounding::same(2.0),
                                accent,
                            );
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                r,
                                Rounding::same(7.0),
                                hover_bg.gamma_multiply(0.65),
                            );
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let ic_col = if is_sel {
                            accent
                        } else if resp.hovered() {
                            text_bright
                        } else {
                            text_muted
                        };
                        let ic_pos = Pos2::new(r.left() + 18.0, r.center().y);
                        match cat {
                            SettingsCategory::About => icons::draw_info_icon(ui, ic_pos, ic_col),
                            SettingsCategory::Appearance => {
                                icons::draw_palette_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::Editor => icons::draw_code_icon(ui, ic_pos, ic_col),
                            SettingsCategory::FilesPython => {
                                icons::draw_python_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::Terminal => {
                                icons::draw_terminal_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::Security => {
                                icons::draw_shield_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::Shortcuts => {
                                icons::draw_keyboard_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::AIProviders => {
                                icons::draw_cpu_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::LocalModels => {
                                icons::draw_server_icon(ui, ic_pos, ic_col)
                            }
                        }
                        ui.painter().text(
                            Pos2::new(r.left() + 36.0, r.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(12.4),
                            if is_sel { text_bright } else { text_primary },
                        );
                        resp.clicked()
                    };

                    let searching = !self.search_query.trim().is_empty();
                    draw_nav_hdr(ui, "GENERAL");
                    for (cat, lbl) in [
                        (SettingsCategory::Appearance, "Appearance"),
                        (SettingsCategory::Editor, "Text Editor"),
                        (SettingsCategory::FilesPython, "Files & Python"),
                        (SettingsCategory::Terminal, "Terminal"),
                        (SettingsCategory::Shortcuts, "Shortcuts"),
                    ] {
                        if draw_nav(ui, cat, self.category, searching, lbl) {
                            self.category = cat;
                            self.search_query.clear();
                            self.confirm_reset_all = false;
                            self.confirm_clear_keys = false;
                        }
                    }

                    draw_nav_hdr(ui, "PRIVACY");
                    if draw_nav(
                        ui,
                        SettingsCategory::Security,
                        self.category,
                        searching,
                        "Security & Privacy",
                    ) {
                        self.category = SettingsCategory::Security;
                        self.search_query.clear();
                        self.confirm_clear_keys = false;
                    }

                    draw_nav_hdr(ui, "AI");
                    if draw_nav(
                        ui,
                        SettingsCategory::AIProviders,
                        self.category,
                        searching,
                        "AI Providers",
                    ) {
                        self.category = SettingsCategory::AIProviders;
                        self.search_query.clear();
                    }
                    if draw_nav(
                        ui,
                        SettingsCategory::LocalModels,
                        self.category,
                        searching,
                        "Local Model Server",
                    ) {
                        self.category = SettingsCategory::LocalModels;
                        self.local_ai.ensure_scanned();
                        self.search_query.clear();
                    }

                    draw_nav_hdr(ui, "INFO");
                    if draw_nav(ui, SettingsCategory::About, self.category, searching, "About") {
                        self.category = SettingsCategory::About;
                        self.search_query.clear();
                        self.confirm_reset_all = false;
                    }
                });
        });

        // ================= RIGHT SETTINGS CONTENT =================
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content_rect), |ui| {
            ui.set_clip_rect(content_rect);
            let q = self.search_query.trim().to_lowercase();
            let searching = !q.is_empty();

            let (header_title, header_sub) = if searching {
                ("Search Results", format!("Showing settings matching \"{}\"", self.search_query.trim()))
            } else {
                match self.category {
                    SettingsCategory::About => (
                        "About",
                        "Version info, configuration paths, and reset controls.".to_string(),
                    ),
                    SettingsCategory::Appearance => (
                        "Appearance",
                        "Themes, accent colors, typography, and diff visuals.".to_string(),
                    ),
                    SettingsCategory::Editor => (
                        "Text Editor",
                        "Indentation, guides, wrapping, and save formatting.".to_string(),
                    ),
                    SettingsCategory::FilesPython => (
                        "Files & Python",
                        "Auto-save behavior, hidden files, and Python tooling.".to_string(),
                    ),
                    SettingsCategory::Terminal => (
                        "Terminal",
                        "Default shell, font sizing, and command behavior.".to_string(),
                    ),
                    SettingsCategory::Security => (
                        "Security & Privacy",
                        "Sandbox guardrails, preview safety, and API key protection.".to_string(),
                    ),
                    SettingsCategory::Shortcuts => (
                        "Shortcuts",
                        "Keyboard bindings for navigation, editing, and AI review.".to_string(),
                    ),
                    SettingsCategory::AIProviders => (
                        "AI Providers",
                        "Configure cloud APIs and local inference endpoints.".to_string(),
                    ),
                    SettingsCategory::LocalModels => (
                        "Local Model Server",
                        "Manage LM Studio, Ollama, and llama.cpp local models.".to_string(),
                    ),
                }
            };

            // Content header bar with title + subtitle + hairline divider
            let (hr, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), Sense::hover());
            ui.painter().text(
                Pos2::new(hr.left() + 22.0, hr.top() + 19.0),
                Align2::LEFT_CENTER,
                header_title,
                FontId::proportional(15.5),
                text_bright,
            );
            ui.painter().text(
                Pos2::new(hr.left() + 22.0, hr.top() + 37.0),
                Align2::LEFT_CENTER,
                &header_sub,
                FontId::proportional(11.0),
                text_muted,
            );
            ui.painter().line_segment(
                [
                    Pos2::new(hr.left() + 22.0, hr.bottom() - 1.0),
                    Pos2::new(hr.right() - 22.0, hr.bottom() - 1.0),
                ],
                Stroke::new(1.0_f32, divider_col),
            );

            // Contextual header actions
            if !searching && self.category == SettingsCategory::AIProviders {
                let btn_r = Rect::from_min_max(
                    Pos2::new(hr.right() - 142.0, hr.center().y - 15.0),
                    Pos2::new(hr.right() - 28.0, hr.center().y + 15.0),
                );
                let bresp = ui.interact(btn_r, Id::new("settings_add_model_btn"), Sense::click());
                ui.painter().rect_filled(
                    btn_r,
                    Rounding::same(8.0),
                    if bresp.hovered() {
                        accent
                    } else {
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 230)
                    },
                );
                icons::draw_plus_icon(
                    ui,
                    Pos2::new(btn_r.left() + 14.0, btn_r.center().y),
                    accent_fg,
                );
                ui.painter().text(
                    Pos2::new(btn_r.left() + 25.0, btn_r.center().y),
                    Align2::LEFT_CENTER,
                    "Add model",
                    FontId::proportional(12.2),
                    accent_fg,
                );
                if bresp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if bresp.on_hover_text("Add custom AI provider").clicked() {
                    self.open_add_model_modal();
                }
            } else if !searching && self.category == SettingsCategory::Security {
                let (sc, total) = self.security_score();
                let (badge_lbl, badge_col) = if sc == total {
                    ("Hardened", theme::ACCENT_GREEN)
                } else if sc >= 5 {
                    ("Protected", accent)
                } else {
                    ("Review", theme::ACCENT_YELLOW)
                };
                let pill_txt = format!("{badge_lbl}  {sc}/{total}");
                let bg = Color32::from_rgba_unmultiplied(badge_col.r(), badge_col.g(), badge_col.b(), 28);
                let br = Color32::from_rgba_unmultiplied(badge_col.r(), badge_col.g(), badge_col.b(), 110);
                let pr = Rect::from_min_max(
                    Pos2::new(hr.right() - 140.0, hr.center().y - 12.0),
                    Pos2::new(hr.right() - 28.0, hr.center().y + 12.0),
                );
                ui.painter().rect_filled(pr, Rounding::same(12.0), bg);
                ui.painter()
                    .rect_stroke(pr, Rounding::same(12.0), Stroke::new(1.0_f32, br));
                ui.painter().text(
                    pr.center(),
                    Align2::CENTER_CENTER,
                    pill_txt,
                    FontId::proportional(11.0),
                    badge_col,
                );
            }
            let _ = &mut close_page;

            // Scrollable main settings body (compact margins + clean scrollbar gutter)
            Frame::none()
                .inner_margin(Margin {
                    left: 22.0,
                    right: 14.0,
                    top: 10.0,
                    bottom: 16.0,
                })
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("settings_redesign_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let body_w = (ui.available_width() - 12.0).max(480.0);
                            ui.set_min_width(body_w);
                            ui.set_max_width(body_w);

                            let match_q = |keys: &str| q.is_empty() || keys.contains(&q);
                            let mut any_section_shown = false;

                            // --------- APPEARANCE ---------
                            if (self.category == SettingsCategory::Appearance && !searching)
                                || (searching
                                    && match_q(
                                        "appearance theme mode light dark system color palette nord dracula catppuccin tokyo night oled solarized cool mist daylight kilo olive slate accent swatch density compact spacious diff highlight intensity animation speed font size text",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    draw_section_header(ui, "Appearance", &pal);
                                }
                                // 3 visual mini-window theme mode cards
                                let gap = 14.0_f32;
                                let card_w = ((body_w - gap * 2.0) / 3.0).max(110.0);
                                let card_h = 100.0_f32;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
                                    for (mode, lbl) in [
                                        (ThemeMode::Light, "Light"),
                                        (ThemeMode::Dark, "Dark"),
                                        (ThemeMode::System, "System"),
                                    ] {
                                        let sel = self.theme_mode == mode;
                                        ui.vertical(|ui| {
                                            let (pr, presp) = ui.allocate_exact_size(
                                                Vec2::new(card_w, card_h),
                                                Sense::click(),
                                            );
                                            draw_theme_preview_card(ui, pr, mode, sel, accent);
                                            if presp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if presp.clicked() {
                                                self.theme_mode = mode;
                                            }
                                            ui.add_space(6.0);
                                            let (lr, _) = ui.allocate_exact_size(
                                                Vec2::new(card_w, 18.0),
                                                Sense::hover(),
                                            );
                                            let lbl_col = if sel { text_bright } else { text_muted };
                                            match mode {
                                                ThemeMode::Light => icons::draw_sun_icon(
                                                    ui,
                                                    Pos2::new(lr.center().x - 20.0, lr.center().y),
                                                    lbl_col,
                                                ),
                                                ThemeMode::Dark => icons::draw_moon_icon_bg(
                                                    ui,
                                                    Pos2::new(lr.center().x - 20.0, lr.center().y),
                                                    lbl_col,
                                                    bg_main,
                                                ),
                                                ThemeMode::System => icons::draw_monitor_icon(
                                                    ui,
                                                    Pos2::new(lr.center().x - 26.0, lr.center().y),
                                                    lbl_col,
                                                ),
                                            }
                                            ui.painter().text(
                                                Pos2::new(lr.center().x + 6.0, lr.center().y),
                                                Align2::CENTER_CENTER,
                                                lbl,
                                                FontId::proportional(11.8),
                                                lbl_col,
                                            );
                                        });
                                    }
                                });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Dark Themes", &pal);
                                // 4x2 visual theme swatch gallery
                                let tgap = 10.0_f32;
                                let tw = ((body_w - tgap * 3.0) / 4.0).max(120.0);
                                let th = 64.0_f32;
                                for row in 0..2 {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(tgap, 0.0);
                                        for col in 0..4 {
                                            let idx = row * 4 + col;
                                            let name = COLOR_THEMES[idx];
                                            let pv = theme::dark_theme_preview(idx);
                                            let sel = self.color_theme_idx == idx;
                                            let (tr, tresp) = ui.allocate_exact_size(
                                                Vec2::new(tw, th),
                                                Sense::click(),
                                            );
                                            draw_theme_swatch_card(ui, tr, pv, name, sel, accent, &pal);
                                            if tresp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if tresp.on_hover_text(format!("Apply {name}")).clicked() {
                                                self.color_theme_idx = idx;
                                                if self.theme_mode == ThemeMode::Light {
                                                    self.theme_mode = ThemeMode::Dark;
                                                }
                                            }
                                        }
                                    });
                                    ui.add_space(tgap);
                                }

                                ui.add_space(8.0);
                                draw_section_header(ui, "Light Themes", &pal);
                                let lw = ((body_w - tgap * 2.0) / 3.0).max(120.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(tgap, 0.0);
                                    for (idx, name) in LIGHT_THEMES.iter().enumerate() {
                                        let pv = theme::light_theme_preview(idx);
                                        let sel = self.light_theme_idx == idx;
                                        let (tr, tresp) = ui.allocate_exact_size(
                                            Vec2::new(lw, 58.0),
                                            Sense::click(),
                                        );
                                        draw_theme_swatch_card(ui, tr, pv, name, sel, accent, &pal);
                                        if tresp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if tresp.on_hover_text(format!("Apply {name}")).clicked() {
                                            self.light_theme_idx = idx;
                                            if self.theme_mode == ThemeMode::Dark {
                                                self.theme_mode = ThemeMode::Light;
                                            }
                                        }
                                    }
                                });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Personalization", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        draw_setting_row_pad(
                                            ui,
                                            "Accent color",
                                            "Highlight active tabs, toggles, borders, and primary buttons.",
                                            row_pad_y,
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing =
                                                        Vec2::new(4.0, 0.0);
                                                    for (idx, col) in
                                                        ACCENT_SWATCHES.iter().enumerate()
                                                    {
                                                        let sel = self.accent_idx == idx;
                                                        let (sr, sresp) = ui.allocate_exact_size(
                                                            Vec2::splat(25.0),
                                                            Sense::click(),
                                                        );
                                                        if sel {
                                                            ui.painter().circle_stroke(
                                                                sr.center(),
                                                                10.8,
                                                                Stroke::new(1.6_f32, *col),
                                                            );
                                                        } else if sresp.hovered() {
                                                            ui.painter().rect_filled(
                                                                sr,
                                                                Rounding::same(7.0),
                                                                hover_bg,
                                                            );
                                                        }
                                                        ui.painter().circle_filled(
                                                            sr.center(),
                                                            7.8,
                                                            *col,
                                                        );
                                                        if sel {
                                                            icons::draw_check_icon(
                                                                ui,
                                                                sr.center(),
                                                                theme::contrast_fg(*col),
                                                            );
                                                        }
                                                        if sresp.hovered() {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                        }
                                                        if sresp
                                                            .on_hover_text(ACCENT_NAMES[idx])
                                                            .clicked()
                                                        {
                                                            self.accent_idx = idx;
                                                        }
                                                    }
                                                });
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);

                                        draw_setting_row_pad(
                                            ui,
                                            "Interface density",
                                            "Control row spacing inside Settings cards.",
                                            row_pad_y,
                                            |ui| {
                                                draw_segmented_str(
                                                    ui,
                                                    "ui_density_seg",
                                                    &[
                                                        ("compact", "Compact"),
                                                        ("comfortable", "Comfortable"),
                                                        ("spacious", "Spacious"),
                                                    ],
                                                    &mut self.ui_density,
                                                    accent,
                                                    &pal,
                                                );
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);

                                        let mut autosave = self.auto_save;
                                        draw_setting_row_pad(
                                            ui,
                                            "Auto Save",
                                            "Automatically save edited files after a short delay.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_autosave_app",
                                                    &mut autosave,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.auto_save = autosave;
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "AI Diff & Review", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 4.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut pct = (self.diff_highlight_intensity * 100.0).round();
                                        draw_setting_row_pad(
                                            ui,
                                            "Highlight intensity",
                                            "Opacity of green/red diff boxes and borders.",
                                            row_pad_y,
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    let frac = ((pct - 10.0) / 90.0).clamp(0.0, 1.0);
                                                    if let Some(nf) = draw_modern_slider_bar(
                                                        ui,
                                                        "diff_intensity_sl",
                                                        140.0,
                                                        frac,
                                                        accent,
                                                    ) {
                                                        pct = ((10.0 + nf * 90.0) / 5.0).round() * 5.0;
                                                        self.diff_highlight_intensity =
                                                            (pct / 100.0).clamp(0.1, 1.0);
                                                    }
                                                    draw_value_pill(
                                                        ui,
                                                        &format!("{}%", pct as i32),
                                                        48.0,
                                                    );
                                                });
                                            },
                                        );
                                        let pv_int = self.diff_highlight_intensity;
                                        let del_bg = crate::app::review::diff_del_bg(pv_int);
                                        let del_br = crate::app::review::diff_del_border(pv_int);
                                        let add_bg = crate::app::review::diff_add_bg(pv_int);
                                        let add_br = crate::app::review::diff_add_border(pv_int);
                                        let txt_col = if is_light {
                                            Color32::from_rgb(24, 24, 27)
                                        } else {
                                            Color32::from_rgb(240, 240, 236)
                                        };
                                        Frame::none()
                                            .fill(del_bg)
                                            .stroke(Stroke::new(1.0_f32, del_br))
                                            .rounding(Rounding::same(4.0))
                                            .inner_margin(Margin::symmetric(8.0, 3.0))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.label(
                                                    RichText::new("- let sum = 0;")
                                                        .size(11.0)
                                                        .monospace()
                                                        .color(txt_col),
                                                );
                                            });
                                        ui.add_space(3.0);
                                        Frame::none()
                                            .fill(add_bg)
                                            .stroke(Stroke::new(1.0_f32, add_br))
                                            .rounding(Rounding::same(4.0))
                                            .inner_margin(Margin::symmetric(8.0, 3.0))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.label(
                                                    RichText::new("+ let sum = 0.0; const tax = 0.18;")
                                                        .size(11.0)
                                                        .monospace()
                                                        .color(txt_col),
                                                );
                                            });
                                        ui.add_space(8.0);
                                        draw_row_divider(ui, divider_col);

                                        draw_setting_row_pad(
                                            ui,
                                            "Animation speed",
                                            "Typing speed when AI writes code into the editor.",
                                            row_pad_y,
                                            |ui| {
                                                draw_segmented_str(
                                                    ui,
                                                    "diff_anim_seg",
                                                    &[
                                                        ("slow", "Slow"),
                                                        ("normal", "Normal"),
                                                        ("fast", "Fast"),
                                                        ("off", "Off"),
                                                    ],
                                                    &mut self.diff_anim_speed,
                                                    accent,
                                                    &pal,
                                                );
                                            },
                                        );
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Text Size", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut efs = self.font_size;
                                        draw_font_slider_row(
                                            ui,
                                            "Editor",
                                            "Code editor, tabs, and diff view.",
                                            "reset_efs",
                                            &mut efs,
                                            10.0..=24.0,
                                            13.5,
                                            accent,
                                        );
                                        self.font_size = efs;
                                        draw_row_divider(ui, divider_col);
                                        let mut tfs = self.term_font_size;
                                        draw_font_slider_row(
                                            ui,
                                            "Terminal",
                                            "Inbuilt PowerShell, CMD, and Python output.",
                                            "reset_tfs",
                                            &mut tfs,
                                            10.0..=18.0,
                                            12.0,
                                            accent,
                                        );
                                        self.term_font_size = tfs;
                                    });
                            }

                            // --------- TEXT EDITOR ---------
                            if (self.category == SettingsCategory::Editor && !searching)
                                || (searching
                                    && match_q(
                                        "editor tab size spaces line numbers indent guides auto close brackets match word wrap minimap trim trailing whitespace final newline line highlight intensity",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                }
                                draw_section_header(ui, "Editing & Formatting", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        draw_setting_row_pad(
                                            ui,
                                            "Tab Size",
                                            "Spaces inserted per Tab (4 is PEP 8 standard).",
                                            row_pad_y,
                                            |ui| {
                                                draw_segmented_usize(
                                                    ui,
                                                    "tab_size_seg",
                                                    &[(2, "2"), (4, "4"), (8, "8")],
                                                    &mut self.tab_size,
                                                    accent,
                                                    &pal,
                                                );
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);
                                        let mut ap = self.auto_pairs;
                                        draw_setting_row_pad(
                                            ui,
                                            "Auto Closing Brackets",
                                            "Insert matching (), [], {}, \"\", and '' pairs.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_autopairs", &mut ap, accent);
                                            },
                                        );
                                        self.auto_pairs = ap;
                                        draw_row_divider(ui, divider_col);
                                        let mut ttw = self.trim_trailing_whitespace;
                                        draw_setting_row_pad(
                                            ui,
                                            "Trim Trailing Whitespace",
                                            "Remove stray spaces/tabs at line ends when saving.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_trim_ws", &mut ttw, accent);
                                            },
                                        );
                                        self.trim_trailing_whitespace = ttw;
                                        draw_row_divider(ui, divider_col);
                                        let mut ifn = self.insert_final_newline;
                                        draw_setting_row_pad(
                                            ui,
                                            "Insert Final Newline",
                                            "Ensure saved files end with a trailing newline.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_final_nl", &mut ifn, accent);
                                            },
                                        );
                                        self.insert_final_newline = ifn;
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Visual Guides & Display", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut ln = self.show_line_numbers;
                                        draw_setting_row_pad(
                                            ui,
                                            "Line Numbers",
                                            "Display line numbers in the editor gutter.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_linenums", &mut ln, accent);
                                            },
                                        );
                                        self.show_line_numbers = ln;
                                        draw_row_divider(ui, divider_col);
                                        let mut ig = self.show_indent_guides;
                                        draw_setting_row_pad(
                                            ui,
                                            "Indentation Guides",
                                            "Render vertical guides for nested code blocks.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_indentguides", &mut ig, accent);
                                            },
                                        );
                                        self.show_indent_guides = ig;
                                        draw_row_divider(ui, divider_col);
                                        let mut mb = self.match_brackets;
                                        draw_setting_row_pad(
                                            ui,
                                            "Match Brackets",
                                            "Highlight matching brackets near the cursor.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_matchbrackets", &mut mb, accent);
                                            },
                                        );
                                        self.match_brackets = mb;
                                        draw_row_divider(ui, divider_col);
                                        let mut ww = self.word_wrap;
                                        draw_setting_row_pad(
                                            ui,
                                            "Word Wrap",
                                            "Wrap long code lines inside the editor viewport.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_wordwrap", &mut ww, accent);
                                            },
                                        );
                                        self.word_wrap = ww;
                                        draw_row_divider(ui, divider_col);
                                        let mut mm = self.show_minimap;
                                        draw_setting_row_pad(
                                            ui,
                                            "Minimap",
                                            "Show the vertical code overview bar on the right edge.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_minimap_ed", &mut mm, accent);
                                            },
                                        );
                                        self.show_minimap = mm;
                                        draw_row_divider(ui, divider_col);
                                        let mut lha = self.line_highlight_alpha;
                                        draw_setting_row_pad(
                                            ui,
                                            "Active Line Highlight",
                                            "Background highlight opacity for the cursor line.",
                                            row_pad_y,
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    let frac = (lha / 0.30).clamp(0.0, 1.0);
                                                    if let Some(nf) = draw_modern_slider_bar(
                                                        ui,
                                                        "line_hl_sl_ed",
                                                        140.0,
                                                        frac,
                                                        accent,
                                                    ) {
                                                        lha = (nf * 0.30).clamp(0.0, 0.30);
                                                    }
                                                    draw_value_pill(
                                                        ui,
                                                        &format!("{}%", (lha * 100.0).round() as i32),
                                                        48.0,
                                                    );
                                                });
                                            },
                                        );
                                        self.line_highlight_alpha = lha;
                                    });
                            }

                            // --------- FILES & PYTHON ---------
                            if (self.category == SettingsCategory::FilesPython && !searching)
                                || (searching
                                    && match_q(
                                        "files auto save delay focus loss hidden dotfiles minimap format ruff black hover docs python diagnostics ast errors problems",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                }
                                draw_section_header(ui, "Saving & Explorer", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut autosave = self.auto_save;
                                        draw_setting_row_pad(
                                            ui,
                                            "Auto Save",
                                            "Automatically write changes to disk while editing.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_autosave_fp", &mut autosave, accent);
                                            },
                                        );
                                        self.auto_save = autosave;
                                        draw_row_divider(ui, divider_col);
                                        draw_setting_row_pad(
                                            ui,
                                            "Auto Save Delay",
                                            "Wait time after typing stops before saving.",
                                            row_pad_y,
                                            |ui| {
                                                let mut d = self.auto_save_delay_ms as usize;
                                                draw_segmented_usize(
                                                    ui,
                                                    "autosave_delay_seg",
                                                    &[(300, "300ms"), (600, "600ms"), (1000, "1s"), (2000, "2s")],
                                                    &mut d,
                                                    accent,
                                                    &pal,
                                                );
                                                self.auto_save_delay_ms = d as u64;
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);
                                        let mut focus_save = self.auto_save_on_focus_loss;
                                        draw_setting_row_pad(
                                            ui,
                                            "Auto Save on Focus Loss",
                                            "Save dirty files when switching away from the editor.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_autosave_focus", &mut focus_save, accent);
                                            },
                                        );
                                        self.auto_save_on_focus_loss = focus_save;
                                        draw_row_divider(ui, divider_col);
                                        let mut hf = self.show_hidden_files;
                                        draw_setting_row_pad(
                                            ui,
                                            "Show Hidden Files & Folders",
                                            "Show .git, .venv, venv, __pycache__ and dotfiles in Explorer.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_hidden_files", &mut hf, accent);
                                            },
                                        );
                                        self.show_hidden_files = hf;
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Python Tooling", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut diag = self.diagnostics_enabled;
                                        draw_setting_row_pad(
                                            ui,
                                            "Syntax Diagnostics",
                                            "Check Python files with ast.parse and flag errors.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_diag", &mut diag, accent);
                                            },
                                        );
                                        self.diagnostics_enabled = diag;
                                        draw_row_divider(ui, divider_col);
                                        let mut fos = self.format_on_save;
                                        draw_setting_row_pad(
                                            ui,
                                            "Format on Save",
                                            "Format Python files with ruff/black on save (Shift+Alt+F).",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_format_on_save", &mut fos, accent);
                                            },
                                        );
                                        self.format_on_save = fos;
                                        draw_row_divider(ui, divider_col);
                                        let mut hd = self.show_hover_docs;
                                        draw_setting_row_pad(
                                            ui,
                                            "Hover Docs",
                                            "Show signature & docs tooltip when hovering code.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_hover_docs", &mut hd, accent);
                                            },
                                        );
                                        self.show_hover_docs = hd;
                                    });
                            }

                            // --------- TERMINAL ---------
                            if (self.category == SettingsCategory::Terminal && !searching)
                                || (searching
                                    && match_q(
                                        "terminal font size shell powershell cmd pwsh autocomplete clear run venv tab bar style modern classic preview",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                }
                                draw_section_header(ui, "Shell & Behavior", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        draw_setting_row_pad(
                                            ui,
                                            "Default Shell",
                                            "Choose the shell used to run commands and scripts.",
                                            row_pad_y,
                                            |ui| {
                                                draw_segmented_str(
                                                    ui,
                                                    "term_shell_seg",
                                                    &[
                                                        ("powershell", "PowerShell"),
                                                        ("pwsh", "pwsh"),
                                                        ("cmd", "CMD"),
                                                    ],
                                                    &mut self.term_shell,
                                                    accent,
                                                    &pal,
                                                );
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);
                                        let mut ac = self.term_autocomplete;
                                        draw_setting_row_pad(
                                            ui,
                                            "Command Autocomplete",
                                            "Show suggestion popup for commands, flags, and files.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_term_ac", &mut ac, accent);
                                            },
                                        );
                                        self.term_autocomplete = ac;
                                        draw_row_divider(ui, divider_col);
                                        let mut clr = self.term_clear_on_run;
                                        draw_setting_row_pad(
                                            ui,
                                            "Clear Before Run",
                                            "Clear previous output when running a script.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_term_clear", &mut clr, accent);
                                            },
                                        );
                                        self.term_clear_on_run = clr;
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Display & Preview", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut tfs = self.term_font_size;
                                        draw_font_slider_row(
                                            ui,
                                            "Terminal Font Size",
                                            "Controls text size in the inbuilt terminal.",
                                            "reset_tfs_tab",
                                            &mut tfs,
                                            10.0..=18.0,
                                            12.0,
                                            accent,
                                        );
                                        self.term_font_size = tfs;
                                        draw_row_divider(ui, divider_col);
                                        draw_setting_row_pad(
                                            ui,
                                            "Tab Bar Style",
                                            "Modern blends the active tab seamlessly into the panel.",
                                            row_pad_y,
                                            |ui| {
                                                draw_segmented_str(
                                                    ui,
                                                    "term_tab_style_seg",
                                                    &[("modern", "Modern"), ("classic", "Classic")],
                                                    &mut self.term_tab_style,
                                                    accent,
                                                    &pal,
                                                );
                                            },
                                        );
                                    });

                                ui.add_space(12.0);
                                // Live terminal preview box
                                Frame::none()
                                    .fill(pal.bg_terminal)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(14.0, 12.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 28.0);
                                        let pfx = if self.term_shell == "cmd" {
                                            "D:\\Editor> "
                                        } else {
                                            "PS D:\\Editor> "
                                        };
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 0.0;
                                            ui.label(
                                                RichText::new(pfx)
                                                    .monospace()
                                                    .size(self.term_font_size)
                                                    .color(accent),
                                            );
                                            ui.label(
                                                RichText::new("cargo --version")
                                                    .monospace()
                                                    .size(self.term_font_size)
                                                    .color(text_bright),
                                            );
                                        });
                                        ui.label(
                                            RichText::new("cargo 1.101.0 (stable)")
                                                .monospace()
                                                .size((self.term_font_size - 0.5).max(9.5))
                                                .color(text_muted),
                                        );
                                    });
                            }

                            // --------- SECURITY & PRIVACY ---------
                            if (self.category == SettingsCategory::Security && !searching)
                                || (searching
                                    && match_q(
                                        "security privacy sandbox workspace shell command delete folder confirm url scheme css stylesheet api key mask persist clear backup config",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                    draw_section_header(ui, "Security & Privacy", &pal);
                                }
                                // Hero Posture Score card
                                let (sc, total) = self.security_score();
                                let frac = sc as f32 / total as f32;
                                let status_col = if sc == total {
                                    theme::ACCENT_GREEN
                                } else if sc >= 5 {
                                    accent
                                } else {
                                    theme::ACCENT_YELLOW
                                };
                                let status_title = if sc == total {
                                    "Hardened configuration"
                                } else if sc >= 5 {
                                    "Standard protection active"
                                } else {
                                    "Review recommended — some guardrails are off"
                                };
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(status_col.r(), status_col.g(), status_col.b(), 100),
                                    ))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 14.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        ui.horizontal(|ui| {
                                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                                            ui.painter().rect_filled(
                                                ir,
                                                Rounding::same(8.0),
                                                Color32::from_rgba_unmultiplied(status_col.r(), status_col.g(), status_col.b(), 30),
                                            );
                                            icons::draw_shield_icon(ui, ir.center(), status_col);
                                            ui.add_space(6.0);
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(status_title)
                                                        .size(13.2)
                                                        .strong()
                                                        .color(text_bright),
                                                );
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{sc} of {total} recommended security checks enabled"
                                                    ))
                                                    .size(11.2)
                                                    .color(text_muted),
                                                );
                                            });
                                        });
                                        ui.add_space(10.0);
                                        let (bar_r, _) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 6.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            bar_r,
                                            Rounding::same(3.0),
                                            pal.border_strong,
                                        );
                                        let fw = (bar_r.width() * frac).max(6.0);
                                        ui.painter().rect_filled(
                                            Rect::from_min_size(bar_r.min, Vec2::new(fw, bar_r.height())),
                                            Rounding::same(3.0),
                                            status_col,
                                        );
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Workspace & AI Guardrails", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut sb = self.sec_workspace_sandbox;
                                        draw_setting_row_pad(
                                            ui,
                                            "Strict Workspace Sandbox",
                                            "Block AI file tools from modifying or deleting files outside the open folder.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_sandbox", &mut sb, accent);
                                            },
                                        );
                                        self.sec_workspace_sandbox = sb;
                                        draw_row_divider(ui, divider_col);

                                        let mut cs = self.sec_confirm_shell_cmds;
                                        draw_setting_row_pad(
                                            ui,
                                            "Always Confirm Shell Commands",
                                            "Prompt before running AI terminal commands even when Auto-Approve is ON.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_confirm_sh", &mut cs, accent);
                                            },
                                        );
                                        self.sec_confirm_shell_cmds = cs;
                                        draw_row_divider(ui, divider_col);

                                        let mut cd = self.sec_confirm_recursive_delete;
                                        draw_setting_row_pad(
                                            ui,
                                            "Always Confirm Folder Deletions",
                                            "Prompt before AI removes folders even when Auto-Approve is ON.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_confirm_del", &mut cd, accent);
                                            },
                                        );
                                        self.sec_confirm_recursive_delete = cd;
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Preview & Network Protection", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut bu = self.sec_block_unsafe_urls;
                                        draw_setting_row_pad(
                                            ui,
                                            "Block Unsafe Link Schemes",
                                            "Allow only http://, https://, and mailto: in Markdown and HTML previews.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_block_urls", &mut bu, accent);
                                            },
                                        );
                                        self.sec_block_unsafe_urls = bu;
                                        draw_row_divider(ui, divider_col);

                                        let mut bc = self.sec_block_external_css;
                                        draw_setting_row_pad(
                                            ui,
                                            "Restrict External Stylesheets",
                                            "Only load relative CSS files inside the HTML file's directory (blocks UNC/traversal).",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_block_css", &mut bc, accent);
                                            },
                                        );
                                        self.sec_block_external_css = bc;
                                        draw_row_divider(ui, divider_col);

                                        let mut lan = self.local_ai.config.serve_lan;
                                        draw_setting_row_pad(
                                            ui,
                                            "Bind Local AI Server to LAN (0.0.0.0)",
                                            if lan {
                                                "Warning: exposes local inference server to your entire local network."
                                            } else {
                                                "Safe: local AI server binds strictly to localhost (127.0.0.1)."
                                            },
                                            row_pad_y,
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    if lan {
                                                        draw_badge_pill(ui, "Exposed", theme::ACCENT_YELLOW);
                                                        ui.add_space(6.0);
                                                    }
                                                    draw_pill_toggle(ui, "sec_lan", &mut lan, accent);
                                                });
                                            },
                                        );
                                        if lan != self.local_ai.config.serve_lan {
                                            self.local_ai.config.serve_lan = lan;
                                            self.local_ai.config.save();
                                        }
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "API Key Privacy", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut mask_ui = self.sec_mask_api_keys_in_ui;
                                        draw_setting_row_pad(
                                            ui,
                                            "Mask API Keys in UI",
                                            "Prevent revealing plaintext API keys inside provider modals.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_mask_ui", &mut mask_ui, accent);
                                            },
                                        );
                                        if mask_ui && !self.sec_mask_api_keys_in_ui {
                                            self.draft_show_key = false;
                                        }
                                        self.sec_mask_api_keys_in_ui = mask_ui;
                                        draw_row_divider(ui, divider_col);

                                        let mut persist = self.sec_persist_api_keys;
                                        draw_setting_row_pad(
                                            ui,
                                            "Persist API Keys to Disk",
                                            "When off, keys stay in memory for this session only and are omitted from models.json.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_persist_keys", &mut persist, accent);
                                            },
                                        );
                                        if persist != self.sec_persist_api_keys {
                                            self.sec_persist_api_keys = persist;
                                            self.save_ai_config();
                                        }
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Quick Actions", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 12.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                            let clear_lbl = if self.confirm_clear_keys {
                                                "Confirm Clear All API Keys"
                                            } else {
                                                "Clear Saved API Keys"
                                            };
                                            let clear_col = if self.confirm_clear_keys {
                                                theme::ACCENT_RED
                                            } else {
                                                subtle_btn_bg
                                            };
                                            let clear_fg = if self.confirm_clear_keys {
                                                Color32::WHITE
                                            } else {
                                                text_primary
                                            };
                                            let cb = egui::Button::new(
                                                RichText::new(clear_lbl).size(11.6).color(clear_fg),
                                            )
                                            .fill(clear_col)
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                if self.confirm_clear_keys { theme::ACCENT_RED } else { card_border },
                                            ))
                                            .rounding(Rounding::same(7.0));
                                            if ui.add_sized([168.0, 30.0], cb).clicked() {
                                                if self.confirm_clear_keys {
                                                    for m in &mut self.ai_config.models {
                                                        m.api_key.clear();
                                                    }
                                                    self.draft_api_key.clear();
                                                    self.ai_config.save_with_keys(false);
                                                    self.confirm_clear_keys = false;
                                                    self.settings_status_msg = Some(("Cleared all API keys from memory and disk.".to_string(), false));
                                                } else {
                                                    self.confirm_clear_keys = true;
                                                }
                                            }

                                            let bk_btn = egui::Button::new(
                                                RichText::new("Clear Session Backups")
                                                    .size(11.6)
                                                    .color(text_primary),
                                            )
                                            .fill(subtle_btn_bg)
                                            .stroke(Stroke::new(1.0_f32, card_border))
                                            .rounding(Rounding::same(7.0));
                                            if ui.add_sized([156.0, 30.0], bk_btn).clicked() {
                                                self.confirm_clear_keys = false;
                                                let mut removed = 0usize;
                                                if let Ok(appdata) = std::env::var("APPDATA") {
                                                    let bdir = std::path::PathBuf::from(appdata).join("Editor").join("backups");
                                                    if let Ok(rd) = std::fs::read_dir(&bdir) {
                                                        for entry in rd.flatten() {
                                                            if std::fs::remove_file(entry.path()).is_ok() {
                                                                removed += 1;
                                                            }
                                                        }
                                                    }
                                                }
                                                self.settings_status_msg = Some((format!("Removed {removed} backup file(s)."), false));
                                            }

                                            let open_btn = egui::Button::new(
                                                RichText::new("Open Config Folder")
                                                    .size(11.6)
                                                    .color(text_primary),
                                            )
                                            .fill(subtle_btn_bg)
                                            .stroke(Stroke::new(1.0_f32, card_border))
                                            .rounding(Rounding::same(7.0));
                                            if ui.add_sized([144.0, 30.0], open_btn).clicked() {
                                                if let Some(dir) = Self::settings_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
                                                    let _ = super::python::silent_command("explorer.exe").arg(&dir).spawn();
                                                    self.settings_status_msg = Some(("Opened config folder in Explorer.".to_string(), false));
                                                }
                                            }
                                        });
                                        if let Some((msg, is_err)) = &self.settings_status_msg {
                                            ui.add_space(8.0);
                                            ui.label(
                                                RichText::new(msg)
                                                    .size(11.2)
                                                    .color(if *is_err { theme::ACCENT_RED } else { accent }),
                                            );
                                        }
                                    });
                            }

                            // --------- SHORTCUTS ---------
                            if (self.category == SettingsCategory::Shortcuts && !searching)
                                || (searching && match_q("shortcuts keybindings hotkeys ctrl alt shift f7 palette quick open symbol split preview review accept reject undo"))
                            {
                                any_section_shown = true;
                                if !searching {
                                    let gap = 14.0_f32;
                                    let cw = ((body_w - gap) * 0.5).max(160.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
                                        draw_shortcut_preview_card(ui, Vec2::new(cw, 102.0), true, accent);
                                        draw_shortcut_preview_card(ui, Vec2::new(cw, 102.0), false, accent);
                                    });
                                    ui.add_space(18.0);
                                }
                                let draw_shortcut_group = |ui: &mut egui::Ui, title: &str, rows: &[(&str, &str)]| {
                                    draw_section_header(ui, title, &pal);
                                    Frame::none()
                                        .fill(bg_card)
                                        .stroke(Stroke::new(1.0_f32, card_border))
                                        .rounding(Rounding::same(10.0))
                                        .inner_margin(Margin::symmetric(16.0, 2.0))
                                        .show(ui, |ui| {
                                            ui.set_width(body_w - 32.0);
                                            for (idx, (lbl, keys)) in rows.iter().enumerate() {
                                                if idx > 0 {
                                                    draw_row_divider(ui, divider_col);
                                                }
                                                let (r, _) = ui.allocate_exact_size(
                                                    Vec2::new(ui.available_width(), 36.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().text(
                                                    Pos2::new(r.left(), r.center().y),
                                                    Align2::LEFT_CENTER,
                                                    *lbl,
                                                    FontId::proportional(12.3),
                                                    text_bright,
                                                );
                                                let kg = ui.painter().layout_no_wrap(
                                                    (*keys).to_string(),
                                                    FontId::monospace(10.6),
                                                    text_primary,
                                                );
                                                let kw = kg.size().x + 18.0;
                                                let kr = Rect::from_min_max(
                                                    Pos2::new(r.right() - kw, r.center().y - 11.0),
                                                    Pos2::new(r.right(), r.center().y + 11.0),
                                                );
                                                ui.painter().rect_filled(kr, Rounding::same(6.0), pal.bg_input);
                                                ui.painter().rect_stroke(
                                                    kr,
                                                    Rounding::same(6.0),
                                                    Stroke::new(1.0_f32, pal.border_strong),
                                                );
                                                ui.painter().galley(
                                                    Pos2::new(
                                                        kr.center().x - kg.size().x * 0.5,
                                                        kr.center().y - kg.size().y * 0.5,
                                                    ),
                                                    kg,
                                                    text_primary,
                                                );
                                            }
                                        });
                                    ui.add_space(16.0);
                                };
                                draw_shortcut_group(
                                    ui,
                                    "Navigation & Windows",
                                    &[
                                        ("Command Palette", "Ctrl+Shift+P"),
                                        ("Quick Open File", "Ctrl+P"),
                                        ("Go to Symbol", "Ctrl+Shift+O"),
                                        ("Open Folder", "Ctrl+O"),
                                        ("Open File", "Ctrl+Alt+O"),
                                        ("Toggle Sidebar", "Ctrl+B"),
                                        ("Toggle Terminal", "Ctrl+`"),
                                        ("Toggle Split Editor", "Ctrl+\\"),
                                        ("Toggle Web Preview", "Ctrl+Shift+W"),
                                        ("Open Settings", "Ctrl+,"),
                                    ],
                                );
                                draw_shortcut_group(
                                    ui,
                                    "Editing & Search",
                                    &[
                                        ("Save File", "Ctrl+S"),
                                        ("Close Tab", "Ctrl+W"),
                                        ("Find in File", "Ctrl+F"),
                                        ("Find & Replace", "Ctrl+H"),
                                        ("Find in Files", "Ctrl+Shift+F"),
                                        ("Toggle Comment", "Ctrl+/"),
                                        ("Duplicate Line", "Ctrl+D"),
                                        ("Move Line Up / Down", "Alt+Up / Down"),
                                        ("Zoom In / Out / Reset", "Ctrl+= / - / 0"),
                                    ],
                                );
                                draw_shortcut_group(
                                    ui,
                                    "AI Diff Review",
                                    &[
                                        ("Accept Current Chunk", "Alt+Y"),
                                        ("Reject Current Chunk", "Alt+N"),
                                        ("Accept All Chunks", "Alt+Shift+Y"),
                                        ("Reject All Chunks", "Alt+Shift+N"),
                                        ("Next / Previous Chunk", "F7 / Shift+F7"),
                                        ("Undo Last AI Apply", "Ctrl+Z"),
                                    ],
                                );
                            }

                            // --------- AI PROVIDERS ---------
                            if (self.category == SettingsCategory::AIProviders && !searching)
                                || (searching
                                    && match_q(
                                        "ai providers models api key endpoint openai anthropic ollama openrouter opencode responses commit generate",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("AI Providers")
                                                .size(12.0)
                                                .strong()
                                                .color(text_muted),
                                        );
                                        if ui.small_button("+ Add model").clicked() {
                                            self.open_add_model_modal();
                                        }
                                    });
                                    ui.add_space(6.0);
                                }
                                self.draw_ai_providers_panel(ui, body_w, bg_card, card_border, accent);
                            }

                            // --------- LOCAL MODEL SERVER ---------
                            if (self.category == SettingsCategory::LocalModels && !searching)
                                || (searching
                                    && match_q("local model server llama cpp gguf lmstudio ollama port gpu context vulkan cuda"))
                            {
                                any_section_shown = true;
                                self.local_ai.ensure_scanned();
                                if searching {
                                    ui.add_space(12.0);
                                    draw_section_header(ui, "Local Model Server", &pal);
                                }
                                self.draw_local_models_panel(ui, body_w, bg_card, card_border, divider_col, accent);
                            }

                            // --------- ABOUT ---------
                            if (self.category == SettingsCategory::About && !searching)
                                || (searching && match_q("about version editor rust eframe github releases config reset defaults diagnostics export"))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                    draw_section_header(ui, "About", &pal);
                                }
                                let active_theme_name = if pal.is_light {
                                    LIGHT_THEMES.get(self.light_theme_idx).copied().unwrap_or(LIGHT_THEMES[0])
                                } else {
                                    COLOR_THEMES.get(self.color_theme_idx).copied().unwrap_or(COLOR_THEMES[0])
                                };
                                let accent_name = ACCENT_NAMES.get(self.accent_idx).copied().unwrap_or("Mint Green");
                                let (sec_ok, sec_tot) = self.security_score();

                                // Hero identity card with accent stripe and proper vector icon links
                                let hero_resp = Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(12.0))
                                    .inner_margin(Margin::symmetric(22.0, 20.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 44.0);
                                        ui.horizontal(|ui| {
                                            let (br, _) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
                                            ui.painter().rect_filled(
                                                br,
                                                Rounding::same(13.0),
                                                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 20),
                                            );
                                            icons::draw_app_badge(ui, br.center(), 44.0);
                                            ui.add_space(12.0);
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new("Rusty Coder")
                                                            .size(19.0)
                                                            .strong()
                                                            .color(text_bright),
                                                    );
                                                    draw_badge_pill(ui, "v0.0.1-beta", accent);
                                                    draw_badge_pill(ui, "Windows x64", text_muted);
                                                });
                                                ui.add_space(2.0);
                                                ui.label(
                                                    RichText::new("Lightweight native code editor with integrated terminal, notebooks, and AI workflows.")
                                                        .size(11.9)
                                                        .color(text_muted),
                                                );
                                                ui.add_space(10.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                                    let draw_link_pill = |ui: &mut egui::Ui, id_s: &str, label: &str, url: &str, is_gh: bool| {
                                                        let g = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(11.3), text_bright);
                                                        let w = g.size().x + 48.0;
                                                        let (lr, lresp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
                                                        let fill = if lresp.hovered() {
                                                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 30)
                                                        } else {
                                                            subtle_btn_bg
                                                        };
                                                        let br_c = if lresp.hovered() { accent } else { card_border };
                                                        ui.painter().rect_filled(lr, Rounding::same(7.0), fill);
                                                        ui.painter().rect_stroke(lr, Rounding::same(7.0), Stroke::new(1.0_f32, br_c));
                                                        let ic_c = if lresp.hovered() { accent } else { text_primary };
                                                        if is_gh {
                                                            icons::draw_github_icon_bg(ui, Pos2::new(lr.left() + 14.0, lr.center().y), ic_c, fill);
                                                        } else {
                                                            icons::draw_globe_icon(ui, Pos2::new(lr.left() + 14.0, lr.center().y), ic_c);
                                                        }
                                                        ui.painter().galley(
                                                            Pos2::new(lr.left() + 26.0, lr.center().y - g.size().y * 0.5),
                                                            g,
                                                            text_bright,
                                                        );
                                                        icons::draw_arrow_right_small(ui, Pos2::new(lr.right() - 12.0, lr.center().y), if lresp.hovered() { accent } else { text_dim });
                                                        if lresp.hovered() {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                        }
                                                        let _ = ui.make_persistent_id(id_s);
                                                        if lresp.on_hover_text(url).clicked() {
                                                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                                                        }
                                                    };
                                                    draw_link_pill(ui, "about_gh_link", "GitHub Repo", "https://github.com/Ramizsk586/Editor", true);
                                                    draw_link_pill(ui, "about_rel_link", "Release Notes", "https://github.com/Ramizsk586/Editor/releases", false);
                                                });
                                            });
                                        });
                                        ui.add_space(14.0);
                                        draw_row_divider(ui, divider_col);
                                        ui.add_space(10.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                            for tech in ["Rust 2021", "eframe 0.30", "portable-pty", "vt100", "serde_json", "arboard"] {
                                                draw_badge_pill(ui, tech, text_muted);
                                            }
                                        });
                                    });
                                // Subtle accent top stripe inside the hero card
                                let hr_rect = hero_resp.response.rect;
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(hr_rect.left() + 18.0, hr_rect.top()),
                                        Vec2::new((hr_rect.width() - 36.0).max(20.0), 2.5),
                                    ),
                                    Rounding::same(1.5),
                                    accent.gamma_multiply(0.75),
                                );

                                ui.add_space(16.0);
                                // 3-column interactive quick stats strip
                                let sgap = 12.0_f32;
                                let sw = ((body_w - sgap * 2.0) / 3.0).max(140.0);
                                let mut jump_cat: Option<SettingsCategory> = None;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(sgap, 0.0);
                                    for (cid, label, value, sub, cat, col) in [
                                        ("stat_themes", "Themes", "11".to_string(), format!("{active_theme_name}"), SettingsCategory::Appearance, accent),
                                        ("stat_ai", "AI Models", self.ai_config.models.len().to_string(), if self.sec_persist_api_keys { "Keys saved locally".to_string() } else { "Session-only keys".to_string() }, SettingsCategory::AIProviders, theme::ACCENT_BLUE),
                                        ("stat_sec", "Security", format!("{sec_ok}/{sec_tot}"), if sec_ok == sec_tot { "Hardened".to_string() } else { "Checks enabled".to_string() }, SettingsCategory::Security, if sec_ok == sec_tot { theme::ACCENT_GREEN } else { theme::ACCENT_YELLOW }),
                                    ] {
                                        let (sr, sresp) = ui.allocate_exact_size(Vec2::new(sw, 72.0), Sense::click());
                                        let sbg = if sresp.hovered() { hover_bg } else { bg_card };
                                        let sbr = if sresp.hovered() { col } else { card_border };
                                        ui.painter().rect_filled(sr, Rounding::same(10.0), sbg);
                                        ui.painter().rect_stroke(sr, Rounding::same(10.0), Stroke::new(1.0_f32, sbr));
                                        let ib = Rect::from_min_size(Pos2::new(sr.left() + 14.0, sr.top() + 14.0), Vec2::splat(28.0));
                                        ui.painter().rect_filled(ib, Rounding::same(7.0), Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26));
                                        match cat {
                                            SettingsCategory::Appearance => icons::draw_palette_icon(ui, ib.center(), col),
                                            SettingsCategory::AIProviders => icons::draw_cpu_icon(ui, ib.center(), col),
                                            _ => icons::draw_shield_icon(ui, ib.center(), col),
                                        }
                                        ui.painter().text(Pos2::new(ib.right() + 10.0, ib.top() + 7.0), Align2::LEFT_CENTER, label, FontId::proportional(11.0), text_muted);
                                        ui.painter().text(Pos2::new(ib.right() + 10.0, ib.bottom() - 5.0), Align2::LEFT_CENTER, &value, FontId::proportional(16.0), text_bright);
                                        let sub_clip = Rect::from_min_max(Pos2::new(sr.left() + 14.0, sr.bottom() - 22.0), Pos2::new(sr.right() - 12.0, sr.bottom() - 4.0)).intersect(ui.clip_rect());
                                        ui.painter().with_clip_rect(sub_clip).text(Pos2::new(sr.left() + 14.0, sr.bottom() - 13.0), Align2::LEFT_CENTER, &sub, FontId::proportional(10.6), text_dim);
                                        if sresp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        let _ = ui.make_persistent_id(cid);
                                        if sresp.on_hover_text(format!("Open {label} settings")).clicked() {
                                            jump_cat = Some(cat);
                                        }
                                    }
                                });
                                if let Some(c) = jump_cat {
                                    self.category = c;
                                }

                                ui.add_space(18.0);
                                draw_section_header(ui, "Configuration & Storage", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 6.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let settings_path_s = Self::settings_path()
                                            .map(|p| p.to_string_lossy().to_string())
                                            .unwrap_or_else(|| "Unavailable".to_string());
                                        let models_path_s = AiConfig::config_path().to_string_lossy().to_string();
                                        let rows = [
                                            ("Active Theme", active_theme_name.to_string(), false, "theme"),
                                            ("Accent Color", accent_name.to_string(), false, "accent"),
                                            ("Settings File", settings_path_s.clone(), true, "settings"),
                                            ("AI Models Config", models_path_s.clone(), true, "models"),
                                        ];
                                        for (idx, (lbl, val, copyable, icon_kind)) in rows.iter().enumerate() {
                                            if idx > 0 {
                                                draw_row_divider(ui, divider_col);
                                            }
                                            let (rr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
                                            let ic_pos = Pos2::new(rr.left() + 8.0, rr.center().y);
                                            match *icon_kind {
                                                "theme" => icons::draw_palette_icon(ui, ic_pos, accent),
                                                "accent" => icons::draw_sparkle_icon(ui, ic_pos, accent),
                                                "settings" => icons::draw_code_icon(ui, ic_pos, text_muted),
                                                _ => icons::draw_cpu_icon(ui, ic_pos, text_muted),
                                            }
                                            ui.painter().text(
                                                Pos2::new(rr.left() + 26.0, rr.center().y),
                                                Align2::LEFT_CENTER,
                                                *lbl,
                                                FontId::proportional(12.0),
                                                text_bright,
                                            );
                                            let right_limit = if *copyable { rr.right() - 32.0 } else { rr.right() - 4.0 };
                                            let vclip = Rect::from_min_max(
                                                Pos2::new(rr.left() + 168.0, rr.top()),
                                                Pos2::new(right_limit.max(rr.left() + 180.0), rr.bottom()),
                                            ).intersect(ui.clip_rect());
                                            ui.painter().with_clip_rect(vclip).text(
                                                Pos2::new(rr.left() + 170.0, rr.center().y),
                                                Align2::LEFT_CENTER,
                                                val,
                                                FontId::monospace(11.0),
                                                text_muted,
                                            );
                                            if *copyable {
                                                let cp_r = Rect::from_center_size(Pos2::new(rr.right() - 14.0, rr.center().y), Vec2::splat(22.0));
                                                let cp_resp = ui.interact(cp_r, Id::new(("about_copy_path", idx)), Sense::click());
                                                if cp_resp.hovered() {
                                                    ui.painter().rect_filled(cp_r, Rounding::same(5.0), hover_bg);
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                icons::draw_copy_icon(ui, cp_r.center(), if cp_resp.hovered() { text_bright } else { text_dim });
                                                if cp_resp.on_hover_text("Copy path").clicked() {
                                                    ui.ctx().copy_text(val.clone());
                                                    self.settings_status_msg = Some((format!("Copied {lbl} path."), false));
                                                }
                                            }
                                        }
                                        draw_row_divider(ui, divider_col);
                                        ui.add_space(10.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                            let draw_icon_action = |ui: &mut egui::Ui, id_s: &str, label: &str, width: f32, fill: Color32, stroke_c: Color32, fg: Color32, kind: &str| -> bool {
                                                let (br, bresp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
                                                let bg = if bresp.hovered() && kind != "reset_hot" { hover_bg } else { fill };
                                                ui.painter().rect_filled(br, Rounding::same(8.0), bg);
                                                ui.painter().rect_stroke(br, Rounding::same(8.0), Stroke::new(1.0_f32, if bresp.hovered() && kind != "reset_hot" { pal.border_strong } else { stroke_c }));
                                                let ip = Pos2::new(br.left() + 16.0, br.center().y);
                                                match kind {
                                                    "folder" => icons::draw_folder_icon(ui, ip, fg),
                                                    "copy" => icons::draw_copy_icon(ui, ip, fg),
                                                    _ => icons::draw_toolbar_refresh(ui, ip, fg),
                                                }
                                                ui.painter().text(
                                                    Pos2::new(br.left() + 30.0, br.center().y),
                                                    Align2::LEFT_CENTER,
                                                    label,
                                                    FontId::proportional(11.6),
                                                    fg,
                                                );
                                                if bresp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                let _ = ui.make_persistent_id(id_s);
                                                bresp.clicked()
                                            };

                                            if draw_icon_action(ui, "about_open_cfg", "Open Config Folder", 158.0, subtle_btn_bg, card_border, text_primary, "folder") {
                                                if let Some(dir) = Self::settings_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
                                                    let _ = super::python::silent_command("explorer.exe").arg(&dir).spawn();
                                                    self.settings_status_msg = Some(("Opened config folder in Explorer.".to_string(), false));
                                                }
                                            }
                                            if draw_icon_action(ui, "about_copy_diag", "Copy Diagnostics", 144.0, subtle_btn_bg, card_border, text_primary, "copy") {
                                                let info = format!(
                                                    "Rusty Coder v0.0.1-beta\nTheme: {} (light={})\nAccent: {}\nFont: {}px / Terminal: {}px\nShell: {}\nProviders: {}\nSecurity score: {}/{}\n",
                                                    active_theme_name,
                                                    pal.is_light,
                                                    accent_name,
                                                    self.font_size,
                                                    self.term_font_size,
                                                    self.term_shell,
                                                    self.ai_config.models.len(),
                                                    sec_ok,
                                                    sec_tot
                                                );
                                                ui.ctx().copy_text(info);
                                                self.settings_status_msg = Some(("Copied non-secret diagnostics to clipboard.".to_string(), false));
                                            }
                                            let (rst_lbl, rst_fill, rst_stroke, rst_fg, rst_kind) = if self.confirm_reset_all {
                                                ("Confirm Reset All Settings", theme::ACCENT_RED, theme::ACCENT_RED, Color32::WHITE, "reset_hot")
                                            } else {
                                                ("Reset All Settings", subtle_btn_bg, card_border, theme::ACCENT_RED, "reset")
                                            };
                                            if draw_icon_action(ui, "about_reset_all", rst_lbl, if self.confirm_reset_all { 196.0 } else { 148.0 }, rst_fill, rst_stroke, rst_fg, rst_kind) {
                                                if self.confirm_reset_all {
                                                    self.reset_defaults();
                                                    self.confirm_reset_all = false;
                                                    self.settings_status_msg = Some(("Settings reset to defaults.".to_string(), false));
                                                } else {
                                                    self.confirm_reset_all = true;
                                                }
                                            }
                                        });
                                        if let Some((msg, is_err)) = &self.settings_status_msg {
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                                let mc = if *is_err { theme::ACCENT_RED } else { accent };
                                                icons::draw_check_icon(ui, ir.center(), mc);
                                                ui.label(RichText::new(msg).size(11.2).color(mc));
                                            });
                                        }
                                        ui.add_space(6.0);
                                    });
                            }

                            if searching && !any_section_shown {
                                ui.add_space(30.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new("No matching settings found")
                                            .size(14.0)
                                            .strong()
                                            .color(text_bright),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new("Try searching for \"theme\", \"security\", \"tab\", \"shell\", or \"ollama\".")
                                            .size(11.8)
                                            .color(text_muted),
                                    );
                                });
                            }

                            ui.add_space(22.0);
                        });
                });
        });

        // Persist changes automatically once user finishes interacting (no per-drag disk spam).
        let sig = self.compute_settings_sig();
        if sig != self.last_saved_sig && !ui.ctx().input(|i| i.pointer.any_down()) {
            self.last_saved_sig = sig;
            self.save();
        }

        close_page
    }

    fn draw_ai_providers_panel(
        &mut self,
        ui: &mut egui::Ui,
        body_w: f32,
        bg_card: Color32,
        card_border: Color32,
        accent: Color32,
    ) {
        let pal = theme::palette();
        let accent_fg = theme::contrast_fg(accent);
        let divider_col = pal.divider;
        let mut jump_security = false;

        // Summary strip with provider count + key storage status pill
        ui.horizontal(|ui| {
            let count_lbl = format!(
                "{} configured model{}",
                self.ai_config.models.len(),
                if self.ai_config.models.len() == 1 { "" } else { "s" }
            );
            ui.label(RichText::new(count_lbl).size(11.8).color(pal.text_muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (k_lbl, k_col) = if self.sec_persist_api_keys {
                    ("Keys saved locally", theme::ACCENT_YELLOW)
                } else {
                    ("Keys session-only", theme::ACCENT_GREEN)
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(k_lbl).size(10.5).color(k_col))
                            .fill(Color32::from_rgba_unmultiplied(k_col.r(), k_col.g(), k_col.b(), 24))
                            .stroke(Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(k_col.r(), k_col.g(), k_col.b(), 90),
                            ))
                            .rounding(Rounding::same(10.0)),
                    )
                    .on_hover_text("Change API key storage in Security & Privacy")
                    .clicked()
                {
                    jump_security = true;
                }
            });
        });
        if jump_security {
            self.category = SettingsCategory::Security;
            return;
        }
        ui.add_space(10.0);

        if self.ai_config.models.is_empty() {
            Frame::none()
                .fill(bg_card)
                .stroke(Stroke::new(1.0_f32, card_border))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::symmetric(20.0, 28.0))
                .show(ui, |ui| {
                    ui.set_width(body_w - 40.0);
                    ui.vertical_centered(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                        icons::draw_sparkle_icon(ui, ir.center(), accent);
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("No providers configured yet")
                                .size(13.8)
                                .strong()
                                .color(pal.text_bright),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(
                                "Connect a cloud provider (OpenAI, Anthropic, OpenRouter, OpenCode) or use Local Model Server.",
                            )
                            .size(11.6)
                            .color(pal.text_muted),
                        );
                        ui.add_space(12.0);
                        let cta = egui::Button::new(
                            RichText::new("+ Add custom provider")
                                .size(12.0)
                                .strong()
                                .color(accent_fg),
                        )
                        .fill(accent)
                        .rounding(Rounding::same(8.0));
                        if ui.add_sized([174.0, 32.0], cta).clicked() {
                            self.open_add_model_modal();
                        }
                    });
                });
            return;
        }

        let mut set_active: Option<usize> = None;
        let mut edit_idx: Option<usize> = None;
        let mut del_idx: Option<usize> = None;

        Frame::none()
            .fill(bg_card)
            .stroke(Stroke::new(1.0_f32, card_border))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(14.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(body_w - 28.0);
                let (th, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
                ui.painter().text(
                    Pos2::new(th.left() + 6.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Active",
                    FontId::proportional(10.6),
                    pal.text_dim,
                );
                ui.painter().text(
                    Pos2::new(th.left() + 54.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Provider",
                    FontId::proportional(10.6),
                    pal.text_dim,
                );
                ui.painter().text(
                    Pos2::new(th.left() + 186.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Model ID",
                    FontId::proportional(10.6),
                    pal.text_dim,
                );
                ui.painter().text(
                    Pos2::new(th.right() - 126.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Format",
                    FontId::proportional(10.6),
                    pal.text_dim,
                );
                ui.painter().text(
                    Pos2::new(th.right() - 10.0, th.center().y),
                    Align2::RIGHT_CENTER,
                    "Actions",
                    FontId::proportional(10.6),
                    pal.text_dim,
                );

                for (i, m) in self.ai_config.models.iter().enumerate() {
                    draw_row_divider(ui, divider_col);
                    let is_active = self.ai_config.active_idx == Some(i);
                    let (rr, rresp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
                    if is_active {
                        ui.painter().rect_filled(
                            rr.shrink2(Vec2::new(0.0, 2.0)),
                            Rounding::same(7.0),
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 24),
                        );
                    } else if rresp.hovered() {
                        ui.painter().rect_filled(
                            rr.shrink2(Vec2::new(0.0, 2.0)),
                            Rounding::same(7.0),
                            pal.bg_hover,
                        );
                    }

                    // Active radio dot
                    let rc = Pos2::new(rr.left() + 20.0, rr.center().y);
                    ui.painter().circle_stroke(
                        rc,
                        6.2,
                        Stroke::new(1.5_f32, if is_active { accent } else { pal.text_dim }),
                    );
                    if is_active {
                        ui.painter().circle_filled(rc, 3.0, accent);
                    }

                    // Provider clipped cleanly so long names never overlap Model ID
                    let p_clip = Rect::from_min_max(
                        Pos2::new(rr.left() + 52.0, rr.top()),
                        Pos2::new(rr.left() + 178.0, rr.bottom()),
                    )
                    .intersect(ui.clip_rect());
                    ui.painter().with_clip_rect(p_clip).text(
                        Pos2::new(rr.left() + 54.0, rr.center().y - 6.5),
                        Align2::LEFT_CENTER,
                        &m.provider,
                        FontId::proportional(12.2),
                        pal.text_bright,
                    );
                    let is_local_ep = m.endpoint.contains("127.0.0.1") || m.endpoint.contains("localhost");
                    let (key_lbl, key_col) = if !m.api_key.trim().is_empty() {
                        ("Key set", theme::ACCENT_GREEN)
                    } else if is_local_ep {
                        ("Local", pal.text_muted)
                    } else {
                        ("No key", theme::ACCENT_YELLOW)
                    };
                    ui.painter().with_clip_rect(p_clip).text(
                        Pos2::new(rr.left() + 54.0, rr.center().y + 8.5),
                        Align2::LEFT_CENTER,
                        key_lbl,
                        FontId::proportional(10.1),
                        key_col,
                    );

                    // Model ID clipped
                    let m_clip = Rect::from_min_max(
                        Pos2::new(rr.left() + 184.0, rr.top()),
                        Pos2::new((rr.right() - 134.0).max(rr.left() + 200.0), rr.bottom()),
                    )
                    .intersect(ui.clip_rect());
                    ui.painter().with_clip_rect(m_clip).text(
                        Pos2::new(rr.left() + 186.0, rr.center().y - 5.5),
                        Align2::LEFT_CENTER,
                        &m.model,
                        FontId::monospace(11.4),
                        if is_active { accent } else { pal.text_primary },
                    );
                    ui.painter().with_clip_rect(m_clip).text(
                        Pos2::new(rr.left() + 186.0, rr.center().y + 9.0),
                        Align2::LEFT_CENTER,
                        &m.endpoint,
                        FontId::proportional(9.8),
                        pal.text_dim,
                    );

                    // Format pill badge
                    let fmt_lbl = match m.api_format.as_str() {
                        "anthropic" => "Anthropic",
                        "ollama" | "ollama-generate" => "Ollama",
                        "openai-responses" => "Responses",
                        "opencode" => "OpenCode",
                        _ => "OpenAI",
                    };
                    let pr = Rect::from_min_size(
                        Pos2::new(rr.right() - 128.0, rr.center().y - 9.5),
                        Vec2::new(62.0, 19.0),
                    );
                    ui.painter()
                        .rect_filled(pr, Rounding::same(6.0), pal.bg_input);
                    ui.painter().rect_stroke(
                        pr,
                        Rounding::same(6.0),
                        Stroke::new(1.0_f32, pal.border),
                    );
                    ui.painter().text(
                        pr.center(),
                        Align2::CENTER_CENTER,
                        fmt_lbl,
                        FontId::proportional(9.8),
                        pal.text_muted,
                    );

                    // Edit + Delete buttons
                    let dr = Rect::from_center_size(
                        Pos2::new(rr.right() - 16.0, rr.center().y),
                        Vec2::splat(24.0),
                    );
                    let dresp = ui.interact(dr, Id::new(("ai_prov_del", i)), Sense::click());
                    if dresp.hovered() {
                        ui.painter()
                            .rect_filled(dr, Rounding::same(5.0), pal.bg_hover);
                    }
                    icons::draw_toolbar_delete(
                        ui,
                        dr.center(),
                        if dresp.hovered() {
                            theme::ACCENT_RED
                        } else {
                            pal.text_muted
                        },
                    );

                    let er = Rect::from_center_size(
                        Pos2::new(rr.right() - 44.0, rr.center().y),
                        Vec2::splat(24.0),
                    );
                    let eresp = ui.interact(er, Id::new(("ai_prov_edit", i)), Sense::click());
                    if eresp.hovered() {
                        ui.painter()
                            .rect_filled(er, Rounding::same(5.0), pal.bg_hover);
                    }
                    icons::draw_edit_pencil_icon(
                        ui,
                        er.center(),
                        if eresp.hovered() {
                            pal.text_bright
                        } else {
                            pal.text_muted
                        },
                    );

                    if dresp.on_hover_text("Delete model").clicked() {
                        del_idx = Some(i);
                    } else if eresp.on_hover_text("Edit model").clicked() {
                        edit_idx = Some(i);
                    } else if rresp.clicked() {
                        set_active = Some(i);
                    }
                }
            });

        if let Some(i) = set_active {
            self.ai_config.active_idx = Some(i);
            self.save_ai_config();
        }
        if let Some(i) = edit_idx {
            self.open_edit_model_modal(i);
        }
        if let Some(i) = del_idx {
            self.ai_config.models.remove(i);
            self.ai_config.active_idx = if self.ai_config.models.is_empty() {
                None
            } else {
                Some(
                    self.ai_config
                        .active_idx
                        .unwrap_or(0)
                        .min(self.ai_config.models.len() - 1),
                )
            };
            self.save_ai_config();
        }
    }

    fn draw_local_models_panel(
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
                                RichText::new(local_ai::format_bytes(target_model.size_bytes))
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
                            local_ai::format_bytes(m.size_bytes),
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
                    local_ai::format_bytes(self.local_ai.total_models_size())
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
                                                ui.set_width(modal_w - 8.0);
                                                egui::ScrollArea::vertical()
                                                    .id_salt("provider_presets_scroll")
                                                    .max_height(160.0)
                                                    .show(ui, |ui| {
                                                        for (idx, &(name, url, fmt)) in matches.iter().enumerate() {
                                                            let is_first = idx == 0;
                                                            let (rr, rresp) = ui.allocate_exact_size(
                                                                Vec2::new(modal_w - 16.0, 26.0),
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
                                        let spawned = super::python::silent_command("curl.exe")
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

fn draw_section_header(ui: &mut egui::Ui, title: &str, pal: &theme::Palette) {
    ui.label(
        RichText::new(title)
            .size(11.6)
            .strong()
            .color(pal.text_muted),
    );
    ui.add_space(6.0);
}

fn draw_badge_pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    let g = ui.painter().layout_no_wrap(
        text.to_string(),
        FontId::proportional(10.0),
        color,
    );
    let (r, _) = ui.allocate_exact_size(Vec2::new(g.size().x + 12.0, 18.0), Sense::hover());
    ui.painter().rect_filled(
        r,
        Rounding::same(9.0),
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 24),
    );
    ui.painter().rect_stroke(
        r,
        Rounding::same(9.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 80)),
    );
    ui.painter().galley(
        Pos2::new(r.center().x - g.size().x * 0.5, r.center().y - g.size().y * 0.5),
        g,
        color,
    );
}

fn draw_segmented_str(
    ui: &mut egui::Ui,
    id_salt: &str,
    options: &[(&str, &str)],
    value: &mut String,
    accent: Color32,
    pal: &theme::Palette,
) {
    let accent_fg = theme::contrast_fg(accent);
    Frame::none()
        .fill(pal.bg_input)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(2.5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                for &(key, label) in options.iter() {
                    let active = value.as_str() == key;
                    let g = ui.painter().layout_no_wrap(
                        label.to_string(),
                        FontId::proportional(11.1),
                        if active { accent_fg } else { pal.text_muted },
                    );
                    let w = (g.size().x + 18.0).max(46.0);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 23.0), Sense::click());
                    let _ = ui.make_persistent_id((id_salt, key));
                    if active {
                        ui.painter().rect_filled(r, Rounding::same(6.0), accent);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r, Rounding::same(6.0), pal.bg_hover);
                    }
                    ui.painter().galley(
                        Pos2::new(r.center().x - g.size().x * 0.5, r.center().y - g.size().y * 0.5),
                        g,
                        if active { accent_fg } else { pal.text_muted },
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        *value = key.to_string();
                    }
                }
            });
        });
}

fn draw_segmented_usize(
    ui: &mut egui::Ui,
    id_salt: &str,
    options: &[(usize, &str)],
    value: &mut usize,
    accent: Color32,
    pal: &theme::Palette,
) {
    let accent_fg = theme::contrast_fg(accent);
    Frame::none()
        .fill(pal.bg_input)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(2.5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                for &(key, label) in options.iter() {
                    let active = *value == key;
                    let g = ui.painter().layout_no_wrap(
                        label.to_string(),
                        FontId::proportional(11.1),
                        if active { accent_fg } else { pal.text_muted },
                    );
                    let w = (g.size().x + 18.0).max(40.0);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 23.0), Sense::click());
                    let _ = ui.make_persistent_id((id_salt, key));
                    if active {
                        ui.painter().rect_filled(r, Rounding::same(6.0), accent);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r, Rounding::same(6.0), pal.bg_hover);
                    }
                    ui.painter().galley(
                        Pos2::new(r.center().x - g.size().x * 0.5, r.center().y - g.size().y * 0.5),
                        g,
                        if active { accent_fg } else { pal.text_muted },
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        *value = key;
                    }
                }
            });
        });
}

fn draw_theme_swatch_card(
    ui: &egui::Ui,
    r: Rect,
    pv: theme::ThemePreviewColors,
    name: &str,
    selected: bool,
    accent: Color32,
    pal: &theme::Palette,
) {
    let p = ui.painter();
    let rnd = Rounding::same(9.0);
    p.rect_filled(r, rnd, pv.editor);
    // Title strip at top
    let top_h = 10.0;
    p.rect_filled(
        Rect::from_min_size(r.left_top(), Vec2::new(r.width(), top_h)),
        Rounding { nw: 9.0, ne: 9.0, sw: 0.0, se: 0.0 },
        pv.title_bar,
    );
    // Mini sidebar
    let side_w = r.width() * 0.24;
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(r.left(), r.top() + top_h),
            Pos2::new(r.left() + side_w, r.bottom() - 20.0),
        ),
        Rounding::ZERO,
        pv.sidebar,
    );
    // Tiny simulated code lines
    for (i, wfrac) in [0.46_f32, 0.34, 0.54].iter().enumerate() {
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(r.left() + side_w + 8.0, r.top() + top_h + 6.0 + i as f32 * 6.5),
                Vec2::new((r.width() - side_w - 20.0) * *wfrac, 2.8),
            ),
            Rounding::same(1.5),
            if i == 0 { pv.accent_hint } else { pv.text_bar },
        );
    }
    // Bottom label strip
    let lbl_bar = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 20.0), r.right_bottom());
    p.rect_filled(
        lbl_bar,
        Rounding { nw: 0.0, ne: 0.0, sw: 9.0, se: 9.0 },
        pv.title_bar,
    );
    p.circle_filled(Pos2::new(lbl_bar.left() + 10.0, lbl_bar.center().y), 3.4, pv.accent_hint);
    let label_col = if selected { accent } else { pal.text_bright };
    let _ = label_col;
    let pv_is_dark = (0.2126 * pv.title_bar.r() as f32
        + 0.7152 * pv.title_bar.g() as f32
        + 0.0722 * pv.title_bar.b() as f32)
        < 130.0;
    p.text(
        Pos2::new(lbl_bar.left() + 19.0, lbl_bar.center().y),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(10.0),
        if pv_is_dark { Color32::from_rgb(232, 234, 240) } else { Color32::from_rgb(24, 28, 36) },
    );
    if selected {
        p.rect_stroke(r, rnd, Stroke::new(2.0_f32, accent));
        let ck = Pos2::new(r.right() - 10.0, r.top() + 10.0);
        p.circle_filled(ck, 6.2, accent);
        icons::draw_check_icon(ui, ck, theme::contrast_fg(accent));
    } else {
        p.rect_stroke(r, rnd, Stroke::new(1.0_f32, pv.border));
    }
}

fn draw_row_divider(ui: &mut egui::Ui, color: Color32) {
    let y = ui.cursor().top();
    ui.painter().line_segment(
        [
            Pos2::new(ui.max_rect().left(), y),
            Pos2::new(ui.max_rect().right(), y),
        ],
        Stroke::new(1.0_f32, color),
    );
}

fn draw_setting_row(ui: &mut egui::Ui, title: &str, desc: &str, right: impl FnOnce(&mut egui::Ui)) {
    draw_setting_row_pad(ui, title, desc, 12.0, right);
}

fn draw_setting_row_pad(
    ui: &mut egui::Ui,
    title: &str,
    desc: &str,
    pad_y: f32,
    right: impl FnOnce(&mut egui::Ui),
) {
    let pal = theme::palette();
    Frame::none()
        .inner_margin(Margin::symmetric(0.0, pad_y))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(title)
                            .size(12.6)
                            .strong()
                            .color(pal.text_bright),
                    );
                    ui.label(RichText::new(desc).size(11.1).color(pal.text_dim));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), right);
            });
        });
}

fn draw_pill_toggle(ui: &mut egui::Ui, id_salt: &str, value: &mut bool, accent: Color32) {
    let pal = theme::palette();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    let bg = if *value {
        accent
    } else if pal.is_light {
        Color32::from_rgb(203, 210, 219)
    } else {
        theme::mix_color(pal.bg_card, pal.border_strong, 0.75)
    };
    ui.painter().rect_filled(r, Rounding::same(11.0), bg);
    let knob_x = if *value {
        r.right() - 11.0
    } else {
        r.left() + 11.0
    };
    ui.painter().circle_filled(
        Pos2::new(knob_x, r.center().y),
        8.0,
        if *value {
            theme::contrast_fg(accent)
        } else if pal.is_light {
            Color32::WHITE
        } else {
            pal.text_primary
        },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let _ = id_salt;
    if resp.clicked() {
        *value = !*value;
    }
}

fn draw_value_pill(ui: &mut egui::Ui, text: &str, width: f32) {
    let pal = theme::palette();
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::same(6.0), pal.bg_input);
    ui.painter()
        .rect_stroke(r, Rounding::same(6.0), Stroke::new(1.0_f32, pal.border_strong));
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::monospace(10.8),
        pal.text_bright,
    );
}

fn draw_modern_slider_bar(
    ui: &mut egui::Ui,
    id_salt: &str,
    track_w: f32,
    fraction: f32,
    accent: Color32,
) -> Option<f32> {
    let pal = theme::palette();
    let frac = fraction.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(track_w, 24.0), Sense::hover());
    let resp = ui.interact(rect, Id::new(id_salt), Sense::click_and_drag());
    let pad = 8.0_f32;
    let x0 = rect.left() + pad;
    let x1 = rect.right() - pad;
    let span = (x1 - x0).max(1.0);
    let cy = rect.center().y;

    let mut out = None;
    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let nf = ((pos.x - x0) / span).clamp(0.0, 1.0);
            out = Some(nf);
        }
    }
    let display_f = out.unwrap_or(frac);
    let kx = x0 + span * display_f;

    let p = ui.painter();
    p.rect_filled(
        Rect::from_min_max(Pos2::new(x0, cy - 2.5), Pos2::new(x1, cy + 2.5)),
        Rounding::same(2.5),
        pal.border_strong,
    );
    if kx > x0 {
        p.rect_filled(
            Rect::from_min_max(Pos2::new(x0, cy - 2.5), Pos2::new(kx, cy + 2.5)),
            Rounding::same(2.5),
            accent,
        );
    }
    let r = if resp.hovered() || resp.dragged() { 7.6 } else { 6.6 };
    p.circle_filled(
        Pos2::new(kx, cy),
        r,
        if pal.is_light { Color32::WHITE } else { Color32::from_rgb(245, 245, 242) },
    );
    p.circle_stroke(
        Pos2::new(kx, cy),
        r,
        Stroke::new(
            1.5_f32,
            if resp.hovered() || resp.dragged() { accent } else { pal.border_strong },
        ),
    );
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    out
}

fn draw_log_u32_slider(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut u32,
    min_v: u32,
    max_v: u32,
    accent: Color32,
) {
    let lbl = value.to_string();
    draw_value_pill(ui, &lbl, 62.0);
    ui.add_space(10.0);
    let lo = (min_v.max(1) as f32).ln();
    let hi = (max_v.max(min_v + 1) as f32).ln();
    let frac = ((((*value).clamp(min_v, max_v)) as f32).ln() - lo) / (hi - lo);
    if let Some(nf) = draw_modern_slider_bar(ui, id_salt, 190.0, frac, accent) {
        let raw = (lo + nf * (hi - lo)).exp();
        let snapped = ((raw / 256.0).round() * 256.0).clamp(min_v as f32, max_v as f32) as u32;
        *value = snapped.max(min_v).min(max_v);
    }
}

fn draw_font_slider_row(
    ui: &mut egui::Ui,
    title: &str,
    desc: &str,
    reset_id: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    accent: Color32,
) {
    let pal = theme::palette();
    draw_setting_row(ui, title, desc, |ui| {
        let (rr, rresp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
        ui.painter().rect_filled(
            rr,
            Rounding::same(6.0),
            if rresp.hovered() { pal.bg_hover } else { pal.bg_input },
        );
        ui.painter().rect_stroke(rr, Rounding::same(6.0), Stroke::new(1.0_f32, pal.border));
        icons::draw_toolbar_refresh(ui, rr.center(), pal.text_muted);
        if rresp.on_hover_text("Reset").clicked() {
            *value = default_val;
        }
        ui.add_space(8.0);
        let txt = format!("{value:.1}px").replace(".0px", "px");
        draw_value_pill(ui, &txt, 54.0);
        ui.add_space(8.0);
        ui.label(RichText::new("A").size(14.5).color(pal.text_muted));
        let lo = *range.start();
        let hi = *range.end();
        let frac = ((*value - lo) / (hi - lo).max(0.001)).clamp(0.0, 1.0);
        if let Some(nf) = draw_modern_slider_bar(ui, reset_id, 160.0, frac, accent) {
            let v = lo + nf * (hi - lo);
            *value = ((v * 2.0).round() / 2.0).clamp(lo, hi);
        }
        ui.label(RichText::new("A").size(10.5).color(pal.text_muted));
    });
}

fn draw_modal_input(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut String,
    hint: &str,
    width: f32,
    password: bool,
    accent: Color32,
) -> egui::Response {
    let pal = theme::palette();
    let fid = Id::new(id_salt);
    let has_focus = ui.memory(|m| m.has_focus(fid));
    let (fr, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    ui.painter().rect_filled(fr, Rounding::same(8.0), pal.bg_input);
    ui.painter().rect_stroke(
        fr,
        Rounding::same(8.0),
        Stroke::new(1.0_f32, if has_focus { accent } else { pal.border_strong }),
    );
    let inner = fr.shrink2(Vec2::new(10.0, 2.0));
    let mut sub = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    sub.set_clip_rect(inner);
    sub.add_sized(
        [inner.width(), 20.0],
        egui::TextEdit::singleline(value)
            .id(fid)
            .desired_width(inner.width())
            .clip_text(true)
            .password(password)
            .hint_text(hint)
            .frame(false),
    )
}

fn draw_theme_preview_card(
    ui: &egui::Ui,
    r: Rect,
    mode: ThemeMode,
    selected: bool,
    accent: Color32,
) {
    let pal = theme::palette();
    let p = ui.painter();
    let rnd = Rounding::same(10.0);
    let draw_mini_window = |clip: Rect, light: bool| {
        let cp = p.with_clip_rect(clip);
        let backdrop = if light {
            Color32::from_rgb(176, 198, 232)
        } else {
            Color32::from_rgb(20, 36, 62)
        };
        cp.rect_filled(r, rnd, backdrop);
        let win = r.shrink2(Vec2::new(15.0, 13.0));
        let win_bg = if light {
            Color32::from_rgb(242, 245, 250)
        } else {
            Color32::from_rgb(22, 24, 28)
        };
        cp.rect_filled(win, Rounding::same(7.0), win_bg);
        for (i, dc) in [
            Color32::from_rgb(255, 95, 86),
            Color32::from_rgb(255, 189, 46),
            Color32::from_rgb(39, 201, 63),
        ]
        .iter()
        .enumerate()
        {
            cp.circle_filled(
                Pos2::new(win.left() + 10.0 + i as f32 * 7.5, win.top() + 9.0),
                2.1,
                *dc,
            );
        }
        let bar_c = if light {
            Color32::from_rgb(208, 215, 226)
        } else {
            Color32::from_rgb(56, 60, 68)
        };
        for i in 0..4 {
            cp.rect_filled(
                Rect::from_min_size(
                    Pos2::new(win.left() + 8.0, win.top() + 21.0 + i as f32 * 9.5),
                    Vec2::new(if i == 0 { 26.0 } else { 19.0 }, 3.4),
                ),
                Rounding::same(1.5),
                bar_c,
            );
        }
        let ed = Rect::from_min_max(
            Pos2::new(win.left() + 42.0, win.top() + 17.0),
            Pos2::new(win.right() - 8.0, win.bottom() - 8.0),
        );
        cp.rect_filled(
            ed,
            Rounding::same(5.0),
            if light { Color32::WHITE } else { Color32::from_rgb(32, 35, 42) },
        );
        for i in 0..3 {
            cp.rect_filled(
                Rect::from_min_size(
                    Pos2::new(ed.left() + 9.0, ed.top() + 9.0 + i as f32 * 9.0),
                    Vec2::new((ed.width() - 24.0) * if i == 1 { 0.85 } else { 0.55 }, 3.2),
                ),
                Rounding::same(1.5),
                if i == 0 { accent.gamma_multiply(0.75) } else { bar_c },
            );
        }
        cp.circle_filled(
            Pos2::new(ed.right() - 9.0, ed.bottom() - 8.5),
            4.0,
            accent,
        );
    };

    match mode {
        ThemeMode::Light => draw_mini_window(r, true),
        ThemeMode::Dark => draw_mini_window(r, false),
        ThemeMode::System => {
            let split = Rect::from_min_max(r.left_top(), Pos2::new(r.center().x, r.bottom()));
            let split_r = Rect::from_min_max(Pos2::new(r.center().x, r.top()), r.right_bottom());
            draw_mini_window(split, true);
            draw_mini_window(split_r, false);
        }
    }

    if selected {
        p.rect_stroke(r, rnd, Stroke::new(2.0_f32, accent));
    } else {
        p.rect_stroke(r, rnd, Stroke::new(1.0_f32, pal.border_strong));
    }
}

fn draw_shortcut_preview_card(ui: &mut egui::Ui, size: Vec2, is_ctrl: bool, accent: Color32) {
    let pal = theme::palette();
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    let backdrop = if pal.is_light {
        Color32::from_rgb(220, 230, 244)
    } else {
        theme::mix_color(pal.bg_card, Color32::from_rgb(20, 32, 54), 0.6)
    };
    p.rect_filled(r, Rounding::same(10.0), backdrop);
    p.rect_stroke(r, Rounding::same(10.0), Stroke::new(1.0_f32, pal.border_strong));
    let win = r.shrink2(Vec2::new(16.0, 14.0));
    p.rect_filled(win, Rounding::same(6.0), pal.bg_editor);
    for (i, dc) in [
        Color32::from_rgb(255, 95, 86),
        Color32::from_rgb(255, 189, 46),
        Color32::from_rgb(39, 201, 63),
    ]
    .iter()
    .enumerate()
    {
        p.circle_filled(
            Pos2::new(win.left() + 9.0 + i as f32 * 7.0, win.top() + 8.0),
            2.0,
            *dc,
        );
    }
    let labels = if is_ctrl {
        ["Ctrl+P", "Ctrl+S", "Ctrl+,"]
    } else {
        ["Alt+Y", "Alt+N", "F7"]
    };
    let accent_fg = theme::contrast_fg(accent);
    for (i, lbl) in labels.iter().enumerate() {
        let kr = if is_ctrl {
            Rect::from_min_size(
                Pos2::new(win.left() + 26.0 + i as f32 * 50.0, win.top() + 24.0),
                Vec2::new(44.0, 20.0),
            )
        } else {
            Rect::from_min_size(
                Pos2::new(win.left() + 18.0, win.top() + 18.0 + i as f32 * 18.0),
                Vec2::new(44.0, 15.0),
            )
        };
        if kr.right() <= win.right() - 4.0 && kr.bottom() <= win.bottom() - 4.0 {
            p.rect_filled(
                kr,
                Rounding::same(5.0),
                if i == 0 { accent } else { pal.bg_input },
            );
            p.rect_stroke(
                kr,
                Rounding::same(5.0),
                Stroke::new(1.0_f32, if i == 0 { accent } else { pal.border_strong }),
            );
            p.text(
                kr.center(),
                Align2::CENTER_CENTER,
                *lbl,
                FontId::monospace(8.8),
                if i == 0 { accent_fg } else { pal.text_primary },
            );
        }
    }
}
