# Agent REST API v1, Scoped Tokens, Recursive AST Ops & Built-in MCP Server v2

- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt", 2026-12-01) after Goldfish Round 1 resolution
- **Author:** Orion / Elephant
- **Date:** 2026-12-01
- **Baseline:** `main@b20dab9b3` (migrations `0001`–`0069`)
- **Migrations:** `0` (tái sử dụng `admin_api_tokens.scopes_json` từ `0065_admin_api_tokens.sql` + rotating `runtime/api-audit.jsonl` để giữ an toàn trần `sqlite_schema <= 256`)
- **New Dependencies:** `0` (tái sử dụng `axum`, `serde_json`, `reqwest`, `sha2`, `tokio` đã có trong `cms/Cargo.toml`)
- **Goldfish Review:** Round 1 (`egm-design`, `egm-implementation-readiness` · 2026-12-01 · `main@b20dab9b3`) — 1 Blocker, 3 Major, 3 Minor, 2 Nit đã vá toàn bộ trong bản thảo này.
- **Related:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md) · [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md) · [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md) · [ai-agent-blueprint-mcp-and-tokens.md](ai-agent-blueprint-mcp-and-tokens.md) · [studio-unified-recursive-ast.md](studio-unified-recursive-ast.md) · [revisions-diff-and-autosave.md](revisions-diff-and-autosave.md) · [direct-package-and-calendar-media-storage.md](direct-package-and-calendar-media-storage.md)

---

## Overview

Phase 2 ([ai-agent-blueprint-mcp-and-tokens.md](ai-agent-blueprint-mcp-and-tokens.md)) đã đặt nền móng Bearer Admin API Tokens (`0065`), Design Tokens (`--od-*`), Declarative `blueprint.json` và `opendash mcp` qua `stdio`. Tuy nhiên, trải nghiệm hiện tại vẫn hướng về developer/CLI, thiếu phân quyền chi tiết theo scope, thiếu endpoint MCP Streamable HTTP cho triển khai từ xa/VPS, và thiếu các thao tác dựng & chỉnh sửa trực quan trên **Unified Recursive AST V1** (`BuilderDocument { schema_version: 1, blocks: Vec<BlockNode> }`).

Đặc tả này nâng cấp toàn diện **Agent REST API `/api/v1/*`** và **Built-in MCP Server v2 (`/mcp` + `opendash mcp`)** để người dùng **không cần biết code hay design** có thể kết nối AI (Claude, Cursor, Antigravity…) trong 30 giây, tạo mới và chỉnh sửa website an toàn (mặc định lưu `draft`, có Preview và khôi phục lịch sử phiên bản `0059`), đồng thời mở cửa tự động hóa (n8n, Make, Zapier, SDK) qua OpenAPI 3.1.

---

## The Problem

1. **Hai lỗi URL thật trong MCP stdio hiện tại (`cms/crates/opendash-server/src/mcp/tools.rs`):**
   - `content_list` (`tools.rs:304`) gọi `/api/admin/entries/{ct}`, nhưng route thật trong `app.rs` là `/api/admin/content-types/{type_key}/entries`.
   - `diagnostics_get` (`tools.rs:272`) gọi `/api/admin/system/diagnostics`, nhưng route thật là `/api/admin/operations/diagnostics`.
2. **Thiếu thực thi phân quyền theo scope & lỗ hổng bảo mật khi Restore:**
   - `admin_api_tokens.scopes_json` (`0065_admin_api_tokens.sql`) mới lưu cứng `["admin"]`; mọi Bearer token hiện có toàn quyền Admin, chưa chặn được thao tác nhạy cảm (`users`, `tokens`, `smtp`, `backup/restore`, `purge`/`empty-trash`) hay ép chế độ *"chỉ lưu nháp"*.
   - `storage/restore.rs:290` chỉ chạy `DELETE FROM sessions` khi khôi phục sang site root mới, chưa thu hồi `admin_api_tokens` — tạo rủi ro token production ghi nhầm vào bản staging.
3. **Chưa có MCP Streamable HTTP (`/mcp`) & công cụ No-Code trên Recursive AST V1:**
   - Chỉ có `opendash mcp` (stdio cục bộ), chưa kết nối trực tiếp tới server/VPS qua HTTP.
   - Chưa có API/Tool đọc `site/overview`, đọc kho `blocks`/`patterns`, dựng trang từ Pattern Library (`compose_from_patterns`), sửa cục bộ từng block theo `node_id` (`patch_page_blocks`), xem trước HTML (`preview_page`), hay hoàn tác qua `revisions` (`0059`).
4. **Lỗi `ApiError` dạng `text/plain` & UI kết nối còn thuần kỹ thuật:**
   - `error.rs` trả `text/plain`, gây khó cho AI tự sửa lỗi validation.
   - `ApiTokensPanel.tsx` chưa có Preset quyền dễ hiểu, chưa có 1-click Copy cấu hình cho các AI client, và chưa có Audit Log theo dõi hoạt động của AI.

---

## Goals

- **G1 — Bảo mật Token theo Scope & Hàng rào Cứng (0 Migration):** Thực thi 9 scope chuẩn + 4 Preset quyền trên `admin_api_tokens.scopes_json` (tương thích ngược `["admin"]`), chặn cứng vùng tối mật cho mọi Bearer token, chặn ghi khi `RecoveryState::is_safe_mode()`, thu hồi `admin_api_tokens` khi restore (`storage/restore.rs`), và ghi `runtime/api-audit.jsonl` xoay vòng.
- **G2 — Agent REST API `/api/v1/*` + OpenAPI 3.1 + Recursive AST Ops:** Cung cấp lỗi JSON chuẩn `{ error: { code, message, hint, details } }`, `/api/v1/site/overview`, `/api/v1/openapi.json`, và các thao tác `outline` / `compose` / `patch` / `preview` trên `BlockNode[]` (`opendash-core::builder::agent_ops`).
- **G3 — Built-in MCP Server v2 (`/mcp` Streamable HTTP + Unified Stdio):** Chạy trực tiếp trên `axum` (0 dependency mới), hỗ trợ `MCP-Protocol-Version` (`2025-03-26` / `2024-11-05`), 8 Resources, ~24 Tools (sửa 2 URL sai hiện tại) và 5 Prompts dựng sẵn; đồng bộ với `opendash mcp` stdio.
- **G4 — Admin UI "Kết nối AI 30 giây" + Audit Log + i18n EN/VI:** Nâng cấp `cms/admin/src/features/users/` với Preset quyền, 1-click Copy Config cho Claude/Cursor/Antigravity/HTTP MCP, bảng Audit Log và nút thu hồi tức thì.

## Non-Goals

- Không triển khai OAuth 2.1 / Dynamic Client Registration (DCR) cho web connectors trong đợt này (để Đợt 2).
- Không mở Public Headless Read API (`/api/v1/public/*`) hay CORS công khai trong đợt này.
- Không cho phép AI upload/cài Theme ZIP hoặc Plugin ZIP tùy ý qua MCP ở Đợt 1.
- Không thêm SQLite migration mới (giữ nguyên trần `sqlite_schema <= 256`).

---

## Superseded Contracts & PRD Delta

- **`docs/product/PRODUCT_REQUIREMENTS.md`:** Khi Owner phê duyệt spec này, bổ sung mục tích hợp **Agent REST API v1 & Built-in MCP Server v2** (Bearer Scoped Tokens, Draft-first, Freeform Recursive AST ops, Audit Log) vào phạm vi V1.
- **`docs/designs/ai-agent-blueprint-mcp-and-tokens.md`:** Mở rộng từ 9 tools stdio lên MCP v2 (Streamable HTTP `/mcp` + stdio), giữ tương thích ngược 100% cho các token `["admin"]` đã cấp từ `0065`.

---

## Open Questions

*(Không còn câu hỏi mở. Toàn bộ phát hiện từ Goldfish Review vòng 1 đã được giải quyết và Owner phê duyệt ngày 2026-12-01.)*

---

## Critical User Journeys (CUJs)

1. **CUJ-1 — Kết nối AI trong 30 giây từ Admin UI:**
   - **Given** Admin mở `#/users` (phần *API Tokens & Kết nối AI*).
   - **When** Chọn preset *"Trợ lý Nháp An toàn"* (`SafeDraftAssistant`), nhập tên `"claude-desktop"`, bấm Tạo và bấm Copy cấu hình Claude/Cursor/Antigravity.
   - **Then** Token `od_pat_...` hiển thị 1 lần kèm đoạn JSON/HTTP config điền sẵn URL site và token; AI client kết nối `/mcp` thành công ngay lập tức.
2. **CUJ-2 — Người không biết code tạo website mới qua MCP:**
   - **Given** AI kết nối `/mcp` với token `SafeDraftAssistant`.
   - **When** Người dùng yêu cầu tạo website mới; AI gọi `get_site_overview`, `list_patterns`, `list_blocks`, rồi gọi `compose_page_from_patterns` (tạo các trang ở trạng thái `draft`), `update_theme_options`, `manage_menu`, `update_reading_settings` và `preview_page`.
   - **Then** Các trang mới được dựng sạch trên `BlockNode[]`, lưu ở trạng thái `draft` (không tự công khai), trả link Preview để người dùng kiểm tra trước khi xuất bản.
3. **CUJ-3 — Chỉnh sửa cục bộ & Hoàn tác 1 bước:**
   - **Given** Trang đã có nội dung `BlockNode[]` trong `values_json["body"]`.
   - **When** AI gọi `get_page_outline` để lấy danh sách node gọn, sau đó gọi `patch_page_blocks` (`UpdateProps` / `InsertPattern` / `MoveNode`) kèm `If-Match` version, và `preview_page`. Nếu người dùng chưa ưng, AI gọi `list_revisions` + `restore_revision` (`0059`).
   - **Then** Chỉ đúng node mục tiêu được cập nhật; phần còn lại của trang giữ nguyên; mọi thay đổi đều có thể hoàn tác sạch.
4. **CUJ-4 — Hàng rào Bảo mật & Audit Log:**
   - **Given** Token `SafeDraftAssistant` (không có `content:publish`) và Admin bật Safe Mode hoặc thực hiện Restore.
   - **When** AI thử gọi `publish_entry`, hoặc gọi `/api/admin/users`, `/api/admin/tokens`, `/api/admin/settings/smtp`, `/api/admin/operations/backups`, `purge` / `empty-trash`, hoặc ghi trong Safe Mode.
   - **Then** Server từ chối với `403`/`503` JSON có cấu trúc; khi Restore sang site root mới, `admin_api_tokens` bị thu hồi toàn bộ; mọi thao tác ghi hợp lệ được ghi vào `runtime/api-audit.jsonl` và hiển thị trong Admin UI; bấm Revoke khiến request kế tiếp trả `401`.
5. **CUJ-5 — Tự động hóa qua REST `/api/v1/*` & OpenAPI 3.1:**
   - **Given** Hệ thống ngoài (n8n/script) đọc `GET /api/v1/openapi.json`.
   - **When** Gửi request tới `/api/v1/content-types/post/entries` với `Authorization: Bearer od_pat_...` và `If-Match` sai hoặc payload lỗi.
   - **Then** Server trả `412`/`422` dạng JSON `{ error: { code, message, hint, details } }` chuẩn xác.

---

## Technical Plan (Architecture)

### 1. Scoped API Tokens, Hard Deny-List, Restore Safety & Audit Log (0 Migration)

- **`cms/crates/opendash-core/src/api_auth.rs` (mới, thuần Rust):**
  - Định nghĩa `ApiScope`: `SiteRead`, `ContentRead`, `ContentWrite`, `ContentPublish`, `BuilderWrite`, `DesignWrite`, `MediaWrite`, `SchemaWrite`, `McpAccess`, và `LegacyAdmin` (chỉ để tương thích ngược `["admin"]` đã phát hành ở `0065`).
  - Định nghĩa `TokenPreset`: `SafeDraftAssistant` (`site:read`, `content:read`, `content:write`, `builder:write`, `media:write`, `mcp:access`), `FullSiteBuilder` (thêm `content:publish`, `design:write`, `schema:write`), `ReadOnlyHeadless` (`site:read`, `content:read`), `Custom`.
- **Auth & Guards (`cms/crates/opendash-server/src/auth.rs`, `storage/api_tokens.rs`):**
  - Mở rộng `SessionContext` với `token_id: Option<String>` và `bearer_scopes: Option<Vec<ApiScope>>`.
  - `load_active_bearer_token` đọc thêm `scopes_json`; bổ sung `require_api_scope(&headers, &db, required: ApiScope)` cho `/api/v1/*` và `/mcp`.
  - **Cô lập `/api/admin/*` khỏi Scoped Token:** `require_session`/`require_admin` trên `/api/admin/*` **bắt buộc từ chối (`403`)** mọi `BearerToken` không phải `LegacyAdmin` (`["admin"]`); các token có scope mới chỉ được phép đi qua `/api/v1/*` và `/mcp`.
  - **Hard Bearer Deny-List:** Mọi route quản lý `users`, `tokens`, `smtp`, `operations/{backups,restores,reconcile,quarantine}`, và `entries/*/purge` / `empty-trash` từ chối mọi `AuthMethod::BearerToken` (`403`), kể cả `LegacyAdmin`.
  - **Safe Mode Guard:** Khi `RecoveryState::is_safe_mode()` là `true`, mọi mutation qua `BearerToken` bị từ chối `503`.
- **Restore Safety (`cms/crates/opendash-server/src/storage/restore.rs`):**
  - Bổ sung `DELETE FROM admin_api_tokens` ngay cạnh `DELETE FROM sessions` trong `validate_and_rebase_copy(db_path)`; đồng thời caller khôi phục sở hữu `SitePaths` dọn sạch `runtime/api-audit.jsonl` nếu có.
- **Rotating Audit Log (`cms/crates/opendash-server/src/api_audit.rs`):**
  - Ghi JSONL tại `SitePaths::runtime_dir().join("api-audit.jsonl")` (tối đa `2 MiB` × `2` file xoay vòng, chỉ lưu `timestamp`, `token_id`, `token_prefix`, `method`, `path_or_tool`, `status`, `outcome` — tuyệt đối không ghi secret, token plaintext hay nội dung HTML).
  - Endpoint `GET /api/admin/tokens/audit-logs` (`require_admin`, đọc từ JSONL mới nhất).
- **Standards Gate (`cms/scripts/check-standards.py`):**
  - Cập nhật nhận diện guard `require_api_scope` / `require_api_token` cho các route `/api/v1/*` và `/mcp` mà không nới lỏng bất kỳ kiểm tra CSRF nào trên `/api/admin/*`.

### 2. Agent REST API `/api/v1/*`, OpenAPI 3.1 & Recursive AST Builder Ops (`BlockNode[]`)

- **JSON Error Envelope:** `ApiV1Error` chuyển đổi `ApiError` sang `{ "error": { "code": "...", "message": "...", "hint": "...", "details": ... } }`.
- **Recursive AST Helpers (`cms/crates/opendash-core/src/builder/agent_ops.rs`):**
  - `build_outline(doc: &BuilderDocument) -> Vec<OutlineNode>`: trích cây tóm tắt gọn (`id`, `block_id`, `label_or_excerpt`, `children`) tiết kiệm token cho AI.
  - `compose_from_patterns(patterns: &[BuilderDocument], overrides: &[PatternSlotOverride]) -> Result<BuilderDocument, BuilderError>`: ghép nhiều Pattern thành 1 `BuilderDocument`, cấp `node_id` mới duy nhất, áp dụng text/image/CTA override an toàn.
  - `apply_block_patches(doc: &mut BuilderDocument, ops: &[BlockPatchOp], catalog: &RegistryCatalog<RegisteredBlockSchema>) -> Result<(), BuilderError>`: hỗ trợ `UpdateProps`, `InsertBlock`, `InsertPattern`, `MoveNode`, `DuplicateNode`, `DeleteNode`; giữ nguyên mọi bất biến `MAX_BUILDER_NODES = 512`, `MAX_BUILDER_DEPTH = 8`, `MAX_BUILDER_JSON_BYTES = 256 KiB`, quy tắc `core/content-slot`/`core/entry-content`/`core/loop-item`, và `strip_default_props`.
- **Routes (`/api/v1/*` trong `cms/crates/opendash-server/src/routes/api_v1/`):**
  - `GET /api/v1/openapi.json` (`site:read`)
  - `GET /api/v1/site/overview` (`site:read`)
  - `GET/POST/PUT/PATCH/DELETE /api/v1/content-types/{type_key}/entries*` (`content:read` / `content:write` / `content:publish`)
  - `GET/POST/PATCH /api/v1/entries/{type_key}/{id}/builder/{outline,compose,nodes,preview}` (`builder:write` + `AdmittedMutation` + `If-Match`)
  - `GET /api/v1/entries/{type_key}/{id}/revisions` & `POST .../revisions/{rev_id}/restore` (`content:read` / `content:write`)
  - `GET/PUT/POST /api/v1/{theme-options,site-options,template-overrides,studio/preview,menus,menu-slots,settings/reading,settings/general,settings/permalinks}` (`design:write`)
  - `GET/POST/PATCH /api/v1/{content-types,field-groups,taxonomies,terms}` (`schema:write`) & `GET/POST /api/v1/media` (`media:write`).
  - Tất cả mutator đều dùng `AdmittedMutation`, tái sử dụng `storage/*` và `HookDispatcher` (0 SQL trong `routes/`).

### 3. Built-in MCP Server v2 (`/mcp` Streamable HTTP + Unified Stdio)

- **Streamable HTTP (`cms/crates/opendash-server/src/routes/mcp_http.rs`):**
  - `POST`, `GET`, `DELETE /mcp` trên `axum`, yêu cầu `Authorization: Bearer od_pat_...` có scope `mcp:access`.
  - Hỗ trợ header `MCP-Protocol-Version` (`2025-03-26` / `2024-11-05`) và `Mcp-Session-Id`; gắn chặt `Mcp-Session-Id` với `token_id` (chống chiếm phiên chéo token), giới hạn bộ nhớ tối đa `256` phiên và tự dọn theo idle TTL `1h`.
  - Kiểm tra chặt header `Origin` nếu có mặt (từ chối `"null"`, khoảng trắng/control chars, `@`, và mọi giá trị ngoài `expected_origin` / `trusted_origin`) trên **tất cả** method (`POST`, `GET`, `DELETE /mcp`) để chống DNS rebinding.
  - Giới hạn body `4 MiB`; rate-limit theo `token_id` ở mức `120 req/min` (trả `429` JSON error khi vượt).
  - **`AdmittedMutation` theo từng tool:** Không gắn `AdmittedMutation` ở mức route `POST /mcp` (để các tool đọc không bị chặn khi bảo trì); các tool ghi gọi `state.coordinator.admit_mutation()` bên trong từng handler ghi.
- **Unified Dispatcher (`cms/crates/opendash-server/src/mcp/`):**
  - Sửa 2 URL sai trong `mcp/tools.rs` (`/api/admin/content-types/{type_key}/entries` và `/api/admin/operations/diagnostics`).
  - **Resources (8):** `opendash://site/overview`, `opendash://theme/active`, `opendash://blocks/catalog`, `opendash://patterns/library`, `opendash://content-types`, `opendash://menus`, `opendash://docs/ai`, `opendash://schemas/{kind}`.
  - **Tools (25):** `site_overview`, `list_blocks`, `list_patterns`, `list_entries`, `get_entry`, `create_entry` *(mặc định `draft`)*, `update_entry`, `publish_entry`, `trash_entry`, `restore_entry`, `get_page_outline`, `compose_page_from_patterns`, `patch_page_blocks`, `preview_page`, `list_revisions`, `restore_revision`, `update_theme_options`, `update_design_tokens`, `update_template_override`, `manage_menu`, `update_reading_settings`, `update_seo`, `upload_media`, `blueprint_apply`, `diagnostics_get`.
  - **Prompts (5):** `build_new_website`, `edit_page_section`, `write_seo_post`, `translate_site_content`, `audit_site_health`.

### 4. Admin UI "Kết nối AI 30 giây" & i18n EN/VI

- Tách gọn dưới `cms/admin/src/features/users/` (mỗi file `<= 600` LOC):
  - `ApiTokensPanel.tsx`: chọn Preset quyền (`SafeDraftAssistant`, `FullSiteBuilder`, `ReadOnlyHeadless`, `Custom`), tạo & thu hồi token.
  - `ApiTokenConnectModal.tsx`: 1-click Copy snippet cấu hình cho Claude Desktop, Claude Code, Cursor, Antigravity, HTTP MCP URL và `curl`.
  - `ApiAuditLogPanel.tsx`: bảng xem nhật ký thao tác của AI (`GET /api/admin/tokens/audit-logs`).
- Cập nhật `cms/l10n/{opendash.pot,vi.po}` và `cms/admin/src/api/auth.ts`.

---

## Alternatives Considered

1. **Lưu Audit Log vào bảng SQLite mới:** *Bác bỏ* vì `sqlite_schema` đang sát trần `256` objects (`0069`); dùng rotating JSONL trong `runtime/` tốn `0` schema object và không tranh chấp single-writer SQLite.
2. **Chạy MCP Server bằng tiến trình Node.js/Python rời:** *Bác bỏ* vì vi phạm bất biến 1 file thực thi duy nhất của OpenDash.
3. **Cho AI ghi đè toàn bộ `BuilderDocument` JSON mỗi lần sửa:** *Bác bỏ* vì tốn nhiều token và dễ làm hỏng các block khác trên trang; dùng `get_page_outline` + `patch_page_blocks` + `compose_from_patterns` an toàn hơn hẳn.

---

## Non-Functional Requirements

- **Bảo mật:** SHA-256 token at rest, constant-time/hash lookup, hard deny-list vùng tối mật, Safe Mode write block, thu hồi token khi restore, Origin check chống DNS rebinding trên `/mcp`.
- **Tổ chức Code (`<= 600` LOC):** Mọi file mới/sửa giữ `<= 600` LOC; `0` SQL ngoài `storage/`; mọi mutator dùng `AdmittedMutation`.
- **Tương thích ngược:** Token `["admin"]` cũ từ `0065` vẫn hoạt động (trừ hard deny-list nhạy cảm).

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- `cms/crates/opendash-core/src/{lib.rs, api_auth.rs (new), builder/{mod.rs, agent_ops.rs (new)}}`
- `cms/crates/opendash-server/src/{auth.rs, api_audit.rs (new), app.rs, main.rs, storage/{api_tokens.rs, restore.rs}, routes/{mod.rs, auth_tokens.rs, mcp_http.rs (new), api_v1/{mod.rs, overview.rs, entries.rs, builder.rs, design.rs, schema.rs, media.rs, openapi.rs}}, mcp/{mod.rs, tools.rs, resources.rs, prompts.rs (new)}}`
- `cms/admin/src/{api/auth.ts, features/users/{ApiTokensPanel.tsx, ApiTokenConnectModal.tsx (new), ApiAuditLogPanel.tsx (new), UsersPanel.tsx}}`, `cms/l10n/{opendash.pot, vi.po}`
- `cms/scripts/{check-standards.py, agent_api_mcp_v2_e2e.py (new)}`
- `cms/crates/opendash-server/tests/ops/{api_tokens.rs, api_v1.rs (new), mcp_http.rs (new), mcp_stdio.rs}`
- `docs/{product/PRODUCT_REQUIREMENTS.md, contracts/M8_WRITER_INVENTORY.md}`

### Slice S01: Scoped API Tokens, Hard Deny-List, Restore Safety, Audit Log & MCP Bug Fixes

- **Dependencies:** `main@b20dab9b3` (`0069` đã merge).
- **File Ownership:** `cms/crates/opendash-core/src/{lib.rs, api_auth.rs}`, `cms/crates/opendash-server/src/{auth.rs, api_audit.rs, storage/{api_tokens.rs, restore.rs}, routes/auth_tokens.rs, mcp/tools.rs}`, `cms/scripts/check-standards.py`, `cms/crates/opendash-server/tests/ops/api_tokens.rs`.
- **Acceptance Criteria:**
  - `ApiScope` (9 scope + `LegacyAdmin`) và 4 `TokenPreset` hoạt động; `create_api_token` lưu đúng `scopes_json`; `/api/admin/*` từ chối (`403`) mọi `BearerToken` không phải `LegacyAdmin`.
  - Hard deny-list chặn `BearerToken` trên `users`, `tokens`, `smtp`, `operations/{backups,restores,reconcile,quarantine}`, `purge`, `empty-trash`; Safe Mode chặn ghi `503`.
  - `storage/restore.rs` (`validate_and_rebase_copy`) xóa `admin_api_tokens` khi restore và caller có `SitePaths` dọn `runtime/api-audit.jsonl`; `api_audit.rs` ghi JSONL xoay vòng không lộ secret; 2 URL sai trong `mcp/tools.rs` (`:272`, `:304`) được sửa và có test.
  - `check-standards.py` và `check-standards.py --self-test` PASS.
- **Rollback:** Revert commit S01 (0 migration DB).

### Slice S02: Agent REST API `/api/v1/*`, OpenAPI 3.1 & Recursive AST Builder Helpers

- **Dependencies:** S01.
- **File Ownership:** `cms/crates/opendash-core/src/builder/{mod.rs, agent_ops.rs}`, `cms/crates/opendash-server/src/{app.rs, routes/{mod.rs, api_v1/*}}`, `cms/crates/opendash-server/tests/ops/api_v1.rs`, `docs/contracts/M8_WRITER_INVENTORY.md`.
- **Acceptance Criteria:**
  - `agent_ops` (`build_outline`, `compose_from_patterns`, `apply_block_patches`) giữ nguyên toàn bộ giới hạn `BuilderDocument` V1 (`512` nodes, `8` depth, `256 KiB`, `strip_default_props`).
  - Toàn bộ `/api/v1/*` trả lỗi JSON `{ error: { code, message, hint, details } }`, dùng `require_api_scope` + `AdmittedMutation` + `If-Match` CAS; `GET /api/v1/openapi.json` hợp lệ OpenAPI 3.1.
- **Rollback:** Revert commit S02.

### Slice S03: Built-in MCP Server v2 (`/mcp` Streamable HTTP, Unified Catalog & Prompts)

- **Dependencies:** S01, S02.
- **File Ownership:** `cms/crates/opendash-server/src/{app.rs, routes/mcp_http.rs, mcp/{mod.rs, tools.rs, resources.rs, prompts.rs}}`, `cms/crates/opendash-server/tests/ops/{mcp_http.rs, mcp_stdio.rs}`.
- **Acceptance Criteria:**
  - `POST`/`GET`/`DELETE /mcp` hỗ trợ Streamable HTTP JSON-RPC 2.0 với `Authorization: Bearer` (`mcp:access`), `MCP-Protocol-Version`, `Mcp-Session-Id` gắn `token_id` (tối đa `256` phiên, TTL `1h`), kiểm tra `Origin` trên mọi method kể cả `GET /mcp`, rate-limit `120 req/min` (`429` JSON), giới hạn `4 MiB`, và `admit_mutation()` theo từng tool ghi.
  - Đủ 8 Resources, 25 Tools (gồm `compose_page_from_patterns`, `patch_page_blocks`, `preview_page`, `list_revisions`, `restore_revision`) và 5 Prompts; `opendash mcp` stdio dùng chung logic.
- **Rollback:** Revert commit S03.

### Slice S04: Admin UI "30-Second AI Connect", Audit Log, i18n EN/VI & E2E

- **Dependencies:** S01, S03.
- **File Ownership:** `cms/admin/src/{api/auth.ts, features/users/{ApiTokensPanel.tsx, ApiTokenConnectModal.tsx, ApiAuditLogPanel.tsx, UsersPanel.tsx}}`, `cms/l10n/{opendash.pot, vi.po}`, `cms/scripts/agent_api_mcp_v2_e2e.py`, `docs/product/PRODUCT_REQUIREMENTS.md`.
- **Acceptance Criteria:**
  - Admin UI tạo token theo Preset, copy snippet Claude/Cursor/Antigravity/HTTP MCP, xem Audit Log và Revoke tức thì; `check-i18n.mjs --strict` PASS.
  - `agent_api_mcp_v2_e2e.py` kiểm chứng luồng tạo token từ UI → kết nối `/mcp` → dựng trang từ Pattern → sửa cục bộ → preview → kiểm tra Audit Log → Revoke → `401`.
- **Rollback:** Revert commit S04.

### Verification Plan

- **Tầng 0 (giữa các Slice):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck` (khi sửa `cms/admin/`)
- **Tầng 1 (sau S04):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py`
  - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
  - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict`
  - `python3 cms/scripts/run-tests.py --changed`
  - `python3 cms/scripts/agent_api_mcp_v2_e2e.py`
  - `git diff --check`
