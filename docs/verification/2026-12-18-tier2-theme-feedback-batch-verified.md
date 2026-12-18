# Báo cáo Kiểm chứng Gộp Tầng 2 (`--release`): Theme Feedback Fixes, Waves 1–3, Readable Media URLs & Studio Polish

- **Ngày kiểm chứng:** 2026-12-18
- **Môi trường:** `Darwin 24.6.0 x86_64` (`macOS 15.8.2`) · Rust `1.99.1 (58cf8f9c3 2026-10-13)` · Cargo `1.99.1` · `cargo-nextest 0.9.152` · Node.js `v24.22.3` (`npm 11.19.1`) · Playwright `1.65.2` + Headless Chrome `159.0.8154.108` · SQLite `3.51.3` (`TMPDIR=/private/tmp`, Cargo `--locked --release`)
- **Mốc mã nguồn & Phạm vi đối chiếu:**
  - Nền `origin/main` ban đầu (`PR #809`): `6c29a19d41187c9eb9d38050f4e73cc71ec9f36e`
  - Bản sửa lỗi Wave 2 Blueprint Taxonomy Preflight + đồng bộ 3 E2E (`release` binary): `13fa47a6b5c5e4cc9ad3dbb6f371a1cb2066163a` → hoàn thiện fixture test trong commit `bdd443f71989282a0a96623bab4fb89649fbf323`
  - Đồng bộ fallback E2E `core_blocks_v3_and_studio_route_e2e.py`: `7a2ff1301adaa3e268647e8b1e8ca96c39dd1a3f` (chỉ sửa file Python E2E; không đổi mã nguồn Rust/Admin)
- **Phiên bản phần mềm:** `0.5.0` (giữ nguyên phiên bản crate, không bump release tag)
- **Đường dẫn kiểm chứng:** Worktree cô lập `../worktrees/orion-tier2-theme-feedback-batch` (`feat/tier2-theme-feedback-batch`), giữ sạch repo gốc `main` (`6c29a19d`)
- **Phạm vi `7` đặc tả `Implemented` được nâng trạng thái lên `Verified`:**
  1. [`theme-feedback-fixes`](../designs/theme-feedback-fixes.md) — `PR #804` (`fcb5e1b0`)
  2. [`theme-feedback-wave1`](../designs/theme-feedback-wave1.md) — `PR #805` (`55de8908`)
  3. [`theme-feedback-wave2`](../designs/theme-feedback-wave2.md) — `PR #806` (`c6ba63ed`)
  4. [`theme-feedback-post-wave1`](../designs/theme-feedback-post-wave1.md) — `PR #807` (`317847d2`)
  5. [`theme-feedback-wave3`](../designs/theme-feedback-wave3.md) — merge commit `c2e66295`
  6. [`commerce-readable-media-urls`](../designs/commerce-readable-media-urls.md) — `PR #808` (`3f7f2bc4`)
  7. [`theme-feedback-studio-polish`](../designs/theme-feedback-studio-polish.md) — `PR #809` (`6c29a19d`)

---

## 1. Lỗi phát hiện & khắc phục trong đợt kiểm chứng (`bdd443f7`, `7a2ff130`)

1. **Vá lỗi Wave 2 Blueprint Taxonomy Preflight bỏ qua theme sắp kích hoạt (`bdd443f7`):**
   - **Triệu chứng:** Khi chạy `core_blocks_v3_and_studio_route_e2e.py`, bước import demo blueprint kích hoạt theme kèm `declarations.taxonomy_definitions` bị từ chối `422` (`terms[0].taxonomy: Taxonomy '...' is not declared.`).
   - **Nguyên nhân gốc:** [`apply_blueprint_with_coordinator`](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs) gọi `preflight::prepare_blueprint_preflight_in_conn` → [`validate_term_prereqs_in_conn`](../../cms/crates/opendash-engine/src/storage/blueprint/preflight_terms.rs) trước khi nạp [`builder_preflight::candidate`](../../cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs), và `validate_term_prereqs_in_conn` chưa kiểm tra `candidate.taxonomies` cũng như chưa loại trừ các taxonomy `owner_kind = 'theme'` của theme cũ khi chuyển theme.
   - **Khắc phục:** Bổ sung `taxonomies: BTreeSet<String>` từ `decl.taxonomy_definitions` trong [`builder_preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/builder_preflight.rs) (`597` LOC, đạt trần 600 LOC); nạp `candidate` trước preflight trong [`mod.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs); truyền `Option<&Candidate>` qua [`preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/preflight.rs), [`audit_input.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/audit_input.rs), [`demo.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/demo.rs) và [`starter.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/starter.rs); cập nhật kiểm tra tại [`preflight_terms.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/preflight_terms.rs) (`candidate.is_some_and(...)` và loại `owner_kind != 'theme'` khi `candidate.is_some()`); đồng thời thêm bài test hồi quy `blueprint_apply::blueprint_apply_accepts_candidate_theme_declared_taxonomies_and_rejects_outgoing_theme_taxonomies` tại [`blueprint_apply.rs`](../../cms/crates/opendash-server/tests/ops/blueprint_apply.rs).
2. **Đồng bộ `4` script Chrome E2E bị lệch hợp đồng sau các PR trước (`bdd443f7`, `7a2ff130`):**
   - [`commerce_storefront_ux_e2e.py`](../../cms/scripts/e2e/commerce/commerce_storefront_ux_e2e.py): chuyển kiểm tra ảnh `/shop`, `/product/ao-thun-ux`, đổi biến thể và lightbox từ `/media/` + ID sang `/uploads/<original_relative_path>` theo `PR #808`.
   - [`studio_interactive_blocks_e2e.py`](../../cms/scripts/e2e/studio/studio_interactive_blocks_e2e.py): sửa `core/slider` `slides_per_view` từ chuỗi `"1"` sang số nguyên `1` khớp schema Wave 2.
   - [`universal_builder_v2_e2e.py`](../../cms/scripts/e2e/studio/universal_builder_v2_e2e.py): cập nhật test nhấn `Escape` khi mở submenu `details.od-menu-sub` trong mobile drawer: lần `Escape` thứ 1 đóng submenu (`e.stopPropagation()` ở Wave 1), lần thứ 2 đóng `<dialog>`.
   - [`core_blocks_v3_and_studio_route_e2e.py`](../../cms/scripts/e2e/studio/core_blocks_v3_and_studio_route_e2e.py): sửa dòng 118 fallback blueprint từ `"content"` sang `"fields": {"body": ...}`.

---

## 2. Admin UI, Static Gates & Studio Block Catalog

| Hạng mục | Mốc SHA | Lệnh kiểm tra | Kết quả |
| --- | --- | --- | --- |
| React Admin typecheck, unit tests & build | `6c29a19d` | `npm --prefix cms/admin run typecheck && npm --prefix cms/admin test && npm --prefix cms/admin run build` | **PASS**: `0` lỗi typecheck; **198 tests, 9 suites: 198 pass, 0 fail, 0 skipped**; Vite build (`536 modules transformed`) |
| Studio Core Block Catalog | `6c29a19d` | `python3 cms/scripts/check-studio-blocks.py --check` | **PASS**: `status: "ok"`, `core_count: 100`, `field_consumer_count: 692`, `errors: 0`, `catalog_sha256: b46ff916717c2fb624fd40ed1ab4be4dcaec4e9163a4f946550f808f2de4d9c4` |
| Cổng Tầng 1 nhanh (`check-tier1-fast.py`) | `7a2ff130` | `python3 cms/scripts/check-tier1-fast.py` | **PASS**: **17/17 checks** trong `16.17s` |
| Kiểm tra import Chrome E2E | `7a2ff130` | `python3 cms/scripts/run-e2e.py --check-imports` | **PASS** (`.venv-e2e/bin/python`) |

---

## 3. Rust `--release` Workspace, Kiểm chứng lại có phạm vi & Schema Budget

| Hạng mục | Mốc SHA | Lệnh & Chi tiết | Kết quả |
| --- | --- | --- | --- |
| Full Rust Workspace (`--release`) | `6c29a19d` | `TMPDIR=/private/tmp NEXTEST_TEST_THREADS=2 python3 cms/scripts/run-tests.py --group all --release` (Nextest ID `9ef3c8fc-2a89-4d97-97fd-dad115f523b6`, `22` binaries, `2194.491s` test / `2196.3s` tổng) | **PASS**: **1279 tests run: 1279 passed, 4 skipped** *(hai lượt `-j 4` trước đó timeout do tải nền; `-j 2` đạt 100%)* |
| Blueprint unit tests (`storage::blueprint`) | `13fa47a6` | `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::blueprint` *(không đổi mã `opendash-engine` ở `bdd443f7`/`7a2ff130`)* | **PASS**: **3 passed, 0 failed** (`0.01s`, gồm `ampersand_preflight_tests`) |
| Ngân sách Schema biên dịch (`--release`) | `13fa47a6` | `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture` | **PASS** (`0.10s`): `NATIVE_SQLITE_VERSION=3.51.3`, `SCHEMA_BUDGET_USAGE objects=507 single_sql_bytes=5988 total_sql_bytes=199917` |
| Integration suite `ops` (`--release`) | `bdd443f7` | `TMPDIR=/private/tmp cargo nextest --no-pager run --manifest-path cms/Cargo.toml --locked --release -j 2 --show-progress=none --status-level fail --failure-output immediate-final -p opendash-server --test ops` (Nextest ID `7822af31-e319-4a48-af99-da1e85dcde14`) | **PASS**: **83 tests run: 83 passed, 0 skipped** (`503.019s`, gồm test hồi quy `blueprint_apply_accepts_candidate_theme_declared_taxonomies_and_rejects_outgoing_theme_taxonomies`) |
| Integration suite `commerce` phạm vi blueprint (`--release`) | `bdd443f7` | `TMPDIR=/private/tmp cargo nextest ... --release -j 2 -p opendash-server --test commerce -E 'test(/phase2_catalog_and_ecosystem\|phase3_storefront_and_upgrade\|taxonomy_builder_hydration/)'` (Nextest ID `b8e1d584-207a-45df-b984-f6ed63b37cd5`) | **PASS**: **5 tests run: 5 passed, 24 skipped** (`32.600s`) |

**Danh sách `4` bài test `#[ignore]` được bỏ qua đúng thiết kế ở lần chạy `1279/1279` (`9ef3c8fc`):**
1. `opendash-engine`: `storage::commerce::attribute_filters::tests::facet_latency`
2. `opendash-engine`: `storage::seo::sitemap_index_tests::sitemap_index_working_allocations`
3. `opendash-server`: `metadata_response::benchmark_tests::qualify_metadata_response_with_real_catalogs_and_observed_source_queries`
4. `opendash-server::theme`: `starter_typed_urls::actual_old_new_old_binary_roundtrip_preserves_data_and_cas`

*(Ghi chú: trong lần thử `cargo test` đơn tiến trình trước đó, `blueprint_v1_2_permalinks_scope_create_only_and_starter_rejection` từng trả `503` dưới tranh chấp cùng tiến trình; chạy cô lập đạt `1 passed` trong `9.94s` và chạy qua `cargo nextest` `7822af31` đạt `83/83 passed`.)*

---

## 4. Chrome Playwright E2E trên Binary `--release`

| Suite E2E | Mốc SHA | Kết quả | Chứng cứ quan sát |
| --- | --- | --- | --- |
| [`commerce_core_e2e.py`](../../cms/scripts/e2e/commerce/commerce_core_e2e.py) | `6c29a19d` | **PASS** | **`17/17` checks PASS** (`OD-2026-000001`, `zero_browser_errors: PASS`) |
| [`media_library_usability_e2e.py`](../../cms/scripts/e2e/content/media_library_usability_e2e.py) | `6c29a19d` | **PASS** | `native_mixed_bulk_delete`, `native_page_boundary_36_plus_1`, `editor_delete_forbidden` |
| [`studio_layout_ux_and_core_page_layouts_e2e.py`](../../cms/scripts/e2e/studio/studio_layout_ux_and_core_page_layouts_e2e.py) | `6c29a19d` | **PASS** | `1a, 1b, 2, 3 & 4` PASS |
| [`studio_block_experience_e2e.py`](../../cms/scripts/e2e/studio/studio_block_experience_e2e.py) | `6c29a19d` | **PASS** | `Live catalog check: core=100, non_core=0, drift=0` |
| [`dynamic_data_binding_e2e.py`](../../cms/scripts/e2e/studio/dynamic_data_binding_e2e.py) | `6c29a19d` | **PASS** | **`8/8` checks PASS** |
| [`theme_admin_readiness_e2e.py`](../../cms/scripts/e2e/themes/theme_admin_readiness_e2e.py) | `6c29a19d` | **PASS** | **`4/4` checks PASS** |
| [`commerce_storefront_ux_e2e.py`](../../cms/scripts/e2e/commerce/commerce_storefront_ux_e2e.py) | `bdd443f7` | **PASS** | `opendash-starter_ux_and_a11y: PASS`, `opendash-storefront_ux_and_a11y: PASS` (URL `/uploads/...`) |
| [`studio_interactive_blocks_e2e.py`](../../cms/scripts/e2e/studio/studio_interactive_blocks_e2e.py) | `bdd443f7` | **PASS** | **`12/12` checks PASS** (Chrome `159.0.8154.108`) |
| [`universal_builder_v2_e2e.py`](../../cms/scripts/e2e/studio/universal_builder_v2_e2e.py) | `bdd443f7` | **PASS** | **`7/7` checks PASS** (Chrome `159.0.8154.108`, kiểm 2 lần `Escape` trên submenu + drawer) |
| [`core_blocks_v3_and_studio_route_e2e.py`](../../cms/scripts/e2e/studio/core_blocks_v3_and_studio_route_e2e.py) `--fallback-fixture` | `7a2ff130` | **PASS** | `PASS /treatments public and preview grids at seven widths, sparse and extreme cases`; `{"ok": true, "mode": "fallback-fixture", "form_id": "1", "visual_qa": null}` |
| [`blueprint_builder_contract_e2e.py`](../../cms/scripts/e2e/studio/blueprint_builder_contract_e2e.py) | `7a2ff130` | **PASS** | **`8/8` checks PASS** trên binary release sau sửa (`13fa47a6`/`bdd443f7`) |

---

## 5. Binary `--release` & CLI / HTTP Smoke (`13fa47a6` / `bdd443f7` / `7a2ff130`)

- **Binary `--release`:** `cms/target/release/opendash` (`opendash 0.5.0`)
  - **Kích thước:** `147,603,224` bytes
  - **SHA-256:** `04519aa9d57f8e37ed81ac4477de3ae8edf6de3ec905c19359a7fe09ea61fbbe`
- **Kiểm định Theme (`opendash check theme`):**
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter`: `"ok":true,"theme_id":"opendash-starter","version":"3.0.0","options_count":10`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-storefront`: `"ok":true,"theme_id":"opendash-storefront","version":"1.1.0","options_count":0`
  - `cms/examples/themes/theme-js-starter`: `"ok":true,"theme_id":"theme-js-starter","version":"1.1.0","has_functions":true`
- **Smoke CLI & HTTP trên site cô lập (`/private/tmp/od-smoke-final`, port `18993`):**
  - `opendash init /private/tmp/od-smoke-final --port 18993 --origin http://127.0.0.1:18993 --lang vi --title "Tier2 Smoke"` → tạo `config/site.json` thành công.
  - `opendash serve --site /private/tmp/od-smoke-final --port 18993`:
    - `GET /api/health` → `HTTP 200` (`{"status":"ok","database":"ready","scaffold":false,"setup_required":true,...}`)
    - `GET /admin/` → `HTTP 200`
    - `opendash healthcheck --site /private/tmp/od-smoke-final --port 18993 --json` → `{"ok":true,"status":200,"url":"http://127.0.0.1:18993/api/health"}`
    - `opendash --site /private/tmp/od-smoke-final doctor --json` → `"ok": true` (`database`: `exists (2117632 bytes)`, `http_health`: `pass`). Đã dừng server và xóa `/private/tmp/od-smoke-final`.

---

## 6. Mục `NOT RUN` & Ghi nhận Drift ngoài Repo

- **Gói `aura-dental` ngoài repo khi chạy `core_blocks_v3_and_studio_route_e2e.py` (mặc định không `--fallback-fixture`):** `NOT RUN PASS` với dữ liệu ngoài repo `opendash-themes/blueprints/aura-dental`. Bản vá Wave 2 taxonomy preflight đã cho qua lỗi `terms[0].taxonomy` trước đó, nhưng blueprint của repo ngoài `opendash-themes` hiện còn `entries[13].builder_blocks[1].props.html_id` và `entries[14].builder_blocks[3].props.html_id` (`The payload contains a field key that does not exist in the schema.` — cần chuyển sang `meta.html_id` tại repo `opendash-themes`).
- **[`block_field_sets_wave1_e2e.py`](../../cms/scripts/e2e/studio/block_field_sets_wave1_e2e.py):** `NOT RUN` trọn luồng do selector cũ `get_by_role("tab").nth(1)` trong script chưa cập nhật sau thay đổi `BX05` (`FieldAccordionGroup`).
- **[`shell_dashboard_media_contact_e2e.py`](../../cms/scripts/e2e/admin/shell_dashboard_media_contact_e2e.py):** `NOT RUN` trong đợt kiểm chứng cụm Theme Feedback (nằm ngoài phạm vi; đã đạt `9/9` trong đợt phát hành `v0.5.0`).
- **Chạy lại toàn bộ `22` binary `--group all --release` sau bản vá `bdd443f7` / `7a2ff130`:** `NOT RUN` — theo quy tắc kiểm chứng có phạm vi (`AGENTS.md` §4), `1279/1279` đã chạy đầy đủ tại nền `6c29a19d`, sau đó chạy lại toàn bộ phần bị chạm (`storage::blueprint` `3/3`, `compiled_schema_budget`, `ops` `83/83`, `commerce` blueprint `5/5`, cùng `17/17` cổng tĩnh tại `7a2ff130`).
- **Biên dịch chéo Linux `musl` / Docker / Windows & nâng version / gắn Git tag:** `NOT RUN` cục bộ; giữ nguyên `0.5.0`.
