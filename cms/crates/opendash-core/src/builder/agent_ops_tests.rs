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
            mk(
                "b1",
                "core/button",
                json!({ "link_source": "option", "option_key": "cta_url", "option_label": "Book Demo" }),
            ),
            mk(
                "b2",
                "core/list",
                json!({ "query_mode": "manual", "include_ids": [1, 2, 3] }),
            ),
            mk("b3", "core/menu", json!({ "slot_key": "primary" })),
            mk("b4", "core/contact-form", json!({ "form_id": 7 })),
            mk("b5", "core/template-part", json!({ "part_key": "header" })),
            mk(
                "b6",
                "core/text",
                json!({ "content": "<p>Hello <strong>World</strong></p>" }),
            ),
            mk("b7", "core/badge", json!({ "text": "v2.0" })),
            mk(
                "b8",
                "core/testimonial",
                json!({ "quote": "Fast CMS", "author_name": "Ada" }),
            ),
            mk(
                "b9",
                "core/pricing-card",
                json!({ "name": "Pro", "price": "$29" }),
            ),
            mk(
                "b10",
                "core/spec-list",
                json!({ "variant": "menu", "items": [{ "label": "Espresso" }] }),
            ),
            mk(
                "b11",
                "core/toc",
                json!({ "title": "Contents", "max_level": "h2" }),
            ),
            mk("b12", "core/embed", json!({ "title": "Product Tour" })),
            mk("b13", "core/countdown", json!({ "label": "Release Day" })),
            mk(
                "b14",
                "core/contact-form",
                json!({ "form_slug": "support-desk" }),
            ),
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
    assert_eq!(outline[8].summary.as_deref(), Some("Pro ($29)"));
    assert_eq!(outline[9].summary.as_deref(), Some("menu (1 items)"));
    assert_eq!(outline[10].summary.as_deref(), Some("Contents (max h2)"));
    assert_eq!(outline[11].summary.as_deref(), Some("Product Tour"));
    assert_eq!(outline[12].summary.as_deref(), Some("Release Day"));
    assert_eq!(outline[13].summary.as_deref(), Some("support-desk"));
}
