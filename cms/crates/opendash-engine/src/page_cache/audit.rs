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
fn allowed(node: &BlockNode, index: bool) -> bool {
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
        | "core/list"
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
        "core/archive-loop" | "core/archive-pagination" | "core/loop-item" => index,
        _ => false,
    };
    known && node.children.iter().all(|n| allowed(n, index))
}
pub(crate) fn inspect(document: &BuilderDocument) {
    let _ = AUDIT.try_with(|a| {
        let mut audit = a.get();
        if audit.active && !audit.rejected {
            audit.seen = true;
            audit.rejected = !document.blocks.iter().all(|n| allowed(n, audit.index));
            a.set(audit);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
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
