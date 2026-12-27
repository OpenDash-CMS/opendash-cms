# Báo cáo kiểm chứng

- [Đợt Kiểm chứng Tầng 2 (`--release`) & Chuẩn bị Phát hành `v0.8.0` (`main@682bb339` / `feat/release-v0-8-0`, 2026-12-27)](2026-12-27-v0-8-0-release-verified.md) · đồng bộ `0.8.0` trên `7` crates + `Cargo.lock`, nâng trạng thái `Verified` cho `data-import-wave1-wp`, `data-import-wave2-commerce`, `data-import-wave3-shopify`, `docs-and-legacy-hygiene`; `19/19` cổng Tầng 1 (`30` Admin unit test suites), `audit_licenses.py` (`582` inputs / `0` issues + `11/11` tests), Admin `555` modules, Rust `--release` `1,396/1,396` (`cbac4f27`, `4` skipped), `compiled_schema_budget` `516` objects, vá hậu kiểm SHA-256 Studio preview bridge CSP (`public_csp.rs` + `test-studio-ux.mjs`), race rollback `data_import_commerce_e2e.py` và ngưỡng `poll_job` `contact_sheets_backup_restore.rs`, `13/13` Chrome Playwright E2E theo phạm vi PASS, binary `opendash 0.8.0` `157,265,784 B` SHA-256 `372d4b89c3...`.

- [Đợt Kiểm chứng Tầng 2 (`--release`) & Vá Hậu kiểm: Extensibility Hooks & Standard UI Slots Waves 1–3 (`PR #834` / `10ede7b1`, 2026-12-26)](2026-12-26-tier2-extensibility-hooks-verified.md) · nâng trạng thái `Verified` cho `extensibility-hooks-master-plan` + Waves 1–3 trên nền `fcd4f689` (`19/19` cổng Tầng 1, Admin `555` modules, Rust `--release` `1,368/1,368` + `4` skipped, `compiled_schema_budget` `515/1,024`, binary `opendash 0.7.1` `156,326,520 B` SHA-256 `30da185c63...`, `8/8` Chrome Playwright E2E theo phạm vi gồm baseline `6/8` + vá hậu kiểm `content_registry` trên Commerce toggle/purge & `session_boot_e2e` CSP arrow-function + `run-tests.py --changed` `368/368`).

- [Open Source Foundation V1 — audit kỹ thuật trước khi cấp phép (2026-12-23)](open-source-foundation-v1/README.md) · kiểm kê 422 crate Rust, 155 gói npm và 14 gói ZIP trước phát hành.

- [Official Updates V2 — kiểm chứng trên máy phát triển](updates-feed-v2/README.md)

- [Official Updates — kiểm chứng trước v0.7.0 (`release-readiness`)](release-readiness/README.md)

- [Performance V1.1 — E2E & benchmark trước/sau](performance-v1-1/README.md)

- [Performance V1.1.1 — đặc tả & benchmark](performance-v1-1-1/README.md) · [Tái hiện & đề xuất](performance-v1-1-1-research.md) · [EGM Drift Report](performance-v1-1-1/2026-12-22_DRIFT_REPORT.md) · [Goldfish Review](performance-v1-1-1/goldfish_review_report.md)

- [Performance V1 — Media benchmark & Admin E2E](performance-media/README.md)

- [Admin System & Performance (2026-12-21)](admin-system-performance.md)

- [Full Page Cache V1](full-page-cache.md) · E2E, benchmark OFF/ON và hướng dẫn bật thử · [EGM Drift Report (2026-12-21)](2026-12-21_DRIFT_REPORT.md).

- [Đợt Kiểm chứng Tầng 2 (`--release`) Chuẩn bị Phát hành `v0.6.0`: `commerce-blocks-polish` & Đồng bộ `opendash-skills` (`PR #811`, `2026-12-19`)](2026-12-19-tier2-v0-6-0-pre-release-verified.md) — nâng trạng thái `Verified` cho `commerce-blocks-polish` trên nền `d8b3d72c` (giữ nguyên version `0.5.0`); mở PR đồng bộ `OpenDash-CMS/opendash-skills#15` (`1e276b9`, `87` Core blocks, `PASS theme kit contracts`, `30/30` tests); Rust `--release` toàn workspace `1,282/1,282` (`2eb57ec0`, `4` skipped), `compiled_schema_budget` `507/1,024`, Admin `198/198` (`536` modules), `check-studio-blocks.py` (`87` / `803` / `0` errors), `17/17` cổng Tầng 1, `12/12` Chrome Playwright E2E, release binary `147,738,752 B` (`SHA-256 d6e56cc6e0...`) & smoke CLI/HTTP.

- [Đợt Kiểm chứng Gộp Tầng 2 (`--release`): Theme Feedback Fixes, Waves 1–3, Readable Media URLs & Studio Polish (`PR #804`–`#809`, `2026-12-18`)](2026-12-18-tier2-theme-feedback-batch-verified.md) — nâng trạng thái `Verified` cho `7` đặc tả hậu `v0.5.0`; vá lỗi Wave 2 Blueprint Taxonomy Preflight (`bdd443f7`) + đồng bộ `4` script Chrome E2E (`bdd443f7`, `7a2ff130`); Rust `--release` toàn workspace `1,279/1,279` (`9ef3c8fc`, nền `6c29a19d`) + kiểm lại phạm vi `ops` `83/83` (`7822af31`), `commerce` blueprint `5/5` (`b8e1d584`), `storage::blueprint` `3/3`, `compiled_schema_budget` `507/1,024`, Admin `198/198`, `17/17` cổng tĩnh, `11` luồng Chrome E2E (baseline + rerun), release binary `147,603,224 B` (`SHA-256 04519aa9d5...`) & smoke CLI/HTTP.

- [Đợt Kiểm chứng Tầng 2 (`--release`) chuẩn bị phát hành `v0.5.0` (2026-12-16)](2026-12-16-v0-5-0-release-verified.md) — nâng đồng bộ `0.5.0` trên `7` crates + `Cargo.lock`, dọn `0` cảnh báo compiler, nối đủ `26` unit tests JS Admin (`192/192` + `6/6` Starter) vào `check-tier1-fast.py` (`17/17`), đồng bộ plugin schema (`23` keys, `0` drift), Rust `--release` `1,236 passed / 0 failed / 4 skipped` (`0e4ae8cd...`), `compiled_schema_budget` `487/1,024`, `check-theme-schemas.py`, `7/7` Chrome Playwright E2E, smoke binary `152,464,936 B` (`opendash 0.5.0`, SHA-256 `f0b508afc6...`) & bundle `53,619,663 B` (`fee17149d5...`).

- [Theme Demo Package — D01–D03](theme-demo-package.md)

- [Portable taxonomy data for theme demos](demo-taxonomy.md) · V2 `terms.json`, `capabilities --json`, create-only install, Skills & Studio tooling verification.

- [Blueprint Homepage and Posts Page (2026-12-16)](blueprint-posts-page.md)

- [Dynamic Data Binding — linked term fields & accordion (2026-12-15)](dynamic-data-binding.md)

- [Studio Block Experience BX01–BX12](studio-block-experience.md) · Trải nghiệm dựng trang trực quan, 87 Core blocks, kiểm kê consumer, đo cuộn Add block (`-95.4%`) và Playwright E2E.

- [Conditional Shop media (2026-12-14)](conditional-shop-media.md)

- [Theme Admin readiness and paged audit (2026-12-14)](theme-admin-readiness.md)

- [Builder editing policies and contextual lists — R08–R09 (2026-12-13)](theme-builder-queries.md)

- [Theme Development Kit K10–K11 verification (2026-12-13)](theme-kit-acceptance.md)

- [Theme Kit 1.4.0 candidate verification (2026-12-13)](theme-kit-distribution.md)

- [Skills repository migration (2026-12-13)](skills-migration.md)

- [Commerce theme S01 baseline (2026-12-12)](2026-12-12-commerce-theme-baseline.md)

- [Field Controls FC10–FC11](field-controls.md) · Tích hợp Admin, Studio và kiểm tra dữ liệu trên site tạm.

- [Core-first authoring and Theme Options](theme-core-first.md) · Gỡ Store styles, giữ token đã cài và kiểm tra khả năng chỉnh nội dung bằng Core.

- [Commerce Simplification](commerce-simplification.md) · [Hướng dẫn hiện tại cho theme](../operations/commerce-simplification.md). Các báo cáo R11, R12 và Theme Admin Readiness bên dưới mô tả giao diện cũ.

- [Plugin icons and remote discovery — R15, R16](theme-plugin-icons-and-discovery.md)

- [Theme editability and installation evidence — R13, R14](theme-readiness-evidence.md)

- [Commerce style controls in Studio — R12](commerce-style-tokens.md)

- [Responsive grids and Commerce layouts in Studio — R10–R11](theme-commerce-studio.md)

- [Theme portability — R04–R06](theme-portability.md)

- [Theme production readiness — R01–R03 và R07](theme-production-readiness.md)
- [Editor và Studio dùng chung nội dung trang](editor-studio-tabs.md)
- [Commerce context and transaction layouts — T04, T09, S04–S05](2026-12-13-commerce-context.md)
- [Commerce — đo số truy vấn URL sản phẩm](2026-12-13-commerce-product-urls.md)

- [Đợt Kiểm chứng Tầng 2 (`--release`) chuẩn bị phát hành `v0.4.0` (2026-12-12)](2026-12-12-v0-4-0-release-verified.md) — đồng bộ `0.4.0` trên `7` crates + `Cargo.lock`, nghiệm thu các PR `#749`–`#754` bổ sung hậu `#750`, Admin build (`475` modules) + `21/21` file JS Admin & `test_starter_theme_browser.mjs` (`143` passes + `8/8` suites) + `check-theme-schemas.py` (`Draft 2020-12`) + `7/7` Chrome Playwright E2E + `check-tier1-fast.py` `14/14`, Rust `--release` `1,156 passed / 0 failed / 3 skipped`, `compiled_schema_budget` `468/1,024`, smoke binary `136M` (`opendash 0.4.0`, SHA-256 `5070deb54943...`) & bundle `48M` (`SHA-256 abf341bef5d9...`).
- [Đợt Kiểm chứng Gộp Tầng 2 (`--release`) hậu `v0.3.0`: Commerce Core, Storefront UI, Legacy M5–M8 Cleanup & Block Field Sets Waves 1–3 (2026-12-10)](2026-12-10-tier2-commerce-and-field-sets-verified.md)
- [Đợt Kiểm chứng Tầng 2 (`--release`) chuẩn bị phát hành `v0.3.0` (2026-12-08)](2026-12-08-v0-3-0-release-verified.md) — đồng bộ `0.3.0` trên `7` crates + `Cargo.lock`, đồng bộ fail-closed `OPENDASH_UPDATES_ALLOW_LOOPBACK` ở `--release` cho Hub GitHub sync & auto-sign (`github_fetch.rs`, `auto_sign.rs`, `storage/hub/github.rs`), Admin build (`454` modules) + `13/13` JS suites + `6/6` Chrome Playwright E2Es + `check-tier1-fast.py` `14/14`, Rust `--release` `1,123 passed / 0 failed / 3 skipped`, `compiled_schema_budget` `420/1,024`, smoke binary `126M` (`opendash 0.3.0`, SHA-256 `2b8f6fae192d...`) & bundle `44M` (`SHA-256 671f846883d4...`).

- [Website Repo Extraction (`opendashcms-website`), `opendash-hub` Plugin V4 & GitHub-Backed CPT Static Feed Sync (2026-12-08)](2026-12-08-hub-github-cpt-and-website-repo.md) — tách `opendashcms.com` (`opendashcms-theme`, `opendash-hub` Schema 4, `site-content/`, `dev_site.py`) sang repo độc lập `opendashcms-website` (`7293b79`), gỡ phụ thuộc cứng khỏi Core (`4` Hub CPTs active/declared), bổ sung HMAC GitHub webhook + Pinned-DNS sync + optional external Ed25519 auto-sign + Agent REST/MCP `/api/v1/hub/*`; `check-tier1-fast.py` `14/14`, Admin build, `run-tests.py --changed` `1,121 passed / 0 failed / 3 skipped`, Chrome Playwright E2E `opendash_hub_publisher_e2e.py` & `cloud_template_library_e2e.py` PASS, và toàn bộ `opendashcms-website` checks PASS.

- [Đợt Kiểm chứng Tầng 2 (`--release`) chuẩn bị phát hành `v0.2.1` (2026-12-07)](2026-12-07-v0-2-1-release-verified.md) — đồng bộ `0.2.1` trên `7` crates + `Cargo.lock`, vá SQLite WAL `BEGIN IMMEDIATE` cho luồng Contact (`contact.rs`/`storage/contact.rs`), đồng bộ `manifest.json` (`opendashcms-site`) + `0081` docs + `5` script E2E + `3` ngưỡng timing `--release`, Admin build (`454` modules) + `11/11` JS suites + `13/13` Chrome Playwright E2Es + `check-tier1-fast.py` `14/14`, Rust `--release` `1,114 passed / 0 failed / 3 skipped`, `compiled_schema_budget` `420/1,024`, đồng bộ `main@a063e6bb6` (`PR #731`–`#733`) kèm tái kiểm chứng (`m6_s05_tests` `22/22`, `builder` `3/3`, `opendashcms_site_e2e.py` `21/21`), smoke binary `124M` (`opendash 0.2.1`, SHA-256 `3a7134f2c97d...`) & bundle `43M` (`SHA-256 94d3773726df...`).

- [Đợt Kiểm chứng Tầng 2 (`--release`) chuẩn bị phát hành `v0.2.0` (2026-12-06)](2026-12-06-v0-2-0-release-verified.md) — đồng bộ `0.2.0` trên 7 crates + `Cargo.lock`, sửa `hook_tests.rs`/`metadata_sources.rs`/`test-field-engine.mjs` + 3 ngưỡng timing `--release`, Admin build (`387` modules) + 6/6 JS suites + packaging/deploy `--self-test`, Rust `--release` `1,079 passed / 0 failed / 3 skipped`, `compiled_schema_budget` `420/1,024`, smoke binary `117M` (`opendash 0.2.0`) & bundle `40M`.

- [Studio editable components — S01–S08 acceptance](2026-12-01-studio-builder-editable-components.md) — native Hero/Post Card interiors, Header/Footer and Single/Index/Archive, saved and local-draft theme A/B/A; source `f1384553f`, merged [PR #652](https://github.com/thientran2359/opendash-cms/pull/652) at `f21deb90f`.

- [Studio full-document templates — feature acceptance](2026-12-01-studio-full-document-templates.md) — actual five-target Studio editing, A/B/A isolation, full-document contract and two-theme visual receipts; Verified after [PR #651](https://github.com/thientran2359/opendash-cms/pull/651) (`f2f3309e8`).

- [Readable public asset URLs](2026-12-01-readable-public-asset-urls.md) — exact public paths, compatibility aliases, Chrome imports, and filename visibility.

- [Package 4 — Open Extensibility Bus (Custom Hooks, Media Uploads, Taxonomy Write & Persistent Plugin Jobs)](open-extensibility-hooks-media-jobs.md)

- [Package 3 — Plugin Admin UI, Editor Metaboxes, Customer Accounts & Theme-Overridable Templates](open-plugin-ui-metabox-customer-templates.md)

- [TinyMCE Editor — Feature Acceptance (2026-12-04)](tinymce-editor.md)

- [Combined Redirects & 404 menu (2026-12-03)](combined-redirects-menu.md)

- [Media Library Usability — Feature Verification (2026-12-02)](media-library-usability.md)

- [Admin Sidebar — Site Tools and Content Models (2026-12-02)](admin-sidebar-site-tools.md)

- [Studio full documents — EGM Drift Report (2026-12-01)](2026-12-01_STUDIO_FULL_DOCUMENTS_DRIFT_REPORT.md)

- [Direct package/calendar storage — feature verification](2026-11-30-direct-storage.md) — isolated schema-0068 migration, crash recovery, encrypted archives and current package/media UI; final feature regression receipt.

Lưu kiểm chứng có bằng chứng theo ngày hoặc milestone (`YYYY-MM-DD-<chu-de>.md`, `M1_*.md`, ...).

Mỗi báo cáo ghi rõ: **môi trường**, **đường dẫn mã**, **lệnh/check đã thực hiện**, **kết quả (PASS / FAIL / NOT RUN)**, **giới hạn**, **các lỗi còn mở**. Phân biệt:

- `AGREED`: chủ dự án đã chốt thiết kế/contract.
- `implemented`: source code có mặt và chứa thay đổi tương ứng.
- `verified`: có bằng chứng lệnh, test hoặc kiểm tra thực tế của phiên bản đó.

Không suy ra trạng thái `verified` từ tài liệu chuyển đến hoặc báo cáo của repository khác.

- *(Các biên bản kiểm chứng tiền-EGM từ `2026-11-06` đến `2026-11-20` cho M1–M8 G0–G5 đã được dọn khỏi thư mục làm việc; lịch sử đầy đủ vẫn có trong Git history.)*

- [Spec 1 S03 (#428) macOS implementation & verification (2026-11-21)](2026-11-21-egm-s03-428-macos-implementation.md) — biên bản triển khai và kiểm chứng Theme Format v3, Template Resolver 2 trục & Reading Settings trên macOS.
- [Spec 2 S01 (#429) macOS implementation (2026-11-21)](2026-11-21-egm-s01-429-macos-implementation.md) — biên bản Generic CPT Builder S01 trên macOS.
- [Spec 2 S02 Pattern CPT macOS verification (2026-11-21)](2026-11-21-egm-pattern-s02-macos.md) — biên bản chuyển đổi private Section → Pattern CPT (`0044`) trên macOS.
- [Spec 2 S03 Pattern Library macOS verification (2026-11-21)](2026-11-21-egm-cpt-pattern-library-s03-macos.md) — biên bản Pattern Library S03 trên macOS.
- [Spec 2 S01–S03 closure and drift gate (2026-11-21)](2026-11-21-spec2-closure.md) — merged-source/native artifact verification; remains Implemented pending conformance fixes.
- [Spec 2 D1–D3 conformance macOS Intel (#451, 2026-11-21)](2026-11-21-egm-spec2-conformance-d1-d3-macos.md) — Media sidebar, selected Pattern placement and Builder timestamp native receipts; final `Verified` promotion remains a coordinator drift-review gate.

- [Spec 2 post-conformance closure (2026-11-22)](2026-11-22-spec2-closure.md) — no remaining feature drift; exact-main verification and outstanding formatter gate.
- [Spec 2 Formatter Gate (#454) & Admin Style A Closure (2026-11-22)](2026-11-22-admin-style-a-and-fmt-closure.md) — whole-workspace `cargo fmt --all --check` PASS, Style A drift report clean, promotes Spec 2 and Admin Style A to `Verified`.
- [OpenDash Studio Customizer, UX Builder & Unified Entry Content Closure (#458–#461, 2026-11-22)](2026-11-22-opendash-studio-closure.md) — exact-main (`4309bc9`) Rust release tests (76 suites / 355 passed), live browser E2E, zero Blocker/Major drift, promotes OpenDash Studio Spec to `Verified`.
- [WordPress-Style Permalinks (Phase 1) Closure (#478–#480, 2026-11-22)](2026-11-22-wordpress-permalinks-closure.md) — exact-main (`c05287a`) Rust release tests (77 suites / 399 passed), Admin typecheck/build, live browser E2E + `curl` header verification (`301`/`404`/`400`), zero Blocker/Major drift, promotes WordPress-Style Permalinks Spec to `Verified`.
- [Declarative `block.json` Block Engine & OpenDash Studio Schema-Driven Blocks Closure (#472–#475, 2026-11-22)](2026-11-22-declarative-block-engine-closure.md) — exact-main (`5a94b65`) Rust release tests (77 suites / 399 passed), Admin typecheck/build, live browser E2E (`<BlockSchemaForm>`, 5 core blocks, responsive CSS, repeater, Media ACL `404`→`200`/`409`), zero Blocker/Major drift, promotes Declarative Block Engine Spec to `Verified`.

- [Tailwind Frontend & Starter v3 coordinator audit (2026-11-23)](2026-11-23-tailwind-starter-closure.md) — merged S01/S02 source audit; remains Implemented with three P2 drift findings tracked in #495.
- [Starter typed URL & conformance delta S01 macOS Intel (#498, 2026-11-23)](2026-11-23-starter-url-delta-macos.md) — source-pinned old binary, typed C-SEC URL policy, Starter 1.0.1, native/rollback/Browser receipts and explicit outstanding gates. Coordinator Verified closure remains separate.
- [OpenDash Studio UI/UX Upgrade Closure (#504–#506, 2026-11-23)](2026-11-23-studio-ux-upgrade-closure.md) — exact-main (`e71222f9`) Node UX test (`15/15`), Admin typecheck/build, Rust release tests (`79` suites / `410` passed), Live Browser E2E (Mode 1/Mode 2, `.od-canvas-gear`, `Duplicate`/`Copy`/`Paste`/`Undo`/`Redo`, Viewport, Draft Save, `0` console/CSP errors), Goldfish drift report (`0 Blocker / 0 Major`), promotes `docs/designs/studio-builder-ux-upgrade.md` to `Verified`.
- [Theme Ergonomics, C-SEC Helpers & `--check-theme` CLI Closure (#521–#523, 2026-11-24)](2026-11-24-theme-ergonomics-closure.md) — exact-main (`651dffc`) Rust release tests (`85` targets / `460` passed gồm `210/210` server unit & `3/3` `theme_ergonomics_test`), CLI `--check-theme` smoke test, `check-standards.py` (`87` mutations), `check-plans.py`, Goldfish drift report (`0 Blocker / 0 Major / 1 Minor / 2 Nit`), promotes `docs/designs/theme-ergonomics-and-csec-helpers.md` to `Verified`.
- [Đa ngôn ngữ Nội dung (Content i18n) & Bản địa hóa Theme v3 (Theme L10n) Closure (#510–#514, 2026-11-24)](2026-11-24-multilingual-closure.md) — exact-main (`367c16c`) Admin typecheck/build (`117` modules), `15/15` HTTP E2E Rust release tests (`multilingual_s01_test`..`s04_test`, `multilingual_test`), Goldfish drift report (`0 Blocker / 0 Major / 3 Minor / 1 Nit`) kèm cập nhật `M8_WRITER_INVENTORY.md`, promotes `docs/designs/multilingual-content-and-theme-l10n.md` to `Verified`.
- [Tailwind Starter v3 & Typed URL Delta Closure (#491, #492, #495, #498, 2026-11-24)](2026-11-24-starter-specs-closure.md) — exact-main (`5e4c2fb`) + fix `M-01` (`BlockSchemaForm.tsx` URL control): deterministic `build:public-tailwind` (`70727` bytes, `0` diff), Admin `typecheck`/`build` (`117` modules), `starter_theme_v3_test` (`1/1`) + `starter_url_delta_test` (`2/2`, `typed_url_fresh_public_saved_and_unsaved_preview` PASS), kế thừa [biên bản macOS #498](2026-11-23-starter-url-delta-macos.md) (PR `#502` `19e21f41`), Goldfish drift audit (`0 Blocker / 0 Major / 0 Minor / 2 Nit` sau fix), promotes `tailwind-frontend-and-starter-theme-v3.md` & `starter-typed-url-and-conformance-delta.md` to `Verified`.
- [Spec 2: Plugin Hooks, Host Ops v1.1, Owner Settings (`SecretStore`) & Write-Time Projections Closure (#524–#527, 2026-11-24)](2026-11-24-spec2-plugin-hooks-closure.md) — `origin/main@65dd049` (PRs `#536`, `#540`, `#542`, `#543`) + hardening vá `M-01`/`M-02`/`Minor`/`Nit`: Admin `typecheck`/`build` (`118` modules), `--check-plugin sample-plugin.zip` CLI exit `0`, `--bin opendash` `223/223`, `m8_s01_t02_writer_barrier` `2/2`, `plugin_extensibility_test` `5/5`, `plugin_s03_pipelines_and_projections` `4/4`, Goldfish drift audit (`0 Blocker / 0 Major / 2 Minor / 2 Nit` sau hardening), promotes `docs/designs/plugin-hooks-host-ops-and-projections.md` to `Verified`.
- [Spec 3: Dual Guest SDK (`AssemblyScript` & `opendash-plugin-sdk`) & Reference Examples Closure (#528–#530, 2026-11-24)](2026-11-24-spec3-dual-sdk-closure.md) — `origin/main@6bcd3d5` (PRs `#538`, `#539`, `#545`) + vá drift `F-01`..`F-06`/`N-01`..`N-04`: `sample-plugin` `asbuild`, `test_sdk_v11.mjs`, `opendash-plugin-sdk` `4/4`, `rust-seo-plugin` `4/4` (`MockHost`), `--check-theme sample-theme-v3` exit `0`, Goldfish drift audit (`0 Blocker / 0 Major / 1 Minor / 1 Nit` sau vá drift), promotes `docs/designs/plugin-dual-sdk-and-examples.md` to `Verified`.
- [Bản địa hóa Giao diện Admin (`cms_locale`), Tách biệt Cài đặt Đa ngôn ngữ & Công cụ Dọn Dữ liệu Mồ côi Closure (#548–#552, 2026-11-25)](2026-11-25-admin-i18n-and-multilingual-settings-verified.md) — `origin/main@38df364` (PRs `#554`, `#555`, `#556`, `#557`, `#558`) + vá drift `F-01`–`F-04`/`F-07`: `check-i18n.mjs --strict` (`2424` khóa / `99` file), `91` Rust targets / `507` passed (`0` failed), `admin_i18n_multilingual_e2e.py` (CUJ-1→CUJ-4) & `5/5` script đại diện PASS trên Chrome thực tế, Goldfish drift audit (`0 Blocker / 0 Major / 2 Minor pre-existing / 0 Nit` sau vá), promotes `docs/designs/admin-i18n-and-multilingual-settings.md` to `Verified`.
- [Theme v3 PageLayout Chrome Contract, C-SEC Composition Cache & Safe Inline `od_icon()` Closure (#562–#563, 2026-11-25)](2026-11-25-theme-chrome-cache-icons-verified.md) — S01 (`6072058`) & S02 (`3d87d3d`), Goldfish drift report (`0 Blocker / 0 Major / 0 Minor / 0 Nit`), promotes `docs/designs/theme-chrome-cache-and-safe-icons.md` to `Verified`.
- [Trusted Theme HTML (Unrestricted Inline SVG & JS) & WordPress-Style Asset Enqueue Closure (#571–#572, 2026-11-25)](2026-11-25-trusted-theme-js-svg-enqueue-verified.md) — S01 (`3a1b057`) & S02 (`00796a6`), Goldfish drift report (`0 Blocker / 0 Major`), promotes `docs/designs/trusted-theme-js-svg-and-asset-enqueue.md` to `Verified`.
- [Phase 2 Legacy Retirement: Studio Pattern Cutover, M3–M5 Route Removal, Theme v3 Enforcement & PRD Sync Closure (2026-11-26)](2026-11-26-phase2-legacy-retirement-verified.md) — `agent/nova` (`9e055c0` + merge `origin/main@fbf50ee` tại `42ab55f`) + vá drift `F-01`–`F-06`: Admin `typecheck`/`build` (`121` modules), `check-i18n.mjs --strict` (`2302` khóa / `96` file), `93` Rust targets / `549` passed (`0` failed), `--check-theme`, `windows_smoke.py`, `windows_auth_smoke.py` & `8/8` kịch bản Playwright E2E (bao gồm `admin_i18n_multilingual_e2e.py`) PASS trên Chrome `158.0.8127.37`, Goldfish drift audit `5b88c4d4` (`0 Blocker / 0 Major / 0 Minor / 1 Nit` sau vá), promotes `docs/designs/phase2-legacy-builder-theme-v3-cleanup.md` to `Verified`.
- [Unified JS Runtime (`boa_engine`), Render/Route Hooks, Extension Secrets & Dev Live-Edit Closure (2026-11-26)](2026-11-26-unified-js-runtime-verified.md) — Spec B S01–S04 (`PR #586` `f441c04`, `PR #587` `434c21f`, `PR #589` `b41c916`, `PR #590` `cfe320b`) + 2 đợt vá drift (`PR #591` `cd5bc5c`, `PR #592` `745cd36`): Tier-2 `--group all --release` (`92/92` integration suites PASS trên `cfe320b`), post-remediation Tier-1 domain suites + security unit/E2E tests PASS (`745cd36`), Admin `typecheck`/`build` (`121` modules), `check-i18n.mjs --strict` (`2165` keys), `--check-theme`/`--check-plugin` trên examples exit `0`, 3 vòng Goldfish drift audit (`38199ce8` → `ea75ff3b` → `2af31f4f`, `0 Blocker / 0 Major / 0 Minor / 0 Nit`), promotes `docs/designs/unified-js-runtime-render-hooks-and-dev-mode.md` to `Verified`.
- [Entry Lifecycle, Bulk Actions & Quick Edit Closure (#578–#581, 2026-11-26)](2026-11-26-entry-lifecycle-bulk-quick-edit-s01-s04.md) — S01–S04 (`b834e11`, `050a53e`, `22cb0d1`, `90172e2`, `a26e416`, `d937189`, `7df4afc`, `b537654`) + 2 đợt vá drift (`d83edff`, `0972443`) + sync PR `#594` (`632f797`): full workspace Rust sweep (`90` core / `5` SDK / `266` server unit / `96/96` integration suites trên `d937189`), post-merge `76/76` integration suites (`b537654`) + 13/13 regression suites (`0972443`), Admin build (`124` modules), `check-i18n.mjs --strict` (`2,290` keys), `test_sdk_v11.mjs` (19 Host Ops), `8/8` Chrome Playwright E2E suites PASS, canonical `1k`/`10k`/`50k` benchmark P1–P3 PASS (P2 B=100 nhanh gấp 387–523× tại 50k, P3 `0.51–2.20 ms/row`), 3 vòng Goldfish drift audit độc lập (`5895b7c9` → `32c84226` → `3d21e282`, `0 Blocker / 0 Major / 0 Minor / 0 Nit`), promotes `docs/designs/entry-lifecycle-bulk-quick-edit.md` to `Verified`.
- [Hệ thống Bản địa hóa Chuẩn Gettext (`.pot` / `.po` / `.mo`) Toàn diện (`S01`–`S05`) Closure (#610–#614, 2026-11-27)](2026-11-27-gettext-pot-po-mo-localization-verified.md) — PR `#615` (`2655e8d`) + vá toàn bộ Blocker/Major từ 2 vòng Goldfish Drift Audit: `opendash-core` (`153/153`), `opendash-plugin-sdk` (`5/5`), `i18n` (`19/19`), `theme` (`79/79`), `plugin` (`27/27`) `--release` PASS, `check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `check-i18n.mjs`, Admin `typecheck`/`build` (`157` modules) PASS, promotes `docs/designs/gettext-pot-po-mo-localization.md` to `Verified`.
- [Quản lý Redirect Thủ công (301/302), Nhập/Xuất CSV & Nhật ký 404 Closure (2026-11-27)](2026-11-27-manual-redirects-and-404-log-verified.md) — S01–S03 trên `feat/manual-redirects-and-404-log` (rebased `origin/main@5ed3b45`, migration `0057`, Gettext `.pot`/`.po`/`error_codes.json`): `671` Rust `--release` tests PASS (`158` core / `5` SDK / `279` server unit / 8 integration targets với `ops` `26/26`, `site_media_seo` `19/19`, `theme` `79/79`), Admin build (`163` modules), `check-i18n.mjs` PASS (`2,183` exact error codes / `4,703` `.po` entries), `manual_redirects_404_e2e.py` (`7/7`) & `admin_navigation_e2e.py` (`37/37`) PASS trên Chrome `158.0.8127.37` (release SHA-256 `28c3c2391730`), 2 vòng Goldfish drift audit (`0 Blocker / 0 Major / 0 Minor`), promotes `docs/designs/manual-redirects-and-404-log.md` to `Verified`.
- [Unified Field Engine — Hệ kiểu Trường Thống nhất, Hydrator, C-SEC & `UnifiedFieldForm` (Đợt 1) Closure (2026-11-27)](2026-11-27-unified-field-engine-verified.md) — `main@46226b5` (`PR #622` `ecbea04`, `PR #623` `0c8f1b7`, `PR #624` `46226b5`): `692` Rust `--release` tests PASS (`162` core / `5` SDK / `291` server unit / 8 integration targets gồm `content` `46/46` với `migration_0056_upgrades_baseline_0001`, `theme` `82/82` + `1` ignored), Admin `typecheck`/`test:fields` (`8/8`)/`build` (`167` modules) + `check-i18n.mjs --strict` PASS, 4 CLI `--check-theme`/`--check-plugin` checks (`ok: true`), `E2E-1`–`E2E-3` Live Browser E2E (`0` console/page errors) & `E2E-4` clean-slate `0` legacy identifiers PASS, 4 vòng Goldfish drift audit (`0 Blocker / 0 Major / 0 Minor / 1 Nit`), promotes `docs/designs/unified-field-engine.md` to `Verified`.
- [Đợt Kiểm chứng Tầng 2 (`--release`) trên `main@3553f20` — 5 Tính năng (`#627`–`#631`, 2026-11-28)](2026-11-28-tier2-release-batch-verified.md) — kiểm chứng trọn bộ trên commit bất biến `3553f200a20a1c6b1e8ac08f634fb6760bc04403`: Admin `typecheck`/`build` (`213` modules)/`test:fields` (`10/10`)/`test:media-preview` (`4/4`)/`test:nav` (`5/5`)/`test-studio-ux` (`20/20`)/`check-i18n --strict`, `check-standards`/`check-plans`/`check-agent-artifacts`/`rustfmt`, Rust `--group all --release` **`761 passed; 0 failed; 1 ignored`** (`990.8s`), binary release SHA-256 `baf615c7a0d0` + 6 CLI checks PASS, và 5 bộ Playwright Chrome `158.0.8127.37` E2E PASS (ghi nhận cần PR dọn fixture cho `revisions_autosave_e2e.py` trên `main@097f0d3`), nâng 5 spec `responsive-media-and-replace`, `revisions-diff-and-autosave`, `public-site-search`, `admin-sidebar-ia`, `acf-content-structure` lên `Verified`.
- [Đợt Kiểm chứng Tầng 2 (`--release`) Luồng OpenDash Studio & UI/UX trên `main@4bd2427` — 5 Tính năng (`#632`, `#634`–`#637`, 2026-11-28)](2026-11-28-tier2-studio-batch-verified.md) — kiểm chứng trọn bộ trên commit bất biến `4bd2427e63d937c3ae33e5887feb135ac0e5a7e7`: Admin `typecheck`/`build` (`219` modules)/`build:public-blocks-js` (`10765` B)/`build:public-tailwind` (`89332` B)/`test:fields` (`10/10`)/`test:media-preview` (`4/4`)/`test:nav` (`6/6`)/`test:public-blocks` (`4/4`)/`test-studio-ux` (`13/13`)/`check-i18n --strict`, `check-standards` (`120` CSRF)/`check-plans`/`check-agent-artifacts`/`rustfmt`/`run-tests.py --self-test` (`20/20`), Rust `--group all --release` **`772 passed; 0 failed; 1 ignored`** (`1052.5s`), binary release `69M` SHA-256 `099c2b1120e0` + 7 CLI checks PASS, và 4 bộ Playwright Chrome `158.0.8127.37` E2E (`12/12` + `7/7` + `5/5` + `8/8`) PASS, nâng 5 spec `studio-unified-recursive-ast`, `admin-ui-ux-polish`, `studio-template-blocks-and-loop`, `studio-subroutes-and-options-ia`, `studio-interactive-and-starter-blocks` lên `Verified`.

- [Admin UX Gói 1 — Aster checkpoint (2026-11-29)](2026-11-29-admin-ux-safety-bugfixes-aster-checkpoint.md) — Verified main tại PR #639 (`9606d7d9`): Tầng 1 PASS (787 Rust passed, 1 ignored), 7/7 Chrome E2E và drift 0 Blocker/Major.

- [Admin UX Gói 2 — kiểm chứng Feature PR (2026-11-30)](2026-11-30-admin-editor-dashboard-media-ux.md) — S01–S05 và sửa cuối; Verified sau Owner chốt merge PR #640 (`9c59a103`).

- [Gói 3 Studio/Themes/Patterns — Verified closure (2026-11-30)](2026-11-30-studio-themes-patterns-ux-polish-checkpoint.md) — S01–S04 được lưu; đã gỡ blocker, E2E 15/15 và Rust462/1ignored; Verified sau PR #641 (`602de24c`).

- [Gói 4 — Verified closure (2026-11-30)](2026-11-30-admin-ops-contact-settings-plugins-ux.md) — Verified sau PR #642 (`cf952dc4`); Rust 808 passed / 1 ignored, Node 41, Chrome 19/19. Tầng 2 chưa chạy; E2E SMTP dùng phản hồi kiểm soát và renderer plugin dùng schema kiểm soát; xem giới hạn trong biên bản.

- [Gói 4 S06 — hai UX follow-up (2026-11-30)](2026-11-30-package4-ux-followups.md) — implemented `9d669e9f`, 279 Rust tests qua các lượt có phạm vi, Node 5/5, Chrome 7/7; Verified sau [PR #644](https://github.com/thientran2359/opendash-cms/pull/644) (`9a6e2d9f`), chưa chạy Tầng 2.

- [OpenDash Starter Theme — feature acceptance (2026-11-30)](opendash-starter-theme-and-blog-demo.md) — standalone theme/demo, legacy retirement, native/reader/Admin/recovery/visual evidence; Implemented, Owner merge pending.

- [SEO Editor and MCP foundation (2026-12-03)](seo-editor-mcp-foundation.md) — feature-branch implementation, test and independent review evidence; no merge/deployment authorization.

- [Large-site sitemap index](large-site-sitemap-index.md): PR#670 amendment; native10k/100k qualification and implementation Goldfish, no merge/deployment.

- [OpenDash CMS Official Website Theme (`opendashcms-theme`) — feature verification](opendashcms-website-theme.md): unified 6-surface Theme Format V1 (`opendashcms.com` on `feat/opendashcms-theme`), deterministic fixture/runner (`18769`), Rust `tests/theme` & Chromium Playwright E2E evidence (Tier 2 deferred to release batch).

- [CMS-wide i18n completeness (2026-12-04)](cms-i18n-completeness.md) — five-slice implementation and independent Goldfish closure; final integrated local Rust1025/0fail/3ignored, Admin/native/detached embedding PASS; no merge authorization, CI disabled and remaining platform/performance limits explicit.
