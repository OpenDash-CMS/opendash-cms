//! A single immutable policy snapshot per public request. Only the hero budget is consumed.
use crate::storage::settings::media_performance::{Images, Videos};
use opendash_core::{
    builder::{BlockNode, BuilderDocument},
    media::{
        ResponsivePictureInput,
        loading::{Delivery, excluded},
    },
};
use std::cell::{Cell, RefCell};
#[derive(Default)]
pub struct Context {
    images: std::cell::OnceCell<Option<Images>>,
    videos: std::cell::OnceCell<Option<Videos>>,
    pub taken: Cell<bool>,
    pub reserved: Cell<bool>,
    pub candidate: RefCell<String>,
    pub first: RefCell<String>,
}
tokio::task_local! {pub static POLICY:Context;}
pub fn images(preview: bool) -> Option<Images> {
    if preview {
        return None;
    }
    POLICY
        .try_with(|c| c.images.get().cloned().flatten())
        .ok()
        .flatten()
}
pub fn videos(preview: bool) -> Option<Videos> {
    if preview {
        return None;
    }
    POLICY
        .try_with(|c| c.videos.get().cloned().flatten())
        .ok()
        .flatten()
}
pub fn skip(node: &BlockNode, list: &[String], tag: &str, classes: &str) -> bool {
    let meta = node.meta.as_ref();
    excluded(
        list,
        tag,
        meta.and_then(|m| m.html_id.as_deref()).unwrap_or(""),
        classes,
    ) || excluded(
        list,
        tag,
        "",
        meta.and_then(|m| m.class_name.as_deref()).unwrap_or(""),
    )
}
pub fn plan(doc: &BuilderDocument, pattern: bool) {
    let _ = POLICY.try_with(|c| {
        c.candidate.borrow_mut().clear();
        c.first.borrow_mut().clear();
        if pattern || c.images.get().is_none_or(Option::is_none) {
            return;
        }
        let mut stack: Vec<_> = doc
            .blocks
            .iter()
            .enumerate()
            .rev()
            .map(|(i, n)| (n, i == 0))
            .collect();
        while let Some((n, first)) = stack.pop() {
            if n.meta
                .as_ref()
                .and_then(|m| m.visibility.as_ref())
                .is_some_and(|v| !v.is_empty())
            {
                continue;
            }
            if matches!(
                n.block_id.as_str(),
                "core/template-part"
                    | "core/popup"
                    | "core/archive-loop"
                    | "core/loop-item"
                    | "core/menu"
                    | "core/site-brand"
            ) || matches!(
                n.props.get("tag").and_then(|v| v.as_str()),
                Some("header" | "footer" | "nav")
            ) {
                continue;
            }
            if first && c.first.borrow().is_empty() {
                c.first.replace(n.id.clone());
            }
            if n.block_id == "core/image" || n.block_id == "core/entry-featured-image" {
                if n.props.get("fetchpriority").and_then(|v| v.as_str()) == Some("high") {
                    c.reserved.set(true)
                }
                if first && c.candidate.borrow().is_empty() {
                    c.candidate.replace(n.id.clone());
                }
            }
            stack.extend(n.children.iter().enumerate().rev().map(|(i, x)| {
                (
                    x,
                    first
                        && (i == 0
                            || !matches!(
                                n.block_id.as_str(),
                                "core/slider" | "core/tabs" | "core/carousel"
                            )),
                )
            }));
        }
    });
}
pub fn first(node: &BlockNode) -> bool {
    POLICY
        .try_with(|c| *c.first.borrow() == node.id)
        .unwrap_or(true)
}
pub fn apply(
    input: &mut ResponsivePictureInput<'_>,
    preview: bool,
    node: Option<&BlockNode>,
    deferred: bool,
) -> Delivery {
    let Some(p) = images(preview) else {
        return Delivery::default();
    };
    let hero = !deferred
        && node.is_some_and(|n| {
            POLICY
                .try_with(|c| *c.candidate.borrow() == n.id && !c.taken.replace(true))
                .unwrap_or(false)
        });
    let mut result = Delivery {
        hero,
        ..Default::default()
    };
    if excluded(&p.exclude, "img", "", input.class)
        || node.is_some_and(|n| skip(n, &p.exclude, "img", "od-image"))
    {
        result.excluded = true;
        return result;
    }
    if !p.responsive {
        input.fallback_srcset = None;
    }
    if !p.responsive || !p.webp {
        input.webp_srcset = None;
    }
    if !p.dimensions {
        input.width = None;
        input.height = None
    }
    let prop = |k: &str| node.and_then(|n| n.props.get(k)).and_then(|v| v.as_str());
    let high = hero && p.hero && !POLICY.try_with(|c| c.reserved.get()).unwrap_or(true);
    match prop("loading") {
        Some("lazy") => {
            input.loading = "lazy";
            result.explicit = true
        }
        Some("eager") => {
            input.loading = "eager";
            result.explicit = true
        }
        _ if high || prop("fetchpriority") == Some("high") => input.loading = "eager",
        _ if hero || (!p.lazy && input.loading == "lazy") => result.omit_loading = true,
        _ if deferred => input.loading = "lazy",
        _ => (),
    }
    input.fetchpriority = match prop("fetchpriority") {
        Some("high") if input.loading != "lazy" => "high",
        Some("low") => "low",
        _ if high && input.loading != "lazy" => "high",
        _ if deferred && p.lazy => "low",
        _ => "",
    };
    result
}
pub fn picture(
    mut input: ResponsivePictureInput<'_>,
    preview: bool,
    node: Option<&BlockNode>,
    deferred: bool,
) -> Option<String> {
    let attributes = apply(&mut input, preview, node, deferred);
    opendash_core::media::render_picture_with_delivery(&input, preview, attributes)
}

pub fn video_attrs(
    node: Option<&BlockNode>,
    classes: &str,
    preview: bool,
    budget: &mut crate::template_sec::RenderBudget,
) -> Option<&'static str> {
    let p = videos(preview)?;
    if excluded(&p.exclude, "video", "", classes)
        || node.is_some_and(|n| skip(n, &p.exclude, "video", "od-video"))
    {
        return None;
    }
    Some(
        if matches!(
            p.preload,
            crate::storage::settings::media_performance::Preload::None
        ) {
            "preload=\"none\""
        } else if p.video {
            budget.needs_blocks_js = true;
            "loading=\"lazy\" preload=\"none\" data-od-near=\"1\""
        } else {
            "preload=\"metadata\""
        },
    )
}

pub async fn ensure(db: &sqlx::SqlitePool, preview: bool) {
    if preview
        || !POLICY
            .try_with(|c| c.images.get().is_none())
            .unwrap_or(false)
    {
        return;
    }
    let (i, v) = crate::storage::settings::media_performance::snapshot(db).await;
    if i.is_none() || v.is_none() {
        crate::page_cache::audit::reject();
    }
    POLICY.with(|c| {
        let _ = c.images.set(i);
        let _ = c.videos.set(v);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::settings::media_performance::Settings;
    #[tokio::test]
    async fn public_budget_does_not_cross_requests() {
        let doc:BuilderDocument=serde_json::from_value(serde_json::json!({"schema_version":1,"blocks":[{"id":"hero","block_id":"core/image","props":{}}]})).unwrap();
        for _ in 0..2 {
            POLICY
                .scope(Context::default(), async {
                    let Settings::Images(p) = Settings::defaults("images").unwrap() else {
                        unreachable!()
                    };
                    POLICY.with(|c| c.images.set(Some(p)).unwrap());
                    plan(&doc, false);
                    assert!(images(true).is_none());
                    let mut input = ResponsivePictureInput {
                        url: "",
                        width: None,
                        height: None,
                        webp_srcset: None,
                        fallback_srcset: None,
                        sizes: "100vw",
                        class: "",
                        picture_class: "",
                        alt: "",
                        loading: "lazy",
                        decoding: "async",
                        fetchpriority: "",
                    };
                    assert!(apply(&mut input, false, Some(&doc.blocks[0]), false).hero);
                    assert_eq!((input.loading, input.fetchpriority), ("eager", "high"));
                    assert!(!apply(&mut input, false, Some(&doc.blocks[0]), false).hero);
                })
                .await;
            assert!(images(false).is_none());
        }
    }
    #[test]
    fn exclude_normalizes_only_simple_tokens() {
        let mut s = Settings::defaults("images").unwrap();
        let Settings::Images(ref mut p) = s else {
            unreachable!()
        };
        p.exclude = vec![" .cover ".into(), ".cover".into(), "#post".into()];
        s.validate("images").unwrap();
        let Settings::Images(ref mut p) = s else {
            unreachable!()
        };
        assert_eq!(p.exclude.len(), 2);
        assert!(excluded(&p.exclude, "img", "", "item cover"));
        assert!(!excluded(&p.exclude, "img", "", "cover-more"));
        p.exclude.push("a img".into());
        assert!(s.validate("images").is_err());
    }
}
