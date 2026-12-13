use crate::error::{ApiError, ApiResult};
use opendash_core::{
    builder::{
        BlockNode, BuilderDocument, PolicyIntent, PolicyViolation, check_node_policies,
        contains_policy, node_policy,
    },
    builder_blocks::{encode_comment_json, parse_blocks_to_builder_document},
};
use serde_json::Value;

fn violation(e: PolicyViolation) -> ApiError {
    let reason = e.reason;
    let json = serde_json::to_string(&e).expect("policy diagnostic");
    if reason == "policy" {
        ApiError::forbidden(json)
    } else {
        ApiError::unprocessable(json)
    }
}
fn ambiguous() -> ApiError {
    violation(PolicyViolation::new("", "body", "invalid_marker"))
}

pub(in crate::storage) fn guard(
    old: Option<&BuilderDocument>,
    new: Option<&BuilderDocument>,
    intent: PolicyIntent,
) -> ApiResult<Option<String>> {
    check_node_policies(old, new, intent).map_err(violation)
}

fn projection(body: &str) -> ApiResult<BuilderDocument> {
    let parsed = parse_blocks_to_builder_document(body).map_err(|_| ambiguous())?;
    if parsed.had_recovery || !parsed.diagnostics.is_empty() {
        return Err(ambiguous());
    }
    Ok(parsed.document)
}

pub(in crate::storage) fn guard_body(old: &str, new: &str, intent: PolicyIntent) -> ApiResult<()> {
    if old == new
        || ![old, new]
            .iter()
            .any(|s| s.contains("<!-- od:") && (s.contains("edit_policy") || s.contains("\\u")))
    {
        return Ok(());
    }
    let a = projection(old);
    let b = projection(new);
    if ![&a, &b]
        .iter()
        .any(|r| r.as_ref().is_ok_and(|d| contains_policy(&d.blocks)))
        && ![old, new].iter().any(|s| s.contains("edit_policy"))
    {
        return Ok(());
    }
    let a = a?;
    let b = b?;
    guard(
        (!old.is_empty() || intent != PolicyIntent::AdminCreate).then_some(&a),
        Some(&b),
        intent,
    )?;
    Ok(())
}

fn find<'a>(nodes: &'a [BlockNode], id: &str) -> Option<&'a BlockNode> {
    nodes.iter().find_map(|n| {
        if n.id == id {
            Some(n)
        } else {
            find(&n.children, id)
        }
    })
}

/// Only rewrite the selected header. Text, indentation, line endings, unknown
/// blocks and opening markers belonging to other nodes stay byte-identical.
fn patch_marker(raw: &str, node: &BlockNode) -> ApiResult<String> {
    let mut patch = None;
    for (pos, _) in raw.match_indices("<!-- od:") {
        let Some(len) = raw[pos..].find("-->") else {
            return Err(ambiguous());
        };
        let header = &raw[pos..pos + len];
        let Some(start) = header.find('{') else {
            return Err(ambiguous());
        };
        let Some(end) = header.rfind('}') else {
            return Err(ambiguous());
        };
        let mut payload: Value =
            serde_json::from_str(&header[start..=end]).map_err(|_| ambiguous())?;
        if payload["id"].as_str() != Some(node.id.as_str()) {
            continue;
        }
        if patch.is_some() {
            return Err(ambiguous());
        }
        match node_policy(node) {
            Some(policy) => payload["meta"]["edit_policy"] = serde_json::json!(policy),
            None => {
                if let Some(m) = payload["meta"].as_object_mut() {
                    m.remove("edit_policy");
                    if m.is_empty() {
                        payload.as_object_mut().unwrap().remove("meta");
                    }
                }
            }
        }
        let mut out = raw.to_string();
        out.replace_range(
            pos + start..=pos + end,
            &encode_comment_json(&payload).map_err(|_| ambiguous())?,
        );
        patch = Some(out);
    }
    patch.ok_or_else(ambiguous)
}

pub(super) fn checked_body(
    raw: &str,
    doc: &BuilderDocument,
    changed: Option<&str>,
) -> ApiResult<String> {
    if let Some(id) = changed {
        let node = find(&doc.blocks, id).ok_or_else(ambiguous)?;
        let result = patch_marker(raw, node)?;
        guard(
            Some(&projection(raw)?),
            Some(&projection(&result)?),
            PolicyIntent::AdminPolicyOnly,
        )?;
        return Ok(result);
    }
    let out = opendash_core::builder_blocks::serialize_builder_document_to_blocks(doc)
        .map_err(|err| ApiError::bad_request(err.to_string()))?;
    if contains_policy(&doc.blocks) {
        guard(Some(doc), Some(&projection(&out)?), PolicyIntent::Preserve)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_freeform_and_reject_truncated_markers() {
        let head = "before\r\n<!-- od:core/text ";
        let tail = " -->\r\nhello\r\n<!-- /od:core/text -->after";
        let source = format!(r#"{head}{{"id":"a","meta":{{"edit_policy":"locked"}}}}{tail}"#);
        let mut doc = projection(&source).unwrap();
        doc.blocks[1].meta = None;
        let updated = checked_body(&source, &doc, Some("a")).unwrap();
        assert_eq!(updated, format!(r#"{head}{{"id":"a"}}{tail}"#));
        for next in [
            updated,
            source.replace("hello", "bye"),
            source.replace("<!-- /od:core/text -->", ""),
            format!("<!-- od:broken -->{source}"),
        ] {
            assert!(guard_body(&source, &next, PolicyIntent::Preserve).is_err());
        }
    }
}
