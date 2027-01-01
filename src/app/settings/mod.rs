mod storage;
mod ui;

use crate::app::ai::AiConfig;
use crate::app::ai::local::LocalAiManager;
use eframe::egui::Color32;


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

pub(in crate::app::settings) const ACCENT_SWATCHES: [Color32; 10] = [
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

pub(in crate::app::settings) const ACCENT_NAMES: [&str; 10] = [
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

pub(in crate::app::settings) const COLOR_THEMES: [&str; 8] = [
    "Kilo Warm Dark",
    "Charcoal Olive",
    "Midnight Slate",
    "Nord Frost",
    "Dracula Pro",
    "Catppuccin Mocha",
    "Tokyo Night",
    "Obsidian OLED",
];

pub(in crate::app::settings) const LIGHT_THEMES: [&str; 3] = ["Daylight Paper", "Solarized Light", "Cool Mist"];

pub(in crate::app::settings) fn shorten_executable_path(path: &str) -> String {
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
pub(in crate::app::settings) struct StagedModel {
    pub(in crate::app::settings) id: String,
    pub(in crate::app::settings) reasoning: bool,
    pub(in crate::app::settings) images: bool,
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
    pub(in crate::app::settings) confirm_reset_all: bool,
    pub(in crate::app::settings) confirm_clear_keys: bool,
    pub(in crate::app::settings) settings_status_msg: Option<(String, bool)>,
    pub(in crate::app::settings) last_saved_sig: u64,
    pub ai_config: AiConfig,
    pub local_ai: LocalAiManager,
    pub model_modal_open: bool,
    pub(in crate::app::settings) editing_model_idx: Option<usize>,
    pub(in crate::app::settings) draft_provider: String,
    pub(in crate::app::settings) draft_api_format: String,
    pub(in crate::app::settings) draft_endpoint: String,
    pub(in crate::app::settings) draft_api_key: String,
    pub(in crate::app::settings) draft_model_input: String,
    pub(in crate::app::settings) draft_reasoning: bool,
    pub(in crate::app::settings) draft_images: bool,
    pub(in crate::app::settings) draft_models: Vec<StagedModel>,
    pub(in crate::app::settings) draft_show_key: bool,
    pub(in crate::app::settings) draft_error: Option<String>,
    pub(in crate::app::settings) detected_models: Vec<(String, bool)>,
    pub(in crate::app::settings) detecting_models: bool,
    pub(in crate::app::settings) detected_models_rx: Option<std::sync::mpsc::Receiver<Result<Vec<String>, String>>>,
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

