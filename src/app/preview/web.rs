//! Small, dependency-free renderer for static HTML pages in the editor.
//! It intentionally implements a useful subset of HTML and CSS rather than embedding a browser.
use eframe::egui::{self, Color32, Frame, RichText, Rounding, Stroke};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

static BLOCK_UNSAFE_URLS: AtomicBool = AtomicBool::new(true);
static BLOCK_EXTERNAL_CSS: AtomicBool = AtomicBool::new(true);

pub fn set_security_options(block_unsafe_urls: bool, block_external_css: bool) {
    BLOCK_UNSAFE_URLS.store(block_unsafe_urls, Ordering::Relaxed);
    BLOCK_EXTERNAL_CSS.store(block_external_css, Ordering::Relaxed);
}

pub struct WebPreviewState {
    values: HashMap<String, String>,
    checks: HashMap<String, bool>,
    clicks: HashMap<String, usize>,
    focused_control: Option<String>,
    pub zoom: f32,
    pub status: String,
}
impl Default for WebPreviewState {
    fn default() -> Self {
        Self {
            values: HashMap::new(),
            checks: HashMap::new(),
            clicks: HashMap::new(),
            focused_control: None,
            zoom: 1.0,
            status: String::new(),
        }
    }
}

#[derive(Clone, Default)]
struct Node {
    tag: String,
    text: String,
    attrs: Vec<(String, String)>,
    children: Vec<Node>,
}

#[derive(Clone, Default)]
struct Style {
    color: Option<Color32>,
    background: Option<Color32>,
    size: Option<f32>,
    bold: bool,
    italic: bool,
    padding: f32,
    margin: f32,
    radius: f32,
    border: Option<Color32>,
    display: String,
    align: String,
}

#[derive(Clone)]
struct Rule {
    selector: String,
    style: Style,
}

pub fn draw(
    ui: &mut egui::Ui,
    html: &str,
    base_size: f32,
    source_path: &Path,
    state: &mut WebPreviewState,
) {
    let root = parse_html(html);
    let rules = parse_css(html, source_path);
    let full_rect = ui.max_rect();
    let mut renderer = Renderer {
        rules,
        base_size: base_size * state.zoom.clamp(0.6, 2.5),
        zoom: state.zoom.clamp(0.6, 2.5),
        state,
        next_control_id: 0,
    };
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            renderer.draw_node(ui, &root, &Style::default());
        });
    let response = ui.interact(
        full_rect,
        egui::Id::new(("web_preview_context", source_path)),
        egui::Sense::click(),
    );
    response.context_menu(|ui| {
        ui.label("Preview actions");
        if ui.button("Copy").clicked() {
            let text = renderer
                .state
                .focused_control
                .as_ref()
                .and_then(|k| renderer.state.values.get(k))
                .cloned()
                .unwrap_or_else(|| collect_text(&root));
            ui.ctx().copy_text(text);
            renderer.state.status = "Copied preview text".into();
            ui.close_menu();
        }
        if ui.button("Cut").clicked() {
            if let Some(key) = renderer.state.focused_control.clone() {
                if let Some(value) = renderer.state.values.get_mut(&key) {
                    ui.ctx().copy_text(value.clone());
                    value.clear();
                    renderer.state.status = "Cut input text".into();
                }
            } else {
                renderer.state.status = "Focus a text field to cut its contents".into();
            }
            ui.close_menu();
        }
        if ui.button("Paste").clicked() {
            if let Some(key) = renderer.state.focused_control.clone() {
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    if let Ok(text) = clipboard.get_text() {
                        renderer
                            .state
                            .values
                            .entry(key)
                            .or_default()
                            .push_str(&text);
                        renderer.state.status = "Pasted into text field".into();
                    }
                }
            } else {
                renderer.state.status = "Focus a text field to paste".into();
            }
            ui.close_menu();
        }
        if ui.button("Select all").clicked() {
            if let Some(key) = renderer.state.focused_control.as_ref() {
                if renderer.state.values.contains_key(key) {
                    renderer.state.status =
                        "Use Ctrl+A in the focused field to select its text".into();
                }
            }
            ui.close_menu();
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Zoom out").clicked() {
                renderer.state.zoom = (renderer.state.zoom - 0.1).max(0.6);
            }
            ui.label(format!("{}%", (renderer.state.zoom * 100.0).round() as i32));
            if ui.button("Zoom in").clicked() {
                renderer.state.zoom = (renderer.state.zoom + 0.1).min(2.5);
            }
        });
        if ui.button("Reset zoom").clicked() {
            renderer.state.zoom = 1.0;
        }
    });
}

struct Renderer<'a> {
    rules: Vec<Rule>,
    base_size: f32,
    zoom: f32,
    state: &'a mut WebPreviewState,
    next_control_id: usize,
}

impl Renderer<'_> {
    fn draw_node(&mut self, ui: &mut egui::Ui, node: &Node, parent: &Style) {
        if !node.text.trim().is_empty() {
            ui.label(style_text(node.text.trim(), parent, self.base_size, self.zoom));
        }
        for child in &node.children {
            if matches!(
                child.tag.as_str(),
                "head" | "style" | "script" | "meta" | "link" | "title"
            ) {
                continue;
            }
            let style = self.computed_style(child, parent);
            if style.display == "none" {
                continue;
            }
            if child.tag == "br" {
                ui.add_space(style.size.unwrap_or(self.base_size) * 0.45);
                continue;
            }
            if child.tag == "hr" {
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                continue;
            }
            if child.tag == "img" {
                let alt = attr(child, "alt").unwrap_or("[image]");
                let src = attr(child, "src").unwrap_or("");
                ui.label(
                    RichText::new(format!("[IMG]  {alt}  ({src})"))
                        .size(self.base_size)
                        .color(Color32::from_rgb(115, 145, 180)),
                );
                continue;
            }
            if child.tag == "input" || child.tag == "button" || child.tag == "a" {
                let label = if child.text.trim().is_empty() {
                    attr(child, "placeholder")
                        .or_else(|| attr(child, "value"))
                        .unwrap_or("")
                } else {
                    child.text.trim()
                };
                let text = style_text(label, &style, self.base_size, self.zoom);
                let key = attr(child, "id")
                    .or_else(|| attr(child, "name"))
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        let id = format!("control_{}", self.next_control_id);
                        self.next_control_id += 1;
                        id
                    });
                if child.tag == "input" {
                    if attr(child, "type") == Some("checkbox") {
                        let checked = self
                            .state
                            .checks
                            .entry(key.clone())
                            .or_insert_with(|| attr(child, "checked").is_some());
                        ui.checkbox(
                            checked,
                            attr(child, "aria-label")
                                .or_else(|| attr(child, "name"))
                                .unwrap_or("Check"),
                        );
                    } else {
                        let value = self
                            .state
                            .values
                            .entry(key.clone())
                            .or_insert_with(|| attr(child, "value").unwrap_or("").to_string());
                        let response = ui.add(
                            egui::TextEdit::singleline(value)
                                .hint_text(attr(child, "placeholder").unwrap_or("")),
                        );
                        if response.has_focus() {
                            self.state.focused_control = Some(key.clone());
                        }
                    }
                } else if child.tag == "button" {
                    let bg = style.background.unwrap_or(Color32::from_rgb(54, 104, 190));
                    let response = Frame::none()
                        .fill(bg)
                        .rounding(Rounding::same(style.radius.max(4.0)))
                        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                        .show(ui, |ui| ui.button(text.color(Color32::WHITE)))
                        .inner;
                    if response.clicked() {
                        let count = self.state.clicks.entry(key).or_insert(0);
                        *count += 1;
                        self.state.status = format!(
                            "{} clicked {} time{}",
                            label,
                            *count,
                            if *count == 1 { "" } else { "s" }
                        );
                    }
                } else {
                    let href = attr(child, "href").unwrap_or("#");
                    if is_safe_preview_url(href) {
                        ui.hyperlink_to(text, href);
                    } else {
                        ui.label(text).on_hover_text(format!("Blocked unsafe link: {href}"));
                    }
                }
                continue;
            }
            let block = matches!(
                child.tag.as_str(),
                "html"
                    | "body"
                    | "main"
                    | "header"
                    | "footer"
                    | "section"
                    | "article"
                    | "nav"
                    | "div"
                    | "p"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "ul"
                    | "ol"
                    | "li"
                    | "pre"
                    | "textarea"
                    | "blockquote"
            );
            if block {
                if child.tag == "li" {
                    ui.horizontal(|ui| {
                        ui.label("•");
                        self.draw_inner(ui, child, &style);
                    });
                } else if style.background.is_some() || style.border.is_some() {
                    let mut frame = Frame::none()
                        .inner_margin(egui::Margin::same(style.padding.max(6.0)))
                        .rounding(Rounding::same(style.radius));
                    if let Some(bg) = style.background {
                        frame = frame.fill(bg);
                    }
                    if let Some(border) = style.border {
                        frame = frame.stroke(Stroke::new(1.0_f32, border));
                    }
                    frame.show(ui, |ui| {
                        if style.margin > 0.0 {
                            ui.add_space(style.margin);
                        }
                        self.draw_inner(ui, child, &style);
                    });
                } else {
                    if style.margin > 0.0 {
                        ui.add_space(style.margin);
                    }
                    self.draw_inner(ui, child, &style);
                }
                if matches!(
                    child.tag.as_str(),
                    "p" | "h1" | "h2" | "h3" | "section" | "article" | "div" | "li"
                ) {
                    ui.add_space(style.margin.max(3.0));
                }
            } else {
                self.draw_inner(ui, child, &style);
            }
        }
    }

    fn draw_inner(&mut self, ui: &mut egui::Ui, node: &Node, style: &Style) {
        if matches!(node.tag.as_str(), "h1" | "h2" | "h3" | "h4") {
            let default = match node.tag.as_str() {
                "h1" => self.base_size * 2.0,
                "h2" => self.base_size * 1.6,
                "h3" => self.base_size * 1.3,
                _ => self.base_size * 1.1,
            };
            let mut heading = style.clone();
            heading.size.get_or_insert(default);
            heading.bold = true;
            if !node.text.trim().is_empty() {
                ui.label(style_text(node.text.trim(), &heading, self.base_size, self.zoom));
            }
            for ch in &node.children {
                self.draw_node(ui, ch, &heading);
            }
        } else if style.display == "flex" || style.display == "grid" {
            ui.horizontal_wrapped(|ui| {
                for child in &node.children {
                    let child_style = self.computed_style(child, style);
                    if child_style.display != "none" {
                        self.draw_node(ui, child, &child_style);
                    }
                }
            });
        } else {
            self.draw_node(ui, node, style);
        }
    }

    fn computed_style(&self, node: &Node, parent: &Style) -> Style {
        let mut style = parent.clone();
        style.background = None;
        style.border = None;
        style.padding = 0.0;
        style.margin = 0.0;
        style.radius = 0.0;
        style.display.clear();
        style.align.clear();
        for rule in &self.rules {
            let matches = rule.selector.split(',').any(|selector| {
                selector
                    .trim()
                    .split_whitespace()
                    .last()
                    .is_some_and(|s| selector_matches(s, node))
            });
            if matches {
                merge_style(&mut style, &rule.style);
            }
        }
        if let Some(inline) = attr(node, "style") {
            merge_style(&mut style, &parse_declarations(inline));
        }
        if matches!(node.tag.as_str(), "strong" | "b") {
            style.bold = true;
        }
        if node.tag == "em" || node.tag == "i" {
            style.italic = true;
        }
        if let Some(size) = attr(node, "size").and_then(|v| v.trim_end_matches("px").parse().ok()) {
            style.size = Some(size);
        }
        style
    }
}

fn is_safe_preview_url(url: &str) -> bool {
    if !BLOCK_UNSAFE_URLS.load(Ordering::Relaxed) {
        return true;
    }
    let u = url.trim().to_ascii_lowercase();
    u.is_empty()
        || u.starts_with('#')
        || u.starts_with("http://")
        || u.starts_with("https://")
        || u.starts_with("mailto:")
}

fn style_text(text: &str, style: &Style, base: f32, zoom: f32) -> RichText {
    let mut r = RichText::new(text.to_string()).size(style.size.map(|s| s * zoom).unwrap_or(base));
    if let Some(c) = style.color {
        r = r.color(c);
    }
    if style.bold {
        r = r.strong();
    }
    if style.italic {
        r = r.italics();
    }
    r
}

fn parse_html(html: &str) -> Node {
    const MAX_HTML_DEPTH: usize = 128;
    let mut tree_stack: Vec<Node> = vec![Node {
        tag: "root".into(),
        ..Default::default()
    }];
    let mut j = 0;
    while j < html.len() {
        if html.as_bytes()[j] == b'<' {
            if let Some(e) = html[j..].find('>') {
                let raw = html[j + 1..j + e].trim();
                if let Some(c) = raw.strip_prefix('/') {
                    let tag = c.trim().to_lowercase();
                    if tree_stack.len() > 1 && tree_stack.last().is_some_and(|n| n.tag == tag) {
                        let done = tree_stack.pop().unwrap();
                        tree_stack.last_mut().unwrap().children.push(done);
                    }
                } else if !raw.starts_with('!') && !raw.starts_with('?') {
                    let sc = raw.ends_with('/')
                        || matches!(
                            raw.split_whitespace()
                                .next()
                                .unwrap_or("")
                                .to_lowercase()
                                .as_str(),
                            "br" | "hr" | "img" | "input" | "meta" | "link"
                        );
                    let (tag, attrs) = parse_tag(raw.trim_end_matches('/').trim());
                    let n = Node {
                        tag,
                        attrs,
                        ..Default::default()
                    };
                    if sc || tree_stack.len() >= MAX_HTML_DEPTH {
                        tree_stack.last_mut().unwrap().children.push(n);
                    } else {
                        tree_stack.push(n);
                    }
                }
                j += e + 1;
                continue;
            } else {
                if let Some(n) = tree_stack.last_mut() {
                    n.text.push_str(&decode_entities(&html[j..]));
                }
                break;
            }
        }
        let next = html[j..].find('<').map(|n| j + n).unwrap_or(html.len());
        if let Some(n) = tree_stack.last_mut() {
            n.text.push_str(&decode_entities(&html[j..next]));
        }
        j = next;
    }
    while tree_stack.len() > 1 {
        let done = tree_stack.pop().unwrap();
        tree_stack.last_mut().unwrap().children.push(done);
    }
    tree_stack.pop().unwrap()
}

fn parse_tag(raw: &str) -> (String, Vec<(String, String)>) {
    let mut chars = raw.char_indices().peekable();
    let mut tag_end = raw.len();
    for (i, c) in chars.by_ref() {
        if c.is_whitespace() {
            tag_end = i;
            break;
        }
    }
    let tag = raw[..tag_end].to_lowercase();
    let mut attrs = Vec::new();
    let mut p = tag_end;
    while p < raw.len() {
        while p < raw.len() && raw.as_bytes()[p].is_ascii_whitespace() {
            p += 1;
        }
        let st = p;
        while p < raw.len() && !raw.as_bytes()[p].is_ascii_whitespace() && raw.as_bytes()[p] != b'='
        {
            p += 1;
        }
        if st == p {
            p += 1;
            continue;
        }
        let key = raw[st..p].to_lowercase();
        while p < raw.len() && raw.as_bytes()[p].is_ascii_whitespace() {
            p += 1;
        }
        let mut val = String::new();
        if p < raw.len() && raw.as_bytes()[p] == b'=' {
            p += 1;
            while p < raw.len() && raw.as_bytes()[p].is_ascii_whitespace() {
                p += 1;
            }
            if p < raw.len() && (raw.as_bytes()[p] == b'\'' || raw.as_bytes()[p] == b'"') {
                let q = raw.as_bytes()[p];
                p += 1;
                let s = p;
                while p < raw.len() && raw.as_bytes()[p] != q {
                    p += 1;
                }
                val = raw[s..p].to_string();
                p = (p + 1).min(raw.len());
            } else {
                let s = p;
                while p < raw.len() && !raw.as_bytes()[p].is_ascii_whitespace() {
                    p += 1;
                }
                val = raw[s..p].to_string();
            }
        }
        attrs.push((key, val));
    }
    (tag, attrs)
}

fn attr<'a>(n: &'a Node, key: &str) -> Option<&'a str> {
    n.attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}
fn selector_matches(s: &str, n: &Node) -> bool {
    if let Some(c) = s.strip_prefix('.') {
        return attr(n, "class")
            .unwrap_or("")
            .split_whitespace()
            .any(|x| x == c);
    }
    if let Some(id) = s.strip_prefix('#') {
        return attr(n, "id") == Some(id);
    }
    s.eq_ignore_ascii_case(&n.tag)
}

fn parse_css(html: &str, source_path: &Path) -> Vec<Rule> {
    let low = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < low.len() {
        let Some(st) = low[pos..].find("<style") else {
            break;
        };
        let a = pos + st;
        let Some(open) = low[a..].find('>') else {
            break;
        };
        let b = a + open + 1;
        let Some(end) = low[b..].find("</style") else {
            break;
        };
        let css = &html[b..b + end];
        append_css_rules(css, &mut out);
        pos = low[b + end..]
            .find('>')
            .map(|g| b + end + g + 1)
            .unwrap_or(low.len());
    }
    let base_dir = source_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
        .ok();
    let mut pos = 0;
    while pos < low.len() {
        let Some(st) = low[pos..].find("<link") else {
            break;
        };
        let a = pos + st;
        let Some(end) = low[a..].find('>') else {
            break;
        };
        let (_, attrs) = parse_tag(&html[a + 5..a + end]);
        let rel = attrs
            .iter()
            .find(|(k, _)| k == "rel")
            .map(|(_, v)| v.as_str())
            .unwrap_or("");
        if rel.eq_ignore_ascii_case("stylesheet") {
            if let Some((_, href)) = attrs.iter().find(|(k, _)| k == "href") {
                let h = href.trim();
                let restrict_css = BLOCK_EXTERNAL_CSS.load(Ordering::Relaxed);
                let safe_rel = if restrict_css {
                    !h.is_empty()
                        && !h.starts_with('/')
                        && !h.starts_with('\\')
                        && !h.contains("://")
                        && !h.starts_with("data:")
                        && !Path::new(h).is_absolute()
                        && !Path::new(h).components().any(|c| {
                            matches!(
                                c,
                                std::path::Component::ParentDir
                                    | std::path::Component::Prefix(_)
                                    | std::path::Component::RootDir
                            )
                        })
                } else {
                    !h.is_empty() && !h.contains("://") && !h.starts_with("data:")
                };
                if safe_rel {
                    if let Some(ref root) = base_dir {
                        let candidate = root.join(h);
                        if restrict_css {
                            if let Ok(canon) = candidate.canonicalize() {
                                if canon.starts_with(root) {
                                    if let Ok(css) = std::fs::read_to_string(canon) {
                                        append_css_rules(&css, &mut out);
                                    }
                                }
                            }
                        } else if let Ok(css) = std::fs::read_to_string(candidate) {
                            append_css_rules(&css, &mut out);
                        }
                    }
                }
            }
        }
        pos = a + end + 1;
    }
    out
}

fn append_css_rules(css: &str, out: &mut Vec<Rule>) {
    let mut rest = css;
    while let Some(br) = rest.find('{') {
        let sel = rest[..br].trim();
        let Some(er) = rest[br + 1..].find('}') else {
            break;
        };
        let decl = &rest[br + 1..br + 1 + er];
        for selector in sel.split(',') {
            out.push(Rule {
                selector: selector.trim().to_lowercase(),
                style: parse_declarations(decl),
            });
        }
        rest = &rest[br + 1 + er + 1..];
    }
}

fn parse_declarations(css: &str) -> Style {
    let mut s = Style::default();
    for d in css.split(';') {
        let Some((key, val)) = d.split_once(':') else {
            continue;
        };
        let key = key.trim().to_lowercase();
        let val = val.trim();
        match key.as_str() {
            "color" => s.color = parse_color(val),
            "background" | "background-color" => s.background = parse_color(val),
            "font-size" => s.size = parse_px(val),
            "font-weight" => s.bold = val == "bold" || val.parse::<u16>().unwrap_or(400) >= 600,
            "font-style" => s.italic = val == "italic",
            "padding" | "padding-left" | "padding-right" | "padding-top" | "padding-bottom" => {
                s.padding = parse_px(val).unwrap_or(0.0)
            }
            "margin" | "margin-top" | "margin-bottom" => s.margin = parse_px(val).unwrap_or(0.0),
            "border-radius" => s.radius = parse_px(val).unwrap_or(0.0),
            "border" => s.border = parse_color(val.split_whitespace().last().unwrap_or("")),
            "display" => s.display = val.to_string(),
            "text-align" => s.align = val.to_string(),
            _ => {}
        }
    }
    s
}
fn merge_style(a: &mut Style, b: &Style) {
    if b.color.is_some() {
        a.color = b.color;
    }
    if b.background.is_some() {
        a.background = b.background;
    }
    if b.size.is_some() {
        a.size = b.size;
    }
    if b.bold {
        a.bold = true;
    }
    if b.italic {
        a.italic = true;
    }
    if b.padding > 0.0 {
        a.padding = b.padding;
    }
    if b.margin > 0.0 {
        a.margin = b.margin;
    }
    if b.radius > 0.0 {
        a.radius = b.radius;
    }
    if b.border.is_some() {
        a.border = b.border;
    }
    if !b.display.is_empty() {
        a.display = b.display.clone();
    }
    if !b.align.is_empty() {
        a.align = b.align.clone();
    }
}
fn parse_px(v: &str) -> Option<f32> {
    v.trim()
        .trim_end_matches("px")
        .trim_end_matches("rem")
        .parse()
        .ok()
}
fn parse_color(v: &str) -> Option<Color32> {
    let v = v.trim().to_lowercase();
    if v == "transparent" {
        return Some(Color32::TRANSPARENT);
    }
    let names = [
        ("black", 0, 0, 0),
        ("white", 255, 255, 255),
        ("red", 220, 40, 40),
        ("blue", 40, 90, 220),
        ("green", 30, 145, 75),
        ("gray", 128, 128, 128),
        ("grey", 128, 128, 128),
    ];
    if let Some((_, r, g, b)) = names.iter().find(|(n, _, _, _)| *n == v) {
        return Some(Color32::from_rgb(*r, *g, *b));
    }
    let h = v.trim_start_matches('#');
    if h.len() == 6 {
        u32::from_str_radix(h, 16)
            .ok()
            .map(|x| Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8))
    } else if h.len() == 3 {
        u32::from_str_radix(h, 16).ok().map(|x| {
            Color32::from_rgb(
                (((x >> 8) & 15) * 17) as u8,
                (((x >> 4) & 15) * 17) as u8,
                ((x & 15) * 17) as u8,
            )
        })
    } else {
        None
    }
}
fn decode_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

fn collect_text(node: &Node) -> String {
    let mut parts = Vec::new();
    if !node.text.trim().is_empty() {
        parts.push(node.text.trim().to_string());
    }
    for child in &node.children {
        let text = collect_text(child);
        if !text.is_empty() {
            parts.push(text);
        }
    }
    parts.join(" ")
}
