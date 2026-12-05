use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineNode {
    pub id: String,
    pub block_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<OutlineNode>,
}

fn clamp_outline_text(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut s: String = trimmed.chars().take(120).collect();
    if trimmed.chars().count() > 120 {
        s.push('…');
    }
    Some(s)
}

fn str_prop<'a>(props: &'a BTreeMap<String, Value>, key: &str) -> Option<&'a str> {
    props
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn extract_node_summary(block_id: &str, props: &BTreeMap<String, Value>) -> Option<String> {
    match block_id {
        "core/button" => {
            if let Some(opt_lbl) = str_prop(props, "option_label") {
                return clamp_outline_text(opt_lbl);
            }
            if let Some(cta_lbl) = props
                .get("cta")
                .and_then(|v| v.get("label"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return clamp_outline_text(cta_lbl);
            }
            if let Some(lbl) = str_prop(props, "label") {
                return clamp_outline_text(lbl);
            }
            if let Some(opt_key) = str_prop(props, "option_key") {
                return clamp_outline_text(&format!("option:{opt_key}"));
            }
            None
        }
        "core/list" => {
            if str_prop(props, "query_mode") == Some("manual") {
                let count = props
                    .get("entry_ids")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                Some(format!("manual ({count} entries)"))
            } else {
                let tk = str_prop(props, "type_key").unwrap_or("post");
                let layout = str_prop(props, "layout").unwrap_or("grid");
                Some(format!("{tk} ({layout})"))
            }
        }
        "core/menu" => str_prop(props, "slot_key")
            .and_then(clamp_outline_text)
            .or_else(|| {
                props
                    .get("menu_id")
                    .and_then(Value::as_i64)
                    .map(|id| format!("menu #{id}"))
            }),
        "core/contact-form" => props
            .get("form_id")
            .and_then(Value::as_i64)
            .map(|id| format!("form #{id}")),
        "core/template-part" => str_prop(props, "part_key")
            .or_else(|| str_prop(props, "slug"))
            .or_else(|| str_prop(props, "area"))
            .and_then(clamp_outline_text),
        "core/text" => {
            let raw = str_prop(props, "content").or_else(|| str_prop(props, "text"))?;
            let plain = crate::richtext::strip_richtext_to_plain(raw);
            clamp_outline_text(&plain)
        }
        "core/badge" => str_prop(props, "text").and_then(clamp_outline_text),
        "core/testimonial" => {
            let quote = str_prop(props, "quote").and_then(clamp_outline_text);
            match (quote, str_prop(props, "author_name")) {
                (Some(q), Some(author)) => clamp_outline_text(&format!("{q} — {author}")),
                (Some(q), None) => Some(q),
                (None, Some(author)) => clamp_outline_text(author),
                (None, None) => None,
            }
        }
        _ => {
            for key in [
                "heading",
                "title",
                "text",
                "label",
                "subtitle",
                "content",
                "quote",
                "eyebrow",
            ] {
                if let Some(raw) = str_prop(props, key) {
                    return clamp_outline_text(raw);
                }
            }
            None
        }
    }
}

pub fn build_outline(doc: &BuilderDocument) -> Vec<OutlineNode> {
    fn map_nodes(nodes: &[BlockNode]) -> Vec<OutlineNode> {
        nodes
            .iter()
            .map(|n| OutlineNode {
                id: n.id.clone(),
                block_id: n.block_id.clone(),
                name: n.meta.as_ref().and_then(|m| m.name.clone()),
                summary: extract_node_summary(&n.block_id, &n.props),
                children: map_nodes(&n.children),
            })
            .collect()
    }
    map_nodes(&doc.blocks)
}

#[derive(Debug, Clone, Deserialize)]
pub struct PatternSlotOverride {
    pub pattern_index: usize,
    #[serde(default)]
    pub node_id: Option<String>,
    #[serde(default)]
    pub block_id: Option<String>,
    #[serde(default)]
    pub props: BTreeMap<String, Value>,
}

fn clone_with_fresh_ids(
    nodes: &[BlockNode],
    prefix: &str,
    counter: &mut usize,
    used: &mut HashSet<String>,
) -> Vec<BlockNode> {
    nodes
        .iter()
        .map(|n| {
            *counter += 1;
            let mut id = format!("{prefix}-{}", *counter);
            while used.contains(&id) {
                *counter += 1;
                id = format!("{prefix}-{}", *counter);
            }
            used.insert(id.clone());
            BlockNode {
                id,
                block_id: n.block_id.clone(),
                props: n.props.clone(),
                meta: n.meta.clone(),
                children: clone_with_fresh_ids(&n.children, prefix, counter, used),
            }
        })
        .collect()
}

fn apply_override_to_nodes(nodes: &mut [BlockNode], ov: &PatternSlotOverride) -> bool {
    for node in nodes {
        let id_match = ov.node_id.as_deref().is_none_or(|id| node.id == id);
        let block_match = ov.block_id.as_deref().is_none_or(|b| node.block_id == b);
        if id_match && block_match && (ov.node_id.is_some() || ov.block_id.is_some()) {
            for (k, v) in &ov.props {
                node.props.insert(k.clone(), v.clone());
            }
            return true;
        }
        if apply_override_to_nodes(&mut node.children, ov) {
            return true;
        }
    }
    false
}

pub fn compose_from_patterns(
    patterns: &[BuilderDocument],
    overrides: &[PatternSlotOverride],
) -> Result<BuilderDocument, BuilderError> {
    let mut doc = BuilderDocument::empty();
    let mut used = HashSet::new();
    for (p_idx, pattern) in patterns.iter().enumerate() {
        let mut counter = 0usize;
        let prefix = format!("b-p{p_idx}");
        let mut cloned = clone_with_fresh_ids(&pattern.blocks, &prefix, &mut counter, &mut used);
        for ov in overrides.iter().filter(|o| o.pattern_index == p_idx) {
            apply_override_to_nodes(&mut cloned, ov);
        }
        doc.blocks.extend(cloned);
    }
    check_document_bounds(&doc)?;
    Ok(doc)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum BlockPatchOp {
    UpdateProps {
        id: String,
        props: BTreeMap<String, Value>,
        #[serde(default)]
        replace: bool,
    },
    InsertBlock {
        #[serde(default)]
        parent_id: Option<String>,
        #[serde(default)]
        index: Option<usize>,
        block: BlockNode,
    },
    InsertPattern {
        #[serde(default)]
        parent_id: Option<String>,
        #[serde(default)]
        index: Option<usize>,
        blocks: Vec<BlockNode>,
    },
    MoveNode {
        id: String,
        #[serde(default)]
        new_parent_id: Option<String>,
        #[serde(default)]
        new_index: Option<usize>,
    },
    DuplicateNode {
        id: String,
    },
    DeleteNode {
        id: String,
    },
}

fn find_and_update_props(
    nodes: &mut [BlockNode],
    target_id: &str,
    props: &BTreeMap<String, Value>,
    replace: bool,
) -> bool {
    for node in nodes {
        if node.id == target_id {
            if replace {
                node.props = props.clone();
            } else {
                for (k, v) in props {
                    node.props.insert(k.clone(), v.clone());
                }
            }
            return true;
        }
        if find_and_update_props(&mut node.children, target_id, props, replace) {
            return true;
        }
    }
    false
}

fn is_valid_uuid_v4(id: &str) -> bool {
    let b = id.as_bytes();
    if b.len() != 36 {
        return false;
    }
    for (i, &ch) in b.iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if ch != b'-' {
                return false;
            }
        } else if !matches!(ch, b'0'..=b'9' | b'a'..=b'f') {
            return false;
        }
    }
    b[14] == b'4' && matches!(b[19], b'8' | b'9' | b'a' | b'b')
}

fn ensure_valid_node_ids(node: &mut BlockNode, seed: &mut u64) {
    if !is_valid_uuid_v4(&node.id) {
        *seed = seed.wrapping_add(1);
        let mut h: u64 = 0xcbf29ce484222325 ^ *seed;
        for byte in node.id.as_bytes().iter().chain(node.block_id.as_bytes()) {
            h ^= *byte as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        let b = h.to_be_bytes();
        let s = (*seed).to_be_bytes();
        node.id = format!(
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-4{:01x}{:02x}-{:01x}{:01x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            b[0],
            b[1],
            b[2],
            b[3],
            b[4],
            b[5],
            b[6] & 0x0f,
            b[7],
            0x8 | (s[0] & 0x03),
            s[1] & 0x0f,
            s[2],
            s[3],
            s[4],
            s[5],
            s[6],
            s[7],
            b[0] ^ s[7]
        );
    }
    for child in &mut node.children {
        ensure_valid_node_ids(child, seed);
    }
}

fn insert_into_parent(
    nodes: &mut Vec<BlockNode>,
    parent_id: Option<&str>,
    index: Option<usize>,
    mut new_blocks: Vec<BlockNode>,
) -> Result<(), BuilderError> {
    let mut seed = nodes.len() as u64 + 1;
    for b in &mut new_blocks {
        ensure_valid_node_ids(b, &mut seed);
    }
    match parent_id {
        None => {
            let pos = index.unwrap_or(nodes.len()).min(nodes.len());
            for (offset, b) in new_blocks.into_iter().enumerate() {
                nodes.insert(pos + offset, b);
            }
            Ok(())
        }
        Some(pid) => {
            for node in nodes.iter_mut() {
                if node.id == pid {
                    let pos = index
                        .unwrap_or(node.children.len())
                        .min(node.children.len());
                    for (offset, b) in new_blocks.into_iter().enumerate() {
                        node.children.insert(pos + offset, b);
                    }
                    return Ok(());
                }
                if insert_into_parent(&mut node.children, Some(pid), index, new_blocks.clone())
                    .is_ok()
                {
                    return Ok(());
                }
            }
            Err(BuilderError::Invalid("Parent block node not found"))
        }
    }
}

fn remove_node(nodes: &mut Vec<BlockNode>, target_id: &str) -> Option<BlockNode> {
    if let Some(pos) = nodes.iter().position(|n| n.id == target_id) {
        return Some(nodes.remove(pos));
    }
    for node in nodes.iter_mut() {
        if let Some(found) = remove_node(&mut node.children, target_id) {
            return Some(found);
        }
    }
    None
}

fn count_slot_blocks(nodes: &[BlockNode], block_id: &str) -> usize {
    nodes
        .iter()
        .map(|n| usize::from(n.block_id == block_id) + count_slot_blocks(&n.children, block_id))
        .sum()
}

fn contains_block_id(node: &BlockNode, block_id: &str) -> bool {
    node.block_id == block_id || node.children.iter().any(|c| contains_block_id(c, block_id))
}

fn check_document_bounds(doc: &BuilderDocument) -> Result<(), BuilderError> {
    let mut ids = HashSet::new();
    let mut count = 0usize;
    let mut max_depth = 0usize;
    doc.walk_blocks(|node, depth| {
        count += 1;
        max_depth = max_depth.max(depth);
        ids.insert(node.id.clone());
    });
    if count > MAX_BUILDER_NODES {
        return Err(BuilderError::Invalid("Builder exceeds 512 nodes"));
    }
    if max_depth > MAX_BUILDER_DEPTH {
        return Err(BuilderError::Invalid("Builder exceeds max depth of 8"));
    }
    if ids.len() != count {
        return Err(BuilderError::Invalid("Duplicate Builder node ID"));
    }
    doc.to_json()?;
    Ok(())
}

pub fn apply_block_patches(
    doc: &mut BuilderDocument,
    ops: &[BlockPatchOp],
) -> Result<(), BuilderError> {
    for op in ops {
        match op {
            BlockPatchOp::UpdateProps { id, props, replace } => {
                if !find_and_update_props(&mut doc.blocks, id, props, *replace) {
                    return Err(BuilderError::Invalid("Target block node not found"));
                }
            }
            BlockPatchOp::InsertBlock {
                parent_id,
                index,
                block,
            } => {
                insert_into_parent(
                    &mut doc.blocks,
                    parent_id.as_deref(),
                    *index,
                    vec![block.clone()],
                )?;
            }
            BlockPatchOp::InsertPattern {
                parent_id,
                index,
                blocks,
            } => {
                let mut used = HashSet::new();
                doc.walk_blocks(|n, _| {
                    used.insert(n.id.clone());
                });
                let mut counter = 0usize;
                let fresh = clone_with_fresh_ids(blocks, "b-ins", &mut counter, &mut used);
                insert_into_parent(&mut doc.blocks, parent_id.as_deref(), *index, fresh)?;
            }
            BlockPatchOp::MoveNode {
                id,
                new_parent_id,
                new_index,
            } => {
                let removed = remove_node(&mut doc.blocks, id)
                    .ok_or(BuilderError::Invalid("Target block node not found"))?;
                insert_into_parent(
                    &mut doc.blocks,
                    new_parent_id.as_deref(),
                    *new_index,
                    vec![removed],
                )?;
            }
            BlockPatchOp::DuplicateNode { id } => {
                let mut used = HashSet::new();
                doc.walk_blocks(|n, _| {
                    used.insert(n.id.clone());
                });
                fn find_clone(nodes: &[BlockNode], target_id: &str) -> Option<BlockNode> {
                    for n in nodes {
                        if n.id == target_id {
                            return Some(n.clone());
                        }
                        if let Some(found) = find_clone(&n.children, target_id) {
                            return Some(found);
                        }
                    }
                    None
                }
                let orig = find_clone(&doc.blocks, id)
                    .ok_or(BuilderError::Invalid("Target block node not found"))?;
                let mut counter = 0usize;
                let dup = clone_with_fresh_ids(&[orig], "b-dup", &mut counter, &mut used);
                insert_into_parent(&mut doc.blocks, None, None, dup)?;
            }
            BlockPatchOp::DeleteNode { id } => {
                let total_content_slot = count_slot_blocks(&doc.blocks, "core/content-slot");
                let total_entry_content = count_slot_blocks(&doc.blocks, "core/entry-content");
                let removed = remove_node(&mut doc.blocks, id)
                    .ok_or(BuilderError::Invalid("Target block node not found"))?;
                if (total_content_slot == 1 && contains_block_id(&removed, "core/content-slot"))
                    || (total_entry_content == 1
                        && contains_block_id(&removed, "core/entry-content"))
                {
                    return Err(BuilderError::Invalid(
                        "Cannot delete the last core/content-slot or core/entry-content block",
                    ));
                }
            }
        }
    }
    check_document_bounds(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_block(id: &str, block_id: &str, heading: &str) -> BlockNode {
        let mut props = BTreeMap::new();
        props.insert("heading".to_string(), json!(heading));
        BlockNode {
            id: id.to_string(),
            block_id: block_id.to_string(),
            props,
            meta: None,
            children: Vec::new(),
        }
    }

    #[test]
    fn outline_compose_and_patch_round_trip() {
        let pat = BuilderDocument {
            schema_version: 1,
            blocks: vec![sample_block("hero-1", "core/banner", "Old Heading")],
        };
        let mut doc = compose_from_patterns(
            &[pat],
            &[PatternSlotOverride {
                pattern_index: 0,
                node_id: None,
                block_id: Some("core/banner".into()),
                props: BTreeMap::from([("heading".into(), json!("New Bakery"))]),
            }],
        )
        .unwrap();
        let outline = build_outline(&doc);
        assert_eq!(outline.len(), 1);
        assert_eq!(outline[0].summary.as_deref(), Some("New Bakery"));

        let target_id = outline[0].id.clone();
        apply_block_patches(
            &mut doc,
            &[
                BlockPatchOp::UpdateProps {
                    id: target_id.clone(),
                    props: BTreeMap::from([("heading".into(), json!("Updated Bakery"))]),
                    replace: false,
                },
                BlockPatchOp::DuplicateNode { id: target_id },
            ],
        )
        .unwrap();
        assert_eq!(doc.blocks.len(), 2);
        assert_eq!(doc.blocks[0].props["heading"], json!("Updated Bakery"));
    }

    #[test]
    fn build_outline_summarizes_universal_core_blocks() {
        let mk = |id: &str, block_id: &str, props: Value| BlockNode {
            id: id.into(),
            block_id: block_id.into(),
            props: serde_json::from_value(props).unwrap(),
            meta: None,
            children: Vec::new(),
        };
        let doc = BuilderDocument {
            schema_version: 1,
            blocks: vec![
                mk("b1", "core/button", json!({ "link_source": "option", "option_key": "cta_url", "option_label": "Book Demo" })),
                mk("b2", "core/list", json!({ "query_mode": "manual", "entry_ids": [1, 2, 3] })),
                mk("b3", "core/menu", json!({ "slot_key": "primary" })),
                mk("b4", "core/contact-form", json!({ "form_id": 7 })),
                mk("b5", "core/template-part", json!({ "part_key": "header" })),
                mk("b6", "core/text", json!({ "content": "<p>Hello <strong>World</strong></p>" })),
                mk("b7", "core/badge", json!({ "text": "v2.0" })),
                mk("b8", "core/testimonial", json!({ "quote": "Fast CMS", "author_name": "Ada" })),
            ],
        };
        let outline = build_outline(&doc);
        assert_eq!(outline[0].summary.as_deref(), Some("Book Demo"));
        assert_eq!(outline[1].summary.as_deref(), Some("manual (3 entries)"));
        assert_eq!(outline[2].summary.as_deref(), Some("primary"));
        assert_eq!(outline[3].summary.as_deref(), Some("form #7"));
        assert_eq!(outline[4].summary.as_deref(), Some("header"));
        assert_eq!(outline[5].summary.as_deref(), Some("Hello World"));
        assert_eq!(outline[6].summary.as_deref(), Some("v2.0"));
        assert_eq!(outline[7].summary.as_deref(), Some("Fast CMS — Ada"));
    }
}
