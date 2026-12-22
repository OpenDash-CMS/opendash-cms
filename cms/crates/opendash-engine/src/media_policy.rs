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
    smart: Cell<bool>,
    archive: Cell<Option<i64>>,
    poster: Cell<bool>,
    below: RefCell<Vec<String>>,
    revision: Cell<Option<i64>>,
    pub taken: Cell<bool>,
    pub reserved: Cell<bool>,
    pub candidate: RefCell<String>,
    pub first: RefCell<String>,
}
tokio::task_local! {pub static POLICY:Context;}
tokio::task_local! {
    pub static STARTER_INDEX: bool;
    pub(crate) static FEATURED_PART: bool;
    static FEATURED_ENTRY: i64;
}

// Only the unmodified bundled index and part can enter this scope. The
// bundled index references this part once. Never infer the role from IDs.
pub(crate) fn starter_list(doc: &BuilderDocument) -> bool {
    if !STARTER_INDEX.try_with(|v| *v).unwrap_or(false)
        || !POLICY
            .try_with(|c| c.smart.get() && !c.reserved.get() && !c.taken.get())
            .unwrap_or(false)
        || images(false).is_none_or(|p| !p.hero)
    {
        return false;
    }
    let mut nodes = doc.blocks.as_slice();
    for kind in [
        "core/section",
        "core/row",
        "core/column",
        "core/list",
        "core/loop-item",
        "core/entry-featured-image",
    ] {
        let Some(n) = nodes.first() else { return false };
        if n.block_id != kind
            || n.meta
                .as_ref()
                .and_then(|m| m.visibility.as_ref())
                .is_some_and(|v| !v.is_empty())
        {
            return false;
        }
        if kind == "core/list"
            && (n.props.get("limit").and_then(|v| v.as_i64()) != Some(1)
                || [
                    ("query_mode", "dynamic"),
                    ("type_key", "post"),
                    ("sort", "published_at_desc"),
                    ("pagination_mode", "none"),
                ]
                .iter()
                .any(|(k, v)| n.props.get(*k).and_then(|x| x.as_str()) != Some(*v)))
        {
            return false;
        }
        nodes = &n.children;
    }
    true
}

pub(crate) fn list_image<T>(eligible: bool, id: i64, render: impl FnOnce() -> T) -> T {
    if eligible && FEATURED_PART.try_with(|v| *v).unwrap_or(false) {
        FEATURED_ENTRY.sync_scope(id, render)
    } else {
        render()
    }
}

pub fn in_entry<T>(version: i64, render: impl FnOnce() -> T) -> T {
    let previous = POLICY.try_with(|c| c.revision.replace(Some(version))).ok();
    let result = render();
    if let Some(old) = previous {
        POLICY.with(|c| c.revision.set(old));
    }
    result
}
pub fn annotate_image(html: String, preview: bool) -> String {
    if !preview && let Ok(Some(version)) = POLICY.try_with(|c| c.revision.get()) {
        return html.replacen(
            "<img ",
            &format!(r#"<img data-od-role="image" data-od-revision="{version}" "#),
            1,
        );
    }
    html
}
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
        c.below.borrow_mut().clear();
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
            if n.block_id == "core/video" && !first {
                c.below.borrow_mut().push(n.id.clone());
            }
            if first
                && c.smart.get()
                && n.block_id == "core/archive-loop"
                && c.candidate.borrow().is_empty()
            {
                c.candidate.replace(n.id.clone());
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
                if n.props.get("fetchpriority").and_then(|v| v.as_str()) == Some("high")
                    && n.props.get("loading").and_then(|v| v.as_str()) != Some("lazy")
                {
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
                .try_with(|c| *c.candidate.borrow() == n.id && !c.taken.get())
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
    if hero {
        let _ = POLICY.try_with(|c| c.taken.set(true));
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
    let html = opendash_core::media::render_picture_with_delivery(&input, preview, attributes);
    if html.is_none() && attributes.hero && !attributes.excluded {
        let _ = POLICY.try_with(|c| c.taken.set(false));
    }
    html
}

pub fn archive<T>(node: &BlockNode, entry: i64, render: impl FnOnce() -> T) -> T {
    let previous = POLICY
        .try_with(|c| {
            c.archive
                .replace((c.smart.get() && *c.candidate.borrow() == node.id).then_some(entry))
        })
        .ok();
    let result = render();
    if let Some(old) = previous {
        POLICY.with(|c| c.archive.set(old));
    }
    result
}
pub fn featured<T>(node: &BlockNode, id: i64, render: impl FnOnce() -> T) -> T {
    let prev = POLICY
        .try_with(|c| {
            if (c.archive.get() == Some(id)
                || (FEATURED_ENTRY.try_with(|e| *e == id).unwrap_or(false)
                    && !c.reserved.get()
                    && !c.taken.get()
                    && !["loading", "fetchpriority"].iter().any(|k| {
                        node.props
                            .get(*k)
                            .and_then(|v| v.as_str())
                            .is_some_and(|v| v != "auto")
                    })))
                && node
                    .meta
                    .as_ref()
                    .and_then(|m| m.visibility.as_ref())
                    .is_none_or(|v| v.is_empty())
            {
                Some(c.candidate.replace(node.id.clone()))
            } else {
                None
            }
        })
        .ok()
        .flatten();
    let result = render();
    if let Some(old) = prev {
        POLICY.with(|c| c.candidate.replace(old));
    }
    result
}
pub fn fallback(node: &BlockNode, preview: bool, class: &str, loading: &str) -> String {
    if !preview
        && FEATURED_ENTRY.try_with(|_| ()).is_err()
        && POLICY
            .try_with(|c| *c.candidate.borrow() == node.id)
            .unwrap_or(false)
        && node.props.get("loading").and_then(|v| v.as_str()) != Some("lazy")
    {
        let attrs = cover_attrs(Some(node), preview, class);
        if !attrs.is_empty() {
            return attrs.into();
        }
    }
    format!(r#" loading="{loading}""#)
}
pub fn defer_poster(node: &BlockNode, preview: bool) -> bool {
    !preview
        && POLICY
            .try_with(|c| c.poster.get() && c.below.borrow().contains(&node.id))
            .unwrap_or(false)
}
pub fn cover_attrs(node: Option<&BlockNode>, preview: bool, class: &str) -> &'static str {
    let Some(p) = images(preview) else { return "" };
    if !p.hero
        || excluded(&p.exclude, "img", "", class)
        || node.is_some_and(|n| skip(n, &p.exclude, "img", class))
    {
        return "";
    }
    if POLICY
        .try_with(|c| c.smart.get() && !c.reserved.get() && !c.taken.replace(true))
        .unwrap_or(false)
    {
        r#" loading="eager" fetchpriority="high" data-od-hero="1" data-od-loading-source="auto" data-od-role="cover""#
    } else {
        ""
    }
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
    let (i, v, smart, poster) = crate::storage::settings::media_performance::snapshot(db).await;
    if i.is_none() || v.is_none() {
        crate::page_cache::audit::reject();
    }
    POLICY.with(|c| {
        c.smart.set(smart);
        c.poster.set(poster);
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
    #[tokio::test]
    async fn only_first_archive_item_and_deferred_poster() {
        let doc:BuilderDocument=serde_json::from_value(serde_json::json!({"schema_version":1,"blocks":[{"id":"loop","block_id":"core/archive-loop","props":{}},{"id":"movie","block_id":"core/video","props":{}}]})).unwrap();
        POLICY.scope(Context::default(),async{
            let Settings::Images(p)=Settings::defaults("images").unwrap() else {unreachable!()};
            POLICY.with(|c|{c.images.set(Some(p)).unwrap();c.smart.set(true);c.poster.set(true);});
            plan(&doc,false);
            assert!(defer_poster(&doc.blocks[1],false));
            assert!(!defer_poster(&doc.blocks[1],true));
            let img:BlockNode=serde_json::from_value(serde_json::json!({"id":"card","block_id":"core/entry-featured-image","props":{}})).unwrap();
            archive(&doc.blocks[0],7,||{
                let render=|id|featured(&img,id,||fallback(&img,false,"","lazy"));
                assert!(!render(8).contains("high"));
                assert!(render(7).contains("high"));
                assert!(!render(7).contains("high"));
            });
        }).await;
    }
    #[test]
    fn featured_entry_scope_requires_a_matching_id_and_respects_low() {
        let mut image: BlockNode = serde_json::from_value(
            serde_json::json!({"id":"photo","block_id":"core/entry-featured-image","props":{}}),
        )
        .unwrap();
        POLICY.sync_scope(Context::default(), || {
            FEATURED_PART.sync_scope(true, || {
                list_image(true, 7, || {
                    for id in [8, 7] {
                        featured(&image, id, || {
                            assert_eq!(POLICY.with(|p| *p.candidate.borrow() == image.id), id == 7);
                            assert!(!fallback(&image, false, "", "lazy").contains("high"));
                        });
                    }
                    image
                        .props
                        .insert("fetchpriority".into(), serde_json::json!("low"));
                    featured(&image, 7, || {
                        assert!(POLICY.with(|p| p.candidate.borrow().is_empty()))
                    });
                });
                assert!(FEATURED_ENTRY.try_with(|_| ()).is_err());
            });
        });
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
