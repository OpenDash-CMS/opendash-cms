//! One audit per HTTP future, shared by every nested render on that future.
//! A missing scope or a render without an inspected document cannot opt in.
use opendash_core::builder::{BlockNode, BuilderDocument};
use std::cell::Cell;
#[derive(Clone, Copy, Default)]
struct Audit {
    active: bool,
    index: bool,
    seen: bool,
    rejected: bool,
}
tokio::task_local! {static AUDIT: Cell<Audit>;}
pub async fn scope<T>(future: impl Future<Output = T>) -> T {
    AUDIT.scope(Cell::default(), future).await
}
pub fn start(index: bool) {
    let _ = AUDIT.try_with(|a| {
        a.set(Audit {
            active: true,
            index,
            ..a.get()
        })
    });
}
pub fn reject() {
    let _ = AUDIT.try_with(|a| {
        a.set(Audit {
            rejected: true,
            ..a.get()
        })
    });
}
pub fn accepted() -> bool {
    AUDIT
        .try_with(|a| {
            let value = a.get();
            value.active && value.seen && !value.rejected
        })
        .unwrap_or(false)
}
fn allowed(node: &BlockNode, index: bool, in_loop: bool) -> bool {
    let known = match node.block_id.as_str() {
        "core/section"
        | "core/row"
        | "core/column"
        | "core/stack"
        | "core/card"
        | "core/divider"
        | "core/badge"
        | "core/button"
        | "core/heading"
        | "core/text"
        | "core/template-part"
        | "core/entry-content"
        | "core/site-brand"
        | "core/menu"
        | "core/breadcrumbs"
        | "core/language-switcher"
        | "core/social-share"
        | "core/toc"
        | "core/entry-title"
        | "core/entry-excerpt"
        | "core/entry-featured-image"
        | "core/entry-terms"
        | "core/entry-nav"
        | "core/entry-related" => true,
        "core/entry-meta" => node
            .props
            .get("date_format")
            .is_none_or(|d| d == "site_default" || d == "absolute"),
        "core/archive-loop" | "core/archive-pagination" => index,
        "core/loop-item" => in_loop,
        "core/list" => {
            index
                && node.props.get("type_key").is_none_or(|v| v == "post")
                && node
                    .props
                    .get("sort")
                    .is_some_and(|v| v == "published_at_desc")
                && node.props.get("query_mode").is_some_and(|v| v == "dynamic")
        }
        _ => false,
    };
    // Starter single-post renders a loop item inside entry-related as well.
    let children_are_items = matches!(
        node.block_id.as_str(),
        "core/list" | "core/archive-loop" | "core/entry-related"
    );
    known
        && node
            .children
            .iter()
            .all(|n| allowed(n, index, children_are_items))
}
pub(crate) fn inspect(document: &BuilderDocument) {
    let _ = AUDIT.try_with(|a| {
        let mut audit = a.get();
        if audit.active && !audit.rejected {
            audit.seen = true;
            audit.rejected = !document
                .blocks
                .iter()
                .all(|n| allowed(n, audit.index, false));
            a.set(audit);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loops_require_a_deterministic_parent() {
        let mut node:BlockNode=serde_json::from_value(serde_json::json!({"id":"related","block_id":"core/entry-related","children":[{"id":"item","block_id":"core/loop-item"}]})).unwrap();
        assert!(allowed(&node, false, false));
        assert!(!allowed(&node.children[0], true, false));
        node.block_id = "core/list".into();
        node.props.insert("query_mode".into(), "dynamic".into());
        node.props.insert("sort".into(), "random".into());
        assert!(!allowed(&node, true, false));
        node.props.insert("sort".into(), "published_at_desc".into());
        assert!(allowed(&node, true, false));
    }

    #[tokio::test]
    async fn nested_dynamic_blocks_permanently_disqualify_only_this_request() {
        let mut doc = BuilderDocument::empty();
        let mut node: BlockNode = serde_json::from_value(serde_json::json!({
            "id":"frame","block_id":"core/section","children":[
              {"id":"body","block_id":"core/text"}
            ]
        }))
        .unwrap();
        doc.blocks.push(node.clone());
        scope(async {
            start(false);
            assert!(!accepted());
            inspect(&doc);
            assert!(accepted());
            node.children[0].block_id = "core/contact-form".into();
            doc.blocks.push(node);
            inspect(&doc);
            doc.blocks.pop();
            inspect(&doc);
            assert!(!accepted());
        })
        .await;
        assert!(!accepted());
        scope(async {
            start(true);
            inspect(&doc);
            assert!(accepted());
        })
        .await;
    }
}
