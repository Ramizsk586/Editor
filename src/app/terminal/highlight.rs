use eframe::egui::{
    text::{LayoutJob, TextFormat},
    Color32, FontId,
};

// VS Code PowerShell-inspired terminal colors
pub(super) const C_TEXT: Color32 = Color32::from_rgb(212, 212, 206);
pub(super) const C_CMD: Color32 = Color32::from_rgb(220, 220, 170); // yellow command
pub(super) const C_FLAG: Color32 = Color32::from_rgb(156, 220, 254); // light blue flags
pub(super) const C_STR: Color32 = Color32::from_rgb(206, 145, 120); // warm orange strings
pub(super) const C_NUM: Color32 = Color32::from_rgb(181, 206, 168); // soft green numbers
pub(super) const C_FILE: Color32 = Color32::from_rgb(78, 201, 176); // teal .py / file paths
pub(super) const C_PROMPT_DIR: Color32 = Color32::from_rgb(138, 198, 242); // soft cyan prompt
pub(super) const C_ENV: Color32 = Color32::from_rgb(106, 185, 114); // green (venv)
pub(super) const C_ERR: Color32 = Color32::from_rgb(244, 112, 103); // warm red errors
pub(super) const C_WARN: Color32 = Color32::from_rgb(225, 192, 92); // warm yellow warnings

fn append_command_tokens(job: &mut LayoutJob, text: &str, font: &FontId) {
    let make = |c: Color32| TextFormat {
        font_id: font.clone(),
        color: c,
        line_height: Some(font.size * 1.38),
        ..Default::default()
    };
    let f_text = make(C_TEXT);
    let f_cmd = make(C_CMD);
    let f_flag = make(C_FLAG);
    let f_str = make(C_STR);
    let f_num = make(C_NUM);
    let f_file = make(C_FILE);

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut first_token = true;

    while i < len {
        let b = bytes[i];
        if b == b' ' || b == b'\t' {
            let start = i;
            while i < len && (bytes[i] == b' ' || bytes[i] == b'\t') {
                i += 1;
            }
            job.append(&text[start..i], 0.0, f_text.clone());
            continue;
        }
        if b == b'"' || b == b'\'' {
            let q = b;
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            job.append(&text[start..i], 0.0, f_str.clone());
            first_token = false;
            continue;
        }
        let start = i;
        while i < len && bytes[i] != b' ' && bytes[i] != b'\t' {
            i += 1;
        }
        let tok = &text[start..i];
        let fmt = if first_token {
            first_token = false;
            if tok == "&" {
                &f_flag
            } else {
                &f_cmd
            }
        } else if tok.starts_with('-') {
            &f_flag
        } else if tok.to_lowercase().ends_with(".py")
            || tok.contains('\\')
            || tok.contains('/')
            || tok.to_lowercase().ends_with(".txt")
        {
            &f_file
        } else if tok.chars().all(|c| c.is_ascii_digit() || c == '.') {
            &f_num
        } else {
            &f_text
        };
        job.append(tok, 0.0, fmt.clone());
    }
}

pub fn highlight_input(text: &str, font_size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(font_size);
    append_command_tokens(&mut job, text, &font);
    job
}

pub fn highlight_output(text: &str, font_size: f32, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let font = FontId::monospace(font_size);
    let make = |c: Color32| TextFormat {
        font_id: font.clone(),
        color: c,
        line_height: Some(font_size * 1.38),
        ..Default::default()
    };
    let f_text = make(C_TEXT);
    let f_prompt = make(C_PROMPT_DIR);
    let f_env = make(C_ENV);
    let f_err = make(C_ERR);
    let f_warn = make(C_WARN);

    for (idx, line) in text.split('\n').enumerate() {
        if idx > 0 {
            job.append("\n", 0.0, f_text.clone());
        }
        if line.is_empty() {
            continue;
        }
        if line.starts_with("[Activated Python environment:") || line.starts_with("[Running ") {
            job.append(line, 0.0, f_env.clone());
        } else if line.starts_with("[Failed to activate ") {
            job.append(line, 0.0, f_err.clone());
        } else if line.starts_with("[Deactivated Python environment]")
            || line.starts_with("[Process exited with code ")
            || line.starts_with("[Process stopped]")
        {
            job.append(line, 0.0, f_warn.clone());
        } else if let Some(gt) = line.find("> ") {
            let head = &line[..=gt];
            let is_ps_prompt =
                head.contains("PS ") && (head.starts_with("PS ") || head.starts_with('('));
            if is_ps_prompt {
                if head.starts_with('(') {
                    if let Some(close) = head.find(") ") {
                        job.append(&head[..=close], 0.0, f_env.clone());
                        job.append(&head[close + 1..], 0.0, f_prompt.clone());
                    } else {
                        job.append(head, 0.0, f_prompt.clone());
                    }
                } else {
                    job.append(head, 0.0, f_prompt.clone());
                }
                job.append(" ", 0.0, f_text.clone());
                append_command_tokens(&mut job, &line[gt + 2..], &font);
            } else {
                job.append(line, 0.0, f_text.clone());
            }
        } else {
            let low = line.to_lowercase();
            if low.contains("error")
                || low.contains("traceback")
                || low.contains("exception")
                || low.contains("not recognized")
                || low.contains("cannot find")
            {
                job.append(line, 0.0, f_err.clone());
            } else if low.contains("warning") {
                job.append(line, 0.0, f_warn.clone());
            } else {
                job.append(line, 0.0, f_text.clone());
            }
        }
    }

    job
}
