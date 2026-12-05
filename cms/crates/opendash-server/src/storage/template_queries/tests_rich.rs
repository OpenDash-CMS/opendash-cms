use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use minijinja::Environment;
use opendash_core::{
    content::{ContentTypeDefinitionInput, UserFieldGroupInput},
    runtime_policies::UnfilteredHtmlPolicy,
};

use super::TemplateQueryBridge;
use crate::{
    storage::init_db,
    template_sec::{RichTextNonceTable, TemplateQueryExecutor},
};

static RICH_COUNTER: AtomicUsize = AtomicUsize::new(1);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = RICH_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("od-{prefix}-{}-{id}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn render_with_bridge(
    bridge: Arc<TemplateQueryBridge>,
    src: &str,
) -> Result<(String, RichTextNonceTable), String> {
    let mut env = Environment::new();
    bridge.clone().install_into(&mut env);
    env.add_template("tpl", src).map_err(|e| e.to_string())?;
    let out = env
        .get_template("tpl")
        .unwrap()
        .render(minijinja::Value::UNDEFINED)
        .map_err(|e| e.to_string())?;
    let mut table = RichTextNonceTable::default();
    bridge
        .drain_richtext_nonces(&mut table)
        .map_err(str::to_owned)?;
    Ok((out, table))
}

async fn seed_rich_fixture(dir: &TempDirGuard) -> (sqlx::SqlitePool, Vec<i64>) {
    let db = init_db(&dir.0.join("cms.db")).await.unwrap();

    let product_cpt: ContentTypeDefinitionInput = serde_json::from_value(serde_json::json!({
        "key": "product",
        "label": "Product",
        "settings": {
            "public": true,
            "has_archive": true,
            "publication": "immediate",
            "supports": ["editor"]
        }
    }))
    .unwrap();
    crate::storage::content::insert_user_content_type(&db, &product_cpt)
        .await
        .unwrap();

    let retired_cpt: ContentTypeDefinitionInput = serde_json::from_value(serde_json::json!({
        "key": "retired_cpt",
        "label": "Retired",
        "settings": {
            "public": true,
            "has_archive": true,
            "publication": "immediate",
            "supports": ["editor"]
        }
    }))
    .unwrap();
    crate::storage::content::insert_user_content_type(&db, &retired_cpt)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE content_types SET declaration_state = 'withdrawn' WHERE key = 'retired_cpt'",
    )
    .execute(&db)
    .await
    .unwrap();

    let fg_input: UserFieldGroupInput = serde_json::from_value(serde_json::json!({
        "local_key": "product_specs",
        "title": "Product Specs",
        "target_types": ["product"],
        "fields": [
            {
                "key": "price",
                "label": "Price",
                "type": "number",
                "required": false,
                "options": [],
                "acl": {"min_view_role": "editor", "min_edit_role": "editor", "public_exposure": "public"}
            },
            {
                "key": "sku",
                "label": "SKU",
                "type": "text",
                "required": false,
                "options": [],
                "acl": {"min_view_role": "editor", "min_edit_role": "editor", "public_exposure": "public"}
            },
            {
                "key": "in_stock",
                "label": "In Stock",
                "type": "boolean",
                "required": false,
                "options": [],
                "acl": {"min_view_role": "editor", "min_edit_role": "editor", "public_exposure": "public"}
            },
            {
                "key": "internal_cost",
                "label": "Internal Cost",
                "type": "number",
                "required": false,
                "options": [],
                "acl": {"min_view_role": "editor", "min_edit_role": "editor", "public_exposure": "private"}
            },
            {
                "key": "admin_note",
                "label": "Admin Note",
                "type": "text",
                "required": false,
                "options": [],
                "acl": {"min_view_role": "admin", "min_edit_role": "admin", "public_exposure": "private"}
            }
        ]
    }))
    .unwrap();
    crate::storage::content::create_user_field_group(&db, &fg_input)
        .await
        .unwrap();

    let specials = [
        (
            "Alpha",
            r#"{"price":10,"sku":"PRO_100%A","in_stock":true,"internal_cost":5,"admin_note":"top"}"#,
        ),
        (
            "Beta",
            r#"{"price":25,"sku":"PROX100XA","in_stock":false,"internal_cost":5,"admin_note":"top"}"#,
        ),
        (
            "Gamma",
            r#"{"price":50,"sku":"BASIC_1","in_stock":true,"internal_cost":5,"admin_note":"top"}"#,
        ),
        (
            "Delta",
            r#"{"price":100,"sku":"PRO_200","in_stock":false,"internal_cost":5,"admin_note":"top"}"#,
        ),
        (
            "Omega",
            r#"{"sku":"PRO_300","in_stock":true,"internal_cost":5,"admin_note":"top"}"#,
        ),
    ];

    let mut tx = db.begin().await.unwrap();
    let mut ids = Vec::with_capacity(155);
    for (idx, (title, values)) in specials.iter().enumerate() {
        let id = sqlx::query(
            "INSERT INTO content_entries
             (content_type_key, locale, translation_group_id, slug, title, values_json, publication_status, published_at, version)
             VALUES ('product', 'vi', ?, ?, ?, ?, 'published', '2025-05-01 10:00:00', 1)",
        )
        .bind(format!("tg-p-{idx}"))
        .bind(format!("prod-{idx}"))
        .bind(*title)
        .bind(*values)
        .execute(&mut *tx)
        .await
        .unwrap()
        .last_insert_rowid();
        ids.push(id);
    }
    for idx in 5..155 {
        let values = format!(
            r#"{{"price":{},"sku":"BULK_{idx}","in_stock":true}}"#,
            200 + idx
        );
        let id = sqlx::query(
            "INSERT INTO content_entries
             (content_type_key, locale, translation_group_id, slug, title, values_json, publication_status, published_at, version)
             VALUES ('product', 'vi', ?, ?, ?, ?, 'published', '2025-05-01 10:00:00', 1)",
        )
        .bind(format!("tg-p-{idx}"))
        .bind(format!("prod-{idx}"))
        .bind(format!("ZProd-{idx:03}"))
        .bind(values)
        .execute(&mut *tx)
        .await
        .unwrap()
        .last_insert_rowid();
        ids.push(id);
    }
    sqlx::query(
        "INSERT INTO content_entries
         (content_type_key, locale, translation_group_id, slug, title, values_json, publication_status, published_at, version)
         VALUES ('retired_cpt', 'vi', 'tg-ret-1', 'retired-item', 'Retired Item', '{}', 'published', '2025-05-01 10:00:00', 1)",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    crate::storage::permalinks::sync_claims_in_tx(&mut tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    (db, ids)
}

fn new_public_bridge(db: sqlx::SqlitePool) -> Arc<TemplateQueryBridge> {
    let empty_menus = BTreeMap::new();
    let empty_opts = BTreeMap::new();
    TemplateQueryBridge::new(
        db,
        "vi",
        false,
        None,
        None,
        &empty_menus,
        &empty_opts,
        &empty_opts,
        UnfilteredHtmlPolicy::default(),
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn od_query_enforces_declared_cpt_and_fail_closed_field_acl() {
    let dir = TempDirGuard::new("tq-acl");
    let (db, _ids) = seed_rich_fixture(&dir).await;

    // 1. Withdrawn CPT must be invisible in public template queries.
    let (out, _) = render_with_bridge(
        new_public_bridge(db.clone()),
        "{{ od_query('retired_cpt') | length }}",
    )
    .unwrap();
    assert_eq!(out, "0");

    // 2. Missing explicit type fails closed when where or field:<key> sort is requested.
    assert!(
        render_with_bridge(
            new_public_bridge(db.clone()),
            "{{ od_query(where={'sku': 'BASIC_1'}) | length }}",
        )
        .is_err()
    );
    assert!(
        render_with_bridge(
            new_public_bridge(db.clone()),
            "{{ od_query(sort='field:price:asc') | length }}",
        )
        .is_err()
    );

    // 3. Private / Admin-only / unknown fields fail closed for both where and field sort.
    for expr in [
        "{{ od_query('product', where={'internal_cost': 5}) | length }}",
        "{{ od_query('product', where={'admin_note': {'exists': true}}) | length }}",
        "{{ od_query('product', where={'unknown_field': 1}) | length }}",
        "{{ od_query('product', sort='field:internal_cost:asc') | length }}",
    ] {
        assert!(
            render_with_bridge(new_public_bridge(db.clone()), expr).is_err(),
            "expected ACL rejection for {expr}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn od_query_and_od_query_page_support_rich_filters_sorting_and_pagination() {
    let dir = TempDirGuard::new("tq-rich");
    let (db, ids) = seed_rich_fixture(&dir).await;
    let id0 = ids[0];
    let id1 = ids[1];
    let id2 = ids[2];
    let id3 = ids[3];
    let id4 = ids[4];

    // 1. Scalar shorthand, numeric range, in/not_in, LIKE escaping (%/_), starts_with, exists, bool.
    let tpl_filters = format!(
        "{{% set s = od_query('product', where={{'sku': 'BASIC_1'}}) %}}\
         {{% set r = od_query('product', where={{'price': {{'gte': 20, 'lte': 60}}}}, sort='field:price:asc') %}}\
         {{% set pct = od_query('product', where={{'sku': {{'contains': 'PRO_100%'}}}}) %}}\
         {{% set sw = od_query('product', where={{'sku': {{'starts_with': 'BASIC_'}}}}) %}}\
         {{% set ex = od_query('product', where={{'price': {{'exists': false}}}}) %}}\
         {{% set bs = od_query('product', where={{'in_stock': {{'eq': false}}}}) %}}\
         {{% set inc = od_query('product', include_ids=[{id0}, {id1}, {id2}], exclude_ids=[{id1}], sort='title_desc') %}}\
         {{% set empty_inc = od_query('product', include_ids=[]) %}}\
         {{{{ s[0].title }}}}|{{{{ r | map(attribute='title') | join(',') }}}}|{{{{ pct | length }}}}:{{{{ pct[0].slug }}}}|{{{{ sw[0].slug }}}}|{{{{ ex | length }}}}:{{{{ ex[0].slug }}}}|{{{{ bs | length }}}}|{{{{ inc | map(attribute='title') | join(',') }}}}|{{{{ empty_inc | length }}}}"
    );
    let (out, _) = render_with_bridge(new_public_bridge(db.clone()), &tpl_filters).unwrap();
    assert_eq!(
        out,
        "Gamma|Beta,Gamma|1:prod-0|prod-2|1:prod-4|2|Gamma,Alpha|0"
    );

    // 2. NULLS LAST on numeric field sort + limit > 100 (150) + in/not_in.
    let tpl_sort = format!(
        "{{% set all_sorted = od_query('product', limit=160, sort='field:price:asc') %}}\
         {{% set subset = od_query('product', include_ids=[{id0}, {id1}, {id2}, {id3}, {id4}], sort='title_desc') %}}\
         {{% set in_list = od_query('product', where={{'sku': {{'in': ['BASIC_1', 'PRO_200']}}}}, sort='field:price:asc') %}}\
         {{% set not_in_list = od_query('product', include_ids=[{id0}, {id2}, {id3}], where={{'sku': {{'not_in': ['BASIC_1', 'PRO_200']}}}}) %}}\
         {{{{ all_sorted | length }}}}:{{{{ all_sorted[0].slug }}}}:{{{{ (all_sorted | last).slug }}}}|{{{{ subset | map(attribute='title') | join(',') }}}}|{{{{ in_list | length }}}}|{{{{ not_in_list[0].slug }}}}"
    );
    let (out_sort, _) = render_with_bridge(new_public_bridge(db.clone()), &tpl_sort).unwrap();
    assert_eq!(
        out_sort,
        "155:prod-0:prod-4|Omega,Gamma,Delta,Beta,Alpha|2|prod-0"
    );

    // 3. Random sort bypasses cached_or_query across two identical calls in one render.
    let tpl_rand = "{% set a = od_query('product', limit=50, sort='random') | map(attribute='id') | list %}\
                    {% set b = od_query('product', limit=50, sort='random') | map(attribute='id') | list %}\
                    {{ 'true' if a == b else 'false' }}";
    let (out_rand, _) = render_with_bridge(new_public_bridge(db.clone()), tpl_rand).unwrap();
    assert_eq!(out_rand, "false");

    // 4. od_query_page pagination metadata + empty include_ids short-circuit.
    let tpl_page = "{% set p = od_query_page('product', page=2, per_page=60, sort='id_asc') %}\
                    {% set pe = od_query_page('product', include_ids=[]) %}\
                    {{ p.items | length }}/{{ p.total }}/{{ p.page }}/{{ p.per_page }}/{{ p.total_pages }}/{{ 'true' if p.has_prev else 'false' }}/{{ 'true' if p.has_next else 'false' }}|{{ pe.items | length }}/{{ pe.total }}";
    let (out_page, _) = render_with_bridge(new_public_bridge(db.clone()), tpl_page).unwrap();
    assert_eq!(out_page, "60/155/2/60/3/true/true|0/0");
}
