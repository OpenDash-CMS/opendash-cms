use super::*;

#[derive(Debug, Clone)]
pub struct ValidatedBlockTemplate {
    pub block_id: String,
    pub source: String,
    pub base_env: std::sync::Arc<minijinja::Environment<'static>>,
}

#[derive(Debug, Default)]
pub struct BlockTemplateCache {
    pub(crate) inner: std::sync::RwLock<
        std::collections::BTreeMap<
            (u8, String, String, u64, bool, String),
            std::sync::Arc<ValidatedBlockTemplate>,
        >,
    >,
}

pub(crate) fn render_contact_form_html(
    node_id: &str,
    form: &crate::storage::contact::ContactFormRecord,
    submit_label: &str,
    select_placeholder: Option<&str>,
    is_preview: bool,
    l10n: &crate::content_render::CoreL10n,
) -> String {
    use opendash_core::contact::FormKind;
    let mut out = String::new();
    if is_preview {
        out.push_str(
            "<div class=\"builder-contact-form builder-contact-preview\"><fieldset disabled>",
        );
    } else {
        let nonce = crate::auth::generate_random_token();
        out.push_str(&format!(
            "<form class=\"builder-contact-form\" method=\"post\" action=\"/api/public/contact/{}\">",
            form.id
        ));
        out.push_str(&format!(
            "<input type=\"hidden\" name=\"form_version\" value=\"{}\">",
            form.version
        ));
        out.push_str(&format!(
            "<input type=\"hidden\" name=\"nonce\" value=\"{nonce}\">"
        ));
        out.push_str(&format!(
            "<div class=\"opendash-hp\" hidden><label>{}<input type=\"text\" name=\"honeypot\" tabindex=\"-1\" autocomplete=\"off\"></label></div>",
            l10n.select_empty
        ));
    }

    out.push_str("<div class=\"builder-contact-grid grid grid-cols-12 gap-4\">");
    for field in &form.schema.fields {
        let input_id = format!("cf_{}_{}", escape_html(node_id), escape_html(&field.key));
        let field_name = escape_html(&field.key);
        let label = escape_html(&field.label);
        let req_attr = if field.required { " required" } else { "" };
        let span_cls = match field.col_span {
            Some(n) if (1..=11).contains(&n) => format!("col-span-12 md:col-span-{n}"),
            _ => "col-span-12".to_owned(),
        };
        let ph_attr = field
            .placeholder
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|p| format!(" placeholder=\"{}\"", escape_html(p)))
            .unwrap_or_default();
        let def_str = field
            .default_value
            .as_deref()
            .filter(|s| !s.trim().is_empty());

        out.push_str(&format!(
            "<div class=\"builder-contact-field min-w-0 {span_cls}\">"
        ));
        match field.kind {
            FormKind::Checkbox => {
                let checked_attr = if def_str == Some("true") {
                    " checked"
                } else {
                    ""
                };
                out.push_str(&format!(
                    "<label for=\"{input_id}\"><input id=\"{input_id}\" type=\"checkbox\" name=\"{field_name}\" value=\"true\"{checked_attr}{req_attr}> {label}</label>"
                ));
            }
            FormKind::Textarea => {
                let def_body = def_str.map(escape_html).unwrap_or_default();
                out.push_str(&format!(
                    "<label for=\"{input_id}\">{label}</label><textarea id=\"{input_id}\" name=\"{field_name}\" maxlength=\"4000\"{ph_attr}{req_attr}>{def_body}</textarea>"
                ));
            }
            FormKind::Select => {
                out.push_str(&format!(
                    "<label for=\"{input_id}\">{label}</label><select id=\"{input_id}\" name=\"{field_name}\"{req_attr}>"
                ));
                let custom_ph = field
                    .placeholder
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let effective_ph = custom_ph
                    .or_else(|| select_placeholder.map(str::trim).filter(|s| !s.is_empty()));
                if effective_ph.is_some() || !field.required {
                    let opt_label = effective_ph
                        .map(escape_html)
                        .unwrap_or_else(|| escape_html(&l10n.select_placeholder));
                    let disabled_attr = if field.required { " disabled" } else { "" };
                    let selected_attr = if def_str.is_none() { " selected" } else { "" };
                    out.push_str(&format!(
                        "<option value=\"\"{disabled_attr}{selected_attr}>{opt_label}</option>"
                    ));
                }
                if let Some(options) = &field.options {
                    for opt in options {
                        let eopt = escape_html(opt);
                        let sel = if def_str == Some(opt.as_str()) {
                            " selected"
                        } else {
                            ""
                        };
                        out.push_str(&format!("<option value=\"{eopt}\"{sel}>{eopt}</option>"));
                    }
                }
                out.push_str("</select>");
            }
            FormKind::Email => {
                let val_attr = def_str
                    .map(|v| format!(" value=\"{}\"", escape_html(v)))
                    .unwrap_or_default();
                out.push_str(&format!(
                    "<label for=\"{input_id}\">{label}</label><input id=\"{input_id}\" type=\"email\" name=\"{field_name}\" maxlength=\"254\"{ph_attr}{val_attr}{req_attr}>"
                ));
            }
            FormKind::Text => {
                let val_attr = def_str
                    .map(|v| format!(" value=\"{}\"", escape_html(v)))
                    .unwrap_or_default();
                out.push_str(&format!(
                    "<label for=\"{input_id}\">{label}</label><input id=\"{input_id}\" type=\"text\" name=\"{field_name}\" maxlength=\"254\"{ph_attr}{val_attr}{req_attr}>"
                ));
            }
        }
        out.push_str("</div>");
    }
    out.push_str("</div>");

    let btn_label = escape_html(submit_label.trim());
    if is_preview {
        out.push_str(&format!(
            "<button type=\"button\" disabled>{btn_label}</button></fieldset></div>"
        ));
    } else {
        out.push_str(&format!(
            "<button type=\"submit\">{btn_label}</button></form>"
        ));
    }
    out
}
