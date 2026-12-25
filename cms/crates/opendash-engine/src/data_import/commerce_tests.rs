use std::io::Write;

use axum::http::StatusCode;
use opendash_core::commerce::CurrencyConfig;
use opendash_core::import::{
    CommerceParseError, CommerceRunOptions, CommerceWeightUnit, parse_shopee_export_rows,
    parse_shopify_csv_bytes, parse_woocommerce_csv_bytes,
};
use zip::write::SimpleFileOptions;

use super::tests::engine_test_state;
use super::xlsx_zip::read_shopee_xlsx_bytes;
use super::{imports_staging_dir, spawn_data_import_worker};
use crate::auth::{AuthMethod, AuthUser, Role, SessionContext};
use crate::storage::commerce::toggle_commerce;
use crate::storage::data_import::rollback_commerce::test_support as cdb;
use crate::storage::data_import::{
    ERR_COMMERCE_DISABLED, ERR_CURRENCY_CHANGED, StagedCommerceJobCreateInput,
    analyze_commerce_preflight, check_import_preflight_eligibility, get_import_job_detail,
    insert_staged_commerce_job, rollback_import_job, sha256_hex_bytes,
    start_import_job_generic_cas,
};

fn test_admin_ctx(user_id: i64) -> SessionContext {
    SessionContext {
        user: AuthUser {
            id: user_id,
            username: "admin_test".into(),
            role: Role::Admin,
            email: None,
            totp_enabled: false,
            hub_mode_enabled: false,
        },
        session_id: "sess-test".into(),
        mfa_setup_only: false,
        csrf_token: "csrf-test".into(),
        token_hash: "hash-test".into(),
        auth_method: AuthMethod::CookieSession,
        token_id: None,
        token_prefix: None,
        bearer_scopes: None,
    }
}

fn build_zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut cur = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut cur);
        let opts = SimpleFileOptions::default();
        for (name, data) in entries {
            w.start_file(*name, opts).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }
    cur.into_inner()
}

fn make_shopee_xlsx_with_guide_and_template() -> Vec<u8> {
    let wb = br#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Instructions" sheetId="1" r:id="rId1"/><sheet name="Template" sheetId="2" r:id="rId2"/></sheets></workbook>"#;
    let rels = br#"<?xml version="1.0" encoding="UTF-8"?><Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#;
    let s1 = br#"<?xml version="1.0" encoding="UTF-8"?><worksheet><sheetData><row r="1"><c t="inlineStr"><is><t>Welcome Guide</t></is></c></row></sheetData></worksheet>"#;
    let s2 = br#"<?xml version="1.0" encoding="UTF-8"?><worksheet><sheetData>
        <row r="1"><c t="inlineStr"><is><t>et_title_product_id</t></is></c><c t="inlineStr"><is><t>ps_product_name</t></is></c><c t="inlineStr"><is><t>et_title_variation_name</t></is></c><c t="inlineStr"><is><t>ps_sku_short</t></is></c><c t="inlineStr"><is><t>ps_price</t></is></c><c t="inlineStr"><is><t>ps_stock</t></is></c></row>
        <row r="2"><c><v>9001.0</v></c><c t="inlineStr"><is><t>Shopee Bag</t></is></c><c t="inlineStr"><is><t>Black</t></is></c><c t="inlineStr"><is><t>SHP-BLK</t></is></c><c><v>199000.0</v></c><c><v>12</v></c></row>
        <row r="3"><c><v>9001.0</v></c><c t="inlineStr"><is><t>Shopee Bag</t></is></c><c t="inlineStr"><is><t>Beige</t></is></c><c t="inlineStr"><is><t>SHP-BGE</t></is></c><c><v>209000.0</v></c><c><v>5</v></c></row>
    </sheetData></worksheet>"#;
    build_zip_bytes(&[
        ("xl/workbook.xml", wb),
        ("xl/_rels/workbook.xml.rels", rels),
        ("xl/worksheets/sheet1.xml", s1),
        ("xl/worksheets/sheet2.xml", s2),
    ])
}

#[test]
fn xlsx_zip_guards_bomb_traversal_xxe_and_probes_multi_sheet() {
    let trav = build_zip_bytes(&[("../evil.xml", b"<a/>")]);
    assert!(matches!(
        read_shopee_xlsx_bytes(&trav),
        Err(CommerceParseError::XlsxInvalid(_))
    ));

    let many: Vec<(String, &'static [u8])> = (0..130)
        .map(|i| (format!("f{i}.xml"), &b"<a/>"[..]))
        .collect();
    let refs: Vec<(&str, &[u8])> = many.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    assert!(matches!(
        read_shopee_xlsx_bytes(&build_zip_bytes(&refs)),
        Err(CommerceParseError::QuotaExceeded(_))
    ));

    let evil_wb = br#"<?xml version="1.0"?><!DOCTYPE workbook [<!ENTITY x "a">]><workbook/>"#;
    let xxe = build_zip_bytes(&[
        ("xl/workbook.xml", evil_wb),
        ("xl/_rels/workbook.xml.rels", b"<Relationships/>"),
    ]);
    assert_eq!(
        read_shopee_xlsx_bytes(&xxe),
        Err(CommerceParseError::EntityForbidden)
    );

    let valid = make_shopee_xlsx_with_guide_and_template();
    let rows = read_shopee_xlsx_bytes(&valid).unwrap();
    let cat = parse_shopee_export_rows(
        &rows,
        &CurrencyConfig::vnd_default(),
        CommerceWeightUnit::Grams,
        true,
    )
    .unwrap();
    assert_eq!(cat.products.len(), 1);
    assert_eq!(cat.products[0].variants.len(), 2);
}

#[tokio::test]
async fn commerce_guards_savepoint_swaps_inventory_builder_and_rollback() {
    let (root, state) = engine_test_state("commerce-e2e").await;
    let admin_id = crate::storage::data_import::source_map::test_support::seed_admin_user(
        &state.db,
        "admin_test",
    )
    .await;
    cdb::seed_admin_session(&state.db, admin_id, "hash-test").await;

    let dis = check_import_preflight_eligibility(&state.db, Some(&state.coordinator), "vi", true)
        .await
        .unwrap_err();
    assert_eq!(dis.0, StatusCode::CONFLICT);
    assert_eq!(dis.1, ERR_COMMERCE_DISABLED);

    toggle_commerce(&state.db, &test_admin_ctx(admin_id), true)
        .await
        .unwrap();
    check_import_preflight_eligibility(&state.db, Some(&state.coordinator), "vi", true)
        .await
        .unwrap();

    let wc1 = concat!(
        "ID,Type,SKU,Name,Published,Regular price,Stock,Categories,Parent,Position,Attribute 1 name,Attribute 1 value(s)\n",
        "10,variable,AO-ROOT,Áo Hai Nhánh,1,, ,\"Nam > Áo, Nữ > Áo\",,,Size,\"S, M\"\n",
        "11,variation,SKU-A,Áo S,1,150.000,10,,10,1,Size,S\n",
        "12,variation,SKU-B,Áo M,1,160.000,20,,10,2,Size,M\n",
        "20,simple,SHARED-1,Quần 1,1,200.000,8,Nam > Quần,,,,\n",
        "21,simple,SHARED-1,Quần Trùng SKU,1,210.000,4,Nữ > Quần,,,,\n"
    ).as_bytes().to_vec();

    let vnd = CurrencyConfig::vnd_default();
    let parsed1 = parse_woocommerce_csv_bytes(&wc1, &vnd, CommerceWeightUnit::Grams, true).unwrap();
    let mut conn = state.db.acquire().await.unwrap();
    let pre1 = analyze_commerce_preflight(&mut conn, "woocommerce_csv", &parsed1, &vnd, "vi", None)
        .await
        .unwrap();
    drop(conn);
    assert_eq!(pre1.resolved_source_scope, "default");
    assert_eq!(pre1.counts.sku_collisions, 1);

    let (mut cs, cver) = crate::storage::settings::get_commerce_settings(&state.db)
        .await
        .unwrap();
    cs.currency = CurrencyConfig::usd_default();
    crate::storage::settings::save_commerce_settings(
        &state.db,
        &test_admin_ctx(admin_id),
        cver,
        &cs,
    )
    .await
    .unwrap();

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let worker =
        spawn_data_import_worker(state.clone(), state.data_import_wakeup.clone(), shutdown_rx);

    let dir = imports_staging_dir(state.coordinator.paths());
    std::fs::create_dir_all(&dir).unwrap();
    let jid1 = format!("{:064x}", 301);
    std::fs::write(dir.join(format!("{jid1}.wc.csv")), &wc1).unwrap();
    let job1 = insert_staged_commerce_job(
        &state.db,
        &StagedCommerceJobCreateInput {
            id: jid1.clone(),
            source_kind: "woocommerce_csv".into(),
            source_scope: "default".into(),
            target_locale: "vi".into(),
            actor_user_id: Some(admin_id),
            original_filename: "wc1.csv".into(),
            file_sha256: sha256_hex_bytes(&wc1),
            file_bytes: wc1.len() as i64,
            staged_rel_path: format!("{jid1}.wc.csv"),
            preflight: pre1.clone(),
        },
    )
    .await
    .unwrap()
    .0;

    let curr_err = start_import_job_generic_cas(
        &state.db,
        &jid1,
        job1.version,
        None,
        Some(CommerceRunOptions::default()),
    )
    .await
    .unwrap_err();
    assert_eq!(curr_err.0, StatusCode::CONFLICT);
    assert_eq!(curr_err.1, ERR_CURRENCY_CHANGED);

    let (mut cs2, cver2) = crate::storage::settings::get_commerce_settings(&state.db)
        .await
        .unwrap();
    cs2.currency = vnd.clone();
    crate::storage::settings::save_commerce_settings(
        &state.db,
        &test_admin_ctx(admin_id),
        cver2,
        &cs2,
    )
    .await
    .unwrap();

    let q1 = start_import_job_generic_cas(
        &state.db,
        &jid1,
        job1.version,
        None,
        Some(CommerceRunOptions {
            sideload_images: false,
            ..Default::default()
        }),
    )
    .await
    .unwrap();
    assert_eq!(q1.state, "queued");
    state.data_import_wakeup.wake();
    let d1 = poll_done(&state, &jid1).await;
    assert_eq!(d1.state, "succeeded", "err: {:?}", d1.error_message);
    assert_eq!(d1.summary.as_ref().unwrap().entries_created, 3);
    assert!(
        d1.warnings
            .iter()
            .any(|w| w.code == "sku_collision_cleared")
    );

    assert_eq!(cdb::count_cat_by_name(&state.db, "Áo").await, 2);
    let p21_id = cdb::mapped_entry_id(&state.db, "product:21").await;
    assert_eq!(cdb::variant_sku(&state.db, p21_id).await, None);

    let p10_id = cdb::mapped_entry_id(&state.db, "product:10").await;
    cdb::set_entry_builder_mode(&state.db, p10_id, "{\"mode\":\"builder\"}").await;

    let wc2 = concat!(
        "ID,Type,SKU,Name,Published,Regular price,Stock,Categories,Parent,Position,Attribute 1 name,Attribute 1 value(s)\n",
        "10,variable,AO-ROOT,Changed Title Ignored On Builder,1,, ,\"Nam > Áo\",,,Size,\"S, M, L\"\n",
        "11,variation,SKU-B,Áo S,1,155.000,999,,10,1,Size,S\n",
        "12,variation,SKU-A,Áo M,1,165.000,999,,10,2,Size,M\n",
        "13,variation,SKU-L,Áo L,1,175.000,3,,10,3,Size,L\n"
    ).as_bytes().to_vec();
    let parsed2 = parse_woocommerce_csv_bytes(&wc2, &vnd, CommerceWeightUnit::Grams, true).unwrap();
    let mut conn = state.db.acquire().await.unwrap();
    let pre2 = analyze_commerce_preflight(&mut conn, "woocommerce_csv", &parsed2, &vnd, "vi", None)
        .await
        .unwrap();
    drop(conn);

    let jid2 = format!("{:064x}", 302);
    std::fs::write(dir.join(format!("{jid2}.wc.csv")), &wc2).unwrap();
    let job2 = insert_staged_commerce_job(
        &state.db,
        &StagedCommerceJobCreateInput {
            id: jid2.clone(),
            source_kind: "woocommerce_csv".into(),
            source_scope: "default".into(),
            target_locale: "vi".into(),
            actor_user_id: Some(admin_id),
            original_filename: "wc2.csv".into(),
            file_sha256: sha256_hex_bytes(&wc2),
            file_bytes: wc2.len() as i64,
            staged_rel_path: format!("{jid2}.wc.csv"),
            preflight: pre2,
        },
    )
    .await
    .unwrap()
    .0;
    start_import_job_generic_cas(
        &state.db,
        &jid2,
        job2.version,
        None,
        Some(CommerceRunOptions {
            sideload_images: false,
            update_inventory: false,
            ..Default::default()
        }),
    )
    .await
    .unwrap();
    state.data_import_wakeup.wake();
    let d2 = poll_done(&state, &jid2).await;
    assert_eq!(d2.state, "succeeded", "err2: {:?}", d2.error_message);

    assert!(
        cdb::entry_values_json(&state.db, p10_id)
            .await
            .contains("builder")
    );
    assert_eq!(cdb::variant_stock_by_opt1(&state.db, p10_id, "S").await, 10);

    let rb2 = rollback_import_job(
        &state.db,
        &jid2,
        Some(admin_id),
        "admin_test",
        d2.version,
        true,
    )
    .await
    .unwrap();
    assert_eq!(rb2.rollback_summary.as_ref().unwrap().variants_deleted, 1);
    assert_eq!(cdb::count_variants(&state.db, p10_id).await, 2);
    assert_eq!(cdb::product_kind(&state.db, p10_id).await, "variable");

    let p20_id = cdb::mapped_entry_id(&state.db, "product:20").await;
    cdb::attach_digital_file(&state.db, p20_id).await;
    let rb1 = rollback_import_job(
        &state.db,
        &jid1,
        Some(admin_id),
        "admin_test",
        d1.version,
        true,
    )
    .await
    .unwrap();
    assert_eq!(rb1.rollback_summary.as_ref().unwrap().entries_deleted, 1);
    assert_eq!(
        rb1.rollback_summary
            .as_ref()
            .unwrap()
            .entries_skipped_protected,
        2
    );
    assert!(
        rb1.warnings
            .iter()
            .any(|w| w.code == "rollback_product_has_digital_files")
    );
    assert!(
        rb1.warnings
            .iter()
            .any(|w| w.code == "rollback_entry_modified_by_later_job")
    );

    let _ = shutdown_tx.send(true);
    let _ = worker.await;
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn shopify_csv_worker_reimport_preserves_inventory_and_rolls_back() {
    let (root, state) = engine_test_state("shopify-e2e").await;
    let admin_id = crate::storage::data_import::source_map::test_support::seed_admin_user(
        &state.db,
        "admin_test",
    )
    .await;
    cdb::seed_admin_session(&state.db, admin_id, "hash-test").await;
    toggle_commerce(&state.db, &test_admin_ctx(admin_id), true)
        .await
        .unwrap();
    let (mut cs, cver) = crate::storage::settings::get_commerce_settings(&state.db)
        .await
        .unwrap();
    let vnd = CurrencyConfig::vnd_default();
    cs.currency = vnd.clone();
    crate::storage::settings::save_commerce_settings(
        &state.db,
        &test_admin_ctx(admin_id),
        cver,
        &cs,
    )
    .await
    .unwrap();

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let worker =
        spawn_data_import_worker(state.clone(), state.data_import_wakeup.clone(), shutdown_rx);
    let dir = imports_staging_dir(state.coordinator.paths());
    std::fs::create_dir_all(&dir).unwrap();

    let csv1 = concat!(
        "Handle,Title,Body (HTML),Product Category,Type,Tags,Published,Status,Gift Card,Option1 Name,Option1 Value,Variant SKU,Variant Grams,Variant Inventory Tracker,Variant Inventory Qty,Variant Price,Variant Compare At Price,Cost per item,Image Src,Image Position\n",
        "shopify-mug,Minimal Mug,<p>Ceramic</p>,Home > Kitchen,Mugs,\"mug, gift\",TRUE,active,FALSE,Title,Default Title,SHP-MUG-1,320,shopify,14,120.000,150.000,70.000,,\n",
        "shopify-tee,Shopify Tee,<p>Cotton</p>,Apparel > Tees,,summer,TRUE,active,FALSE,Size,S,SHP-TEE-S,200,shopify,9,180.000,,,,\n",
        "shopify-tee,,,,,,,,,,M,SHP-TEE-M,210,shopify,5,190.000,,,,\n"
    )
    .as_bytes()
    .to_vec();
    let parsed1 = parse_shopify_csv_bytes(&csv1, &vnd, true).unwrap();
    let mut conn = state.db.acquire().await.unwrap();
    let pre1 = analyze_commerce_preflight(&mut conn, "shopify_csv", &parsed1, &vnd, "vi", None)
        .await
        .unwrap();
    drop(conn);
    assert_eq!(pre1.counts.products, 2);
    assert_eq!(pre1.counts.simple_products, 1);
    assert_eq!(pre1.counts.variable_products, 1);

    let jid1 = format!("{:064x}", 401);
    std::fs::write(dir.join(format!("{jid1}.shopify.csv")), &csv1).unwrap();
    let job1 = insert_staged_commerce_job(
        &state.db,
        &StagedCommerceJobCreateInput {
            id: jid1.clone(),
            source_kind: "shopify_csv".into(),
            source_scope: "default".into(),
            target_locale: "vi".into(),
            actor_user_id: Some(admin_id),
            original_filename: "shopify1.csv".into(),
            file_sha256: sha256_hex_bytes(&csv1),
            file_bytes: csv1.len() as i64,
            staged_rel_path: format!("{jid1}.shopify.csv"),
            preflight: pre1,
        },
    )
    .await
    .unwrap()
    .0;

    start_import_job_generic_cas(
        &state.db,
        &jid1,
        job1.version,
        None,
        Some(CommerceRunOptions {
            sideload_images: false,
            update_inventory: true,
            ..Default::default()
        }),
    )
    .await
    .unwrap();
    state.data_import_wakeup.wake();
    let d1 = poll_done(&state, &jid1).await;
    assert_eq!(d1.state, "succeeded", "err1: {:?}", d1.error_message);
    assert_eq!(d1.summary.as_ref().unwrap().entries_created, 2);

    let tee_id = cdb::mapped_entry_id(&state.db, "product:shopify-tee").await;
    assert_eq!(cdb::product_kind(&state.db, tee_id).await, "variable");
    assert_eq!(cdb::variant_stock_by_opt1(&state.db, tee_id, "S").await, 9);

    let csv2 = concat!(
        "Handle,Title,Option1 Name,Option1 Value,Variant SKU,Variant Inventory Tracker,Variant Inventory Qty,Variant Price\n",
        "shopify-tee,Shopify Tee,Size,S,SHP-TEE-S,shopify,999,185.000\n",
        "shopify-tee,,Size,M,SHP-TEE-M,shopify,888,195.000\n"
    )
    .as_bytes()
    .to_vec();
    let parsed2 = parse_shopify_csv_bytes(&csv2, &vnd, true).unwrap();
    let mut conn2 = state.db.acquire().await.unwrap();
    let pre2 = analyze_commerce_preflight(&mut conn2, "shopify_csv", &parsed2, &vnd, "vi", None)
        .await
        .unwrap();
    drop(conn2);
    let jid2 = format!("{:064x}", 402);
    std::fs::write(dir.join(format!("{jid2}.shopify.csv")), &csv2).unwrap();
    let job2 = insert_staged_commerce_job(
        &state.db,
        &StagedCommerceJobCreateInput {
            id: jid2.clone(),
            source_kind: "shopify_csv".into(),
            source_scope: "default".into(),
            target_locale: "vi".into(),
            actor_user_id: Some(admin_id),
            original_filename: "shopify2.csv".into(),
            file_sha256: sha256_hex_bytes(&csv2),
            file_bytes: csv2.len() as i64,
            staged_rel_path: format!("{jid2}.shopify.csv"),
            preflight: pre2,
        },
    )
    .await
    .unwrap()
    .0;
    start_import_job_generic_cas(
        &state.db,
        &jid2,
        job2.version,
        None,
        Some(CommerceRunOptions {
            sideload_images: false,
            update_inventory: false,
            ..Default::default()
        }),
    )
    .await
    .unwrap();
    state.data_import_wakeup.wake();
    let d2 = poll_done(&state, &jid2).await;
    assert_eq!(d2.state, "succeeded", "err2: {:?}", d2.error_message);
    assert_eq!(cdb::variant_stock_by_opt1(&state.db, tee_id, "S").await, 9);

    let rb1 = rollback_import_job(
        &state.db,
        &jid1,
        Some(admin_id),
        "admin_test",
        d1.version,
        true,
    )
    .await
    .unwrap();
    assert_eq!(rb1.rollback_summary.as_ref().unwrap().entries_deleted, 1);
    assert_eq!(
        rb1.rollback_summary
            .as_ref()
            .unwrap()
            .entries_skipped_protected,
        1
    );

    let _ = shutdown_tx.send(true);
    let _ = worker.await;
    let _ = std::fs::remove_dir_all(&root);
}

async fn poll_done(
    state: &crate::state::AppState,
    job_id: &str,
) -> crate::storage::data_import::DataImportJobDetailDto {
    let mut d = get_import_job_detail(&state.db, job_id).await.unwrap();
    for _ in 0..80 {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        d = get_import_job_detail(&state.db, job_id).await.unwrap();
        if matches!(d.state.as_str(), "succeeded" | "failed" | "cancelled") {
            return d;
        }
    }
    d
}
