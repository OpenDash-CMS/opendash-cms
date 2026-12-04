use super::*;
use opendash_core::theme::TemplateDiagnostic;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThemeValidationError {
    pub summary: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<TemplateDiagnostic>,
    #[serde(skip)]
    pub(crate) zip_error: Option<V2ZipError>,
}

impl std::fmt::Display for ThemeValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.summary)
    }
}

impl std::error::Error for ThemeValidationError {}

impl ThemeValidationError {
    pub fn from_summary(summary: impl Into<String>, zip_error: V2ZipError) -> Self {
        Self {
            summary: summary.into(),
            diagnostics: Vec::new(),
            zip_error: Some(zip_error),
        }
    }

    pub fn from_diag(
        summary: impl Into<String>,
        diag: TemplateDiagnostic,
        zip_error: V2ZipError,
    ) -> Self {
        Self {
            summary: summary.into(),
            diagnostics: vec![diag],
            zip_error: Some(zip_error),
        }
    }

    pub fn with_diags(
        summary: impl Into<String>,
        diagnostics: Vec<TemplateDiagnostic>,
        zip_error: V2ZipError,
    ) -> Self {
        Self {
            summary: summary.into(),
            diagnostics,
            zip_error: Some(zip_error),
        }
    }

    pub fn into_v2_zip_error(self) -> V2ZipError {
        self.zip_error
            .unwrap_or(V2ZipError::SourceDiagnostic(self.summary))
    }
}

pub fn offset_to_line_col(source: &str, offset: usize) -> (usize, usize) {
    let clamped = offset.min(source.len());
    let prefix = &source[..clamped];
    let line = prefix.bytes().filter(|b| *b == b'\n').count() + 1;
    let col = prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    (line, col)
}

pub fn diag_from_json_error(
    file: &str,
    bytes: &[u8],
    err: &serde_json::Error,
) -> TemplateDiagnostic {
    match std::str::from_utf8(bytes) {
        Ok(text) => TemplateDiagnostic::from_serde_json_error(file, text, err),
        Err(_) => TemplateDiagnostic::new(file, "invalid_utf8", err.to_string()),
    }
}

pub fn diag_from_layout_error(
    file: &str,
    source: &str,
    err: &LayoutSourceError,
) -> TemplateDiagnostic {
    TemplateDiagnostic::new(file, "layout_region_error", err.message.clone())
        .with_location(Some(err.line), Some(err.column), Some(source))
        .with_hint("Kiểm tra cặp marker <!-- od:layout {\"key\":\"main\"} --> ... <!-- /od:layout --> nằm trực tiếp bên trong thẻ <main>.")
}

fn find_token_offset(lower_src: &str, msg_lower: &str) -> Option<usize> {
    let candidates: &[(&str, &str)] = &[
        ("<object", "<object"),
        ("<embed", "<embed"),
        ("<iframe", "<iframe"),
        ("<script", "<script"),
        ("javascript:", "javascript:"),
        ("vbscript:", "vbscript:"),
        ("expression(", "expression("),
        ("behavior:", "behavior:"),
        ("-moz-binding", "-moz-binding"),
        ("@import", "@import"),
        ("od_content", "od_content"),
        ("od_part", "od_part"),
        ("<form", "<form"),
        ("<input", "<input"),
        ("style=", "style="),
    ];
    for (needle_msg, needle_src) in candidates {
        if msg_lower.contains(needle_msg)
            && let Some(idx) = lower_src.find(needle_src)
        {
            return Some(idx);
        }
    }
    if (msg_lower.contains("event") || msg_lower.contains("on*"))
        && let Some(idx) = lower_src
            .find(" onclick")
            .or_else(|| lower_src.find(" onload"))
            .or_else(|| lower_src.find(" onerror"))
            .or_else(|| lower_src.find(" onsubmit"))
    {
        return Some(idx);
    }
    None
}

pub fn diag_from_template_message(file: &str, source: &str, message: &str) -> TemplateDiagnostic {
    if let Err(mj_err) =
        minijinja::machinery::parse(source, file, minijinja::syntax::SyntaxConfig::default())
    {
        let mut diag = crate::dev_mode::diagnostic_from_minijinja(file, source, &mj_err);
        diag.file = file.to_owned();
        if !message.is_empty() {
            diag.message = message.to_owned();
        }
        return diag;
    }
    let lower_src = source.to_ascii_lowercase();
    let msg_lower = message.to_ascii_lowercase();
    let loc = find_token_offset(&lower_src, &msg_lower).map(|off| offset_to_line_col(source, off));
    let (line, col) = match loc {
        Some((l, c)) => (Some(l), Some(c)),
        None => (Some(1), Some(1)),
    };
    TemplateDiagnostic::new(file, "template_validation_error", message).with_location(
        line,
        col,
        Some(source),
    )
}

pub fn diag_from_css_error(file: &str, source: &str, message: &str) -> TemplateDiagnostic {
    let lower_src = source.to_ascii_lowercase();
    let msg_lower = message.to_ascii_lowercase();
    let loc = find_token_offset(&lower_src, &msg_lower).map(|off| offset_to_line_col(source, off));
    let (line, col) = match loc {
        Some((l, c)) => (Some(l), Some(c)),
        None => (Some(1), Some(1)),
    };
    TemplateDiagnostic::new(file, "css_validation_error", message).with_location(
        line,
        col,
        Some(source),
    )
}

fn parse_first_uint_after(haystack: &str, prefix: &str) -> Option<usize> {
    let idx = haystack.find(prefix)?;
    let rest = &haystack[idx + prefix.len()..];
    let digits: String = rest
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    (!digits.is_empty()).then(|| digits.parse().ok()).flatten()
}

pub fn diag_from_js_error(file: &str, source: &str, err_msg: &str) -> TemplateDiagnostic {
    let lower = err_msg.to_ascii_lowercase();
    let line = parse_first_uint_after(&lower, "line ")
        .or_else(|| parse_first_uint_after(&lower, "at "))
        .or(Some(1));
    let column = parse_first_uint_after(&lower, "col ")
        .or_else(|| parse_first_uint_after(&lower, "column "))
        .or(Some(1));
    TemplateDiagnostic::new(file, "js_syntax_error", err_msg)
        .with_location(line, column, Some(source))
        .with_hint("Kiểm tra cú pháp JavaScript ES module trong functions.js.")
}

pub(crate) fn bad_request_err(file: &str, code: &str, msg: &'static str) -> ThemeValidationError {
    ThemeValidationError::from_diag(
        msg,
        TemplateDiagnostic::new(file, code, msg),
        V2ZipError::BadRequest(msg),
    )
}

pub fn try_run_check_theme_flag(args: &[std::ffi::OsString]) {
    let mut path_arg: Option<Result<std::ffi::OsString, String>> = None;
    if args.len() == 1 {
        if let Some(s) = args[0].to_str()
            && let Some(rest) = s.strip_prefix("--check-theme=")
        {
            path_arg = Some(if rest.is_empty() {
                Err("Thiếu đường dẫn sau '--check-theme='.".to_owned())
            } else {
                Ok(std::ffi::OsString::from(rest))
            });
        } else if args[0] == "--check-theme" {
            path_arg = Some(Err("Thiếu đối số đường dẫn cho '--check-theme'.".to_owned()));
        }
    } else if args.len() == 2 && args[0] == "--check-theme" && !args[1].is_empty() {
        path_arg = Some(Ok(args[1].clone()));
    } else if args.iter().any(|a| {
        a == "--check-theme" || a.to_str().is_some_and(|s| s.starts_with("--check-theme="))
    }) {
        path_arg = Some(Err(
            "Cú pháp đúng: opendash --check-theme <path> hoặc --check-theme=<path>".to_owned(),
        ));
    }
    let Some(path_arg) = path_arg else {
        return;
    };
    let result = path_arg
        .map_err(|msg| {
            ThemeValidationError::from_summary(msg.clone(), V2ZipError::SourceDiagnostic(msg))
        })
        .and_then(|p| {
            std::thread::Builder::new()
                .name("opendash-cli-check-theme".into())
                .stack_size(8 * 1024 * 1024)
                .spawn(move || check_theme_path_detailed(Path::new(&p)))
                .map_err(|e| {
                    let msg = format!("Không thể khởi tạo thread kiểm tra: {e}");
                    ThemeValidationError::from_summary(
                        msg.clone(),
                        V2ZipError::SourceDiagnostic(msg),
                    )
                })?
                .join()
                .map_err(|_| {
                    let msg = "Thread kiểm tra kết thúc bất thường.".to_owned();
                    ThemeValidationError::from_summary(
                        msg.clone(),
                        V2ZipError::SourceDiagnostic(msg),
                    )
                })?
        });
    match result {
        Ok(summary) => {
            println!(
                "{}",
                serde_json::to_string(&summary).unwrap_or_else(|_| r#"{"ok":true}"#.to_owned())
            );
            std::process::exit(0);
        }
        Err(err) => {
            println!(
                "{}",
                serde_json::json!({ "ok": false, "error": err.summary, "diagnostics": err.diagnostics })
            );
            std::process::exit(1);
        }
    }
}

thread_local! {
    static ON_PARSER_STACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct ParserStackGuard;

impl Drop for ParserStackGuard {
    fn drop(&mut self) {
        ON_PARSER_STACK.with(|flag| flag.set(false));
    }
}

/// Run stack-heavy theme/JS parsers on a dedicated 8 MiB scoped thread when
/// invoked from Tokio's smaller worker stacks (e.g. live theme reload inside
/// deeply nested HTTP render futures). Re-entrant calls reuse the current stack.
pub(crate) fn run_on_parser_stack<T: Send>(f: impl FnOnce() -> T + Send) -> Result<T, String> {
    if ON_PARSER_STACK.with(std::cell::Cell::get) {
        return Ok(f());
    }
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("opendash-parser-stack".into())
            .stack_size(8 * 1024 * 1024)
            .spawn_scoped(scope, || {
                ON_PARSER_STACK.with(|flag| flag.set(true));
                let _guard = ParserStackGuard;
                f()
            })
            .map_err(|e| format!("Không thể khởi tạo thread phân tích cú pháp: {e}"))?
            .join()
            .map_err(|_| "Thread phân tích cú pháp kết thúc bất thường.".to_owned())
    })
}
