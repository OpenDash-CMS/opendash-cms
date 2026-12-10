use super::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TemplateLayoutPayload {
    template_layout_version: u8,
    region_key: Option<String>,
    document: BuilderDocument,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn payload_requires_version_and_preserves_legacy_only_for_retention() {
        let doc = BuilderDocument {
            schema_version: 1,
            blocks: vec![],
        };
        let raw = serde_json::to_string(&doc).unwrap();
        assert!(decode_layout_payload(&raw, Some("main")).is_err());
        assert!(decode_layout_for_retention(&raw).is_ok());
        let wrapped = encode_layout_payload(&doc, Some("main")).unwrap();
        assert_eq!(decode_layout_payload(&wrapped, Some("main")).unwrap(), doc);
        assert!(decode_layout_payload(&wrapped, None).is_err());
        assert!(decode_layout_payload(&wrapped.replace(":2", ":9"), Some("main")).is_err());
    }
}

pub(in crate::storage) fn layout_region(target: &TemplateCandidate) -> Option<&'static str> {
    (target.kind != TemplateCandidateKind::Part).then_some("main")
}
pub(in crate::storage) fn encode_layout_payload(
    document: &BuilderDocument,
    region_key: Option<&str>,
) -> ApiResult<String> {
    Ok(serde_json::to_string(&TemplateLayoutPayload {
        template_layout_version: 2,
        region_key: region_key.map(str::to_owned),
        document: document.clone(),
    })?)
}
fn normalize_core_nodes(nodes: &mut [opendash_core::builder::BlockNode]) {
    for node in nodes {
        let canonical = opendash_core::builder::canonical_legacy_block_id(&node.block_id);
        if canonical.starts_with("core/") {
            opendash_core::block_schema::normalize_legacy_block_props(canonical, &mut node.props);
        }
        normalize_core_nodes(&mut node.children);
    }
}

pub(in crate::storage) fn decode_layout_payload(
    raw: &str,
    expected_region: Option<&str>,
) -> ApiResult<BuilderDocument> {
    let mut value: TemplateLayoutPayload = serde_json::from_str(raw).map_err(|_| {
        ApiError::bad_request("Incompatible template layout payload; version 2 required.")
    })?;
    if value.template_layout_version != 2 || value.region_key.as_deref() != expected_region {
        return Err(ApiError::bad_request(
            "Incompatible template layout version or region.",
        ));
    }
    normalize_core_nodes(&mut value.document.blocks);
    value
        .document
        .to_json()
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(value.document)
}
/// Retention/restore may inspect an old raw AST without granting permission to
/// render it. Never call this from a template resolution path.
pub(crate) fn decode_layout_for_retention(raw: &str) -> ApiResult<BuilderDocument> {
    let value: serde_json::Value = serde_json::from_str(raw)?;
    let mut doc = if value.get("template_layout_version").is_some() {
        let envelope: TemplateLayoutPayload = serde_json::from_value(value)?;
        if envelope.template_layout_version != 2
            || !matches!(envelope.region_key.as_deref(), None | Some("main"))
        {
            return Err(ApiError::bad_request(
                "Invalid template layout preservation payload.",
            ));
        }
        envelope.document
    } else {
        BuilderDocument::from_json(raw.as_bytes())
            .map_err(|e| ApiError::bad_request(e.to_string()))?
    };
    normalize_core_nodes(&mut doc.blocks);
    doc.to_json()
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(doc)
}
