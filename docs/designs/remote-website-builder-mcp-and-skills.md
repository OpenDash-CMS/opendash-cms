# Full-Stack Remote Website Builder over MCP/API v1 & Skills Suite V3 (`remote-website-builder-mcp-and-skills`)

**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner confirmed "duyệt" in chat on 2026-12-06 after Step 3 review of Draft spec on feat/remote-website-builder-mcp-and-skills (base dbca3dab1).
**Author:** Orion / Elephant
**Created:** 2026-12-06
**Last Updated:** 2026-12-06
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0 (pure Rust std/existing crates + TypeScript + Python 3.11+ stdlib)
**Target Branch / Worktree:** `feat/remote-website-builder-mcp-and-skills` (`../worktrees/orion-remote-website-builder-mcp-and-skills`)
**Goldfish Review:** Round 1 completed & resolved (`egm-design`, `egm-codebase-details`, `egm-structural` · 2026-12-06 · `origin/main@dbca3dab1` · `0` remaining Blocker/Major — see [report](reviews/remote-website-builder-mcp-and-skills/goldfish_review_report.md))

---

## 1. Overview

Đặc tả này triển khai **Phương án 2** — hoàn thiện khả năng để một AI Agent bên ngoài có thể **thiết kế, lập trình Theme + Plugin JS, nạp ảnh + Contact Form, dịch đa ngôn ngữ và chạy QA trình duyệt 4 khung nhìn cho một website hoàn chỉnh 100% qua MCP (`/mcp`) và REST API v1 (`/api/v1/*`)** mà không cần quyền CLI hoặc truy cập shell cục bộ trên máy chủ OpenDash:

1. **Mở khóa 5 mảnh ghép ở tầng `/mcp`, `/api/v1/*` và Token Auth (kèm đóng chặt ranh giới quyền Admin/Scoped):**
   - Thêm preset quyền `TokenPreset::FullStackDeveloper` (`"full_stack_developer"`) gộp đủ 11 scoped capabilities phi-legacy (`oauth_supported_scopes()`), trong khi giữ nguyên nguyên trạng 2 preset cũ (`full_site_builder`, `theme_developer`).
   - Bổ sung guard `require_admin_api_scope` / `require_admin_api_scope_for_mutation` để ngăn Cookie `Role::Editor` (và token không phải Admin) leo thang trên các route `/api/v1/*` quản trị (`blueprint/apply`, `contact/forms*`, `plugins/{slug}/{settings,logs,jobs,retry,files}`).
   - Hỗ trợ `BlueprintMediaSpec` từ xa (`media_id` và `data_base64` JPEG/PNG/WebP qua `DECODE_SLOTS` + `spawn_blocking`), gắn kiểm tra scope chi tiết theo từng mục trong blueprint (`DesignWrite`, `SchemaWrite`, `ContentWrite`, `ContentPublish`, `MediaWrite`, `ContentRead`), trả `media_ids` + `form_ids` trong `BlueprintApplyReport`, và mở `POST /api/v1/blueprint/apply` (cùng định tuyến CLI `--url` & stdio `mcp/tools.rs` sang `/api/v1/*` và `/mcp`).
   - Bổ sung CRUD Contact Forms qua `/api/v1/contact/forms` và MCP (`list_contact_forms`, `create_contact_form`, `update_contact_form`, `delete_contact_form`), bảo vệ secret Google Sheets gắn kèm trước thao tác xóa qua Bearer Token.
   - Tự động biên dịch `.po` → `.mo` trên server (và xóa `.mo` mồ côi khi xóa `.po`) ngay trong chu trình validate + ghi nguyên tử khi cập nhật hoặc reload Theme/Plugin.
   - Mở khóa điều khiển Plugin từ xa: hỗ trợ `content_base64` / `encoding=base64` **chặt chẽ** chỉ cho binary `assets/*` Schema 4 (`public_asset_mime`, kiểm tra magic bytes + chặn `.svg`/`.html`/`plugin.wasm`), cùng nhóm tool/route đọc-ghi `settings` (`SecretStore` redacted + `If-Match`), `logs`, `jobs` + `retry`, và chạy thử `actions` phi-lifecycle (`mutationLease` đầy đủ + chặn `content_restore`/`content_purge`).
2. **Nâng cấp bộ 4 Skills, QA/Validators & `opendash://docs/ai` (`opendash-theme-kit` `v1.2.0`):**
   - Sửa tài liệu `opendash://docs/ai` (`schemas.rs`) và `schema_json_for_kind("blueprint")`, bỏ hướng dẫn gửi Scoped Token vào `/api/admin/*`.
   - Thêm cẩm nang `.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md` hướng dẫn lắp ghép website sống hoàn chỉnh qua `/mcp` & `/api/v1/*`; sửa bảng biến CSS singular `--od-{color,font,radius,spacing,shadow}-*` cùng key chuẩn Token-First `--od-token-*` trong `assets-js-and-functions.md`; thêm mục tra nhanh `props` core blocks trong `studio-blocks-catalog.md`.
   - Nâng cấp `check_theme_quality.py` bắt lỗi viết sai `core/<slug>` block ID trong patterns/parts/templates.
   - Mở endpoint xác thực `GET /api/v1/themes/{slug}/assets/{*path}` (`SiteRead`) và nâng cấp `visual_qa_runner.py` chế độ `--preview-theme <slug>` (dùng `page.goto` + `page.route` giữ nguyên origin & `Content-Security-Policy` headers thực, đọc `OPENDASH_TOKEN` qua env) để QA 4 khung nhìn **trước khi kích hoạt theme**.

---

## 2. The Problem

Sau đợt rà soát đồng thời cả 4 skills mới và toàn bộ endpoints `/mcp` + `/api/v1/*` tại `main@dbca3dab1` (đã xác minh thêm ở vòng Goldfish Round 1), hệ thống còn **2 nhóm điểm nghẽn thực tế**:

1. **Điểm nghẽn & Bẫy bảo mật ở tầng `/mcp`, `/api/v1/*` và `auth.rs`:**
   - **Bẫy phân quyền Token & khoảng trống `SessionCookie` Editor (`cms/crates/opendash-core/src/api_auth.rs#L106-L138`, `cms/crates/opendash-server/src/auth.rs#L327-L355`):** `full_site_builder` thiếu `theme_code:write`, `theme_developer` thiếu `content:publish` & `plugin_code:write`; `schemas.rs#L309-L323` lại hướng dẫn gửi Bearer token vào `/api/admin/*`. Ngoài ra, `require_api_scope*` bỏ qua kiểm tra vai trò với `SessionCookie`, nên nếu gắn lên endpoint quản trị mới sẽ cho phép `Role::Editor` thao tác quyền Admin.
   - **Blueprint từ xa thiếu ảnh, thiếu `/api/v1/blueprint/apply` & chưa nguyên tử (`cms/crates/opendash-server/src/storage/blueprint/{mod.rs#L234-L260,media.rs#L108-L126,L219-L247}`):** `media[].file` bị cấm qua HTTP/MCP (đúng bảo mật), chưa nhận `media_id`/`data_base64`; `media/service.rs#L47-L61` chỉ hỗ trợ JPEG/PNG/WebP (không hỗ trợ GIF dù `blueprint/media.rs#L29` từng liệt kê `"gif"`); `activate_folder_theme` hiện chạy trước khi kiểm tra conflict/reading slug; `cleanup_unreferenced_media` mới xóa dòng `media_assets` mà chưa xóa file trong `uploads/`.
   - **Thiếu CRUD Contact Forms từ xa (`cms/crates/opendash-server/src/routes/mcp_http/dispatch.rs#L198-L199`):** Chỉ có `list_contact_submissions` và `triage_contact`; chưa có CRUD `/api/v1/contact/forms` và MCP tools tương ứng.
   - **Bản dịch `.po` viết qua MCP bị `.mo` cũ che khuất (`cms/crates/opendash-server/src/storage/theme/live_bundle_builder.rs#L87-L104`, `cms/crates/opendash-server/src/l10n/registry.rs#L339-L370`, `cms/crates/opendash-server/src/plugin/package_l10n.rs#L103-L129`):** `.mo` luôn được ưu tiên đọc trước `.po` nên bản dịch `.po` sửa từ xa (sau khi đã có `.mo`, ví dụ `fork_theme("opendash-starter")` giữ `text_domain: "opendash-starter"`) không tự áp dụng nếu thiếu `.po` → `.mo` sync (trong khi phải tôn trọng trần `32` file `languages/` và `104` file plugin).
   - **Plugin viết qua MCP thiếu kiểm soát vận hành & hở text `assets/*.svg` (`cms/crates/opendash-server/src/storage/plugin/editor_ops/mod.rs#L183-L197`, `cms/crates/opendash-server/src/routes/api_v1/plugins.rs#L19`):** `classify_plugin_file` đang để `.svg`/`.html` thuộc `text_ok = true` dưới `assets/` (trong khi `PluginPackage` Schema 4 chỉ cho phép 14 MIME không có SVG), `routes/api_v1/plugins.rs` vẫn dùng `PutFileBody` chỉ text, và thiếu endpoints/MCP đọc-ghi `settings`, `logs`, `jobs`, `actions`.
   - **Preview Theme chưa kích hoạt bị `404` asset trên `main` (`cms/crates/opendash-server/src/storage/theme/preview_loader.rs#L43-L51`, `cms/crates/opendash-server/src/routes/themes/package_assets.rs#L144-L148`):** Ở chế độ lưu trữ Calendar mặc định, preview non-active theme sinh URL `/theme/folder-{slug}-{digest12}/assets/*` và folder theme mới `create`/`fork` chưa có dòng trong `installed_packages` nên mọi asset CSS/JS/font đều trả `404`.
2. **Khoảng trống trong 4 Skills & Validators:**
   - Thiếu playbook lắp ghép site sống qua MCP/REST, `assets-js-and-functions.md#L9-L19` còn ghi nhầm tên biến số nhiều (`--od-colors-*`, `--od-fonts-*`, `--od-radii-*`), `studio-blocks-catalog.md` thiếu bảng tra nhanh `props`, `check_theme_quality.py` chưa kiểm danh sách 54 `core/*` block IDs, và `visual_qa_runner.py` thiếu mode `--preview-theme` từ xa.

---

## 3. Goals & Non-Goals

### Goals
1. Bổ sung `TokenPreset::FullStackDeveloper` (`full_stack_developer`) trong Core & Admin UI mà không thay đổi scope của `full_site_builder` và `theme_developer`; khóa chặt kiểm tra `Role::Admin` + scope chi tiết cho các route/tool mới.
2. Cho phép `blueprint_apply` (`/mcp` và mới `POST /api/v1/blueprint/apply`) nhận `media[].media_id` hoặc `media[].data_base64` (PNG/JPEG/WebP, qua `DECODE_SLOTS` + `spawn_blocking`, dọn đĩa sạch khi lỗi, preflight trước khi đổi theme active), và trả về `media_ids`, `form_ids`.
3. Mở đầy đủ CRUD Contact Forms trên `/api/v1/contact/forms` và `/mcp` (bảo toàn CAS và secret Google Sheets).
4. Tự động biên dịch đồng bộ `.po` → `.mo` (và xóa `.mo` mồ côi khi xóa `.po`) ngay trong bước validate + staged write cho cả Theme và Plugin.
5. Mở khóa Plugin Settings, Logs, Jobs (+ Retry), non-lifecycle Actions (`MutationLease` đầy đủ, chặn `content_restore`/`content_purge`), và `content_base64`/`encoding=base64` chặt chẽ cho binary `assets/*` Schema 4 (đồng thời đóng lỗ hổng `.svg`/`.html` text dưới `assets/`).
6. Mở `GET /api/v1/themes/{slug}/assets/{*path}` (`SiteRead`), nâng cấp `schemas.rs` + `openapi.rs`, 4 skills + `opendash-theme-kit` (`v1.2.0`), `check_theme_quality.py`, và `visual_qa_runner.py` (`--preview-theme` giữ nguyên real origin & HTTP CSP), kèm `0` xung đột với PR #698 đang mở.

### Non-Goals
- **0 SQL migrations** và **0 dependency mới** (Rust/npm/Python).
- **Không** mở upload/edit `plugin.wasm` hoặc `languages/*.mo` qua base64 từ xa (giữ [PLUGIN_ABI.md](../contracts/PLUGIN_ABI.md); `.mo` chỉ đọc/sinh tự động từ `.po`).
- **Không** cho phép chạy action mang capability `content_restore` hoặc `content_purge` (hoặc kích hoạt `confirmation`) qua Bearer Token / MCP.
- **Không** thay đổi hành vi `/api/admin/*` từ chối Scoped API Token (`tests/ops/api_tokens.rs` giữ nguyên) và **không** mở asset của theme chưa kích hoạt ra URL công khai không xác thực.
- **Không** đưa các block/helper Commerce của PR #698 (`core/product-*`, `od_products`) vào `core-blocks` catalog ở nhánh này.

---

## 4. Critical User Journeys (CUJs)

- **CUJ 1 — Dựng trọn website từ đầu qua `/mcp` & `/api/v1` bằng 1 Scoped Token:**
  - **Given:** Admin cấp 1 token preset `full_stack_developer`.
  - **When:** Agent tạo/fork theme (`create_theme`, `fork_theme`, `write_theme_files`), tạo Contact Form (`create_contact_form` hoặc nhúng vào blueprint), chạy `POST /api/v1/blueprint/apply` (hoặc MCP `blueprint_apply`) kèm `media[].data_base64` / `media[].media_id`, và chỉnh menu/reading/SEO.
  - **Then:** Ảnh PNG/JPEG/WebP lưu qua `MediaStore` (`uploads/`), `$media:<key>` & `$form:<slug>` khớp chính xác vào entries/builder blocks, `BlueprintApplyReport` trả về `media_ids` và `form_ids`, cập nhật `/api/v1/contact/forms/{id}` giữ đúng CAS `If-Match: "vN"`, còn Cookie `Role::Editor` bị từ chối `403`.
- **CUJ 2 — Tác giả Plugin Schema 4 + Cấu hình Secrets + Gỡ lỗi Logs/Jobs hoàn toàn từ xa:**
  - **Given:** Agent phát triển một plugin JS Schema 4 (`manifest_schema: 4`, `public_assets`, `settings_schema` có `type: "secret"`, `actions`, `jobs`) qua `/mcp` hoặc `/api/v1/plugins/*`.
  - **When:** Agent ghi `assets/badge.png` bằng `content_base64`, ghi `languages/<id>-vi.po`, bật plugin (`toggle_plugin`), cập nhật settings + secret (`update_plugin_settings`), chạy thử non-lifecycle action (`run_plugin_action`), và đọc `list_plugin_logs` / `list_plugin_jobs` / `retry_plugin_job`.
  - **Then:** Asset binary hợp lệ qua magic bytes & `public_asset_mime` (`.svg`/`.html`/polyglot và `plugin.wasm` bị chặn `400`/`422`), secret được lưu qua `SecretStore` và che khi đọc lại, `.mo` tự biên dịch, còn action `content_restore`/`content_purge` bị chặn `403`.
- **CUJ 3 — Dịch Theme qua MCP có hiệu lực ngay sau `fork_theme`:**
  - **Given:** Agent fork `opendash-starter` sang folder theme mới (theme fork giữ `text_domain` khai báo trong `theme.json` và đã có sẵn `<text_domain>-vi.mo`).
  - **When:** Agent cập nhật `languages/<text_domain>-vi.po` (hoặc đổi `text_domain` trong `theme.json` kèm `languages/<new_domain>-vi.po`) qua `write_theme_file` hoặc `write_theme_files`, rồi preview route với `locale: "vi"`.
  - **Then:** Server tự biên dịch đồng bộ `<text_domain>-vi.mo` trước bước sync & làm mới `CatalogRegistry`; chuỗi dịch mới xuất hiện ngay trên HTML mà không cần chạy CLI.
- **CUJ 4 — QA trình duyệt 4 khung nhìn cho Theme chưa kích hoạt:**
  - **Given:** Theme mới viết xong trên site từ xa (`create_theme` hoặc `fork_theme`, chưa `activate_theme` nên chưa nằm trong `installed_packages` công khai).
  - **When:** Agent chạy `OPENDASH_TOKEN=<pat> python3 .agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py --base-url <url> --preview-theme <slug> --routes /,/blog,/missing:404`.
  - **Then:** Runner giữ origin `<url>` qua `page.goto` + `page.route` (tài liệu lấy từ `POST /api/v1/themes/{slug}/preview` với đủ HTTP status + `Content-Security-Policy` headers, tài nguyên `/theme/folder-<slug>-*` và `/themes/<slug>/assets/*` lấy từ authenticated `GET /api/v1/themes/{slug}/assets/{*path}`), đo đủ 4 viewports (`1440×900`, `1024×768`, `390×844`, `320×568`) với `0px` tràn ngang, `0` lỗi CSP/console/ảnh hỏng, mà không công khai theme nháp.

---

## 5. Technical Plan (Architecture)

```mermaid
flowchart LR
    Agent["External AI Agent (MCP / REST v1)"] -->|"Bearer: full_stack_developer"| MCP["/mcp JSON-RPC (4 MiB)"]
    Agent -->|"Bearer + If-Match"| APIV1["/api/v1/* REST (12–24 MiB)"]

    subgraph Guard["Admin + Granular Scope Auth (auth.rs)"]
        G["require_admin_api_scope*\n(Role::Admin + ApiScope + SafeMode)"]
    end

    MCP & APIV1 --> Guard
    Guard --> BP["Blueprint Media + Preflight\n(DECODE_SLOTS + spawn_blocking + cleanup)"]
    Guard --> CF["Contact Forms CRUD\n(storage::contact + Sheet Secret Guard)"]
    Guard --> L10N["l10n_compile_sync\n(pre-validation .po -> .mo + File/Size Caps)"]
    Guard --> PLG["Plugin Assets B64 & Ops\n(magic-bytes + settings/logs/jobs/actions)"]
    Guard --> PRV["Preview Asset Reader\nGET /api/v1/themes/{slug}/assets/*"]
```

### 5.1. `TokenPreset::FullStackDeveloper` & Admin Scope Guards (`opendash-core/src/api_auth.rs`, `opendash-server/src/auth.rs`, `ApiTokensPanel.tsx`)
- Giữ nguyên `TokenPreset::FullSiteBuilder` và `TokenPreset::ThemeDeveloper` để mọi bài test và chính sách least-privilege cũ tiếp tục đúng.
- Thêm `TokenPreset::FullStackDeveloper` (`"full_stack_developer"`) trả đủ **11** scopes non-legacy (`oauth_supported_scopes()`): `SiteRead`, `ContentRead`, `ContentWrite`, `ContentPublish`, `BuilderWrite`, `DesignWrite`, `MediaWrite`, `SchemaWrite`, `ThemeCodeWrite`, `PluginCodeWrite`, `McpAccess` (cấm tuyệt đối `LegacyAdmin`). Bổ sung tùy chọn vào `<select>` của `cms/admin/src/features/users/ApiTokensPanel.tsx` và chuỗi dịch trong `cms/l10n/{opendash.pot,vi.po}`.
- Bổ sung vào `cms/crates/opendash-server/src/auth.rs` hai helper `require_admin_api_scope` và `require_admin_api_scope_for_mutation`: kiểm tra `session.user.role == Role::Admin` cho **cả** `SessionCookie` lẫn `BearerToken` trước khi áp `scopes_grant` + `require_csrf` + Safe Mode check, dùng trên mọi route `/api/v1/*` & tool `/mcp` thuộc cấp quản trị mới trong spec này (chống Cookie `Role::Editor` leo thang đọc/sửa secrets hoặc apply blueprint).

### 5.2. Remote `SiteBlueprintV1` Media, Report IDs, Granular Scopes & `POST /api/v1/blueprint/apply`
- **Hợp đồng `cms/crates/opendash-core/src/blueprint/mod.rs`:**
  - Mở rộng `BlueprintMediaSpec` thêm `media_id: Option<String>`, `data_base64: Option<String>`, `content_type: Option<String>`.
  - Ràng buộc trong `SiteBlueprintV1::validate()`: mỗi phần tử `media[i]` chỉ được khai báo **duy nhất 1 nguồn** (`file` XOR `media_id` XOR `data_base64`); `media_id` `1..=128` ký tự không điều khiển; `data_base64` không rỗng, độ dài chuỗi thô `<= 11_500_000` và số ký tự non-whitespace `<= 11_184_812` (khớp trần giải mã `<= 8 MiB` `MAX_MEDIA_BYTES = 8_388_608`).
  - Mở rộng `BlueprintApplyReport` thêm `media_ids: BTreeMap<String, String>` và `form_ids: BTreeMap<String, i64>` (`#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]`).
- **Xử lý an toàn ở `cms/crates/opendash-server/src/media/ingest.rs`, `storage/blueprint/{mod.rs,preflight.rs,media.rs,forms.rs}`:**
  - Tách phần preflight & build report sang module mới `storage/blueprint/preflight.rs` (giữ `storage/blueprint/mod.rs` dưới trần `<= 600` LOC!).
  - Exposed shared decode limiter `acquire_decode_slot()` từ `media/ingest.rs` (`DECODE_SLOTS` `Semaphore(2)`).
  - Hỗ trợ `BlueprintMediaSpec::file` **chỉ** ở CLI offline (`opts.assets_root.is_some()`). Với HTTP/MCP (`assets_root: None`), cấm `file`, chấp nhận `media_id` và `data_base64`:
    - `data_base64`: kiểm tra tổng kích thước dự kiến toàn blueprint `<= 16 MiB` (lưu ý `/mcp` `4 MiB` JSON-RPC body giới hạn thực tế ~2.9 MiB binary/request, còn `POST /api/v1/blueprint/apply` `16 MiB` body giới hạn ~11.9 MiB/request), giải mã bằng `decode_base64_bounded(..., MAX_MEDIA_BYTES)` (đồng thời nâng cấp `tools_design.rs#L324` và `api_v1/media.rs#L63` dùng `decode_base64_bounded` thay `decode_base64`), chuẩn hóa `content_type` bằng `normalize_media_content_type` (mặc định sniffing nếu omitted) và giải mã **duy nhất 3 định dạng được lõi hỗ trợ (`PNG`, `JPEG`, `WebP` — loại bỏ claim GIF không có trong `service.rs#L47-L61`)** trong `tokio::task::spawn_blocking` sau khi giữ `DECODE_SLOTS`. Khi `already_active == true` (SHA-256 dedup), **không** ghi đè `title`/`alt` của ảnh đang dùng.
    - Nâng cấp `cleanup_unreferenced_media`: ngoài xóa `media_assets`, kiểm tra `media_refs` và xóa dòng `media_variants`/`media_locations` + unlink file thực trên đĩa (`MediaStore`) cho các ảnh mới tạo khi apply thất bại.
    - `media_id`: kiểm tra tồn tại trong `preflight` (trả `422 BlueprintFieldError` ngay cả khi `dry_run: true`); nếu có `title`/`alt` cập nhật bên trong transaction `BEGIN IMMEDIATE` (ánh xạ lỗi `400`/`412` thành `Validation`/`Conflict` thay vì `500 Internal`).
  - **Atomic Ordering (`storage/blueprint/mod.rs`):** Chạy `check_create_only_conflicts_in_conn`, `validate_reading_target` (kiểm tra `reading.home_page_slug` hợp lệ) và toàn bộ preflight **trước** khi gọi `activate_folder_theme`.
- **Scopes chi tiết & Định tuyến `/api/v1/blueprint/apply`:**
  - Tạo `cms/crates/opendash-server/src/routes/api_v1/blueprint.rs` (`POST /api/v1/blueprint/apply`, `DefaultBodyLimit::max(16 * 1024 * 1024)`, `AdmittedMutation`, `require_admin_api_scope_for_mutation`, audit `record_bearer_audit`).
  - Cả `/mcp` `blueprint_apply` lẫn `POST /api/v1/blueprint/apply` đều kiểm tra scope theo nội dung payload ngoài `ApiScope::DesignWrite`:
    - Có `content_types`/`field_groups`/`taxonomies` → đòi `ApiScope::SchemaWrite`.
    - Có `terms`/`entries` → đòi `ApiScope::ContentWrite`, và nếu bất kỳ entry nào có `status.as_deref() != Some("draft")` → đòi `ApiScope::ContentPublish`.
    - Có `media` dùng `data_base64` hoặc cập nhật `title`/`alt` trên `media_id` → đòi `ApiScope::MediaWrite`; dùng `media_id` chỉ đọc → đòi `ApiScope::ContentRead`.
  - Cập nhật `cms/crates/opendash-server/src/cli.rs` (cập nhật usage string `run_token_subcommand` hiện `--preset`/`--scopes` và trỏ `--url` sang `/api/v1/blueprint/apply`) và `cms/crates/opendash-server/src/mcp/tools.rs` (`site_info` → `/api/v1/site/overview`, `content_list` → URL-encode `/api/v1/content-types/{ct}/entries`, `blueprint_apply`/`content_upsert` → `/api/v1/blueprint/apply`, `diagnostics_get` → proxy sang `/mcp` JSON-RPC `diagnostics_get` giữ nguyên `17` stdio tools để không phá `tests/ops/mcp_stdio.rs#L68`).

### 5.3. Contact Forms CRUD (`/api/v1/contact/forms` & `/mcp`)
- Tạo mới `cms/crates/opendash-server/src/routes/api_v1/contact_forms.rs` & `cms/crates/opendash-server/src/routes/mcp_http/tools_contact.rs` tái sử dụng `storage::contact::{list_forms, get_form, create_form, update_form, delete_form}`:
  - REST endpoints: `GET/POST /api/v1/contact/forms` (`DefaultBodyLimit::max(64 * 1024)`), `GET/PUT/DELETE /api/v1/contact/forms/{id}` (`ETag: "vN"`, bắt buộc `If-Match: "vN"` ở `PUT`/`DELETE`, `AdmittedMutation`, `require_admin_api_scope` / `require_admin_api_scope_for_mutation`).
  - MCP tools: `list_contact_forms`, `create_contact_form`, `update_contact_form`, `delete_contact_form` (yêu cầu tường minh `id > 0` và `version >= 1`, cấm mặc định `1`).
  - **Bảo vệ Secret Google Sheets khi xóa:** Trong `delete_form` REST v1 & MCP, nếu caller là `BearerToken` và form đang có bản ghi cấu hình `contact_form_sheet_configs` (lấy qua `storage::contact_sheets::get_config`), từ chối xóa (`403`/`409`) để Bearer token không xóa mất secret integration; với Cookie Admin, thực hiện dọn `cleanup_unused_secret_blob` qua `Option<Extension<SecretStore>>` (fallback `SitePaths`) giống `routes/contact.rs#L130-L133`.

### 5.4. Server-Side Automatic `.po` → `.mo` Sync (`storage/l10n_compile_sync.rs` & `file_editor_helpers.rs`)
- Tạo mới `cms/crates/opendash-server/src/storage/l10n_compile_sync.rs` (thuần logic `BTreeMap<String, Vec<u8>>` không đọc ngoài workspace):
  - **Khi ghi/batch file (Theme & Plugin):** Với mỗi file `languages/<stem>.po` được ghi (`explicit_written`, so khớp ASCII không phân biệt hoa/thường với `.mo` hiện có để chống va chạm tên file), nếu batch không tự gửi đồng thời `languages/<stem>.mo`, gọi `opendash_core::l10n::compile_po_to_mo` và ghi đè/bổ sung đúng tên chuẩn `languages/<stem>.mo` vào `sim_files` **trước** bước validate (`MAX_THEME_LOCALE_FILES = 32` và `MAX_PLUGIN_L10N_FILES = 32` / `MAX_PLUGIN_FILES = 104` / `MAX_PLUGIN_L10N_FILE_BYTES = 256 KiB`).
  - **Khi xóa `.po`:** Tự xóa `languages/<stem>.mo` cùng cặp khỏi `sim_files` / đĩa (trừ khi batch giữ lại có chủ đích).
  - **Khi `reload_theme` / `reload_plugin_from_disk`:** Duyệt `languages/<stem>.po` hiện có: nếu `languages/<stem>.mo` đã tồn tại thì cập nhật nếu byte biên dịch mới khác byte cũ; nếu `.mo` chưa tồn tại thì chỉ tạo thêm khi tổng số file `languages/` vẫn `<= 32` (và plugin tổng `<= 104`), trả diagnostic rõ ràng nếu vượt ngưỡng thay vì làm hỏng gói hiện hữu.
- Tách logic ghi/xóa file đơn lẻ dùng chung giữa `routes/themes/file_editor.rs`, `routes/api_v1/themes_files.rs`, và `routes/mcp_http/tools_theme.rs` sang `cms/crates/opendash-server/src/routes/themes/file_editor_helpers.rs` (`[Create]`) để thực hiện staged write/delete nguyên tử cho cả `.po` + sidecar `.mo` đồng thời giảm `tools_theme.rs` xuống dưới ngưỡng `600` LOC (hiện đang đúng `600/600` LOC). Ghi nhận thực tế `refresh_active_theme_runtime` (`routes/themes/file_editor.rs#L138-L150`) đã gọi `catalog_registry.reload_site_with_active_packages`, đồng thời kiểm tra làm mới tương ứng khi đổi/xóa l10n file theme/plugin.

### 5.5. Plugin Remote Operations, Schema-4 Binary `assets/*` & Preview Theme Asset Endpoint
- **Siết chặt & Mở khóa `assets/*` trên `storage/plugin/editor_ops/` & `plugin/package.rs`:**
  - Sửa `classify_plugin_file` (`editor_ops/mod.rs#L179-L197`): với mọi path dưới `assets/`, **chỉ chấp nhận** khi `opendash_core::plugin::public_asset_mime(rel).is_some()`. Chia rõ **Text** (`css|js|mjs` `<= 2 MiB`) vs **Binary** (`png|jpg|jpeg|webp|gif|avif|ico|woff2|woff|ttf|otf` `<= 8 MiB`); **từ chối tuyệt đối `.svg`, `.html`, `.sql`, `.txt`, `.md` dưới `assets/` và cấm `plugin.wasm` / `languages/*.mo`** qua cả `content` lẫn `content_base64` trên write (cả `routes/plugin/file_editor.rs` lẫn `routes/api_v1/plugins.rs` + `/mcp`, dùng chung codec `PluginPutFileBody` hỗ trợ `content` XOR `content_base64`).
  - Thêm hàm kiểm tra magic bytes theo từng đuôi mở rộng + từ chối prefix `<svg`, `<?xml`, `\0asm`, `<html`, `<!doctype`, `<script`, `<iframe`, `<body` cho binary `assets/*` trong `storage/plugin/editor_ops/mod.rs` & `plugin/package.rs`.
  - Đồng bộ trần bên trong `validate_plugin_file_map`: kiểm tra chính xác **`MAX_PLUGIN_FILES = 104`** và **`MAX_UNCOMPRESSED_TOTAL_BYTES = 10 MiB`** + depth `<= 4` **trước** khi ghi đĩa ở cả `write_plugin_text_file` (đổi tên hoặc mở rộng `write_plugin_file_with_options`) và `apply_plugin_files_batch_with_binary_limit` (trên MCP: mỗi asset binary `<= 2.5 MiB`, tổng batch `<= 4 MiB`; trên REST `/api/v1/plugins/{slug}/files/{*path}`: single asset `<= 8 MiB` với `DefaultBodyLimit::max(12 * 1024 * 1024)` và batch `<= 4 MiB`, tất cả nằm dưới tổng gói `10 MiB`).
  - Hỗ trợ `encoding: "utf8" | "base64"` trên `read_plugin_file` **chỉ** cho `assets/*` binary & text (tiếp tục chặn đọc base64 trên `plugin.wasm` và `languages/*.mo`).
- **Plugin Settings, Logs, Jobs & Non-Lifecycle Actions (`routes/api_v1/plugin_ops.rs`, `routes/mcp_http/tools_plugin_ops.rs`):**
  - `GET/PUT /api/v1/plugins/{slug}/settings`: giải quyết `slug -> plugin_id` (yêu cầu `resolved.is_installed`), dùng `require_admin_api_scope` (`SiteRead`) / `require_admin_api_scope_for_mutation` (`PluginCodeWrite` + Safe Mode `503` cho cả Cookie và Bearer + `AdmittedMutation`), tái sử dụng `get_plugin_manifest_for_settings`, `get_plugin_settings_redacted`, `put_plugin_settings`, đổi `maybe_spawn_projection_recompute` thành `pub(crate)`, truyền `lease` + `ExecutionPrincipal` thật của `actor.user.role` vào `AsyncHookJob`, trả `ETag: "vN"`.
  - `GET /api/v1/plugins/{slug}/logs?limit=1..=100` (`SiteRead` + `Role::Admin` guard), `GET /api/v1/plugins/{slug}/jobs?status=...` (`SiteRead` + `Role::Admin` guard), `POST /api/v1/plugins/{slug}/jobs/{job_id}/retry` (`PluginCodeWrite` + Safe Mode `503` cho mọi caller + `AdmittedMutation`, gọi `job_wakeup`).
  - `POST /api/v1/plugins/{slug}/actions/{action}` (`DefaultBodyLimit::max(256 * 1024)`, nhận `Bytes` cho phép body rỗng): kiểm `resolved.is_installed && resolved.enabled`, đọc manifest trước — nếu `action_decl.capabilities` có `"content_restore"` hoặc `"content_purge"` thì trả ngay `403 Forbidden`; ngược lại di chuyển `lease` (không drop `_lease` sớm!) qua `execute_plugin_action` + `enqueue_plugin_action_hooks`, và kiểm tra lớp thứ 2 `outcome.confirmation.is_some()` trả `403`.
  - 6 MCP tools tương ứng: `get_plugin_settings`, `update_plugin_settings`, `list_plugin_logs`, `list_plugin_jobs`, `retry_plugin_job`, `run_plugin_action`.
- **Authenticated Preview Theme Asset Endpoint (`routes/api_v1/themes.rs` & `themes_files.rs`):**
  - Thêm `GET /api/v1/themes/{slug}/assets/{*path}` (`require_admin_api_scope(..., ApiScope::SiteRead)`): cho phép đọc trực tiếp file asset hợp lệ của **bất kỳ** folder theme hợp lệ nào (kể cả theme mới tạo chưa active / chưa có trong `installed_packages`), trả đúng MIME (`theme_asset_mime`), `X-Content-Type-Options: nosniff`, `Cache-Control: no-store`, dùng làm nguồn asset cho `visual_qa_runner.py --preview-theme` mà không lộ theme chưa active ra URL công khai.

### 5.6. Nâng cấp `schemas.rs`, `openapi.rs`, 4 Skills V3, Validators & `opendash-theme-kit`
- **`cms/crates/opendash-core/src/schemas.rs` & `routes/api_v1/openapi.rs`:**
  - Cập nhật `ai_docs_markdown()` (giữ toàn bộ từ khóa `od_query_page`, `24 MiB`, `2.5 MiB`, `overrides/reset`, `get_block_schema` mà unit test `schemas.rs#L400-L406` đang kiểm): sửa rõ Bearer Scoped Token (`full_stack_developer`, v.v.) dùng `/api/v1/*` và `/mcp` (không gửi vào `/api/admin/*`), xóa `write_theme_file` khỏi nhóm plugin tools, tài liệu hóa `blueprint` remote media, Contact Forms CRUD, auto `.po` → `.mo`, và Plugin Ops + binary `assets/*`.
  - Cập nhật `schema_json_for_kind("blueprint")` ghi rõ `oneOf` của `media[].{file,media_id,data_base64}` và 3 MIME ảnh hỗ trợ (`image/png`, `image/jpeg`, `image/webp`).
  - Cập nhật `openapi.rs` thêm đủ path specs mới (`/api/v1/blueprint/apply`, `/api/v1/contact/forms*`, `/api/v1/plugins/{slug}/{settings,logs,jobs,jobs/{job_id}/retry,actions/{action}}`, `/api/v1/themes/{slug}/assets/{path}`).
- **4 Skills & `cms/packages/opendash-theme-kit/` (`v1.2.0`):**
  - Tạo `.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md` (trỏ từ `opendash-stitch-to-theme/SKILL.md`, `opendash-theme-authoring/SKILL.md`, và `blueprint-and-seed.md`): playbook từng bước dựng site qua MCP/REST (chọn `full_stack_developer`, `If-Match: "vN"` vs `version`, `120 req/min`, upload/blueprint ảnh, Contact Forms CRUD, compose/patch pattern, Studio override reset, menus/reading/SEO, dịch `.po`).
  - Cập nhật `assets-js-and-functions.md` dùng đúng tên biến singular `--od-color-*`, `--od-font-*`, `--od-radius-*`, `--od-spacing-*`, `--od-shadow-*` và bảng key Token-First chuẩn đọc từ `cms/admin/src/tailwind-public.css:5-27`:
    - `colors`: `primary`, `primary-text`/`primary_text`, `surface`, `surface-alt`/`surface_alt`, `text`/`ink`, `muted`, `border`, `contrast`, `contrast-text`/`contrast_text`, `accent`
    - `fonts`: `heading`, `body`
    - `radii`: `card`/`lg`, `button`/`md`
  - Thêm mục `## 3. Core Block Props Quick-Reference` vào cuối `studio-blocks-catalog.md` (nằm **ngoài** thẻ `<!-- contract:core-blocks -->` và `<!-- contract:block-schema-fields -->` để `sync_contract_check.py` không lệch và dễ merge với PR #698).
  - Nâng cấp `check_theme_quality.py` (kèm `--self-test`): chỉ kiểm các block ID có tiền tố `core/*` trong `patterns/*.json`, `template-part/*.html`, và `<!-- od:core/... -->` đối chiếu với danh sách built-in `core/*` (tải động từ `cms/crates/opendash-server/src/builtin_blocks/*/block.json` trong repo, fallback danh sách 54 IDs khi đóng gói standalone) — không động vào block `<theme_id>/*` hay `<plugin_id>/*`.
  - Cập nhật `opendash-plugin-authoring/{SKILL.md,references/plugin-manifest-and-packaging.md,references/routes-templates-and-admin-ui.md,scripts/check_plugin_quality.py}` mô tả chính xác binary Schema-4 `assets/*` qua `content_base64`, cấm `.svg`/`.html` dưới `assets/`, tự compile `.po` → `.mo`, và 6 tools/endpoints `settings`/`logs`/`jobs`/`actions`.
  - Nâng cấp `.agents/skills/opendash-theme-qa/` (`SKILL.md`, `visual-qa-checklist.md`, `scripts/visual_qa_runner.py` kèm `--self-test`):
    - Thêm `--preview-theme <slug>` (đọc PAT từ `OPENDASH_TOKEN` env là chính; cho phép `--token` kèm cảnh báo ẩn secret), `--locale <code>`: dùng `page.goto(base + route_path)` + `page.route` chặn request tài liệu trả về response của `POST /api/v1/themes/{slug}/preview` (`status`, `headers` gồm thực tế `Content-Security-Policy`, `html` gốc — không sửa DOM `<base>`), và chặn subrequest asset theme (`/theme/folder-<slug>-*/assets/*` & `/themes/<slug>/assets/*`) chuyển sang fetch nội bộ trong Python gọi `GET /api/v1/themes/{slug}/assets/{*path}` kèm Bearer token (token không bao giờ đi vào Playwright headers).
    - Nới `has_visible_h1` nhận `main h1, article h1, header h1, section h1, [role="main"] h1` và chuẩn hóa đường dẫn qua `urlsplit` khi loại URL kỳ vọng `:404` khỏi `bad_responses`.

---

## 6. Alternatives Considered

1. **Sửa preset `full_site_builder` thêm `theme_code:write` thay vì thêm `full_stack_developer`:** Bị bác bỏ vì làm thay đổi ranh giới least-privilege đã khóa trong `api_auth.rs#L252-L257`; thêm preset mới tương thích ngược 100%.
2. **Dùng `page.set_content()` + `<base href>` cho `--preview-theme` hoặc mở công khai `/themes/{slug}/assets/*` chưa kích hoạt:** Bị bác bỏ vì `set_content()` chạy ở origin `"null"` làm hỏng kiểm tra `external_urls` và bỏ qua `Content-Security-Policy` HTTP header, còn mở asset công khai làm rò rỉ theme nháp. Kết hợp `GET /api/v1/themes/{slug}/assets/{*path}` (authenticated) + `page.goto` + `page.route` giải quyết triệt để cả hai vấn đề.
3. **Cho phép xóa contact form gắn Google Sheets qua Bearer Token hoặc bỏ qua kiểm tra role trên `SessionCookie`:** Bị bác bỏ vì làm `Editor` cookie hoặc token thiết kế (`ThemeDeveloper`) có thể phá hỏng cấu hình Secret/Blueprint hoặc leo thang lên quyền Admin.

---

## 7. Non-Functional Requirements

- **Bảo mật & Cách ly (M8 / ADR-0020–0023):** Không SQL trong `routes/`; toàn bộ mutation mới chạy dưới `AdmittedMutation`, kiểm tra `Role::Admin` + granular `ApiScope` + Safe Mode (`503`) cho cả Cookie & Bearer, và ghi `record_bearer_audit`. Giữ giới hạn `<= 600` LOC trên mọi file `.rs`/`.ts`/`.tsx` trong `cms/`.
- **Kiểm chứng API Security Thay vì dựa hoàn toàn vào `check-standards.py`:** Vì `cms/scripts/check-standards.py` chỉ phân tích `app.rs` và bỏ qua `merged_extension_routers()`, mọi guard `401`/`403`/`409`/`412`/`422`/`503` của `/api/v1/*` và `/mcp` phải được phủ bởi Rust integration tests trong `tests/ops/` và `tests/site_media_seo/`.
- **Tương thích song song với PR #698 (`feat/opendash-commerce-core`):** Các file giao thoa nhẹ (`api_auth.rs` không đụng từ #698; `blueprint/mod.rs`, `schemas.rs`, `routes/api_v1/{mod.rs,openapi.rs}`, `mcp/tools.rs`, `studio-blocks-catalog.md`) giữ tách biệt rõ ràng tại các block thêm mới.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Mục đích | Ước lượng LOC |
| --- | --- | --- | --- |
| `cms/crates/opendash-core/src/api_auth.rs` | Modify | Thêm `TokenPreset::FullStackDeveloper` + tests | ~295 |
| `cms/crates/opendash-core/src/blueprint/mod.rs` | Modify | Thêm `BlueprintMediaSpec.{media_id,data_base64,content_type}`, `BlueprintApplyReport.{media_ids,form_ids}`, validator | ~545 |
| `cms/crates/opendash-core/src/schemas.rs` | Modify | Sửa `ai_docs_markdown()` (giữ đủ 5 chuỗi assert) + `"blueprint"` schema | ~445 |
| `cms/crates/opendash-server/src/auth.rs` | Modify | Thêm `require_admin_api_scope` & `require_admin_api_scope_for_mutation` (`Role::Admin` guard) | ~435 |
| `cms/crates/opendash-server/src/media/ingest.rs` | Modify | Expose `acquire_decode_slot()` dùng chung `DECODE_SLOTS` | ~290 |
| `cms/crates/opendash-server/src/storage/mod.rs` | Modify | Khai báo `pub mod l10n_compile_sync;` | ~50 |
| `cms/crates/opendash-server/src/storage/l10n_compile_sync.rs` | Create | Auto compile `.po` → `.mo` & cleanup mồ côi cho theme/plugin | ~200 |
| `cms/crates/opendash-server/src/storage/blueprint/mod.rs` | Modify | Preflight conflicts/reading trước `activate_folder_theme`, gọi helper trả IDs | ~585 |
| `cms/crates/opendash-server/src/storage/blueprint/preflight.rs` | Create | Preflight scope checks, `reading` validation & build `media_ids`/`form_ids` | ~180 |
| `cms/crates/opendash-server/src/storage/blueprint/media.rs` | Modify | Hỗ trợ `media_id` & `data_base64` (`DECODE_SLOTS` + `spawn_blocking`, PNG/JPEG/WebP), dọn file đĩa khi rollback | ~360 |
| `cms/crates/opendash-server/src/storage/contact_sheets/{config.rs,mod.rs}` | Modify | Thêm & export helper `has_sheet_config_for_form` / `list_form_ids_with_sheet_config` cho Bearer delete guard | ~185 |
| `cms/crates/opendash-server/src/storage/theme/batch_ops.rs` | Modify | Gọi `l10n_compile_sync` trước `validate_theme_files_detailed` | ~325 |
| `cms/crates/opendash-server/src/storage/theme/live_bundle_builder.rs` | Modify | Đối chiếu nhất quán `.mo`/`.po` runtime với `l10n_compile_sync` | ~165 |
| `cms/crates/opendash-server/src/storage/plugin/editor_ops/mod.rs` | Modify | Chặn SVG/HTML/SQL under `assets/`, magic-byte check, enforce `104` files / `10 MiB` | ~520 |
| `cms/crates/opendash-server/src/storage/plugin/editor_ops/mutations.rs` | Modify | `read_plugin_file` (`encoding=base64` `assets/*`), `write_plugin_file` (`content_base64` + auto `.mo`), validate trước khi ghi | ~480 |
| `cms/crates/opendash-server/src/storage/plugin/editor_ops/batch_reload.rs` | Modify | Hỗ trợ `content_base64` Schema-4 `assets/*` & auto `.po` → `.mo` khi batch/reload | ~310 |
| `cms/crates/opendash-server/src/plugin/package_asset_sec.rs` | Create | Bộ kiểm tra magic bytes, kích thước & anti-polyglot dùng chung cho Schema-4 `assets/*` | ~118 |
| `cms/crates/opendash-server/src/plugin/{package.rs,mod.rs}` | Modify | Xuất `package_asset_sec` & kiểm tra magic bytes / cấm SVG/HTML `assets/*` đồng nhất ở `PluginPackage` | ~595 |
| `cms/crates/opendash-server/src/routes/themes/file_editor_helpers.rs` | Create | Helper ghi/xóa file theme đơn lẻ kèm `.po` → `.mo` & staged rollback | ~190 |
| `cms/crates/opendash-server/src/routes/themes/{file_editor.rs,mod.rs}` | Modify | Xuất & dùng `file_editor_helpers` cho `.po` → `.mo` trên `put_file`/`delete_file`/`reload_theme` | ~425 |
| `cms/crates/opendash-server/src/routes/plugin/packages_and_lifecycle.rs` | Modify | Đổi `maybe_spawn_projection_recompute` sang `pub(crate)` | ~560 |
| `cms/crates/opendash-server/src/routes/plugin/file_editor.rs` | Modify | Thống nhất `PutFileBody` (`content` XOR `content_base64` Schema-4 `assets/*`) & `encoding=base64` | ~310 |
| `cms/crates/opendash-server/src/routes/api_v1/mod.rs` | Modify | Gắn router `blueprint`, `contact_forms`, `plugin_ops` | ~250 |
| `cms/crates/opendash-server/src/routes/api_v1/openapi.rs` | Modify | Mô tả `/api/v1/blueprint/apply`, `/contact/forms*`, `/plugins/*/{settings,logs,jobs,actions}`, `/themes/{slug}/assets/*` | ~130 |
| `cms/crates/opendash-server/src/routes/api_v1/media.rs` | Modify | Thay `decode_base64` bằng `decode_base64_bounded(..., MAX_MEDIA_BYTES)` | ~105 |
| `cms/crates/opendash-server/src/routes/api_v1/blueprint.rs` | Create | Handler `POST /api/v1/blueprint/apply` (`Role::Admin` + granular scopes + `AdmittedMutation`) | ~140 |
| `cms/crates/opendash-server/src/routes/api_v1/contact_forms.rs` | Create | Handlers CRUD `/api/v1/contact/forms` & `/api/v1/contact/forms/{id}` | ~230 |
| `cms/crates/opendash-server/src/routes/api_v1/plugins.rs` | Modify | Dùng `PutFileBody` (`content_base64` tới `8 MiB` / `12 MiB` body), `encoding=base64`, `Role::Admin` guard | ~370 |
| `cms/crates/opendash-server/src/routes/api_v1/plugin_ops.rs` | Create | Handlers `/api/v1/plugins/{slug}/{settings,logs,jobs,jobs/{job_id}/retry,actions/{action}}` | ~310 |
| `cms/crates/opendash-server/src/routes/api_v1/themes.rs` | Modify | Gắn `GET /api/v1/themes/{slug}/assets/{*path}` và reload `.po` → `.mo` | ~300 |
| `cms/crates/opendash-server/src/routes/api_v1/themes_files.rs` | Modify | Dùng `file_editor_helpers` cho `.po` → `.mo` và `GET` non-active theme assets (`SiteRead`) | ~395 |
| `cms/crates/opendash-server/src/routes/mcp_http/mod.rs` | Modify | Truyền `Option<Extension<SecretStore>>` xuống `dispatch::call_http_tool` | ~400 |
| `cms/crates/opendash-server/src/routes/mcp_http/dispatch.rs` | Modify | Đăng ký 4 Contact tools + 6 Plugin Ops tools trong `list_http_tools_json` & dispatcher | ~345 |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs` | Modify | Thay `decode_base64` (`L324`), thêm `Role::Admin` & granular scope checks trên `blueprint_apply` | ~435 |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_theme.rs` | Modify | Dùng `file_editor_helpers` cho `.po` → `.mo` (giữ dưới ~540 LOC) | ~540 |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_theme_lifecycle.rs` | Modify | Đồng bộ `.po` → `.mo` trên `reload_theme` | ~375 |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_plugin.rs` | Modify | Hỗ trợ `content_base64` / `encoding` & `Role::Admin` guard | ~350 |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_contact.rs` | Create | MCP tools `list/create/update/delete_contact_form` | ~220 |
| `cms/crates/opendash-server/src/routes/mcp_http/tools_plugin_ops.rs` | Create | MCP tools `get/update_plugin_settings`, `list_plugin_logs`, `list/retry_plugin_job`, `run_plugin_action` | ~310 |
| `cms/crates/opendash-server/src/cli.rs` | Modify | Đưa `--preset`/`--scopes` vào usage string & chuyển `--url` blueprint sang `/api/v1/blueprint/apply` | ~455 |
| `cms/crates/opendash-server/src/mcp/tools.rs` | Modify | Chuyển stdio HTTP wrappers sang `/api/v1/*` + `/mcp`, URL-encode `content_list`, giữ 17 tools | ~405 |
| `cms/crates/opendash-server/tests/ops/api_tokens.rs` | Modify | Test `FullStackDeveloper`, `Role::Editor` `403`, `/api/v1/blueprint/apply`, & `/api/v1/*` negative scopes | ~360 |
| `cms/crates/opendash-server/tests/ops/blueprint_apply.rs` | Modify | Test `data_base64`, `media_id`, PNG/JPEG/WebP, rollback/disk cleanup, preflight theme activation | ~580 |
| `cms/crates/opendash-server/tests/site_media_seo/contact_forms.rs` | Modify | Test CRUD `/api/v1/contact/forms*`, MCP contact tools, và sheet secret deletion guard | ~340 |
| `cms/crates/opendash-server/tests/theme/api_v1_themes.rs` | Modify | Test auto `.po` → `.mo` (theme + forked starter) & `GET /api/v1/themes/{slug}/assets/*` | ~280 |
| `cms/crates/opendash-server/tests/{plugin.rs,plugin/remote_ops_and_assets.rs}` | Create/Modify | Test plugin Schema-4 binary `assets/*`, SVG/Wasm block, `.po` → `.mo`, settings/logs/jobs/actions `403`/`503` | ~380 |
| `cms/admin/src/features/users/ApiTokensPanel.tsx` | Modify | Thêm `<option value="full_stack_developer">` | ~210 |
| `cms/l10n/opendash.pot` & `cms/l10n/vi.po` | Modify | Chuỗi i18n cho label preset `full_stack_developer` | Catalog PO/POT |
| `cms/scripts/check-i18n-inventory.json` | Modify | Phân loại `rust-error` nội bộ / API developer mới trong S01–S05 cho `check-i18n.mjs --strict` | JSON inventory |
| `cms/crates/opendash-server/src/storage/theme/{types.rs,fallback.rs,read/load_active_theme.rs}` | Modify | Thêm trường `preview_blocks` trên `ActiveTheme` cho preview theme chưa kích hoạt | ~540 max |
| `cms/crates/opendash-server/src/storage/overrides/{preview_theme.rs,root_render.rs,public_render.rs,part_sources.rs,template_preview_data.rs}` | Modify | Nạp & phủ `preview_blocks` in-memory từ `blocks/*` khi render/inspect preview | ~390 max |
| `cms/crates/opendash-server/src/storage/overrides/resolve_2axis/{render_public_builder.rs,resolve_template_2axis_on_connection.rs}` | Modify | Nối `overlay_preview_theme_blocks_on_state` / `overlay_preview_theme_catalog` | <= 585 |
| `cms/crates/opendash-server/src/storage/overrides/candidates/{preview_placeholders.rs,preview_studio_with_cache_and_locale.rs,wrap_entry_body_in_preview_shell_in_tx_with_budget.rs}` & `cms/crates/opendash-server/src/storage/public_content/entry_builder_body.rs` | Modify | Phủ `preview_blocks` trong bộ nhớ cho surface inspection & entry body preview (không ghi SQLite) | <= 592 |
| `.agents/skills/README.md` | Modify | Cập nhật mô tả 4 skills V3 | Doc Markdown |
| `.agents/skills/opendash-stitch-to-theme/SKILL.md` | Modify | Liên kết `remote-site-assembly.md` & `--preview-theme` QA | Doc Markdown |
| `.agents/skills/opendash-stitch-to-theme/references/ia-mapping-matrix.md` | Modify | Bổ sung ánh xạ remote Contact Forms CRUD & `--od-token-*` | Doc Markdown |
| `.agents/skills/opendash-theme-authoring/SKILL.md` | Modify | Liên kết `remote-site-assembly.md`, `full_stack_developer`, & quy tắc auto `.po` → `.mo` | Doc Markdown |
| `.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md` | Create | Cẩm nang dựng website sống qua MCP & REST v1 | Doc Markdown |
| `.agents/skills/opendash-theme-authoring/references/assets-js-and-functions.md` | Modify | Sửa singular `--od-{color,font,radius,spacing,shadow}-*` & bảng khóa `--od-token-*` | Doc Markdown |
| `.agents/skills/opendash-theme-authoring/references/blueprint-and-seed.md` | Modify | Bổ sung `media[].{media_id,data_base64}` & `POST /api/v1/blueprint/apply` | Doc Markdown |
| `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md` | Modify | Thêm `## 3. Core Block Props Quick-Reference` ngoài thẻ `<!-- contract:... -->` | Doc Markdown |
| `.agents/skills/opendash-theme-authoring/references/templates-and-helpers.md` | Modify | Sửa helper asset sang `theme_assets["assets/..."]` + khai báo context `theme_assets` | Doc Markdown |
| `.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py` | Modify | Kiểm tra ID `core/*` hợp lệ trên patterns/parts/templates + `--self-test` | Python stdlib |
| `.agents/skills/opendash-plugin-authoring/SKILL.md` | Modify | Bổ sung binary `assets/*` Schema 4 & `settings`/`logs`/`jobs`/`actions` MCP/REST | Doc Markdown |
| `.agents/skills/opendash-plugin-authoring/references/plugin-manifest-and-packaging.md` | Modify | Ghi rõ `assets/*` allowlist, cấm `.svg`/`.html` & auto `.po` → `.mo` | Doc Markdown |
| `.agents/skills/opendash-plugin-authoring/references/routes-templates-and-admin-ui.md` | Modify | Bổ sung thao tác action/jobs/settings/logs từ xa | Doc Markdown |
| `.agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py` | Modify | Kiểm tra nghiêm ngặt `assets/*` (cấm `.svg`/`.html`/`.sql`) + `--self-test` | Python stdlib |
| `.agents/skills/opendash-theme-qa/SKILL.md` | Modify | Hướng dẫn QA từ xa `--preview-theme` qua `OPENDASH_TOKEN` | Doc Markdown |
| `.agents/skills/opendash-theme-qa/references/visual-qa-checklist.md` | Modify | Checklist kiểm tra non-active preview & CSP giữ nguyên | Doc Markdown |
| `.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py` | Modify | Hỗ trợ `--preview-theme`, `page.route` giữ origin/CSP, sửa `h1` & `:404` + `--self-test` | Python stdlib |
| `cms/packages/opendash-theme-kit/{README.md,plugin.json,pack-plugin.py,rules/AGENTS.md}` | Modify | Lên `v1.2.0`, đóng gói & `--verify` bản V3 đầy đủ | Plugin bundle |
| `cms/scripts/remote_website_builder_e2e.py` | Create | Chrome Playwright + MCP + REST `/api/v1` end-to-end suite (CUJ 1–4 & negative gates) | Python Playwright |

---

### Slice S01 — `TokenPreset::FullStackDeveloper`, Admin/Scope Auth, `SiteBlueprintV1` Remote Media & `POST /api/v1/blueprint/apply`
- **Dependencies:** Không có (làm nền cho S02–S05).
- **File Ownership:** `cms/crates/opendash-core/src/{api_auth.rs,blueprint/mod.rs}`, `cms/crates/opendash-server/src/{auth.rs,media/ingest.rs,storage/blueprint/{mod.rs,preflight.rs,media.rs},routes/api_v1/{mod.rs,openapi.rs,blueprint.rs,media.rs},routes/mcp_http/tools_design.rs,cli.rs,mcp/tools.rs}`, `cms/admin/src/features/users/ApiTokensPanel.tsx`, `cms/l10n/{opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json`, `cms/crates/opendash-server/tests/ops/{api_tokens.rs,blueprint_apply.rs}`.
- **Acceptance Criteria:**
  1. `TokenPreset::FullStackDeveloper` (`"full_stack_developer"`) cấp đủ 11 scopes non-legacy; `FullSiteBuilder` và `ThemeDeveloper` giữ nguyên scope cũ; `ApiTokensPanel.tsx` tạo được token mới với `check-i18n.mjs --strict` 0 lỗi.
  2. `require_admin_api_scope*` từ chối `403 Forbidden` khi Cookie `Role::Editor` (hoặc token non-Admin) gọi các route/tool mới; `/api/v1/blueprint/apply` & `/mcp` `blueprint_apply` kiểm tra scope chi tiết theo từng mục payload (`DesignWrite`, `SchemaWrite`, `ContentWrite`, `ContentPublish`, `MediaWrite`, `ContentRead`).
  3. `BlueprintMediaSpec` chấp nhận đúng 1 trong 3 nguồn (`file` XOR `media_id` XOR `data_base64`); chế độ HTTP/MCP cấm `file`, giải mã `data_base64` (PNG/JPEG/WebP `<= 8 MiB` / `11_184_812` chars) qua `DECODE_SLOTS` + `spawn_blocking`, dọn file đĩa nếu rollback, chạy preflight trước `activate_folder_theme`, và trả `media_ids` + `form_ids` trong `BlueprintApplyReport`.
  4. `POST /api/v1/blueprint/apply` PASS với Scoped Token (`full_stack_developer`), `POST /api/admin/blueprint/apply` giữ nguyên hành vi chặn Scoped Token, và `cli.rs` / `mcp/tools.rs` định tuyến sạch sang `/api/v1/*` + `/mcp` giữ nguyên `17` stdio tools.
- **Rollback:** Khôi phục `api_auth.rs`, `blueprint/mod.rs`, `auth.rs`, `storage/blueprint/`, gỡ `routes/api_v1/blueprint.rs` + `storage/blueprint/preflight.rs`, hoàn nguyên `ApiTokensPanel.tsx` và tests trong S01.

---

### Slice S02 — Contact Forms CRUD qua `/mcp` & `/api/v1/contact/forms`
- **Dependencies:** `S01` (`auth.rs` `require_admin_api_scope*` & `routes/api_v1/`).
- **File Ownership:** `cms/crates/opendash-server/src/{storage/contact_sheets/{config.rs,mod.rs},routes/api_v1/{mod.rs,openapi.rs,contact_forms.rs},routes/mcp_http/{mod.rs,dispatch.rs,tools_contact.rs}}`, `cms/crates/opendash-server/tests/site_media_seo/contact_forms.rs`.
- **Acceptance Criteria:**
  1. Đủ 5 route `/api/v1/contact/forms` (`GET`, `POST`) và `/api/v1/contact/forms/{id}` (`GET`, `PUT`, `DELETE`) dùng lại `storage::contact`, ép `Role::Admin` + `SiteRead`/`DesignWrite`, trả `ETag: "vN"`, bắt buộc `If-Match: "vN"` cho `PUT`/`DELETE`.
  2. Đủ 4 MCP HTTP tools (`list_contact_forms`, `create_contact_form`, `update_contact_form`, `delete_contact_form`) yêu cầu `id > 0` & `version >= 1` tường minh (không mặc định `1`).
  3. Từ chối xóa (`403`/`409`) khi `BearerToken` xóa form đang gắn `contact_form_sheet_configs`; Cookie Admin xóa form giữ nguyên dọn `SecretStore` qua `cleanup_unused_secret_blob`.
- **Rollback:** Gỡ router `contact_forms` khỏi `routes/api_v1/mod.rs` và `tools_contact` khỏi `routes/mcp_http/dispatch.rs`.

---

### Slice S03 — Tự động Biên dịch `.po` → `.mo` trên Server cho Theme & Plugin (kèm lớp phủ block khi preview)
- **Dependencies:** `S01` (`routes/themes/` & `storage/` plumbing).
- **File Ownership:** `cms/crates/opendash-server/src/{storage/{mod.rs,l10n_compile_sync.rs,theme/{batch_ops.rs,live_bundle_builder.rs,types.rs,fallback.rs,read/load_active_theme.rs},overrides/{preview_theme.rs,root_render.rs,public_render.rs,part_sources.rs,template_preview_data.rs,resolve_2axis/{render_public_builder.rs,resolve_template_2axis_on_connection.rs},candidates/{preview_placeholders.rs,preview_studio_with_cache_and_locale.rs,wrap_entry_body_in_preview_shell_in_tx_with_budget.rs}},public_content/entry_builder_body.rs,plugin/editor_ops/{mod.rs,mutations.rs,batch_reload.rs}},routes/{themes/{mod.rs,file_editor_helpers.rs,file_editor.rs},api_v1/{themes.rs,themes_files.rs},mcp_http/{tools_theme.rs,tools_theme_lifecycle.rs}}}`, `cms/crates/opendash-server/tests/theme/api_v1_themes.rs`.
- **Acceptance Criteria:**
  1. Ghi/cập nhật `languages/<stem>.po` (đơn lẻ hoặc batch trên Theme & Plugin) tự biên dịch và merge `languages/<stem>.mo` vào map file **trước** bước validate (tôn trọng trần `32` file `languages/`, `MAX_PLUGIN_FILES = 104`, `256 KiB` `.mo` plugin, chống va chạm ASCII hoa/thường); xóa `.po` đồng thời xóa `.mo` cùng cặp an toàn.
  2. `reload_theme` và `reload_plugin_from_disk` cập nhật `.mo` khớp `.po` trên đĩa (không vượt trần `32` / `104` files); mọi file `.rs` gồm `tools_theme.rs`, `file_editor_validation.rs` đều `<= 600` LOC nhờ trích sang `file_editor_helpers.rs`.
  3. Kiểm chứng test trên `fork_theme("opendash-starter")`: cập nhật `languages/<text_domain>-vi.po` (hoặc đổi `text_domain` + viết `<new_domain>-vi.po`) cập nhật bản dịch trên HTML render ngay lập tức qua `CatalogRegistry`.
- **Rollback:** Gỡ `storage::l10n_compile_sync` & `file_editor_helpers` khỏi các writer/reloader theme & plugin.

---

### Slice S04 — Plugin Remote Operations, Schema-4 Binary `assets/*` & Preview Theme Asset Reader
- **Dependencies:** `S01`, `S03` (`editor_ops`, `auth.rs`, `routes/api_v1/`, `routes/mcp_http/`).
- **File Ownership:** `cms/crates/opendash-server/src/{storage/plugin/editor_ops/{mod.rs,mutations.rs,batch_reload.rs},plugin/{mod.rs,package.rs,package_asset_sec.rs},routes/{plugin/{packages_and_lifecycle.rs,file_editor.rs},api_v1/{plugins.rs,plugin_ops.rs,themes.rs,themes_files.rs,mod.rs,openapi.rs},mcp_http/{dispatch.rs,tools_plugin.rs,tools_plugin_ops.rs}}}`, `cms/crates/opendash-server/tests/{plugin.rs,plugin/remote_ops_and_assets.rs}`, `cms/crates/opendash-server/tests/theme/api_v1_themes.rs`.
- **Acceptance Criteria:**
  1. `classify_plugin_file` & `validate_plugin_file_map` khóa chặt plugin `assets/*` vào `public_asset_mime(path).is_some()`, chặn tuyệt đối `.svg`/`.html`/`.sql` ở cả text lẫn base64, kiểm tra magic bytes + polyglot HTML/SVG/Wasm prefix cho binary `assets/*`, đọc `encoding=base64` chỉ cho `assets/*`, và enforce `MAX_PLUGIN_FILES = 104` / `10 MiB` (`2.5 MiB` MCP / `8 MiB` REST single / `4 MiB` batch) trước khi ghi đĩa.
  2. Đủ `/api/v1/plugins/{slug}/{settings,logs,jobs,jobs/{job_id}/retry,actions/{action}}` và 6 MCP tools (`Role::Admin` + Safe Mode `503` cho cả Cookie và Bearer + di chuyển `MutationLease` + `ExecutionPrincipal` thật + `outcome.confirmation.is_none()` + từ chối `403` action `content_restore`/`content_purge`).
  3. `GET /api/v1/themes/{slug}/assets/{*path}` (`Role::Admin` + `SiteRead`) phục vụ asset hợp lệ của cả folder theme mới tạo chưa kích hoạt để phục vụ QA trình duyệt từ xa.
- **Rollback:** Hoàn nguyên `editor_ops` / `package.rs`, gỡ `plugin_ops.rs`, `tools_plugin_ops.rs` và route preview asset trên `themes_files.rs`.

---

### Slice S05 — `schemas.rs` Docs, Skills Suite V3, Validators, Remote Preview QA & Chrome E2E
- **Dependencies:** `S01`, `S02`, `S03`, `S04`.
- **File Ownership:** `cms/crates/opendash-core/src/schemas.rs`, `.agents/skills/README.md`, `.agents/skills/opendash-stitch-to-theme/{SKILL.md,references/ia-mapping-matrix.md}`, `.agents/skills/opendash-theme-authoring/{SKILL.md,references/{remote-site-assembly.md,assets-js-and-functions.md,blueprint-and-seed.md,studio-blocks-catalog.md,templates-and-helpers.md},scripts/check_theme_quality.py}`, `.agents/skills/opendash-plugin-authoring/{SKILL.md,references/{plugin-manifest-and-packaging.md,routes-templates-and-admin-ui.md},scripts/check_plugin_quality.py}`, `.agents/skills/opendash-theme-qa/{SKILL.md,references/visual-qa-checklist.md,scripts/visual_qa_runner.py}`, `cms/packages/opendash-theme-kit/{README.md,plugin.json,pack-plugin.py,rules/AGENTS.md}`, `cms/scripts/remote_website_builder_e2e.py`.
- **Acceptance Criteria:**
  1. `opendash://docs/ai` và `schema_json_for_kind("blueprint")` chính xác 100% với `/api/v1/*`, `/mcp`, `full_stack_developer`, và giữ nguyên 5 assert từ khóa trong `schemas.rs`.
  2. `remote-site-assembly.md` hoàn chỉnh; `assets-js-and-functions.md` dùng biến singular `--od-*` khớp 100% `tailwind-public.css`; `studio-blocks-catalog.md` có Core Props Quick-Ref ngoài thẻ contract; `check_theme_quality.py` bắt sai `core/*` block IDs và `check_plugin_quality.py` bắt `assets/*.{svg,html}` (cả hai PASS `--self-test`).
  3. `visual_qa_runner.py --preview-theme` giữ origin/CSP thực qua `page.goto` + `page.route` (nạp assets qua `GET /api/v1/themes/{slug}/assets/*`, đọc PAT từ `OPENDASH_TOKEN`), sửa `h1` + `:404`, PASS `--self-test`.
  4. `sync_contract_check.py --report-core-drift --json` (`0` drift), `pack-plugin.py --verify` (`v1.2.0`), và `cms/scripts/remote_website_builder_e2e.py` PASS toàn bộ CUJ 1–4 và negative checks.
- **Rollback:** Hoàn nguyên `schemas.rs`, bộ skill về V2 (`v1.1.0`), và gỡ `remote-site-assembly.md` / `remote_website_builder_e2e.py`.

---

### Verification Plan

1. **Tầng 0 (giữa các Slice trung gian S01..S04 — không build binary/test lẻ):**
   - `python3 cms/scripts/run-tests.py --check`
   - `npm --prefix cms/admin run typecheck` *(từ S01 khi sửa `ApiTokensPanel.tsx`)*
2. **Tầng 1 (một đợt khi hoàn tất S01–S05 trên worktree `feat/remote-website-builder-mcp-and-skills`):**
   - Governance, hợp đồng & unit self-tests Python:
     ```bash
     python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
     python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
     python3 .agents/scripts/check-agent-artifacts.py
     python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --report-core-drift --json
     python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --self-test
     python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test
     python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py --self-test
     python3 .agents/skills/opendash-stitch-to-theme/scripts/audit_stitch_html.py --self-test
     python3 .agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py --self-test
     python3 cms/packages/opendash-theme-kit/pack-plugin.py --verify
     ```
   - Rust formatting, Admin build/i18n & Rust test suites (bao gồm integration tests cho mọi guard `401`/`403`/`409`/`412`/`422`/`503` của `/api/v1/*` và `/mcp`):
     ```bash
     cargo fmt --manifest-path cms/Cargo.toml --all --check
     npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build
     node cms/scripts/check-i18n.mjs --strict
     python3 cms/scripts/run-tests.py --changed
     ```
     *(Chạy bổ sung khi cần xác nhận đầy đủ phạm vi: `opendash-core` unit tests, `opendash-server --bin opendash` unit tests, `--test ops`, `--test theme`, `--test site_media_seo`, và `--test plugin` với `RUST_TEST_THREADS=1`)*
   - End-to-End Chrome Playwright + MCP + REST v1 trên site tạm cô lập (`OPENDASH_SITE_ROOT` + cổng động, dùng venv Playwright có sẵn trên máy phát triển, ví dụ `../.venv-e2e/bin/python3`):
     ```bash
     TMPDIR=/private/tmp ../.venv-e2e/bin/python3 cms/scripts/remote_website_builder_e2e.py
     ```
     Kiểm chứng CUJ 1–4 + negative checks (Cookie `Role::Editor` `403` trên admin `/api/v1/*`, `ThemeDeveloper` `403` khi publish/schema trong `blueprint_apply`, cấm `media[].file` qua HTTP/MCP, cấm xóa contact form đang gắn Google Sheets qua Bearer Token, cấm `assets/*.svg`/`*.html`/`plugin.wasm`, cấm `content_restore`/`content_purge` action, tự compile `.po` → `.mo` sau `fork_theme("opendash-starter")`, và `visual_qa_runner.py --preview-theme` kiểm 4 viewports `0px` tràn ngang).
   - `git diff --check` + 1 lượt `/egm-drift-report` gọn trên `feat/remote-website-builder-mcp-and-skills` trước khi mở 1 Feature PR duy nhất.
