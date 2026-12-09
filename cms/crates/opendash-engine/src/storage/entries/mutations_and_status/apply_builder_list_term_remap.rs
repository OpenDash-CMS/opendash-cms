use super::*;

fn remap_nodes(
    nodes: &mut [opendash_core::builder::BlockNode],
    remap: &BTreeMap<i64, i64>,
) -> bool {
    let mut changed = false;
    for node in nodes {
        if opendash_core::builder::canonical_legacy_block_id(&node.block_id) == "core/list" {
            let mut migrated_ids: Option<Vec<i64>> = None;
            if let Some(arr) = node
                .props
                .get("term_ids")
                .and_then(serde_json::Value::as_array)
            {
                let orig: Vec<i64> = arr
                    .iter()
                    .filter_map(|v| opendash_core::builder::parse_positive_i64_prop(Some(v)))
                    .collect();
                let mut next_ids = Vec::new();
                for old in &orig {
                    if let Some(next) = remap.get(old).copied()
                        && !next_ids.contains(&next)
                    {
                        next_ids.push(next);
                    }
                }
                if next_ids != orig {
                    changed = true;
                }
                migrated_ids = Some(next_ids);
            }
            if let Some(old) =
                opendash_core::builder::parse_positive_i64_prop(node.props.get("term_id"))
            {
                if let Some(next) = remap.get(&old).copied() {
                    let list = migrated_ids.get_or_insert_with(Vec::new);
                    if !list.contains(&next) {
                        list.push(next);
                    }
                }
                node.props.remove("term_id");
                changed = true;
            }
            if let Some(next_ids) = migrated_ids {
                if next_ids.is_empty() {
                    node.props.remove("term_ids");
                    node.props.remove("taxonomy_key");
                } else {
                    node.props
                        .insert("term_ids".to_owned(), serde_json::json!(next_ids));
                }
            }
            if node
                .props
                .get("include_descendants")
                .and_then(serde_json::Value::as_bool)
                == Some(true)
                && node
                    .props
                    .get("taxonomy_key")
                    .and_then(serde_json::Value::as_str)
                    .is_none_or(|s| s.trim().is_empty())
            {
                node.props.insert(
                    "include_descendants".to_owned(),
                    serde_json::Value::Bool(false),
                );
                changed = true;
            }
        }
        if remap_nodes(&mut node.children, remap) {
            changed = true;
        }
    }
    changed
}

pub(in crate::storage) fn apply_builder_list_term_remap(
    doc: &mut opendash_core::builder::BuilderDocument,
    remap: &BTreeMap<i64, i64>,
) -> bool {
    remap_nodes(&mut doc.blocks, remap)
}

pub(in crate::storage) async fn missing_or_stale(
    db: &SqlitePool,
    type_key: &str,
    id: i64,
) -> ApiResult<ApiError> {
    if get_entry(db, type_key, id).await?.is_some() {
        Ok(ApiError::precondition_failed(
            "Phiên bản nội dung đã thay đổi. Hãy tải lại trước khi lưu.",
        ))
    } else {
        Ok(ApiError::not_found("Không tìm thấy nội dung."))
    }
}
