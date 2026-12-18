use super::*;
use crate::content_render::{
    ArchiveTaxonomyFilterBar, EntryView, LocaleRenderContext, PublicTermView, SiteContext,
    TemplateRenderData, core_l10n,
};
use crate::storage::contact::ContactFormRecord;
use opendash_core::contact::{FormField, FormKind, FormSchema};

pub(super) fn v3_site() -> SiteContext<'static> {
    SiteContext {
        title: "Aura Dental",
        tagline: "Smile Care",
        timezone: "UTC",
        origin: "https://example.test",
        current_year: 2026,
    }
}

pub(super) fn v3_locale() -> LocaleRenderContext {
    LocaleRenderContext {
        code: "en".into(),
        bcp47_tag: "en".into(),
        label: "English".into(),
        direction: "ltr".into(),
        home_url: "/".into(),
        search_url: "/search".into(),
        alternates: vec![],
    }
}

pub(super) fn v3_tpl_ctx<'a>(
    parts: &'a BTreeMap<String, String>,
    td: &'a TemplateRenderData<'a>,
) -> BuilderTemplateContext<'a> {
    BuilderTemplateContext {
        content_html: None,
        route_context: None,
        fmt_cfg: None,
        parts,
        search: None,
        template_data: Some(td),
        query_bridge: None,
    }
}

pub(super) fn v3_td<'a>(
    site: &'a SiteContext<'a>,
    loc: &'a LocaleRenderContext,
    menus: &'a BTreeMap<String, crate::storage::menu::MenuViewModel>,
    archive_entries: &'a [EntryView],
    filters: &'a [ArchiveTaxonomyFilterBar],
    active_term_id: Option<i64>,
) -> TemplateRenderData<'a> {
    TemplateRenderData {
        site,
        site_logo: None,
        locale: loc,
        menus_by_slot: menus,
        menus_by_key: menus,
        breadcrumbs: &[],
        pagination: None,
        entry: None,
        entry_schema: None,
        entry_body_html: None,
        entry_has_builder_body: false,
        adjacent_entries_global: None,
        adjacent_entries_same_taxonomy: None,
        related_entries: &[],
        archive_entries,
        archive_taxonomy_filters: filters,
        active_term_id,
        content_type: None,
        term: None,
        is_preview: false,
        query_bridge: None,
    }
}

#[test]
fn v3_archive_loop_filter_bar_visibility_urls_and_single_root() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let (site, loc) = (v3_site(), v3_locale());
    let (empty_menus, empty_parts) = (BTreeMap::new(), BTreeMap::new());
    let bar = ArchiveTaxonomyFilterBar {
        requested_taxonomy: None,
        hide_empty: true,
        taxonomy_key: "treatment_category".into(),
        taxonomy_label: "Treatments".into(),
        all_url: "/treatments".into(),
        terms: vec![
            PublicTermView {
                binding: None,
                id: 11,
                kind: "treatment_category".into(),
                name: "Implants".into(),
                slug: "implants".into(),
                url: Some("/treatment-category/implants".into()),
            },
            PublicTermView {
                binding: None,
                id: 12,
                kind: "treatment_category".into(),
                name: "Whitening".into(),
                slug: "whitening".into(),
                url: Some("/treatment-category/whitening".into()),
            },
        ],
    };
    let loop_doc = doc_in_section(
        "s1",
        "r1",
        "c1",
        vec![node(
            "al-1",
            "core/archive-loop",
            json!({
                "show_taxonomy_filter": true,
                "filter_all_label": "<script>All</script>",
                "filter_all_url": "/care"
            }),
            vec![node(
                "li-1",
                "core/loop-item",
                json!({}),
                vec![node("et-1", "core/entry-title", json!({}), vec![])],
            )],
        )],
    );
    let archive = vec![EntryView {
        id: 1,
        title: "Implant Care".into(),
        slug: "implant-care".into(),
        ..Default::default()
    }];

    let td_all = v3_td(
        &site,
        &loc,
        &empty_menus,
        &archive,
        std::slice::from_ref(&bar),
        None,
    );
    let ctx_all = v3_tpl_ctx(&empty_parts, &td_all);
    let out_all = render_builder_with_template_context(
        &state,
        &loop_doc,
        false,
        &BTreeMap::new(),
        &BTreeMap::new(),
        Some(&ctx_all),
    )
    .unwrap();
    assert!(out_all.html.contains("od-archive-loop-wrap"));
    assert!(out_all.html.contains("<nav class=\"od-archive-filters "));
    assert!(
        out_all
            .html
            .contains("aria-label=\"Filter by taxonomy: Treatments\"")
    );
    assert!(out_all.html.contains("href=\"/care\""));
    assert!(out_all.html.contains("&lt;script&gt;All&lt;/script&gt;"));
    assert!(
        out_all
            .html
            .contains("href=\"/treatment-category/implants\"")
    );

    let mut bad_url_doc = loop_doc.clone();
    bad_url_doc.blocks[0].children[0].children[0].children[0]
        .props
        .insert("filter_all_url".into(), json!("javascript:alert(1)"));
    let td_term = v3_td(
        &site,
        &loc,
        &empty_menus,
        &archive,
        std::slice::from_ref(&bar),
        Some(11),
    );
    let ctx_term = v3_tpl_ctx(&empty_parts, &td_term);
    let out_term = render_builder_with_template_context(
        &state,
        &bad_url_doc,
        false,
        &BTreeMap::new(),
        &BTreeMap::new(),
        Some(&ctx_term),
    )
    .unwrap();
    assert!(out_term.html.contains("href=\"/treatments\""));
    assert!(!out_term.html.contains("javascript:"));
    assert!(out_term.html.contains(
        "bg-od-primary text-od-primary-text transition-colors\" aria-current=\"page\">Implants</a>"
    ));

    let empty_bar = ArchiveTaxonomyFilterBar {
        terms: vec![],
        ..bar
    };
    let td_empty_none = v3_td(
        &site,
        &loc,
        &empty_menus,
        &archive,
        std::slice::from_ref(&empty_bar),
        None,
    );
    let ctx_empty_none = v3_tpl_ctx(&empty_parts, &td_empty_none);
    let out_empty_none = render_builder_with_template_context(
        &state,
        &loop_doc,
        false,
        &BTreeMap::new(),
        &BTreeMap::new(),
        Some(&ctx_empty_none),
    )
    .unwrap();
    assert!(!out_empty_none.html.contains("od-archive-filters"));
    assert!(!out_empty_none.html.contains("od-archive-loop-wrap"));

    let td_empty_active = v3_td(
        &site,
        &loc,
        &empty_menus,
        &archive,
        std::slice::from_ref(&empty_bar),
        Some(11),
    );
    let ctx_empty_active = v3_tpl_ctx(&empty_parts, &td_empty_active);
    let out_empty_active = render_builder_with_template_context(
        &state,
        &loop_doc,
        false,
        &BTreeMap::new(),
        &BTreeMap::new(),
        Some(&ctx_empty_active),
    )
    .unwrap();
    assert!(out_empty_active.html.contains("od-archive-filters"));
}

#[test]
fn v3_countdown_unit_labels_contact_select_placeholder_and_l10n() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let mut forms = ContactFormResults::new();
    forms.insert(
        "cf-v3".into(),
        Some(ContactFormRecord {
            id: 1,
            slug: "consult".into(),
            title: "Consult".into(),
            status: "active".into(),
            version: 1,
            created_at: String::new(),
            updated_at: String::new(),
            schema: FormSchema {
                version: 1,
                reply_to_field: None,
                fields: vec![
                    FormField {
                        key: "branch".into(),
                        label: "Branch".into(),
                        kind: FormKind::Select,
                        required: true,
                        options: Some(vec!["Q1".into()]),
                        placeholder: Some("Pick branch".into()),
                        default_value: None,
                        col_span: None,
                    },
                    FormField {
                        key: "care".into(),
                        label: "Care".into(),
                        kind: FormKind::Select,
                        required: true,
                        options: Some(vec!["Implant".into()]),
                        placeholder: None,
                        default_value: None,
                        col_span: None,
                    },
                ],
            },
        }),
    );
    let doc = doc_in_section(
        "s1",
        "r1",
        "c1",
        vec![
            node(
                "cd-1",
                "core/countdown",
                json!({ "target_datetime": "2030-01-01T00:00:00Z", "days_label": "D", "hours_label": "<H>" }),
                vec![],
            ),
            node(
                "cf-v3",
                "core/contact-form",
                json!({ "form_id": "consult", "select_placeholder": "Choose <treatment>" }),
                vec![],
            ),
        ],
    );
    let mut budget = RenderBudget::new();
    budget.locale = "en".into();
    let res = render_builder_with_budget(
        &state,
        &doc,
        false,
        &BTreeMap::new(),
        &forms,
        None,
        &BTreeMap::new(),
        false,
        RenderAnnotationScope::None,
        "page",
        &mut budget,
        BlockTemplateCache::global(),
    )
    .unwrap();
    assert!(
        res.html
            .contains("data-od-cd-unit=\"d\">00</div><div class=\"text-xs text-od-muted\">D</div>")
    );
    assert!(res.html.contains(
        "data-od-cd-unit=\"h\">00</div><div class=\"text-xs text-od-muted\">&lt;H&gt;</div>"
    ));
    assert!(res.html.contains(
        "data-od-cd-unit=\"m\">00</div><div class=\"text-xs text-od-muted\">Minutes</div>"
    ));
    assert!(
        res.html
            .contains("<option value=\"\" disabled selected>Pick branch</option>")
    );
    assert!(
        res.html
            .contains("<option value=\"\" disabled selected>Choose &lt;treatment&gt;</option>")
    );

    let vi = core_l10n("vi");
    assert_eq!(vi.archive_filter_all.as_ref(), "Tất cả");
    assert_eq!(vi.archive_filter_nav.as_ref(), "Lọc theo phân loại");
}

#[test]
fn core_list_formats_dates_localizes_default_cta_and_positions_stretched_link() {
    use crate::storage::builder::{ListItem, ListResults, ResolvedList};
    use crate::template_sec::RenderFormattingConfig;

    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        date_format: "dmy_slash".into(),
        timezone: "UTC".into(),
        ..Default::default()
    };
    let render = |doc: &BuilderDocument,
                  ctx: Option<&BuilderTemplateContext<'_>>,
                  lists: &ListResults,
                  locale: &str,
                  is_preview: bool|
     -> String {
        let mut budget = RenderBudget::new();
        budget.locale = locale.into();
        render_builder_with_budget(
            &state,
            doc,
            is_preview,
            lists,
            &BTreeMap::new(),
            ctx,
            &BTreeMap::new(),
            false,
            RenderAnnotationScope::None,
            "page",
            &mut budget,
            BlockTemplateCache::global(),
        )
        .unwrap()
        .html
    };

    let doc_default = doc_in_section(
        "s-list",
        "r-list",
        "c-list",
        vec![node(
            "l-def",
            "core/list",
            json!({ "type_key": "post" }),
            vec![],
        )],
    );
    let mut lists = ListResults::new();
    lists.insert(
        "l-def".into(),
        ResolvedList::Page {
            page: 1,
            items: vec![
                ListItem {
                    entry_id: 1,
                    title: "Published Item".into(),
                    slug: "published-item".into(),
                    href: Some("/posts/published-item".into()),
                    published_at: Some("2026-12-16T18:00:00Z".into()),
                    ..Default::default()
                },
                ListItem {
                    entry_id: 2,
                    title: "Undated Item".into(),
                    slug: "undated-item".into(),
                    href: Some("/posts/undated-item".into()),
                    published_at: Some(String::new()),
                    ..Default::default()
                },
            ],
            has_next: false,
            out_of_range: false,
            hydrated_entries: None,
            entry_schema: None,
            filter_bar: None,
        },
    );

    let out_vi = render(&doc_default, None, &lists, "vi", false);
    assert!(
        out_vi.contains("<time datetime=\"2026-12-16T18:00:00Z\">16/12/2026</time>"),
        "{out_vi}"
    );
    assert_eq!(out_vi.matches("<time").count(), 1, "{out_vi}");
    assert_eq!(out_vi.matches("Đọc thêm").count(), 2, "{out_vi}");

    let (site, loc) = (v3_site(), v3_locale());
    let (empty_menus, empty_parts) = (BTreeMap::new(), BTreeMap::new());
    let td_cfg = v3_td(&site, &loc, &empty_menus, &[], &[], None);
    let fmt_cfg = RenderFormattingConfig {
        timezone: "Asia/Ho_Chi_Minh".into(),
        date_format: "mdy_long".into(),
        ..Default::default()
    };
    let mut ctx_cfg = v3_tpl_ctx(&empty_parts, &td_cfg);
    ctx_cfg.fmt_cfg = Some(&fmt_cfg);
    let out_vi_cfg = render(&doc_default, Some(&ctx_cfg), &lists, "vi", false);
    assert!(
        out_vi_cfg.contains("<time datetime=\"2026-12-16T18:00:00Z\">17 tháng 12, 2026</time>"),
        "{out_vi_cfg}"
    );

    let out_en = render(&doc_default, None, &lists, "en", false);
    assert!(out_en.contains(">Read more</a>"), "{out_en}");
    assert!(!out_en.contains("Đọc thêm"), "{out_en}");

    let mut doc_hidden_cta = doc_default.clone();
    doc_hidden_cta.blocks[0].children[0].children[0].children[0]
        .props
        .insert("readmore_label".into(), json!(""));
    let out_hidden = render(&doc_hidden_cta, None, &lists, "vi", false);
    assert!(!out_hidden.contains("Đọc thêm"), "{out_hidden}");
    assert!(!out_hidden.contains("Read more"), "{out_hidden}");

    let mut doc_custom_cta = doc_default.clone();
    doc_custom_cta.blocks[0].children[0].children[0].children[0]
        .props
        .insert("readmore_label".into(), json!("Xem chi tiết"));
    let out_custom = render(&doc_custom_cta, None, &lists, "en", false);
    assert!(out_custom.contains(">Xem chi tiết</a>"), "{out_custom}");

    let loop_doc = doc_in_section(
        "s-loop",
        "r-loop",
        "c-loop",
        vec![node(
            "l-loop",
            "core/list",
            json!({ "type_key": "post" }),
            vec![node(
                "li-link",
                "core/loop-item",
                json!({ "card_link_to_entry": true }),
                vec![node("et-link", "core/entry-title", json!({}), vec![])],
            )],
        )],
    );
    let mut loop_lists = ListResults::new();
    loop_lists.insert(
        "l-loop".into(),
        ResolvedList::Page {
            page: 1,
            items: vec![],
            has_next: false,
            out_of_range: false,
            hydrated_entries: Some(vec![EntryView {
                id: 9,
                title: "Linked Story".into(),
                slug: "linked-story".into(),
                url: Some("/posts/linked-story".into()),
                ..Default::default()
            }]),
            entry_schema: None,
            filter_bar: None,
        },
    );
    let out_pub = render(&loop_doc, None, &loop_lists, "en", false);
    assert!(
        out_pub.contains(
            "<a class=\"od-loop-stretched-link absolute inset-0 z-10\" href=\"/posts/linked-story\""
        ),
        "{out_pub}"
    );
    assert!(!out_pub.contains("after:absolute"), "{out_pub}");

    let out_prev = render(&loop_doc, None, &loop_lists, "en", true);
    assert!(!out_prev.contains("od-loop-stretched-link"), "{out_prev}");
}

#[test]
fn v3_core_tabs_alignment_wrap_and_tailwind_css() {
    let state = BuilderRenderContext {
        declared_blocks: crate::storage::page::embedded_core_block_defs().clone(),
        ..Default::default()
    };
    let (empty_parts, empty_menus) = (BTreeMap::new(), BTreeMap::new());
    let cases: &[(Value, &[&str], &[&str])] = &[
        (
            json!({}),
            &["od-tablist flex flex-nowrap overflow-x-auto border-b border-od-border"],
            &["od-tablist-center", "od-tablist-end", "flex-wrap"],
        ),
        (
            json!({ "style": "pills", "tab_align": "center", "tab_wrap": true }),
            &[
                "od-tabs od-tabs-pills",
                "od-tablist flex flex-wrap gap-2 pb-2 od-tablist-center",
            ],
            &["overflow-x-auto", "flex-nowrap", "justify-center"],
        ),
        (
            json!({ "style": "boxed", "tab_align": "right", "tab_wrap": false }),
            &[
                "od-tabs od-tabs-boxed",
                "od-tablist flex flex-nowrap gap-1 overflow-x-auto rounded-xl border border-od-border bg-od-surface-alt p-1 od-tablist-end",
            ],
            &["justify-end"],
        ),
    ];
    for (props, reqs, bans) in cases {
        let doc: BuilderDocument = serde_json::from_value(json!({
            "schema_version": 1,
            "blocks": [{ "id": "sec-t", "block_id": "core/section", "children": [{
                "id": "tabs-1", "block_id": "core/tabs", "props": props,
                "children": [
                    { "id": "tp-1", "block_id": "core/tab-panel", "props": { "title": "One" }, "children": [{ "id": "tx-1", "block_id": "core/text", "props": { "content": "<p>Alpha</p>" } }] },
                    { "id": "tp-2", "block_id": "core/tab-panel", "props": { "title": "Two" }, "children": [{ "id": "tx-2", "block_id": "core/text", "props": { "content": "<p>Beta</p>" } }] }
                ]
            }]}]
        })).unwrap();
        let html = render_builder_with_template_context(
            &state,
            &doc,
            false,
            &empty_parts,
            &empty_menus,
            None,
        )
        .unwrap()
        .html;
        for needle in *reqs {
            assert!(html.contains(needle), "missing `{needle}` in {html}");
        }
        for needle in *bans {
            assert!(!html.contains(needle), "unexpected `{needle}` in {html}");
        }
    }
    let css = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../opendash-server/src/builtin_themes/opendash-tailwind.css"
    ))
    .unwrap();
    for needle in [
        ":where(.od-tablist-center){justify-content:safe center}",
        ":where(.od-tablist-end){justify-content:safe flex-end}",
        ":where(.od-tabs-pills) :where(.od-tab){border-radius:9999px}",
        ":where(.od-tabs-boxed) :where(.od-tab){border-radius:.5rem}",
        ".od-tab-panel[hidden]:not([hidden=until-found]),[role=tabpanel][hidden]:not([hidden=until-found]){display:none!important}",
        "[role=tabpanel][hidden=until-found]{content-visibility:hidden;contain-intrinsic-size:0 0;border:0!important;height:0!important;min-height:0!important;margin:0!important;padding:0!important;display:block!important;overflow:hidden!important}",
    ] {
        assert!(css.contains(needle), "missing CSS rule `{needle}`");
    }
}
