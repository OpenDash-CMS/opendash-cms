use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateDiagnostic {
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}

pub fn extract_source_snippet(source: &str, line: usize) -> Option<String> {
    if line == 0 {
        return None;
    }
    let lines: Vec<&str> = source.lines().collect();
    if lines.is_empty() {
        return None;
    }
    let target = line.min(lines.len());
    let start = target.saturating_sub(3);
    let end = (target + 2).min(lines.len());
    let mut out = String::new();
    for idx in start..end {
        let lineno = idx + 1;
        let marker = if lineno == target { ">" } else { " " };
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("{marker} {lineno:4} | {}", lines[idx]));
    }
    Some(out)
}

impl TemplateDiagnostic {
    pub fn new(
        file: impl Into<String>,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            file: file.into(),
            line: None,
            column: None,
            code: code.into(),
            message: message.into(),
            hint: None,
            snippet: None,
        }
    }

    pub fn with_location(
        mut self,
        line: Option<usize>,
        column: Option<usize>,
        source: Option<&str>,
    ) -> Self {
        self.line = line;
        self.column = column;
        if let (Some(l), Some(src)) = (line, source) {
            self.snippet = extract_source_snippet(src, l);
        }
        self
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn from_serde_json_error(
        file: impl Into<String>,
        source: &str,
        err: &serde_json::Error,
    ) -> Self {
        let line = (err.line() > 0).then_some(err.line());
        let col = (err.column() > 0).then_some(err.column());
        Self::new(file, "invalid_json", err.to_string())
            .with_location(line, col, Some(source))
            .with_hint(
                "Check the JSON syntax, trailing commas or field names in the configuration file.",
            )
    }

    pub fn format_cli(&self) -> String {
        let loc = match (self.line, self.column) {
            (Some(l), Some(c)) => format!("{}:{l}:{c}", self.file),
            (Some(l), None) => format!("{}:{l}", self.file),
            _ => self.file.clone(),
        };
        let mut out = format!("[{}] {loc}: {}", self.code, self.message);
        if let Some(snippet) = &self.snippet {
            out.push('\n');
            out.push_str(snippet);
        }
        if let Some(hint) = &self.hint {
            out.push_str(&format!("\nHint: {hint}"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_marks_target_line_with_context() {
        let src = "line1\nline2\nline3\nline4\nline5";
        let diag = TemplateDiagnostic::new("index.html", "template_error", "Syntax error")
            .with_location(Some(3), Some(5), Some(src))
            .with_hint("Close tag");
        let snip = diag.snippet.as_deref().unwrap();
        assert!(snip.contains(">    3 | line3"));
        assert!(snip.contains("     1 | line1"));
        assert!(snip.contains("     5 | line5"));
        assert!(diag.format_cli().contains("index.html:3:5"));
    }
}
