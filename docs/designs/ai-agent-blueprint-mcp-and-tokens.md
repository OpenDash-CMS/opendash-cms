# Phase 2: Admin API Tokens, Design Tokens, Site Blueprints, Built-in MCP Server & AI Docs

- **Status:** Implemented
- **Author:** Orion / Elephant
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval (`oke. mình duyệt`, 2026-11-29) after Goldfish Round 2 resolution
- **Created:** 2026-11-29
- **Baseline SHA:** `acc5c378`
- **Related ADR:** [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)
- **Target Scope:** Phase 2 of the Open & AI-First CMS roadmap — Bearer Admin API Tokens (`0065`), `design_tokens` CSS variables in `theme.json`, Declarative `blueprint.json` + `site_blueprint_apply`, Embedded `opendash mcp` stdio server, JSON Schemas, and `opendash docs --ai`
- **Migrations:** `1` (`0065_admin_api_tokens.sql` — adds `admin_api_tokens` table + `idx_admin_api_tokens_user` index, `+2` `sqlite_schema` objects: `244 -> 246 / 256`)
- **New Dependencies:** `0` (zero new Rust crates or npm runtime packages; reuses `reqwest`, `sha2`, `serde_json`, `tokio` already in `Cargo.toml`)
- **Goldfish Review:** Round 2 Resolved (`egm-structural`, `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) — all Round 1 & Round 2 Blockers/Majors resolved (`user_id INTEGER` FK matching `users(id)`, `app_origin.rs` Bearer exemption, `opendash_session` cookie precedence, 600-LOC splits, two-phase `blueprint_apply`, `opendash mcp` HTTP-proxy vs local-FS separation, CSS token sanitization).

---

## Overview

Sau khi Phase 1 ([open-theme-engine-and-p0-dx.md](open-theme-engine-and-p0-dx.md)) đã mở khóa Theme Engine, Folder-Based Themes, chẩn đoán `file:line:col` và vòng đời quản trị, **Phase 2** bổ sung hạ tầng **AI-First & Automation** để một AI Agent (Claude Code, Cursor, Antigravity, v.v.) hoặc CLI script có thể **tạo mới và cấu hình trọn vẹn một website OpenDash qua vài prompt**:

1. **Admin API Tokens (`Authorization: Bearer od_pat_...`):**
   - Bảng `admin_api_tokens` (migration `0065`, lưu SHA-256 hash, không lưu plaintext) kèm API `GET/POST /api/admin/tokens`, `DELETE /api/admin/tokens/{id}`, CLI `opendash token create`, và UI `ApiTokensPanel` trong Admin (`Users`).
   - Cho phép mọi endpoint Admin hiện có hoạt động trực tiếp qua `Bearer od_pat_...` (miễn kiểm tra CSRF cookie & `Origin` bắt buộc khi không kèm cookie `opendash_session`, vẫn giữ `Host` guard, RBAC `Admin`, và `AdmittedMutation`).
2. **Design Tokens (`design_tokens` trong `theme.json`):**
   - Khai báo `colors`, `fonts`, `radii`, `spacing`, `shadows` ngay trong `theme.json`; server kiểm tra an toàn CSS và tự biên dịch thành `<style id="od-theme-tokens">:root { --od-<group>-<key>: ...; }</style>` trên cả public & Studio preview, đồng thời đưa `design_tokens` vào `ThemeContext`.
3. **Declarative Site Blueprint (`blueprint.json` + `POST /api/admin/blueprint/apply` + `opendash blueprint apply`):**
   - Đặc tả `SiteBlueprintV1` thuần Rust trong `opendash-core::blueprint`: cấu hình `site`, kích hoạt `theme` (ZIP hoặc `folder:<slug>`), `theme_options`, `design_tokens_override` (lưu trong `site_global_option_values` dưới khóa `_design_tokens_override`), `content_types`, `field_groups`, `taxonomies`, `terms`, `entries` (kèm `builder_blocks` AST), `menus`/`menu_slots`, và `reading.home_page_slug`.
   - Thực thi theo pipeline 2 pha qua `AdmittedMutation` (hỗ trợ `dry_run` và `mode: "upsert" | "create_only"`), tái sử dụng các helper của `storage/import/` và các `storage/*` hiện hành.
4. **Built-in MCP Server (`opendash mcp`):**
   - Chạy qua stdio JSON-RPC 2.0 (NDJSON) nhúng trực tiếp trong binary `opendash` (0 crate ngoài). Các công cụ đọc/ghi site live proxy qua HTTP (`OPENDASH_URL` + `OPENDASH_TOKEN` bằng `reqwest`) để không xung đột khóa file `SiteCoordinator` và luôn đồng bộ cache server; các công cụ local (`theme_check`, `theme_scaffold`, `docs_get`, `schema_get`) chạy trực tiếp không cần server.
5. **JSON Schemas & `opendash docs --ai`:**
   - Xuất JSON Schema (Draft 2020-12) cho `theme.json`, `block.json`, `manifest.json` (plugin), và `blueprint.json` qua CLI (`opendash schema <kind>`) & HTTP (`GET /api/admin/schemas/{kind}`).
   - Xuất tài liệu ngắn gọn tối ưu ngữ cảnh AI qua `opendash docs --ai` & `GET /api/admin/docs/ai`.

---

## The Problem

1. **AI Agent không thể gọi API Admin tự động:** Mọi route `/api/admin/*` hiện chỉ nhận cookie `opendash_session` (`auth.rs#L22`) + header `x-csrf-token`, và `app_origin.rs#L82-L84` chặn mọi mutation thiếu `Origin` khi bật `trusted_origin`, khiến non-browser agent/CLI không gọi được API Admin từ xa.
2. **Dựng website mới đòi hỏi hàng chục lệnh gọi rời rạc:** Tạo CPT, field group, taxonomy, menu, trang Builder và bài viết phải gọi qua nhiều endpoint tuần tự; thiếu định dạng `blueprint.json` khai báo 1 lần có `dry_run`.
3. **Thiếu cầu nối chuẩn cho IDE/Agent (MCP + Schema + AI Docs):** Agent phải đoán cấu trúc `theme.json`/`block.json`/`blueprint.json` hoặc đọc nhiều file docs dài.

---

## Goals

1. Cung cấp **Bearer Admin API Tokens** an toàn (SHA-256 at rest, hết hạn/thu hồi, không phá vỡ CSRF của cookie `opendash_session`, tương thích `app_origin.rs` khi dùng Bearer thuần).
2. Hỗ trợ **`design_tokens`** trong `theme.json` (và `design_tokens_override` ở Blueprint) sinh CSS variables `--od-*` an toàn tuyệt đối.
3. Xây dựng **`blueprint.json` (`SiteBlueprintV1`)** áp dụng idempotent qua HTTP (`POST /api/admin/blueprint/apply`) và CLI (`opendash blueprint apply`).
4. Nhúng **MCP Server (`opendash mcp`)** và **JSON Schemas / `opendash docs --ai`** ngay trong binary `opendash` với `0` dependency ngoài mới.
5. Giữ `sqlite_schema` trong ngưỡng (`246 / 256` sau `0065`), `0` SQL ngoài `storage/`, và mọi file mới/sửa `<= 600` LOC.

## Non-Goals

- Không triển khai các hạng mục Phase 3 (Folder-based plugins, Boa `async`/`await`, Cron, Dashboard Widgets) hay Phase 4 (xuất bản npm/crates.io).
- Không cấp PAT cho role `Editor` (PAT chỉ dành cho `Role::Admin` trong Phase 2).
- Không cho phép `opendash mcp` mở trực tiếp SQLite song song khi HTTP server đang chạy (tránh xung đột `SiteCoordinator` lock & lệch cache RAM).

---

## Open Questions

Không còn câu hỏi mở — toàn bộ thiết kế chi tiết đã được chốt qua Goldfish Review Round 1 (chờ Owner duyệt Bước 4).

---

## Critical User Journeys (CUJs)

### CUJ 1: Tạo & dùng Admin API Token (`Bearer od_pat_...`) qua UI/CLI
- **Given:** Admin đăng nhập Admin UI (`#/users`) hoặc chạy CLI offline qua `SitePaths::from_env()`: `opendash token create [--user <username>] --name "cursor-agent" [--expires-days 30]` (mặc định chọn tài khoản `Role::Admin` đầu tiên nếu bỏ qua `--user`).
- **When:** Tạo token mới → nhận plaintext `od_pat_<64hex>` đúng 1 lần; sau đó agent gọi `POST /api/admin/blueprint/apply` kèm header `Authorization: Bearer od_pat_<64hex>` (không gửi cookie, không gửi `x-csrf-token`, kể cả khi server bật `trusted_origin`).
- **Then:** Server xác thực SHA-256 hash trong `admin_api_tokens`, kiểm tra user còn tồn tại với `Role::Admin` và chưa hết hạn/thu hồi, cho phép gọi API thành công; nếu gửi Bearer sai hoặc đã thu hồi/hết hạn, trả `401` (không rơi về cookie `opendash_session` kể cả khi có cookie).

### CUJ 2: AI Agent dựng trọn website bằng `blueprint.json` + `design_tokens`
- **Given:** Theme `themes/agency/` khai báo `design_tokens` (`colors.primary: "#0f766e"`, `fonts.heading: "Inter, sans-serif"`, ...). Agent soạn `blueprint.json` gồm `site`, `theme`, `design_tokens_override`, `content_types`, `field_groups`, `taxonomies`, `terms`, `entries` (kèm `builder_blocks`), `menus`, `reading.home_page_slug`.
- **When:** Agent chạy `POST /api/admin/blueprint/apply?dry_run=true` để kiểm chứng, sau đó chạy `POST /api/admin/blueprint/apply` (hoặc `opendash blueprint apply blueprint.json`).
- **Then:** Blueprint tạo/cập nhật toàn bộ cấu trúc & nội dung idempotent; trang công khai tự động nhúng `<style id="od-theme-tokens">:root { --od-color-primary: ...; }</style>` phản ánh đúng override, và trả `422` JSON `{ code: "blueprint_validation_error", error, field_errors }` nếu có lỗi schema (không ghi dở DB).

### CUJ 3: IDE kết nối Built-in MCP Server (`opendash mcp`)
- **Given:** Server OpenDash đang chạy tại `OPENDASH_URL=http://127.0.0.1:3000` với `OPENDASH_TOKEN=od_pat_...`.
- **When:** IDE/Agent khởi chạy `opendash mcp`, gọi `initialize`, `resources/read` (`opendash://docs/ai`, `opendash://schemas/blueprint`), `tools/call` (`theme_scaffold`, `theme_check`, `blueprint_apply`, `content_list`, `content_upsert`, `diagnostics_get`).
- **Then:** `stdout` chỉ chứa các frame JSON-RPC 2.0 NDJSON sạch (mọi log đi ra `stderr`); các tool ghi dữ liệu đi qua HTTP Bearer tới server đang chạy nên cache & hooks đồng bộ tức thì.

---

## Technical Plan (Architecture)

### 1. Migration `0065_admin_api_tokens.sql` & Auth (`auth.rs`, `app_origin.rs`, `storage/api_tokens.rs`)
- **DDL `0065_admin_api_tokens.sql` (`+2` objects → `246 / 256`):**
  ```sql
  CREATE TABLE admin_api_tokens (
      id TEXT PRIMARY KEY,
      user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
      name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
      token_prefix TEXT NOT NULL,
      token_hash TEXT NOT NULL UNIQUE,
      scopes_json TEXT NOT NULL DEFAULT '["admin"]',
      last_used_at TEXT,
      expires_at TEXT,
      revoked_at TEXT,
      created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
  ) STRICT;
  CREATE INDEX idx_admin_api_tokens_user ON admin_api_tokens(user_id);
  ```
- **Auth (`auth.rs`):**
  - Thêm `pub enum AuthMethod { CookieSession, BearerToken }` vào `SessionContext`.
  - Trong `require_session(headers, db)`: nếu có header `Authorization`:
    - Bắt buộc đúng dạng `Bearer od_pat_<64hex>`; nếu sai định dạng hoặc hash không khớp / `revoked_at IS NOT NULL` / `expires_at <= now` / user không phải `Role::Admin` → trả ngay `401` (tuyệt đối **không** fallback sang cookie `opendash_session`).
    - Cập nhật `last_used_at` theo kiểu **throttled best-effort** (chỉ update nếu `last_used_at IS NULL` hoặc cũ hơn 5 phút, tránh tranh chấp single-writer SQLite trên `GET`).
  - Trong `require_csrf(headers, session)`: nếu `session.auth_method == AuthMethod::BearerToken` → trả `Ok(())`; ngược lại giữ nguyên kiểm tra `x-csrf-token`.
  - `auth_me`: hoạt động bình thường cho cả Cookie & Bearer; `auth_logout`: nếu là `BearerToken`, trả `200 { ok: true }` (không xóa cookie vì không dùng cookie; thu hồi PAT dùng `DELETE /api/admin/tokens/{id}`).
- **`app_origin.rs#L60-L95`:** Miễn kiểm tra bắt buộc `Origin` trên mutation khi request có header `Authorization: Bearer ...` **và không có** cookie `opendash_session` (nếu có cả `Origin`, vẫn kiểm tra `Origin` khớp whitelist).
- **Routes (`routes/auth_tokens.rs`, tách file mới giữ `routes/auth.rs` & `app.rs` dưới giới hạn LOC):**
  - `GET /api/admin/tokens`: `require_admin`, trả danh sách token (không bao gồm `token_hash`), lọc theo `user_id` hoặc tất cả token cho Admin.
  - `POST /api/admin/tokens`: `require_admin_with_csrf` + `AdmittedMutation`, nhận `{ name, expires_days?: 1..=365 }`, giới hạn tối đa 32 active tokens/user (`422`), trả `201 { id, name, token_prefix, token, expires_at, created_at }` (`token` chỉ trả 1 lần).
  - `DELETE /api/admin/tokens/{id}`: `require_admin_with_csrf` + `AdmittedMutation`, soft-revoke (`SET revoked_at = now`) hoặc `404` nếu không tồn tại.

### 2. Design Tokens (`design_tokens`), JSON Schemas & AI Docs
- **`opendash-core/src/theme/design_tokens.rs` & `ThemeManifest`:**
  - `ThemeDesignTokens` (`#[serde(deny_unknown_fields)]`): `{ colors: BTreeMap<String, String>, fonts: BTreeMap<String, String>, radii: BTreeMap<String, String>, spacing: BTreeMap<String, String>, shadows: BTreeMap<String, String> }`.
  - Validation chặt: key khớp `[a-z0-9_-]{1,64}`; value `1..=256` ký tự, từ chối `{`, `}`, `;`, `<`, `>`, `\`, `/*`, `*/`, `url(`, `@import`, `expression(`, `javascript:` (case-insensitive sau chuẩn hóa whitespace).
  - Biên dịch sang CSS variables `--od-color-<k>`, `--od-font-<k>`, `--od-radius-<k>`, `--od-spacing-<k>`, `--od-shadow-<k>`.
  - `design_tokens_override` (từ Blueprint S03) lưu dưới dạng JSON object trong `site_global_option_values` với `option_key = '_design_tokens_override'` (`+0` bảng DB). Khi `document_compose.rs` dựng `<head>`, gộp `active_theme.manifest.design_tokens` + `_design_tokens_override` và chèn `<style id="od-theme-tokens">:root{...}</style>` (được phép bởi Public & Studio CSP `style-src 'unsafe-inline'`).
- **Schemas & Docs (`opendash-core/src/schemas.rs`, `routes/operations/ai_docs.rs`, `cli.rs`):**
  - `GET /api/admin/schemas/{kind}` (`require_admin`, `kind` ∈ `theme|block|plugin|blueprint`, trả `404` nếu lạ) & CLI `opendash schema <kind>`.
  - `GET /api/admin/docs/ai` (`require_admin`, `text/markdown; charset=utf-8`) & CLI `opendash docs --ai`.

### 3. Declarative Blueprint (`opendash-core/src/blueprint/`, `storage/blueprint/`, `routes/operations/blueprint.rs`)
- **`SiteBlueprintV1`:**
  - `{ schema_version: 1, site?: { title?, tagline?, timezone? }, theme?: { theme_id?, folder_slug?, activate?: bool }, theme_options?: Map, design_tokens_override?: ThemeDesignTokens, content_types?: Vec, field_groups?: Vec, taxonomies?: Vec, terms?: Vec, entries?: Vec, menus?: Vec, menu_slots?: Map<String, String>, reading?: { home_page_slug? } }`.
  - Giới hạn an toàn: `DefaultBodyLimit::max(4 * 1024 * 1024)` (4 MiB), tối đa 64 `content_types`, 64 `field_groups`, 256 `terms`, 500 `entries` mỗi lần apply.
- **Pipeline 2 pha (`AdmittedMutation`, `require_admin_with_csrf`):**
  - **Pha 1 (Ngoài `BEGIN IMMEDIATE`):** Validate `SiteBlueprintV1`, kiểm tra folder theme trên đĩa (nếu có `folder_slug`), chạy `ContentBeforeSave` hooks cho entries. Nếu lỗi → trả `422` JSON `{ code: "blueprint_validation_error", error, field_errors }`. Nếu `dry_run = true`, tính plan (`created`/`updated`/`skipped`) rồi trả `200` không ghi DB/FS.
  - **Pha 2 (`BEGIN IMMEDIATE`):** Thực thi tuần tự `site` → `theme` → `theme_options` + `_design_tokens_override` → `content_types` → `field_groups` → `taxonomies`/`terms` → `entries` (+ `builder_blocks` AST) → `menus`/`menu_slots` → `reading.home_page_slug` (tái sử dụng `storage/import/` helpers + `storage/{content,taxonomy,entries,builder,menu,settings,theme}`). Lỗi bất kỳ → `ROLLBACK` trả `422`/`409`.
  - **Pha 3 (Post-commit):** Reload `content_registry`, `CatalogRegistry`, `ThemeCompositionCache::clear()`, `SiteCacheEpoch::global().bump()`, và phát `AsyncHookQueue`.
- **CLI:** `opendash blueprint apply <file.json> [--dry-run] [--mode upsert|create_only] [--json]` (dùng `SitePaths::from_env()` khi server dừng, hoặc `--url`/`OPENDASH_URL` + `OPENDASH_TOKEN`).

### 4. Built-in MCP Server (`opendash-server/src/mcp/`)
- **Transport & An toàn:**
  - `opendash mcp`: đọc NDJSON từ `stdin` (giới hạn dòng tối đa `4 MiB`), ghi JSON-RPC 2.0 (`protocolVersion: "2024-11-05"`) ra `stdout` qua 1 writer đồng bộ + `flush()`. Tuyệt đối không ghi bất kỳ log/banner nào ra `stdout` (chỉ dùng `stderr`).
- **Execution Separation:**
  - **Local FS / Read-only tools** (`docs_get`, `schema_get`, `theme_check`, `theme_scaffold`): chạy trực tiếp không cần HTTP server (`theme_scaffold` tạo bộ khung `theme.json`, `index.html`, `single.html`, `parts/{header,footer}.html`, `assets/style.css` tại `themes/<slug>/`, từ chối ghi đè nếu đã tồn tại trừ `overwrite: true`).
  - **Live Site tools** (`site_info`, `blueprint_apply`, `content_list`, `content_upsert`, `diagnostics_get`): gọi HTTP tới `OPENDASH_URL` (mặc định `http://127.0.0.1:3000`) với `Authorization: Bearer <OPENDASH_TOKEN>` (trả MCP `isError: true` hướng dẫn rõ nếu thiếu `OPENDASH_TOKEN` hoặc server chưa bật — không mở SQLite song song). Schema chính: `content_list` nhận `{ content_type, status?, limit?, offset? }`; `content_upsert` nhận `{ content_type, slug, title, status?, fields?, builder_blocks? }`; `blueprint_apply` nhận `{ blueprint, dry_run?, mode? }`.
- **Resources:** `opendash://docs/ai`, `opendash://schemas/theme`, `opendash://schemas/block`, `opendash://schemas/plugin`, `opendash://schemas/blueprint`.

---

## Alternatives Considered

1. **Cho `opendash mcp` mở SQLite trực tiếp song song với HTTP server:** *Bác bỏ* vì đụng khóa độc quyền `SiteCoordinator` (`site.lock`) và không làm mới được cache/hooks RAM của server đang chạy. Proxy HTTP qua `Bearer od_pat_...` vừa an toàn single-writer vừa phản ánh tức thì trên trình duyệt.
2. **Lưu `design_tokens_override` ở bảng DB mới:** *Bác bỏ* để tiết kiệm `sqlite_schema` objects (`246/256`); lưu tại `site_global_option_values` (`_design_tokens_override`) tốn `+0` schema object và tự động đi qua Backup/Restore.

---

## Non-Functional Requirements

- **Bảo mật:** PAT hash SHA-256 trước khi lưu DB; không fallback sang cookie khi có header `Authorization`; `app_origin.rs` chỉ miễn `Origin` khi không dùng cookie `opendash_session`; CSS `design_tokens` lọc ký tự thoát rule/XSS; `opendash mcp` giới hạn frame `4 MiB` và không trộn log vào `stdout`.
- **Tổ chức Code (`<= 600` LOC):** Tách `storage/api_tokens.rs` (không phình `storage/auth.rs` 598 LOC), `routes/auth_tokens.rs`, `routes/operations/{ai_docs,blueprint}.rs` với sub-router mount vào `app.rs` (giữ `app.rs <= 883` LOC), và `cli.rs` (giữ `main.rs <= 600` LOC).

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- `cms/migrations/{0065_admin_api_tokens.sql (new), README.md}`
- `cms/crates/opendash-core/src/{lib.rs, schemas.rs (new), theme/{declarations.rs, design_tokens.rs (new)}, blueprint/mod.rs (new)}`
- `cms/crates/opendash-server/src/{auth.rs, app_origin.rs, cli.rs (new), main.rs, app.rs, storage/{mod.rs, api_tokens.rs (new), blueprint/mod.rs (new)}, routes/{mod.rs, auth_tokens.rs (new), operations/{mod.rs, ai_docs.rs (new), blueprint.rs (new)}}, content_render/{document_compose.rs, theme_context.rs}, mcp/{mod.rs (new), tools.rs (new), resources.rs (new)}}`
- `cms/admin/src/{api/auth.ts, features/users/{ApiTokensPanel.tsx (new), UsersPanel.tsx}}`, `cms/l10n/{opendash.pot, vi.po}`
- `cms/crates/opendash-server/tests/{ops.rs, ops/{api_tokens.rs (new), blueprint_apply.rs (new), mcp_stdio.rs (new)}}`, `cms/crates/opendash-server/src/storage/search/tests/migration_and_restore.rs`, `cms/scripts/phase2_ai_e2e.py (new)`
- `docs/contracts/{M5_THEME_TEMPLATES.md, M8_WRITER_INVENTORY.md}`

### Slice S01: Migration `0065`, Bearer Admin API Tokens & Token UI
- **Dependencies:** `main@acc5c378`.
- **File Ownership:** `cms/migrations/{0065_admin_api_tokens.sql, README.md}`, `cms/crates/opendash-server/src/{auth.rs, app_origin.rs, cli.rs, main.rs, app.rs, storage/{mod.rs, api_tokens.rs}, routes/{mod.rs, auth_tokens.rs}}`, `cms/crates/opendash-server/src/storage/search/tests/migration_and_restore.rs`, `cms/admin/src/{api/auth.ts, features/users/{ApiTokensPanel.tsx, UsersPanel.tsx}}`, `cms/l10n/{opendash.pot, vi.po}`, `cms/crates/opendash-server/tests/{ops.rs, ops/api_tokens.rs}`.
- **Acceptance Criteria:**
  - `0065` tạo `admin_api_tokens` + index (`246 / 256` objects); token `od_pat_<64hex>` chỉ trả plaintext 1 lần, lưu SHA-256.
  - Test âm tính: Bearer sai/thu hồi/hết hạn trả `401` (kể cả khi kèm cookie `opendash_session` hợp lệ); mutation Bearer không cần `x-csrf-token` và hoạt động khi bật `trusted_origin`; cookie session vẫn bắt buộc `x-csrf-token`.
  - `GET/POST /api/admin/tokens`, `DELETE /api/admin/tokens/{id}`, CLI `opendash token create`, và `ApiTokensPanel` hoạt động đầy đủ.
- **Rollback:** Revert commit S01 (lưu ý `0065` là migration tiến, rollback DB dùng backup trước `0065`).

### Slice S02: `design_tokens` in `theme.json` + JSON Schemas + `opendash docs --ai`
- **Dependencies:** S01.
- **File Ownership:** `cms/crates/opendash-core/src/{lib.rs, schemas.rs, theme/{declarations.rs, design_tokens.rs}}`, `cms/crates/opendash-server/src/{content_render/{document_compose.rs, theme_context.rs}, routes/operations/{mod.rs, ai_docs.rs}, cli.rs, app.rs}`, `docs/contracts/M5_THEME_TEMPLATES.md`.
- **Acceptance Criteria:**
  - `ThemeManifest.design_tokens` từ chối key/value CSS độc hại (`</style>`, `{`, `}`, `;`, `url(`, `@import`, `expression(`); `<style id="od-theme-tokens">` xuất hiện trên cả public & Studio preview.
  - `opendash schema <theme|block|plugin|blueprint>` & `GET /api/admin/schemas/{kind}` trả JSON Schema chuẩn (`404` khi `kind` không hợp lệ); `opendash docs --ai` & `GET /api/admin/docs/ai` trả Markdown tài liệu AI.
- **Rollback:** Revert commit S02; không thay đổi DB schema.

### Slice S03: Declarative `blueprint.json` Engine (`site_blueprint_apply`)
- **Dependencies:** S01, S02.
- **File Ownership:** `cms/crates/opendash-core/src/{blueprint/mod.rs, lib.rs}`, `cms/crates/opendash-server/src/{storage/{blueprint/mod.rs, mod.rs}, routes/operations/{mod.rs, blueprint.rs}, cli.rs, app.rs}`, `docs/contracts/M8_WRITER_INVENTORY.md`, `cms/crates/opendash-server/tests/{ops.rs, ops/blueprint_apply.rs}`.
- **Acceptance Criteria:**
  - `POST /api/admin/blueprint/apply` (`AdmittedMutation`, `require_admin_with_csrf`, hỗ trợ Bearer) và CLI `opendash blueprint apply` chạy pipeline 2 pha (`dry_run` không ghi DB/FS; `upsert` idempotent; `create_only` trả `409` khi trùng).
  - Lỗi validation hoặc lỗi bước giữa trả `422` JSON `{ code, error, field_errors }` và rollback sạch toàn bộ DB transaction.
- **Rollback:** Revert commit S03; không thêm bảng DB mới.

### Slice S04: Built-in MCP Server (`opendash mcp`), E2E & Verification
- **Dependencies:** S01, S02, S03.
- **File Ownership:** `cms/crates/opendash-server/src/{mcp/{mod.rs, tools.rs, resources.rs}, cli.rs, main.rs}`, `cms/crates/opendash-server/tests/{ops.rs, ops/mcp_stdio.rs}`, `cms/scripts/phase2_ai_e2e.py`.
- **Acceptance Criteria:**
  - `opendash mcp` xử lý JSON-RPC 2.0 NDJSON qua stdio (`initialize`, `tools/list`, `tools/call`, `resources/list`, `resources/read`) cho 9 tools và 5 resources, log chỉ ra `stderr`, giới hạn frame `4 MiB`.
  - `phase2_ai_e2e.py` kiểm chứng luồng tạo token → `blueprint_apply` → public HTML có `--od-*` CSS tokens → MCP `tools/call`.
- **Rollback:** Revert commit S04.

### Verification Plan
- **Tầng 0 (giữa các Slice S01..S03):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck` (khi sửa `cms/admin/`)
- **Tầng 1 (1 lần duy nhất sau S04, trước Bước 6):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py`
  - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
  - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict`
  - `cargo run --manifest-path cms/Cargo.toml --bin opendash -- --l10n-compile cms/l10n/vi.po --out /tmp/od-p2-l10n.mo`
  - `python3 cms/scripts/run-tests.py --changed` (bao gồm `opendash-core` + `opendash-server --test ops` cho `api_tokens`, `blueprint_apply`, `mcp_stdio`)
  - CLI smoke: `opendash docs --ai`, `opendash schema blueprint`, `opendash token create --help`
  - `python3 cms/scripts/phase2_ai_e2e.py`
  - `git diff --check` và `/egm-drift-report`
