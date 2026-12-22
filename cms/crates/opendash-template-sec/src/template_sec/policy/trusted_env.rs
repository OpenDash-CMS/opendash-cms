use super::*;
use minijinja::{Error, ErrorKind};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

fn escape_json_for_script_and_single_attr(raw_json: &str) -> String {
    let mut out = String::with_capacity(raw_json.len());
    let mut prev_lt = false;
    for ch in raw_json.chars() {
        match ch {
            '<' => {
                out.push_str("\\u003c");
                prev_lt = true;
            }
            '>' => {
                out.push_str("\\u003e");
                prev_lt = false;
            }
            '&' => {
                out.push_str("\\u0026");
                prev_lt = false;
            }
            '\'' => {
                out.push_str("\\u0027");
                prev_lt = false;
            }
            '/' if prev_lt => {
                out.push_str("\\/");
                prev_lt = false;
            }
            other => {
                out.push(other);
                prev_lt = false;
            }
        }
    }
    out
}

fn minijinja_value_to_json(val: &Value) -> serde_json::Value {
    use minijinja::value::ValueKind;
    match val.kind() {
        ValueKind::Undefined | ValueKind::None => serde_json::Value::Null,
        ValueKind::Bool => serde_json::Value::Bool(val.is_true()),
        ValueKind::Number => {
            if let Some(i) = val.as_i64() {
                serde_json::Value::Number(i.into())
            } else if let Ok(f) = f64::try_from(val.clone())
                && let Some(n) = serde_json::Number::from_f64(f)
            {
                serde_json::Value::Number(n)
            } else {
                serde_json::Value::Null
            }
        }
        ValueKind::String => serde_json::Value::String(val.as_str().unwrap_or_default().to_owned()),
        ValueKind::Bytes => serde_json::Value::String(
            String::from_utf8_lossy(val.as_bytes().unwrap_or_default()).into_owned(),
        ),
        ValueKind::Seq | ValueKind::Iterable => {
            let items = val
                .try_iter()
                .map(|it| it.map(|v| minijinja_value_to_json(&v)).collect())
                .unwrap_or_default();
            serde_json::Value::Array(items)
        }
        ValueKind::Map => {
            let mut map = serde_json::Map::new();
            if let Ok(iter) = val.try_iter() {
                for k in iter {
                    if let Ok(v) = val.get_item(&k) {
                        map.insert(k.to_string(), minijinja_value_to_json(&v));
                    }
                }
            }
            serde_json::Value::Object(map)
        }
        _ => serde_json::Value::String(val.to_string()),
    }
}

fn filter_tojson(value: Value) -> Result<Value, Error> {
    let json_val = minijinja_value_to_json(&value);
    let raw = serde_json::to_string(&json_val)
        .map_err(|e| Error::new(ErrorKind::InvalidOperation, format!("tojson error: {e}")))?;
    Ok(Value::from_safe_string(
        escape_json_for_script_and_single_attr(&raw),
    ))
}

fn filter_tojson_attr(value: Value) -> Result<String, Error> {
    let json_val = minijinja_value_to_json(&value);
    let raw = serde_json::to_string(&json_val).map_err(|e| {
        Error::new(
            ErrorKind::InvalidOperation,
            format!("tojson_attr error: {e}"),
        )
    })?;
    Ok(escape_json_for_script_and_single_attr(&raw))
}

fn filter_urlencode(value: Value) -> String {
    let s = value.to_string();
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn filter_striptags(value: Value) -> String {
    let s = value.to_string();
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn filter_wordcount(value: Value) -> usize {
    value.to_string().split_whitespace().count()
}

fn filter_slugify(value: Value) -> String {
    let raw = value.to_string();
    let mut out = String::with_capacity(raw.len());
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                if lc.is_ascii_alphanumeric() {
                    out.push(lc);
                    prev_dash = false;
                }
            }
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    if out.ends_with('-') {
        out.pop();
    }
    out
}

fn filter_nl2br(value: Value) -> Value {
    let raw = value.to_string();
    let escaped = raw
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;");
    let normalized = escaped.replace("\r\n", "\n").replace('\r', "\n");
    Value::from_safe_string(normalized.replace('\n', "<br>\n"))
}

fn filter_sum(value: Value) -> Result<Value, Error> {
    let iter = value.try_iter()?;
    let mut int_acc: i64 = 0;
    let mut float_acc: f64 = 0.0;
    let mut is_float = false;
    for item in iter {
        if let Some(f) = item.as_i64() {
            if is_float {
                float_acc += f as f64;
            } else {
                int_acc = int_acc.saturating_add(f);
            }
        } else if let Ok(f) = f64::try_from(item) {
            if !is_float {
                is_float = true;
                float_acc = int_acc as f64;
            }
            float_acc += f;
        }
    }
    Ok(if is_float {
        Value::from(float_acc)
    } else {
        Value::from(int_acc)
    })
}

fn filter_cycler(items: Vec<Value>) -> Result<Value, Error> {
    if items.is_empty() {
        return Err(Error::new(
            ErrorKind::InvalidOperation,
            "cycler requires at least one item",
        ));
    }
    let idx = Arc::new(Mutex::new(0_usize));
    let items_arc = Arc::new(items);
    Ok(Value::from_function(move || -> Value {
        let mut guard = idx.lock().unwrap_or_else(|e| e.into_inner());
        let val = items_arc[*guard % items_arc.len()].clone();
        *guard = (*guard + 1) % items_arc.len();
        val
    }))
}

pub fn trusted_environment_core() -> Environment<'static> {
    trusted_environment_base(true)
}

pub(super) fn trusted_environment_base(include_safe_filter: bool) -> Environment<'static> {
    let mut env = restricted_environment_core();
    env.set_undefined_behavior(UndefinedBehavior::Chainable);
    env.add_filter("tojson", filter_tojson);
    env.add_filter("tojson_attr", filter_tojson_attr);
    env.add_filter("split", minijinja::filters::split);
    env.add_filter("slice", minijinja::filters::slice);
    env.add_filter("urlencode", filter_urlencode);
    env.add_filter("striptags", filter_striptags);
    if include_safe_filter {
        env.add_filter("safe", minijinja::filters::safe);
    }
    env.add_filter("dictsort", minijinja::filters::dictsort);
    env.add_filter("groupby", minijinja::filters::groupby);
    env.add_filter("sum", filter_sum);
    env.add_filter("min", minijinja::filters::min);
    env.add_filter("max", minijinja::filters::max);
    env.add_filter("items", minijinja::filters::items);
    env.add_filter("indent", minijinja::filters::indent);
    env.add_filter("wordcount", filter_wordcount);
    env.add_filter("select", minijinja::filters::select);
    env.add_filter("reject", minijinja::filters::reject);
    env.add_filter("pprint", minijinja::filters::pprint);
    env.add_filter("slugify", filter_slugify);
    env.add_filter("nl2br", filter_nl2br);
    env.add_function("dict", minijinja::functions::dict);
    env.add_function("range", minijinja::functions::range);
    env.add_function("namespace", minijinja::functions::namespace);
    env.add_function("cycler", filter_cycler);
    env
}

pub fn trusted_environment_with_config(cfg: &RenderFormattingConfig) -> Environment<'static> {
    let mut env = trusted_environment_core();
    install_dynamic_formatting_handlers(&mut env, cfg);
    env
}

pub fn install_trusted_loader(env: &mut Environment<'_>, files: BTreeMap<String, String>) {
    env.set_loader(move |name| Ok(files.get(name).cloned()));
}

pub fn render_trusted_template_with_config(
    name: &str,
    source: &str,
    context: Value,
    fmt_cfg: &RenderFormattingConfig,
) -> Result<String, &'static str> {
    if source.len() > MAX_RENDERED_HTML_BYTES {
        return Err("Template vượt quá giới hạn 8 MiB.");
    }
    let mut env = trusted_environment_with_config(fmt_cfg);
    env.add_template(name, source)
        .map_err(|_| "Không thể biên dịch template.")?;
    let tpl = env
        .get_template(name)
        .map_err(|_| "Không tìm thấy template đã biên dịch.")?;
    let rendered = tpl
        .render(context)
        .map_err(|_| "Lỗi thực thi template (fuel/recursion/strict undefined).")?;
    if rendered.len() > MAX_RENDERED_HTML_BYTES {
        return Err("HTML render vượt quá giới hạn 8 MiB.");
    }
    Ok(rendered)
}

pub fn render_trusted_template_with_images_and_config(
    name: &str,
    source: &str,
    context: Value,
    fmt_cfg: &RenderFormattingConfig,
) -> Result<String, &'static str> {
    if source.len() > MAX_RENDERED_HTML_BYTES {
        return Err("Template vượt quá giới hạn 8 MiB.");
    }
    let mut env = trusted_environment_with_config(fmt_cfg);
    let existing = ImageNonceTable::default();
    let local_images = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let overflowed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    install_image_function(&mut env, &existing, &local_images, 0, &overflowed);
    env.add_template(name, source)
        .map_err(|_| "Không thể biên dịch template.")?;
    let tpl = env
        .get_template(name)
        .map_err(|_| "Không tìm thấy template đã biên dịch.")?;
    let rendered = tpl.render(context).map_err(|_| {
        if overflowed.load(std::sync::atomic::Ordering::Relaxed) {
            return "HTML render vượt quá giới hạn 8 MiB.";
        }
        "Lỗi thực thi template (fuel/recursion/strict undefined)."
    })?;
    if rendered.len() > MAX_RENDERED_HTML_BYTES {
        return Err("HTML render vượt quá giới hạn 8 MiB.");
    }
    let image_nonces = ImageNonceTable {
        policy: None,
        entries: local_images
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone(),
    };
    image_nonces.substitute_into_document(rendered)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trusted_env_supports_tojson_lenient_macros_and_extends() {
        let mut env = trusted_environment_core();
        let files = BTreeMap::from([
            (
                "layouts/base.html".to_string(),
                "<html>{% block body %}{% endblock %}</html>".to_string(),
            ),
            (
                "macros/ui.html".to_string(),
                "{% macro badge(t) %}<span>{{ t }}</span>{% endmacro %}".to_string(),
            ),
            (
                "page.html".to_string(),
                r#"{% extends "layouts/base.html" %}{% from "macros/ui.html" import badge %}{% block body %}{{ badge("Hi") }}<script>const d = {{ data | tojson }};</script><div data-p="{{ data | tojson_attr }}">{{ missing_var }}</div>{% endblock %}"#
                    .to_string(),
            ),
        ]);
        install_trusted_loader(&mut env, files);
        let ctx = minijinja::context! { data => json_to_safe_value(&serde_json::json!({"x": "</script>'&\""})) };
        let rendered = env.get_template("page.html").unwrap().render(ctx).unwrap();
        assert!(rendered.contains("<span>Hi</span>"));
        assert!(rendered.contains(r#"const d = {"x":"\u003c\/script\u003e\u0027\u0026\""};"#));
        assert!(rendered.contains("data-p=\"{&quot;x&quot;:"));
        assert!(rendered.contains("></div>"));
    }
}
