# Open-by-Default Theme Engine, Folder Themes, Structured Diagnostics & P0 DX Fixes (Phase 1)

- **Status:** Implemented
- **Author:** Orion / Elephant
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval 2026-11-28 ("duyệt phase 1")
- **Created:** 2026-11-28
- **Baseline SHA:** `4bd2427`
- **Related ADR:** [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)
- **Target Scope:** Phase 1 of the Open & AI-First CMS roadmap — P0 DX/production bugfixes, Open-by-Default Trusted Theme Engine, Folder-Based Themes & Auto-Watch SSE Reload, Structured `file:line:col` Diagnostics, Theme/Entry Context & Lifecycle Upgrades, and Admin Plugin Logs / Uninstall / Diagnostics UI
- **Migrations:** `1` (`0064_entry_author_and_override_scope.sql` — `ALTER TABLE content_entries ADD COLUMN author_user_id ...` + copy-and-rebuild `template_overrides` replacing global `UNIQUE(canonical_target_key)` with scoped `UNIQUE(canonical_target_key, base_theme_scope)`, `+0` net `sqlite_schema` objects, total remains `244/256`; đặt trước `0064` kế tiếp `0063`, Gói 2 dùng `0067`, Gói 4 dùng `0068`; `0065` và `0066` đã dùng cho Phase 2/3 trên [`SITEMAP.md`](SITEMAP.md))
- **New Dependencies:** `0` (zero new Rust crates or npm runtime packages)
- **Goldfish Review:** Round 1 & Round 2 Resolved (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`) — toàn bộ Blocker/Major về migration `0064`, `template_overrides` copy-on-write, Folder Themes lifecycle, `tojson`/`tojson_attr`, `srcdoc` CSP, `author_user_id` & `assets/**` auto-discover đã được chốt trên baseline `main@4bd2427`.

---

## Overview

Sau 63 migrations và các đợt hoàn thiện lõi (`Unified Field Engine`, `ACF Content Structure`, `OpenDash Studio Spec A1–A3`, `Gettext L10n`, `Unified JS Runtime`), một lượt quét toàn bộ mã nguồn `cms/` ngày 2026-11-28 cho thấy nền tảng lõi của OpenDash rất vững về dữ liệu nhưng **đang bị trói chặt theo tư duy Zero-Trust Sandbox đối với mã do chính Admin/Developer cài đặt**, đồng thời tồn tại 8 lỗi P0 ảnh hưởng trực tiếp tới khả năng vận hành và trải nghiệm lập trình (DX).

Theo [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md), chủ dự án đã chốt chuyển toàn hệ thống sang mô hình **Open-by-Default Trusted Extensions**, triển khai **Phase 1 trước**:

1. **Vá triệt để 8 lỗi P0 đang hỏng hoặc lệch hợp đồng:** Mở `font-src` & `connect-src` trên Public CSP, bổ sung `plugins/revisions/{digest}` vào Backup Snapshot & kiểm tra Restore, hoàn thiện nạp/đóng gói/durability `languages/*.{pot,po,mo}` cho Plugin & sửa lỗi `CatalogRegistry` Theme dùng `revision_id` thay `revision_digest`, gỡ bắn trùng `ContentAfterSave` trên Builder, sửa lỗi biên dịch `l10nTranslate` trong AssemblyScript SDK, sửa ví dụ `theme-js-starter/functions.js`, đồng bộ `opendash-plugin-sdk` (`MediaAsset`, `l10n_translate_batch`, `MockHost`) & `opendash.d.ts`, cập nhật `rust-seo-plugin/Cargo.lock` và [`PLUGIN_ABI.md`](../contracts/PLUGIN_ABI.md).
2. **Mở khóa Theme Engine theo chuẩn Open-by-Default (`TemplateTrustMode::Trusted`):**
   - MiniJinja đầy đủ cho Theme & Declarative Block (`UndefinedBehavior::Lenient`, `{% macro %}`, `{% call %}`, `{% include %}`, `{% extends %}`, `{% block %}`, `{% import %}` phân giải cô lập trong file map của theme; `od_part("key", { ... })` nhận tham số; thêm filter `tojson` escape an toàn cho cả `<script>` lẫn thuộc tính HTML nháy đơn/đôi, `split`, `slice`, `urlencode`, `striptags`, `safe`, `dictsort`, `groupby`, `sum`, `min`, `max`, `items`, `indent`, `wordcount` cùng `range`/`namespace`/`cycler`; nới trần DoS hợp lý).
   - Tự do HTML5/CSS/JS/Form/Embed chuẩn (`<style>`/`style=""`/`<script>` có nội suy có kiểm soát với auto-escape HTML giữ nguyên; `<form method="post">`, `<input>`, `<textarea>`, `<select>`, `<fieldset>`, `<iframe>`; tùy chọn `"core_tailwind": false` trong `theme.json`; CSS `url('./...')` tương đối theo đường dẫn file CSS & `data:image/*`/`data:font/*`; tự quét `assets/**` khi bỏ qua mảng `assets`; hỗ trợ `.ico`, `.webmanifest`, `.avif`, `.mp4`, `.webm`, `.json`, `.map`, `.ttf`, `.otf`, `.woff`; nâng trần dung lượng gói theme/CSS riêng không đụng giới hạn plugin).
   - Hệ thống **Custom Theme Icons** (`icons/*.svg`, tối đa 256 SVG được lọc geometry an toàn, tích hợp vào `od_icon()`, `BlockTemplateCache`, `FieldType::Icon` và Studio).
3. **Chẩn đoán lỗi chính xác `file:line:col`, Folder-Based Themes & Auto-Watch SSE Reload:**
   - Mọi lỗi `theme.json`, `block.json`, CSS, MiniJinja compile/render, `functions.js`, và Studio block đều trả cấu trúc `TemplateDiagnostic` (`{ file, line, column, code, message, hint, snippet }`); ở Dev Mode trang công khai trả HTTP `500` Error Overlay rõ ràng thay vì im lặng fallback về `CoreFallback`; Studio phân biệt rõ lỗi template (`422` JSON có `diagnostic`) và lỗi block (`200` với `BuilderDiagnostic` chi tiết).
   - Hỗ trợ **Folder-Based Themes** đặt trực tiếp tại `<site_root>/themes/<slug>/` (liệt kê, kích hoạt, phục vụ asset, backup/restore, `functions.js`, `l10n`, preview và xóa không cần nén ZIP), đồng bộ bộ kiểm tra Dev Mode 1:1 với ZIP, tự động sync DB khi khởi động, và watcher polling 500ms tích hợp `AdmittedMutation` + SSE `GET /api/dev/events` để tự động sync DB & reload trình duyệt khi sửa file trong Dev Mode.
4. **Hoàn thiện Ngữ cảnh Theme, Preview, Upgrade, Uninstall & Observability:**
   - Bổ sung `entry.author` và mở rộng `UNIQUE(canonical_target_key, base_theme_scope)` trên `template_overrides` qua migration `0064_entry_author_and_override_scope.sql` (`+0` đối tượng `sqlite_schema`, giữ nguyên `244/256`); bổ sung global `taxonomies` (lazy theo `PublicSurfaceInspection`) và `recent_posts_limit` (`1..=24`) trong `theme.json`.
   - Hỗ trợ **Pre-Activate Preview (`?preview_theme=...`)** cho Admin (bypass `ExtensionRenderCache`), nâng cấp schema Theme Options không bị kẹt `409` (`option_warnings`), và hỗ trợ `layout: "theme"` trên route HTML của extension.
   - Bổ sung **Plugin Logs API & UI** (`GET /api/admin/plugins/{id}/logs`), **Gỡ cài đặt Plugin & Xóa Theme/Revision (`DELETE`)** bảo toàn dữ liệu người dùng và sạch tham chiếu secret trước khi xóa file đĩa, **System Diagnostics & Cache Clear** (`GET /api/admin/system/diagnostics`, `POST /api/admin/system/cache-clear`), và hiển thị `schema.icon` trong `StudioBlockCatalog`.

### Thuật ngữ & Ký hiệu

- **`TemplateTrustMode::Trusted`:** Chế độ biên dịch/render cho mọi Theme V1 và Declarative Block do Admin cài (tôn trọng ngữ nghĩa mở của [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md) nhưng giữ `AutoEscape::Html` mặc định cho dữ liệu nội dung và trần tài nguyên chống DoS).
- **`TemplateDiagnostic`:** Cấu trúc chẩn đoán chuẩn hóa gồm `file`, `line`, `column`, `code`, `message`, `hint`, `snippet` dùng xuyên suốt CLI, API lỗi JSON, `BuilderDiagnostic`, Studio Preview và Dev Error Overlay.
- **Folder-Based Theme:** Theme nằm dạng thư mục giải nén trực tiếp tại `<site_root>/themes/<slug>/theme.json` (khác với `themes/revisions/<64-hex>/` của ZIP upload và `themes/archives/`).

---

## The Problem

Qua kiểm chứng trực tiếp mã nguồn tại commit `4bd2427`, các nhóm vấn đề sau đang cản trở developer và AI Agent:

1. **Các lỗi P0 gây hỏng tính năng ngay ở trạng thái mặc định:**
   - `routes/public.rs#L150-L166` phát CSP `default-src 'none'` **thiếu `font-src` và `connect-src`** → chặn toàn bộ font `.woff2` tự host của theme và chặn mọi lời gọi `fetch()` same-origin tới `/api/public/p/...` hoặc `/api/public/search`.
   - `backup_worker/service/snapshot_exec.rs#L163-L230` sao lưu `themes/revisions/` nhưng **bỏ quên `plugins/revisions/`** dù `restore.rs#L102` đã có nhánh `PluginPackageFile` → sau restore mọi plugin lỗi `409 corrupt_revision`.
   - `plugin/package.rs#L252-L270` và `dev_mode/service.rs#L448-L512` bỏ rơi `languages/*.{pot,po,mo}` của plugin trong nhánh `_ => {}`; còn `l10n/registry.rs#L256-L284` dùng `sel.revision_id` (`"rev-<digest>"`) thay cho `revision_digest` khi tạo đường dẫn `themes/revisions/<rev>/languages` và truyền `BTreeMap::new()` cho `dev_overlays`.
   - `routes/builder.rs#L361-L371` và `mutate_entry_builder.rs#L248` cùng phát `ContentAfterSave` khiến hook bắn 2 lần khi lưu Builder; `cms/sdk/as/opendash.ts#L605` gọi hàm không tồn tại `callHost`; `theme-js-starter/functions.js#L25-L33` đọc sai `payload.entry.title` và trả `{ ext: {...} }` lồng 2 lớp; `opendash-plugin-sdk` thiếu 8 field trên `MediaAsset` và `ContentSaveInput.status` bị server lờ đi; `rust-seo-plugin/Cargo.lock` và `PLUGIN_ABI.md` bị lệch bản.
2. **Theme Engine đóng quá mức & thiếu công cụ phát triển tự nhiên:**
   - CSS `opendash-tailwind.css` bị đóng băng lúc biên dịch CMS (`build-public-tailwind.mjs`) và ép chèn vào mọi trang qua `document_compose.rs#L388`, không thể opt-out; `validate_safe_css` cấm mọi `url('./...')` tương đối và `data:image/svg+xml`.
   - MiniJinja khóa `UndefinedBehavior::Strict`, cấm `macro`/`include`/`extends`/`import`/`tojson`, `od_part()` không nhận tham số, `<form>` cấm `method="post"`, `<style>`/`style=""`/`<script>` cấm nội suy biến, `BuilderPreviewFrame.tsx#L223` xóa sạch mọi `<script>`, `od_icon()` đóng cứng 48 icon.
   - Mọi lỗi schema/C-SEC/MiniJinja/block preview vứt bỏ `file:line:col`, ép theme tạo file ZIP hoặc gọi thủ công `--dev-theme` + `POST /api/admin/dev/sync` không có auto-reload.
3. **Thiếu vòng đời và quan sát tối thiểu trong Admin:**
   - Bảng `plugin_logs` đã lưu log nhưng không có API/UI xem log cho plugin; không có endpoint/UI gỡ plugin (`delete_plugin_owned_rows_in_tx` đang `#[allow(dead_code)]`) hay xóa theme/revision; không có preview theme trước khi kích hoạt; `check_theme_options_compatibility` khóa cứng `409` khi nâng cấp theme; `template_overrides` khóa `UNIQUE(canonical_target_key)` nên không thể cô lập override theo từng theme; và `SystemStatus` ẩn `dev_mode`/`safe_mode`/cache controls.

---

## Goals

1. **Vá dứt điểm toàn bộ 8 lỗi P0 (nhóm A1–A8)** có test tự động hồi quy cho từng lỗi.
2. **Mở khóa Theme Engine theo [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md):** hỗ trợ đầy đủ MiniJinja chuẩn (an toàn đường dẫn trong file map của theme), CSS/HTML/JS/Form tự nhiên, opt-out Core Tailwind (`core_tailwind: false`), CSS `url('./...')` & `data:`, tự quét `assets/**`, Custom SVG Icons (`icons/*.svg`), và Public CSP thân thiện với web hiện đại nhưng vẫn giữ bảo vệ an toàn mặc định.
3. **Nâng trải nghiệm lặp nhanh lên mức tức thì:** chạy trực tiếp **Folder-Based Themes** tại `<site_root>/themes/<slug>/` đồng bộ xuyên suốt asset/cache/backup/restore/`functions.js`/l10n, lỗi luôn chỉ rõ **`file:line:col` + ngữ cảnh**, Dev Mode tự đồng bộ khi khởi động và tự watch/SSE reload trình duyệt khi sửa file mà **không thêm crate ngoài**.
4. **Hoàn thiện Ngữ cảnh & Vòng đời quản trị:** thêm `entry.author` và mở rộng `template_overrides` đa theme (`0064_entry_author_and_override_scope.sql`, `+0` đối tượng `sqlite_schema`), global `taxonomies`, `recent_posts_limit` (`1..=24`), `?preview_theme=...`, nâng cấp option không gãy `409`, `layout: "theme"` cho route HTML của extension, Plugin Logs UI, `DELETE` plugin/theme/revision an toàn giữ nguyên dữ liệu người dùng, Admin System Diagnostics + Clear Cache, và hiển thị `schema.icon` trong Studio Catalog.
5. **Giữ vững ranh giới lõi:** `opendash-core` thuần Rust, 100% SQL trong `storage/`, mọi mutator mới qua `AdmittedMutation` + CSRF + RBAC, mọi file mã nguồn mới/sửa tuân thủ giới hạn `<= 600` LOC (`loc-baseline.json`), `0` dependency ngoài mới.

## Non-Goals

- Không triển khai các hạng mục thuộc **Phase 2** (Admin API Token Bearer, `blueprint.json` + `site_blueprint_apply`, Built-in MCP Server `opendash mcp`, JSON Schemas, `opendash docs --ai`, Design Tokens).
- Không triển khai các hạng mục thuộc **Phase 3** (Folder-based `plugins/<slug>/`, Plugin static `assets/**`, Warm Worker Pool, `async`/`await` + `import` + `od.crypto` trong Boa JS, gỡ `ERR_MIXED_WRITE_SCOPE` / multi-write batch, Cron, persistent SQLite job queue, Full REST methods/headers, Dashboard Widgets / Custom Admin JS bundles).
- Không triển khai các hạng mục thuộc **Phase 4** (CLI `--help`/`new`/`pack`/`logs --follow`, JS offline test harness, xuất bản crate/npm SDK).
- Không nới lỏng bộ lọc `sanitize_richtext` cho nội dung Editor/khách truy cập hay bỏ xác thực/CSRF/RBAC/Media ACL.

---

## Open Questions

Không còn câu hỏi mở — Chủ dự án đã chốt mô hình **Open-by-Default Trusted Extensions** và ưu tiên **Phase 1 trước** vào ngày 2026-11-28.

---

## Critical User Journeys (CUJs)

### CUJ 1: Theme Developer xây Theme mở bằng Thư mục + Tự động Reload + Full CSS/MiniJinja/Icons
- **Given:** Developer đặt thư mục `themes/agency-clean/` chứa `theme.json` (`"core_tailwind": false`, không cần liệt kê mảng `assets`), `assets/style.css` (dùng `url('./fonts/inter.woff2')` và `data:image/svg+xml,...`), `icons/brand-star.svg`, `partials/card.html`, `single.html` (dùng `{% macro %}`, `{% include %}`, `od_part("card", post=p)`, `{{ data | tojson }}`, `od_icon("brand-star")`, `entry.author.username`, `<form method="post">`), và `functions.js`.
- **When:** Developer mở `Themes` trong Admin, thấy `agency-clean` có nhãn `Folder` (`source_kind: "folder"`), bấm `Preview` (`/?preview_theme=folder:agency-clean`) rồi `Activate`, sau đó chạy server với `--dev-theme` (hoặc `--dev` với thư mục `themes/agency-clean/`) và sửa `assets/style.css` + `single.html`.
- **Then:** Font `.woff2`, ảnh `data:`, `fetch('/api/public/p/...')` tải sạch không bị CSP chặn (`font-src`, `connect-src`); CSS core Tailwind không ép chèn khi `"core_tailwind": false`; watcher 500ms (qua `AdmittedMutation`) phát hiện thay đổi, tự chạy `sync_dev_theme_in_db`, bump `SiteCacheEpoch` và đẩy sự kiện qua SSE `GET /api/dev/events` để trình duyệt tự reload tức thì; bài viết hiện đúng `entry.author` và `taxonomies` từ context.

### CUJ 2: Developer và Studio User gặp lỗi trong Template, `theme.json`, hoặc Custom Block `render.html`
- **Given:** Developer gõ nhầm dấu phẩy trong `theme.json`, dùng filter sai hoặc quên đóng `{% if %}` trong `single.html`, hoặc viết lỗi biến trong `blocks/pricing/render.html`.
- **When:** Developer chạy `--check-theme`, upload ZIP, mở trang công khai trong Dev Mode (`--dev` / `--dev-theme`), hoặc mở Studio Preview.
- **Then:** Server/CLI trả về `TemplateDiagnostic` có `file`, `line`, `column`, `message`, `hint` và `snippet` trích đoạn dòng lỗi. Trong Dev Mode, trang công khai trả HTTP `500` kèm màn hình **Dev Error Overlay** chỉ rõ vị trí lỗi (không âm thầm rơi về `CoreFallback`, không lộ snippet cho khách lạ ở chế độ production). Trong Studio, lỗi template trả `422` JSON hiển thị diagnostic chi tiết, còn lỗi block AST hiển thị diagnostic chi tiết ngay trong `BuilderEditorCore.tsx` thay vì `plugin_block_render_error` rỗng.

### CUJ 3: Nâng cấp Theme an toàn, Cô lập Studio Overrides & Gỡ cài đặt Theme/Plugin
- **Given:** Site đang kích hoạt `theme-a` (có `template_overrides` chỉnh riêng cho `header` và một số giá trị `theme_option_values`), đồng thời cài đặt `theme-b` (bản nháp cũ) và `plugin-x` (đã tạo CPT/entries và lưu `plugin_kv`, `plugin_logs`, `secret_ref`).
- **When:**
  1. Admin nâng cấp `theme-a` lên bản mới có thu hẹp lựa chọn của một Theme Option.
  2. Admin chuyển sang kích hoạt `theme-b` và chỉnh sửa lại `part:header` trong Studio.
  3. Admin xóa bản revision cũ của `theme-a` (`DELETE /api/admin/themes/revisions/{revision_id}`) và tắt rồi gỡ cài đặt `plugin-x` (`DELETE /api/admin/plugins/plugin-x`).
- **Then:**
  1. Kích hoạt bản nâng cấp của `theme-a` thành công (không chặn `409 Conflict`), trả kèm `option_warnings` cảnh báo option cũ rơi về default và giữ nguyên giá trị thô trong DB.
  2. Khi đang bật `theme-b`, `template_overrides` của `theme-a` giữ nguyên trong DB (`base_theme_scope = 'theme-a'`) và không ghi đè hoặc xung đột `UNIQUE` khi `theme-b` tạo override riêng cho `part:header`; bật lại `theme-a` thấy nguyên giao diện `theme-a` đã chỉnh.
  3. Xóa revision/theme thành công (bị chặn `409` nếu đang active, là `opendash-starter`, hoặc đang gắn `--dev-theme`); gỡ `plugin-x` xóa sạch `plugins`, `plugin_revisions`, `plugin_kv`, `plugin_logs`, `plugin_entry_projections`, `theme_option_*` (`owner_kind = 'plugin'`), `plugins/revisions/`, `secrets/plugins/<id>` nhưng **giữ nguyên 100% `content_entries`, CPT/taxonomy/field_group/block declarations (trạng thái `Withdrawn`/`ProviderInactive`), media và `site_menus`**, và `create_backup` vẫn chạy thành công.

### CUJ 4: Plugin Developer kiểm tra Logs, Dịch thuật `.po/.mo`, Khôi phục Backup & System Diagnostics
- **Given:** Site có `plugin-seo` (kèm `languages/plugin-seo-vi.po` và `manifest.json`) đang chạy hooks và ghi `od.log.info/error`.
- **When:** Admin tạo Backup Snapshot và Restore sang một thư mục site mới; sau đó mở `Plugins -> Logs`, `Tools -> System Status` và chạy hook/filter.
- **Then:** Bản sao lưu chứa đầy đủ `plugins/revisions/{digest}/*` (`BackupFileKind::PluginPackageFile`), restore xác minh `.complete` và chạy mọi plugin bình thường (`0` lỗi `corrupt_revision`); bản dịch plugin hoạt động từ `CatalogRegistry`; `GET /api/admin/plugins/{id}/logs` hiển thị đầy đủ lịch sử thực thi; `System Status` hiển thị trạng thái `dev_mode`, `safe_mode`, danh sách hook/filter đang đăng ký, asset enqueue của theme và nút `Clear Render Cache` (`POST /api/admin/system/cache-clear`).

---

## Technical Plan (Architecture)

### A. Trust Boundary & Public CSP (`routes/public.rs`, `opendash-core/src/backup.rs`)

1. **Cấu trúc Header CSP Mặc định trên Public Routes (`cms/crates/opendash-server/src/routes/public.rs#L150-L185`):**
   - Bổ sung struct `PublicCspPolicy` giữ các origin tùy chọn từ `PortableRuntimeConfigV1`. Xây dựng chuỗi CSP mặc định:
     ```text
     default-src 'self';
     img-src 'self' data: https:;
     media-src 'self' https:;
     font-src 'self' data: https:;
     style-src 'self' 'unsafe-inline'{extra_style_origins};
     script-src 'self' 'unsafe-inline'{extra_script_origins};
     connect-src 'self';
     frame-src 'self'{extra_frame_origins};
     object-src 'none';
     base-uri 'none';
     form-action { 'self' | 'none' };
     frame-ancestors 'none'
     ```
   - **An toàn mặc định & tương thích test:** Giữ `base-uri 'none'`, mặc định `style-src 'self' 'unsafe-inline'` và `frame-src 'self'`, đồng thời giữ logic `form-action 'none'` khi trang **không** có `<form>` và `form-action 'self'` khi trang có `<form>` (`contains_html_form_tag(&html)`). Như vậy các font `.woff2` (`font-src 'self' data: https:`) và `fetch('/api/public/...')` (`connect-src 'self'`) hoạt động ngay mà không mở `https:` bừa bãi cho script/style/iframe ngoài ý muốn và giữ xanh `interactive_blocks_test.rs#L502` / `public_site_search_routes.rs`.
   - **Origin ngoài cấu hình qua `config/site.json`:** Thêm 3 trường tùy chọn trên `PortableRuntimeConfigV1` (`cms/crates/opendash-core/src/backup.rs#L17-L61`, `#[serde(default, skip_serializing_if = "Vec::is_empty")]`): `csp_extra_script_origins: Vec<String>`, `csp_extra_style_origins: Vec<String>`, `csp_extra_frame_origins: Vec<String>` (tối đa 16 origin mỗi loại, `validate()` bắt buộc `https://host[:port]` sạch, cấm `*`, `unsafe-eval`, `;`, khoảng trắng).
   - **Truyền Policy qua Router/AppState:** Giữ hàm `rendered_layout_with_form_csp(html, allow_form_self)` dùng `PublicCspPolicy::default()` cho các caller/unit test nội bộ, đồng thời bổ sung `rendered_layout_with_csp_policy(html, allow_form_self, policy)` nhận `PublicCspPolicy` từ `AppState` / `PublicRenderServices` tại các handler `public_content/*`, `routes/extensions/handlers.rs`, và `override_if_match.rs`.

### B. Nhóm Vá Lỗi P0 (`A1–A8`)

1. **Backup & Restore `plugins/revisions/{digest}` (`storage/backup.rs`, `snapshot_exec.rs`, `storage/restore.rs`):**
   - Trong `BackupInventory` (`cms/crates/opendash-server/src/storage/backup.rs#L30-L36`), bổ sung `pub plugin_revisions: Vec<BackupPluginRevisionItem>` truy vấn từ `SELECT DISTINCT r.revision_digest FROM plugin_revisions r JOIN plugins p ON p.id = r.plugin_id WHERE r.revision_digest IS NOT NULL AND length(r.revision_digest) = 64 ORDER BY r.revision_digest ASC` (chống trùng `revision_digest` gây lỗi `validate_manifest_v1` thứ tự khóa, và bỏ qua plugin dev-only `active_revision_id IS NULL` chưa có revision trên đĩa).
   - Trong `snapshot_exec.rs#L183`, thêm vòng lặp thu thập `paths.plugins_dir().join("revisions").join(&rev.revision_digest)` phát ra `BackupFileKind::PluginPackageFile` với `logical_key = format!("plugins/revisions/{}/...", rev.revision_digest)` (khớp `restore.rs#L102` và `opendash-core/src/backup.rs#L319`).
   - Trong `storage/restore.rs#L419-L435` (`verify_restored_db_references`), bổ sung bước kiểm tra `plugins/revisions/<digest>/.complete` cho mọi hàng `plugin_revisions` (khớp đối xứng với `theme_revisions`).
2. **Plugin `languages/*.{pot,po,mo}` & Sửa lỗi `CatalogRegistry` Theme (`plugin/package_l10n.rs`, `install_plugin_revision.rs`, `storage/plugin/write.rs`, `dev_mode/service.rs`, `l10n/registry.rs`):**
   - Tách helper `cms/crates/opendash-server/src/plugin/package_l10n.rs` (giữ `plugin/package.rs <= 600` LOC): thu thập và validate `languages/*.{pot,po,mo}` (tối đa `32` tệp, `<= 256 KiB`/tệp, chạy `parse_po`/`parse_mo` fail-closed).
   - Bổ sung `pub l10n_files: BTreeMap<String, Vec<u8>>` vào `PluginPackage` (`plugin/package.rs`), `DevPluginSnapshot` và `DevThemeSnapshot` (`dev_mode/types.rs`); khi tệp trên đĩa là `.po` mà chưa có `.mo` tương ứng thì biên dịch sẵn sang `.mo` qua `opendash_core::l10n::compile_po_to_mo` vào `l10n_files` để khớp chuẩn `parse_mo` của `CatalogRegistry::reload_from_site_paths` (`l10n/registry.rs#L172-L189`).
   - Cập nhật đồng bộ cả `compute_plugin_revision_digest_*` (`install_plugin_revision.rs`), `stage_and_publish_plugin_revision_with_blocks` (ghi tệp `languages/*`), **VÀ** `verify_plugin_revision_durability` (`storage/plugin/write.rs#L146-L219` đọc và băm đối chiếu `languages/*`; giữ nguyên công thức cũ khi `l10n_files` rỗng để không đổi digest các plugin không có `languages/`).
   - Sửa `CatalogRegistry::reload_site_with_active_packages` (`cms/crates/opendash-server/src/l10n/registry.rs#L250-L285`):
     - Truy vấn bản ghi active theme kèm `revision_digest` và `provenance_json`, dùng helper `resolve_theme_revision_dir` (hỗ trợ cả `themes/revisions/<64-hex>/languages` của ZIP lẫn `themes/<slug>/languages` của Folder Theme).
     - Lấy raw `.mo` bytes từ active `DevOverlayConfig` (`dev_theme.l10n_files` & `dev_plugins[i].l10n_files`) truyền vào tham số thứ 3 `dev_overlays` của `self.reload_site_defaults(...)`.
3. **Khử trùng lặp `ContentAfterSave` trên Builder (`mutate_entry_builder.rs`, `mutations_and_save.rs`, `routes/builder.rs`):**
   - Trong `save_entry_builder` và `reset_entry_builder` (`cms/crates/opendash-server/src/storage/builder/read_and_preview/mutate_entry_builder.rs#L248`), bỏ lời gọi `hooks.dispatch_content_after_save_for_actor(...)` đồng bộ để chỉ phát 1 lần async sau commit qua `HookDispatcher::enqueue_async`.
   - Bổ sung `pub locale: String` vào `EntryBuilderOpen` (`storage/builder/mutations_and_save.rs`, được `save_entry_builder` / `reset_entry_builder` trả về) để `enqueue_entry_builder_after_save` (`cms/crates/opendash-server/src/routes/builder.rs#L320-L343`) truyền đúng `locale: Some(opened.locale.clone())` và `"locale": &opened.locale` trong payload.
4. **Sửa SDK, Examples & Tài liệu (`sdk/as/opendash.ts`, `opendash-plugin-sdk`, `sdk/js/opendash.d.ts`, `theme-js-starter`, `rust-seo-plugin`, `PLUGIN_ABI.md`):**
   - `cms/sdk/as/opendash.ts#L599-L611`: sửa `l10nTranslate` gọi `hostCall(stringifyValue(reqObj))` + `extractDataObj`, bổ sung tham số tùy chọn `msgidPlural`, `count`, `locale` và thêm `l10nTranslateBatch`; thêm coverage vào `cms/sdk/as/test_harness.ts` & `cms/sdk/as/test_sdk_v11.mjs`.
   - `cms/examples/themes/theme-js-starter/functions.js#L25-L33`: sửa handler `filter:entry/view` đọc `payload.title` (root của `EntryProjectionSource.payload`) và trả `{ word_count }` phẳng (vào `entry.theme_ext.word_count`), cập nhật `single.html` hiển thị `entry.theme_ext.word_count`, thêm `README.md` và test E2E thực thi handler trong `theme_functions_dev_e2e.rs`.
   - `cms/crates/opendash-plugin-sdk/src/{types.rs,host.rs,mock.rs}`: bổ sung đủ 8 field trên `MediaAsset` (`kind`, `version`, `generation`, `content_sha256`, `thumbnail_url`, `variants`, `webp_srcset`, `fallback_srcset`); đánh dấu `#[deprecated(note = "Ignored by server in Phase 1")]` trên `ContentSaveInput.status` để giữ source compatibility và sửa `MockHost` bỏ qua `status` + trả `{"ok": true}` (khớp `policy.rs#L281,L324`); thêm `l10n_translate_batch` + `msgid_plural`/`count`/`locale` vào `host.rs`.
   - `cms/crates/opendash-server/src/plugin/js_runtime/bootstrap_js.rs#L173-L193` & `cms/sdk/js/opendash.d.ts`: bổ sung `_nx`, `batch`, `locale` cho `od.i18n`; đồng bộ kiểu overload `od.content.list(typeKey, opts?)`, `operation: "trash"` trên `od.content.delete`, bỏ `description`/`sort_order` không tồn tại trên `OdTaxonomyTerm`.
   - Cập nhật `cms/examples/plugins/rust-seo-plugin/Cargo.lock` khớp `opendash-plugin-sdk = "0.1.1"`, sửa đường dẫn tài liệu trong `cms/examples/{plugins/sample-plugin,themes/sample-theme}/README.md`, và đồng bộ [`docs/contracts/PLUGIN_ABI.md`](../contracts/PLUGIN_ABI.md) (`21 Host Ops`, payload chuẩn `content_delete`, đường dẫn module thật).

### C. Open-by-Default Trusted Theme Engine (`opendash-core/src/theme/`, `template_sec/`, `theme/`)

1. **`TemplateTrustMode` (`Trusted` vs `Untrusted`):**
   - Định nghĩa `pub enum TemplateTrustMode { Trusted, Untrusted }` trong `cms/crates/opendash-server/src/template_sec/mod.rs`.
   - **Mọi Theme V1 (`ThemePackage`, `DevOverlay`, `Folder`, `ThemeCompositionCache`) và Declarative Block (`block.json` + `render.html`)** dùng `TemplateTrustMode::Trusted`. Mọi API kiểm tra nội dung chưa tin cậy (`sanitize_richtext`, helper test `Untrusted`) giữ nguyên kiểm duyệt nghiêm ngặt.
2. **Full MiniJinja Engine + Đồ thị `extends`/`include`/`import`/`macro` an toàn (`template_sec/policy/{environment.rs,trusted_env.rs,composition_cache.rs}`):**
   - Đóng gói phần cấu hình & filters mới vào module riêng `template_sec/policy/trusted_env.rs` (giữ `environment.rs <= 600` LOC).
   - `Environment` cho `Trusted` dùng `UndefinedBehavior::Lenient` và giữ nguyên `AutoEscape::Html` mặc định để tự động escape biến nội dung (`entry.title`, `field.*`, `search.query`).
   - Bổ sung bộ filters chuẩn:
     - `tojson`: dùng `serde_json` và escape **duy nhất các ký tự nguy hiểm trong `<script>` và thuộc tính nháy đơn** (`<` → `\u003c`, `>` → `\u003e`, `&` → `\u0026`, `'` → `\u0027`, `/` sau `<` → `\/`; **tuyệt đối không thay dấu `"` cấu trúc của JSON**) rồi bọc `Value::from_safe_string(...)`. Nhờ đó `{{ entry | tojson }}` hợp lệ trong `<script>const d = {{ entry | tojson }};</script>` lẫn `data-props='{{ entry | tojson }}'`.
     - `tojson_attr`: cùng serialization trên nhưng **không** bọc `SafeString`, để `AutoEscape::Html` tự escape `"` → `&quot;` cho thuộc tính nháy kép `data-props="{{ entry | tojson_attr }}"`.
     - Các filter `split`, `slice`, `urlencode`, `striptags`, `safe` (chỉ có trong `Trusted` cho HTML do theme tự tạo), `dictsort`, `groupby`, `sum`, `min`, `max`, `items`, `indent`, `wordcount` cùng functions `range`, `namespace`, `cycler`.
   - **In-memory `Loader` cho `{% macro %}`, `{% call %}`, `{% include %}`, `{% extends %}`, `{% block %}`, `{% import %}` và `od_part()`:**
     - `ThemePackage` & `DevThemeSnapshot` thu thập thêm mọi tệp `.html` hợp lệ nằm trong theme (bao gồm `partials/**/*.html`, `layouts/**/*.html`, `macros/**/*.html`, `template-part/**/*.html`, và root `*.html` hợp lệ; vẫn chặn symlink/hidden/ngoài theme và giữ phân biệt với `assets/` & `blocks/`).
     - Tại thời điểm biên dịch trong `ThemeCompositionCache`, toàn bộ tệp `.html` của theme được nạp vào in-memory `env.set_loader(...)` (tuyệt đối không đụng OS filesystem).
     - **Kiểm tra đồ thị & thu thập `PublicSurfaceInspection`:** Quét AST trên toàn bộ tập file `.html` của theme để tổng hợp `PublicSurfaceInspection` (`uses_recent_posts`, `uses_related_entries`, `uses_adjacent_entries`, `uses_taxonomies`, `menus`) theo tập template khả kiến (hoặc hợp đồ thị `extends`/`include`/`import`/`od_part` bắt đầu từ `root_name`) — đảm bảo `{% extends %}` / `{% include %}` / `{% macro %}` / `od_part()` luôn được cấp đủ dữ liệu `recent_posts`, `taxonomies`, `menus`!
     - `od_content()` và `od_part(key, ...kwargs)` chạy qua function có `RenderBudget` (giới hạn `depth <= 8`, `expansions <= 128`); với `CsecContentKind::Entry`, kiểm tra sau khi render rằng nonce `OD_CONTENT_*` xuất hiện đúng 1 lần trong HTML (hoạt động trơn tru kể cả khi `od_content()` nằm trong parent `{% extends %}` hoặc `{% macro %}`).
   - **Chặn crash Substitution Nonce & Giới hạn DoS:**
     - Tại hàm đăng ký runtime của `od_icon`, `od_image`, `od_hook`, `RichText`: đảm bảo nonce chỉ giải phóng an toàn trong `HtmlScanState::Body` (nếu một tác giả lỡ gọi `od_icon()` bên trong `<script>`/`<style>`/thuộc tính, trả về `TemplateDiagnostic` rõ ràng thay vì panic/500 mù).
     - Nâng trần DoS: `TEMPLATE_FUEL_LIMIT = 200_000`, `MAX_BLOCK_FUEL_PER_NODE = 20_000` (`5_000` trong `loop_item`), `TEMPLATE_RECURSION_LIMIT = 64`, `MAX_RENDERED_HTML_BYTES = 2 * 1024 * 1024`, `MAX_UNIQUE_ICONS_PER_REQUEST = 256`, `MAX_IMAGES_PER_REQUEST = 512`, `MAX_HOOKS_PER_REQUEST = 64`.
3. **HTML/CSS/Form/Image tự do trong `Trusted` & Ranh giới Ngữ cảnh JS/CSS (`template_sec/css.rs`, `composition/`, `document/`, `BuilderPreviewFrame.tsx`):**
   - Trong `TemplateTrustMode::Trusted`:
     - Cho phép `<style>`, `style="..."`, `<script>`, `<form method="post|get">`, `<input>`, `<textarea>`, `<select>`, `<option>`, `<optgroup>`, `<fieldset>`, `<iframe>`, `<noscript>`, `<template>`, `<svg>`, `<math>`. Vẫn chặn `<base>`, `<xmp>`, `<plaintext>`, `<applet>`, `<frameset>`.
     - Cho phép biểu thức trong `<style>`, `style="..."`, và `<script>`; lưu ý dưới `AutoEscape::Html` toàn cục, biến chuỗi/object trong `<script>` dùng `{{ val | tojson }}` (còn số/boolean đi qua trực tiếp không bị escape thành `&quot;`). Cho phép `<style>` trong `blocks/*/render.html` và `<svg>`/`od_icon()`/`od_hook()` trong `loop_item`.
     - Cho phép `od_image()` nhận biểu thức động cho `class`, `loading`, `decoding`, `fetchpriority`, `sizes` (escape attribute an toàn).
   - **`validate_safe_css(css: &str, css_rel_path: Option<&str>)` (`template_sec/css.rs#L4-L38`):**
     - Nâng cấp parser đọc `url(...)` tôn trọng dấu nháy `"..."` / `'...'` để không gãy khi gặp `)` bên trong `data:image/svg+xml;utf8,<svg ...>`.
     - Khi `css_rel_path` là `Some("assets/css/app.css")` (tệp CSS trong gói theme): cho phép đường dẫn tương đối `./...` và `../...` sau khi chuẩn hóa lexical path và xác nhận không thoát ra ngoài gốc theme; cho phép `/theme/...`, `/media/...`, `https://...`, `data:image/*`, `data:font/*`; chặn `</style`, `javascript:`, `vbscript:`, `expression(`.
     - Khi `css_rel_path` là `None` (inline `<style>` hoặc `style=""` trên HTML): chặn `url(./...)`/`url(../...)` tương đối (vì sẽ resolve sai theo URL trang hiện tại thay vì `/theme/<rev>/`), giữ cho phép `/theme/...`, `/media/...`, `https://...`, `data:image/*`, `data:font/*`.
   - **An toàn `<script>` trong Studio Preview (`cms/admin/src/builder/{BuilderPreviewFrame.tsx,previewScriptBridge.ts}`, `test-studio-ux.mjs`, `RenderedLayout`):**
     - Tách logic preview script bridge sang `previewScriptBridge.ts` (giữ `BuilderPreviewFrame.tsx <= 600` LOC) và cập nhật `cms/admin/scripts/test-studio-ux.mjs` đọc/kiểm chứng `BRIDGE_SCRIPT` từ `previewScriptBridge.ts` + thêm script `"test:studio-ux"` vào `cms/admin/package.json`.
     - Thay vì xóa trắng mọi `<script>` của block/theme, giữ `sandbox="allow-scripts"` **không** `allow-same-origin` (nên `srcdoc` có opaque `null` origin và `'self'` không khớp):
       1. Loại bỏ `<meta name="od-studio-nonce">` khỏi DOM và truyền `bridgeNonce` riêng vào scope IIFE đóng của `BRIDGE_SCRIPT` (block script không thể đọc hay giả mạo `postMessage` điều khiển Studio!).
       2. Thu thập các `<script>` đã server-render (bao gồm bổ sung `pub preview_enqueued_scripts: Vec<String>` trên `RenderedLayout` ở `page/cache_types/types.rs#L24` thông qua `preview_studio_assets` tách từ `preview_studio_with_cache_and_locale.rs`), chuyển đổi `src="/..."` tương đối sang `${resolvedOrigin}/...`, tính SHA-256 hash cho script inline (qua `crypto.subtle.digest`) và gắn đúng danh sách origin/prefix `${resolvedOrigin}/theme/` + `${resolvedOrigin}/assets/opendash-blocks.js` cùng `'sha256-...'` vào `script-src` của `srcdoc` CSP.
4. **Mở rộng `ThemeManifest`, Auto-Discover `assets/**` & Custom SVG Icons (`opendash-core/src/theme/`, `icons.rs`, `field_schema/`, `theme/`, `theme/resolver.rs`):**
   - Trong `ThemeManifest` (`opendash-core/src/theme/declarations.rs#L298-L340`, giữ `#[serde(deny_unknown_fields)]` để bắt lỗi gõ sai tên field kèm số dòng):
     - Thêm các trường chuẩn: `description: Option<String>`, `author: Option<Value>`, `homepage: Option<String>`, `license: Option<String>`, `tags: Vec<String>`, `screenshot: Option<String>`, `#[serde(default = "default_true")] core_tailwind: bool`, `recent_posts_limit: Option<usize>` (`ThemeManifest::validate()` bắt buộc nếu có thì trong `1..=24`).
     - Khi `core_tailwind == false`, `document_compose.rs#L388` **không** chèn `/assets/opendash-tailwind.css`.
     - **Auto-discover `assets/**` nhất quán từ cài đặt tới runtime & policy:** Bổ sung `pub effective_assets: Vec<String>` vào `ActiveTheme` (`storage/theme/types.rs#L263-L271`) và `ThemeUrlPolicy` (`storage/settings/theme_options/schema.rs#L184-L200`, đồng thời `theme_url_scopes.rs` trong `Trusted` cho phép `valid_theme_asset_path`). Khi `manifest.assets.is_empty()`, `validate_theme_files`, `read_dev_theme_package`, `load_active_theme_in_conn` (`activate_revision.rs#L431`), `capture_active_theme_in_conn`, và `read_dev_theme_asset_from_root` (`dev_mode/service.rs#L432`) cùng thu thập mọi tệp `assets/**` hợp lệ từ `file_digests` hoặc đĩa để điền vào `effective_assets` / `theme_url_policy` (nếu `theme.json` có khai báo tường minh mảng `assets` khác rỗng thì vẫn kiểm tra khớp 1:1 như cũ).
   - **Nới rộng `valid_theme_asset_path`, `theme_entry_cap_and_allowlist`, MIME & Dung lượng riêng cho Theme:**
     - Cập nhật đồng bộ `valid_theme_asset_path` (`declarations.rs#L347-L395`), `theme_entry_cap_and_allowlist` (`theme/package.rs#L38-L58`), và `theme_asset_mime` (`theme/resolver.rs#L353-L368`) để hỗ trợ chữ hoa ASCII trong tên file `assets/` (`Inter-Regular.woff2`) và thêm phần mở rộng `.ico`, `.webmanifest`, `.avif`, `.mp4`, `.webm`, `.json`, `.map`, `.ttf`, `.otf`, `.woff`.
     - Giữ nguyên `V2_MAX_TEXT_BYTES = 256 KiB` cho Plugin (`PLUGIN_ABI.md`); định nghĩa hằng số riêng `V2_MAX_THEME_ASSET_TEXT_BYTES = 2 * 1024 * 1024` (2 MiB) cho `.css`/`.js`/`.mjs`/`.json`/`.map` của Theme, cùng `V2_MAX_ZIP_BYTES = 25 MiB`, `V2_MAX_DECODED_BYTES = 64 MiB`, `V2_MAX_FILES = 1024`.
   - **Custom Theme Icons (`icons/*.svg`) an toàn cho Admin & Public:**
     - Tối đa `256` file `icons/<kebab-name>.svg` (`<= 32 KiB`/file). Bộ parser `sanitize_custom_svg_icon` trong `opendash-core/src/icons.rs` chỉ chấp nhận phần tử hình học an toàn (`svg`, `path`, `circle`, `rect`, `line`, `polyline`, `polygon`, `ellipse`, `g`) cùng thuộc tính trình bày (`viewBox`, `d`, `cx`, `cy`, `r`, `rx`, `ry`, `x`, `y`, `x1`, `y1`, `x2`, `y2`, `width`, `height`, `points`, `fill`, `stroke`, `stroke-width`, `stroke-linecap`, `stroke-linejoin`, `opacity`, `transform`, `fill-rule`, `clip-rule`); từ chối `<script>`, `<foreignObject>`, `<style>`, `on*`, `href`, `xlink:href`, `<animate>`. Trích xuất `CustomThemeIcon { name, view_box, inner_svg }` (mặc định `view_box = "0 0 24 24"`).
     - `IconNonceTable` lưu bản đồ `custom_icons` lấy từ `ActiveTheme` (nạp vào `RenderBudget.icon_nonces` ở cả Theme templates và `block_render.rs` thông qua `BlockRenderInputs`), ưu tiên `custom_icons` trước `CORE_ICONS` và phát đúng `viewBox` (với `24 0..24` dùng `<symbol>` sprite dedupe; `viewBox` khác vẫn deduplicate hoặc giữ đúng `viewBox` trên `<symbol viewBox="...">`!).
     - Thêm endpoint `GET /api/admin/builder/icons` (`require_session`, `Cache-Control: no-store`, trả `{ core_icons: string[], theme_icons: CustomThemeIcon[] }`) và cập nhật `opendash-core/src/field_schema/constants/{validate_non_responsive.rs,validate_single_spec.rs}` + `primitives.rs` để `FieldType::Icon` chấp nhận tên kebab-case hợp lệ của theme icon (giữ nguyên regex `CORE_ICONS` khớp `admin/src/fields/icons.ts` cho `check-standards.py#L690-706`).

### D. Chẩn đoán `file:line:col`, Folder-Based Themes & Auto-Watch SSE Reload

1. **`TemplateDiagnostic` & Dev Error Overlay (`opendash-core/src/theme/diagnostics.rs`, `template_sec/`, `page/`, `storage/overrides/`, `studio_preview.rs`):**
   - Định nghĩa `TemplateDiagnostic { file: String, line: Option<usize>, column: Option<usize>, code: String, message: String, hint: Option<String>, snippet: Option<String> }` (`snippet` trích ±2 dòng quanh dòng lỗi, đánh dấu dòng lỗi).
   - Bắt và giữ nguyên `line`/`column` từ `serde_json::Error`, `minijinja::Error` (`err.name()`, `err.line()`, `err.detail()`), `boa_engine::JsError`, `validate_safe_css`, và `validate_template_csec*`.
   - **Builder & Studio:**
     - `BuilderDiagnostic` (`cms/crates/opendash-server/src/page/cache_types/types.rs#L19`) mở rộng thêm các trường tùy chọn `#[serde(default, skip_serializing_if = "Option::is_none")] pub file: Option<String>, line: Option<usize>, column: Option<usize>, message: Option<String>, hint: Option<String>, snippet: Option<String>`. `node_renderer.rs#L163-L170` lưu chi tiết từ `Err(diag)` vào `BuilderDiagnostic` thay vì `Ok(Err(()))`.
     - `POST /api/admin/studio/preview`: lỗi compile/render theme template trả **`422 Unprocessable Entity`** JSON `{ "code": "template_diagnostic", "error": "...", "diagnostic": TemplateDiagnostic }` (`i18n::localize_error_response` giữ nguyên trường `diagnostic`); lỗi ở cấp từng block AST trong Builder trả `200` với `diagnostics: Vec<BuilderDiagnostic>` như hiện nay.
   - **Dev Error Overlay (`routes/public_content/*`, `storage/theme/types.rs`, `main.rs`):**
     - Sửa `main.rs#L315`: nếu `--dev-theme` hoặc `--dev-plugin` có lỗi parse/validate lúc khởi động, không làm sập server mà ghi lỗi vào `DevOverlayConfig::last_error` để phục vụ Dev Error Overlay và tự phục hồi ngay khi file được sửa đúng.
     - Sửa `capture_active_theme_in_conn` (`storage/theme/types.rs#L353-L356`): khi ở **Dev Mode tường minh** (`--dev`, `--dev-theme`, hoặc phiên Admin), lỗi nạp/compile/render theme trả `Err(TemplateDiagnostic)` → các handler công khai render HTTP `500 text/html` với trang Dev Error Overlay HTML đã escape sạch (chỉ rõ `file:line:col`, `snippet`, `hint`), **tuyệt đối không** rơi âm thầm về `CoreFallback` và **không** phát snippet nội bộ cho khách truy cập ẩn danh khi server chạy production!
2. **Folder-Based Themes Đồng bộ Xuyên suốt 6 Hệ thống (`storage/theme/read/{folder.rs,activate_revision.rs,list.rs}`, `storage/backup.rs`, `snapshot_exec.rs`, `storage/restore.rs`, `override_if_match.rs`, `composition_cache.rs`, `plugin/manager/lifecycle.rs`):**
   - **Biểu diễn thống nhất (khớp `0063`, `0` bảng mới):**
     - Trong `theme_revisions`: `revision_id = format!("folder:{slug}")`, `version = format!("{}@folder:{slug}", manifest.version)`, `revision_digest = format!("folder-{slug}")`, `source_format = "v1"`, `provenance_json = {"source":"folder","folder_slug":"<slug>"}`.
     - **Tách rạch ròi `display_version` vs DB `version`:** Hàm `resolve_revision_source(themes_root, &rev)` đọc `provenance_json`: nếu `source == "folder"`, đường dẫn gốc trên đĩa là `themes_root.join(folder_slug)` (không check `.complete` và so khớp `rev.version == format!("{}@folder:{folder_slug}", manifest.version)` trong `activate_revision.rs#L33` và `capture_active_theme_in_conn`), đồng thời đọc trực tiếp file trên đĩa qua `read_folder_theme_package` (chống symlink/traversal).
     - **Runtime Digest cho Cache & Asset:** Khi nạp `ActiveTheme` của folder theme, `ActiveTheme.revision_digest = format!("folder-{slug}-{}", &content_digest[..12])`.
       - `ThemeCompositionCache` (`composition_cache.rs#L50-L52`): chấp nhận cache bình thường với key bắt đầu bằng `"folder-"` (vì đuôi 12-hex tự động đổi khi nội dung thay đổi!).
       - `theme_asset` (`override_if_match.rs#L424`): khi đường dẫn có `folder-<slug>-<12hex>`, kiểm tra active/preview folder theme tương ứng `themes/<slug>/`, áp dụng `valid_theme_asset_path` + `safe_resolve_under_root` (chỉ phục vụ trong `assets/`, chặn tuyệt đối `theme.json`/`functions.js`/symlink) và trả `Cache-Control: no-cache`.
       - `PluginManager::ensure_active_theme_cache` (`lifecycle.rs#L170-L191`): gọi `resolve_revision_dir` để nạp `functions.js` trực tiếp từ `themes/<slug>/functions.js` (không đòi `.complete` khi `source == "folder"`).
       - `ensure_default_starter_theme` (`storage/theme/types.rs#L159`): thêm điều kiện `AND revision_id NOT LIKE 'folder:%'` để không xóa folder theme trùng tên `opendash-starter`.
   - **DTO & API List/Activate:**
     - `GET /api/admin/themes`: đọc thêm `provenance_json` trong `list.rs`, quét read-only các thư mục con cấp 1 hợp lệ tại `themes_root` (bỏ qua `.staging`, `revisions`, `archives`, dotfiles), gắn `ThemeRevisionSummary { revision_id, theme_id, version (raw), display_version, revision_digest, source_format, source_kind: "zip" | "folder", folder_slug: Option<String>, load_error: Option<TemplateDiagnostic> }` — folder bị lỗi parse vẫn xuất hiện kèm `load_error` thay vì làm hỏng `GET /api/admin/themes`.
     - `PUT /api/admin/themes/active`: khi `revision_id == "folder:<slug>"`, kiểm tra folder qua `read_folder_theme_package`, upsert `theme_packages` & `theme_revisions`, cập nhật `theme_active_selection`, đồng bộ declarations/blocks/extensions, reload `CatalogRegistry`.
   - **Backup & Restore cho Folder Themes (`storage/backup.rs`, `snapshot_exec.rs`, `storage/restore.rs`):**
     - `BackupInventory.theme_revisions` mang theo `provenance_json`. Khi `source == "folder"`, `snapshot_exec.rs` đóng gói `themes/<folder_slug>/**` dưới `logical_key = format!("themes/folders/{folder_slug}/{rel}")` (đủ >= 4 segments, pass ngay `validate_logical_key` trong `opendash-core/src/backup.rs#L313`!) dùng `BackupFileKind::ThemePackageFile`; khi restore, `restore.rs` đặt về `themes/<folder_slug>/` và `verify_restored_db_references` kiểm tra `themes/<folder_slug>/theme.json` cho row folder (thay vì tìm `.complete` trong `themes/revisions/`).
3. **Dev Mode Parity, Cờ `--dev`, Startup Auto-Sync & 500ms SSE Watcher (`dev_mode/watcher.rs`, `main.rs`, `app.rs`):**
   - Hợp nhất `read_dev_theme_package`, `read_folder_theme_package`, và `validate_theme_files` dùng chung một bộ kiểm tra CSS/patterns AST/l10n/blocks/`functions.js`/manifest.
   - Bổ sung cờ CLI `--dev` (kích hoạt Dev Mode cho cả Folder Theme hiện hành mà không bắt buộc `--dev-theme <path>`), chịu cùng rào chắn `validate_startup_guards` (cấm khi `recovery_safe_mode` hoặc `trusted_public_origin` mà không có `--allow-dev-remote`).
   - Lúc khởi động (`main.rs`), tự động gọi `sync_dev_theme_in_db` / `sync_dev_plugin_in_db` (vào dưới `coordinator.admit_mutation()`) cho `--dev-theme`, `--dev-plugin`, hoặc active Folder Theme ở chế độ `--dev`.
   - **500ms Watcher & SSE (`dev_mode/watcher.rs`):** Chạy `tokio::time::interval(Duration::from_millis(500))` quét `(len, mtime)` khi Dev Mode bật (dừng ngay trên `maintenance_cancel_rx` / `shutdown_rx`). Khi có thay đổi: gọi `coordinator.admit_mutation()` (bỏ qua vòng lặp nếu đang maintenance drain), chạy `sync_dev_*_in_db`, clear `BlockTemplateCache`, `ExtensionRenderCache::clear()`, `SiteCacheEpoch::global().bump()`, reload `CatalogRegistry`, và phát JSON `{ "kind": "theme_changed" | "plugin_changed" | "error", "diagnostic": ... }` qua `tokio::sync::broadcast`.
   - Thêm endpoint **`GET /api/dev/events`** (trả `404` nếu Dev Mode tắt hoặc `SafeMode` bật; phát SSE event + keepalive 15s). Khi Dev Mode bật, các trang công khai tự chèn `<script src="/assets/opendash-dev-reload.js" defer></script>` (hoặc inline script nhỏ trước `</body>`) lắng nghe `EventSource('/api/dev/events')` để reload tức thì.

### E. Context, Override Scoping, Pre-Activate Preview, Graceful Upgrade & Admin Observability

1. **Tác giả bài viết (`0064_entry_author_and_override_scope.sql`, `content_render/entry_author.rs`):**
   - Trong `0064_entry_author_and_override_scope.sql`: `ALTER TABLE content_entries ADD COLUMN author_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL;` (`+0` đối tượng `sqlite_schema`).
   - Ghi `author_user_id = actor.user.id` tại mọi đường tạo bài của user: `commit_composite_entry_save.rs#L154`, `commit_entry_translation` (`#L452`), `create_entry_with_fence` (`storage/entries/body_and_refs/forbid_generic_pattern_write.rs#L209-L256` — phục vụ `entries::create_entry`, `owner_action/actions.rs#L596`, `staged_commit.rs#L211`), `storage/patterns.rs#L126`, và `schema_fenced.rs#L43`; giữ `NULL` cho dữ liệu mẫu (`execute_sample_import_with_cutpoint.rs#L229`) và bài cũ trước `0064`.
   - Nạp `author: Option<EntryAuthorView>` (`{ id: i64, username: String } | null`) vào `ContentEntryRecord` (`storage/entries/slug_resolution/translationlinksummary.rs#L13`, `decoded_with_terms` `#L80-L165`) & `EntryView` (đặt helper build sang `content_render/entry_author.rs` và trích bớt helper khỏi `entry_view.rs` để không vượt 600 LOC!), qua `LEFT JOIN users u ON u.id = e.author_user_id` tại toàn bộ truy vấn đọc (`storage/entries/fences_and_terms.rs#L186-L259` `query_entries_filtered`, `storage/entries/list_query.rs#L93` `FullEntryDbRow`, `storage/public_content/entry_lookup.rs` `HydratedEntrySqlRow`, `storage/public_content/related_entries.rs#L83`, `storage/search/query.rs#L349` `SearchEntryDbRow`, `storage/overrides/preview_samples.rs#L180,L214`, `content_render/search_view.rs#L142,L182`). Cập nhật `search/tests/migration_and_restore.rs` & `tests/content/provider_taxonomy_and_routes.rs#L1970` từ hằng số `63` sang kiểm tra version `64` (hoặc latest).
2. **Global `taxonomies` & `recent_posts_limit` (`theme_context.rs`, `public_content/entry_lookup.rs#L475`, `template_data.rs`):**
   - Nâng trần `limit.min(20)` lên `limit.min(24)` trong `entry_lookup.rs#L475`; `types.rs#L230` đọc `active.manifest.recent_posts_limit.unwrap_or(6).clamp(1, 24)`.
   - Thêm `uses_taxonomies: bool` vào `PublicSurfaceInspection` (tổng hợp trên toàn đồ thị template/parts/includes của theme) để chỉ truy vấn batch 1 lần bảng `taxonomies: BTreeMap<String, Vec<PublicTermSummary>>` khi theme thực sự tham chiếu `taxonomies` (tối đa 200 terms/taxonomy của locale hiện tại, Zero-N+1).
3. **Cô lập Đa Theme cho `template_overrides` (`0064`, `storage/overrides/`, `storage/fields/types.rs`, `storage/revisions/ref_cache.rs`):**
   - Trong `0064_entry_author_and_override_scope.sql`: copy-and-rebuild `template_overrides` + `template_override_media_refs` trước khi drop (theo mẫu `0060`), thêm cột `base_theme_scope TEXT NOT NULL DEFAULT ''` (điền `COALESCE(base_theme_id, '')` từ dữ liệu cũ) và đổi `canonical_target_key TEXT NOT NULL UNIQUE` thành `UNIQUE (canonical_target_key, base_theme_scope)` (`+0` net `sqlite_schema` objects, giữ `244/256`).
   - Truyền `active_theme_id: Option<&str>` (lấy cả `--dev-theme` nếu đang mount) qua mọi reader/writer `template_overrides` (`resolve_template_2axis_on_connection`, `get_typed_override_on_connection` ở 14 điểm gọi, `save_typed_override`, `reset_typed_override`, `list_overrides`, `list_studio_targets`, `validate_part_graph_in_tx`, `build_reset_candidate_chain_for_locale_in_conn`):
     - **Đọc công khai & Studio:** ưu tiên bản ghi khớp exact `(canonical_target_key, active_theme_id)` trước, chỉ fallback sang `(canonical_target_key, '')` nếu không có bản ghi scoped.
     - **Ghi / Reset từ Studio (`save_typed_override`, `reset_typed_override`):** luôn ghi vào bản ghi exact `(canonical_target_key, base_theme_scope = COALESCE(active_theme_id, ''))`. Nếu trước đó Studio hiển thị bản ghi legacy fallback `''` (copy-on-write), `save_typed_override` kiểm tra `If-Match` khớp phiên bản đang hiển thị rồi **tạo mới dòng scoped `(key, active_theme_id)`** (không ghi đè dòng `''` của theme khác); `reset_typed_override` chỉ xóa dòng scoped của `active_theme_id`.
     - Cập nhật `storage/fields/types.rs#L285` và `storage/revisions/ref_cache.rs#L297` nhận thức đúng nhiều hàng theo `base_theme_scope` khi kiểm tra part tồn tại / ghim media.
4. **Pre-Activate Theme Preview (`?preview_theme=<revision_id>`) (`public_context.rs`, `routes/seo.rs`, `routes/public_content/`, `storage/overrides/preview_theme.rs`):**
   - Khai báo `preview_theme: Option<String>` trong `public_context::parse_query` & `validate_single_query`; bảo toàn `?preview_theme=...` trong redirect chuẩn hóa của `routes/seo.rs`.
   - Mọi public GET handler nhận `headers: HeaderMap`. Khi có `?preview_theme=<rev_id>`:
     - Gọi `require_admin(&headers, &db).await`: **nếu không phải Admin/chưa đăng nhập, trả ngay `401`/`403` + `Cache-Control: no-store`** (tuyệt đối không bỏ qua âm thầm để tránh nhầm lẫn cache).
     - Nạp `ActiveTheme` cho `<rev_id>` (hỗ trợ cả ZIP revision lẫn `folder:<slug>`, trả `404` nếu không tồn tại), nạp `theme_opts` theo schema của theme preview, overlay `blocks/` của theme preview vào `BuilderRenderContext` và `load_entry_render_snapshot_with_options`, gắn `Cache-Control: no-store, private`, `X-Robots-Tag: noindex, nofollow`, và đặt `bypass_cache = true` trong `apply_public_render_hooks` (không đọc và không ghi vào `ExtensionRenderCache`).
5. **Nâng cấp Theme Option an toàn (`theme_options/schema.rs`, `activate_revision.rs`, `public_resolve.rs`):**
   - `check_theme_options_compatibility` và `activate_revision.rs#L74-L96` trả `Vec<ThemeOptionCompatWarning>` (`{ key, scope, reason }`) thay vì chặn `409 Conflict`, gắn `option_warnings` vào JSON response của `PUT /api/admin/themes/active`.
   - **Bảo toàn ranh giới Secret:** Tại điểm đọc options (`public_resolve.rs` & `plugin_settings`), nếu giá trị DB là sentinel `{"secret_ref": ...}` nhưng spec mới không còn là `FieldType::Secret` (hoặc ngược lại), **fallback an toàn về `spec.default`** (tuyệt đối không trả chuỗi sentinel ra API/public!) và `collect_referenced_extension_secret_refs` vẫn giữ nguyên đọc các secret có sentinel hợp lệ hoặc theo schema. Cập nhật `tests/theme/theme_options.rs#L480-526` và `tests/i18n/locale_registry.rs#L1484`.
6. **Extension HTML Route `layout: "theme"` (`routes/extensions/theme_layout.rs`, `cms/sdk/js/opendash.d.ts`):**
   - Bổ sung `layout?: "standalone" | "theme"` trên `OdRouteResponse` (mặc định `"standalone"`; giá trị khác trả `502`, chỉ áp dụng khi `content_type == "text/html"`).
   - Truyền `ThemeStoreRoot`, `BlockTemplateCache`, `HookDispatcher`, `ExtensionRenderCache` vào `routes/extensions/handlers.rs` (tách phần dựng layout vào `routes/extensions/theme_layout.rs` giữ `handlers.rs <= 600` LOC). Khi `layout == "theme"`, nếu có active theme thì nạp/chèn CSS enqueue + `core_tailwind` của active theme vào `<head>` qua `document_compose`, render `header`/`footer` qua `overrides::resolve_and_render_header_footer_with_template_data_for_locale`, nối `normalized_body.authorized_styles` + `normalized_body.authorized_head_scripts` + `normalized_body.body_fragment`, chạy `apply_public_render_hooks` + `finalize_document_{icons,images,richtext,blocks_js}`, và xét `contains_html_form_tag` cho `rendered_layout_with_csp_policy`. Update `cms/sdk/js/opendash.d.ts` (`OdRouteResponse.layout?: "standalone" | "theme"`).
7. **Plugin Logs UI, Theme/Plugin Uninstall (`DELETE`), Admin System Diagnostics & Studio Polish:**
   - **Plugin Logs:** Thêm `GET /api/admin/plugins/{id}/logs` (`require_admin`, `?limit=50` clamp `1..=200`, trả `404` nếu `id` không tồn tại trong `plugins`, ngược lại trả `200 { plugin_id, items }` qua `list_owner_logs`) + tab **Logs** tách vào `PluginLogsTab.tsx` trong `PluginsPanel.tsx`, đồng thời hiển thị đủ permissions v3 trong `permissionDetails`.
   - **Uninstall Plugin (`DELETE /api/admin/plugins/{id}` — đặt logic vào `storage/plugin/uninstall.rs`):**
     - Guard: `AdmittedMutation`, `require_admin_with_csrf`, bắt buộc header `If-Match: "v{cas_version}"` (`428`/`412` qua helper `parse_if_match`), trả `404` nếu không tồn tại, trả `409` nếu `enabled == 1` hoặc đang gắn `--dev-plugin`.
     - Trong 1 transaction `BEGIN IMMEDIATE` (chỉ đụng các bảng có thật!):
       1. `sync_plugin_cnt_declarations_in_tx(&mut tx, id, &empty)` (đánh dấu CPT/taxonomy/field_groups/options_pages/rewrite_defaults thành `Withdrawn`/`ProviderInactive`, giữ nguyên 100% `content_entries`, `entry_terms`, `media_assets`).
       2. `sync_owner_blocks_in_tx(&mut tx, "plugin", id, ProviderStatus::ProviderInactive, "", &[])` (giữ block metadata ở trạng thái `ProviderInactive` để bảo toàn trang Builder cũ thay vì xóa hàng).
       3. `admin_extensions::sync_owner_in_conn(&mut tx, "plugin", id, None, "provider_inactive", &[])`.
       4. `delete_plugin_owned_rows_in_tx(&mut tx, id)` (xóa `plugin_kv`, `plugin_entry_projections`, `plugin_logs`).
       5. Xóa sạch `theme_option_{values,versions,locale_values,locale_versions,media_refs}` nơi `owner_kind = 'plugin' AND owner_id = ?` **trước** khi xóa tệp secret trên đĩa (tránh `create_backup` lỗi `409` do tham chiếu mồ côi!).
       6. `UPDATE plugins SET active_revision_id = NULL WHERE id = ?` → `DELETE FROM plugin_revisions WHERE plugin_id = ?` → `DELETE FROM plugins WHERE id = ?`.
       7. `resync_plugin_block_acls_in_tx(&mut tx)` + `sync_builder_entries_in_conn(&mut tx)`.
     - Post-commit: chỉ xóa `plugins/revisions/<digest>` nếu `SELECT COUNT(*) FROM plugin_revisions WHERE revision_digest = ?` == `0`; xóa `database/secrets/plugins/<id>`; invalidate `PluginManager::invalidate_cache`, `BlockTemplateCache`, `ExtensionRenderCache`, `content_registry`, `CatalogRegistry`, bump `SiteCacheEpoch`; trả `200 { deleted: true, plugin_id }`.
   - **Delete Theme / Revision (`DELETE /api/admin/themes/{theme_id}` & `DELETE /api/admin/themes/revisions/{revision_id}` — đặt vào `storage/theme/read/delete.rs` & `routes/themes/delete.rs`):**
     - Guard: `AdmittedMutation`, `require_admin_with_csrf`, bắt buộc `If-Match: "v{selection_version}"` (`428`/`412`; tăng `theme_active_selection.version` khi xóa thành công để đồng bộ CAS). Trả `409` nếu `theme_id == "opendash-starter"`, đang active trong `theme_active_selection`, hoặc đang gắn `--dev-theme`.
     - Chuẩn hóa **duy nhất 1 query param** `?delete_files=true` (mặc định `false`). Trường hợp mục tiêu là `folder:<slug>` chưa kích hoạt hoặc bị lỗi `load_error != null` (chưa có hàng trong DB `theme_revisions`/`theme_packages`):
       - Nếu `?delete_files=true`, cho phép xóa trực tiếp thư mục `themes/<slug>/` (trừ `opendash-starter`, active, `--dev-theme`) và trả `200 { deleted: true, theme_id: Option<String>, deleted_revisions: [] }`.
       - Nếu `?delete_files=false` và không có hàng DB (cũng không phải revision ZIP), trả `404` (nếu là folder chỉ nằm trên đĩa, hướng dẫn truyền `?delete_files=true` hoặc trả `400`).
     - Thứ tự transaction (`DELETE` theme hoặc revision trong DB): đánh dấu declarations/blocks/`admin_extensions` của theme thành `Withdrawn`/`ProviderInactive` (giữ 100% `content_entries` & `media_assets`); xóa `owner_template_selections` (`owner_kind = 'theme'`); nếu xóa cả `theme_id` (hoặc xóa revision cuối cùng của `theme_id`) thì xóa thêm `plugin_kv`/`plugin_logs` (`owner_kind = 'theme'`) và `theme_option_{values,versions,locale_values,locale_versions,media_refs}` (`owner_kind IN ('theme', 'theme_functions')`) trước khi xóa `database/secrets/themes/{theme_id}`; xóa `theme_revisions` rồi nếu không còn revision nào mới xóa `theme_packages` (tuân thủ `ON DELETE RESTRICT`); `resync_plugin_block_acls_in_tx` + `sync_builder_entries_in_conn`.
     - Post-commit: xóa `themes/revisions/<digest>/` không còn tham chiếu (và `themes/<slug>/` nếu `delete_files=true`); reload caches & `SiteCacheEpoch`; trả `200 { deleted: true, theme_id, deleted_revisions: Vec<String> }`.
   - **System Diagnostics & Cache Clear (tránh đụng `/api/admin/operations/diagnostics` đã có tại `app.rs#L416`):**
     - Mở mới **`GET /api/admin/system/diagnostics`** (`require_admin`, `no-store`, trả `{ dev_mode, safe_mode, dev_theme (chỉ ID, không lộ host path), dev_plugins, cache_epoch, hook_subscriptions: [{ owner_kind, owner_id, event, kind, priority }], active_theme_assets: { styles, scripts, core_tailwind } }`) và **`POST /api/admin/system/cache-clear`** (`require_admin_with_csrf` + `AdmittedMutation`, gọi `BlockTemplateCache::clear()`, `ThemeCompositionCache::clear()`, `ExtensionRenderCache::clear()` — bổ sung `.clear(&self)` trong `cache.rs` — và `SiteCacheEpoch::global().bump()`, trả `200 { cleared: true, cache_epoch }`).
   - **Studio UI Polish (`StudioBlockCatalog.tsx`, `BuilderEditorCore.tsx`, `DiagnosticsBanner.tsx`, `SystemStatus.tsx`, `ThemesPanel.tsx`, `PluginsPanel.tsx`):**
     - `StudioBlockCatalog.tsx#L233`: dùng `item.schema.icon` (vẽ `<svg>` đã sanitize từ `/api/admin/builder/icons` hoặc icon Lucide/core) thay cho glyph cứng theo category khi block có icon.
     - `BuilderEditorCore.tsx` / `DiagnosticsBanner.tsx` & `StudioWorkspace.tsx`: render đầy đủ `file:line:col`, `message`, `hint` cho cả `BuilderDiagnostic` và `ApiClientError.diagnostic` (`422` preview).

---

## Alternatives Considered

1. **Giữ công tắc chọn `strict` / `open` (Dual Security Mode) cho Theme & Block thay vì `Open-by-Default`:**
   - *Bác bỏ:* Chủ dự án đã chốt chọn `Open-by-Default` (2026-11-28) vì duy trì 2 chế độ làm tăng gấp đôi ma trận kiểm thử, tạo lỗi drift giữa Dev Mode/Strict/Open và làm AI Agent dễ đoán nhầm quy tắc. Vẫn giữ `TemplateTrustMode::Untrusted` nội bộ cho nội dung Editor/visitor.
2. **Dùng crate `notify` cho File Watcher thay vì polling 500ms:**
   - *Bác bỏ:* Hợp đồng `Cargo.toml` khóa zero dependency mới trong Phase 1 và `notify` trên macOS/Windows/Linux có hành vi FSEvents/inotify không đồng nhất trong môi trường test. Polling mtime/size 500ms bằng `tokio::time::interval` thuần std+tokio vừa không thêm crate, vừa an toàn deterministic tuyệt đối.
3. **Tạo bảng mới `theme_folders` cho Folder-Based Themes:**
   - *Bác bỏ:* Sẽ tăng số đối tượng `sqlite_schema` (`244/256`) và đòi hỏi sửa toàn bộ các query join `theme_active_selection -> theme_revisions`. Tái sử dụng `theme_revisions` với `revision_id = "folder:<slug>"`, `version = "<semver>@folder:<slug>"`, và `provenance_json.source = "folder"` đạt `+0` bảng mới và tái sử dụng 100% logic CAS selection.
4. **Giữ `409 Conflict` khi nâng cấp Theme Option khác schema:**
   - *Bác bỏ:* Chặn nâng cấp hoàn toàn gây kẹt site production; chuyển sang cảnh báo `option_warnings` + fallback giá trị mặc định an toàn trong khi bảo toàn dữ liệu gốc là cách làm tiêu chuẩn và không mất dữ liệu.

---

## Non-Functional Requirements

- **Bảo mật:** `AutoEscape::Html` luôn bật mặc định cho mọi biến nội dung; `tojson` escape `<`, `>`, `&`, `'`, `\/` cho `<script>` và `'...'` attribute, còn `tojson_attr` qua `AutoEscape::Html` cho `"..."` attribute; dữ liệu Editor/Visitor tiếp tục đi qua `sanitize_richtext` và `validate_html_and_css_context(..., Untrusted)`; path traversal/symlink bị chặn ở cả ZIP, Folder Theme, Dev Mode và CSS relative URL; `icons/*.svg` được lọc geometry nghiêm ngặt chống XSS phía Admin; Dev Error Overlay & SSE `/api/dev/events` chỉ mở khi Dev Mode tường minh; mọi mutator HTTP mới bắt buộc `AdmittedMutation` + `require_admin_with_csrf` (đăng ký đầy đủ vào [`M8_WRITER_INVENTORY.md`](../contracts/M8_WRITER_INVENTORY.md)).
- **Hiệu năng & Chống DoS:** Bộ biên dịch MiniJinja `ThemeCompositionCache` cache theo `revision_digest` (gồm cả `folder-<slug>-<12hex>`); trần tài nguyên bảo vệ chống vòng lặp vô hạn (`TEMPLATE_FUEL_LIMIT = 200_000`, `TEMPLATE_RECURSION_LIMIT = 64`, `2 MiB` output); `taxonomies` nạp lười theo `PublicSurfaceInspection`; SSE dev watcher chỉ chạy khi bật Dev Mode.
- **Bảo toàn dữ liệu:** Gỡ plugin / xóa theme giữ nguyên 100% CPT entries, field values, taxonomy terms, media refs, builder block compatibility; `0064` giữ nguyên `+0` đối tượng `sqlite_schema` (`244/256`).
- **Tổ chức Code (`<= 600` LOC Ratchet):** Mọi tệp mới/sửa trong `cms/` tuân thủ giới hạn `<= 600` LOC (`cms/scripts/loc-baseline.json`), tách module con đặt tên theo đúng tính năng (không đặt `part_*`), `opendash-core` giữ thuần Rust (không I/O, HTTP, SQL).

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **Database & Core (`opendash-core`):**
  - `cms/migrations/0064_entry_author_and_override_scope.sql` *(new)* — `content_entries.author_user_id` + copy-and-rebuild `template_overrides`/`template_override_media_refs` (`UNIQUE(canonical_target_key, base_theme_scope)`)
  - `cms/migrations/README.md` — cập nhật bảng migrations tới `0064` (`244/256` objects)
  - `cms/crates/opendash-core/src/backup.rs` — thêm `csp_extra_{script,style,frame}_origins` vào `PortableRuntimeConfigV1`
  - `cms/crates/opendash-core/src/theme/{mod.rs,declarations.rs}` & `cms/crates/opendash-core/src/theme/diagnostics.rs` *(new)* — `TemplateDiagnostic`, mở rộng `ThemeManifest` (`core_tailwind`, `recent_posts_limit`, metadata), mở rộng `valid_theme_asset_path`
  - `cms/crates/opendash-core/src/icons.rs` — giữ `CORE_ICONS` + bộ parse/sanitize `CustomThemeIcon` (`icons/*.svg`)
  - `cms/crates/opendash-core/src/field_schema/{primitives.rs,constants/validate_non_responsive.rs,constants/validate_single_spec.rs}` — chấp nhận custom kebab icon name cho `FieldType::Icon`
  - `cms/crates/opendash-core/src/block_schema/{mod.rs,validate.rs}` — mở SVG/hook trong `loop_item` cho trusted block, mở tên icon theme
  - `cms/crates/opendash-core/src/plugin/routes_actions.rs` — validation giữ đồng bộ route layout nếu cần
- **Server (`opendash-server`):**
  - `cms/crates/opendash-server/src/app.rs` & `routes/{themes/{mod.rs,delete.rs (new),folder_assets.rs (new)},plugin/mod.rs,operations/mod.rs,seo/{mod.rs,preview_query.rs (new)}}` — tách helper mount routes tránh vượt `loc-baseline` trên `app.rs` (`876/883`), đăng ký `/api/admin/plugins/{id}` (`DELETE`), `/api/admin/plugins/{id}/logs`, `/api/admin/themes/{theme_id}` & `/revisions/{revision_id}` (`DELETE`), `/api/admin/system/diagnostics`, `/api/admin/system/cache-clear`, `/api/admin/builder/icons`, `/api/dev/events`, `/themes/{slug}/assets/{*path}`
  - `cms/crates/opendash-server/src/cache.rs`, `routes/public.rs`, `public_context.rs` — `ExtensionRenderCache::clear()`, `PublicCspPolicy` + `rendered_layout_with_csp_policy`, `RenderedLayout.preview_enqueued_scripts`, `preview_theme` query whitelist/preservation
  - `cms/crates/opendash-server/src/storage/backup.rs`, `backup_worker/service/snapshot_exec.rs`, `storage/restore.rs` — backup/restore `plugins/revisions/{digest}` và Folder Themes (`themes/folders/<slug>/...`)
  - `cms/crates/opendash-server/src/plugin/package.rs`, `plugin/package_l10n.rs` *(new)* & `storage/plugin/{read/install_plugin_revision.rs,write.rs,uninstall.rs (new)}` — plugin `languages/` (`compile_po_to_mo`) + durability + uninstall cleanup
  - `cms/crates/opendash-server/src/plugin/{js_runtime/bootstrap_js.rs,manager/lifecycle.rs}` — JS i18n `_nx`/`batch`/`locale`, `functions.js` cho Folder Theme
  - `cms/crates/opendash-server/src/l10n/registry.rs`, `i18n.rs`, `routes/builder.rs`, `storage/builder/{mutations_and_save.rs,read_and_preview/mutate_entry_builder.rs}` — sửa `CatalogRegistry` + `compile_po_to_mo`/dev overlays, `EntryBuilderOpen.locale`, khử trùng lặp `ContentAfterSave`
  - `cms/crates/opendash-server/src/template_sec/**` (`mod.rs`, `css.rs`, `image_nonces.rs`, `nonces.rs`, `theme_validator.rs`, `composition/*`, `filters/*`, `policy/{mod.rs,environment.rs,trusted_env.rs (new),composition_cache.rs,block_render.rs,nonces.rs,preview.rs,theme_stmt_walker.rs,theme_html_walker.rs,theme_url_scopes.rs,theme_form_checks.rs,block_stmt_walker.rs}`) — `TemplateTrustMode::Trusted`, `trusted_env.rs` (filters/in-memory loader), relative CSS URLs, `theme_url_policy`, `TemplateDiagnostic`, `CustomThemeIcons`
  - `cms/crates/opendash-server/src/document/{types.rs,normalize/html_scanner.rs,normalize/tokenize_and_normalize.rs}` — mở HTML5 trusted markup (`form`, `iframe`, `style`/`script` interpolation) giữ chặn untrusted
  - `cms/crates/opendash-server/src/theme/{package.rs,types.rs,resolver.rs}` & `storage/theme/{types.rs,write.rs,read/{list.rs,activate_revision.rs,graceful_upgrade.rs (new),folder.rs (new),delete.rs (new)}}` — Folder Themes (`ActiveTheme.effective_assets`), auto-discover `assets/**`, `icons/*.svg`, MIME mở rộng, `DELETE` theme/revision, graceful theme option upgrade
  - `cms/crates/opendash-server/src/dev_mode/{mod.rs,service.rs,types.rs,watcher.rs (new),diagnostics.rs (new)}` & `main.rs` — `--dev`, startup auto-sync, 500ms watcher (`AdmittedMutation`), SSE `/api/dev/events`, Dev Error Overlay
  - `cms/crates/opendash-server/src/content_render/{document_compose.rs,entry_view.rs,entry_author.rs (new),search_view.rs,page_render.rs,theme_context.rs}`, `storage/entries/{list_query.rs,fences_and_terms.rs,slug_resolution/translationlinksummary.rs,body_and_refs/{commit_composite_entry_save.rs,forbid_generic_pattern_write.rs,schema_fenced.rs}}`, `storage/import/read/execute_sample_import_with_cutpoint.rs`, `storage/{fields/types.rs,revisions/ref_cache.rs,patterns.rs,search/query.rs,public_content/{entry_lookup.rs,related_entries.rs}}`, `routes/public_content/**`, `routes/public_content/template_data.rs` — `core_tailwind`, `author_user_id`, `taxonomies`, `recent_posts_limit <= 24`, `?preview_theme=`
  - `cms/crates/opendash-server/src/storage/overrides/{studio_preview.rs,theme_policy.rs,resolve_2axis/resolve_template_2axis_on_connection.rs,candidates/{list_studio_targets.rs,preview_studio_with_cache_and_locale.rs,preview_diagnostics.rs (new)},preview_theme.rs (new)}` & `storage/settings/theme_options/{schema.rs,public_resolve.rs}` — scoped `template_overrides`, `?preview_theme=` loader, graceful `option_warnings` & secret fallback
  - `cms/crates/opendash-server/src/page/{cache_types/types.rs,node_renderer.rs,render.rs}`, `routes/themes/{mod.rs,delete.rs (new),folder_assets.rs (new),options_and_import.rs,packages_and_overrides/override_if_match.rs}`, `routes/plugin/{packages_and_lifecycle.rs,settings_and_actions.rs}`, `routes/extensions/{handlers.rs,theme_layout.rs (new)}`, `routes/operations/diagnostics.rs` *(new)* — `BuilderDiagnostic` chi tiết, `plugin_logs` API, `plugin_delete`, `theme_delete`, `folder_assets`, `extension layout: "theme"`, `admin_diagnostics` & `cache_clear`
- **SDKs, Examples, Admin UI & Docs:**
  - `cms/sdk/as/{opendash.ts,test_harness.ts,test_sdk_v11.mjs}`, `cms/crates/opendash-plugin-sdk/src/{types.rs,host.rs,mock.rs}`, `cms/sdk/js/opendash.d.ts`
  - `cms/examples/plugins/rust-seo-plugin/Cargo.lock`, `cms/examples/plugins/sample-plugin/README.md`, `cms/examples/themes/sample-theme/README.md`, `cms/examples/themes/theme-js-starter/{functions.js,single.html,README.md}`
  - `cms/admin/{package.json,scripts/test-studio-ux.mjs}`, `cms/admin/src/{App.tsx,types.ts,api/{client.ts,plugins.ts,themes.ts,operations.ts,builder.ts}}`, `cms/admin/src/features/plugins/{PluginsPanel.tsx,PluginLogsTab.tsx (new)}`, `cms/admin/src/features/themes/{ThemesPanel.tsx,ThemeRevisionActions.tsx (new)}`, `cms/admin/src/features/system/SystemStatus.tsx`, `cms/admin/src/builder/{BuilderEditorCore.tsx,BuilderPreviewFrame.tsx,previewScriptBridge.ts (new),DiagnosticsBanner.tsx (new)}`, `cms/admin/src/studio/{StudioBlockCatalog.tsx,StudioWorkspace.tsx}`, `cms/l10n/{opendash.pot,vi.po}`
  - `cms/crates/opendash-server/tests/{theme/{template_roles_csec,security_fallback,theme_ergonomics,unified_theme_options,trusted_js_svg_enqueue,theme_options,theme_functions_dev_e2e}.rs,i18n/locale_registry.rs,content/provider_taxonomy_and_routes.rs}`, `cms/crates/opendash-server/src/{content_render/tests/tests/{suite_01,unified_field_view_regressions}.rs,storage/search/tests/migration_and_restore.rs}`, `cms/scripts/open_theme_engine_e2e.py` *(new)*
  - `docs/contracts/{CORE_FOUNDATION.md,M5_THEME_TEMPLATES.md,PLUGIN_ABI.md,M8_WRITER_INVENTORY.md}`

### Slice S01: Vá Lỗi P0 (CSP, Plugin Backup/L10n, Duplicate Hook, SDKs & Examples Parity)
- **Dependencies:** Baseline `main@4bd2427` và [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md) được Owner duyệt.
- **File Ownership:** `opendash-core/src/backup.rs`, `routes/public.rs`, `storage/backup.rs`, `backup_worker/service/snapshot_exec.rs`, `storage/restore.rs`, `plugin/{package.rs,package_l10n.rs,js_runtime/bootstrap_js.rs}`, `storage/plugin/{read/install_plugin_revision.rs,write.rs}`, `dev_mode/{service.rs,types.rs}`, `l10n/registry.rs`, `routes/builder.rs`, `storage/builder/{mutations_and_save.rs,read_and_preview/mutate_entry_builder.rs}`, `cms/sdk/**`, `cms/crates/opendash-plugin-sdk/**`, `cms/examples/**`, `cms/crates/opendash-server/tests/theme/theme_functions_dev_e2e.rs`, `docs/contracts/PLUGIN_ABI.md`.
- **Acceptance Criteria:**
  - Public CSP trả `font-src 'self' data: https:; connect-src 'self'; base-uri 'none';` (giữ `form-action 'none'` khi không có `<form>`, `'self'` khi có `<form>`); `PortableRuntimeConfigV1` hỗ trợ `csp_extra_{script,style,frame}_origins`.
  - `create_backup` sao lưu đầy đủ `plugins/revisions/{digest}/*` (khử trùng `revision_digest`, bỏ qua dev-only) và `restore::verify_restored_db_references` xác minh `.complete` thành công.
  - `PluginPackage`, `install_plugin_revision`, `verify_plugin_revision_durability`, và `read_dev_plugin_package` validate + băm + lưu + nạp `l10n_files` (`languages/*.{pot,po,mo}`); `CatalogRegistry::reload_site_with_active_packages` dùng `revision_digest` (ZIP hoặc Folder) và nạp `.mo` bytes (kèm `compile_po_to_mo`) từ `dev_overlays`.
  - Lưu Builder chỉ phát `ContentAfterSave` đúng 1 lần (async kèm `EntryBuilderOpen.locale` thực của entry).
  - `cms/sdk/as/opendash.ts#l10nTranslate` biên dịch sạch qua `asc` & pass `test_sdk_v11.mjs`; `theme-js-starter` tính đúng `entry.theme_ext.word_count > 0` (có test E2E); `opendash-plugin-sdk` đồng bộ `MediaAsset` + `l10n_translate_batch` + `#[deprecated] ContentSaveInput.status` + `MockHost`; `rust-seo-plugin/Cargo.lock` khớp `0.1.1`; `PLUGIN_ABI.md` đồng bộ `21 Host Ops` & đường dẫn module thật.
- **Rollback:** Revert commit của S01 trên nhánh feature (không có SQL migration trong S01).

### Slice S02: Open-by-Default Trusted Theme Engine, Full MiniJinja, CSS/Assets Freedom & Custom Icons
- **Dependencies:** S01.
- **File Ownership:** `opendash-core/src/{theme/declarations.rs,icons.rs,field_schema/*,block_schema/*}`, `opendash-server/src/template_sec/**`, `opendash-server/src/document/**`, `opendash-server/src/theme/{package.rs,types.rs,resolver.rs}`, `opendash-server/src/storage/theme/{types.rs,read/activate_revision.rs}`, `opendash-server/src/storage/settings/theme_options/schema.rs`, `opendash-server/src/storage/overrides/theme_policy.rs`, `opendash-server/src/dev_mode/service.rs`, `opendash-server/src/content_render/document_compose.rs`, `opendash-server/src/page/{node_renderer.rs,render.rs}`, `cms/crates/opendash-server/tests/theme/{template_roles_csec,security_fallback,theme_ergonomics,unified_theme_options,trusted_js_svg_enqueue}.rs`.
- **Acceptance Criteria:**
  - `TemplateTrustMode::Trusted` (`trusted_env.rs`) bật `UndefinedBehavior::Lenient`, `{% macro %}`, `{% call %}`, `{% include %}`, `{% extends %}`, `{% block %}`, `{% import %}` (nội bộ file map theme), parameterized `od_part()`, `tojson` (escape `<`/`>`/`&`/`'`/`\/`, giữ nguyên `"` JSON) & `tojson_attr` (HTML-escaped cho `"..."`), `split`/`slice`/`urlencode`/`striptags`/`safe`/`dictsort`/`groupby`/`sum`/`min`/`max`/`items`/`indent`/`wordcount`, `AutoEscape::Html` mặc định và fuel `200_000`.
  - HTML/CSS/Form/Image tự do trong `Trusted`; `validate_safe_css(css, css_rel_path)` chuẩn hóa `./`/`../` trong file CSS của theme và phân tích đúng `data:image/svg+xml`; `document::normalize` nhận HTML5 trusted markup.
  - `ThemeManifest` hỗ trợ `"core_tailwind": false`, metadata chuẩn, `recent_posts_limit` (`1..=24`), auto-discover `assets/**` xuyên suốt `ActiveTheme.effective_assets` + `theme_url_policy` + runtime + dev mode; `valid_theme_asset_path` + `theme_entry_cap_and_allowlist` + `theme_asset_mime` hỗ trợ đầy đủ phần mở rộng mới; `V2_MAX_THEME_ASSET_TEXT_BYTES = 2 MiB` tách biệt với `V2_MAX_TEXT_BYTES` của plugin.
  - `icons/*.svg` được lọc geometry an toàn, dùng chung qua `od_icon()` và `BlockTemplateCache`, và phơi bày qua `GET /api/admin/builder/icons`.
  - Cập nhật test C-SEC cũ (giữ nguyên test `TemplateTrustMode::Untrusted` & `sanitize_richtext`).
- **Rollback:** Revert commit S02; chưa thay đổi SQLite schema.

### Slice S03: Chẩn đoán `file:line:col`, Dev Error Overlay, Folder-Based Themes & Auto-Watch SSE Reload
- **Dependencies:** S02.
- **File Ownership:** `opendash-core/src/theme/diagnostics.rs`, `opendash-server/src/page/cache_types/types.rs`, `opendash-server/src/dev_mode/{mod.rs,service.rs,types.rs,diagnostics.rs,watcher.rs}`, `opendash-server/src/storage/theme/{types.rs,write.rs,read/{folder.rs,activate_revision.rs,list.rs}}`, `opendash-server/src/storage/overrides/candidates/{preview_studio_with_cache_and_locale.rs,preview_diagnostics.rs}`, `opendash-server/src/storage/{backup.rs,restore.rs}`, `opendash-server/src/backup_worker/service/snapshot_exec.rs`, `opendash-server/src/plugin/manager/lifecycle.rs`, `opendash-server/src/template_sec/policy/composition_cache.rs`, `opendash-server/src/routes/themes/{mod.rs,packages_and_overrides/override_if_match.rs,folder_assets.rs}`, `opendash-server/src/routes/public_content/**`, `opendash-server/src/main.rs`, `opendash-server/src/app.rs`.
- **Acceptance Criteria:**
  - `TemplateDiagnostic` (`file:line:col` + `snippet` + `hint`) có mặt trên toàn bộ lỗi manifest, CSS, MiniJinja, JS syntax, `--check-theme`, `--check-plugin`, `studio_preview` (`422` JSON) và `BuilderDiagnostic` (`200`).
  - Dưới Dev Mode tường minh (`--dev` / `--dev-theme`), lỗi render/load trả HTTP `500` **Dev Error Overlay** (không rơi về `CoreFallback` và không lộ snippet cho khách lạ trong production); khởi động với dev theme/plugin lỗi không làm crash tiến trình server.
  - Folder-Based Themes `<site_root>/themes/<slug>/` hiển thị trong `GET /api/admin/themes` (`source_kind: "folder"`, `display_version`, `load_error`), kích hoạt qua `PUT /api/admin/themes/active`, phục vụ `theme_asset` (`folder-<slug>-<12hex>` qua `folder_assets.rs`), cache trong `ThemeCompositionCache`, chạy `functions.js` & `l10n`, an toàn qua Backup/Restore, và được `ensure_default_starter_theme` bảo toàn.
  - Watcher 500ms (`AdmittedMutation`, dừng trên maintenance/shutdown) tự sync DB, clear caches, bump `SiteCacheEpoch` và đẩy sự kiện qua SSE `GET /api/dev/events` để reload trình duyệt.
- **Rollback:** Tắt Dev Mode / revert commit S03; không thêm bảng DB mới.

### Slice S04: Migration `0064` (`author_user_id` & Scoped `template_overrides`), `taxonomies`, Pre-Activate Preview, Graceful Upgrade & Extension Theme Layout
- **Dependencies:** S03.
- **File Ownership:** `cms/migrations/{0064_entry_author_and_override_scope.sql,README.md}`, `opendash-core/src/plugin/routes_actions.rs`, `opendash-server/src/storage/entries/{list_query.rs,fences_and_terms.rs,slug_resolution/translationlinksummary.rs,body_and_refs/{commit_composite_entry_save.rs,forbid_generic_pattern_write.rs,schema_fenced.rs}}`, `opendash-server/src/storage/patterns.rs`, `opendash-server/src/storage/import/read/execute_sample_import_with_cutpoint.rs`, `opendash-server/src/storage/search/{query.rs,tests/migration_and_restore.rs}`, `opendash-server/src/storage/public_content/{entry_lookup.rs,related_entries.rs}`, `opendash-server/src/content_render/{entry_view.rs,entry_author.rs,search_view.rs,page_render.rs,theme_context.rs,tests/tests/{suite_01,unified_field_view_regressions}.rs}`, `opendash-server/src/storage/overrides/{studio_preview.rs,resolve_2axis/resolve_template_2axis_on_connection.rs,candidates/{list_studio_targets.rs,preview_studio_with_cache_and_locale.rs,preview_diagnostics.rs},preview_theme.rs}`, `opendash-server/src/storage/{fields/types.rs,revisions/ref_cache.rs}`, `opendash-server/src/storage/settings/theme_options/{schema.rs,public_resolve.rs}`, `opendash-server/src/storage/theme/read/{activate_revision.rs,graceful_upgrade.rs}`, `opendash-server/src/public_context.rs`, `opendash-server/src/routes/{seo/{mod.rs,preview_query.rs},public_content/**,themes/options_and_import.rs,extensions/{handlers.rs,theme_layout.rs}}`, `cms/sdk/js/opendash.d.ts`, `cms/crates/opendash-server/tests/{theme/theme_options.rs,i18n/locale_registry.rs,content/provider_taxonomy_and_routes.rs}`.
- **Acceptance Criteria:**
  - Migration `0064` chạy sạch giữ nguyên `244 / 256` đối tượng `sqlite_schema` (`+0` net); mọi đường tạo entry của user (gồm `create_entry_with_fence`) ghi `author_user_id` và xuất `entry.author` (`Option<EntryAuthorView>`) trên cả single, archive, loop & search không N+1.
  - `SerializedThemeContext` có `taxonomies` (nạp lười theo `PublicSurfaceInspection`) và `recent_posts_limit` (`1..=24`, cập nhật clamp trong `query_recent_posts`).
  - `template_overrides` dùng `UNIQUE(canonical_target_key, base_theme_scope)` xuyên suốt 14 điểm đọc/ghi Studio & public (kèm copy-on-write khi ghi trên bản fallback `''` và cập nhật `fields/types.rs`, `revisions/ref_cache.rs`); Theme A và Theme B chỉnh cùng `part:header` độc lập không ghi đè hay lỗi `UNIQUE`.
  - `?preview_theme=<revision_id>` trả `401`/`403` `no-store` cho non-Admin, `404` nếu thiếu revision, và render đúng theme/blocks/options cho Admin mà không làm nhiễm `ExtensionRenderCache`.
  - Nâng cấp Theme Option trả `option_warnings` không kẹt `409` và chặn rò rỉ `secret_ref` sentinel; `OdRouteResponse.layout: "theme"` render đầy đủ CSS/header/footer/assets/render-hooks của active theme.
- **Rollback:** Khôi phục backup DB trước `0064` (hoặc giữ cột `author_user_id` + `base_theme_scope` tương thích ngược); revert code S04 không mất bài viết.

### Slice S05: Plugin Logs UI, Theme/Plugin Uninstall (`DELETE`), Admin System Diagnostics, Studio Preview Bridge & Tài liệu
- **Dependencies:** S04.
- **File Ownership:** `opendash-server/src/app.rs`, `opendash-server/src/cache.rs`, `opendash-server/src/i18n.rs`, `opendash-server/src/routes/plugin/{mod.rs,packages_and_lifecycle.rs,settings_and_actions.rs}`, `opendash-server/src/storage/plugin/{write.rs,uninstall.rs}`, `opendash-server/src/routes/themes/{mod.rs,delete.rs}`, `opendash-server/src/storage/theme/read/delete.rs`, `opendash-server/src/routes/operations/{mod.rs,diagnostics.rs}`, `cms/admin/{package.json,scripts/test-studio-ux.mjs}`, `cms/admin/src/{App.tsx,types.ts,api/{client.ts,plugins.ts,themes.ts,operations.ts,builder.ts}}`, `cms/admin/src/features/plugins/{PluginsPanel.tsx,PluginLogsTab.tsx}`, `cms/admin/src/features/themes/{ThemesPanel.tsx,ThemeRevisionActions.tsx}`, `cms/admin/src/features/system/SystemStatus.tsx`, `cms/admin/src/builder/{BuilderEditorCore.tsx,BuilderPreviewFrame.tsx,previewScriptBridge.ts,DiagnosticsBanner.tsx}`, `cms/admin/src/studio/{StudioBlockCatalog.tsx,StudioWorkspace.tsx}`, `cms/l10n/{opendash.pot,vi.po}`, `cms/scripts/open_theme_engine_e2e.py`, `docs/contracts/{CORE_FOUNDATION.md,M5_THEME_TEMPLATES.md,M8_WRITER_INVENTORY.md}`.
- **Acceptance Criteria:**
  - `GET /api/admin/plugins/{id}/logs` (`404` khi thiếu plugin) và tab **Logs** (`PluginLogsTab.tsx`) hoạt động đầy đủ kèm danh sách permissions v3.
  - `DELETE /api/admin/plugins/{id}` và `DELETE /api/admin/themes/{theme_id}` / `revisions/{revision_id}` (qua `AdmittedMutation`, CSRF, Admin, `If-Match`, ConfirmDialog; hỗ trợ `?delete_files=true` cho cả folder theme chưa kích hoạt/lỗi) xóa sạch metadata/KV/logs/projections/secrets/revisions nhưng bảo toàn 100% entries/media/schemas và không làm hỏng `create_backup`.
  - `GET /api/admin/system/diagnostics` & `POST /api/admin/system/cache-clear` (`ExtensionRenderCache::clear`) hoạt động; `SystemStatus.tsx` hiển thị `dev_mode`, `safe_mode`, active hooks, theme assets và nút xóa cache.
  - `StudioBlockCatalog.tsx` render đúng icon từ `schema.icon` + `/api/admin/builder/icons`; `BuilderPreviewFrame.tsx` (`previewScriptBridge.ts`) & `test-studio-ux.mjs` cho phép script tin cậy trong sandbox `null` origin (origin/prefix allowlist + SHA-256 inline hashes) không rò nonce DOM; `BuilderEditorCore.tsx`/`StudioWorkspace.tsx` hiển thị đầy đủ `TemplateDiagnostic` (`422` & `200`); `check-standards.py`, `check-i18n.mjs --strict`, và `M8_WRITER_INVENTORY.md` (gồm xóa nhắc nhở stale `plugin_permissions`/`plugin_hooks`) đạt xanh 100%.
- **Rollback:** Revert UI/route của S05; không ảnh hưởng dữ liệu nội dung hay schema.

---

### Verification Plan

- **Tầng 0 (giữa các Slice S01..S04 — chỉ kiểm biên dịch, không chạy suite nặng):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck` (khi chạm `cms/admin/`)
- **Tầng 1 (1 lần duy nhất sau khi hoàn tất S05 trên `feat/open-theme-engine-and-p0-dx`, trước Bước 6):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py`
  - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
  - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict`
  - `npm --prefix cms/admin run test:fields && npm --prefix cms/admin run test:nav && npm --prefix cms/admin run test:studio-ux`
  - `cargo run --manifest-path cms/Cargo.toml --bin opendash -- --l10n-compile --out /tmp/od-l10n-check` (xác minh `0` chuỗi thiếu)
  - Biên dịch lại AS test WASM (`npm --prefix cms/examples/plugins/sample-plugin exec -- asc sdk/as/test_harness.ts ...` theo [`cms/sdk/README.md`](../../cms/sdk/README.md)) rồi chạy `node cms/sdk/as/test_sdk_v11.mjs`
  - `cargo test --manifest-path cms/examples/plugins/rust-seo-plugin/Cargo.toml --locked`
  - `python3 cms/scripts/run-tests.py --changed` (và chạy đầy đủ các nhóm `theme`, `plugin`, `builder`, `content`, `i18n`, `ops`, `site_media_seo` gồm test `theme-js-starter` `filter:entry/view`)
  - Playwright E2E live browser (`python3 cms/scripts/open_theme_engine_e2e.py`) kiểm chứng **CUJ 1–CUJ 4** (Folder theme + `.woff2` + `fetch` + auto-reload SSE, Dev Error Overlay + Studio `422`/`200` diagnostic + preview script bridge, Pre-activate preview + graceful upgrade + override isolation + theme/plugin `DELETE`, Plugin Logs + System Diagnostics + Backup/Restore plugin intact)
  - `git diff --check` và 1 lượt `/egm-drift-report` trước khi báo cáo Owner.
- **Tầng 2 (theo đợt release hoặc khi Owner yêu cầu):**
  - `python3 cms/scripts/run-tests.py --group all --release`
