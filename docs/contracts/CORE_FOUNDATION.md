# OpenDash — Hợp đồng Bộ khung Lõi (Core Kernel) & Quy chuẩn Code (v1.7)

> Storage format 2 ([Direct folders and calendar media](../designs/direct-package-and-calendar-media-storage.md)) is standard across live themes/plugins and calendar uploads. Historical offline Format-1 conversion notes live in [archived storage layout migration](../archive/operations/storage-layout-migration.md).

- **Phiên bản:** `1.8` (cập nhật đồng bộ `v0.7.1`, `0001_v1_baseline.sql`–`0003_data_import_pipeline.sql`, Unified JS Runtime / Render Hooks / Scoped Custom Routes / Dev Live-Edit theo [`unified-js-runtime-render-hooks-and-dev-mode.md`](../designs/unified-js-runtime-render-hooks-and-dev-mode.md), Entry Lifecycle / Quick Edit / Bulk Actions theo [`entry-lifecycle-bulk-quick-edit.md`](../designs/entry-lifecycle-bulk-quick-edit.md), Ảnh Responsive / Tối ưu WebP / Replace Media theo [`responsive-media-and-replace.md`](../designs/responsive-media-and-replace.md), Wave 1 Data Import Pipeline + WordPress WXR theo [`data-import-wave1-wp.md`](../designs/data-import-wave1-wp.md), Wave 2 Commerce Data Import WooCommerce CSV & Shopee XLSX/CSV theo [`data-import-wave2-commerce.md`](../designs/data-import-wave2-commerce.md), Wave 3 Shopify Product CSV Data Import theo [`data-import-wave3-shopify.md`](../designs/data-import-wave3-shopify.md), và **Open-by-Default Trusted Extensions** theo [`open-theme-engine-and-p0-dx.md`](../designs/open-theme-engine-and-p0-dx.md) / [`ADR-0020`](../decisions/ADR-0020-open-by-default-trusted-extensions.md))
- **Trạng thái:** `AGREED` · `implemented`
- **Tài liệu liên quan:** [Yêu cầu sản phẩm](../product/PRODUCT_REQUIREMENTS.md) · [Kiến trúc CMS](../architecture/CMS_ARCHITECTURE.md) · [Plugin ABI v1](PLUGIN_ABI.md) · [M8 Writer Inventory](M8_WRITER_INVENTORY.md)

---

## 1. Mục đích

Tài liệu này định nghĩa **Bộ khung Lõi (Core Kernel)** của OpenDash và **Quy chuẩn Code bắt buộc** để mọi tính năng sử dụng chung một chuẩn duy nhất, không viết lặp hàm hoặc phá vỡ ranh giới kiến trúc.

---

## 2. Danh mục Base APIs bắt buộc tái sử dụng (Single Source of Truth)

Trước khi thêm bất kỳ tính năng, route, bảng dữ liệu hay màn hình Admin nào, developer và AI bắt buộc tra bảng dưới đây (kèm CodeGraph và mã nguồn thực tế) và gọi đúng module gốc:

| Nhu cầu kỹ thuật | Module gốc sở hữu | API / Thành phần chính trong `cms/` |
|---|---|---|
| Kiểm tra định danh, khóa schema, block ID, mã gói, SemVer, `ScopedResourceId`, root hệ thống | `opendash_core::id` | `valid_snake_key`, `valid_snake_key_with_limit`, `valid_kebab_segment_with_limit`, `valid_namespaced_block_id`, `valid_namespaced_snake_key`, `validate_package_id`, `valid_package_id`, `validate_semver`, `ScopedResourceId`, `valid_layout_slice_panel_id`, `RESERVED_SYSTEM_ROOTS`, `is_reserved_system_root`. |
| Quản lý tài nguyên có chủ sở hữu & vòng đời provider | `opendash_core::registry` | `ResourceOwner` (`Core`, `User`, `Theme(id)`, `Plugin(id)`), `ProviderStatus` (`Active`, `ProviderInactive`, `Missing`, `Invalid`), `DeclarationState` (`Declared`, `Withdrawn`), `OwnedDescriptor<T>`, `RegistryCatalog<T>` (`register`, `update`, `insert_loaded`, `redeclare`, `withdraw`, `withdraw_owner_except`, `deactivate_owner`, `activate_owner`). |
| Định nghĩa & điều phối sự kiện (`HookDispatcher`) | `opendash_core::hooks` & `opendash_engine::hooks` | `ExtensionOwnerKind` (`Plugin`, `Theme`), `ExtensionRuntimeKind` (`Wasm`, `Js`), `HookEvent` (gồm `ThemeAfterActivate` và render filters `FilterRenderHead`/`FilterRenderFooter`/`FilterRenderSlot`), `HookExecutionMode` (`Standard`, `PureValidator`, `AsyncPostCommit`, `FilterPrepareSave`, `FilterContactBeforeSubmit`, `FilterProjection`, `FilterRender`, `RouteGet`, `RoutePost`), `RenderCachePolicy`, `EnvelopeKind::Route`, `PluginEnvelopeV2`; `HookDispatcher` & `AsyncHookQueue`. |
| Domain Models & Validators thuần Rust | `opendash_core::{admin_extensions, api_auth, backup, backup_manifest_v2, block_schema, blueprint, builder, builder_blocks, cloud_library, commerce, contact, content, field_discovery, field_schema, hooks, hub, i18n, icons, id, import, l10n, mail, media, package_storage, plugin, redirects, registry, revisions, richtext, runtime_policies, schemas, search, seo, sheets, theme, totp, totp_qr, updates, v1_migration}` | `ContentTypeDefinition`, `ContentTypeSettings`, `FieldGroupRecord`, `EditorLayoutConfigV1`, `PanelDefinition`, `TaxonomyDefinition`, `BlockSchema`, `FieldSpec`, `FieldType`, `FieldAcl`, `ConditionRule`, `PatchField<T>`, `BuilderDocument`, `BlockNode`, `BuilderContextTarget`, `PluginManifest`, `ExtensionRouteDecl`, `ThemeFunctionsSpec`, `ScopedFieldGrant`, `NetworkScopeGrant`, `BackupManifestV1` (gồm `BackupFileKind::ExtensionSecret`), `PortableRuntimeConfigV1`, `AdminExtensions`, `media::{MediaVariantSpec, MediaVariantView, build_responsive_srcsets, render_responsive_picture_html, parse_variant_spec_ext, parse_media_etag_token}`, `revisions::*`, `search::*`, helpers `redirects::*` (chuẩn hóa đường dẫn/URL đích, RFC 4180 CSV import/export), `import::*` (streaming WordPress WXR `1.0`–`1.2` parser, WooCommerce CSV & Shopee XLSX/CSV catalog parsers, currency/weight/SEO/slug/HTML media normalization), `sanitize_richtext`, curated `icons` (`200`), `i18n` locales, `l10n` gettext catalog. |
| Đọc & kiểm tra an toàn gói ZIP (Theme Format V1, Plugin, Backup) | `opendash_engine::package` | `open_bounded_zip`, `ensure_safe_flat_entry`, `read_bounded_entry`, `is_valid_zip_content_type` (Plugin `5 MiB`), `validate_theme_relative_path`, `read_v2_zip_entries` (Theme Format V1 bounded archive `64 MiB` ZIP / `128 MiB` decoded / `4096` files), `preflight_and_open_backup_zip` (Backup ZIP32 `4 GiB`). |
| Quản lý đường dẫn runtime & khóa site | `opendash_engine::paths::SitePaths` & `opendash_engine::operations::SiteCoordinator` | `SitePaths` (`db_path`, `plugin_dbs_dir` tại `database/plugins/`, `themes_dir`, `plugins_dir`, `uploads_dir`, `backups_dir`, `backups_staging_dir`, `backups_artifacts_dir`, `backups_restored_dir`, `secrets_dir`, `auth_secrets_dir`, `smtp_secrets_dir`, `plugin_secrets_dir`, `theme_secrets_dir`, `config_dir`, `site_config_path`, `runtime_dir`, `site_lock_path`, `db_lock_path`). `SiteCoordinator`, `AdmittedMutation`, `MutationLease` (chi tiết tại [M8 Writer Inventory](M8_WRITER_INVENTORY.md)). |
| Xác thực phiên, kiểm tra quyền (`Admin`/`Editor`) và CSRF | `opendash_engine::auth` & `opendash_server::routes` | Route đọc dùng `require_session` hoặc `require_admin`. Route thay đổi dữ liệu có phiên (`POST`/`PUT`/`DELETE`/`PATCH`) bắt buộc dùng `require_session_with_csrf` hoặc `require_admin_with_csrf` (riêng `/api/public/p/*` dùng quy tắc `PUBLIC_EXTENSION_POST` kiểm Origin/`Public` hoặc RateLimit+HMAC/`Webhook`). |
| Trả lỗi HTTP từ server | `opendash_engine::error::ApiError` | `ApiError` (`Cow<'static, str>`) và `ApiResult<T>`. |
| Render an toàn, Cache, Dev Mode, HTML & Secrets | `opendash_template_sec::{template_sec, document}` & `opendash_engine::{cache, dev_mode, secrets, config}` | `template_sec` (MiniJinja Template Engine `AutoEscape::Html` cho theme/block + `ThemeCompositionCache`, `TemplateDiagnostic`, `{{ od_hook(...) }}`, `od_icon()` gồm `icons/*.svg`, `od_image()` với `SafeMediaObject` & `ImageNonceTable`), `document::{normalize_public_document, normalize_public_document_with_options (allow_admin_media_preview), sanitize_render_head_fragment}`, `cache::{SiteCacheEpoch, ExtensionRenderCache}`, `dev_mode::{DevOverlayConfig, watcher SSE}`, `secrets::SecretStore` (ACL-protected JSON cho `smtp/`, `plugins/`, `themes/`), `config::RuntimeConfigV1` (`config/site.json`, `RecoveryState`). |
| Truy vấn cơ sở dữ liệu SQLite | `opendash_engine::storage::*` | **100% câu lệnh `sqlx::query*` và `sqlx::raw_sql` trong mã sản xuất phải nằm trong `crates/opendash-engine/src/storage/`** (`0%` trong `crates/opendash-server/src/`); migrations tách riêng trong `crates/opendash-migrations/`. |
| Gọi HTTP API & giữ draft từ React Admin | `cms/admin/src/api/client.ts` & `EditorDraftStore.ts` | Dùng `requestJson`, `requestText`, `requestBlob`, `ApiClientError`, `getHealth` qua `api/client.ts` (`44` TypeScript files gồm `client.ts`, `index.ts` barrel + `42` domain modules). Dùng `EditorDraftStore` / `redirectsDraftStore` để bảo toàn dữ liệu chưa lưu khi gặp `401`/`412`. |
| Thành phần giao diện Admin & Form cơ bản | `cms/admin/src/components/{AdminPrimitives,ModalDialog,UploadFileButton,FormPrimitives,LocaleTabs}.tsx` | Tái sử dụng `AdminButton`, `AdminBadge`, `AdminAlert`, `AdminTabs`, `AdminTabPanel`, `AdminPageHeader`, `AdminEmptyState`, `AdminSubPanel`, `ADMIN_*_CLASS` (`AdminPrimitives.tsx`), `ModalDialog`/`ModalDialogHeader` (`ModalDialog.tsx`), `UploadFileButton`, `TextInput`/`FormGroup`/`TextField`/`SelectField`/`ZipUploadField` (`FormPrimitives.tsx`), `LocaleTabs`; tuân thủ [Hợp đồng Admin UI Style A](ADMIN_UI_STYLE_A.md). |

---

## 3. Quy chuẩn Định danh (Identifier Standards — `opendash_core::id`)

1. **`SnakeKey` (`valid_snake_key`, `valid_snake_key_with_limit` — `[a-z][a-z0-9_]*`):** Dùng cho `type_key` của CPT, `taxonomy_key`, `field_key` (`1..=64` ký tự trong [`FieldSpec`](UNIFIED_FIELD_SCHEMA.md), mặc định `1..=64`; một số khóa block kế thừa tiền-V1 có thể ngắn hơn khi kiểm giới hạn riêng).
2. **`PackageId` (`validate_package_id`, `valid_package_id` — `[a-z0-9-]`, `3..=64` ký tự):** Dùng cho `plugin_id` và `theme_id` (không bắt đầu hoặc kết thúc bằng `-`).
3. **`KebabSegment` & `NamespacedBlockId` (`valid_kebab_segment_with_limit`, `valid_namespaced_block_id`):** Dùng cho định danh block `<namespace>/<name>`.
4. **`NamespacedSnakeKey` (`valid_namespaced_snake_key`):** Dùng cho khóa schema `<namespace>/<name>` và core hook handler ID (`core/page_saved`).
5. **`ScopedResourceId`:** Biểu diễn tài nguyên gắn quyền sở hữu `core:<key>`, `user:<key>`, `theme:<pkg_id>:<key>`, `plugin:<pkg_id>:<key>`, và `layout:<slice_key>` (`valid_layout_slice_panel_id`).
6. **`SemVer` (`validate_semver`):** Kiểm tra phiên bản SemVer 2.0.0.

---

## 4. Quy chuẩn Phân tầng & Tổ chức Code

1. **`routes/*`:** Chỉ thực hiện guard xác thực/CSRF (`require_*`), `AdmittedMutation`, kiểm tra header/Content-Type, giải mã input HTTP và ánh xạ kết quả sang HTTP response. Không đặt truy vấn SQL, không gọi trực tiếp `PluginManager::run_plugin*` ngoài `HookDispatcher` / `plugin_action`.
2. **Tầng nghiệp vụ (`opendash_engine::*` & `opendash_template_sec::*`):** Điều phối luồng nhiều bước (validate → ghi SQLite qua `storage` → phát sự kiện sau commit qua `HookDispatcher`).
3. **`opendash_core`:** Thuần Rust, chỉ phụ thuộc `serde`, `serde_json`, `url`. Tuyệt đối không dùng `axum`, `sqlx`, `wasmi`, `tokio`, `reqwest` hoặc `std::{fs, io, net, process, thread}`.
4. **`opendash_engine::storage::*`:** Sở hữu toàn bộ câu lệnh SQL sản xuất, kết nối/giao dịch SQLite (`BEGIN IMMEDIATE`) và dựng snapshot từ DB. Các hàm trong `storage::plugin_kv` chỉ mượn `&SqlitePool` hoặc `&mut SqliteConnection` của caller để bảo toàn deadline và `StagedCommitGuard`. (`opendash-server/src/` chứa 0% SQL sản xuất.)

---

## 5. Hợp đồng Registry, Quyền sở hữu & Hook

1. **`RegistryCatalog<T>` (`opendash_core::registry`):**
   - Tách 2 trục: trạng thái khai báo (`DeclarationState::Declared | Withdrawn`) và trạng thái nhà cung cấp (`ProviderStatus::Active | ProviderInactive | Missing | Invalid`).
   - Đổi theme hoặc tắt plugin chỉ chuyển sang `ProviderInactive` hoặc `Withdrawn` — **giữ nguyên 100% schema, giá trị `content_entries.values_json` và tham chiếu media (`collect_pins_in_tx`)** để Admin/Editor tiếp tục quản lý.
2. **`HookDispatcher` (`opendash_engine::hooks`):**
   - `ContentBeforeSave` chạy **trước** write transaction ở chế độ pure bounded validator (`Allow` hoặc `Veto { code, field_errors }`), không được ghi KV/content hay gọi HTTP.
   - `PageAfterSave` và `ContentAfterSave` chạy **sau** commit SQLite, lỗi/timeout được ghi log vào `plugin_logs` và không rollback giao dịch đã commit.
   - `PluginManualRun` và standalone `plugin_action` chạy với kiểm tra `actor RBAC ∩ plugin capabilities`, `revision_generation` fencing và `StagedCommitGuard`.
   - Giới hạn bảo vệ: tối đa `32` handler/lượt, `5s` phase budget, `250ms` timeout cho core handler, `15s` cho plugin worker (`INVOCATION_DEADLINE`).

---

## 6. Thuật ngữ chuẩn (Glossary — OpenDash ↔ WordPress)

Bảng dưới đây thống nhất thuật ngữ dùng trong mã nguồn (`cms/`), API, giao diện Admin và Design Spec EGM để tránh đặt tên chồng chéo giữa các agent và developer:

| Thuật ngữ OpenDash | Định danh / Nơi lưu chuẩn | Tương đương WordPress | Ý nghĩa & Hành vi chuẩn |
|---|---|---|---|
| **Pattern (CPT)** / **Reusable Pattern Block** | CPT private `pattern` (`content_entries`) · Block `core/pattern-ref` | Synced Pattern / Reusable Block | Khối do người dùng tạo trong Admin CPT. Khi chèn block `core/pattern-ref` (chọn `pattern_id`) vào nhiều trang (Home, Contact, About…), sửa 1 lần trong Pattern CPT sẽ tự cập nhật đồng bộ ở mọi nơi đang gọi. |
| **Pattern Library** | Thư mục `patterns/*.json` trong Theme + nguồn Cloud (mở rộng) | Block Pattern Directory (`Explore all patterns`) | Thư viện mẫu sẵn mở từ Visual Builder; bấm chọn là **COPY / import AST** (tạo node IDs mới) vào trang đang chỉnh sửa, không liên kết sống với file gốc. |
| **Template** | Full HTML root (`index.html`, `page.html`, `single*.html`, `archive*.html`, `taxonomy*.html`, `search.html`, `404.html`) | Block / Classic Templates | Theme sở hữu doctype/html/head/body và một vùng `od:layout` tên `main` trong `<main>`; Studio chỉ override AST vùng này, theo đúng `theme_id` + target. Không render root fragment. |
| **Template Part** | `template-part/*.html` (gồm `header.html`/`footer.html`) · `{{ od_part("<key>") }}` · Block `core/template-part` | Template Parts | Thành phần dùng lại; `part_formats` chọn HTML hoặc native comment-block AST. Studio và public dùng cùng nguồn mặc định/override, chỉ ở các vị trí root gọi tường minh. |
| **Page Layout** | `page-layouts/*.html` (`full_width`, `sidebar`, `canvas`…) | Page Templates | Bố cục có tên chọn ở sidebar màn sửa Page; không thay đổi nội dung hay trạng thái xuất bản của Page. `canvas` không gọi `header`/`footer`. |
| **Content Slot** | Block `core/entry-content` trong AST vùng main | `the_content()` / Post Content block | Đúng 1 vị trí do core kiểm soát để chèn nội dung bản ghi (editor HTML đã lọc hoặc Builder AST đã render) vào entry template; listing không có entry slot. |
| **Reading Settings** | `site_reading_settings` · `/api/admin/settings/reading` | Settings → Reading (Homepage / Posts page) | Cấu hình atomic 2 Page ID độc lập (`homepage_page_id` cho `/`, `posts_page_id` cho archive `post`) đi qua 1 route authority (`storage/permalinks.rs`). |
| **Template Engine (Trusted + Sanitization)** | `opendash_template_sec::template_sec` ([ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)) | N/A (Ràng buộc vận hành OpenDash) | Theme và Declarative Blocks của Theme/Plugin chạy thống nhất qua MiniJinja `Trusted` (`extends`/`include`/`macro`/`\| safe`, `AutoEscape::Html` mặc định cho dữ liệu nội dung, giới hạn DoS `TEMPLATE_FUEL_LIMIT = 1_000_000`, `MAX_BLOCK_FUEL_PER_NODE = 100_000`, `MAX_RENDERED_HTML_BYTES = 8 MiB`, chống `</style>` breakout và chống giả mạo nonce/marker nội bộ `OD_*`; `TemplateTrustMode` / `render_trusted_html: false` đã được gỡ bỏ ở V1). Đầu vào của khách vãng lai (`sanitize_richtext`, `validate_extension_html` nếu dùng) tiếp tục được lọc nghiêm ngặt ở ranh giới công khai. |

---

## 7. Kiểm tra Quy chuẩn Tự động

Bắt buộc chạy sau mỗi thay đổi code hoặc tài liệu:

```powershell
python3 cms/scripts/check-standards.py
python3 cms/scripts/check-standards.py --self-test
python3 cms/scripts/check-plans.py
python3 cms/scripts/check-plans.py --self-test
```


## Auth Security, Reset Password, Sessions & 2FA Contract
- Pure cryptographic/validation helpers (`totp`, `totp_qr` SVG/otpauth QR matrix, recovery-code formatting, email normalization) live in `opendash_core::{totp, totp_qr}` with zero I/O or SQLite dependencies.
- 2FA TOTP secrets are encrypted/stored out-of-DB by `AuthSecretStore` under `database/secrets/auth/` (sibling to `database/secrets/smtp/`), backed up/restored atomically via `storage::restore_auth`.
- Sessions enforce sliding idle TTL, `mfa_setup_only` capability restriction (`require_session_allow_mfa_setup` / `require_session_with_csrf_allow_mfa_setup`), dynamic policy gates (`optional` / `require_admin` / `require_all`) across cookie sessions, PATs, and OAuth tokens, and atomic revocation of sessions + PATs + OAuth + reset/login challenges on password reset or 2FA reset.
- Offline VPS recovery is available via `opendash auth reset-2fa` and `opendash auth reset-password --password-stdin` holding `SiteCoordinator::acquire(paths)`.
