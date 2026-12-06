use axum::{
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::theme::TemplateDiagnostic;

fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn diagnostic_from_minijinja(
    file: &str,
    source: &str,
    err: &minijinja::Error,
) -> TemplateDiagnostic {
    let line = err.line();
    let msg = err
        .detail()
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| err.to_string());
    TemplateDiagnostic::new(err.name().unwrap_or(file), "minijinja_error", msg)
        .with_location(line, None, Some(source))
        .with_hint("Kiểm tra cú pháp MiniJinja ({{ ... }}, {% ... %}) hoặc tên biến tại dòng được đánh dấu.")
}

pub fn diagnostic_from_template_err(
    file: &str,
    source: &str,
    fallback_msg: &str,
) -> TemplateDiagnostic {
    if let Err(mj_err) =
        minijinja::machinery::parse(source, file, minijinja::syntax::SyntaxConfig::default())
    {
        return diagnostic_from_minijinja(file, source, &mj_err);
    }
    TemplateDiagnostic::new(file, "template_diagnostic", fallback_msg)
}

pub fn render_dev_error_overlay_html(diag: &TemplateDiagnostic, locale: &str) -> Response {
    let registry = crate::l10n::CatalogRegistry::global();
    let translate = |raw: &str| {
        crate::i18n::translate_api_message_with_registry(raw, locale, Some(registry)).message
    };
    let label = |msgid: &str| {
        registry
            .resolve(crate::l10n::L10nScope::Core, "opendash", locale)
            .map(|loaded| loaded.catalog.get(msgid).to_owned())
            .unwrap_or_else(|| msgid.to_owned())
    };
    let heading = escape_html(&label(opendash_core::l10n::mark_msgid(
        "Template / Extension Error",
    )));
    let hint_label = escape_html(&label(opendash_core::l10n::mark_msgid("Hint:")));
    let locale = escape_html(locale);
    let loc = match (diag.line, diag.column) {
        (Some(l), Some(c)) => format!("{}:{l}:{c}", diag.file),
        (Some(l), None) => format!("{}:{l}", diag.file),
        _ => diag.file.clone(),
    };
    let snippet_block = diag
        .snippet
        .as_deref()
        .map(|s| format!("<pre class=\"od-err-snippet\">{}</pre>", escape_html(s)))
        .unwrap_or_default();
    let hint_block = diag
        .hint
        .as_deref()
        .map(|h| {
            format!(
                "<p class=\"od-err-hint\"><strong>{hint_label}</strong> {}</p>",
                escape_html(&translate(h))
            )
        })
        .unwrap_or_default();
    let html = format!(
        r#"<!doctype html><html lang="{locale}"><head><meta charset="utf-8"><title>{heading}</title><style>body{{margin:0;padding:32px;background:#0f172a;color:#e2e8f0;font-family:ui-monospace,SFMono-Regular,Menlo,monospace}}main{{max-width:860px;margin:0 auto;background:#1e293b;border:1px solid #ef4444;border-radius:12px;padding:24px}}h1{{margin:0 0 8px;color:#fca5a5;font-size:18px}}.loc{{color:#93c5fd;margin:0 0 16px;font-size:14px}}.msg{{color:#f8fafc;margin:0 0 16px;font-size:15px}}.od-err-snippet{{background:#020617;padding:16px;border-radius:8px;overflow:auto;font-size:13px;line-height:1.5;border:1px solid #334155}}.od-err-hint{{margin:16px 0 0;color:#fde68a;font-size:13px}}</style></head><body><main><h1>[{}] {heading}</h1><p class="loc">{}</p><p class="msg">{}</p>{snippet_block}{hint_block}</main><script>if(typeof EventSource!=="undefined"){{var es=new EventSource("/api/dev/events");es.onmessage=function(){{location.reload();}};}}</script></body></html>"#,
        escape_html(&diag.code),
        escape_html(&loc),
        escape_html(&translate(&diag.message)),
    );
    let mut resp = (StatusCode::INTERNAL_SERVER_ERROR, html).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

impl super::DevOverlayConfig {
    pub fn load_and_validate_lenient_default_engine(
        theme_dir: Option<std::path::PathBuf>,
        plugin_dirs: Vec<std::path::PathBuf>,
        dev_enabled: bool,
        recovery: crate::config::RecoveryState,
    ) -> Self {
        let engine = wasmi::Engine::default();
        Self::load_and_validate_lenient(theme_dir, plugin_dirs, dev_enabled, recovery, &engine)
    }

    pub fn load_and_validate_lenient(
        theme_dir: Option<std::path::PathBuf>,
        plugin_dirs: Vec<std::path::PathBuf>,
        dev_enabled: bool,
        recovery: crate::config::RecoveryState,
        engine: &wasmi::Engine,
    ) -> Self {
        let mut last_error = None;
        let dev_theme = match theme_dir {
            Some(dir) => match super::service::validate_dev_root_dir(&dir) {
                Ok(canonical) => match super::read_dev_theme_package(&canonical) {
                    Ok(snap) => Some(super::DevThemeOverlay {
                        root: canonical,
                        theme_id: snap.manifest.theme_id,
                    }),
                    Err(err) => {
                        let fallback_id = canonical
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("dev-theme")
                            .to_owned();
                        last_error = Some(TemplateDiagnostic::new(
                            "theme.json",
                            "dev_theme_load_error",
                            err,
                        ));
                        Some(super::DevThemeOverlay {
                            root: canonical,
                            theme_id: fallback_id,
                        })
                    }
                },
                Err(err) => {
                    last_error = Some(TemplateDiagnostic::new(
                        dir.display().to_string(),
                        "dev_theme_dir_error",
                        err,
                    ));
                    None
                }
            },
            None => None,
        };

        let mut dev_plugins = Vec::with_capacity(plugin_dirs.len());
        let mut seen_ids = std::collections::BTreeSet::new();
        for dir in plugin_dirs {
            if let Ok(canonical) = super::service::validate_dev_root_dir(&dir) {
                match super::read_dev_plugin_package(&canonical, engine) {
                    Ok(snap) if seen_ids.insert(snap.manifest.id.clone()) => {
                        dev_plugins.push(super::DevPluginOverlay {
                            root: canonical,
                            plugin_id: snap.manifest.id,
                        });
                    }
                    Ok(_) => {}
                    Err(err) => {
                        let fallback_id = canonical
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("dev-plugin")
                            .to_owned();
                        if last_error.is_none() {
                            last_error = Some(TemplateDiagnostic::new(
                                "manifest.json",
                                "dev_plugin_load_error",
                                err,
                            ));
                        }
                        dev_plugins.push(super::DevPluginOverlay {
                            root: canonical,
                            plugin_id: fallback_id,
                        });
                    }
                }
            }
        }

        Self {
            dev_theme,
            dev_plugins,
            dev_enabled,
            recovery,
            last_fingerprints: std::sync::Mutex::new(std::collections::BTreeMap::new()),
            last_error: std::sync::Mutex::new(last_error),
        }
    }

    pub fn set_last_error(&self, err: Option<TemplateDiagnostic>) {
        *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = err;
    }

    pub fn last_error(&self) -> Option<TemplateDiagnostic> {
        self.last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn is_dev_enabled(&self) -> bool {
        self.dev_enabled || self.dev_theme.is_some() || !self.dev_plugins.is_empty()
    }
}
