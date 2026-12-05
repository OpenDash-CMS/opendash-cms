# Open Plugin Admin UI, Editor Metaboxes, Customer Accounts & Theme-Overridable Plugin Templates (Package 3)

- **Status:** Approved
- **Approved By:** Owner (Autonomous Overnight Directive 2026-12-05)
- **Approval Evidence:** Owner confirmed full autonomous execution across Packages 1–3 in chat on 2026-12-05 ("triển khai các gói này cho đến khi hoàn thành luôn nhá... k cần dừng lại giữa chừng > bạn cứ tự quyết").
- **Goldfish Review:** Round 1 completed & resolved (`egm-design` + `egm-codebase-details` · 2026-12-05; see [goldfish_review_report.md](reviews/open-plugin-ui-metabox-customer-templates/goldfish_review_report.md)).
- **Author:** Orion / Elephant
- **Created:** 2026-12-05
- **Baseline:** `origin/main@a3eb150d6` (post-Package 2 `#691`)
- **Related ADRs & Specs:** [ADR-0022](../decisions/ADR-0022-plugin-admin-ui-customer-isolation-and-templates.md), [ADR-0021](../decisions/ADR-0021-open-plugin-platform-and-isolated-plugin-db.md), [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md), [PLUGIN_ABI.md](../contracts/PLUGIN_ABI.md), [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md), [Package 1 Spec](open-theme-content-and-query-freedom.md), [Package 2 Spec](open-plugin-engine-sql-http-mail-crypto.md)
- **Migrations:** `0076_customer_accounts.sql` (+7 schema objects on `opendash.sqlite`: 2 tables + 2 PK/UNIQUE autoindexes + 3 explicit indexes, well below 768 warning threshold / 1024 limit)
- **New Dependencies:** `0` (zero new Cargo crates or npm packages)
- **Feature Branch:** `feat/open-plugin-ui-metabox-customer-templates`

---

## Overview

Sau **Gói 1 (`#690`)** mở khóa Theme/Builder/Query/RichText và **Gói 2 (`#691`)** mở khóa Warm Worker Pool, SQLite cô lập `od.db`, Clean Root HTTP Routes, Crypto, Mail và Plugin Code Editor, **Gói 3 (`open-plugin-ui-metabox-customer-templates`)** hoàn thiện 4 mảnh ghép cuối cùng cho hệ sinh thái plugin thương mại điện tử & SaaS trên OpenDash CMS:

1. **Tài khoản Customer Công khai & Phiên Cô lập (`S01`):** Tầng tài khoản `customers` + `customer_sessions` tách biệt hoàn toàn với CMS Admin `users`/`opendash_session`, API `/api/customer/*` + quản trị `/api/admin/customers/*`, `od.customer.*` host ops, inject `request.customer` trên route công khai, và helper MiniJinja `od_customer()`.
2. **Plugin Templates Cho phép Theme Override (`S02`):** Thứ tự ưu tiên chuẩn **Theme Override (`templates/plugins/<slug>/*.html`) → Plugin Default (`plugins/<slug>/templates/*.html`) → Core Fallback**, hỗ trợ qua route response `{ template, data }`, `od.renderTemplate(...)` và fallback tự động cho CPT Single/Archive do plugin sở hữu.
3. **Admin Sidebar Pages & Plugin Admin UI Runtime (`S03`):** Khai báo `admin_extensions.admin_pages` (menu cha / menu con dưới `admin` hoặc `editor`), trang `/#/plugin-pages/:pluginId/:pageKey` chạy cả `declarative` (qua `ui-schema` tĩnh hoặc động `?route_id=`) và `iframe` cùng-origin `/api/p/{pkg}/*` an toàn với `window.__OD_ADMIN__` CSRF bootstrap.
4. **Entry/CPT Editor Metaboxes & Save Lifecycle (`S04`):** Mở rộng `editor_panels` với `mode: "metabox"` hỗ trợ trường cấu hình native (`text`, `textarea`, `number`, `checkbox`, `select`), panel HTML iframe tùy biến (`render_route_id`), và hook lưu `save_action_id` tự động gắn vào `handleSave` với `entry_id` mới tạo/cập nhật.
5. **SDK, Docs, Tests & Mini-Shop Chrome E2E (`S05`):** Đồng bộ `opendash.d.ts`, `opendash-plugin-sdk`, JSON Schema `schemas.rs`, `PLUGIN_ABI.md`, `M8_WRITER_INVENTORY.md`, integration tests và Chrome Playwright E2E toàn luồng Mini-Shop.

---

## The Problem

Qua kiểm tra mã nguồn sau Gói 2 tại `origin/main@a3eb150d6`:

| Nút thắt hiện tại | Vị trí mã nguồn | Tác động thực tế |
| :--- | :--- | :--- |
| Chỉ có `users`/`sessions` CMS (`/auth/*`) | `cms/crates/opendash-server/src/auth.rs`, `routes/auth.rs`, `migrations/0075_*` | Website bán hàng / membership không có tài khoản khách hàng công khai chuẩn mà vẫn cô lập tuyệt đối khỏi `/admin`. |
| Theme chỉ có `partials`/`layouts`/`macros`; plugin package cấm `templates/` | `theme/{package.rs,auto_discover.rs,types.rs}`, `plugin/package.rs#L61-L77,399-412`, `storage/plugin/editor_ops/mod.rs` | Plugin phải nối HTML thô trong JS; theme không thể tùy biến giao diện riêng của từng plugin (`/shop`, `single-product.html`) bằng file HTML. |
| `admin_extensions` chỉ có `columns` & `dashboard_widgets`; `/api/p/*` phát `frame-ancestors 'none'` | `opendash-core/src/admin_extensions.rs`, `admin/src/shell/AdminShellMenu.tsx`, `routes/public_csp.rs#L118` | Plugin không thêm được trang quản trị riêng (Đơn hàng, Báo cáo, Cấu hình nâng cao) lên sidebar Admin hoặc nhúng UI tương tác an toàn. |
| `editor_panels` chỉ có nút bấm `PanelKind::Action` đơn | `opendash-core/src/content/roles/editor_panels.rs`, `layout_types.rs`, `PanelRegionRenderer.tsx#L494-L515`, `SingleEditWorkspace.tsx` | Plugin không đặt được metabox nhập liệu tùy biến (Giá, SKU, Tồn kho) chạy kèm vòng đời Save của bài viết/CPT. |

---

## Goals & Non-Goals

### Goals
- Triển khai đủ 4 trụ cột Gói 3 tương thích ngược 100% với `manifest_schema` `1`–`4`, `0` crate Cargo hoặc npm package mới.
- Giữ ranh giới cô lập bảo mật tuyệt đối giữa Customer storefront (`od_customer_session`) và CMS Admin (`opendash_session` + CSRF + `/api/admin/*`).
- Bảo toàn dữ liệu qua Backup/Restore (thu hồi `customer_sessions` khi restore nhưng giữ nguyên `customers`), giới hạn LOC (`<= 600` LOC cho file mới, giữ ratchet `loc-baseline.json`), và 100% SQL trong `storage/`.

### Non-Goals
- Không thêm hệ thống OAuth social login cho Customer hay role taxonomy phức tạp vượt ngoài trạng thái `active`/`disabled` + `meta_json`.
- Không cho phép plugin nạp JS không kiểm soát thẳng vào React DOM của shell Admin; UI HTML tự do chạy an toàn trong `<iframe>` cùng-origin `/api/p/{pkg}/*` đã xác thực hoặc Declarative UI node tree.
- Không phá vỡ các `PanelKind::Action` và theme/plugin revision contracts hiện có.

---

## Critical User Journeys (CUJs)

### CUJ 1: Tài khoản Khách hàng Công khai & Cô lập tuyệt đối khỏi Admin
- **Given:** Plugin thương mại `mini-shop` khai báo `permissions.customer_read: true, customer_write: true` và theme đặt `{{ od_customer().display_name }}` trên header/storefront.
- **When:** Khách đăng ký qua `POST /api/customer/register` (nhận cookie `od_customer_session` + `csrf_token`), cập nhật thông tin qua `PATCH /api/customer/me` (với `X-Customer-CSRF`), tải `/shop` (nhận `request.customer` và `od_customer()`), rồi thử gọi `/api/admin/dashboard` và `/auth/me`.
- **Then:** `/shop` chào đúng tên khách hàng; mọi endpoint Admin trả `401 Unauthorized`; token thô `od_customer_session` không bao giờ lọt vào `request.cookies` của plugin; Admin tắt tài khoản khách (`disabled`) lập tức hủy mọi session khách đang hoạt động.

### CUJ 2: Plugin Ship Template Mặc định & Theme Ghi đè Sạch
- **Given:** Plugin `mini-shop` đóng gói `templates/shop-home.html` và `templates/single-product.html` + khai báo CPT `product` + root route `/shop` trả `{ template: "shop-home.html", data: {...}, layout: "theme" }`.
- **When:** Theme đang bật chưa có override, khách mở `/shop` và `/products/ao-thun`; sau đó theme thêm `templates/plugins/mini-shop/shop-home.html` và `templates/plugins/mini-shop/single-product.html`.
- **Then:** Ban đầu CMS render template mặc định của plugin bọc trong layout theme; ngay khi theme có override tương ứng, override của theme thắng ưu tiên trên `/shop`, `/products/ao-thun` và `od.renderTemplate(...)`.

### CUJ 3: Trang Sidebar Admin Tùy biến & Metabox Editor Đồng bộ Save
- **Given:** Plugin `mini-shop` khai báo `admin_extensions.admin_pages` (`orders` kiểu `iframe` + submenu `settings`) và `editor_panels` `mode: "metabox"` trên CPT `product` (`fields` + `save_action_id`).
- **When:** Admin mở `/#/plugin-pages/mini-shop/orders`, tương tác với bảng đơn hàng trong iframe gọi `POST /api/p/mini-shop/admin/orders/seed` bằng `window.__OD_ADMIN__.csrfToken`; sau đó mở `/#/cpt/product/new`, điền Tiêu đề + Giá/SKU trong metabox và nhấn Lưu.
- **Then:** Entry `product` được tạo trong core DB, `save_action_id` tự động chạy ngay sau Save với `entry_id` mới và ghi Giá/SKU vào `od.db`, hiển thị đầy đủ khi tải lại trang sửa sản phẩm.

---

## Technical Plan (Architecture)

### 1. Customer Accounts, Isolated Sessions & `od.customer.*` / `od_customer()` (`S01`)
- **Migration `cms/migrations/0076_customer_accounts.sql` (+7 schema objects):**
  - Bảng `customers (id, email COLLATE NOCASE UNIQUE, password_hash, display_name, status CHECK('active'|'disabled'), email_verified, meta_json, version, created_at, updated_at)` và `customer_sessions (token_hash PRIMARY KEY, customer_id REFERENCES customers(id) ON DELETE CASCADE, csrf_token, expires_at, created_at)` kèm 3 index (`idx_customer_sessions_customer_id`, `idx_customer_sessions_expires_at`, `idx_customers_status`) (+7 schema objects gồm 2 autoindex). Cập nhật `storage/restore/budget_tests.rs` thêm version `76`.
  - Restore hygiene (`storage/restore.rs`): đặt `DELETE FROM customer_sessions` ngay **sau `compiled_migrator()`** (cùng `DELETE FROM sessions`) để restore backup trước `0076` không lỗi thiếu bảng và vẫn giữ nguyên bảng `customers`.
- **Storage, Origin Guard & Routes (`storage/customers.rs`, `routes/customer_auth.rs`, `app.rs`, `app_origin.rs`):**
  - `storage/customers.rs`: hằng số `CUSTOMER_SESSION_COOKIE_NAME = "od_customer_session"`, TTL `30` ngày, `HttpOnly; SameSite=Lax; Path=/` (+ `Secure` khi HTTPS), helper normalize/validate email (`<= 254` ký tự), `meta_json` (`<= 64 KiB` JSON object), `display_name` (`<= 120` ký tự), CRUD + session lifecycle (`status == "disabled"` xóa toàn bộ session). Dùng chung Argon2id & SHA-256 trong `crate::auth`; `customer_login` chạy dummy Argon2 verify khi không tìm thấy email để tránh timing oracle.
  - Cập nhật `app_origin.rs`: đưa `od_customer_session` vào `has_session_cookie`, cho phép `/api/customer/register` và `/api/customer/login` dùng chung Origin verification hỗ trợ cả `trusted_origin_normalized()` lẫn `check_strict_contact_origin` (tránh 403 phía sau proxy chỉ cấu hình `public_origin`).
  - Routes storefront (`app.rs <= 883` nhờ đặt route helper trong `customer_auth.rs` / gom compact): `POST /api/customer/register`, `POST /api/customer/login` (cùng trả `{ customer, csrf_token }`), `GET /api/customer/me` (trả `{ customer, csrf_token }` nếu đăng nhập, `401` nếu không), `PATCH /api/customer/me` (kiểm `od_customer_session` + `X-Customer-CSRF`), `POST /api/customer/logout` (CSRF + thu hồi cookie).
  - Routes Admin (chỉ Admin `require_admin` / `require_admin_with_csrf` + `AdmittedMutation`): `GET /api/admin/customers`, `GET /api/admin/customers/{id}`, `PATCH /api/admin/customers/{id}`, `DELETE /api/admin/customers/{id}`.
  - Cập nhật `cms/scripts/check-standards.py` (`CUSTOMER_BOOTSTRAP`, `CUSTOMER_CSRF_GUARD` + `--self-test`). Trong `routes/extensions/{root_fallback.rs, response_fmt.rs}`: hợp nhất `is_reserved_auth_cookie` chặn `"session"`, `"od_session"`, `"opendash_session"`, `"od_csrf"`, `"od_customer_session"` (gồm tiền tố `__host-`/`__secure-`), **lọc bỏ vô điều kiện trên mọi route (`Public`, `Webhook`, `Session`, `Admin`)** khỏi `request.cookies` và `request.headers["cookie"]`, cấm `Set-Cookie` đè, và gắn `"customer": <CustomerView | null>` đã xác thực (không có `csrf_token` / `password_hash`) vào payload.
- **Host Ops, Cache Isolation & MiniJinja `od_customer()` (`opendash-core/src/plugin/{permissions.rs, routes_actions.rs}`, `plugin/host_ops/customer_ops.rs`, `storage/template_queries/bridge.rs`):**
  - Bổ sung `customer_read: bool` và `customer_write: bool` vào `PluginPermissions` (yêu cầu `manifest_schema >= 3 && min_host_version.is_some()` trong `uses_v3_features`).
  - Expose `od.customer.{get, getByEmail, list, create, update, updateMeta, verifyPassword}` qua `HostReadRequest::Customer*` (`customer_ops.rs`, `host_read.rs`, `bootstrap_sdk_ext.rs`); chặn `CustomerCreate`/`CustomerUpdate` trong chế độ read-only (`FilterRender`, `RouteGet`, `FilterContactBeforeSubmit`).
  - Truyền `current_customer: Option<CustomerView>` qua `PublicRenderServices` (từ `routes/{public.rs, seo.rs, api_v1/themes_preview.rs, mcp_http/tools_theme_lifecycle.rs}`, preview truyền `None`) và `PublicRouteContext` vào toàn bộ tuyến công khai (`public_content/{services.rs, index_home_render.rs, taxonomy_render.rs, search_render.rs, pages_and_render.rs, template_data.rs, enqueued_for_route.rs, render_entry_response_with_cache.rs}`, `extensions/theme_layout.rs`, `storage/overrides/{public_render.rs, root_render.rs, resolve_2axis/render_public_builder.rs}`, `storage/public_content/entry_builder_body.rs`) vào `TemplateQueryBridge::with_customer(...)` để đăng ký `od_customer()`. Trong `apply_public_render_hooks`, bypass `ExtensionRenderCache` khi `current_customer.is_some()` để tuyệt đối không lẫn PII giữa các khách hàng, giữ `Vary: Cookie` + `Cache-Control: no-store`.

### 2. Theme-Overridable Plugin Templates (`S02`)
- **Chấp nhận file template ở cả Theme và Plugin:**
  - Theme (`theme/{package.rs, auto_discover.rs}`, `storage/theme/{types.rs, read/load_active_theme.rs}`, `dev_mode/types.rs`): mở rộng `theme_entry_cap_and_allowlist`, `is_loader_template_path` và `PROTECTED_CONTRACT_PREFIXES` / `dev_mode` scanner cho phép `templates/plugins/<plugin_id>/**/*.html` (`valid_package_id`), tự động nạp vào `ActiveTheme.loader_templates` và sửa được từ Theme Code Editor. Khi validate `templates/plugins/<plugin_id>/*.html` trong `file_editor_validation.rs` / `trusted_loader.rs`, nạp thêm template mặc định của plugin ở mức ưu tiên thấp hơn để cho phép `{% extends %}`/`{% include %}` chéo tầng.
  - Plugin (`plugin/package.rs`, `storage/package_installations/lifecycle.rs`, `storage/plugin/{read/install_plugin_revision.rs, write.rs, editor_ops/mod.rs}`): thêm `template_files: BTreeMap<String, Vec<u8>>` trên `PluginPackage` cho **mọi** `manifest_schema` `1`–`4` (`templates/**/*.html`, tối đa `V2_MAX_TEXT_BYTES`, kiểm UTF-8 + `minijinja::machinery::parse`), lọc ra khỏi `block_files` trước `collect_package_blocks`, bảo toàn qua `accepted_files`, `plugin_files(pkg)` và `install_plugin_revision_with_l10n` (đảm bảo ZIP package và Backup/Restore luôn giữ nguyên `templates/*.html`), phân loại `("template", true, false)` cho Code Editor / API v1 / MCP.
- **Resolver & Renderer 3 Tầng (`storage/plugin_templates.rs`):**
  - Chuẩn hóa đường dẫn template an toàn (`normalize_plugin_template_name`), tìm theo thứ tự **Tier 1 `active_theme.loader_templates["templates/plugins/<plugin_id>/<rel>"]` -> Tier 2 plugin `templates/<rel>` (hỗ trợ cả folder lẫn stored/revision file) -> Tier 3 `None`**.
  - Render với MiniJinja `trusted_environment_with_config`, hợp nhất `loader_templates` (`plugin defaults < theme loader_templates`) và cài đặt `TemplateQueryBridge` (bao gồm `od_query`, `od_entry`, `od_customer()`), đồng thời namespace cache key theo `plugin:<id>:<rel>` + digest kết hợp và gọi `SiteCacheEpoch::global().bump()` khi reload/update.
  - Nối vào `response_fmt.rs` & `extensions/mod.rs`: route trả `{ template, data, title, layout }` mặc định `"theme"` chỉ trên tuyến công khai (`/p/*` & root), còn `/api/p/{pkg}/*` (`api_handlers.rs`) luôn ép `"standalone"` và **từ chối `layout: "theme"`** để không bao giờ nạp JS/CSS theme storefront chung gốc với `window.__OD_ADMIN__`.
  - Truyền `themes_root` và `plugins_root` từ `PluginManager` (`plugin/manager/lifecycle.rs`) -> `PluginRuntime` (`runtime/store_limits/types.rs`) -> `WorkerExecParams` (`worker_pool.rs` & `runtime_exec.rs`) -> `host_read.rs` cho `HostReadRequest::TemplateRender` (`od.renderTemplate(name, data)`).
  - Fallback CPT Single/Archive (`TemplateResolution::PluginFallback`): thêm biến thể `TemplateResolution::PluginFallback { plugin_id, target_key, html }` kiểm tra trong `storage/public_content/entry_lookup.rs` và `enqueued_for_route.rs` **sau** khi không khớp CPT-specific (`SingleCustom`, `Single(entry)`, `Single(slug)`, `Single(type)` / `Archive(type)`) và **trước** generic `Single`/`Singular`/`Archive`/`Index` (chỉ với CPT thuộc `ResourceOwner::Plugin`), render qua `render_resolved_public_template_html` giữ nguyên SEO, Builder body, assets, render hooks và Admin Bar.

### 3. Custom Admin Sidebar Pages & Plugin Admin UI Runtime (`S03`)
- **Contract & Registry (`opendash-core/src/{admin_extensions.rs, plugin/routes_actions.rs}`, `storage/admin_extensions.rs`):**
  - Thêm `AdminPageDecl { local_key, title, menu_label, parent_menu, menu_icon, order, required_role, render_mode: Declarative | Iframe, route_id, screen_id }` vào `AdminExtensions.admin_pages` (`manifest_schema >= 3`, `<= 16` trang/plugin, tổng `<= 48` trang hiệu lực; cấm `theme` khai báo `admin_pages`; lồng `parent_menu: "plugin:<parent>"` tối đa 1 cấp).
  - Cross-validate `route_id` với `manifest.routes`: bắt buộc `RouteMount::Scoped`, `RouteMethod::Get`, `RouteAccess::{Admin, Session}`, không chứa `:param`, và `required_role == "editor"` thì route không được đặt `Admin`. Lưu vào bảng `admin_extensions` (`0` migration mới), trả qua `GET /api/admin/plugin-pages` lọc theo role.
- **Safe Same-Origin Framing & CSRF Bridge (`routes/extensions/{api_handlers.rs, handlers.rs, response_fmt.rs}`, `routes/public_csp.rs`, `routes/plugin/settings_and_actions.rs`):**
  - Chỉ trên tuyến đã xác thực `require_session` `/api/p/{pkg}/*` trả HTML: dùng `rendered_admin_plugin_frame_response` (`public_csp.rs`) phát CSP cố định an toàn (`frame-ancestors 'self'`, `script-src 'self' 'unsafe-inline'`, `connect-src 'self'`, `object-src 'none'`, độc lập `PublicCspMode`) + `X-Frame-Options: SAMEORIGIN` và chèn `<meta name="od-csrf-token">` + `window.__OD_ADMIN__` (escape `<` -> `\u003c`). Tuyến công khai `/p/*` và root giữ nguyên `frame-ancestors 'none'` và tuyệt đối không nhận `__OD_ADMIN__`.
  - `GET /api/admin/plugins/{id}/ui-schema?route_id=<id>`: dùng `State(hooks)` + `HostQuery`, chỉ cho `GET` `Scoped` không `:param`, kiểm `RouteAccess::Admin -> Role::Admin` và `AdminPageDecl.required_role`, gọi `hooks.execute_resolved_route(...)` rồi duyệt qua `validate_declarative_ui_schema_v1`.
- **Admin SPA (`cms/admin/src/`):**
  - Router `#/plugin-pages/:pluginId/:pageKey`, xây menu cha/con trong `AdminShellMenu.tsx`, trang `PluginAdminPageView.tsx` xác thực trang đích tồn tại trong danh sách `pluginPages` đã lọc quyền của người dùng, chạy `iframe` (`postMessage` `od:resize`, `od:navigate`) và `declarative` (`DeclarativePluginUi`), đồng bộ reload khi cài/bật/tắt/reload/xóa plugin, giữ `AdminShell.tsx <= 600` LOC & `App.tsx <= 879` LOC.

### 4. Entry/CPT Editor Metaboxes & Save Lifecycle (`S04`)
- **Contract (`opendash-core/src/{content/{editor_projection/layout_types.rs, roles/{editor_panels.rs, panel_projection.rs}}, plugin/routes_actions.rs}`, `storage/content/taxonomy_and_editor.rs`):**
  - Thêm `EditorPanelMode::{Action, Metabox}`, `MetaboxFieldDecl` (`text`, `textarea`, `number`, `checkbox`, `select`), `PanelKind::PluginMetabox { plugin_id, render_route_path, save_action_id, fields, height, editable }` vào `layout_types.rs` và `ManifestActionPanelInput` (giữ `action_id`/`button_label` tùy chọn với `mode: "metabox"`, cho phép `MainTop | MainPrimary | MainBottom | Sidebar`).
  - `routes_actions.rs::validate` kiểm `render_route_id` (`GET`, `Scoped`, `Admin|Session`, không `:param`), `save_action_id` (`min_edit_role >= save_action.required_role`), và `editor_panels` chỉ dùng ở `manifest_schema >= 3` cho `mode: "metabox"`; `panel_projection.rs` gắn `editable = caller_role >= min_edit_role`.
- **Admin Editor (`cms/admin/src/features/editor/`):**
  - Tách `entrySavePayload.ts` & `metaboxHelpers.ts` (kèm `metaboxPendingStore` in-memory) để kéo `SingleEditWorkspace.tsx` xuống dưới `1354` LOC và giữ `PanelRegionRenderer.tsx` gọn (`<= 600` LOC hoặc trích `PluginMetaboxPanel.tsx <= 250` LOC).
  - Trong `SingleEditWorkspace.tsx::handleSave`: khi tạo mới (`entryId === null`), lưu entry -> chuyển ngay sang `/edit` kèm `metaboxPendingStore` cho `(typeKey, res.entry.id)` trước khi chạy `save_action_id` cho các metabox có `editable == true`, nhờ đó nếu `save_action_id` lỗi, giao diện vẫn ở `/edit` hiển thị lỗi inline + giữ dữ liệu metabox để retry mà không bao giờ tạo trùng entry! Với iframe `render_route_id`, hỗ trợ đồng bộ qua `postMessage` (`od:metabox:state` đẩy liên tục + `od:metabox:requestState` flush 250ms + `od:entry:saved`).

---

## Alternatives Considered

| Quyết định | Phương án thay thế bị bác bỏ | Lý do chọn phương án hiện tại |
| :--- | :--- | :--- |
| Thêm bảng `customers` + `customer_sessions` qua migration `0076` (+5 objects) | Lưu customer hoàn toàn trong `plugin_kv` hoặc riêng từng `plugin.db` | Tạo nhiều plugin dùng chung 1 danh tính khách (giống bảng `wp_users` + role `customer` trong WordPress/WooCommerce) là bất khả thi nếu mỗi plugin tự giữ bảng user riêng; 5 objects giữ core DB cách rất xa trần `1024` và tách hẳn bảng `users` tránh leo thang đặc quyền vào `/admin`. |
| Dùng same-origin `<iframe>` cho custom Plugin Admin HTML & Metabox UI + Declarative UI schema | Thực thi file React JS từ plugin trực tiếp trong bundle Admin SPA | Tránh biên dịch TSX lúc runtime và tránh plugin script đọc/can thiệp trực tiếp trạng thái Admin shell không kiểm soát; `<iframe>` + `window.__OD_ADMIN__` + `postMessage` cho plugin toàn quyền dùng HTML/CSS/JS thuần với trải nghiệm mượt mà tương tự Studio Builder Preview. |
| Chuẩn `templates/plugins/<plugin_id>/*.html` trong `loader_templates` của Theme V1 | Thêm danh mục manifest mới bắt buộc trong `theme.json` | Tận dụng ngay cơ chế auto-discovery, `ThemeCodeEditor` và `ActiveTheme.loader_templates` có sẵn của Package 1 & Spec A — theme dev chỉ cần tạo đúng file HTML theo quy ước đường dẫn là ghi đè ngay. |

---

## Non-Functional Requirements

1. **Privilege Separation (Customer vs Admin):** Cookie `od_customer_session` và bảng `customers` tuyệt đối không có đường dẫn đăng nhập vào `/admin`, `/auth/*`, `/api/admin/*`, hay `/api/v1/*`; không trả `password_hash` ở bất kỳ JSON DTO, log, hoặc `request.customer` nào; vô hiệu hóa tài khoản (`disabled`) hoặc khôi phục backup thu hồi ngay mọi phiên `customer_sessions`.
2. **Framing & XSS Hygiene:** Chỉ phản hồi HTML đã qua `require_session` trên `/api/p/{pkg}/*` mới được gắn `frame-ancestors 'self'` và `window.__OD_ADMIN__` (escape `<` -> `\u003c`). Toàn bộ tuyến công khai `/p/{pkg}/*` và root route giữ nguyên `frame-ancestors 'none'`.
3. **Compile, Bundle & Schema Discipline:** `0` crate mới, `0` npm package mới, `compiled_schema_budget <= 1024` objects, 100% file mới `<= 600` LOC và mọi file cũ trong `loc-baseline.json` không vượt baseline.

---

## Detailed Implementation Plan

### Slice S01 — Public Customer Accounts, Isolated Sessions & `od.customer.*` / `od_customer()`
- **Dependencies:** None (baseline `origin/main@a3eb150d6`).
- **File Ownership:**
  - `cms/migrations/0076_customer_accounts.sql` *(mới, +7 objects)*
  - `cms/crates/opendash-core/src/plugin/{permissions.rs, routes_actions.rs}`
  - `cms/crates/opendash-server/src/{app.rs, app_origin.rs, cache.rs}`
  - `cms/crates/opendash-server/src/storage/{mod.rs, customers.rs, restore.rs, restore/budget_tests.rs, template_queries/bridge.rs, overrides/{public_render.rs, root_render.rs, resolve_2axis/render_public_builder.rs}, public_content/entry_builder_body.rs}` *(customers.rs mới `<= 450` LOC)*
  - `cms/crates/opendash-server/src/routes/{mod.rs, customer_auth.rs, public.rs, seo.rs, api_v1/themes_preview.rs, mcp_http/tools_theme_lifecycle.rs, public_content/{mod.rs, types.rs, services.rs, template_data.rs, pages_and_render.rs, index_home_render.rs, taxonomy_render.rs, search_render.rs, assets_and_sitemap/{enqueued_for_route.rs, render_entry_response_with_cache.rs}}, extensions/{root_fallback.rs, response_fmt.rs, theme_layout.rs}}` *(customer_auth.rs mới `<= 400` LOC, services.rs `<= 120` LOC giữ `seo.rs <= 600` LOC)*
  - `cms/crates/opendash-server/src/plugin/host_ops/{mod.rs, types.rs, policy.rs, customer_ops.rs}` *(customer_ops.rs mới `<= 350` LOC)*
  - `cms/crates/opendash-server/src/plugin/{runtime/store_limits/host_read.rs, js_runtime/bootstrap_sdk_ext.rs}`
  - `cms/scripts/check-standards.py` *(cập nhật `CUSTOMER_BOOTSTRAP` + CSRF guard & `--self-test`)*
- **Acceptance Criteria:**
  1. `0076_customer_accounts.sql` pass `compiled_schema_budget` (+7 objects); restore chạy `DELETE FROM customer_sessions` sau migrations nhưng giữ `customers`.
  2. `/api/customer/{register,login,me,logout}` + `/api/admin/customers*` hoạt động đầy đủ; `od_customer_session` bị `401` trên mọi tuyến `/admin`/`/auth`, và `opendash_session` không giả danh customer trên `/api/customer/me`; mọi auth cookie (`session`, `od_session`, `opendash_session`, `od_csrf`, `od_customer_session` gồm `__host-`/`__secure-`) bị lọc vô điều kiện khỏi `request.cookies` và cấm đặt qua `Set-Cookie`.
  3. `od.customer.*` host ops và `od_customer()` MiniJinja hoạt động trên mọi tuyến công khai, bypass `ExtensionRenderCache` khi có customer, và không lộ `password_hash`.
- **Rollback:** Revert commit `S01` (gỡ migration `0076`).

### Slice S02 — Theme-Overridable Plugin Templates
- **Dependencies:** `S01`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/theme/{package.rs, auto_discover.rs, types.rs}`
  - `cms/crates/opendash-server/src/dev_mode/types.rs`
  - `cms/crates/opendash-server/src/plugin/{package.rs, manager/lifecycle.rs, runtime/worker_pool.rs}`
  - `cms/crates/opendash-server/src/storage/{mod.rs, plugin_templates.rs, package_installations/lifecycle.rs, overrides/{public_render.rs, resolve_2axis/resolve_template_2axis_on_connection.rs}, public_content/entry_lookup.rs, plugin/{editor_ops/mod.rs, read/install_plugin_revision.rs, write.rs}, theme/{types.rs, read/load_active_theme.rs}}` *(plugin_templates.rs mới `<= 450` LOC)*
  - `cms/crates/opendash-server/src/template_sec/{cache.rs, policy/trusted_loader.rs}`
  - `cms/crates/opendash-server/src/plugin/{host_ops/{mod.rs, types.rs, policy.rs, content_ops.rs, template_ops.rs}, runtime/store_limits/{types.rs, runtime_exec.rs, host_read.rs}, manager/{types_cache.rs, subscriptions/lifecycle.rs}, js_runtime/bootstrap_sdk_ext.rs}` *(template_ops.rs mới `<= 250` LOC)*
  - `cms/crates/opendash-server/src/routes/{public.rs, seo.rs, themes/file_editor_validation.rs, extensions/{mod.rs, handlers.rs, api_handlers.rs, root_fallback.rs, response_fmt.rs, theme_layout.rs}, public_content/{types.rs, assets_and_sitemap/{render_entry_response_with_cache.rs, enqueued_for_route.rs}}}`
- **Acceptance Criteria:**
  1. Plugin `templates/*.html` (mọi `manifest_schema` 1–4, cả folder & ZIP) và Theme `templates/plugins/<plugin_id>/*.html` vượt qua validate ZIP/folder/`dev_mode` và sửa được từ Code Editor.
  2. Route `{ template, data, layout }` (chỉ cho `"theme"` trên tuyến công khai, ép `"standalone"` trên `/api/p/*`), `od.renderTemplate`, và `TemplateResolution::PluginFallback` cho CPT Single/Archive của plugin giải quyết đúng **Theme Override → Plugin Default → Generic Theme / Core Fallback** với đầy đủ context (`od_query`, `od_customer()`, `data`).
- **Rollback:** Revert commit `S02` (`0` migration).

### Slice S03 — Custom Admin Sidebar Pages & Plugin Admin UI Runtime
- **Dependencies:** `S02`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/{admin_extensions.rs, plugin/routes_actions.rs}`
  - `cms/crates/opendash-server/src/storage/admin_extensions.rs`
  - `cms/crates/opendash-server/src/routes/{dashboard.rs, public_csp.rs, plugin/settings_and_actions.rs, extensions/{api_handlers.rs, handlers.rs, response_fmt.rs}}`, `cms/crates/opendash-server/src/app.rs`
  - `cms/admin/src/{App.tsx, api/plugins.ts, shell/{router.ts, AdminShell.tsx, AdminShellMenu.tsx}, features/plugins/{DeclarativePluginUi.tsx, PluginAdminPageView.tsx, PluginsPanel.tsx}}`, `cms/l10n/{opendash.pot, vi.po}` *(PluginAdminPageView.tsx mới `<= 260` LOC)*
- **Acceptance Criteria:**
  1. `GET /api/admin/plugin-pages` trả trang theo role `admin`/`editor` & ẩn khi tắt plugin; Admin sidebar hiển thị mục cha/con và điều hướng tới `#/plugin-pages/:pluginId/:pageKey` (từ chối trang không có trong `pluginPages` của role hiện tại).
  2. Chế độ `iframe` tải `/api/p/{pkg}/*` thành công dưới CSP admin-frame cố định `frame-ancestors 'self'` + `X-Frame-Options: SAMEORIGIN` + `window.__OD_ADMIN__` CSRF bootstrap, còn tuyến công khai `/p/*` và root giữ nguyên `frame-ancestors 'none'` và không có `__OD_ADMIN__`; chế độ `declarative` hỗ trợ cả fallback lẫn `?route_id=` (đủ check role).
- **Rollback:** Revert commit `S03` (`0` migration).

### Slice S04 — Entry/CPT Editor Metaboxes & Save Lifecycle
- **Dependencies:** `S03`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/{content/{editor_projection/layout_types.rs, roles/{editor_panels.rs, panel_projection.rs}}, plugin/routes_actions.rs}`
  - `cms/crates/opendash-server/src/storage/content/taxonomy_and_editor.rs`
  - `cms/admin/src/features/{content/types.ts, editor/{PluginMetaboxPanel.tsx, metaboxHelpers.ts, entrySavePayload.ts, PanelRegionRenderer.tsx, SingleEditWorkspace.tsx}}`, `cms/l10n/{opendash.pot, vi.po}` *(PluginMetaboxPanel.tsx <= 250 LOC, metaboxHelpers.ts <= 180 LOC, entrySavePayload.ts <= 150 LOC)*
- **Acceptance Criteria:**
  1. `editor_panels` `mode: "metabox"` hỗ trợ trường cấu hình native (`fields`), `MainPrimary`, `render_route_id`, `save_action_id`, và `editable` ACL (`min_edit_role`); `PanelKind::Action` cũ hoạt động không thay đổi.
  2. Lưu/tạo mới bài/CPT trong `SingleEditWorkspace.tsx` tự động gọi `save_action_id` cho metabox có `editable == true` (truyền trạng thái/lỗi qua `metaboxPendingStore` khi chuyển `/new -> /edit`, không bao giờ tạo trùng entry); `SingleEditWorkspace.tsx <= 1354` LOC và `PanelRegionRenderer.tsx <= 600` LOC.
- **Rollback:** Revert commit `S04` (`0` migration).

### Slice S05 — SDK, Schemas, Contracts, Rust Integration Tests, Chrome E2E & Tier 1 Verification
- **Dependencies:** `S01`–`S04`.
- **File Ownership:**
  - `cms/sdk/js/opendash.d.ts`, `cms/crates/opendash-plugin-sdk/src/host_ext.rs`, `cms/crates/opendash-core/src/schemas.rs`
  - `docs/contracts/{PLUGIN_ABI.md, M8_WRITER_INVENTORY.md}`, `docs/verification/open-plugin-ui-metabox-customer-templates.md`, `docs/designs/SITEMAP.md`
  - `cms/crates/opendash-server/tests/{plugin.rs, plugin/{customer_accounts.rs, templates_override.rs, admin_ui_and_metabox.rs}}` *(mỗi file mới `<= 550` LOC)*
  - `cms/scripts/open_plugin_ui_customer_templates_e2e.py` *(mới)*
- **Acceptance Criteria:**
  1. Toàn bộ unit/integration tests mới & cũ, Tier 1 static checks (`check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `cargo fmt --check`, `git diff --check`, `check-i18n.mjs --strict`, `test-i18n-completeness.mjs`, `npm run typecheck && npm run build`) và Chrome Playwright `open_plugin_ui_customer_templates_e2e.py` PASS 100%.
  2. Toàn bộ file sửa/tạo mới tuân thủ giới hạn LOC.
- **Rollback:** Revert Feature PR (chứa `0076_customer_accounts.sql` rollback sạch ở down/revert commit).

---

### Verification Plan
- **Tầng 0 (giữa `S01`..`S04`):** `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --check` (+ `npm --prefix cms/admin run typecheck` từ `S03`).
- **Tầng 1 (khi xong `S05`):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py && cargo fmt --manifest-path cms/Cargo.toml --all --check && git diff --check`
  - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict && node --test cms/admin/scripts/test-i18n-completeness.mjs`
  - `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
  - `TMPDIR=/private/tmp python3 cms/scripts/run-tests.py --changed`
  - `TMPDIR=/private/tmp RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test plugin --test content --test ops -- --test-threads=1`
  - Chrome Playwright E2E: `TMPDIR=/private/tmp "/Users/thientran/Local Sites/opendash-workspace/.venv-e2e/bin/python3" cms/scripts/open_plugin_ui_customer_templates_e2e.py`
- **Tầng 2:** Reserve `run-tests.py --group all --release` for batch release cadence per `AGENTS.md`.
