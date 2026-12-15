# Website Repo Extraction (`opendashcms-website`), `opendash-hub` Plugin V4 & GitHub-Backed CPT Static Feed Sync

- **Status:** Verified
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt", 2026-12-08; S06 follow-up approval "làm tiếp đi", 2026-12-08)
- **Author:** Orion / Elephant
- **Created:** 2026-12-08
- **Baseline SHA:** `cb18314bb`
- **Goldfish Review:** Round 1 (`egm-design`, `egm-codebase-details`, `egm-structural` · 2026-12-08 · reviewed baseline `cb18314bb`, 0 Blocker / 0 Major remaining)
- **Related Contracts & Specs:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [Plugin ABI](../contracts/PLUGIN_ABI.md), [M8 Writer & Recovery Inventory](../contracts/M8_WRITER_INVENTORY.md), [Unified Field Schema V1](../contracts/UNIFIED_FIELD_SCHEMA.md), [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md), [Official OpenDash Hub CPTs & Admin Feed Publisher](opendash-hub-cpt-publisher.md), [Official Update Center](official-update-center.md), [Cloud Template Library](cloud-template-library.md)
- **Migrations:** `0` *(no `sqlite_schema` changes; Hub CPT source/sync fields extend theme declarations, plugin relational/log state uses `od.db` / `plugin_logs`, secrets use `SecretStore`, and Hub runtime pointers stay in `site_global_option_values`)*
- **New Dependencies:** `0` *(reuses existing workspace crates `reqwest`, `zip`, `sha2`, `ring`, `jiff`, `url` and core `PinnedDnsResolver` / `parse_theme_zip_detailed` / `PluginPackage`)*
- **Feature Branch:** `feat/hub-github-cpt-and-website-repo`

---

## Overview

Sau khi đưa [opendash-hub-cpt-publisher.md](opendash-hub-cpt-publisher.md) lên production `v0.2.1`, việc vận hành thực tế cho thấy hai bất cập lớn:

1. **Quản trị gói qua file `.zip` & ký tay tách rời khỏi GitHub:** Kho mã nguồn Theme, Plugin và Cloud Templates đã được quản lý theo phiên bản/tag trên GitHub (`OpenDash-CMS/opendash-themes`, `opendash-plugins`, `opendash-templates`), nhưng quy trình Hub hiện tại vẫn bắt buộc đóng gói `.zip` bên ngoài rồi upload thủ công qua browser cookie `/api/admin/hub/*`, khiến AI Agent không thể phát hành hoặc cập nhật gói trực tiếp qua REST `/api/v1` và MCP.
2. **Website `opendashcms.com` bị kẹt chung trong repo Core `opendash-cms`:** Theme `opendashcms-theme`, bộ dữ liệu mẫu (`cms/fixtures/opendashcms-site`) và các script chạy/kiểm thử trang chủ đang nằm trong repo lõi Rust, làm mọi thay đổi giao diện, nội dung hoặc logic điều phối riêng của `opendashcms.com` phụ thuộc chéo vào `opendash-cms`.

Đặc tả này tái cấu trúc toàn bộ theo mô hình **Clean Separation + GitHub-Backed CPT → Static Folder Materialization**:

1. **Tách `OpenDash-CMS/opendashcms-website` thành repo độc lập chứa đủ 3 lớp để chạy local:** `themes/opendashcms-theme/` (giao diện + khai báo CPT/Fields), `plugins/opendash-hub/` (`manifest_schema == 4`: bảng điều phối Admin Page, Metabox inspector & helper lấy metadata GitHub API qua `od.http.request`), và `site-content/` + `scripts/dev_site.py` (toàn bộ nội dung, media/catalog, 26 Cloud Templates, Theme/Plugin entries để dựng & chạy trang web local bằng 1 lệnh).
2. **Gỡ bỏ phụ thuộc cứng `opendashcms-theme` khỏi Core CMS:** Thay kiểm tra `OPENDASHCMS_THEME_ID` bằng phát hiện đủ 4 CPT Hub đang `active` + `declared` từ nguồn không phải `user` (hoặc opt-in qua `OPENDASH_HUB_MODE` / `hub_mode` trong `site.json`), bọc `HubPublisherPage` bằng `React.lazy`, và chuyển toàn bộ test/i18n fixture trong `opendash-cms` sang fixture tự chứa gọn nhẹ.
3. **Nâng cấp Engine thành cầu nối CPT ↔ GitHub → Thư mục Feed tĩnh:** Khi Agent (qua `/api/v1/content-types/{type_key}/entries` hoặc MCP) hoặc Admin/GitHub Webhook tạo/sửa/xuất bản bài CPT `cloud_template`, `theme_package`, `plugin_package`, hoặc `core_release`, worker nền trong `opendash-engine` tự động kéo mã nguồn/release `.zip` từ GitHub (qua `PinnedDnsResolver` chống SSRF), kiểm định bằng validator bản địa, đóng gói `.zip` vào `hub-vault/`, ghi ngược metadata CAS (`latest_version`, `zip_sha256`, `content_digest`, `synced_source_key`, `sync_status`) về CPT, và xuất bản nguyên tử thư mục tĩnh `<site_root>/cloud-library/v1/` & `<site_root>/updates/v1/` (hỗ trợ tự ký/gia hạn bằng `OPENDASH_HUB_SIGNING_KEY_FILE` đặt ngoài `site_root`, hoặc giữ fallback ký WebCrypto trên `#/tools/hub-publisher`).

---

## The Problem

Đối chiếu mã nguồn tại baseline `cb18314bb` cho thấy 6 nút thắt cần xử lý đồng bộ:

| Nút thắt | Vị trí mã nguồn (`cb18314bb`) | Hệ quả |
| :--- | :--- | :--- |
| **`hub_mode` gán cứng `OPENDASHCMS_THEME_ID` & không khóa `public_feed.rs`** | [`opendash-core/src/hub/mod.rs#L14`](../../cms/crates/opendash-core/src/hub/mod.rs#L14), [`opendash-engine/src/hub/mod.rs#L112-L127`](../../cms/crates/opendash-engine/src/hub/mod.rs#L112-L127), [`routes/themes/options_and_import.rs#L200-L204`](../../cms/crates/opendash-server/src/routes/themes/options_and_import.rs#L200-L204), [`cloud_library/public_feed.rs#L81-L97`](../../cms/crates/opendash-server/src/routes/cloud_library/public_feed.rs#L81-L97), [`updates/public_feed.rs#L101-L116`](../../cms/crates/opendash-server/src/routes/updates/public_feed.rs#L101-L116) | Core CMS biết tên theme của website riêng; đổi theme/tắt plugin/sửa CPT chưa đồng bộ tức thì cache Hub Mode (`SiteCacheEpoch`), còn `public_feed.rs` mới kiểm tra env `OPENDASH_HUB_MODE=0`. |
| **Website assets, doc links, test & i18n bám chặt vào repo `opendash-cms`** | `cms/examples/themes/opendashcms-theme/`, `cms/fixtures/opendashcms-site/`, [`check-i18n-inventory.json`](../../cms/scripts/check-i18n-inventory.json), [`cms_i18n_package_checks.py`](../../cms/scripts/e2e/admin/cms_i18n_package_checks.py#L59-L84), [`hub_publisher_support.rs`](../../cms/crates/opendash-server/tests/ops/hub_publisher_support.rs#L204), `test_opendashcms_theme_browser.mjs` *(đã tách sang `opendashcms-website`)*, [`run-tests.py`](../../cms/scripts/run-tests.py#L272) | Không thể chuyển `opendashcms-theme` và `opendashcms-site` ra repo mới mà không làm gãy `check-plans.py`, `check-i18n --strict`, `run-tests.py --self-test`, `ops` và `theme` tests. |
| **Dirty hook bỏ sót 3 CPT Hub & nhiều đường lưu entry** | [`definitions.rs#L224-L230`](../../cms/crates/opendash-engine/src/hooks/types/definitions.rs#L224-L230), [`hub/worker.rs#L11-L85`](../../cms/crates/opendash-engine/src/hub/worker.rs#L11-L85), [`routes/entries/crud.rs#L197-L234`](../../cms/crates/opendash-server/src/routes/entries/crud.rs#L197-L234), [`composite_update.rs#L130-L135`](../../cms/crates/opendash-server/src/routes/entries/composite_update.rs#L130-L135), [`api_v1/entries.rs#L171`](../../cms/crates/opendash-server/src/routes/api_v1/entries.rs#L171), [`revisions_handlers.rs#L200-L202`](../../cms/crates/opendash-server/src/routes/revisions/revisions_handlers.rs#L200-L202) | Sửa hoặc publish `theme_package`, `plugin_package`, `core_release` qua Admin `crud.rs`, `/api/v1`, hay MCP không đánh thức worker đồng bộ nguồn hoặc cập nhật thư mục `/updates/v1/`. |
| **Chưa có cơ chế kéo & xác thực gói từ GitHub cho CPT; `cloud_import` tự hạ về `draft`** | [`hub/vault.rs#L135-L280`](../../cms/crates/opendash-engine/src/hub/vault.rs#L135-L280), [`hub/cloud_import.rs#L69-L160`](../../cms/crates/opendash-engine/src/hub/cloud_import.rs#L69-L160), [`storage/hub/templates.rs#L288-L299`](../../cms/crates/opendash-engine/src/storage/hub/templates.rs#L288-L299), [`plugin/egress.rs#L130-L240`](../../cms/crates/opendash-engine/src/plugin/egress.rs#L130-L240) | Bắt buộc upload `.zip` thủ công; chưa tận dụng `PinnedDnsResolver` + `resolve_and_pin_addrs_async` cho fetch đa bước từ GitHub; `upsert_imported_cloud_template_draft` ép bài đang `published` quay về `draft`. |
| **Plugin `Public` webhook bị ABI cấm ghi CPT; chỉ ký `/updates/v1/` bằng tay** | [`routes/extensions/mod.rs#L139-L147`](../../cms/crates/opendash-server/src/routes/extensions/mod.rs#L139-L147), [`host_ops/policy.rs#L343-L347`](../../cms/crates/opendash-engine/src/plugin/host_ops/policy.rs#L343-L347), [`updates_feed.rs#L69-L310`](../../cms/crates/opendash-engine/src/hub/updates_feed.rs#L69-L310), [`updates/crypto.rs#L16-L26,L120-L156`](../../cms/crates/opendash-engine/src/updates/crypto.rs#L120-L156), [`secrets/types.rs#L55-L145`](../../cms/crates/opendash-engine/src/secrets/types.rs#L55-L145) | Plugin webhook (`ExecutionPrincipal::Public`) bị chặn `content_save`; Agent sửa bài CPT xong vẫn bị kẹt ở bước ký tay trên trình duyệt và feed hết hạn sau 14–30 ngày nếu quên gia hạn. |
| **Agent thiếu `/api/v1/hub/*` + MCP `tools/list`; `HubPublisherPage` tải đồng bộ vào Admin** | [`routes/hub/mod.rs#L26-L67`](../../cms/crates/opendash-server/src/routes/hub/mod.rs#L26-L67), [`routes/api_v1/mod.rs#L14-L31`](../../cms/crates/opendash-server/src/routes/api_v1/mod.rs#L14-L31), [`routes/api_v1/openapi.rs#L14-L108`](../../cms/crates/opendash-server/src/routes/api_v1/openapi.rs#L14-L108), [`mcp_http/dispatch.rs#L146`](../../cms/crates/opendash-server/src/routes/mcp_http/dispatch.rs#L146), [`AdminToolsOutlet.tsx#L12`](../../cms/admin/src/features/operations/AdminToolsOutlet.tsx#L12) | Bearer Token & MCP client không xem được `sync_status` hoặc ép sync tức thì; `list_http_tools_json()` và `HubPublisherPage` chưa tách động theo `hub_mode`. |

---

## Goals

1. **Repo `opendashcms-website` hoàn chỉnh, tự chạy local bằng 1 lệnh:** Gom `opendashcms-theme`, plugin `opendash-hub` (`manifest_schema == 4`) và toàn bộ `site-content/` + script chạy/test local (`127.0.0.1:18890`, `./runtime/local-site/`) vào repo riêng, tách biệt hoàn toàn với chu kỳ phát hành `opendash-cms`.
2. **Core `opendash-cms` sạch 100% khỏi tài sản website riêng:** Chỉ bật `hub_mode` khi có opt-in tường minh (`OPENDASH_HUB_MODE=1` hoặc `hub_mode: true`) hoặc khi DB có **đủ cả 4 CPT Hub** đang `provider_status = 'active'` và `declaration_state = 'declared'` từ owner không phải `'user'`; mọi test & i18n check trong `opendash-cms` tự túc 100%.
3. **100% CPT-Driven & GitHub-Synced cho AI Agent (`API v1` + `MCP`), Admin và GitHub Webhook:**
   - Agent sửa `git_ref` / `source_repo_url` / `repo_subpath` / `release_zip_url` qua `PUT /api/v1/content-types/{type_key}/entries/{id}` hoặc MCP `update_entry` / `publish_entry`, hoặc nhận webhook trực tiếp qua route Hub gốc `POST /api/public/hub/github-webhook`.
   - Engine kéo gói từ GitHub bằng Pinned-DNS SSRF-safe ngoài `MutationLease`, kiểm định chuẩn `Theme Format V1` / `Plugin Schema 4` / `CloudLibraryV1`, lưu vault `.zip`, ghi ngược metadata CAS về CPT (giữ nguyên `published` status cho `cloud_template`), và cập nhật nguyên tử `/cloud-library/v1/` & `/updates/v1/`.
4. **Tự động ký & gia hạn an toàn cho `/updates/v1/` (tùy chọn):** Khi cấu hình `OPENDASH_HUB_SIGNING_KEY_FILE` ngoài toàn bộ `SitePaths` với ACL `0600`/Windows DACL và public key khớp `OFFICIAL_UPDATE_PUBKEYS`, worker tự chuẩn bị, ký và gia hạn feed trước khi hết hạn mà không đốt `sequence` vô ích.

---

## Non-Goals

- **Không nới lỏng `ExecutionPrincipal::Public` trong [Plugin ABI](../contracts/PLUGIN_ABI.md):** Không cho phép route plugin webhook gọi `content_save` hay leo thang đặc quyền `od.jobs`; việc nhận HMAC webhook & cập nhật CPT thuộc Hub Engine (`POST /api/public/hub/github-webhook`), còn plugin `opendash-hub` tập trung vào Admin Dashboard, Metabox inspector và đồng bộ metadata qua phiên Admin/Editor đã xác thực.
- **Không nhồi Validator hoặc tải `.zip` `64 MiB` vào Boa JS / Wasmi plugin worker:** Tải archive lớn, kiểm tra `parse_theme_zip_detailed` / `PluginPackage` và ghi thư mục tĩnh `CURRENT` chạy trong Rust engine ngoài `MutationLease`.
- **Không thay đổi giao thức tiêu thụ của site khách hàng (`CloudLibraryV1`, `UpdatesV1`, `OFFICIAL_UPDATE_PUBKEYS`) và không thêm SQL migration hoặc dependency ngoài (`0` migrations, `0` new deps).**
- **Không bỏ fallback `#/tools/hub-publisher` WebCrypto:** Quản trị viên vẫn upload `.zip` trực tiếp hoặc ký WebCrypto ngoại tuyến được nếu không đặt `OPENDASH_HUB_SIGNING_KEY_FILE`.

---

## Open Questions

Không còn câu hỏi mở — tên repo (`opendashcms-website`), phân vai giữa `opendashcms-theme` + plugin `opendash-hub` + Core Hub Webhook/Engine, ranh giới bảo mật khóa ký ngoài `SitePaths`, và luồng Agent qua `/api/v1` + MCP đã được chốt toàn bộ phù hợp hợp đồng lõi OpenDash.

---

## Critical User Journeys (CUJs)

### CUJ 1: Agent cập nhật Theme / Plugin / Template qua REST API v1 hoặc MCP chỉ bằng sửa CPT
- **Given:** Site Hub đang bật `hub_mode`, đặt `OPENDASH_HUB_SIGNING_KEY_FILE` ngoài `site_root`, và repo `OpenDash-CMS/opendash-themes` đã gắn tag `v1.1.0` cho theme `aura-dental`.
- **When:** Agent gọi MCP (`update_entry` / `publish_entry`) hoặc `PUT /api/v1/content-types/theme_package/entries/{id}` (với `If-Match: "vN"`) cập nhật `git_ref = "v1.1.0"` và `changelog_summary`, rồi gọi `POST /api/v1/hub/sync` hoặc `hub_sync_feeds` (hoặc chờ worker `350ms`).
- **Then:** Worker kiểm tra `expected_source_key` + `expected_version`, kéo `https://codeload.github.com/OpenDash-CMS/opendash-themes/zip/v1.1.0` ngoài `MutationLease`, trích `themes/aura-dental`, xác thực chuẩn Theme V1, nén `.zip`, promote vào `hub-vault/`, ghi ngược CAS `latest_version = "1.1.0"`, `zip_sha256`, `content_digest`, `release_history`, `synced_source_key`, `sync_status = "synced"`, rồi ký nguyên tử và đảo `CURRENT` trên `<site_root>/updates/v1/` để các site OpenDash khác nhận bản `1.1.0`.

### CUJ 2: Đẩy Tag/Release mới trên GitHub → Hub Webhook tự cập nhật CPT & Static Feed
- **Given:** GitHub đã trỏ webhook về `https://opendashcms.com/api/public/hub/github-webhook` với `github_webhook_secret` lưu an toàn trong `SecretStore` (hoặc env `OPENDASH_HUB_WEBHOOK_SECRET`), và `OPENDASH_HUB_SIGNING_KEY_FILE` đã nạp.
- **When:** Chủ dự án phát hành Release mới (`seo-sitemap-helper` `v1.0.2` đính kèm `.zip` đã build `.wasm`).
- **Then:** Route webhook xác minh chữ ký `X-Hub-Signature-256` bằng HMAC-SHA256 constant-time (tái sử dụng rate limiter riêng và đọc raw body giới hạn `256 KiB`), đối chiếu bài `theme_package` / `plugin_package` / `cloud_template` khớp `(source_repo_url, tag/asset)`, ghi nhận `git_ref` / `release_zip_url` dưới `AdmittedMutation`, ghi nhật ký webhook và đánh thức Hub worker để kiểm định `.zip`, cập nhật bài `/plugins/seo-sitemap-helper` và tự xuất lại `/updates/v1/`. Admin có thể kiểm tra nhật ký & kích hoạt **"Fetch Info from GitHub"** ngay trong Admin Page của plugin `opendash-hub`.

### CUJ 3: Vận hành & Phát triển `opendashcms.com` Local hoàn toàn từ repo `opendashcms-website`
- **Given:** Developer hoặc Agent clone `OpenDash-CMS/opendashcms-website` và trỏ `OPENDASH_BIN` (hoặc dùng `../opendash-cms/cms/target/.../opendash`).
- **When:** Chạy `python3 scripts/dev_site.py serve` (tạo/nạp dữ liệu từ `site-content/`, `themes/opendashcms-theme/`, `plugins/opendash-hub/` vào `./runtime/local-site/` trên cổng `18890`).
- **Then:** Toàn bộ website `opendashcms.com` (`/`, `/docs`, `/blog`, `/templates`, `/theme-catalog`, `/plugins`, `/releases`) và plugin `opendash-hub` chạy đầy đủ; `repos/opendash-cms` vẫn sạch 100% và mọi bộ test `check-tier1-fast.py`, `theme`, `ops`, `check-i18n --strict` trong `opendash-cms` đều PASS độc lập.

### CUJ 4: Lỗi GitHub / Lỗi Validate không làm sập Website hoặc Hỏng Feed đang phục vụ
- **Given:** `plugin_package` đang phục vụ bản `1.0.1` hợp lệ trên `/updates/v1/`, và `cloud_template` đã xuất bản trên `/cloud-library/v1/`.
- **When:** Có người sửa `git_ref` sang tag không tồn tại (`v9.9.9`) hoặc repo chứa `manifest.json` sai schema `3`.
- **Then:** Worker ghi `failed_source_key` + `sync_status = "error"` + `last_sync_error` lên bài CPT (hiện trên Metabox `opendash-hub` và `GET /api/v1/hub/status`), **dừng lặp retry mù cho tới khi source đổi hoặc gọi `force: true`**, và **giữ nguyên bản `1.0.1` / template cũ trong vault và thư mục tĩnh `/updates/v1/` + `/cloud-library/v1/`**.

---

## Technical Plan (Architecture)

### 1. Cấu trúc Repo mới `OpenDash-CMS/opendashcms-website` (`../opendashcms-website`)

```text
opendashcms-website/
├── README.md                          # Hướng dẫn chạy local, đồng bộ CPT <-> GitHub & deploy
├── AGENTS.md                          # Quy tắc phát triển theme/plugin/nội dung website
├── themes/
│   └── opendashcms-theme/             # Di chuyển từ cms/examples/themes/opendashcms-theme/ + bổ sung fields GitHub/sync
├── plugins/
│   └── opendash-hub/                  # Plugin V4 (manifest_schema: 4, plugin.js)
│       ├── manifest.json              # Admin page iframe (/api/p/opendash-hub/*), editor metaboxes, settings_schema
│       ├── plugin.js                  # Gọi GitHub REST API qua od.http.request, dashboard & status UI
│       └── templates/                 # Dashboard HTML cho iframe Admin Page & Metabox preview
├── site-content/                      # Di chuyển từ cms/fixtures/opendashcms-site/ + seed catalog
│   ├── manifest.json                  # Pages, Docs, Blog, Menus, Theme Options, Taxonomies
│   ├── hub_catalog.json               # Nguồn GitHub mặc định cho 12 themes, plugins, 26 templates, core_release
│   └── media/                         # Ảnh minh họa, favicon, assets
└── scripts/
    ├── dev_site.py                    # CLI 1 lệnh: init / seed / serve / smoke / e2e trên port 18890
    ├── pack_website.py                # Đóng gói theme + plugin opendash-hub chuẩn để deploy lên VPS
    └── tests/                         # Kiểm thử riêng opendashcms-theme JS, runner & E2E website
```

### 2. Bổ sung Trường GitHub & Telemetry Đồng bộ cho 3 CPT Hub (`themes/opendashcms-theme/theme.json`)

Bổ sung vào nhóm trường của 3 CPT đồng bộ từ GitHub (`cloud_template`, `theme_package`, `plugin_package`):
- **Trường cấu hình nguồn (giữ tương thích [`UNIFIED_FIELD_SCHEMA.md`](../contracts/UNIFIED_FIELD_SCHEMA.md) & `COMPAT-1..4`):**
  - `source_repo_url`: Trên `theme_package` và `plugin_package` **giữ nguyên `"type": "link"`** hiện có; bổ sung mới `"type": "link"` cho `cloud_template`. Reader chấp nhận cả object `{ "url": ... }` lẫn string.
  - `repo_subpath` (`"type": "text"`, `max_chars: 160`, tùy chọn): đường dẫn thư mục con trong repo.
  - `git_ref` (`"type": "text"`, `max_chars: 128`): tag, branch hoặc commit SHA.
  - `release_zip_url` (`"type": "url"`, **không đặt `max_chars`** vì [`validate_single_spec.rs#L72-L76`](../../cms/crates/opendash-core/src/field_schema/constants/validate_single_spec.rs#L72-L76) chỉ cho phép `max_chars` trên `text`/`textarea`/`email`; validator runtime kiểm `len <= 512`).
- **Trường telemetry nội bộ (giới hạn `acl: { "min_view_role": "editor", "min_edit_role": "admin", "public_exposure": "private" }` để tránh lộ lỗi hệ thống ra public và chặn Editor giả mạo trạng thái):**
  - `synced_source_key` (`text`, `64` chars), `failed_source_key` (`text`, `64` chars), `sync_status` (`select`: `idle` | `syncing` | `synced` | `error`), `last_sync_error` (`textarea`, `max_chars: 512`), `last_synced_at` (`text`, `max_chars: 48`).
  - *(Riêng `core_release` không có nguồn `.zip` GitHub nên chỉ giữ các trường release metadata hiện hành.)*

### 3. Plugin `opendash-hub` (`manifest_schema == 4`) & Webhook Bảo mật

- **Trong plugin `opendash-hub` (`plugins/opendash-hub/`):**
  - Tuân thủ tuyệt đối [Plugin ABI](../contracts/PLUGIN_ABI.md): không dùng webhook plugin (`ExecutionPrincipal::Public`) để ghi CPT; thay vào đó tập trung vào:
    - **Admin Page (`admin_extensions.admin_pages`, `render_mode: "iframe"`, `/api/p/opendash-hub/*`):** Chạy với `Admin`/`Editor` actor & `window.__OD_ADMIN__` CSRF, cấp đủ quyền `content_read` + `content_write` cho 4 CPT Hub (do fields nguồn khai báo `public_exposure: "public"`, `field_access.rs#L107-L168` cho phép đọc/ghi hợp lệ), `http: ["https://api.github.com"]`, `sqlite: ["db_read", "db_write", "db_migrate"]` (chứa cache metadata & lịch sử lấy info GitHub). Hiển thị bảng tổng quan trạng thái GitHub từng gói và nút **"Fetch Info from GitHub"** dùng **`od.http.request({ method: "GET", url: "https://api.github.com/..." })`**.
    - **Editor Metabox (`editor_panels`, `mode: "metabox"` dùng `render_route_id`):** Gắn lên 3 CPT có nguồn GitHub (`cloud_template`, `theme_package`, `plugin_package`) hiển thị trực quan trạng thái `sync_status`/`last_sync_error` và gợi ý kiểm tra tag từ GitHub API (không tự gọi `od.content.save` ngầm trên bài đang mở dở trong `SingleEditWorkspace` để tránh xung đột ETag `412`); riêng `core_release` dùng metabox hướng dẫn/preview changelog chỉ đọc hoặc tách biệt cấu hình `release_notes`.
- **Tại Core Hub Engine (`POST /api/public/hub/github-webhook`):**
  - Route công khai gắn trên Hub Router (fail-closed `404` khi `!hub_mode`), áp `DefaultBodyLimit::max(256 * 1024)` và rate limiter riêng (`30 req/min/IP`), đọc raw bytes body + header `X-Hub-Signature-256`.
  - Xác thực HMAC-SHA256 constant-time (`ring::hmac`) bằng secret cấu hình qua `OPENDASH_HUB_WEBHOOK_SECRET` (hoặc secret mã hóa quản trị lưu ngoài SQLite qua `SecretStore` mới dành riêng cho Hub `database/secrets/hub/`).
  - Khớp sự kiện `release` (`published`) / `push` (`refs/tags/*`) với các bài CPT có `source_repo_url` tương ứng, cập nhật `git_ref` / `release_zip_url` trong transaction `AdmittedMutation` + ghi `activity_logs` và gọi `hooks.notify_hub_sync_dirty()`.

### 4. Tách Rời Core `opendash-cms` khỏi `opendashcms-theme`

1. **Kích hoạt `hub_mode` an toàn & đồng bộ cache toàn diện:**
   - Trong `cms/crates/opendash-core/src/hub/mod.rs`: định nghĩa `pub const HUB_CPT_KEYS: [&str; 4] = ["cloud_template", "theme_package", "plugin_package", "core_release"];` (giữ `OPENDASHCMS_THEME_ID` ở trạng thái deprecated nếu cần test cũ, không dùng trong `is_hub_mode_enabled`).
   - Trong `cms/crates/opendash-engine/src/hub/mod.rs` & `storage/hub/state_and_counts.rs`:
     `is_hub_mode_enabled(state)`:
     1) `OPENDASH_HUB_MODE` env override (`0` ép tắt cứng cả `routes/{hub, cloud_library/public_feed, updates/public_feed}`, `1` ép bật);
     2) `state.runtime_config.portable.hub_mode == true`;
     3) Query kiểm tra tồn tại **đủ 4 khóa** trong `HUB_CPT_KEYS`: `SELECT COUNT(DISTINCT key) = 4 FROM content_types WHERE key IN ('cloud_template', 'theme_package', 'plugin_package', 'core_release') AND provider_status = 'active' AND declaration_state = 'declared' AND owner_kind != 'user'`.
   - Ngăn chặn rò rỉ trên public feeds: `routes/cloud_library/public_feed.rs` và `routes/updates/public_feed.rs` tiếp tục đi qua `resolve_public_feed_root` (chỉ phục vụ thư mục đã kết xuất sẵn trên đĩa khi `OPENDASH_HUB_MODE != 0`), còn `/api/admin/hub/*`, `/api/v1/hub/*`, `POST /api/public/hub/github-webhook`, MCP `hub_*` và worker nền Hub yêu cầu chặt `is_hub_mode_enabled(&state) == true`.
   - Đồng bộ cache tại mọi điểm thay đổi theme/plugin/CPT (`routes/themes/{activate_revision, options_and_import, package_lifecycle, delete}.rs`, `routes/plugin/packages_and_lifecycle.rs`, `routes/content.rs`) thông qua helper tái sử dụng `SiteCacheEpoch::global().bump()` / `invalidate_hub_mode_cache()` giữ `operations.rs <= 600` LOC (hiện `590/600` LOC, chỉ cần đổi hàm `store_active_theme_is_hub` thành invalidate theo epoch hoặc gọi `bump()` mà không tăng dòng đáng kể).
2. **Code-Splitting Admin UI:**
   - Trong `cms/admin/src/features/operations/AdminToolsOutlet.tsx`, dùng wrapper map named export hợp lệ với TypeScript `"strict": true`:
     `const HubPublisherPage = React.lazy(() => import('../hub/HubPublisherPage.tsx').then((m) => ({ default: m.HubPublisherPage })));` bọc trong `<Suspense>`.
3. **Di dời Website Assets, Tài liệu & Độc lập Test:**
   - Xóa sau khi đã chuyển đủ sang `../opendashcms-website`: `cms/examples/themes/opendashcms-theme/`, `cms/fixtures/opendashcms-site/`, `cms/scripts/{opendashcms-site.py, opendashcms_site/, test_opendashcms_site_runner.py, test_opendashcms_theme_browser.mjs, opendashcms_site_e2e.py}`, `cms/crates/opendash-server/tests/theme/opendashcms_theme.rs`.
   - Cập nhật toàn bộ link Markdown trong `docs/designs/{cloud-template-library, opendash-hub-cpt-publisher, stitch-to-theme-skills, opendashcms-website-theme}.md`, `docs/research/2026-12-04-opendashcms-docs-content-plan.md`, `docs/verification/{2026-12-07-v0-2-1-release-verified, opendashcms-website-theme}.md`, `docs/architecture/CMS_ARCHITECTURE.md`, `cms/README.md`, `cms/fixtures/README.md`, `cms/scripts/README.md` sang tham chiếu backtick tới repo `OpenDash-CMS/opendashcms-website` để `check-plans.py` đạt `0` lỗi link hỏng.
   - Gỡ `"opendashcms-theme"` khỏi `check-i18n-inventory.json`; nâng cấp inline test fixture trong `hub_publisher_support.rs`, `cms_i18n_package_checks.py` (kèm `display_i18n.labels` có chung msgid với Core), `cloud_template_library_e2e.py`, `opendash_hub_publisher_e2e.py`, và cập nhật path mapping self-test trong `run-tests.py`.

### 5. Luồng Kéo GitHub An Toàn & Tự Động Kết Xuất Feed Tĩnh (`opendash-engine`)

1. **Hook Dirty Thống Nhất Trên Tất Cả Đường Lưu Entry:**
   - Gắn `notify_hub_sync_dirty()` thống nhất tại `hooks/types/definitions.rs` (kích hoạt cho cả 4 `HUB_CPT_KEYS` ở cả `draft`, `published` và `purge`), cộng thêm gọi từ `routes/entries/crud.rs`, `routes/entries/composite_update.rs`, `routes/entries/lifecycle_and_translations/entry_metadata_patch.rs`, `routes/revisions/revisions_handlers.rs`, `storage/builder/read_and_preview/mutate_entry_builder.rs`, `routes/api_v1/entries.rs`, `routes/mcp_http/tools_content.rs`, và `routes/taxonomy/terms.rs`.
   - Ngăn race condition M8 bằng **`hub_sync_run_mutex` bao ngoài** toàn bộ chu trình `run_hub_sync_cycle(state, force)`: giữ `AdmittedMutation` + `lock_hub()` **chỉ trong các transaction DB writeback & đảo `CURRENT` ngắn ngủi**, tuyệt đối không giữ `MutationLease` trong lúc tải mạng hoặc giải nén ZIP (`Semaphore(2)` + `spawn_blocking`).
2. **Pha 1 — Kéo & Kiểm Định GitHub (`hub/github_sync.rs`):**
   - **Kiểm soát Input & Chống Exfiltration:** Validate `source_repo_url` phải đúng dạng `https://github.com/<owner>/<repo>`, `git_ref` chỉ chứa `[A-Za-z0-9._/-]` (không `..`), `repo_subpath` sạch không traversal; `release_zip_url` phải thuộc origin/CDN GitHub hợp lệ (`github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`). Nếu đặt `OPENDASH_HUB_GITHUB_TOKEN`, **chỉ gửi token** tới `api.github.com`/`github.com`/`codeload.github.com` khi bài CPT ở trạng thái `published` **và** `<owner>` nằm trong `OPENDASH_HUB_GITHUB_ALLOWED_OWNERS` (mặc định `OpenDash-CMS`), không bao giờ gửi kèm token khi redirect sang `objects.githubusercontent.com` / `release_zip_url`.
   - **Pinned-DNS Redirect Loop (`<= 3` hops, `60s` total deadline):** Dùng `plugin::egress::{PinnedDnsResolver, resolve_and_pin_addrs_async}` dựng client mới ở mỗi hop redirect (tắt `Policy::none()`, kiểm lại allowlist + HTTPS `:443` ở từng hop; loopback test-only chỉ mở ở `#[cfg(debug_assertions)]` khi `OPENDASH_UPDATES_ALLOW_LOOPBACK=1`), stream download ra file staging tạm giới hạn `<= 96 MiB` (tránh phình RAM).
   - **Outer ZIP Bomb & Traversal Guards:** Kiểm tra outer archive trước khi bung: `<= 4096` entries, tỷ lệ nén `<= V2_MAX_EXPANSION_RATIO (100)`, tổng bytes bung `<= 128 MiB`, chặn symlink (`0o120000`), hardlink/special mode, path traversal, trùng tên phân biệt hoa/thường và trích `repo_subpath` thành `.zip` sạch chuẩn xác; chạy `vault::stage_and_verify_package_zip` (tách `pub(crate)` từ `vault.rs`) hoặc `cloud_import::parse_and_stage_cloud_import_zip` (tách `pub(crate)` từ `cloud_import.rs`).
   - **Idempotency & Non-Destructive CAS Writeback:** So khớp `source_key = sha256(canon(type_key, source_repo_url, repo_subpath, git_ref, release_zip_url))`; bỏ qua khi `synced_source_key == source_key` (vault/body còn nguyên) hoặc `failed_source_key == source_key` (trừ khi `force == true`). Upload thủ công `/api/admin/hub/packages/upload` (`storage/hub/packages.rs`) xóa `synced_source_key`/`failed_source_key` để không bị sync cũ ghi đè. Trước lúc ghi ngược `storage/hub/github.rs` kiểm tra `(expected_version, expected_source_key)` — đối với `cloud_template` luôn **giữ nguyên `publication_status` hiện có** thay vì hạ về `draft`. Nếu fetch/validate lỗi, ghi `failed_source_key`, `sync_status = "error"`, `last_sync_error` và giữ nguyên artifact đang sống.
3. **Pha 2 & Pha 3 — Cloud Library & Tự Ký `UpdatesV1` (`hub/auto_sign.rs`, `hub/updates_feed.rs`, `hub/worker.rs`):**
   - `Pha 2`: Giữ nguyên `sync_cloud_feed_from_db` xuất `/cloud-library/v1/`.
   - `Pha 3` (khi đặt `OPENDASH_HUB_SIGNING_KEY_FILE`):
     - `validate_external_signing_key_file(paths, &key_path)`: kiểm tra trước bằng `secrets/types.rs::ensure_no_reparse_or_symlink`, kiểm quyền Unix `(mode & 0o177) == 0` và `verify_file_acl` trên Windows (`secrets/types.rs`), canonicalize để từ chối nếu file nằm dưới bất kỳ thư mục nào trong `SitePaths` (`site_root`, `backups_dir`, `secrets_dir`, `runtime_dir`, parent của `db_path`), rồi đối chiếu `Ed25519KeyPair::from_pkcs8` khớp chính xác public key của `OPENDASH_HUB_SIGNING_KEY_ID` trong `OFFICIAL_UPDATE_PUBKEYS` ([`updates/crypto.rs#L16-L26`](../../cms/crates/opendash-engine/src/updates/crypto.rs#L16-L26)).
     - Nếu chưa có bài `core_release` nào được `published` → ghi log cảnh báo nhẹ và bỏ qua sạch sẽ không báo lỗi loop.
     - Dưới `AdmittedMutation` + `lock_hub()` chạy chuẩn bị + ký + xuất nguyên tử trong cùng 1 pha locked (`prepare_and_sign_updates_locked`), lưu `.updates-input-sha256` (băm `updates_base_url + key_id + canonical(core, packages)`) **bên trong `releases/<gen_id>/`** (đồng bộ với `.feed-content-sha256` và được `hub_collection.rs#L103` bỏ qua an toàn khi backup). Chỉ tăng `sequence` và ký lại khi `.updates-input-sha256` thay đổi hoặc khi thời gian còn lại tới `expires_at` nhỏ hơn `min(HUB_EXPIRY_WARNING_SECS, lifetime / 3)` (tính an toàn trước clock skew). Kiểm tra gia hạn ngay lúc startup + định kỳ mỗi `6h`.

### 6. Mở rộng REST `/api/v1/hub/*` & MCP cho AI Agent

- **Quản trị catalog qua endpoint chuẩn:** `GET`/`POST /api/v1/content-types/{type_key}/entries`, `PUT /api/v1/content-types/{type_key}/entries/{id}` (kèm `If-Match: "vN"`), và bộ MCP `tools_content`.
- **Quan sát & Đồng bộ trực tiếp (fail-closed `404` khi `!hub_mode`):**
  - `GET /api/v1/hub/status` (`ApiScope::SiteRead`): Trả `HubStatusResponse` + danh sách tóm tắt `sync_status` / `last_sync_error` của từng CPT Hub.
  - `POST /api/v1/hub/sync` (`ApiScope::ContentPublish`, payload tùy chọn `{ "force": bool }`): Giữ `hub_sync_run_mutex` để chạy ngay **Pha 1 → Pha 2 → Pha 3** và trả `HubGitHubSyncReport` + trạng thái feeds mới nhất.
  - Đăng ký cả 2 route vào `routes/api_v1/openapi.rs` để hiển thị tại `/api/v1/openapi.json`.
  - MCP (`tools_hub.rs`, cập nhật `list_http_tools_json(&state)` thành `async` và truyền trạng thái `hub_mode` cho cả `mcp_http/dispatch.rs` lẫn `mcp/tools.rs`): chỉ mở **`hub_get_status`** và **`hub_sync_feeds`** khi `hub_mode == true`.

---

## Alternatives Considered

| Phương án | Quyết định & Lý do |
| :--- | :--- |
| **Chỉ chuyển `opendashcms-theme` sang `opendash-themes`, giữ dữ liệu site & script trong `opendash-cms`** | **Từ chối.** Không đáp ứng mục tiêu quản lý trọn bộ website, nội dung chạy local và plugin `opendash-hub` tại 1 repo `opendashcms-website`. |
| **Cho webhook của plugin `opendash-hub` (`/api/public/p/...`) tự gọi `od.content.save` ghi CPT** | **Từ chối.** Vi phạm [Plugin ABI](../contracts/PLUGIN_ABI.md#L151): route `Public`/`webhook` chạy với `ExecutionPrincipal::Public` nên host từ chối `content_save` và job enqueue vẫn giữ `Public`. Tách HMAC webhook nhận cập nhật về Hub Engine và giữ Dashboard/Metabox/GitHub API UI trên plugin `opendash-hub`. |
| **Ghi toàn bộ source code Theme/Plugin vào SQLite CMS để Agent sửa từng file** | **Từ chối.** Trùng lặp nguồn sự thật với GitHub và phức tạp cho plugin Rust biên dịch `.wasm`. Giữ code/version trên GitHub, CPT giữ tọa độ GitHub và để Engine tự kéo + kiểm định. |
| **Đặt khóa `ed25519.pk8` trong `database/secrets/` của site** | **Từ chối.** Khóa ký chính thức không được nằm trong `SitePaths` hay `.odbackup`. Chỉ đọc từ `OPENDASH_HUB_SIGNING_KEY_FILE` ngoài toàn bộ `SitePaths` với ACL chặt và đối chiếu public key trong binary. |

---

## Non-Functional Requirements

- **Hiệu năng & Bộ nhớ:** Kéo GitHub dùng streaming qua tempfile dưới `Semaphore(2)`, `96 MiB` limit, timeout tổng `60s`, không tải toàn bộ archive ngoại vi vào Vec RAM.
- **Bảo toàn M8 Admission & Atomicity:** Mạng & giải nén ngoài `MutationLease`; toàn bộ DB writeback (`expected_version` CAS) + promote `hub-vault/` + đảo `CURRENT` thực thi ngắn gọn dưới `AdmittedMutation` + `HubFeedCoordinator` mutex; worker nhận `maintenance_cancel_rx()` cho Backup/Restore.
- **Chất lượng mã & LOC:** `0` I/O/HTTP/SQL trong `opendash-core`; `100%` SQL trong `opendash-engine/src/storage/hub/`; mọi file mới `.rs`/`.ts`/`.tsx` `<= 600` LOC; `operations.rs` giữ `<= 600` LOC; `check-tier1-fast.py`, `check-standards.py`, `check-plans.py`, `check-i18n --strict` đạt `0` lỗi; `M8_WRITER_INVENTORY.md` cập nhật đủ Hub locks/route mới.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

**A. Repo mới `OpenDash-CMS/opendashcms-website` (`../opendashcms-website`):**
- `README.md`, `AGENTS.md`: Tài liệu vận hành local, đồng bộ CPT ↔ GitHub & deploy.
- `themes/opendashcms-theme/**`: Di chuyển từ `cms/examples/themes/opendashcms-theme/` + thêm trường GitHub (`source_repo_url` link, `repo_subpath`, `git_ref`, `release_zip_url` url không `max_chars`) và trường telemetry private (`synced_source_key`, `failed_source_key`, `sync_status`, `last_sync_error`, `last_synced_at`) vào `theme.json`.
- `plugins/opendash-hub/{manifest.json, plugin.js, templates/dashboard.html, templates/metabox.html}`: Plugin Schema 4 (`admin_pages` iframe, `editor_panels` metabox `render_route_id`, GitHub API client qua `od.http.request`, `od.db` log).
- `site-content/{manifest.json, hub_catalog.json, media/**}`: Di chuyển từ `cms/fixtures/opendashcms-site/` + seed tham chiếu GitHub cho catalog.
- `scripts/{dev_site.py, pack_website.py, tests/test_website_runner.py, tests/test_opendashcms_theme_browser.mjs}`: Runner local `127.0.0.1:18890` (`./runtime/local-site/`) & test độc lập của website.

**B. Repo lõi `OpenDash-CMS/opendash-cms` (Feature Worktree `feat/hub-github-cpt-and-website-repo`):**
- **S02 — Giải phóng tài sản website & Decoupling `hub_mode`:**
  - `cms/crates/opendash-core/src/hub/mod.rs` *(thêm `HUB_CPT_KEYS`, DTO `HubGitHubSyncReport` & `HubSyncEntryOutcome`, `<= 280` LOC)*
  - `cms/crates/opendash-engine/src/{hub/mod.rs, operations.rs, storage/hub/state_and_counts.rs}`
  - `cms/crates/opendash-server/src/routes/themes/{activate_revision.rs, options_and_import.rs, package_lifecycle.rs, delete.rs}`, `cms/crates/opendash-server/src/routes/{plugin/packages_and_lifecycle.rs, content.rs}`
  - `cms/admin/src/features/operations/AdminToolsOutlet.tsx`
  - Xóa sau khi dọn liên kết: `cms/examples/themes/opendashcms-theme/`, `cms/fixtures/opendashcms-site/`, `cms/scripts/{opendashcms-site.py, opendashcms_site/, test_opendashcms_site_runner.py, test_opendashcms_theme_browser.mjs, opendashcms_site_e2e.py}`, `cms/crates/opendash-server/tests/theme/opendashcms_theme.rs`
  - Cập nhật fixture & links: `cms/scripts/{check-i18n-inventory.json, cms_i18n_package_checks.py, hub_test_fixture.py (new <= 280 LOC), run-tests.py, cloud_template_library_e2e.py, opendash_hub_publisher_e2e.py}`, `cms/crates/opendash-server/tests/{theme.rs, ops/{hub_publisher_support.rs, hub_publisher.rs}}`, `docs/designs/{cloud-template-library, opendash-hub-cpt-publisher, stitch-to-theme-skills, opendashcms-website-theme}.md`, `docs/research/2026-12-04-opendashcms-docs-content-plan.md`, `docs/verification/{2026-12-07-v0-2-1-release-verified, opendashcms-website-theme}.md`, `docs/architecture/CMS_ARCHITECTURE.md`, `cms/README.md`, `cms/fixtures/README.md`, `cms/scripts/README.md`
- **S03 — GitHub Fetcher, Validator Adapter, Zero-Loop CAS Writeback & Webhook Engine:**
  - `cms/crates/opendash-engine/src/config.rs`, `cms/crates/opendash-engine/src/hooks/types/definitions.rs`, `cms/crates/opendash-engine/src/secrets/` *(tái sử dụng helper kiểm quyền `verify_file_acl` & `ensure_no_reparse_or_symlink`)*
  - `cms/crates/opendash-engine/src/hub/{mod.rs, vault.rs, cloud_import.rs, github_sync.rs (new <= 550 LOC), worker.rs}`
  - `cms/crates/opendash-engine/src/storage/hub/{mod.rs, packages.rs, templates.rs, github.rs (new <= 420 LOC)}`
  - `cms/crates/opendash-server/src/routes/{hub/{mod.rs, webhook.rs (new <= 220 LOC)}, entries/{crud.rs, composite_update.rs, lifecycle_and_translations/entry_metadata_patch.rs}, revisions/revisions_handlers.rs, api_v1/entries.rs, mcp_http/tools_content.rs}`
  - `cms/crates/opendash-engine/src/storage/builder/read_and_preview/mutate_entry_builder.rs`, `cms/scripts/check-standards.py`
- **S04 — Auto-Sign / Renewal Worker & Agent REST v1 / MCP Hub Tools:**
  - `cms/crates/opendash-engine/src/hub/{auto_sign.rs (new <= 300 LOC), updates_feed.rs, worker.rs}`
  - `cms/crates/opendash-server/src/routes/api_v1/{mod.rs, hub.rs (new <= 220 LOC), openapi.rs}`
  - `cms/crates/opendash-server/src/routes/mcp_http/{mod.rs, dispatch.rs, tools_hub.rs (new <= 200 LOC)}` & `cms/crates/opendash-server/src/mcp/tools.rs`
- **S05 — Verification, M8 Contract & Documentation Sync:**
  - `cms/crates/opendash-server/tests/{ops.rs, ops/{hub_publisher.rs, hub_github_sync.rs (new <= 450 LOC)}}`
  - `cms/scripts/{run-tests.py, opendash_hub_publisher_e2e.py}`, `docs/contracts/M8_WRITER_INVENTORY.md`, `docs/designs/SITEMAP.md`, `docs/verification/`

---

### Slice S01: Bootstrap `opendashcms-website` Repo (`opendashcms-theme`, Plugin `opendash-hub` V4 & Local Site Runner)
- **Dependencies:** None
- **File Ownership:** `../opendashcms-website/{README.md, AGENTS.md, themes/opendashcms-theme/**, plugins/opendash-hub/**, site-content/**, scripts/**}` *(chỉ copy/khởi tạo sang repo mới, chưa xóa file ở `opendash-cms` cho đến Slice S02)*
- **Acceptance Criteria:**
  - Di chuyển đầy đủ `opendashcms-theme` + thêm các trường GitHub (`source_repo_url` giữ `link`, `repo_subpath`, `git_ref`, `release_zip_url` `url` không `max_chars`) và trường telemetry `private`/`admin` (`synced_source_key`, `failed_source_key`, `sync_status`, `last_sync_error`, `last_synced_at`); `opendash check theme themes/opendashcms-theme` đạt `ok: true`.
  - Xây dựng plugin `plugins/opendash-hub/` (`manifest_schema: 4`, `plugin.js`) dùng `od.http.request` + `admin_pages` + `editor_panels` `render_route_id` (tương thích Plugin ABI V1.1); `opendash check plugin plugins/opendash-hub` đạt `ok: true`.
  - Đưa `site-content/` + `scripts/dev_site.py` + `scripts/tests/` chạy local trên port `18890` (`./runtime/local-site/`) PASS.
- **Rollback:** Xóa/reset thư mục `../opendashcms-website`; không ảnh hưởng `opendash-cms`.

### Slice S02: Decouple `opendash-cms` Core khỏi `opendashcms-theme` & Code-Split Hub Admin UI
- **Dependencies:** Slice S01
- **File Ownership:** `cms/crates/opendash-core/src/hub/mod.rs`, `cms/crates/opendash-engine/src/{hub/mod.rs, operations.rs, storage/hub/state_and_counts.rs}`, `cms/crates/opendash-server/src/routes/{themes/{activate_revision.rs, options_and_import.rs, package_lifecycle.rs, delete.rs}, plugin/packages_and_lifecycle.rs, content.rs}`, `cms/admin/src/features/operations/AdminToolsOutlet.tsx`, `cms/scripts/{check-i18n-inventory.json, cms_i18n_package_checks.py, hub_test_fixture.py, run-tests.py, cloud_template_library_e2e.py, opendash_hub_publisher_e2e.py}`, `cms/crates/opendash-server/tests/{theme.rs, ops/{hub_publisher_support.rs, hub_publisher.rs}}`, các tài liệu cần bỏ link tương đối tới file di chuyển (`docs/designs/*.md`, `docs/research/2026-12-04-opendashcms-docs-content-plan.md`, `docs/verification/*.md`, `docs/architecture/CMS_ARCHITECTURE.md`, `cms/{README.md, fixtures/README.md, scripts/README.md}`), và xóa các file website `opendashcms-theme` / `opendashcms-site` trong `opendash-cms`
- **Acceptance Criteria:**
  - `is_hub_mode_enabled` kiểm tra `OPENDASH_HUB_MODE` > `portable.hub_mode` > **đủ 4 CPT trong `HUB_CPT_KEYS` có `provider_status = 'active' AND declaration_state = 'declared' AND owner_kind != 'user'`**; `/api/admin/hub/*`, `/api/v1/hub/*`, `POST /api/public/hub/github-webhook` và worker nền đều fail-closed `404`/tắt khi `!hub_mode`, `public_feed.rs` tiếp tục phục vụ theo `resolve_public_feed_root` (`OPENDASH_HUB_MODE=0` -> `404`), và cache `SiteCacheEpoch` làm mới tức thì khi đổi theme/plugin/CPT (`operations.rs <= 600` LOC).
  - Xóa sạch tài sản website cũ khỏi `opendash-cms`; `check-plans.py`, `check-standards.py`, `check-i18n.mjs --strict`, `run-tests.py --self-test`, `ops::hub_publisher` (dùng inline test fixture) và `AdminToolsOutlet.tsx` (`React.lazy` map `.default`) đều PASS.
- **Rollback:** `git revert` commit Slice S02 để khôi phục nguyên trạng tài sản website và hành vi cũ.

### Slice S03: SSRF-Safe GitHub Package/Template Sync Engine, Zero-Loop CAS Writeback & Webhook Route
- **Dependencies:** Slice S02
- **File Ownership:** `cms/crates/opendash-core/src/hub/mod.rs`, `cms/crates/opendash-engine/src/{config.rs, hooks/types/definitions.rs, secrets/, hub/{mod.rs, vault.rs, cloud_import.rs, github_sync.rs, worker.rs}, storage/{hub/{mod.rs, packages.rs, templates.rs, github.rs}, builder/read_and_preview/mutate_entry_builder.rs}}`, `cms/crates/opendash-server/src/routes/{hub/{mod.rs, webhook.rs}, entries/{crud.rs, composite_update.rs, lifecycle_and_translations/entry_metadata_patch.rs}, revisions/revisions_handlers.rs, api_v1/entries.rs, mcp_http/tools_content.rs}`, `cms/scripts/check-standards.py`
- **Acceptance Criteria:**
  - `notify_hub_sync_dirty()` phát đúng từ tất cả đường lưu entry/builder/revision/taxonomy/API v1/MCP trên cả 4 CPT Hub (cả draft lẫn published).
  - `POST /api/public/hub/github-webhook` xác minh `X-Hub-Signature-256` constant-time, rate-limited, khớp CPT và đánh thức sync an toàn.
  - `github_sync.rs` kiểm Pinned-DNS ở từng hop redirect (`<= 3`), chỉ gửi `OPENDASH_HUB_GITHUB_TOKEN` cho bài `published` thuộc `OPENDASH_HUB_GITHUB_ALLOWED_OWNERS` (không gửi qua CDN redirect), streaming `<= 96 MiB`, chống ZIP bomb (`<= 4096` entries, ratio `<= 100`, `<= 128 MiB`, symlink/traversal/case-collision), trích `repo_subpath`, kiểm định native (`stage_and_verify_package_zip` / `parse_and_stage_cloud_import_zip`), và writeback CAS (`expected_version`, `expected_source_key`, bảo toàn `published` status, ghi `failed_source_key` chống lặp mù, xóa marker khi manual upload).
- **Rollback:** `git revert` Slice S03; fallback về upload `.zip` thủ công.

### Slice S04: Automatic `UpdatesV1` Signing/Renewal Worker & REST v1 / MCP Hub Sync Tools
- **Dependencies:** Slice S03
- **File Ownership:** `cms/crates/opendash-engine/src/hub/{auto_sign.rs, updates_feed.rs, worker.rs}`, `cms/crates/opendash-server/src/routes/api_v1/{mod.rs, hub.rs, openapi.rs}`, `cms/crates/opendash-server/src/routes/mcp_http/{mod.rs, dispatch.rs, tools_hub.rs}`, `cms/crates/opendash-server/src/mcp/tools.rs`
- **Acceptance Criteria:**
  - `validate_external_signing_key_file` dùng `ensure_no_reparse_or_symlink` + ACL Unix `0o177` + Windows DACL (`secrets/`), từ chối bất kỳ đường dẫn nào nằm dưới `SitePaths`, và xác thực public key khớp `OFFICIAL_UPDATE_PUBKEYS[OPENDASH_HUB_SIGNING_KEY_ID]`.
  - Khi cấu hình key hợp lệ: khóa `AdmittedMutation` + `lock_hub()` gộp `prepare` + `sign` + xuất `CURRENT` + lưu `.updates-input-sha256` bên trong `releases/<gen_id>/`; bỏ qua sạch sẽ nếu chưa có `core_release`; tự kiểm tra gia hạn lúc startup + định kỳ `6h` với ngưỡng `min(HUB_EXPIRY_WARNING_SECS, lifetime / 3)`.
  - `GET /api/v1/hub/status`, `POST /api/v1/hub/sync` (đăng ký trong `openapi.rs`) và `hub_get_status` / `hub_sync_feeds` trên cả MCP HTTP & stdio fail-closed `404`/ẩn khi `!hub_mode`, chạy đủ khi `hub_mode == true`.
- **Rollback:** Gỡ biến env `OPENDASH_HUB_SIGNING_KEY_FILE` để tắt auto-sign ngay tức thì hoặc `git revert` Slice S04.

### Slice S05: End-to-End Verification Across Both Repos, M8 Inventory & Cutover Docs
- **Dependencies:** Slice S04
- **File Ownership:** `cms/crates/opendash-server/tests/{ops.rs, ops/{hub_publisher.rs, hub_github_sync.rs}}`, `cms/scripts/{run-tests.py, opendash_hub_publisher_e2e.py}`, `docs/contracts/M8_WRITER_INVENTORY.md`, `docs/designs/SITEMAP.md`, `docs/verification/`
- **Acceptance Criteria:**
  - `hub_github_sync.rs` chứng minh toàn bộ luồng end-to-end bằng loopback mock GitHub HTTP server (`#[cfg(debug_assertions)]`): sửa `git_ref` qua `PUT /api/v1/content-types/{type_key}/entries/{id}` → gọi `POST /api/v1/hub/sync` → kiểm tra vault `.zip`, CPT CAS writeback, `/updates/v1/index.json` + `.sig` (`auto_sign`), `/cloud-library/v1/index.json`, HMAC webhook, zero-loop idempotency, redirect/SSRF block, non-destructive error state.
  - Cập nhật `M8_WRITER_INVENTORY.md`, chạy PASS toàn bộ Tầng 1 trên `opendash-cms`, chạy PASS kiểm thử `opendashcms-website` trên port `18890`, và ghi biên bản nghiệm thu trong `docs/verification/`.
- **Rollback:** Giữ nguyên hệ thống `v0.2.1` đang chạy trên production cho tới khi Owner chốt merge.

### Slice S06: Monorepo Cloud Library Slug Slicing, Per-Cycle Archive Dedup Cache & Scoped Webhook Matching
- **Dependencies:** Slice S05 (merged at `c01404df2`)
- **File Ownership:** `cms/crates/opendash-engine/src/{config.rs, hub/{github_fetch.rs, cloud_import.rs, github_sync.rs, worker.rs}, storage/hub/github_events.rs}`, `cms/crates/opendash-server/src/routes/hub/webhook.rs`, `cms/crates/opendash-server/tests/ops/hub_github_sync.rs`, `cms/scripts/check-i18n-inventory.json`, và đồng bộ catalog thật (`110` templates, `12` themes, `2` plugins, `v0.2.1`) trên `OpenDash-CMS/opendashcms-website`
- **Acceptance Criteria:**
  - `github_fetch::extract_safe_inner_zip` hỗ trợ `cloud_template_slug`: khi thư mục `repo_subpath` là monorepo dùng chung `library/` (`items/<slug>.json` + `assets/*` + `previews/*` với `> 256` file), tự trích đúng 1 mẫu khớp `cand.slug` kèm đúng tài nguyên `assets[]` và ảnh `previews/<slug>*.{webp,png,jpg}` thay vì gom toàn bộ kho.
  - `cloud_import::parse_cloud_import_zip_for_slug` tìm đúng `items/<slug>.json`, đối chiếu `pkg.slug == slug`, và giữ nguyên fallback `tags`, `preview_url`, `mobile_preview_url` từ item JSON khi không có `item.json` tách rời.
  - `github_sync.rs` dùng `CycleArchiveCache` trong một vòng sync để chỉ tải 1 lần cho mọi bài CPT dùng chung `(archive_url, is_published)` và xóa sạch file tạm qua `Drop`; `OPENDASH_HUB_AUTO_SYNC=0|false|no|off` chỉ tắt auto-sync nền ở `worker::run_worker_cycle` (vẫn cho phép gọi trực tiếp `/api/v1/hub/sync` và MCP `hub_sync_feeds`).
  - `webhook.rs` & `github_events.rs` hỗ trợ `push refs/heads/<branch>` (chỉ xóa `synced_source_key`/`failed_source_key` của các bài có `git_ref == <branch>`) và ưu tiên khớp tag có tiền tố `<slug|package_id>-v` / `<slug|package_id>@` trên monorepo trước khi fallback về repo-wide tag.
- **Rollback:** `git revert` commit Slice S06.

---

### Verification Plan

1. **Tầng 0 (giữa các Slice `S01`–`S04`):**
   - `python3 cms/scripts/run-tests.py --check`
   - `npm --prefix cms/admin run typecheck` *(tại Slice S02)*
2. **Tầng 1 trên `opendash-cms` (sau khi hoàn tất S01–S06 & `git merge origin/main` 1 lần):**
   - `python3 cms/scripts/check-tier1-fast.py` *(gồm `check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `git diff --check`)*
   - `npm --prefix cms/admin run build`
   - `python3 cms/scripts/run-tests.py --changed` *(nhóm `ops`, `theme`, `builder`, `opendash-core`, `opendash-engine`)*
   - `python3 cms/scripts/opendash_hub_publisher_e2e.py`
3. **Kiểm chứng trên repo `opendashcms-website`:**
   - `opendash check theme themes/opendashcms-theme`
   - `opendash check plugin plugins/opendash-hub`
   - `python3 scripts/dev_site.py smoke` & `node scripts/tests/test_opendashcms_theme_browser.mjs` *(chạy local trên `127.0.0.1:18890`, `./runtime/local-site/`)*
