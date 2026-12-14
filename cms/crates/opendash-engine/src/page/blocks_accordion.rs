//! Render typed category rows through the built-in shells. Generated rows never
//! enter the saved tree or the selectable node index.
use super::{
    blocks_leaf_actions::render_button,
    blocks_leaf_content::LeafOptionEnv,
    cache_types::BuilderDiagnostic,
    declarative_renderer::render_declarative_node,
    node_renderer::RenderEnv,
    render::escape_html,
    root_wrapper::{RootAttrs, apply_single_root_wrapper},
    slot_table::scan_child_nonce_in_shell,
};
use crate::{
    error::{ApiError, ApiResult},
    storage::{page::RegisteredBlockDef, public_content::TermBinding},
    template_sec::generate_children_nonce,
};
use opendash_core::{builder::BlockNode, field_schema::FieldType};
use serde_json::{Value, json};
use std::{borrow::Cow, collections::BTreeMap, sync::Arc};

fn group_token() -> ApiResult<String> {
    let nonce = generate_children_nonce().map_err(ApiError::bad_request)?;
    Ok(nonce[nonce.len() - 32..].to_owned())
}

// A part may be composed once and inserted several times, including nested
// insertions. Remap each native details group consistently on every insertion.
pub(super) fn instance_html(html: &str) -> ApiResult<Cow<'_, str>> {
    const PREFIX: &str = " name=\"od-acc-bound-";
    if !html.contains(PREFIX) {
        return Ok(Cow::Borrowed(html));
    }
    let mut seen = BTreeMap::new();
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some((head, tail)) = rest.split_once(PREFIX) {
        out.push_str(head);
        out.push_str(PREFIX);
        rest = tail;
        if let Some(token) = tail
            .get(..32)
            .filter(|id| id.bytes().all(|b| b.is_ascii_hexdigit()))
            && tail.as_bytes().get(32) == Some(&b'"')
        {
            if !seen.contains_key(token) {
                seen.insert(token, group_token()?);
            }
            out.push_str(&seen[token]);
            rest = &tail[32..];
        }
    }
    out.push_str(rest);
    Ok(Cow::Owned(out))
}

fn key<'a>(node: &'a BlockNode, k: &str) -> &'a str {
    node.props
        .get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

struct Question<'a> {
    title: &'a str,
    body: &'a str,
    cta: Option<&'a Value>,
}

fn rows<'a>(node: &BlockNode, data: &'a TermBinding) -> Result<Vec<Question<'a>>, &'static str> {
    if let Some(code) = data.issue {
        return Err(code);
    }
    let field = key(node, "field_key");
    let title = key(node, "title_key");
    let body = key(node, "body_key");
    let link = key(node, "link_key");
    let types = data.repeaters.get(field).ok_or("binding_schema")?;
    if types.get(title) != Some(&FieldType::Text)
        || !matches!(types.get(body), Some(FieldType::Textarea | FieldType::Text))
    {
        return Err("binding_schema");
    }
    let values = data
        .fields
        .get(field)
        .and_then(Value::as_array)
        .ok_or("binding_data")?;
    if values.is_empty() {
        return Err("binding_empty");
    }
    let mut items = Vec::new();
    for row in values {
        let text = |k: &str| {
            row.get(k)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        };
        if let (Some(title), Some(body)) = (text(title), text(body)) {
            let cta = row
                .get(link)
                .filter(|_| types.get(link) == Some(&FieldType::Link));
            items.push(Question { title, body, cta });
        }
    }
    if items.is_empty() {
        return Err("binding_data");
    }
    Ok(items)
}

fn source(env: &RenderEnv<'_>, node: &BlockNode) -> Option<Arc<TermBinding>> {
    if env.pattern_document {
        return None;
    }
    let entry = env.context?.template_data?.entry?;
    entry
        .terms
        .get(key(node, "taxonomy_key"))?
        .first()?
        .binding
        .clone()
}

fn shell(
    env: &mut RenderEnv<'_>,
    node: &BlockNode,
    def: &RegisteredBlockDef,
    parent: Option<&Value>,
    children: String,
) -> ApiResult<String> {
    let nonce = generate_children_nonce().map_err(ApiError::bad_request)?;
    let html = render_declarative_node(env, node, def, Some(&nonce), Some(&[]), parent)?
        .map_err(ApiError::bad_request)?;
    if !scan_child_nonce_in_shell(&html, &nonce).map_err(ApiError::bad_request)? {
        return Err(ApiError::bad_request("Accordion child slot is missing"));
    }
    env.slot_table.insert(nonce, children);
    Ok(html)
}

pub(super) fn render(
    env: &mut RenderEnv<'_>,
    node: &BlockNode,
    def: &RegisteredBlockDef,
    attrs: &RootAttrs<'_>,
    out: &mut String,
) -> ApiResult<()> {
    let data = source(env, node);
    let questions = match data
        .as_deref()
        .ok_or("binding_context")
        .and_then(|d| rows(node, d))
    {
        Ok(rows) => rows,
        Err(code) => {
            if env.is_preview {
                let mut diagnostic = BuilderDiagnostic::basic(node.id.clone(), code);
                diagnostic.file = Some(env.scope.to_owned());
                env.diagnostics.push(diagnostic);
                let placeholder = apply_single_root_wrapper(
                    &format!("<div data-od-binding-error=\"{code}\"></div>"),
                    attrs,
                    true,
                );
                env.budget
                    .charge_html_bytes(placeholder.len())
                    .map_err(ApiError::bad_request)?;
                out.push_str(&placeholder);
            }
            return Ok(());
        }
    };
    let Some(item_def) = env
        .state
        .declared_blocks
        .get("core/accordion-item")
        .cloned()
    else {
        return Ok(());
    };
    let props = def.schema.schema.apply_field_defaults(&node.props);
    let group = format!("bound-{}", group_token()?);
    let mut inner = String::new();
    if env.is_preview
        && let Some(term) = env
            .context
            .and_then(|ctx| ctx.template_data)
            .and_then(|td| td.entry)
            .and_then(|entry| entry.terms.get(key(node, "taxonomy_key")))
            .and_then(|terms| terms.first())
    {
        inner = format!(
            "<small data-od-binding-term>{}</small>",
            escape_html(&term.name)
        );
        env.budget
            .charge_html_bytes(inner.len())
            .map_err(ApiError::bad_request)?;
    }
    for (index, q) in questions.into_iter().enumerate() {
        let mut body = format!(
            "<p>{}</p>",
            escape_html(q.body)
                .replace("\r\n", "\n")
                .replace('\n', "<br>")
        );
        if let Some(cta) = q.cta
            && let Some(button) = env.state.declared_blocks.get("core/button")
        {
            let action = BlockNode {
                id: String::new(),
                block_id: "core/button".into(),
                props: BTreeMap::from([("cta".into(), cta.clone())]),
                meta: None,
                children: vec![],
            };
            body.push_str(&render_button(
                &action,
                &button.schema.schema.fields,
                LeafOptionEnv {
                    options: &env.state.options,
                    site_options: &env.state.site_options,
                },
                env.is_preview,
                env.budget,
            )?);
        }
        env.budget
            .charge_html_bytes(body.len())
            .map_err(ApiError::bad_request)?;
        let item = BlockNode {
            id: String::new(),
            block_id: "core/accordion-item".into(),
            props: BTreeMap::from([("title".into(), Value::String(q.title.to_owned()))]),
            meta: None,
            children: vec![],
        };
        let parent = json!({"parent_id":group,"parent_block_id":"core/accordion","index":index,"parent_props":props});
        inner.push_str(&shell(env, &item, &item_def, Some(&parent), body)?);
    }
    let raw = shell(env, node, def, None, inner)?;
    let wrapped = apply_single_root_wrapper(&raw, attrs, env.is_preview);
    env.budget
        .charge_html_bytes(wrapped.len().saturating_sub(raw.len()))
        .map_err(ApiError::bad_request)?;
    out.push_str(&wrapped);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_groups_are_isolated_per_insertion() {
        let first = " name=\"od-acc-bound-0123456789abcdef0123456789abcdef\"";
        let markup = format!("<details{first}></details><details{first}></details>");
        let a = instance_html(&markup).unwrap();
        let b = instance_html(&markup).unwrap();
        assert_ne!(a, b);
        let names: Vec<_> = a.split('"').collect();
        assert_eq!(names[1], names[3]);
        assert_eq!(markup.len(), a.len());
    }
    #[test]
    fn binding_uses_field_types_and_skips_bad_rows() {
        let mut source = TermBinding::default();
        source.repeaters.insert(
            "faq".into(),
            BTreeMap::from([
                ("title".into(), FieldType::Text),
                ("body".into(), FieldType::Textarea),
            ]),
        );
        source.fields.insert(
            "faq".into(),
            json!([{},{"title":" ","body":"skip"},{"title":"Q","body":"A","link":{"url":"bad"}}]),
        );
        let node:BlockNode=serde_json::from_value(json!({"id":"faq","block_id":"core/accordion","props":{"source":"term_repeater","field_key":"faq","title_key":"title","body_key":"body","link_key":"link"}})).unwrap();
        let items = rows(&node, &source).unwrap();
        assert_eq!(items.len(), 1);
        assert!(items[0].cta.is_none());
        assert_eq!(items[0].title, "Q");
        source
            .repeaters
            .get_mut("faq")
            .unwrap()
            .insert("title".into(), FieldType::Textarea);
        assert!(matches!(rows(&node, &source), Err("binding_schema")));
    }
}
