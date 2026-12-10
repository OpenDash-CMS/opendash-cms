use super::*;
use crate::content_render::{
    ArchiveTaxonomyFilterBar, EntrySummary, EntryView, PaginationPageLink, PaginationView,
    TaxonomyTermCount, TemplateRenderData,
};
use opendash_core::{builder::BuilderDocument, content::ContentTypeDef};

fn render_doc(
    state: &BuilderRenderContext,
    doc: &BuilderDocument,
    td: Option<&TemplateRenderData<'_>>,
    is_preview: bool,
) -> (String, bool) {
    let mut budget = RenderBudget::new();
    let rendered = render_builder_with_budget(
        state,
        doc,
        is_preview,
        &BTreeMap::new(),
        &BTreeMap::new(),
        td,
        &BTreeMap::new(),
        false,
        if is_preview {
            RenderAnnotationScope::EntryBodyOnly
        } else {
            RenderAnnotationScope::None
        },
        "entry",
        &mut budget,
        BlockTemplateCache::global(),
    )
    .expect("builder render succeeds");
    (rendered.html, rendered.needs_blocks_js)
}

#[test]
fn wave3_heading_button_text_countdown_banner_and_reveal_render() {
    let mut state = BuilderRenderContext::new(crate::storage::page::embedded_core_block_defs());
    state.options.insert(
        "primary_cta".into(),
        json!({ "url": "/pricing", "label": "Plans" }),
    );
    let media_id = "c".repeat(64);
    state.hydration_media.insert(
        media_id.clone(),
        crate::storage::fields::HydratedMediaRow {
            id: media_id.clone(),
            filename: "hero.png".into(),
            mime_type: "image/png".into(),
            size_bytes: 2048,
            width: Some(1200),
            height: Some(600),
            version: 1,
            alt_text: "Hero".into(),
            variants: vec![],
        },
    );

    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![
            node(
                "h1",
                "core/heading",
                json!({
                    "level": "h1",
                    "text": "Hero Display",
                    "size": { "desktop": "display", "mobile": "base" },
                    "font_family": "mono",
                    "align": "justify",
                    "max_lines": "2",
                    "color": "#111827",
                    "margin": { "top": 16 }
                }),
                vec![],
            ),
            node(
                "h2",
                "core/heading",
                json!({
                    "level": "h2",
                    "text": "Standard Heading",
                    "size": "xl"
                }),
                vec![],
            ),
            node(
                "txt",
                "core/text",
                json!({ "content": "<p>Body copy</p>", "margin": { "bottom": 12 } }),
                vec![],
            ),
            node(
                "btn-inline",
                "core/button",
                json!({
                    "link_source": "custom",
                    "cta": { "url": "/go", "label": "InlineBtn" },
                    "margin": { "right": 8 }
                }),
                vec![],
            ),
            node(
                "btn-center",
                "core/button",
                json!({
                    "link_source": "custom",
                    "cta": { "url": "/buy", "label": "CenteredBtn" },
                    "align": "center",
                    "margin": { "top": 24 }
                }),
                vec![],
            ),
            node(
                "cd-empty",
                "core/countdown",
                json!({ "target_datetime": "", "margin": { "top": 8 } }),
                vec![],
            ),
            node(
                "bnr",
                "core/banner",
                json!({
                    "bg_image": media_id,
                    "bg_focal_x": 30,
                    "bg_focal_y": 70,
                    "radius": "theme",
                    "reveal": "fade_up",
                    "reveal_delay": "200",
                    "padding": { "top": 48, "right": 24, "bottom": 48, "left": 24 },
                    "margin": { "top": 32 }
                }),
                vec![node("bnr-txt", "core/heading", json!({ "text": "Inside" }), vec![])],
            ),
            node(
                "pc",
                "core/pricing-card",
                json!({ "name": "Pro", "price": "$29", "reveal": "zoom_in" }),
                vec![],
            ),
        ],
    };

    let (pub_html, pub_js) = render_doc(&state, &doc, None, false);
    assert!(pub_js, "marketing blocks with reveal must set needs_blocks_js");
    assert!(pub_html.contains("od-text-display"));
    assert!(pub_html.contains("font-od-mono"));
    assert!(pub_html.contains("text-justify"));
    assert!(pub_html.contains("line-clamp-2"));
    assert!(pub_html.contains("text-base"));
    assert!(pub_html.contains("mt-4"));
    assert!(pub_html.contains("mb-3"));
    assert!(!pub_html.contains("od-text-display\" data-block-id=\"core/heading\""));
    let xl_idx = pub_html.find("Standard Heading").unwrap();
    let xl_start = xl_idx.saturating_sub(180);
    assert!(pub_html[xl_start..xl_idx].contains("text-xl"), "{pub_html}");
    assert!(!pub_html[xl_start..xl_idx].contains("od-text-display"));
    assert!(
        pub_html.contains("inline-flex items-center justify-center gap-2 font-medium transition rounded-od-btn bg-od-primary text-od-primary-text hover:opacity-90 px-4 py-2 text-sm mr-2"),
        "inline button should keep margin directly on <a>: {pub_html}"
    );
    assert!(
        pub_html.contains("<div class=\"od-btn-wrap flex w-full justify-center mt-6\""),
        "aligned button should place margin on .od-btn-wrap: {pub_html}"
    );
    assert!(pub_html.contains("--od-banner-fx:30%;"));
    assert!(pub_html.contains("--od-banner-fy:70%;"));
    assert!(pub_html.contains("rounded-od-card"));
    assert!(pub_html.contains("data-od-reveal=\"fade_up\""));
    assert!(pub_html.contains("data-od-reveal-delay=\"200\""));
    assert!(pub_html.contains("od-block-pricing-card"));
    assert!(pub_html.contains("data-od-reveal=\"zoom_in\""));
    let bnr_pos = pub_html.find("od-block-banner").unwrap();
    assert!(pub_html[bnr_pos..bnr_pos + 320].contains("mt-8"));

    let (prev_html, prev_js) = render_doc(&state, &doc, None, true);
    assert!(!prev_js);
    assert!(prev_html.contains("od-countdown-empty"));
    assert!(prev_html.contains("mt-2"));
}

#[test]
fn wave3_entry_and_archive_blocks_render_fields_empty_states_and_canvas_placeholders() {
    let state = BuilderRenderContext::new(crate::storage::page::embedded_core_block_defs());
    let entry = EntryView {
        id: 1,
        type_key: "post".into(),
        slug: "hello".into(),
        title: "Hello Wave 3".into(),
        excerpt: Some("Summary".into()),
        url: Some("/posts/hello".into()),
        cover_url: Some("/media/1111/file?v=1".into()),
        cover_media: None,
        cover: None,
        published_at: Some("2026-12-10T00:00:00Z".into()),
        updated_at: None,
        reading_time_minutes: 3,
        author: None,
        terms: vec![],
        fields: Default::default(),
    };
    let rel_summary = EntrySummary {
        id: 2,
        type_key: "post".into(),
        slug: "next".into(),
        title: "Next Post".into(),
        excerpt: None,
        url: Some("/posts/next".into()),
        cover_url: None,
        cover: None,
        published_at: None,
        updated_at: None,
        reading_time_minutes: 1,
        author: None,
        terms: vec![],
    };
    let ct = ContentTypeDef {
        key: "post".into(),
        label: "Posts".into(),
        singular_label: "Post".into(),
        rewrite_base: "posts".into(),
        workflow_mode: Default::default(),
        supports: vec![],
        icon: None,
        taxonomies: vec![],
        menu_order: 0,
        revision_limit: None,
        show_in_search: true,
        show_in_sitemap: true,
    };
    let empty_pag = PaginationView {
        page: 1,
        per_page: 12,
        total_items: 0,
        total_pages: 1,
        has_prev: false,
        has_next: false,
        previous_url: None,
        next_url: None,
        pages: vec![],
    };
    let multi_pag = PaginationView {
        page: 2,
        per_page: 12,
        total_items: 36,
        total_pages: 3,
        has_prev: true,
        has_next: true,
        previous_url: Some("?page=1".into()),
        next_url: Some("?page=3".into()),
        pages: vec![PaginationPageLink {
            number: Some(2),
            url: Some("?page=2".into()),
            is_current: true,
            is_ellipsis: false,
        }],
    };
    let filter_bar = ArchiveTaxonomyFilterBar {
        requested_taxonomy: None,
        hide_empty: true,
        taxonomy_key: "category".into(),
        taxonomy_label: "Category".into(),
        default_all_url: "/posts".into(),
        terms: vec![TaxonomyTermCount {
            id: 10,
            slug: "news".into(),
            name: "News".into(),
            url: "/category/news".into(),
            count: 2,
        }],
    };
    let related_empty = Vec::new();
    let related_one = vec![rel_summary];

    let empty_td = TemplateRenderData {
        locale: Default::default(),
        site_name: "OpenDash",
        entry: Some(&entry),
        entry_schema: None,
        content_type: Some(&ct),
        term: None,
        taxonomy: None,
        active_term_id: None,
        archive_entries: &[],
        related_entries: &related_empty,
        pagination: Some(&empty_pag),
        site_options: &Default::default(),
        archive_taxonomy_filters: &[filter_bar.clone()],
        menu_slots: &Default::default(),
        navigation_menus: &Default::default(),
        breadcrumbs: &[],
        prev_entry: None,
        next_entry: None,
    };
    let filled_td = TemplateRenderData {
        related_entries: &related_one,
        pagination: Some(&multi_pag),
        ..empty_td.clone()
    };

    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![
            node(
                "et",
                "core/entry-title",
                json!({
                    "size": { "desktop": "base" },
                    "font_family": "heading",
                    "align": "justify",
                    "color": "#000000",
                    "margin": { "bottom": 16 }
                }),
                vec![],
            ),
            node(
                "efi",
                "core/entry-featured-image",
                json!({
                    "aspect_ratio": "21_9",
                    "object_fit": "contain",
                    "radius": "theme",
                    "margin": { "top": 8 }
                }),
                vec![],
            ),
            node(
                "er-show",
                "core/entry-related",
                json!({
                    "columns": 6,
                    "hide_if_empty": false,
                    "empty_message": "Nothing related yet",
                    "margin": { "top": 24 }
                }),
                vec![node("li1", "core/loop-item", json!({}), vec![])],
            ),
            node(
                "er-hide",
                "core/entry-related",
                json!({ "hide_if_empty": true }),
                vec![node("li2", "core/loop-item", json!({}), vec![])],
            ),
            node(
                "al-filter",
                "core/archive-loop",
                json!({
                    "hide_if_empty": true,
                    "show_taxonomy_filter": true,
                    "padding": { "top": 16 },
                    "margin": { "bottom": 16 }
                }),
                vec![node("li3", "core/loop-item", json!({}), vec![])],
            ),
            node(
                "ap-none",
                "core/archive-pagination",
                json!({ "pagination_mode": "none" }),
                vec![],
            ),
            node(
                "ap-legacy",
                "core/archive-pagination",
                json!({ "style": "compact", "margin": { "top": 20 } }),
                vec![],
            ),
        ],
    };

    let (pub_empty, _) = render_doc(&state, &doc, Some(&empty_td), false);
    assert!(pub_empty.contains("tracking-tight"));
    assert!(pub_empty.contains("text-base"));
    assert!(pub_empty.contains("mb-4"));
    assert!(pub_empty.contains("aspect-[21/9]"));
    assert!(pub_empty.contains("rounded-od-card"));
    assert!(pub_empty.contains("object-contain"));
    assert!(pub_empty.contains("mt-2"));
    assert!(pub_empty.contains("Nothing related yet"));
    assert!(pub_empty.contains("od-archive-filter-bar"));
    assert!(!pub_empty.contains("Archive Pagination (Hidden)"));
    assert!(!pub_empty.contains("data-block-id=\"er-hide\""));

    let (prev_empty, _) = render_doc(&state, &doc, Some(&empty_td), true);
    assert!(prev_empty.contains("Archive Pagination (Hidden)"));
    assert!(prev_empty.contains("Related Entries"));

    let (pub_filled, _) = render_doc(&state, &doc, Some(&filled_td), false);
    assert!(pub_filled.contains("lg:grid-cols-6"));
    assert!(pub_filled.contains("2 / 3"));
    assert!(pub_filled.contains("mt-5"));
}
