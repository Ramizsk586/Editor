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

const ACCENT_SWATCHES: [Color32; 6] = [
    Color32::from_rgb(138, 196, 250), // Blue
    Color32::from_rgb(208, 168, 252), // Purple
    Color32::from_rgb(248, 152, 196), // Pink
    Color32::from_rgb(242, 158, 146), // Coral
    Color32::from_rgb(244, 190, 122), // Amber
    Color32::from_rgb(122, 239, 160), // Mint Green (reference screenshot default)
];

const COLOR_THEMES: [&str; 3] = ["Kilo Warm Dark", "Charcoal Olive", "Midnight Slate"];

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
    pub accent_idx: usize,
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
            accent_idx: 5, // Mint green matching the Settings design screenshots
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
                        s.font_size = n.clamp(10.0, 24.0);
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
                        s.line_highlight_alpha = n.clamp(0.0, 0.30);
                    }
                }
                "diagnostics_enabled" => {
                    if let Ok(b) = v.parse::<bool>() {
                        s.diagnostics_enabled = b;
                    }
                }
                "term_font_size" => {
                    if let Ok(n) = v.parse::<f32>() {
                        s.term_font_size = n.clamp(9.0, 24.0);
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
                "accent_idx" => {
                    if let Ok(n) = v.parse::<usize>() {
                        s.accent_idx = n.min(ACCENT_SWATCHES.len() - 1);
                    }
                }
                "diff_highlight_intensity" => {
                    if let Ok(n) = v.parse::<f32>() {
                        s.diff_highlight_intensity = n.clamp(0.1, 1.0);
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
        s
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
            "font_size={}\ntab_size={}\nshow_line_numbers={}\nshow_indent_guides={}\nauto_pairs={}\nmatch_brackets={}\nword_wrap={}\nauto_save={}\nauto_save_delay_ms={}\nauto_save_on_focus_loss={}\nformat_on_save={}\nshow_hover_docs={}\nshow_hidden_files={}\nshow_minimap={}\nshow_btn_split={}\nshow_btn_md_edit={}\nshow_btn_md_split={}\nshow_btn_md_preview={}\nshow_btn_run={}\nshow_btn_debug={}\nline_highlight_alpha={}\ndiff_highlight_intensity={}\ndiff_anim_speed={}\ndiagnostics_enabled={}\nterm_font_size={}\nterm_autocomplete={}\nterm_clear_on_run={}\nterm_shell={}\nterm_tab_style={}\ntheme_mode={}\ncolor_theme_idx={}\naccent_idx={}\n",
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
            self.accent_idx,
        );
        let _ = std::fs::write(path, data);
    }

    pub fn accent_color(&self) -> Color32 {
        ACCENT_SWATCHES
            .get(self.accent_idx)
            .copied()
            .unwrap_or(ACCENT_SWATCHES[5])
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
        self.ai_config.save();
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
        let accent = self.accent_color();
        let bg_sidebar = Color32::from_rgb(26, 26, 24);
        let bg_main = Color32::from_rgb(31, 31, 28);
        let bg_card = Color32::from_rgb(39, 39, 35);
        let card_border = Color32::from_rgb(54, 54, 48);
        let divider_col = Color32::from_rgb(50, 50, 44);
        let nav_active_bg = Color32::from_rgb(46, 46, 41);

        let full_rect = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(full_rect, Rounding::same(7.0), bg_main);

        let nav_w = 212.0_f32.min(full_rect.width() * 0.34).max(150.0);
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
            Stroke::new(1.0_f32, Color32::from_rgb(44, 44, 39)),
        );

        // ================= LEFT SETTINGS SIDEBAR =================
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(nav_rect), |ui| {
            ui.set_clip_rect(nav_rect);
            Frame::none()
                .inner_margin(Margin::symmetric(12.0, 14.0))
                .show(ui, |ui| {
                    // Search settings pill
                    let fid = Id::new("settings_search_input");
                    let has_focus = ui.memory(|m| m.has_focus(fid));
                    let (sr, _) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::hover());
                    ui.painter().rect_filled(
                        sr,
                        Rounding::same(8.0),
                        Color32::from_rgb(38, 38, 34),
                    );
                    ui.painter().rect_stroke(
                        sr,
                        Rounding::same(8.0),
                        Stroke::new(
                            1.0_f32,
                            if has_focus {
                                accent
                            } else {
                                Color32::from_rgb(56, 56, 50)
                            },
                        ),
                    );
                    icons::draw_search_icon(
                        ui,
                        Pos2::new(sr.left() + 14.0, sr.center().y),
                        theme::TEXT_DIM,
                    );
                    let inner_s = Rect::from_min_max(
                        Pos2::new(sr.left() + 26.0, sr.top() + 2.0),
                        Pos2::new(sr.right() - 8.0, sr.bottom() - 2.0),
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
                            .hint_text("Search settings")
                            .frame(false),
                    );

                    ui.add_space(14.0);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);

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
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                r,
                                Rounding::same(7.0),
                                Color32::from_rgb(36, 36, 32),
                            );
                        }
                        let ic_col = if is_sel {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        };
                        let ic_pos = Pos2::new(r.left() + 16.0, r.center().y);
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
                            Pos2::new(r.left() + 34.0, r.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(12.6),
                            if is_sel {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_PRIMARY
                            },
                        );
                        resp.clicked()
                    };

                    let searching = !self.search_query.trim().is_empty();
                    for (cat, lbl) in [
                        (SettingsCategory::About, "About"),
                        (SettingsCategory::Appearance, "Appearance"),
                        (SettingsCategory::Editor, "Text Editor"),
                        (SettingsCategory::FilesPython, "Files & Python"),
                        (SettingsCategory::Terminal, "Terminal"),
                        (SettingsCategory::Shortcuts, "Shortcuts"),
                    ] {
                        if draw_nav(ui, cat, self.category, searching, lbl) {
                            self.category = cat;
                            self.search_query.clear();
                        }
                    }

                    ui.add_space(16.0);
                    ui.painter().text(
                        Pos2::new(ui.cursor().left() + 10.0, ui.cursor().top() + 8.0),
                        Align2::LEFT_CENTER,
                        "AI",
                        FontId::proportional(11.0),
                        theme::TEXT_DIM,
                    );
                    ui.add_space(18.0);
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
                });
        });

        // ================= RIGHT SETTINGS CONTENT =================
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content_rect), |ui| {
            ui.set_clip_rect(content_rect);
            let q = self.search_query.trim().to_lowercase();
            let searching = !q.is_empty();

            let header_title = if searching {
                "Search Results"
            } else {
                match self.category {
                    SettingsCategory::About => "About",
                    SettingsCategory::Appearance => "Appearance",
                    SettingsCategory::Editor => "Text Editor",
                    SettingsCategory::FilesPython => "Files & Python",
                    SettingsCategory::Terminal => "Terminal",
                    SettingsCategory::Shortcuts => "Shortcuts",
                    SettingsCategory::AIProviders => "AI Providers",
                    SettingsCategory::LocalModels => "Local Model Server",
                }
            };

            // Top content header bar (no close X button on Settings panel tabs)
            let (hr, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::hover());
            ui.painter().text(
                Pos2::new(hr.left() + 26.0, hr.center().y),
                Align2::LEFT_CENTER,
                header_title,
                FontId::proportional(14.5),
                theme::TEXT_BRIGHT,
            );

            // Contextual header buttons aligned cleanly to exact content right edge
            if !searching && self.category == SettingsCategory::AIProviders {
                let btn_r = Rect::from_min_max(
                    Pos2::new(hr.right() - 142.0, hr.center().y - 15.0),
                    Pos2::new(hr.right() - 32.0, hr.center().y + 15.0),
                );
                let bresp = ui.interact(btn_r, Id::new("settings_add_model_btn"), Sense::click());
                ui.painter().rect_filled(
                    btn_r,
                    Rounding::same(8.0),
                    if bresp.hovered() {
                        accent
                    } else {
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 235)
                    },
                );
                let dark_fg = Color32::from_rgb(16, 24, 18);
                icons::draw_plus_icon(ui, Pos2::new(btn_r.left() + 14.0, btn_r.center().y), dark_fg);
                ui.painter().text(
                    Pos2::new(btn_r.left() + 25.0, btn_r.center().y),
                    Align2::LEFT_CENTER,
                    "Add model",
                    FontId::proportional(12.2),
                    dark_fg,
                );
                if bresp.on_hover_text("Add custom AI provider").clicked() {
                    self.open_add_model_modal();
                }
            } else if !searching && self.category == SettingsCategory::Shortcuts {
                let btn_r = Rect::from_min_max(
                    Pos2::new(hr.right() - 122.0, hr.center().y - 14.0),
                    Pos2::new(hr.right() - 32.0, hr.center().y + 14.0),
                );
                let bresp =
                    ui.interact(btn_r, Id::new("settings_reset_shortcuts_btn"), Sense::click());
                ui.painter().rect_filled(
                    btn_r,
                    Rounding::same(7.0),
                    if bresp.hovered() {
                        Color32::from_rgb(56, 56, 50)
                    } else {
                        Color32::from_rgb(44, 44, 39)
                    },
                );
                ui.painter().rect_stroke(
                    btn_r,
                    Rounding::same(7.0),
                    Stroke::new(1.0_f32, card_border),
                );
                icons::draw_toolbar_refresh(
                    ui,
                    Pos2::new(btn_r.left() + 14.0, btn_r.center().y),
                    theme::TEXT_MUTED,
                );
                ui.painter().text(
                    Pos2::new(btn_r.left() + 26.0, btn_r.center().y),
                    Align2::LEFT_CENTER,
                    "Reset all",
                    FontId::proportional(11.8),
                    theme::TEXT_PRIMARY,
                );
                if bresp.clicked() {
                    self.reset_defaults();
                }
            }
            let _ = &mut close_page;

            // Scrollable main settings body
            Frame::none()
                .inner_margin(Margin {
                    left: 26.0,
                    right: 26.0,
                    top: 2.0,
                    bottom: 20.0,
                })
                .show(ui, |ui| {
                    egui::ScrollArea::both()
                        .id_salt("settings_redesign_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            // Keep a minimum Settings content width so descriptions and controls
                            // never collide/overlap when the window or sidebars are resized narrow.
                            let body_w = (ui.available_width() - 6.0).max(560.0);
                            ui.set_min_width(body_w);
                            ui.set_max_width(body_w);

                            let match_q = |keys: &str| q.is_empty() || keys.contains(&q);

                            // --------- APPEARANCE ---------
                            if (self.category == SettingsCategory::Appearance && !searching)
                                || (searching
                                    && match_q("appearance theme light dark system accent color font size text"))
                            {
                                // 3 visual mini-window theme preview cards
                                let gap = 14.0_f32;
                                let card_w = ((body_w - gap * 2.0) / 3.0).max(110.0);
                                let card_h = 104.0_f32;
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
                                            if presp.clicked() {
                                                self.theme_mode = mode;
                                            }
                                            ui.add_space(6.0);
                                            let (lr, _) = ui.allocate_exact_size(
                                                Vec2::new(card_w, 18.0),
                                                Sense::hover(),
                                            );
                                            let lbl_col = if sel {
                                                theme::TEXT_BRIGHT
                                            } else {
                                                theme::TEXT_MUTED
                                            };
                                            match mode {
                                                ThemeMode::Light => icons::draw_sun_icon(
                                                    ui,
                                                    Pos2::new(lr.center().x - 20.0, lr.center().y),
                                                    lbl_col,
                                                ),
                                                ThemeMode::Dark => icons::draw_moon_icon(
                                                    ui,
                                                    Pos2::new(lr.center().x - 20.0, lr.center().y),
                                                    lbl_col,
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

                                // Grouped theme / accent / auto-save card
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        // Row 1: Color theme selector
                                        draw_setting_row(
                                            ui,
                                            "Color theme",
                                            "One palette for the app, terminal, and code.",
                                            |ui| {
                                                let cur_name = COLOR_THEMES
                                                    .get(self.color_theme_idx)
                                                    .copied()
                                                    .unwrap_or(COLOR_THEMES[0]);
                                                egui::ComboBox::from_id_salt("color_theme_combo")
                                                    .selected_text(format!("Aa  {cur_name}"))
                                                    .width(176.0)
                                                    .show_ui(ui, |ui| {
                                                        for (idx, name) in
                                                            COLOR_THEMES.iter().enumerate()
                                                        {
                                                            ui.selectable_value(
                                                                &mut self.color_theme_idx,
                                                                idx,
                                                                format!("Aa  {name}"),
                                                            );
                                                        }
                                                    });
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);

                                        // Row 2: Accent color circular swatches
                                        draw_setting_row(
                                            ui,
                                            "Accent color",
                                            "Highlight active borders, toggles, and buttons.",
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing =
                                                        Vec2::new(6.0, 0.0);
                                                    for (idx, col) in
                                                        ACCENT_SWATCHES.iter().enumerate()
                                                    {
                                                        let sel = self.accent_idx == idx;
                                                        let (sr, sresp) = ui.allocate_exact_size(
                                                            Vec2::splat(28.0),
                                                            Sense::click(),
                                                        );
                                                        if sel {
                                                            ui.painter().rect_filled(
                                                                sr,
                                                                Rounding::same(7.0),
                                                                Color32::from_rgb(56, 56, 50),
                                                            );
                                                        } else if sresp.hovered() {
                                                            ui.painter().rect_filled(
                                                                sr,
                                                                Rounding::same(7.0),
                                                                Color32::from_rgb(48, 48, 43),
                                                            );
                                                        }
                                                        ui.painter().circle_filled(
                                                            sr.center(),
                                                            8.2,
                                                            *col,
                                                        );
                                                        if sresp.clicked() {
                                                            self.accent_idx = idx;
                                                        }
                                                    }
                                                });
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);

                                        // Row 3: Auto Save pill toggle
                                        let mut autosave = self.auto_save;
                                        draw_setting_row(
                                            ui,
                                            "Auto Save",
                                            "Automatically save edited files after a short delay.",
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
                                ui.label(
                                    RichText::new("AI Diff & Review")
                                        .size(12.2)
                                        .color(theme::TEXT_MUTED),
                                );
                                ui.add_space(8.0);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 4.0))
                                    .show(ui, |ui| {
                                        let mut pct = (self.diff_highlight_intensity * 100.0).round();
                                        draw_setting_row(
                                            ui,
                                            "Highlight intensity",
                                            "Opacity of green/red diff boxes and borders (live preview).",
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    let sl_w = 136.0_f32;
                                                    let sl_h = 20.0_f32;
                                                    let (sr, sresp) = ui.allocate_exact_size(
                                                        Vec2::new(sl_w, sl_h),
                                                        Sense::click_and_drag(),
                                                    );
                                                    let pad = 7.0_f32;
                                                    let track_l = sr.left() + pad;
                                                    let track_r = sr.right() - pad;
                                                    let track_w = (track_r - track_l).max(1.0);
                                                    if sresp.clicked() || sresp.dragged() {
                                                        if let Some(pos) = sresp.interact_pointer_pos() {
                                                            let frac = ((pos.x - track_l) / track_w).clamp(0.0, 1.0);
                                                            let raw = 10.0 + frac * 90.0;
                                                            pct = (raw / 5.0).round() * 5.0;
                                                            self.diff_highlight_intensity = (pct / 100.0).clamp(0.1, 1.0);
                                                            self.save();
                                                        }
                                                    }
                                                    let cy = sr.center().y;
                                                    let frac = ((pct - 10.0) / 90.0).clamp(0.0, 1.0);
                                                    let thumb_x = track_l + frac * track_w;
                                                    // Background rail
                                                    ui.painter().rect_filled(
                                                        Rect::from_min_max(
                                                            Pos2::new(track_l, cy - 2.5),
                                                            Pos2::new(track_r, cy + 2.5),
                                                        ),
                                                        Rounding::same(2.5),
                                                        Color32::from_rgb(70, 70, 62),
                                                    );
                                                    // Filled accent rail
                                                    ui.painter().rect_filled(
                                                        Rect::from_min_max(
                                                            Pos2::new(track_l, cy - 2.5),
                                                            Pos2::new(thumb_x, cy + 2.5),
                                                        ),
                                                        Rounding::same(2.5),
                                                        accent,
                                                    );
                                                    // Thumb handle
                                                    ui.painter().circle_filled(
                                                        Pos2::new(thumb_x, cy),
                                                        6.5,
                                                        if sresp.hovered() || sresp.dragged() {
                                                            Color32::WHITE
                                                        } else {
                                                            theme::TEXT_BRIGHT
                                                        },
                                                    );
                                                    ui.painter().circle_stroke(
                                                        Pos2::new(thumb_x, cy),
                                                        6.5,
                                                        Stroke::new(1.5_f32, accent),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!("{}%", pct as i32))
                                                            .size(11.5)
                                                            .monospace()
                                                            .color(theme::TEXT_BRIGHT),
                                                    );
                                                });
                                            },
                                        );
                                        // Live mini preview bar showing both red & green boxes
                                        ui.add_space(2.0);
                                        let pv_int = self.diff_highlight_intensity;
                                        let is_light = theme::palette().is_light;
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
                                            .rounding(Rounding::same(3.0))
                                            .inner_margin(Margin::symmetric(8.0, 2.0))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.label(
                                                    RichText::new("- let sum = 0")
                                                        .size(11.0)
                                                        .monospace()
                                                        .color(txt_col),
                                                );
                                            });
                                        ui.add_space(2.0);
                                        Frame::none()
                                            .fill(add_bg)
                                            .stroke(Stroke::new(1.0_f32, add_br))
                                            .rounding(Rounding::same(3.0))
                                            .inner_margin(Margin::symmetric(8.0, 2.0))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.label(
                                                    RichText::new("+ let sum = 0; const tax = 0.18;")
                                                        .size(11.0)
                                                        .monospace()
                                                        .color(txt_col),
                                                );
                                            });
                                        ui.add_space(6.0);
                                        draw_row_divider(ui, divider_col);

                                        let cur_speed = crate::app::review::DiffAnimSpeed::from_str_key(&self.diff_anim_speed);
                                        draw_setting_row(
                                            ui,
                                            "Animation speed",
                                            "Typing speed when AI writes code into the editor.",
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                                    for sp in [
                                                        crate::app::review::DiffAnimSpeed::Slow,
                                                        crate::app::review::DiffAnimSpeed::Normal,
                                                        crate::app::review::DiffAnimSpeed::Fast,
                                                        crate::app::review::DiffAnimSpeed::Off,
                                                    ] {
                                                        let active = cur_speed == sp;
                                                        let btn = egui::Button::new(
                                                            RichText::new(sp.label())
                                                                .size(11.2)
                                                                .color(if active { Color32::WHITE } else { theme::TEXT_PRIMARY }),
                                                        )
                                                        .fill(if active { accent } else { Color32::from_rgb(44, 44, 38) })
                                                        .rounding(Rounding::same(6.0));
                                                        if ui.add_sized([54.0, 24.0], btn).clicked() {
                                                            self.diff_anim_speed = sp.as_str_key().to_string();
                                                            self.save();
                                                        }
                                                    }
                                                });
                                            },
                                        );
                                    });

                                ui.add_space(18.0);
                                ui.label(
                                    RichText::new("Text size")
                                        .size(12.2)
                                        .color(theme::TEXT_MUTED),
                                );
                                ui.add_space(8.0);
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
                                            "Inbuilt PowerShell and Python output.",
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
                                        "editor tab size spaces line numbers indent guides auto close brackets match word wrap",
                                    ))
                            {
                                if searching {
                                    ui.add_space(14.0);
                                    ui.label(
                                        RichText::new("Text Editor")
                                            .size(12.2)
                                            .color(theme::TEXT_MUTED),
                                    );
                                    ui.add_space(6.0);
                                }
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut ts = self.tab_size;
                                        draw_setting_row(
                                            ui,
                                            "Tab Size",
                                            "Spaces inserted per Tab (4 is PEP 8 standard).",
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.selectable_value(&mut ts, 2, "2 spaces");
                                                    ui.selectable_value(&mut ts, 4, "4 spaces");
                                                });
                                            },
                                        );
                                        self.tab_size = ts;
                                        draw_row_divider(ui, divider_col);
                                        let mut ln = self.show_line_numbers;
                                        draw_setting_row(
                                            ui,
                                            "Line Numbers",
                                            "Display line numbers in the editor gutter.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_linenums",
                                                    &mut ln,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.show_line_numbers = ln;
                                        draw_row_divider(ui, divider_col);
                                        let mut ig = self.show_indent_guides;
                                        draw_setting_row(
                                            ui,
                                            "Indentation Guides",
                                            "Render vertical guides for Python blocks.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_indentguides",
                                                    &mut ig,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.show_indent_guides = ig;
                                        draw_row_divider(ui, divider_col);
                                        let mut ap = self.auto_pairs;
                                        draw_setting_row(
                                            ui,
                                            "Auto Closing Brackets",
                                            "Insert matching (), [], {}, \"\", and '' pairs.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_autopairs",
                                                    &mut ap,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.auto_pairs = ap;
                                        draw_row_divider(ui, divider_col);
                                        let mut mb = self.match_brackets;
                                        draw_setting_row(
                                            ui,
                                            "Match Brackets",
                                            "Highlight matching brackets near the cursor.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_matchbrackets",
                                                    &mut mb,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.match_brackets = mb;
                                        draw_row_divider(ui, divider_col);
                                        let mut ww = self.word_wrap;
                                        draw_setting_row(
                                            ui,
                                            "Word Wrap",
                                            "Wrap long code lines inside the editor viewport.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_wordwrap",
                                                    &mut ww,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.word_wrap = ww;
                                    });
                            }

                            // --------- FILES & PYTHON ---------
                            if (self.category == SettingsCategory::FilesPython && !searching)
                                || (searching
                                    && match_q(
                                        "files auto save delay python diagnostics ast errors problems",
                                    ))
                            {
                                if searching {
                                    ui.add_space(14.0);
                                    ui.label(
                                        RichText::new("Files & Python")
                                            .size(12.2)
                                            .color(theme::TEXT_MUTED),
                                    );
                                    ui.add_space(6.0);
                                }
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut autosave = self.auto_save;
                                        draw_setting_row(
                                            ui,
                                            "Auto Save",
                                            "Automatically write changes to disk while editing.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_autosave_fp",
                                                    &mut autosave,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.auto_save = autosave;
                                        draw_row_divider(ui, divider_col);
                                        let mut delay = self.auto_save_delay_ms;
                                        draw_setting_row(
                                            ui,
                                            "Auto Save Delay",
                                            "Wait time before saving edited files.",
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    for ms in [300_u64, 600, 1000, 2000] {
                                                        ui.selectable_value(
                                                            &mut delay,
                                                            ms,
                                                            format!("{ms}ms"),
                                                        );
                                                    }
                                                });
                                            },
                                        );
                                        self.auto_save_delay_ms = delay;
                                        draw_row_divider(ui, divider_col);
                                        let mut focus_save = self.auto_save_on_focus_loss;
                                        draw_setting_row(
                                            ui,
                                            "Auto Save on Focus Loss",
                                            "Save dirty files when switching away from the editor.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_autosave_focus",
                                                    &mut focus_save,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.auto_save_on_focus_loss = focus_save;
                                        draw_row_divider(ui, divider_col);
                                        let mut diag = self.diagnostics_enabled;
                                        draw_setting_row(
                                            ui,
                                            "Syntax Diagnostics",
                                            "Check Python files with ast.parse and flag errors.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_diag",
                                                    &mut diag,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.diagnostics_enabled = diag;
                                        draw_row_divider(ui, divider_col);
                                        let mut fos = self.format_on_save;
                                        draw_setting_row(
                                            ui,
                                            "Format on Save",
                                            "Format Python files with ruff/black on save (Shift+Alt+F).",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_format_on_save",
                                                    &mut fos,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.format_on_save = fos;
                                        draw_row_divider(ui, divider_col);
                                        let mut hd = self.show_hover_docs;
                                        draw_setting_row(
                                            ui,
                                            "Hover Docs",
                                            "Show signature & docs tooltip when hovering incomplete code.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_hover_docs",
                                                    &mut hd,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.show_hover_docs = hd;
                                        draw_row_divider(ui, divider_col);
                                        let mut hf = self.show_hidden_files;
                                        draw_setting_row(
                                            ui,
                                            "Show Hidden Files & Folders",
                                            "Show .git, .venv, venv, __pycache__ and dotfiles in Explorer.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_hidden_files",
                                                    &mut hf,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.show_hidden_files = hf;
                                        draw_row_divider(ui, divider_col);
                                        let mut mm = self.show_minimap;
                                        draw_setting_row(
                                            ui,
                                            "Minimap",
                                            "Show the vertical code overview bar on the right side of the editor.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_minimap",
                                                    &mut mm,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.show_minimap = mm;
                                        draw_row_divider(ui, divider_col);
                                        let mut lha = self.line_highlight_alpha;
                                        draw_setting_row(
                                            ui,
                                            "Line Highlight Intensity",
                                            "Adjust the background highlight opacity on the active code line.",
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);
                                                    let pct = format!("{}%", (lha * 100.0).round() as i32);
                                                    // Draw right-to-left safe explicit slider track (140px) + thumb
                                                    let (sl_rect, sl_resp) = ui.allocate_exact_size(
                                                        Vec2::new(140.0, 20.0),
                                                        Sense::click_and_drag(),
                                                    );
                                                    if sl_resp.clicked() || sl_resp.dragged() {
                                                        if let Some(pos) = sl_resp.interact_pointer_pos() {
                                                            let frac = ((pos.x - sl_rect.left()) / sl_rect.width()).clamp(0.0, 1.0);
                                                            lha = (frac * 0.30).clamp(0.0, 0.30);
                                                        }
                                                    }
                                                    let frac = (lha / 0.30).clamp(0.0, 1.0);
                                                    let track = Rect::from_center_size(
                                                        sl_rect.center(),
                                                        Vec2::new(sl_rect.width(), 4.0),
                                                    );
                                                    let pal = super::theme::palette();
                                                    let track_col = if pal.is_light {
                                                        Color32::from_rgb(209, 213, 219)
                                                    } else {
                                                        Color32::from_rgb(72, 72, 64)
                                                    };
                                                    ui.painter().rect_filled(track, Rounding::same(2.0), track_col);
                                                    let fill_w = (track.width() * frac).max(0.0);
                                                    if fill_w > 0.5 {
                                                        let fill = Rect::from_min_size(
                                                            track.left_top(),
                                                            Vec2::new(fill_w, track.height()),
                                                        );
                                                        ui.painter().rect_filled(fill, Rounding::same(2.0), accent);
                                                    }
                                                    let knob_x = track.left() + fill_w;
                                                    ui.painter().circle_filled(
                                                        Pos2::new(knob_x, track.center().y),
                                                        6.5,
                                                        if sl_resp.hovered() || sl_resp.dragged() {
                                                            Color32::WHITE
                                                        } else {
                                                            Color32::from_rgb(235, 235, 230)
                                                        },
                                                    );
                                                    ui.painter().circle_stroke(
                                                        Pos2::new(knob_x, track.center().y),
                                                        6.5,
                                                        Stroke::new(1.5_f32, accent),
                                                    );
                                                    ui.label(
                                                        RichText::new(pct)
                                                            .monospace()
                                                            .size(11.5)
                                                            .color(theme::TEXT_MUTED),
                                                    );
                                                });
                                            },
                                        );
                                        self.line_highlight_alpha = lha;
                                    });
                            }

                            // --------- TERMINAL ---------
                            if (self.category == SettingsCategory::Terminal && !searching)
                                || (searching && match_q("terminal font size shell powershell cmd pwsh autocomplete clear run venv"))
                            {
                                if searching {
                                    ui.add_space(14.0);
                                    ui.label(
                                        RichText::new("Terminal")
                                            .size(12.2)
                                            .color(theme::TEXT_MUTED),
                                    );
                                    ui.add_space(6.0);
                                }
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

                                        let mut shell = self.term_shell.clone();
                                        draw_setting_row(
                                            ui,
                                            "Default Shell",
                                            "Choose the shell used to run commands in the terminal.",
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    for (val, label) in [
                                                        ("powershell", "PowerShell"),
                                                        ("pwsh", "pwsh"),
                                                        ("cmd", "CMD"),
                                                    ] {
                                                        ui.selectable_value(
                                                            &mut shell,
                                                            val.to_string(),
                                                            label,
                                                        );
                                                    }
                                                });
                                            },
                                        );
                                        self.term_shell = shell;
                                        draw_row_divider(ui, divider_col);

                                        let mut ac = self.term_autocomplete;
                                        draw_setting_row(
                                            ui,
                                            "Command Autocomplete",
                                            "Show suggestion popup for commands, flags, and files.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_term_ac",
                                                    &mut ac,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.term_autocomplete = ac;
                                        draw_row_divider(ui, divider_col);

                                        let mut clr = self.term_clear_on_run;
                                        draw_setting_row(
                                            ui,
                                            "Clear Before Run",
                                            "Clear previous terminal output when running a Python file.",
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_term_clear",
                                                    &mut clr,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.term_clear_on_run = clr;
                                        draw_row_divider(ui, divider_col);

                                        let mut tab_style = self.term_tab_style.clone();
                                        draw_setting_row(
                                            ui,
                                            "Tab Bar Style",
                                            "Modern blends the active tab into the terminal area with no blue underline.",
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.selectable_value(
                                                        &mut tab_style,
                                                        "modern".to_string(),
                                                        "Modern",
                                                    );
                                                    ui.selectable_value(
                                                        &mut tab_style,
                                                        "classic".to_string(),
                                                        "Classic",
                                                    );
                                                });
                                            },
                                        );
                                        self.term_tab_style = tab_style;
                                    });
                            }

                            // --------- SHORTCUTS ---------
                            if (self.category == SettingsCategory::Shortcuts && !searching)
                                || (searching && match_q("shortcuts keybindings hotkeys ctrl alt"))
                            {
                                if !searching {
                                    // Two mini visual shortcut cards matching reference screenshot 4
                                    let gap = 14.0_f32;
                                    let cw = ((body_w - gap) * 0.5).max(160.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
                                        draw_shortcut_preview_card(
                                            ui,
                                            Vec2::new(cw, 108.0),
                                            true,
                                            accent,
                                        );
                                        draw_shortcut_preview_card(
                                            ui,
                                            Vec2::new(cw, 108.0),
                                            false,
                                            accent,
                                        );
                                    });
                                    ui.add_space(18.0);
                                }
                                ui.label(
                                    RichText::new("General")
                                        .size(12.2)
                                        .color(theme::TEXT_MUTED),
                                );
                                ui.add_space(8.0);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let rows = [
                                            ("Command Palette", "Ctrl+Shift+P"),
                                            ("Open Folder", "Ctrl+O"),
                                            ("Open File", "Ctrl+Alt+O"),
                                            ("Save File", "Ctrl+S"),
                                            ("Close Tab", "Ctrl+W"),
                                            ("Toggle Sidebar", "Ctrl+B"),
                                            ("Toggle Terminal", "Ctrl+`"),
                                            ("Find in File", "Ctrl+F"),
                                            ("Find in Files", "Ctrl+Shift+F"),
                                            ("Toggle Comment", "Ctrl+/"),
                                            ("Duplicate Line", "Ctrl+D"),
                                            ("Move Line Up / Down", "Alt+Up / Down"),
                                            ("Open Settings", "Ctrl+,"),
                                            ("Zoom In / Out / Reset", "Ctrl+= / - / 0"),
                                        ];
                                        for (idx, (lbl, keys)) in rows.iter().enumerate() {
                                            if idx > 0 {
                                                draw_row_divider(ui, divider_col);
                                            }
                                            let (r, _) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 38.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().text(
                                                Pos2::new(r.left(), r.center().y),
                                                Align2::LEFT_CENTER,
                                                *lbl,
                                                FontId::proportional(12.6),
                                                theme::TEXT_BRIGHT,
                                            );
                                            let kg = ui.painter().layout_no_wrap(
                                                (*keys).to_string(),
                                                FontId::monospace(10.8),
                                                theme::TEXT_PRIMARY,
                                            );
                                            let kw = kg.size().x + 18.0;
                                            let kr = Rect::from_min_max(
                                                Pos2::new(r.right() - kw, r.center().y - 11.5),
                                                Pos2::new(r.right(), r.center().y + 11.5),
                                            );
                                            ui.painter().rect_filled(
                                                kr,
                                                Rounding::same(11.0),
                                                Color32::from_rgb(52, 52, 46),
                                            );
                                            ui.painter().rect_stroke(
                                                kr,
                                                Rounding::same(11.0),
                                                Stroke::new(1.0_f32, Color32::from_rgb(66, 66, 58)),
                                            );
                                            ui.painter().galley(
                                                Pos2::new(
                                                    kr.center().x - kg.size().x * 0.5,
                                                    kr.center().y - kg.size().y * 0.5,
                                                ),
                                                kg,
                                                theme::TEXT_PRIMARY,
                                            );
                                        }
                                    });
                            }

                            // --------- AI PROVIDERS ---------
                            if (self.category == SettingsCategory::AIProviders && !searching)
                                || (searching
                                    && match_q(
                                        "ai providers models api key endpoint openai anthropic ollama commit generate",
                                    ))
                            {
                                if searching {
                                    ui.add_space(14.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("AI Providers")
                                                .size(12.2)
                                                .color(theme::TEXT_MUTED),
                                        );
                                        if ui.small_button("+ Add model").clicked() {
                                            self.open_add_model_modal();
                                        }
                                    });
                                    ui.add_space(6.0);
                                }
                                self.draw_ai_providers_panel(ui, body_w, bg_card, card_border, accent);
                            }

                            // --------- LOCAL MODEL SERVER (llama.cpp) ---------
                            if (self.category == SettingsCategory::LocalModels && !searching)
                                || (searching
                                    && match_q("local model server llama cpp gguf lmstudio port gpu context"))
                            {
                                self.local_ai.ensure_scanned();
                                if searching {
                                    ui.add_space(14.0);
                                    ui.label(
                                        RichText::new("Local Model Server")
                                            .size(12.2)
                                            .color(theme::TEXT_MUTED),
                                    );
                                    ui.add_space(6.0);
                                }
                                self.draw_local_models_panel(ui, body_w, bg_card, card_border, divider_col, accent);
                            }

                            // --------- ABOUT ---------
                            if (self.category == SettingsCategory::About && !searching)
                                || (searching && match_q("about version editor python rust config"))
                            {
                                if searching {
                                    ui.add_space(14.0);
                                    ui.label(
                                        RichText::new("About")
                                            .size(12.2)
                                            .color(theme::TEXT_MUTED),
                                    );
                                    ui.add_space(6.0);
                                }
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(18.0, 16.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 36.0);
                                        ui.horizontal(|ui| {
                                            let (br, _) = ui.allocate_exact_size(
                                                Vec2::splat(34.0),
                                                Sense::hover(),
                                            );
                                            icons::draw_app_badge(ui, br.center(), 30.0);
                                            ui.add_space(8.0);
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new("Editor — Python IDE")
                                                        .size(14.5)
                                                        .strong()
                                                        .color(theme::TEXT_BRIGHT),
                                                );
                                                ui.label(
                                                    RichText::new("Version 0.1.0  •  Rust + eframe")
                                                        .size(11.6)
                                                        .color(theme::TEXT_MUTED),
                                                );
                                            });
                                        });
                                        ui.add_space(10.0);
                                        draw_row_divider(ui, divider_col);
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(format!(
                                                "AI models config: {}",
                                                AiConfig::config_path().to_string_lossy()
                                            ))
                                            .size(11.0)
                                            .color(theme::TEXT_DIM),
                                        );
                                    });
                            }

                            ui.add_space(20.0);
                        });
                });
        });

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
        let dark_fg = Color32::from_rgb(16, 24, 18);
        let divider_col = Color32::from_rgb(50, 50, 44);
        ui.label(
            RichText::new(
                "Manage cloud API providers and local endpoints used by AI commit message generation.",
            )
            .size(12.0)
            .color(theme::TEXT_MUTED),
        );
        ui.add_space(10.0);

        if self.ai_config.models.is_empty() {
            Frame::none()
                .fill(bg_card)
                .stroke(Stroke::new(1.0_f32, card_border))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::symmetric(20.0, 26.0))
                .show(ui, |ui| {
                    ui.set_width(body_w - 40.0);
                    ui.vertical_centered(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                        icons::draw_sparkle_icon(ui, ir.center(), accent);
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("No providers configured yet")
                                .size(13.5)
                                .strong()
                                .color(theme::TEXT_BRIGHT),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(
                                "Pick a quick-add preset above, configure a Local llama.cpp model, or click '+ Add model'.",
                            )
                            .size(11.8)
                            .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(10.0);
                        let cta = egui::Button::new(
                            RichText::new("+ Add custom provider")
                                .size(12.0)
                                .strong()
                                .color(dark_fg),
                        )
                        .fill(accent)
                        .rounding(Rounding::same(8.0));
                        if ui.add_sized([168.0, 30.0], cta).clicked() {
                            self.open_add_model_modal();
                        }
                    });
                });
            return;
        }

        // Structured table card matching reference screenshot 3!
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
                // Table header
                let (th, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
                ui.painter().text(
                    Pos2::new(th.left() + 6.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Active",
                    FontId::proportional(10.8),
                    theme::TEXT_DIM,
                );
                ui.painter().text(
                    Pos2::new(th.left() + 56.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Provider",
                    FontId::proportional(10.8),
                    theme::TEXT_DIM,
                );
                ui.painter().text(
                    Pos2::new(th.left() + 186.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Model ID",
                    FontId::proportional(10.8),
                    theme::TEXT_DIM,
                );
                ui.painter().text(
                    Pos2::new(th.right() - 122.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Format",
                    FontId::proportional(10.8),
                    theme::TEXT_DIM,
                );
                ui.painter().text(
                    Pos2::new(th.right() - 12.0, th.center().y),
                    Align2::RIGHT_CENTER,
                    "Actions",
                    FontId::proportional(10.8),
                    theme::TEXT_DIM,
                );

                for (i, m) in self.ai_config.models.iter().enumerate() {
                    draw_row_divider(ui, divider_col);
                    let is_active = self.ai_config.active_idx == Some(i);
                    let (rr, rresp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
                    if is_active {
                        ui.painter().rect_filled(
                            rr.shrink2(Vec2::new(0.0, 2.0)),
                            Rounding::same(7.0),
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 22),
                        );
                    } else if rresp.hovered() {
                        ui.painter().rect_filled(
                            rr.shrink2(Vec2::new(0.0, 2.0)),
                            Rounding::same(7.0),
                            Color32::from_rgb(48, 48, 42),
                        );
                    }

                    // Active radio dot
                    let rc = Pos2::new(rr.left() + 20.0, rr.center().y);
                    ui.painter().circle_stroke(
                        rc,
                        6.2,
                        Stroke::new(1.5_f32, if is_active { accent } else { theme::TEXT_DIM }),
                    );
                    if is_active {
                        ui.painter().circle_filled(rc, 3.0, accent);
                    }

                    // Provider + endpoint subtitle
                    ui.painter().text(
                        Pos2::new(rr.left() + 56.0, rr.center().y - 6.0),
                        Align2::LEFT_CENTER,
                        &m.provider,
                        FontId::proportional(12.2),
                        theme::TEXT_BRIGHT,
                    );
                    let key_lbl = if m.api_key.trim().is_empty() {
                        "No key"
                    } else {
                        "Key set"
                    };
                    ui.painter().text(
                        Pos2::new(rr.left() + 56.0, rr.center().y + 8.5),
                        Align2::LEFT_CENTER,
                        key_lbl,
                        FontId::proportional(10.2),
                        theme::TEXT_DIM,
                    );

                    // Model ID clipped
                    let m_clip = Rect::from_min_max(
                        Pos2::new(rr.left() + 184.0, rr.top()),
                        Pos2::new((rr.right() - 132.0).max(rr.left() + 200.0), rr.bottom()),
                    )
                    .intersect(ui.clip_rect());
                    ui.painter().with_clip_rect(m_clip).text(
                        Pos2::new(rr.left() + 186.0, rr.center().y - 5.0),
                        Align2::LEFT_CENTER,
                        &m.model,
                        FontId::monospace(11.4),
                        if is_active {
                            accent
                        } else {
                            theme::TEXT_PRIMARY
                        },
                    );
                    ui.painter().with_clip_rect(m_clip).text(
                        Pos2::new(rr.left() + 186.0, rr.center().y + 9.0),
                        Align2::LEFT_CENTER,
                        &m.endpoint,
                        FontId::proportional(9.8),
                        theme::TEXT_DIM,
                    );

                    // Format pill badge
                    let fmt_lbl = match m.api_format.as_str() {
                        "anthropic" => "Anthropic",
                        "ollama" => "Ollama",
                        _ => "OpenAI",
                    };
                    let pr = Rect::from_min_size(
                        Pos2::new(rr.right() - 126.0, rr.center().y - 9.0),
                        Vec2::new(58.0, 18.0),
                    );
                    ui.painter().rect_filled(
                        pr,
                        Rounding::same(6.0),
                        Color32::from_rgb(52, 52, 46),
                    );
                    ui.painter().text(
                        pr.center(),
                        Align2::CENTER_CENTER,
                        fmt_lbl,
                        FontId::proportional(10.0),
                        theme::TEXT_MUTED,
                    );

                    // Edit + Delete buttons
                    let dr = Rect::from_center_size(
                        Pos2::new(rr.right() - 16.0, rr.center().y),
                        Vec2::splat(24.0),
                    );
                    let dresp = ui.interact(dr, Id::new(("ai_prov_del", i)), Sense::click());
                    if dresp.hovered() {
                        ui.painter()
                            .rect_filled(dr, Rounding::same(5.0), theme::BG_HOVER);
                    }
                    icons::draw_toolbar_delete(
                        ui,
                        dr.center(),
                        if dresp.hovered() {
                            theme::ACCENT_RED
                        } else {
                            theme::TEXT_MUTED
                        },
                    );

                    let er = Rect::from_center_size(
                        Pos2::new(rr.right() - 44.0, rr.center().y),
                        Vec2::splat(24.0),
                    );
                    let eresp = ui.interact(er, Id::new(("ai_prov_edit", i)), Sense::click());
                    if eresp.hovered() {
                        ui.painter()
                            .rect_filled(er, Rounding::same(5.0), theme::BG_HOVER);
                    }
                    icons::draw_edit_pencil_icon(
                        ui,
                        er.center(),
                        if eresp.hovered() {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::TEXT_MUTED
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
            self.ai_config.save();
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
            self.ai_config.save();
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
        let dark_fg = Color32::from_rgb(16, 24, 18);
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
                            ui.painter().rect_filled(br, Rounding::same(6.0), theme::BG_HOVER);
                        }
                        icons::draw_arrow_left_icon(ui, br.center(), theme::TEXT_PRIMARY);
                        if bresp.on_hover_text("Back to Local Models").clicked() {
                            self.local_ai.configuring_model = None;
                        }
                        ui.label(
                            RichText::new(&target_model.display_name)
                                .size(14.5)
                                .strong()
                                .color(theme::TEXT_BRIGHT),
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
                                    .color(theme::TEXT_PRIMARY),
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
                            .color(theme::TEXT_MUTED),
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
                            ui.label(RichText::new("Extra llama.cpp Arguments").size(12.0).color(theme::TEXT_BRIGHT));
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
                            ui.label(RichText::new("Show advanced settings").size(12.0).color(theme::TEXT_PRIMARY));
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
                                RichText::new("Cancel").size(12.0).color(theme::TEXT_PRIMARY),
                            )
                            .fill(Color32::from_rgb(48, 48, 42))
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
                .color(theme::TEXT_MUTED),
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
                        Color32::from_rgb(46, 46, 41)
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
                let dot_col = if ok { accent } else { theme::TEXT_DIM };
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
                    theme::TEXT_BRIGHT,
                );
                ui.painter().text(
                    Pos2::new(cr.right() - 12.0, cr.top() + 22.0),
                    Align2::RIGHT_CENTER,
                    badge,
                    FontId::proportional(9.8),
                    if sel { accent } else { theme::TEXT_DIM },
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
                        theme::TEXT_PRIMARY
                    } else {
                        theme::TEXT_DIM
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
            ServerStatus::Stopped => ("Stopped", theme::TEXT_MUTED),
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
                            .color(theme::TEXT_BRIGHT),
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
                            .color(theme::TEXT_DIM),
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
                                .color(theme::TEXT_PRIMARY),
                        )
                        .fill(Color32::from_rgb(46, 46, 41))
                        .stroke(Stroke::new(1.0_f32, card_border))
                        .rounding(Rounding::same(6.0));
                        if ui.add_sized([68.0, 25.0], ref_btn).clicked() {
                            self.local_ai.refresh_all();
                        }

                        let ss_btn = egui::Button::new(
                            RichText::new("Server Settings").size(11.0).color(theme::TEXT_PRIMARY),
                        )
                        .fill(if self.local_ai.show_server_settings {
                            Color32::from_rgb(56, 56, 49)
                        } else {
                            Color32::from_rgb(46, 46, 41)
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
                                        .color(theme::TEXT_DIM),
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
                                        .color(theme::TEXT_DIM),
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
                                    RichText::new("Set Path...").size(10.6).color(theme::TEXT_PRIMARY),
                                )
                                .fill(Color32::from_rgb(48, 48, 42))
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
                        let mut port_str = if backend == LocalBackend::Ollama {
                            self.local_ai.config.ollama_port.to_string()
                        } else {
                            self.local_ai.config.port.to_string()
                        };
                        if ui
                            .add_sized([74.0, 24.0], egui::TextEdit::singleline(&mut port_str))
                            .changed()
                        {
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
            ui.label(RichText::new(msg).size(11.0).color(theme::TEXT_MUTED));
        }

        ui.add_space(14.0);

        // ---------- 3. Models Library Header + Search ----------
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} Models", backend.label()))
                    .size(13.2)
                    .strong()
                    .color(theme::TEXT_BRIGHT),
            );
            ui.label(
                RichText::new(format!("({})", self.local_ai.models.len()))
                    .size(11.6)
                    .color(theme::TEXT_DIM),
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
                    ui.label(RichText::new(empty_msg).size(11.6).color(theme::TEXT_MUTED));
                    ui.add_space(12.0);
                } else {
                    // Explicit non-overlapping column positions anchored from right edge
                    let (th, _) = ui.allocate_exact_size(Vec2::new(table_w, 24.0), Sense::hover());
                    let col_act_r = th.right() - 4.0;
                    let col_meta_r = col_act_r - 102.0; // dedicated 84px for "128K ctx" / "10d ago"
                    let col_size_r = col_meta_r - 82.0; // dedicated 72px for "697.0 MB"
                    let col_param_c = col_size_r - 104.0; // dedicated 60px pill
                    let col_model_r = (col_param_c - 38.0).max(th.left() + 140.0);

                    ui.painter().text(Pos2::new(th.left() + 6.0, th.center().y), Align2::LEFT_CENTER, "Model", FontId::proportional(10.6), theme::TEXT_DIM);
                    ui.painter().text(Pos2::new(col_param_c, th.center().y), Align2::CENTER_CENTER, "Params", FontId::proportional(10.6), theme::TEXT_DIM);
                    ui.painter().text(Pos2::new(col_size_r, th.center().y), Align2::RIGHT_CENTER, "Size", FontId::proportional(10.6), theme::TEXT_DIM);
                    ui.painter().text(
                        Pos2::new(col_meta_r, th.center().y),
                        Align2::RIGHT_CENTER,
                        if backend == LocalBackend::LmStudio { "Context" } else { "Modified" },
                        FontId::proportional(10.6),
                        theme::TEXT_DIM,
                    );
                    ui.painter().text(Pos2::new(col_act_r, th.center().y), Align2::RIGHT_CENTER, "Actions", FontId::proportional(10.6), theme::TEXT_DIM);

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
                                Color32::from_rgb(48, 48, 42),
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
                            if is_loaded { accent } else { theme::TEXT_BRIGHT },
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
                            theme::TEXT_DIM,
                        );

                        // Params pill
                        let badge = Rect::from_center_size(Pos2::new(col_param_c, rr.center().y), Vec2::new(50.0, 19.0));
                        ui.painter().rect_filled(badge, Rounding::same(5.0), Color32::from_rgb(52, 52, 46));
                        ui.painter().rect_stroke(badge, Rounding::same(5.0), Stroke::new(1.0_f32, Color32::from_rgb(72, 72, 64)));
                        ui.painter().text(badge.center(), Align2::CENTER_CENTER, &m.params_hint, FontId::monospace(9.8), theme::TEXT_PRIMARY);

                        // Size (right-aligned, never collides!)
                        ui.painter().text(
                            Pos2::new(col_size_r, rr.center().y),
                            Align2::RIGHT_CENTER,
                            local_ai::format_bytes(m.size_bytes),
                            FontId::proportional(11.0),
                            theme::TEXT_PRIMARY,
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
                            theme::TEXT_DIM,
                        );

                        // Actions: Load/Stop pill + Settings gear icon
                        let gear_r = Rect::from_center_size(Pos2::new(col_act_r - 12.0, rr.center().y), Vec2::splat(24.0));
                        let gear_resp = ui.interact(gear_r, Id::new(("local_m_cfg", mi)), Sense::click());
                        if gear_resp.hovered() {
                            ui.painter().rect_filled(gear_r, Rounding::same(5.0), theme::BG_HOVER);
                        }
                        icons::draw_settings_icon(
                            ui,
                            gear_r.center(),
                            if gear_resp.hovered() { theme::TEXT_BRIGHT } else { theme::TEXT_MUTED },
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
                                Color32::from_rgb(54, 54, 48)
                            },
                        );
                        ui.painter().text(
                            act_r.center(),
                            Align2::CENTER_CENTER,
                            if is_loaded { "Stop" } else { "Load" },
                            FontId::proportional(10.8),
                            if is_loaded {
                                theme::TEXT_BRIGHT
                            } else if act_resp.hovered() {
                                dark_fg
                            } else {
                                theme::TEXT_PRIMARY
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
                .color(theme::TEXT_DIM),
            );
            if backend == LocalBackend::LlamaCpp {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let dir_lbl = self.local_ai.config.models_dir.clone();
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(dir_lbl).size(10.4).color(theme::TEXT_MUTED),
                            )
                            .fill(Color32::from_rgb(38, 38, 34))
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
                            .rect_filled(row_rect, Rounding::same(4.0), theme::BG_HOVER);
                    }
                    icons::draw_chevron(
                        ui,
                        Pos2::new(row_rect.left() + 7.0, row_rect.center().y),
                        self.local_ai.show_logs,
                        theme::TEXT_PRIMARY,
                    );
                    ui.painter().text(
                        Pos2::new(row_rect.left() + 18.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        "Server Logs",
                        FontId::proportional(11.6),
                        theme::TEXT_PRIMARY,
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
                                        .color(theme::TEXT_DIM),
                                );
                            } else {
                                for line in &self.local_ai.logs {
                                    ui.label(
                                        RichText::new(line)
                                            .size(10.6)
                                            .monospace()
                                            .color(theme::TEXT_MUTED),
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
                    ctx.request_repaint();
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.detecting_models = false;
                    self.detected_models_rx = None;
                }
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.model_modal_open = false;
            return;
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
                    .fill(Color32::from_rgb(28, 28, 25))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(64, 64, 56)))
                    .rounding(Rounding::same(14.0))
                    .shadow(egui::Shadow {
                        offset: Vec2::new(0.0, 10.0),
                        blur: 28.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(150),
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
                                    .color(theme::TEXT_BRIGHT),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new("Connect OpenAI, Responses, Anthropic, OpenCode, or Ollama endpoints.")
                                        .size(11.5)
                                        .color(theme::TEXT_MUTED),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                let (xr, xresp) =
                                    ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                                if xresp.hovered() {
                                    ui.painter().rect_filled(
                                        xr,
                                        Rounding::same(5.0),
                                        theme::BG_HOVER,
                                    );
                                }
                                icons::draw_close_x(
                                    ui,
                                    xr.center(),
                                    4.4,
                                    if xresp.hovered() {
                                        theme::TEXT_BRIGHT
                                    } else {
                                        theme::TEXT_MUTED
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
                                .color(theme::TEXT_BRIGHT),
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
                                            .fill(Color32::from_rgb(28, 28, 25))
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
                                                                        theme::BG_HOVER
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
                                                                    theme::TEXT_BRIGHT
                                                                } else {
                                                                    theme::TEXT_PRIMARY
                                                                },
                                                            );
                                                            if is_first && pname_resp.has_focus() {
                                                                ui.painter().text(
                                                                    Pos2::new(rr.right() - 10.0, rr.center().y),
                                                                    Align2::RIGHT_CENTER,
                                                                    "Enter",
                                                                    FontId::proportional(10.0),
                                                                    theme::TEXT_DIM,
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
                                .color(theme::TEXT_BRIGHT),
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
                                .color(theme::TEXT_DIM),
                        );

                        ui.add_space(12.0);

                        // Row 3: API key + Required pill + Eye icon inside right
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("API key")
                                    .size(11.8)
                                    .strong()
                                    .color(theme::TEXT_BRIGHT),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let og = ui.painter().layout_no_wrap(
                                    "Required".to_string(),
                                    FontId::proportional(10.5),
                                    accent,
                                );
                                let (or, _) = ui.allocate_exact_size(
                                    Vec2::new(og.size().x + 14.0, 18.0),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    or,
                                    Rounding::same(9.0),
                                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 32),
                                );
                                ui.painter().rect_stroke(
                                    or,
                                    Rounding::same(9.0),
                                    Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90),
                                    ),
                                );
                                ui.painter().galley(
                                    Pos2::new(
                                        or.center().x - og.size().x * 0.5,
                                        or.center().y - og.size().y * 0.5,
                                    ),
                                    og,
                                    accent,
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
                                Color32::from_rgb(38, 38, 34),
                            );
                            ui.painter().rect_stroke(
                                kr,
                                Rounding::same(8.0),
                                Stroke::new(
                                    1.0_f32,
                                    if has_focus {
                                        accent
                                    } else {
                                        Color32::from_rgb(60, 60, 52)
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
                            sub.add_sized(
                                [inner.width(), 20.0],
                                egui::TextEdit::singleline(&mut self.draft_api_key)
                                    .id(fid)
                                    .desired_width(inner.width())
                                    .clip_text(true)
                                    .password(!self.draft_show_key)
                                    .hint_text("Enter an API key")
                                    .frame(false),
                            );
                            let eye_r = Rect::from_center_size(
                                Pos2::new(kr.right() - 16.0, kr.center().y),
                                Vec2::splat(22.0),
                            );
                            let eye_resp =
                                ui.interact(eye_r, Id::new("modal_api_eye"), Sense::click());
                            icons::draw_eye_icon(
                                ui,
                                eye_r.center(),
                                self.draft_show_key,
                                if eye_resp.hovered() {
                                    theme::TEXT_BRIGHT
                                } else {
                                    theme::TEXT_MUTED
                                },
                            );
                            if eye_resp.on_hover_text("Show / Hide API key").clicked() {
                                self.draft_show_key = !self.draft_show_key;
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
                                RichText::new(btn_lbl).size(11.5).color(theme::TEXT_BRIGHT),
                            )
                            .fill(Color32::from_rgb(44, 44, 38))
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
                                    let mut cmd = std::process::Command::new("curl.exe");
                                    cmd.args(["-sS", "--max-time", "12", &url]);
                                    if !api_key.is_empty() {
                                        if fmt == "anthropic" {
                                            cmd.args(["-H", &format!("x-api-key: {api_key}"), "-H", "anthropic-version: 2023-06-01"]);
                                        } else {
                                            cmd.args(["-H", &format!("Authorization: Bearer {api_key}")]);
                                        }
                                    }
                                    let res = match cmd.output() {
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
                                .color(theme::TEXT_DIM),
                        );

                        ui.add_space(12.0);
                        draw_row_divider(ui, Color32::from_rgb(50, 50, 44));
                        ui.add_space(12.0);

                        // Models section table card (matching reference screenshot 3!)
                        ui.label(
                            RichText::new("Models")
                                .size(12.2)
                                .strong()
                                .color(theme::TEXT_BRIGHT),
                        );
                        ui.label(
                            RichText::new("Add each model ID exposed by this endpoint.")
                                .size(11.2)
                                .color(theme::TEXT_DIM),
                        );
                        ui.add_space(8.0);

                        Frame::none()
                            .fill(Color32::from_rgb(33, 33, 29))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(54, 54, 47)))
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
                                                .color(theme::TEXT_PRIMARY),
                                        ),
                                    );
                                    ui.add_sized(
                                        [62.0, 18.0],
                                        egui::Label::new(
                                            RichText::new("Reasoning")
                                                .size(11.0)
                                                .color(theme::TEXT_MUTED),
                                        ),
                                    );
                                    ui.add_sized(
                                        [48.0, 18.0],
                                        egui::Label::new(
                                            RichText::new("Images")
                                                .size(11.0)
                                                .color(theme::TEXT_MUTED),
                                        ),
                                    );
                                });
                                ui.add_space(4.0);

                                // Existing staged models
                                let mut remove_staged: Option<usize> = None;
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
                                                    .color(theme::TEXT_MUTED),
                                            ),
                                        );
                                        ui.add_sized(
                                            [48.0, 22.0],
                                            egui::Label::new(
                                                RichText::new(if sm.images { "Yes" } else { "—" })
                                                    .size(11.0)
                                                    .color(theme::TEXT_MUTED),
                                            ),
                                        );
                                        if ui.small_button("×").clicked() {
                                            remove_staged = Some(si);
                                        }
                                    });
                                }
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
                                            Color32::from_rgb(56, 56, 48)
                                        } else {
                                            Color32::from_rgb(42, 42, 37)
                                        };
                                        let stroke_col = if *val {
                                            accent
                                        } else if cresp.hovered() {
                                            theme::TEXT_MUTED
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
                                                .color(theme::TEXT_BRIGHT),
                                        )
                                        .fill(Color32::from_rgb(52, 52, 46))
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            Color32::from_rgb(68, 68, 60),
                                        ))
                                        .rounding(Rounding::same(6.0));
                                        if ui.add_sized([58.0, 28.0], add_btn).clicked() {
                                            let mid = self.draft_model_input.trim().to_string();
                                            if !mid.is_empty() {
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
                            let dark_fg = Color32::from_rgb(16, 24, 18);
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
                                    .color(theme::TEXT_PRIMARY),
                            )
                            .fill(Color32::from_rgb(46, 46, 41))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(62, 62, 54)))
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
                self.ai_config.save();
                self.model_modal_open = false;
            }
        } else if close_modal {
            self.model_modal_open = false;
        }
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
    Frame::none()
        .inner_margin(Margin::symmetric(0.0, 12.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(title)
                            .size(12.8)
                            .strong()
                            .color(theme::TEXT_BRIGHT),
                    );
                    ui.label(RichText::new(desc).size(11.3).color(theme::TEXT_DIM));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), right);
            });
        });
}

fn draw_pill_toggle(ui: &mut egui::Ui, id_salt: &str, value: &mut bool, accent: Color32) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    let bg = if *value {
        accent
    } else {
        Color32::from_rgb(56, 56, 50)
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
            Color32::from_rgb(20, 24, 20)
        } else {
            theme::TEXT_PRIMARY
        },
    );
    let _ = id_salt;
    if resp.clicked() {
        *value = !*value;
    }
}

fn draw_value_pill(ui: &mut egui::Ui, text: &str, width: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    ui.painter()
        .rect_filled(r, Rounding::same(6.0), Color32::from_rgb(52, 52, 46));
    ui.painter().rect_stroke(
        r,
        Rounding::same(6.0),
        Stroke::new(1.0_f32, Color32::from_rgb(68, 68, 60)),
    );
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::monospace(11.0),
        theme::TEXT_BRIGHT,
    );
}

fn draw_modern_slider_bar(
    ui: &mut egui::Ui,
    id_salt: &str,
    track_w: f32,
    fraction: f32,
    accent: Color32,
) -> Option<f32> {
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
    // Unfilled muted track bar
    p.rect_filled(
        Rect::from_min_max(Pos2::new(x0, cy - 2.5), Pos2::new(x1, cy + 2.5)),
        Rounding::same(2.5),
        Color32::from_rgb(68, 68, 60),
    );
    // Accent filled portion
    if kx > x0 {
        p.rect_filled(
            Rect::from_min_max(Pos2::new(x0, cy - 2.5), Pos2::new(kx, cy + 2.5)),
            Rounding::same(2.5),
            accent,
        );
    }
    // Crisp circular thumb knob
    let r = if resp.hovered() || resp.dragged() {
        7.6
    } else {
        6.6
    };
    p.circle_filled(Pos2::new(kx, cy), r, Color32::from_rgb(245, 245, 242));
    p.circle_stroke(
        Pos2::new(kx, cy),
        r,
        Stroke::new(
            1.5_f32,
            if resp.hovered() || resp.dragged() {
                accent
            } else {
                Color32::from_rgb(42, 42, 36)
            },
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
    draw_setting_row(ui, title, desc, |ui| {
        // Right-to-left order: [reset] [13.5px] [A big] [===bar===] [A small]
        let (rr, rresp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
        ui.painter().rect_filled(
            rr,
            Rounding::same(6.0),
            if rresp.hovered() {
                Color32::from_rgb(56, 56, 50)
            } else {
                Color32::from_rgb(46, 46, 41)
            },
        );
        icons::draw_toolbar_refresh(ui, rr.center(), theme::TEXT_MUTED);
        if rresp.on_hover_text("Reset").clicked() {
            *value = default_val;
        }
        ui.add_space(8.0);
        let txt = format!("{value:.1}px").replace(".0px", "px");
        draw_value_pill(ui, &txt, 54.0);
        ui.add_space(8.0);
        ui.label(RichText::new("A").size(14.5).color(theme::TEXT_MUTED));
        let lo = *range.start();
        let hi = *range.end();
        let frac = ((*value - lo) / (hi - lo).max(0.001)).clamp(0.0, 1.0);
        if let Some(nf) = draw_modern_slider_bar(ui, reset_id, 160.0, frac, accent) {
            let v = lo + nf * (hi - lo);
            *value = ((v * 2.0).round() / 2.0).clamp(lo, hi);
        }
        ui.label(RichText::new("A").size(10.5).color(theme::TEXT_MUTED));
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
    let fid = Id::new(id_salt);
    let has_focus = ui.memory(|m| m.has_focus(fid));
    let (fr, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    ui.painter()
        .rect_filled(fr, Rounding::same(8.0), Color32::from_rgb(38, 38, 34));
    ui.painter().rect_stroke(
        fr,
        Rounding::same(8.0),
        Stroke::new(
            1.0_f32,
            if has_focus {
                accent
            } else {
                Color32::from_rgb(60, 60, 52)
            },
        ),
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
    let p = ui.painter();
    let rnd = Rounding::same(10.0);
    let draw_mini_window = |clip: Rect, light: bool| {
        let cp = p.with_clip_rect(clip);
        let backdrop = if light {
            Color32::from_rgb(168, 192, 232)
        } else {
            Color32::from_rgb(20, 38, 68)
        };
        cp.rect_filled(r, rnd, backdrop);
        let win = r.shrink2(Vec2::new(16.0, 14.0));
        let win_bg = if light {
            Color32::from_rgb(244, 246, 250)
        } else {
            Color32::from_rgb(22, 24, 26)
        };
        cp.rect_filled(win, Rounding::same(7.0), win_bg);
        // Traffic light dots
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
        // Mini sidebar bars
        let bar_c = if light {
            Color32::from_rgb(212, 218, 226)
        } else {
            Color32::from_rgb(56, 58, 62)
        };
        for i in 0..4 {
            cp.rect_filled(
                Rect::from_min_size(
                    Pos2::new(win.left() + 8.0, win.top() + 22.0 + i as f32 * 10.0),
                    Vec2::new(if i == 0 { 28.0 } else { 20.0 }, 3.5),
                ),
                Rounding::same(1.5),
                bar_c,
            );
        }
        // Mini editor pane
        let ed = Rect::from_min_max(
            Pos2::new(win.left() + 44.0, win.top() + 18.0),
            Pos2::new(win.right() - 8.0, win.bottom() - 8.0),
        );
        cp.rect_filled(
            ed,
            Rounding::same(5.0),
            if light {
                Color32::WHITE
            } else {
                Color32::from_rgb(32, 34, 36)
            },
        );
        for i in 0..3 {
            cp.rect_filled(
                Rect::from_min_size(
                    Pos2::new(ed.left() + 10.0, ed.top() + 10.0 + i as f32 * 9.5),
                    Vec2::new((ed.width() - 28.0) * if i == 1 { 0.85 } else { 0.55 }, 3.2),
                ),
                Rounding::same(1.5),
                bar_c,
            );
        }
        cp.circle_filled(
            Pos2::new(ed.right() - 10.0, ed.bottom() - 9.0),
            4.2,
            if light {
                Color32::from_rgb(24, 108, 48)
            } else {
                accent
            },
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
        p.rect_stroke(r, rnd, Stroke::new(1.0_f32, Color32::from_rgb(56, 56, 50)));
    }
}

fn draw_shortcut_preview_card(ui: &mut egui::Ui, size: Vec2, is_ctrl: bool, accent: Color32) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, Rounding::same(10.0), Color32::from_rgb(24, 34, 52));
    p.rect_stroke(
        r,
        Rounding::same(10.0),
        Stroke::new(1.0_f32, Color32::from_rgb(50, 62, 82)),
    );
    let win = r.shrink2(Vec2::new(16.0, 14.0));
    p.rect_filled(win, Rounding::same(6.0), Color32::from_rgb(20, 22, 24));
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
        ["Ctrl+1", "Ctrl+2", "Ctrl+3"]
    } else {
        ["Alt+1", "Alt+2", "Alt+3"]
    };
    let dark_fg = Color32::from_rgb(16, 24, 18);
    for (i, lbl) in labels.iter().enumerate() {
        let kr = if is_ctrl {
            Rect::from_min_size(
                Pos2::new(win.left() + 56.0 + i as f32 * 44.0, win.top() + 18.0),
                Vec2::new(38.0, 16.0),
            )
        } else {
            Rect::from_min_size(
                Pos2::new(win.left() + 18.0, win.top() + 18.0 + i as f32 * 20.0),
                Vec2::new(38.0, 16.0),
            )
        };
        if kr.right() <= win.right() - 4.0 && kr.bottom() <= win.bottom() - 4.0 {
            p.rect_filled(
                kr,
                Rounding::same(4.0),
                if i == 0 {
                    accent
                } else {
                    Color32::from_rgb(56, 56, 50)
                },
            );
            p.text(
                kr.center(),
                Align2::CENTER_CENTER,
                *lbl,
                FontId::monospace(8.5),
                if i == 0 { dark_fg } else { theme::TEXT_PRIMARY },
            );
        }
    }
}
