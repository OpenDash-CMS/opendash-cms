# Open Theme, Content & Query Freedom (Package 1)

- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner confirmed "duyệt." in chat on 2026-12-05 after Step 3 review of commit `61d9a805c`, và phê duyệt tiếp tục tự chủ merge & triển khai trọn gói 3 Gói trên nhánh [PR #690](https://github.com/thientran2359/opendash-cms/pull/690) (`2026-12-05`).
- **Author:** Orion / Elephant
- **Created:** 2026-12-05
- **Baseline:** `origin/main@bbd00d807` (`v0.1.1`)
- **Related ADRs & Specs:** [ADR-0020 & Amendment 2026-12-05](../decisions/ADR-0020-open-by-default-trusted-extensions.md), [Spec A — Live-Editable Auto-Discovered Themes](live-editable-auto-discovered-themes.md), [Spec B — Theme Builder Ergonomics & Seed](theme-builder-ergonomics-and-seed.md), [AI Theme Authoring & OAuth](mcp-theme-authoring-and-oauth.md), [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md)
- **Migrations:** `0` (zero SQL schema changes; zero new `sqlite_schema` objects — reuses `site_global_option_values` from `0048` with reserved `_`-prefixed keys and optional non-breaking config override on `PortableRuntimeConfigV1`)
- **New Dependencies:** `0` (zero new Cargo crates or npm packages; bundles offline Tailwind CSS v4 browser runtime from existing `tailwindcss@4.1.17` `dist/lib.mjs` using installed `esbuild`)
- **Feature Branch:** `feat/open-theme-content-and-query-freedom`
- **Goldfish Review:** Round 1 & Round 2 targeted verification (`egm-structural`, `egm-design`, `egm-implementation-readiness`, `egm-codebase-details` · 2026-12-05 · commit `61d9a805c`; see [goldfish_review_report.md](reviews/open-theme-content-and-query-freedom/goldfish_review_report.md)).

---

## Overview

Sau khi các PR `#674` (Spec A), `#680` (Spec B) và `#682` (MCP Theme Authoring) mở khóa chỉnh sửa file theme trực tiếp và tự quét template ở root, thực tế sử dụng cho thấy OpenDash CMS vẫn giữ nhiều rào cản từ mô hình Zero-Trust M5/M6 khiến developer, người dùng và AI Agent chưa thể dựng theme, nội dung và bố cục tự do như WordPress / Craft / Payload. Trong lộ trình 3 Gói Nền tảng đã thống nhất với Owner (hướng tới độ mở hoàn toàn và nền tảng chạy plugin cỡ WooCommerce), **Gói 1 (`open-theme-content-and-query-freedom`)** tháo gỡ triệt để các rào cản ở tầng **Theme Engine, Public CSP, Tailwind CSS v4, Studio/Builder Layout, Global Queries và Content HTML**:

1. **Mở hoàn toàn Trusted Theme/Block Engine & cấu hình Public CSP (`Off` mặc định):** Bỏ toàn bộ luật cấm tĩnh C-SEC (HTML/URL/attribute/event/`@import` ngoài/`| safe` block) trên code do Admin cài đặt, giữ kiểm tra cú pháp MiniJinja + chẩn đoán `file:line:col`, bật mặc định `AutoEscape::Html` + `| safe`, hỗ trợ `od_head()`/`od_footer()` qua `{% extends %}`/`{% include %}`, nới ngân sách render, chuyển Public Frontend CSP mặc định sang `Off` (cấu hình được `Off | Permissive | Strict` qua Admin Settings), đồng thời gắn CSP chặt tường minh cho HTML SPA tại `/admin`.
2. **Tailwind CSS v4 Offline Runtime không cần Node build (`tailwind: "runtime"`):** Nhúng sẵn `/assets/opendash-tailwind-runtime.js?v=<hash>` đóng gói từ `tailwindcss@4.1.17` thuần JS (tự động nhận diện `@theme`, `@utility`, class arbitrary khi theme đặt `"tailwind": "runtime"` hoặc HTML chứa `<style type="text/tailwindcss">`), chạy 100% offline trong single binary Rust.
3. **Tự do `<!-- od:layout -->` & mở `core/template-part` trong Page Builder:** Cho phép template viết thuần HTML/MiniJinja chỉ với `{{ od_content() }}` (không bắt buộc `od:layout`) hoặc đặt `<!-- od:layout {"key":"main"} -->` bên trong bất kỳ container / `{% block %}` / `{% if %}`; đồng thời cho phép chèn `core/template-part` vào Page & Entry Builder với giới hạn độ sâu `8` tầng ở cả theme lẫn builder.
4. **Bộ Query & Data Helpers toàn cục + `entry.featured_image`:** Cài sẵn `od_query()`, `od_entry()`, `od_terms()`, `od_menu()`, `od_option()`, `od_site_option()` vào cả Theme Templates lẫn Declarative Blocks (kèm `featured_image` phản chiếu `cover_media` trên `EntryView` và block loop context), tuân thủ chặt bất biến **No-Tx-Across-Render** để không bao giờ deadlock SQLite.
5. **Chế độ `unfiltered_html`, bỏ trần `32 KiB` & Block `core/html`:** Nâng đồng bộ mọi giới hạn payload & trường từ `32 KiB`/`64 KiB`/`200 KiB` lên `4 MiB` (Builder/Studio `8 MiB`, Content API `12 MiB`, Public Doc `16 MiB`), bật mặc định `unfiltered_html_policy = "admin_and_editor"` (cấu hình `admin_and_editor | admin_only | none`) được hậu thuẫn bằng `RichTextNonceTable` post-normalization và kiểm tra vai trò tác giả khi render, bổ sung block gốc `core/html` (`Custom HTML`), và mở rộng `sanitize_richtext` fallback cho đầu vào untrusted.

---

## The Problem

Qua kiểm tra trực tiếp mã nguồn tại `origin/main@bbd00d807`, các điểm nghẽn tồn tại chính xác tại những vị trí sau:

| Vướng mắc thực tế | Vị trí mã nguồn tại `bbd00d807` | Nguyên nhân kỹ thuật |
| :--- | :--- | :--- |
| Theme & Declarative Block vẫn bị C-SEC chặn `href="{{ expr }}"`, `onclick`, `\| safe` trong block, `@import "https://..."`, inline CSS/script | `template_sec/policy/{environment.rs#L193-L437,preview.rs,trusted_loader.rs#L296,block_render.rs#L188,L346,trusted_block_env.rs#L1-L84}`, `template_sec/block_validator.rs#L61-L150`, `template_sec/{css.rs,css_trust.rs#L36-L141}`, `page/render.rs#L230-L276`, `routes/themes/file_editor_validation.rs`, `theme/types.rs#L446`, `dev_mode/service.rs#L483`, `storage/{plugin/write.rs#L19,page/read.rs#L21,L249}` | Đường Trusted vẫn chạy các walker tĩnh C-SEC (`walk_theme_ast_with_url_scopes_for`, `walk_block_ast_sequence`, `validate_template_csec`, `validate_safe_css`), `trusted_block_environment_core` tắt `\| safe`, và plugin block còn chạy `render_plugin_block_csec_with_budget_and_config` thay vì trusted block env. |
| `{{ od_head() }}` và `{{ od_footer() }}` hỏng khi dùng `{% extends %}` / `{% include %}`; chặn markup sau `od_footer()`; chặn attribute trùng / custom tags | `document/full_document.rs#L10-L240`, `document/normalize/{html_scanner.rs#L12-L95,tokenize_and_normalize.rs}`, `document/types.rs#L7` | `prepare_full_document_source` đòi cả `{{ od_head() }}` và `{{ od_footer() }}` xuất hiện literal trên từng file con, `validate_shape` + scan loop lỗi khi có markup sau `od_footer()`, `reject_seo` siết chặt thẻ SEO, `html_scanner` chặn thẻ/attr trùng, và `MAX_PUBLIC_DOCUMENT_BYTES = 4 MiB`. |
| Public Frontend gắn CSP khóa cứng bên thứ 3 trong khi `/admin` HTML chưa có CSP tường minh | `routes/public.rs#L323-L403`, `routes/seo.rs#L116`, `routes/builder.rs#L55-L72,L404`, `routes/public_content/*`, `routes/extensions/*`, `routes/themes/packages_and_overrides/studio_preview.rs`, `state.rs#L89-L93` | `PublicCspPolicy::default()` luôn phát CSP chặt `'self'` across 16 call-sites còn route HTML `routes/builder.rs::builder` chưa gắn header CSP bảo vệ Admin SPA. |
| Theme có class Tailwind tùy biến (`bg-soft-cream`, `aspect-[4/5]`) hoặc `@theme` phải dựng Node build ngoài | `cms/admin/scripts/build-public-tailwind.mjs`, `cms/admin/src/builder/previewScriptBridge.ts#L1-L70`, `opendash-core/src/theme/{declarations.rs#L304-L375,enqueue.rs#L416-L465}`, `routes/builder.rs#L74-L121` | `opendash-tailwind.css` chỉ chứa tập class quét tĩnh lúc build binary, `ThemeManifest` thiếu `tailwind` mode, và `previewScriptBridge.ts` xóa mọi `<script>` ngoài `/assets/opendash-blocks.js`. |
| `<!-- od:layout -->` ép nằm trực tiếp trong `<main>`, không cho lồng trong wrapper / `{% block %}` / `{% if %}`; không hỗ trợ thuần `{{ od_content() }}`; `core/template-part` bị chặn ở Entry/Page Builder | `theme/{layout_regions.rs#L92-L226,source_validation.rs,source_graph.rs#L52-L55,part_sources.rs#L35-L42}`, `storage/overrides/*`, `builtin_blocks/template-part/block.json`, `storage/public_content/entry_lookup.rs#L151-L316`, `storage/builder/context_and_lists/render_entry_builder_preview.rs#L75` | `region_ranges` đòi `elements.last() == Some("main") && controls.is_empty()`; `source_graph` + `inspect_part_slot_in_tx` khóa depth 3 / 32 occurrences; `core/template-part` chỉ cho `["template", "part"]`; `entry_lookup.rs` truyền `None` và `render_entry_builder_preview.rs` khóa `parts` sau `shared_preview.then_some` hoặc truyền `BTreeMap::new()`. |
| Theme & Declarative Blocks không gọi được `od_query`/`od_entry`/`od_terms`/`od_menu`/`od_option`/`od_site_option`; thiếu `featured_image` alias | `template_sec/policy/{composition_cache.rs,preview.rs,block_render.rs}`, `page/{budget_render.rs,node_renderer.rs,blocks_runtime.rs,render.rs,theme_block_context.rs}`, `content_render/{page_render.rs,entry_view.rs,search_view.rs}`, `storage/overrides/preview_samples.rs` | Chưa có read-only DB bridge đồng bộ cho MiniJinja; 8+ render path vẫn giữ SQLite `tx` mở khi render đồng bộ; `EntryView` thiếu `featured_image`. |
| RichText / Builder / JSON payload bị cắt ở `16 KiB`–`768 KiB` và tước HTML ở cả backend lẫn frontend; thiếu `core/html` | `opendash-core/src/{richtext/*,block_schema/mod.rs#L22,builder/types.rs#L18,builder_blocks/tokens/parse.rs,field_schema/spec/limits.rs#L5}`, `routes/entries/types.rs#L34`, `routes/themes/types.rs#L73`, `content_render/entry_body.rs#L5`, `cms/admin/src/` | Nhiều trần kích thước cứng đan xen (`16 KiB`–`768 KiB`) chặn payload >32 KiB; `sanitize_richtext` & TinyMCE xóa `<section>`, `<div>`, `<details>`, `<script>`, `<iframe>`; thiếu `core/html` và thiếu `UnfilteredHtmlPolicy` theo vai trò. |

---

## Goals

1. **Mở tự do hoàn toàn cho Trusted Themes & Declarative Blocks (`S01`):**
   - Gỡ toàn bộ ràng buộc kiểm duyệt AST/HTML/URL/attribute/event/filter/CSS tĩnh trên **Trusted Themes & Theme/Plugin Declarative Blocks**; giữ 5 lớp kiểm soát kỹ thuật thiết yếu (non-empty + anti-marker-spoof, MiniJinja compile diagnostic `file:line:col`, `od_part` DAG `8` tầng, `children_html` check vs `supports_children`, chống `</style` breakout).
   - Giữ `AutoEscape::Html` mặc định và bật `| safe` ở cả theme lẫn declarative blocks (`trusted_environment_base(true)`), đồng thời bổ sung bộ filter Jinja2 tiêu chuẩn (`batch`, `dict`, `select`, `reject`, `selectattr`, `rejectattr`, `map`, `sort`, `unique`, `pprint`, `truncate`, `slugify`, `nl2br`).
   - Hỗ trợ `{{ od_head() }}` và `{{ od_footer() }}` qua `{% extends %}` / `{% include %}`, bỏ lỗi `"Content follows od_footer()."`, đặt `reject_seo = false` khi `allow_trusted_theme_markup == true`, dùng cơ chế **first-attribute-wins** khi có attribute trùng, nâng `TEMPLATE_FUEL_LIMIT = 1_000_000`, `MAX_BLOCK_FUEL_PER_NODE = 100_000`, loop block fuel = `50_000`, `MAX_RENDERED_HTML_BYTES = 8 MiB`, `MAX_PUBLIC_DOCUMENT_BYTES = 16 MiB`, `MAX_RICHTEXT_NONCES_PER_REQUEST = 1024`, `MAX_RICHTEXT_NONCE_REPEATS = 64`, `MAX_HOOKS_PER_REQUEST = 256`.
   - Đặt `PublicCspMode::Off` mặc định (cấu hình `Off | Permissive | Strict` đồng bộ DB + Admin Settings), chuẩn hóa 1 điểm lookup `effective_public_csp_policy` cho tất cả public/preview/extension handlers, và gắn header `Content-Security-Policy` chặt cho HTML `/admin`.
2. **Tailwind CSS v4 Browser Runtime Offline (`S02`):**
   - Đóng gói `/assets/opendash-tailwind-runtime.js?v=<hash>` từ `tailwindcss@4.1.17` (`0` dependency mới) kèm virtual `loadStylesheet` tích hợp `index.css`/`theme.css`/`preflight.css`/`utilities.css` + OpenDash tokens; tự động prepend `@import "tailwindcss";` cho `<style type="text/tailwindcss">` tối giản; chạy đúng trong cả trang public lẫn Studio Preview (`previewScriptBridge.ts`) và tự auto-detect post-nonce `<style type="text/tailwindcss">`.
3. **Tự do bố cục Template (`od:layout` tùy chọn) & `core/template-part` trong Page Builder (`S03`):**
   - Hỗ trợ template thuần HTML/MiniJinja + `{{ od_content() }}` (không đòi `od:layout`) lẫn đặt `<!-- od:layout {"key":"main"} -->` bên trong container / `{% block %}` / `{% if %}` / `{% with %}`; giữ `CsecContentKind::Entry` cho `single`/`page` dù kế thừa layout.
   - Mở `core/template-part` trong Page/Entry Builder (`allowed_contexts: ["*", "!loop_item"]`), thống nhất độ sâu đệ quy `8` tầng (`128` expansions) across `source_graph.rs`, `inspect_part_slot_in_tx`, `render_public_part`, và giải mã đúng parts trên cả `entry_lookup.rs` lẫn `render_entry_builder_preview.rs`.
4. **Truy vấn dữ liệu động tự do & Alias thân thiện (`S04`):**
   - Bổ sung `od_query`, `od_entry`, `od_terms`, `od_menu`, `od_option`, `od_site_option` chạy chung ở Theme Templates lẫn Declarative Blocks với memoization per-request (`64` query cap), projection gọn mặc định (`include_body: false`), giải phóng mọi SQLite tx trước render đồng bộ (**No-Tx-Across-Render**), và `entry.featured_image` đồng bộ với `cover_media`.
5. **`unfiltered_html` Policy, Bỏ trần `32 KiB`, Block `core/html` & Admin UI Sync (`S05`):**
   - Triển khai `UnfilteredHtmlPolicy` (`AdminAndEditor` mặc định, `AdminOnly`, `None`) nhất quán từ DB -> Settings API -> `AuthResponse` (`/auth/login`, `/auth/me`) + `AdminI18nBootstrap` -> Backend Write Validation (tôn trọng role ở mọi đường Entry/Builder/Revision/Import) -> Backend Render (kiểm tra author role qua `author_user_id -> users.role` & bọc sau `RichTextNonceTable` post-normalization) -> Frontend TinyMCE / MixedBodyEditor.
   - Nâng đồng bộ toàn chuỗi trần payload (`4 MiB` / `8 MiB` / `12 MiB` / `16 MiB`) và bổ sung block gốc `core/html` (`Textarea`, plain `<textarea>` UI).

## Non-Goals

- **Phạm vi Gói 2 & Gói 3 (spec riêng, không làm trong Gói 1):** Warm Worker Pool cho JS/Wasm plugin, SQLite table API `od.db`, bỏ `ERR_MIXED_WRITE_SCOPE`, Clean HTTP Plugin Routes (`Set-Cookie`, `302`, custom headers, binary), `od.mail.send`, `od.crypto`, Admin Plugin Code Editor/MCP, Custom Plugin Admin Pages, Editor Metaboxes, Customer role, và Plugin Fallback Template Hierarchy.
- **Không thêm SQL Migration (`0` migration):** Không thay đổi `sqlite_schema`; giữ nguyên ngân sách schema `<= 1024`. Cấu hình mới dùng cặp bảng `site_global_option_values` (`0048`, khóa nội bộ `_public_csp_mode` & `_unfiltered_html_policy`) kết hợp optional runtime override trong `config/site.json`.
- **Không hạ chuẩn bảo mật Auth/Visitor/Filesystem:** Tiếp tục bắt buộc Session + RBAC + CSRF trên `/api/admin/*`, Scope/Token guard trên `/api/v1/*` và `/mcp`, Auto-escape + `validate_template_csec` / `sanitize_richtext` + RateLimit/Honeypot trên Contact/Search/Public POST, và bảo vệ chống path-traversal/symlink + Safe Mode.

## Open Questions

Không có câu hỏi mở — Owner đã phê duyệt toàn diện lộ trình mở CMS 3 Gói và các lựa chọn mặc định cho Gói 1 trong phiên trao đổi ngày 2026-12-04/2026-12-05.

---

## Alternatives Considered

| Chủ đề quyết định | Phương án đã cân nhắc | Lựa chọn chốt & Lý do |
| :--- | :--- | :--- |
| **Lưu trữ cấu hình `PublicCspMode` & `UnfilteredHtmlPolicy`** | (A) Tạo migration `0076` thêm cột vào bảng DB.<br>(B) Đưa trực tiếp làm trường bắt buộc vào `PortableRuntimeConfigV1` (`backup.rs`).<br>(C) Lưu trong `site_global_option_values` (`0048`) với khóa `_`-prefixed (`_public_csp_mode`, `_unfiltered_html_policy`) kết hợp optional `#[serde(default, skip_serializing_if = "Option::is_none")]` trong `PortableRuntimeConfigV1`. | **Chọn (C).** Giữ `0` SQL migration (bảo toàn schema budget), giữ `PortableRuntimeConfigV1` (`#[serde(deny_unknown_fields)]`) tương thích 100% với archive backup cũ lẫn mới khi không ghi cấu hình tay, vẫn được backup/restore theo SQLite snapshot, và hỗ trợ `recovery_safe_mode` override cứng an toàn khi khẩn cấp. |
| **Kiến trúc Tailwind CSS v4 không cần Node** | (A) Gọi tiến trình Node CLI bên ngoài khi lưu theme.<br>(B) Dùng lại chính `tailwindcss@4.1.17` (`dist/lib.mjs`, 0 Node imports) đóng gói bằng `esbuild` thành IIFE browser runtime + virtual `loadStylesheet`. | **Chọn (B).** Giữ bất biến single-binary Rust 100% offline không phụ thuộc Node.js trên máy cài CMS, hỗ trợ class sinh động trên JS client & Studio Live Preview tức thì qua `MutationObserver`, không tốn thêm npm/Cargo dependency. |
| **Pipeline xuất `unfiltered_html` & `core/html`** | (A) Cho HTML thô từ entry/block đi thẳng vào `finalize_full_document` và `deduplicate_stylesheets`.<br>(B) Bọc HTML đã qua `validate_unfiltered_html` (và kiểm author role) bằng `OD_RICHTEXT_<32hex>` nonce trong `RichTextNonceTable` và chỉ mở khóa tại `finalize_document_richtext` sau `finalize_full_document`. | **Chọn (B).** JS chuỗi `"<!--"` hoặc `"</html>"` trong bài viết không thể làm sập tokenizer `full_document`/`deduplicate_stylesheets` thành HTTP `500`, đồng thời ngăn mọi HTML bài viết chui nhầm vào vùng `<head>` hoặc giả mạo nonce nội bộ `OD_*`. |
| **Tách `TemplateQueryBridge` khỏi Transaction** | (A) Dùng pool connection thứ hai ngay khi đang mở `Transaction`.<br>(B) Bắt buộc **No-Tx-Across-Render**: đọc DB + `tx.commit().await?` xong hoàn toàn rồi mới vào render MiniJinja đồng bộ. | **Chọn (B).** Với SQLite WAL và test `sqlite::memory:` / `BEGIN IMMEDIATE` (`mutate_entry_builder.rs`), mở query song song trong khi giữ transaction là nguyên nhân gây deadlock/pool starvation; hoàn tất reads & commit trước render loại bỏ lỗi tận gốc trên cả server lẫn `#[tokio::test]`. |

---

## Non-Functional Requirements

- **Hiệu năng & Bộ nhớ:**
  - `TemplateQueryBridge` giới hạn `64` queries / request (`query_count`), memoize trùng khóa query trong 1 request, mặc định `include_body: false` trong `od_query` để tránh copy hàng MiB RichText khi theme chỉ dựng thẻ card danh sách, và giới hạn `limit` tối đa `100` bản ghi/lần gọi.
  - `/assets/opendash-tailwind-runtime.js?v=<sha256_short>` gắn `ETag` + `If-None-Match` (`304 Not Modified`) + `Cache-Control: public, max-age=31536000, immutable`; giữ size bundle sau gzip trong ngân sách `< 300 KiB` (hoặc kiểm soát trần tĩnh rõ ràng trong `build-public-tailwind-runtime.mjs`).
- **Bảo mật & Mô hình Tin cậy (Explicit Security Trade-offs):**
  - **Trade-off `AdminAndEditor` trên Shared Origin (`/admin`):** Vì OpenDash cài mặc định `UnfilteredHtmlPolicy::AdminAndEditor`, nếu một tài khoản `Editor` chủ ý nhúng `<script>` vào nội dung được render và lừa `Admin` xem preview/trang công khai trên cùng origin, script của `Editor` chia sẻ origin với `/auth/me` (nơi trả `csrf_token` cho session hiện tại). **Rào chắn đi kèm:** (1) Mọi quyền quyết định dùng HTML gốc hay sanitize đều hiển thị minh bạch trên Admin UI và Owner có thể chuyển 1 click sang **`Admin Only`** (tự động cô lập bài `Editor` cả lúc lưu lẫn lúc render dựa theo `author_user_id -> users.role`) hoặc **`Disabled`**; (2) Route HTML SPA `/admin` luôn gắn header CSP riêng tách biệt hoàn toàn với `PublicCspMode::Off` trên public frontend; (3) Mọi đường visitor untrusted (`contact`, `?s=`, public forms) và `Recovery Safe Mode` luôn ép chặt sanitizer + `Strict` CSP.
- **Tài nguyên, Biên dịch & Chuẩn Repo:**
  - Mọi file nguồn mới/sửa trong `cms/` tuân thủ nghiêm ngặt `<= 600` LOC (`check-standards.py` ratchet); mọi SQLite query nằm 100% trong `cms/crates/opendash-server/src/storage/`; `opendash-core` thuần Rust không I/O/HTTP/SQL; `0` migration; `0` dependency mới.

---

## Critical User Journeys (CUJs)

### CUJ 1: Author Theme viết HTML5/CSS/JS/MiniJinja tự do dùng Layout kế thừa & bên thứ 3 không bị chặn
- **Given:** Theme sử dụng `layouts/base.html` chứa `{{ od_head() }}`, `{{ od_footer() }}`, `<script src="https://cdn.example.com/app.js"></script>`, `<style>@import url("https://fonts.googleapis.com/css2?family=Inter&display=swap"); body { scroll-behavior: smooth; }</style>`, và `single-product.html` viết `{% extends "layouts/base.html" %}{% block content %}<button onclick="trackClick('{{ entry.slug }}')"><a href="{{ entry.fields.cta_url }}">{{ entry.title | safe }}</a></button><iframe src="https://www.youtube.com/embed/demo"></iframe>{{ od_content() }}{% endblock %}` (không dùng `od:layout`).
- **When:** Developer chạy `opendash check theme` và mở URL public trên trình duyệt ở cấu hình mặc định.
- **Then:**
  - `check theme` báo `"ok": true`, trình duyệt nhận response `200 OK` **không kèm header `Content-Security-Policy` chặn bên thứ 3** (`PublicCspMode::Off`), render trọn vẹn `od_head()` + `od_footer()` + `od_content()` + markup tương tác, trong khi `/admin` vẫn giữ nguyên header CSP bảo vệ riêng.
  - Nếu cố tình gõ sai cú pháp MiniJinja trong `single-product.html` hoặc `render.html` của custom block, hệ thống vẫn báo `422` kèm `diagnostics[]` có `file:line:col` và `snippet`.

### CUJ 2: Dùng Tailwind CSS v4 trực tiếp trên mọi Theme mà không cần cài Node.js hay chạy build step
- **Given:** Theme khai báo `"tailwind": "runtime"` trong `theme.json` (hoặc đặt `<style type="text/tailwindcss">@theme { --color-soft-cream: #f5f0e6; }</style>` trong HTML / `core/html`) và dùng các class tùy biến như `bg-soft-cream`, `aspect-[4/5]`, `lg:grid-cols-[7fr_5fr]`.
- **When:** Theme được kích hoạt trên single binary `opendash` (máy không cài Node.js) và mở trang công khai hoặc Studio Live Preview iframe.
- **Then:** HTML tự động nạp `<script src="/assets/opendash-tailwind-runtime.js?v=..."></script>` (kể cả trong Studio Preview và kể cả khi `<style type="text/tailwindcss">` nằm trong `core/html`), compile CSS ngay tại trình duyệt từ DOM hiện tại và tự cập nhật khi DOM thay đổi.

### CUJ 3: Theme/Block tự do đặt `od:layout`, chèn `core/template-part` vào Page Builder và gọi `od_query()`
- **Given:** Một page template đặt `<!-- od:layout {"key":"main"} -->` bên trong `{% block content %}<div class="container">...</div>{% endblock %}`, Page Builder của Page `Home` chèn `core/template-part` (`part_key: "featured-banner"`) và một custom block gọi `{% set tours = od_query("tour", limit=4, sort="menu_order_asc", taxonomy="region", term="north") %}` cùng `{{ od_image(t.featured_image, "100vw", "w-full") }}`.
- **When:** Mở Page `Home` ở public route lẫn Studio Preview / Builder Preview (và khi Admin bấm Save Page Builder).
- **Then:** Template parse được vùng `od:layout`, Page `Home` render đúng nội dung `featured-banner` part (tối đa `8` tầng đệ quy), `od_query` trả về 4 tour đã hydrate đầy đủ `fields`, `terms`, `featured_image`, `cover_media`, không deadlock SQLite trên `BEGIN IMMEDIATE` hay read tx, và dùng cache per-request.

### CUJ 4: Soạn bài viết / Landing HTML dài (`> 32 KiB`, có `<section>`, `<details>`, `<iframe>`, `class`, `<script>`) và chuyển đổi cấu hình An toàn
- **Given:** `Admin` hoặc `Editor` đăng nhập vào Admin Editor hoặc dùng REST API lưu `page`/`post` chứa RichText dài `150 KiB` (hoặc thêm block `core/html` trong Builder dùng plain `<textarea>`) gồm `<section class="promo-band"><details open><summary>FAQ</summary><iframe src="https://maps.google.com/..."></iframe></details></section>`.
- **When:** Lưu và xem public page; sau đó Admin đổi Settings → General sang **Public CSP = Strict** và **Unfiltered HTML = Admin Only**.
- **Then:**
  - Khi `UnfilteredHtmlPolicy::AdminAndEditor`, toàn bộ HTML & class được giữ nguyên vẹn cả khi lưu qua TinyMCE lẫn API, truyền qua `OD_RICHTEXT_` nonce sau `finalize_full_document`, và render nguyên vẹn ra public HTML.
  - Khi đổi sang `AdminOnly`, tài khoản `Admin` vẫn giữ nguyên HTML trong khi bài viết do `Editor` tạo/sửa tự động chuyển về `sanitize_richtext` cả khi `Editor` lưu mới lẫn khi render bài của `Editor` (nhưng vẫn cho phép `Editor` sửa các field metadata khác mà không làm mất HTML cũ của `Admin`), đồng thời Public HTML phát header `Content-Security-Policy` đúng cấu hình `Strict`.

---

## Technical Plan (Architecture)

### 1. Gỡ tường lửa C-SEC tĩnh trên Trusted Theme/Block, `od_head`/`od_footer` qua Loader & Public CSP (`S01`)

#### 1.1. Phân tách rạch ròi Trusted Extensions vs Untrusted Inputs trong `template_sec`
- **Bảo toàn API untrusted hiện có:** Giữ nguyên hành vi của `validate_template_csec`, `validate_template_csec_with_theme_urls`, `validate_template_csec_with_usage_flags`, `render_csec`, `render_csec_with_config`, `render_csec_with_images_and_config`, `validate_safe_css` cho các caller/unit test untrusted và đầu vào từ khách vãng lai.
- **Mở khóa toàn bộ call-site Trusted Theme & Declarative Block (`Theme` + `Plugin`):**
  - Tách cặp hàm tường minh cho **Trusted Theme & Declarative Blocks**:
    - Trong `template_sec/policy/environment.rs` (`validate_and_compile_csec_composition_with_loader`, `compile_trusted_composition_source`), `template_sec/policy/preview.rs` (`preview_composition_sites`, `#L288` bỏ `validate_html_and_css_context`), `template_sec/policy/composition_cache.rs#L323` (thay `validate_html_and_css_context` bằng `validate_trusted_rendered_style_tags(&shell)` chỉ chống `</style` breakout), `template_sec/policy/trusted_loader.rs#L296,#L504` (bỏ `walk_theme_ast_with_url_scopes_for` và `validate_html_and_css_context`), `template_sec/policy/block_render.rs#L185,#L344,#L346` (dùng `validate_block_template_trusted*`, thay `validate_html_and_css_context` trên output tin cậy bằng `validate_trusted_rendered_style_tags`, cập nhật chuỗi lỗi `1024/request` và `8 MiB`), `template_sec/block_validator.rs` (`validate_block_template_trusted_with_policy` cho active theme/plugin declarative blocks, giữ `validate_block_template_csec` nguyên vẹn nếu giữ cho test untrusted hoặc cập nhật kỳ vọng rõ trong bảng test), `template_sec/policy/trusted_block_env.rs` (`trusted_environment_base(true)` bật `| safe`), `template_sec/css_trust.rs#L36-L141` + `template_sec/css.rs` (giữ `css.rs <= 600` LOC bằng cách đặt logic trusted CSS trong `css_trust.rs`, còn các caller untrusted giữ nguyên `validate_html_and_css_context`), `template_sec/composition/url_and_css.rs`.
    - Mở đồng bộ tất cả call-site kiểm tra file theme/plugin/page: `page/render.rs#L230-L276` (`render_plugin_block_csec_with_budget_and_config` nâng cấp dùng `trusted_block_environment_core` + `validate_block_template_trusted` để Plugin Declarative Blocks hoạt động đồng nhất với Theme Blocks!), `routes/themes/file_editor_validation.rs#L326,L382,L441`, `theme/types.rs#L446`, `dev_mode/service.rs#L483`, `storage/plugin/write.rs#L19`, `storage/page/read.rs#L21,L249`.
  - **Giữ đúng 5 kiểm tra an toàn kỹ thuật thực dụng cho Trusted Theme & Block:**
    1. Từ chối source rỗng hoặc chứa giả mạo bất kỳ marker/nonce nội bộ nào (`CONTENT_SLOT_TOKEN`, `"OD_CONTENT_"`, `BLOCK_RICHTEXT_NONCE_PREFIX`, `BLOCK_CHILDREN_NONCE_PREFIX`, `ICON_NONCE_PREFIX`, `IMAGE_NONCE_PREFIX`, `HOOK_NONCE_PREFIX`, `PREVIEW_PART_NONCE_PREFIX`, `FULL_HEAD_MARKER`, `FULL_FOOTER_MARKER`, `HEAD_END_MARKER`).
    2. Parse và biên dịch thật qua MiniJinja `Environment` (cài sẵn `install_trusted_loader` với `loader_templates`) để bắt lỗi cú pháp/filter/tag ngay lúc `check theme` hoặc Save trong Code Editor và trả `TemplateDiagnostic` có `file:line:col` + `snippet`.
    3. Trích xuất và kiểm tra DAG `od_part("<literal>")` (`MAX_COMPOSITION_PART_DEPTH = 8`, `MAX_COMPOSITION_EXPANSIONS = 128`, phát hiện cycle, kiểm tra `od_content()` không vượt quá 1 lần).
    4. Trên Declarative Block `render.html`, báo lỗi nếu `children_html` được dùng khi `!supports_children`, và đếm `has_search_form` cho metadata route.
    5. Trong inline `<style>...</style>` của HTML không chứa `</style` breakout thô.
  - **Nâng cấp bộ lọc chuẩn trong `template_sec/policy/trusted_env.rs`:** Bổ sung `batch`, `dict`, `select`, `reject`, `selectattr`, `rejectattr`, `map`, `sort`, `unique`, `pprint`, `truncate`, `slugify`, `nl2br` chuẩn Jinja2.
  - **Nới ngân sách render (`template_sec/policy/types.rs`, `template_sec/composition/mod.rs`, `block_render.rs#L188`):** `TEMPLATE_FUEL_LIMIT = 1_000_000`, `MAX_BLOCK_FUEL_PER_NODE = 100_000`, loop block fuel = `50_000`, `MAX_RENDERED_HTML_BYTES = 8 * 1024 * 1024` (cập nhật toàn bộ chuỗi báo lỗi `"512 KiB"` -> `"8 MiB"`), `MAX_RICHTEXT_NONCES_PER_REQUEST = 1024`, `MAX_RICHTEXT_NONCE_REPEATS = 64`, `MAX_HOOKS_PER_REQUEST = 256`.

#### 1.2. Hỗ trợ `od_head()` / `od_footer()` qua `{% extends %}` / `{% include %}` & `document/` Mở
- **Pipeline Ordering chống sập Document Normalizer (`B1`):** Mọi nội dung `unfiltered_html` / `core/html` từ Entry/Builder được giữ dưới dạng nonce `OD_RICHTEXT_<32hex>` trong `RichTextNonceTable` đi xuyên qua `composition_cache` -> `compose_document_with_seo_with_assets` -> `finalize_full_document` -> `deduplicate_stylesheets` -> `apply_render_hooks_to_document` và **chỉ được thay thế thành HTML thực tại bước `finalize_document_richtext`** (chạy trong vùng `HtmlScanState::Body` an toàn). Nhờ vậy chuỗi JS `"<!--"` hay `"</html>"` bên trong entry không bao giờ làm `full_document::validate_shape` hay `tokenize_with_policy` báo HTTP `500`.
- **Hỗ trợ kế thừa layout trong `document/full_document.rs` & `template_sec/policy/{composition_cache.rs,preview.rs}`:**
  - Nếu template root có literal `{{ od_head() }}` và `{{ od_footer() }}`: dùng `prepare_full_document_source` thay sang `FULL_HEAD_MARKER` / `FULL_FOOTER_MARKER`.
  - Nếu template root chứa `{% extends ` hoặc `{% include `: bỏ kiểm tra literal trên file con, đồng thời cài **`od_head()`** và **`od_footer()`** làm MiniJinja function trong `composition_cache.rs` & `preview.rs` (trả `Value::from_safe_string(FULL_HEAD_MARKER)` / `FULL_FOOTER_MARKER` với atomic single-call guard per render), rồi chạy `finalize_full_document(...)` lên HTML *sau khi render*.
  - Trong `document/full_document.rs`:
    - Xóa kiểm tra `"Content follows od_footer()."` tại **cả** `validate_shape` (`L108`) **lẫn** vòng lặp scan (`L177, L187`), cho phép `<script>`, modal, analytics đặt sau `{{ od_footer() }}` trước `</body>`.
    - Đặt `reject_seo = !options.allow_trusted_theme_markup` (tức đặt `reject_seo = false` khi `allow_trusted_theme_markup == true`, cho phép theme tự do dùng `<meta>`/`<title>`/`<link rel="canonical">` tùy biến mà vẫn giữ nguyên hành vi chặt cho unit test untrusted).
  - Trong `document/types.rs` & `document/normalize/{html_scanner.rs,tokenize_and_normalize.rs}`:
    - Nâng `MAX_PUBLIC_DOCUMENT_BYTES` từ `4 MiB` lên `16 * 1024 * 1024` (`16 MiB`).
    - Khi `allow_trusted_theme_markup == true`: `is_forbidden_tag` trả `false` (hỗ trợ mọi thẻ HTML5/custom), `parse_attributes` áp dụng **first-attribute-wins** (bỏ qua attribute trùng lặp về sau giống chuẩn HTML5 tokenizer thay vì trả Err 400 `"duplicate_attribute"`), và `validate_media_element_attrs` chấp nhận `data:`, `blob:`, relative path và mọi URL `http(s)://` hợp lệ (vẫn giữ guard `/api/admin/media/` khi `!allow_admin_media_preview`).

#### 1.3. Public CSP Mode (`Off` mặc định), `/admin` Strict CSP & Chống xung đột Schema (`0` SQL migration)
- **`cms/crates/opendash-core/src/runtime_policies.rs` *(mới, `<= 140` LOC)* & `backup.rs`:**
  - Định nghĩa `PublicCspMode { #[default] Off, Permissive, Strict }` và `UnfilteredHtmlPolicy { #[default] AdminAndEditor, AdminOnly, None }` kèm `#[serde(rename_all = "snake_case")]`.
  - Trên `PortableRuntimeConfigV1` (`backup.rs`, giữ `<= 600` LOC): thêm `#[serde(default, skip_serializing_if = "Option::is_none")] pub public_csp_mode: Option<PublicCspMode>` và `pub unfiltered_html_policy: Option<UnfilteredHtmlPolicy>`. Do mặc định là `None` (không serialize ra JSON), 100% file backup & `config/site.json` cũ/mới tiếp tục tương thích hai chiều dù `PortableRuntimeConfigV1` có `#[serde(deny_unknown_fields)]`.
- **Đồng bộ DB không cần Migration (`storage/settings/runtime_policies.rs` *mới, `<= 220` LOC*):**
  - Lưu vào bảng **`site_global_option_values`** (`0048_global_site_options.sql`) với 2 khóa `"_public_csp_mode"` và `"_unfiltered_html_policy"`. Mọi khóa bắt đầu bằng `_` đều bị lọc khỏi API `site_options` công khai.
  - Precedence giải quyết hiệu lực: nếu `recovery_safe_mode == true` → ép `(PublicCspMode::Strict, UnfilteredHtmlPolicy::None)`; ngược lại ưu tiên giá trị DB `site_global_option_values` (nếu có) → giá trị config `PortableRuntimeConfigV1` (nếu `Some`) → mặc định (`PublicCspMode::Off`, `UnfilteredHtmlPolicy::AdminAndEditor`).
- **Header CSP tường minh (`routes/public_csp.rs` *mới, `<= 180` LOC* + `routes/builder.rs`):**
  - **`Off`:** không phát header `Content-Security-Policy`; giữ `X-Content-Type-Options: nosniff`, `Cache-Control: no-store`, `Referrer-Policy`.
  - **`Permissive`:** `"default-src * data: blob: 'unsafe-inline' 'unsafe-eval'; script-src * data: blob: 'unsafe-inline' 'unsafe-eval'; style-src * data: blob: 'unsafe-inline'; img-src * data: blob:; font-src * data: blob:; frame-src * data: blob:; connect-src * ws: wss:; object-src 'self'; base-uri 'self'"`.
  - **`Strict`:** giữ nguyên header `'self'` + `csp_extra_*_origins`.
  - **Chuẩn hóa 1 điểm lookup:** Tất cả handlers public, SEO, preview, sitemap, extension đều nhận `PublicCspPolicy` đã hydrate effective mode từ DB (`routes/public.rs`, `routes/seo.rs`, `routes/builder.rs`, `routes/public_content/{types.rs, index_home_render.rs, pages_and_render.rs, taxonomy_render.rs, search_render.rs, html_sitemap.rs, assets_and_sitemap/{enqueued_for_route.rs, render_entry_response_with_cache.rs}}`, `routes/extensions/{mod.rs, handlers.rs}`, `routes/themes/packages_and_overrides/studio_preview.rs`, `routes/api_v1/themes_preview.rs`, `routes/mcp_http/tools_theme_lifecycle.rs`, `state.rs`).
  - **`/admin` Strict CSP (`routes/builder.rs::builder`) & `BuilderPreviewFrame.tsx` Opaque-Origin Compatibility:** Vì `BuilderPreviewFrame.tsx#L118-L132` render Studio/Builder preview bằng `<iframe sandbox="allow-scripts" srcDoc=...>` (opaque `null` origin không khớp `'self'`), route HTML SPA `/admin` resolve tường minh `<self_origin>` từ `RuntimeConfigV1` / `Host` đã kiểm chứng và phát header: `"default-src 'self' <self_origin>; script-src 'self' <self_origin> 'unsafe-inline' blob:; worker-src 'self' <self_origin> blob:; connect-src 'self' <self_origin>; style-src 'self' <self_origin> 'unsafe-inline' blob: https:; img-src 'self' <self_origin> data: blob: https: http:; media-src 'self' <self_origin> data: blob: https: http:; font-src 'self' <self_origin> data: https:; frame-src 'self' <self_origin> https:; object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'"` + `X-Frame-Options: DENY`. Đồng thời cập nhật `<meta http-equiv="Content-Security-Policy">` trong `cms/admin/src/builder/BuilderPreviewFrame.tsx#L118-L132` mở passive `https:` (`style-src`/`img-src`/`media-src`/`font-src`/`frame-src`) trong khi vẫn giữ `script-src` chỉ cho SHA-256 bridge + allowlist runtime URLs, `object-src 'none'`, `base-uri 'none'`, `form-action 'none'`.

---

### 2. Offline Zero-Node Tailwind CSS v4 Browser Runtime (`S02`)

- **Cơ chế hoạt động của `cms/admin/src/public-tailwind-runtime/index.ts` & `scripts/build-public-tailwind-runtime.mjs`:**
  - `tailwindcss@4.1.17` (`dist/lib.mjs`, 0 Node imports) **yêu cầu** callback `loadStylesheet(id, base)` khi gọi `compile(cssText, { loadStylesheet })`. Script build đọc trực tiếp `tailwindcss/{index.css,theme.css,preflight.css,utilities.css}` + CSS base OpenDash (`:root` `--od-token-*`, `@theme`, `.od-section`, `.od-prose`) và nhúng thành map ảo `VIRTUAL_STYLESHEETS` trong bundle.
  - Nếu `<style type="text/tailwindcss">...</style>` do author viết thiếu `@import "tailwindcss"`, runtime tự prepend `@import "tailwindcss";` + base OpenDash tokens trước khi gọi `compile(...)` nên author chỉ cần viết `@theme { --color-soft-cream: #f5f0e6; }` là chạy ngay.
  - Đóng gói bằng `esbuild` sẵn có (`platform: 'browser', format: 'iife', target: 'es2020', minify: true`) ra `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js`, kèm size guard kiểm tra chặt khi build.
  - Trên trình duyệt:
    1. Chạy pass khởi tạo đồng bộ ngay khi parser gặp script (hoặc lắng nghe `DOMContentLoaded` khi thẻ `<script>` ở `<head>` chạy trước khi `<body>` xong DOM), đồng thời đăng ký `MutationObserver` trên `document.documentElement` debounce qua `requestAnimationFrame` cho node mới, đổi `class`, hoặc thay đổi `<style type="text/tailwindcss">`.
    2. Cache compiled stylesheet theo hash nội dung `<style type="text/tailwindcss">` và chỉ gọi `compiler.build(newCandidates)` tăng dần (incremental) để tránh lag khi DOM thay đổi trong Studio Preview.
    3. Xuất `window.__odTailwindRuntime = { rebuild }`.
- **Tích hợp Server, `ThemeManifest`, Studio Preview & Post-Nonce Auto-Detect:**
  - `opendash-core/src/theme/{declarations.rs, enqueue.rs}`: thêm `ThemeTailwindMode { Core, Runtime, None }` và `pub tailwind: Option<ThemeTailwindMode>` trên `ThemeManifest`. `resolve_enqueued_assets` resolve `tailwind_mode = manifest.tailwind.unwrap_or(if manifest.core_tailwind { Core } else { None })` và ép **`include_core_tailwind = tailwind_mode == ThemeTailwindMode::Core`** (tránh nạp thừa `opendash-tailwind.css` khi theme dùng `Runtime`). Cập nhật đầy đủ literal `ThemeManifest` trong `theme/tests/tests/{suite_01.rs, mod.rs}`.
  - `builtin_themes/mod.rs` & `routes/builder.rs::serve_asset`: phục vụ `/assets/opendash-tailwind-runtime.js?v=<sha256_short>` với `text/javascript; charset=utf-8`, `ETag`, xử lý `If-None-Match` trả `304 Not Modified`, và `Cache-Control: public, max-age=31536000, immutable`.
  - `content_render/document_integrations.rs`: đặt `<script src="/assets/opendash-tailwind-runtime.js?v=..."></script>` ngay trong `<head>` khi `tailwind_mode == Runtime`.
  - **Auto-detect post-nonce (cả Public lẫn Studio/Builder Preview):** Tạo helper dùng chung `content_render::inject_tailwind_runtime_if_needed(html: String) -> String` gọi ngay **sau** `finalize_document_richtext` tại cả tuyến public (`content_render/document_compose.rs`, trước `finalize_document_blocks_js`) lẫn 3 tuyến preview không gọi `finalize_document_blocks_js` (`storage/overrides/candidates/preview_studio_with_cache_and_locale.rs#L524`, `storage/overrides/candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs#L292`, `storage/builder/read_and_preview/entry_builder_snapshot.rs#L360`): nếu HTML sau khi mở khóa `core/html` & `unfiltered_html` chứa `<style type="text/tailwindcss"` mà chưa nạp `/assets/opendash-tailwind-runtime.js`, tự chèn thẻ `<script>` ngay trước `</head>`.
  - `cms/admin/src/builder/previewScriptBridge.ts`: mở rộng `isTrustedScriptSrc` cho phép `/assets/opendash-tailwind-runtime.js` (kèm `?v=...`) chạy trong iframe Studio Live Preview giống `/assets/opendash-blocks.js`.

---

### 3. Nới lỏng `<!-- od:layout -->`, Template thuần `{{ od_content() }}` & Mở `core/template-part` trong Page Builder (`S03`)

#### 3.1. `theme/layout_regions.rs` & Optional Layout Region across all Studio/Override Callers
- Thêm `parse_optional_layout_region(...) -> Result<Option<ParsedLayoutRegion>, LayoutSourceError>` và `replace_optional_layout_region(...) -> Result<Option<String>, LayoutSourceError>`.
- **Quy tắc `region_ranges(source)`:**
  - Không có `<!-- od:layout` và `<!-- /od:layout` -> trả `Ok(None)`.
  - Có `<!-- od:layout`: cho phép đặt bên trong **bất kỳ container HTML hợp lệ nào** (`<main>`, `<div>`, `<section>`, `<article>`, `<body>`, hoặc root template con bên trong `{% block content %}` / `{% if %}` / `{% with %}`); chỉ từ chối nếu đặt trong rawtext (`<script>`, `<style>`, `<textarea>`, `<title>`), trùng/lồng 2 cặp `od:layout`, header JSON sai / `key != "main"`, hoặc comment khối MiniJinja bị cắt ngang bất cân xứng.
- **Xử lý ở toàn bộ call-sites:**
  - `theme/source_validation.rs`: dùng `parse_optional_layout_region`; khi `None` vẫn giữ `CsecContentKind::Entry` cho template `single*`/`page*` (để bảo đảm render `od_content()` đúng 1 lần khi compile cả `extends` + child) và `CsecContentKind::Index` cho archive/home/index.
  - `theme/source_graph.rs#L52,L55`, `theme/part_sources.rs#L35-L42`, `storage/overrides/part_sources.rs#L235`: nâng nhất quán giới hạn `depth >= 8` (tối đa `8` tầng) và `count > 128`.
  - `storage/overrides/{root_render.rs, public_render.rs#L104, resolve_2axis/resolve_template_2axis_on_connection.rs#L154,158,302}`: khi `parse_optional_layout_region` là `None` và không có override DB, truyền `slot` trực tiếp vào `render_public_theme_segment` cùng `TemplateQueryBridge`.
  - `storage/overrides/{studio_preview.rs#L431-L500, template_document.rs, template_edit_policy.rs#L162,239, preview_document.rs, preview_edit_context.rs#L97,141,175, preview_context.rs, surface_inspection.rs, part_usage.rs, candidates/list_studio_targets.rs}` (`push_studio_target_item`) & `routes/themes/packages_and_overrides/studio_preview.rs`: khi target template không có `od:layout`, trả rõ `document: None`, `editable: false`, cùng diagnostic thân thiện thay vì crash HTTP 400.

#### 3.2. Mở `core/template-part` trong Page & Entry Builder
- `builtin_blocks/template-part/block.json`: đổi `"allowed_contexts": ["template", "part"]` -> `"allowed_contexts": ["*", "!loop_item"]`; kiểm tra `opendash-core/src/builder/validation/checks.rs#L334-L342` để tương thích đầy đủ khi đặt trong Entry/Page Builder.
- Giải mã `parts: BTreeMap<String, String>` và nâng trần depth = `8` / expansions = `128` tại cả 2 pipeline thực tế:
  1. **Public Entry/Page Builder (`storage/public_content/entry_lookup.rs#L151-L316` & `storage/overrides/resolve_2axis/render_public_builder.rs`):** Trích xuất mọi `part_key` được tham chiếu bởi `BuilderDocument` (gồm part lồng nhau qua `document_parts_and_slot_count_with_schemas`), render bằng `render_public_part` (đọc Studio DB override trước rồi fallback `active.parts`), và truyền `Some(&parts)` thay vì `None` vào `page::render_builder_with_budget`.
  2. **Builder Preview & Save Validation (`storage/builder/context_and_lists/render_entry_builder_preview.rs`, `storage/builder/read_and_preview/{entry_builder_snapshot.rs, mutate_entry_builder.rs}`, `storage/revisions/restore_preflight.rs`):** Truyền `themes_root: Option<&Path>` / active theme context vào `render_entry_builder_preview`, gỡ bỏ gate `shared_preview.then_some(...)` đang làm rỗng `parts` khi không phải shared preview, dựng `PublicBuilderContext` đầy đủ để `core/template-part` hiển thị đồng nhất lúc edit, snapshot và publish.

---

### 4. Global MiniJinja Query Helpers & `featured_image` Alias (`S04`)

#### 4.1. Bất biến No-Tx-Across-Render (`B2`)
Toàn bộ caller có `&mut Transaction<'_, Sqlite>` **bắt buộc kết thúc hết truy vấn DB và `tx.commit().await?` (hoặc drop `read_tx`) TRƯỚC KHI gọi render MiniJinja đồng bộ**. Cụ thể:
- **`storage/builder/read_and_preview/mutate_entry_builder.rs` (`L30, L80, L106, L166`):** Tách bước validate/render preview sang snapshot *trước* `begin_entry_write` (hoặc sau khi commit xong nếu chỉ kiểm read), tuyệt đối không giữ `BEGIN IMMEDIATE` write lock trong lúc gọi `render_entry_builder_preview`.
- **`storage/builder/read_and_preview/entry_builder_snapshot.rs#L294-L375` (`preview_entry_builder_with_cache`):** Đọc snapshot + preflight/validation + resolve parts và commit/drop `tx` hoàn toàn **trước khi** gọi `render_entry_builder_preview_with_budget` và `wrap_entry_body_in_preview_shell_in_tx_with_budget` (chuyển helper preview nhận `&SqlitePool` / dữ liệu đã đọc trước thay vì giữ `&mut tx`).
- **7 render callers khác:** `storage/overrides/root_render.rs`, `storage/overrides/public_render.rs#L276-L349`, `storage/overrides/resolve_2axis/render_public_builder.rs#L360-L378`, `storage/public_content/entry_lookup.rs#L166-L316`, `storage/overrides/studio_preview.rs`, `storage/overrides/candidates/{preview_studio_with_cache_and_locale.rs#L457-#L532, wrap_entry_body_in_preview_shell_in_tx_with_budget.rs#L232}` (trong `preview_studio_with_cache_and_locale.rs#L532`, hoàn tất `public_preview_resolution_in_tx` trước render và drop `tx` trước khi gọi render MiniJinja).

#### 4.2. `storage/template_queries/` (`mod.rs`, `bridge.rs`, `queries.rs`) & 6 Global Functions
- `TemplateQueryBridge` (truyền qua `TemplateRenderData` / `BuilderTemplateContext` / preview composition params — giữ `RenderBudget` / `PreviewCompositionBudget` gọn sạch):
  ```rust
  pub struct TemplateQueryBridge {
      pub db: SqlitePool,
      pub locale: String,
      pub is_preview: bool,
      pub active_theme_id: Option<String>,
      pub menus: Arc<BTreeMap<String, MenuViewModel>>,
      pub theme_options: Arc<BTreeMap<String, serde_json::Value>>,
      pub site_options: Arc<BTreeMap<String, serde_json::Value>>,
      pub unfiltered_html_policy: UnfilteredHtmlPolicy,
      query_count: AtomicUsize, // MAX_TEMPLATE_QUERIES_PER_REQUEST = 64
      cache: Mutex<BTreeMap<String, minijinja::Value>>,
      local_richtext_nonces: Mutex<RichTextNonceTable>,
  }
  ```
- **Sync-to-Async safe:** `run_async_read` phát hiện `RuntimeFlavor::MultiThread` dùng `block_in_place`, ngược lại (`CurrentThread` như `#[tokio::test]`) dùng `std::thread::scope` với current-thread Tokio runtime riêng trên `&SqlitePool`.
- **Hydrate RichText an toàn trong Query Helpers:** Khi `hydrate_entry_views_projected_in_conn` xử lý entry có field RichText (hoặc `body` khi `include_body = true`), `TemplateQueryBridge` thu các `OD_RICHTEXT_<32hex>` nonces vào `local_richtext_nonces` (tôn trọng `unfiltered_html_policy` + author role) và trả `Value` bình thường; sau khi `render_captured` xong, merge `local_richtext_nonces` vào `budget.richtext_nonces` để `finalize_document_richtext` bung đúng HTML mà không double-escape hay vượt `MAX_RICHTEXT_NONCE_REPEATS`.
- **6 Hàm Global đăng ký qua `install_query_helpers(&mut env, bridge)` tại `composition_cache.rs`, `preview.rs`, `block_render.rs` (và truyền bridge qua `page/{budget_render.rs, node_renderer.rs, blocks_runtime.rs, render.rs}`, `routes/extensions/theme_layout.rs`, `routes/public_content/html_sitemap_chrome.rs`):**
  1. `od_query(type_or_kwargs, ...)`: tham số `type` (mặc định `"post"`), `limit` (`1..=100`, mặc định `10`), `offset`, `sort` (`published_at_desc | id_desc | id_asc | menu_order_asc | title_asc`), `taxonomy`, `term`, `search` (escape ký tự đại diện SQL `LIKE`: `\`, `%`, `_`), `exclude_id`, `locale`, `status` (public luôn ép `"published"` + CPT `public = true`), `include_body: bool` (**mặc định `false`**). Hydrate bằng `storage/public_content/hydration_and_related.rs::{hydrate_entry_views_projected_in_conn, hydrate_entry_views_with_options_in_conn}`.
  2. `od_entry(type_or_kwargs, slug_or_id?) -> EntryView | Undefined`: mặc định `include_body: true`; công khai chỉ trả `published` + CPT công khai.
  3. `od_terms(taxonomy, kwargs) -> Vec<PublicTermView>`: lọc taxonomy public khi `!is_preview`, hỗ trợ `hide_empty`, `parent_id`, `limit` (`1..=200`), `locale`.
  4. `od_menu(key) -> Option<MenuViewModel>`: trả `Value::from_serialize(menu)` đúng struct `MenuViewModel { menu_id, menu_key, title, items, diagnostics }` (`storage/menu/resolve_and_write.rs#L36-L42`) đồng nhất 100% với `menus.<key>`, hoặc `Value::UNDEFINED` nếu không tìm thấy.
  5. `od_option(key, default=None)` & `od_site_option(key, default=None)`: lọc bỏ mọi khóa bắt đầu bằng `_` ngay ở bridge lẫn loader, fallback `default`.

#### 4.3. Alias `entry.featured_image` (`page_render.rs`, `entry_view.rs`, `search_view.rs`, `preview_samples.rs`, `theme_block_context.rs`)
- Thêm `pub featured_image: Option<Value>` trên `EntryView` (`content_render/page_render.rs`), cập nhật tất cả điểm khởi tạo (`content_render/entry_view.rs`, `content_render/search_view.rs#L142,L183`, `storage/overrides/preview_samples.rs#L180`), cập nhật `rewrite_preview_media_urls`, và tách helper xử lý `EntryView` sang `content_render/entry_view_helpers.rs` *(mới)* để giữ `entry_view.rs` (`598` LOC) luôn `<= 600` LOC.
- Trong `page/theme_block_context.rs`: giữ `"featured_image"` trong `object.retain(...)` và đóng dấu `MEDIA_PROVENANCE_KEY` trên cả `["cover", "cover_media", "featured_image"]`.

---

### 5. `unfiltered_html` Policy, Nâng đồng bộ Trần Payload, `core/html` & Admin Sync (`S05`)

#### 5.1. Đồng bộ toàn bộ Trần kích thước Payload & Field (`B4`)

| Hằng số / Trần | Vị trí | Cũ | Mới (Gói 1) |
| :--- | :--- | :--- | :--- |
| `MAX_RICHTEXT_INPUT_BYTES` | `opendash-core/src/richtext/entities.rs` | `64 KiB` | **`4 MiB`** (`4_194_304`) |
| `MAX_RICHTEXT_OUTPUT_BYTES` | `opendash-core/src/richtext/entities.rs` | `32 KiB` | **`4 MiB`** (`4_194_304`) |
| `MAX_RICHTEXT_DEPTH` | `opendash-core/src/richtext/entities.rs` | `16` | **`64`** |
| `MAX_TEXTAREA_CHARS` & `max_bytes` | `opendash-core/src/field_schema/{spec/limits.rs#L5,spec/validate_field_value.rs#L223-L227,L313-L317,constants/validate_single_spec.rs#L251,L369}` | `100_000` (textarea) / `65_536` (`collect_media_*`) / `32_768` (richtext output) / `200 KiB` (hydrator) | **`4_194_304`** |
| `MAX_TEXT_NODE_CHARS` | `opendash-core/src/builder_blocks/tokens/parse.rs#L135,L147` | `16_384` | **`4_194_304`** |
| `MAX_NODE_VALUES_BYTES` | `opendash-core/src/block_schema/mod.rs#L22` | `65_536` | **`4 MiB`** (`4_194_304`) |
| `MAX_BUILDER_BLOCK_BODY_BYTES` | `opendash-core/src/builder_blocks/tokens/serialize.rs#L3` | `384 KiB` | **`8 MiB`** (`8_388_608`) |
| `MAX_BUILDER_JSON_BYTES` | `opendash-core/src/builder/types.rs#L18` (+ `document.rs`, `routes/operations/blueprint.rs#L34` nâng lên `16 MiB`) | `256 KiB` / `4 MiB` (blueprint) | **`8 MiB`** (`8_388_608`) / `16 MiB` |
| `MAX_STUDIO_PREVIEW_JSON_BYTES` | `opendash-server/src/routes/themes/types.rs#L73` | `512 KiB` | **`8 MiB`** (`8_388_608`) |
| `MAX_ENTRY_BODY_RICHTEXT_BYTES` | `opendash-server/src/content_render/entry_body.rs#L5`, `field_hydrate/mod.rs#L211-L215` | `200 KiB` | **`4 MiB`** (`4_194_304`) |
| `MAX_CONTENT_ENTRY_JSON_BYTES` | `opendash-server/src/routes/entries/types.rs#L34`, `routes/api_v1/entries.rs#L33-L42` (thêm `.layer(DefaultBodyLimit::max(MAX_CONTENT_ENTRY_JSON_BYTES))`) | `768 KiB` (admin) / `2 MiB` (Axum v1 default) | **`12 MiB`** (`12_582_912`) |
| `MAX_PUBLIC_DOCUMENT_BYTES` | `opendash-server/src/document/types.rs` | `4 MiB` | **`16 MiB`** (`16_777_216`) |

#### 5.2. `validate_unfiltered_html`, Role-Aware Write Checks & Author-Role Render Isolation (`B1`, `B3`)
- **`opendash-core/src/richtext/`:**
  - `validate_unfiltered_html(raw: &str, max_bytes: usize, allow_block_comments: bool) -> Result<(), &'static str>`: kiểm `!raw.contains('\0')`, `raw.len() <= max_bytes`, **từ chối toàn bộ marker/nonce nội bộ**: `"OD_CONTENT_SLOT_COMPILE_MARKER"`, `"OD_CONTENT_"`, `"OD_RICHTEXT_"`, `"__OD_CHILDREN_NONCE_"`, `"OD_ICON_"`, `"OD_IMAGE_"`, `"OD_HOOK_"`, `"OD_PREVIEW_PART_"`, `"<!-- OD_FULL_DOCUMENT_HEAD -->"`, `"<!-- OD_FULL_DOCUMENT_FOOTER -->"`, `"<!-- opendash-head-end -->"`; và nếu `!allow_block_comments`, chặn `<!-- od:` / `<!-- /od:`.
  - Mở rộng whitelist fallback của `sanitize_richtext_with_limits` thêm các thẻ layout/semantic an toàn (`section`, `article`, `aside`, `header`, `footer`, `nav`, `main`, `div`, `span`, `details`, `summary`, `figure`, `figcaption`, `h1`..`h6`, `pre`, `code`, `table`, `thead`, `tbody`, `tfoot`, `tr`, `th`, `td`, `picture`, `source`, `video`, `audio`) cùng thuộc tính an toàn (`class`, `id`, `open`, `width`, `height`, `loading`, `decoding`, `controls`, `aria-*`, `role`, `data-*`).
- **Role-Aware Write Validation ở tất cả điểm ghi DB:**
  - Áp dụng thống nhất kiểm tra `allow_unfiltered_html = policy.allows_admin_role(session.user.role == Role::Admin)` across tất cả đường lưu: `routes/entries/crud.rs` (tách helper sang `routes/entries/crud_html_policy.rs` để giữ `crud.rs <= 600` LOC), `routes/api_v1/entries.rs`, `storage/entries/body_and_refs/{prepare_composite_entry_save.rs, forbid_generic_pattern_write.rs}`, `storage/entries/slug_resolution/prepare_entry_translation.rs#L202`, `storage/builder/read_and_preview/mutate_entry_builder.rs` (`valid_field_value` + builder validation), `routes/revisions/autosave_handlers.rs#L90`, `storage/revisions/{autosave.rs#L201, autosave_merge.rs#L169,L238, restore.rs#L280, restore_preflight.rs#L378}`, `opendash-core/src/blueprint/mod.rs`, `plugin/manager/{owner_action/actions.rs#L483, staged_commit.rs#L99}`.
  - **Bảo toàn HTML cũ khi `Editor` sửa trường khác dưới `AdminOnly`:** Nếu `Editor` gửi giá trị RichText / `core/html` **bằng chính xác giá trị đang lưu trong DB** của bản ghi cũ (`existing_value == submitted_value`), hệ thống bỏ qua re-sanitize trên field không đổi đó; chỉ khi `Editor` thay đổi giá trị mới mới chạy `sanitize_richtext`.
- **Ranh giới Zero-SQL & Render Isolation theo Author Role + `RichTextNonceTable`:**
  - **100% truy vấn DB lấy `author_role` (`author_user_id -> users.role`) thực hiện trong `storage/`** (`storage/public_content/hydration_and_related.rs`, `storage/entries/`, `storage/builder/`, `storage/overrides/`), truyền cờ pure Rust `allow_unfiltered_html: bool` vào `HydrationContext` (cập nhật đủ 5 điểm khởi tạo ngoài tests: `page/loop_declarative.rs#L33`, `page/node_renderer.rs#L112`, `storage/options_pages/public.rs#L306,L546`, `storage/public_content/taxonomy_queries/term_detail.rs#L201`, `storage/settings/theme_options/public_resolve.rs#L279`), `BuilderRenderContext`, `page/blocks_leaf.rs` và `render_entry_body_fragment` — không bao giờ gọi SQL từ `field_hydrate/`, `content_render/` hay `page/` (`check-standards.py`). Nâng ngưỡng `field_hydrate/mod.rs#L211-L215` từ `200 * 1024` lên `4 * 1024 * 1024`, và chỉ xuất HTML thô khi **`policy == AdminAndEditor || (policy == AdminOnly && author_role == Admin)`**.
  - **Cập nhật luồng classic `entry.body` (`B1`):** Trong `routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs#L172-L175`, `storage/overrides/template_preview_data.rs#L280`, và `content_render/entry_body.rs`, bỏ đoạn `.map(|clean| view.richtext_html.get("body")...)` đang chèn HTML thô chưa bọc nonce trước `finalize_full_document`; thay bằng dùng `view.fields.get("body")` (đã đăng ký nonce `OD_RICHTEXT_<32hex>` trong `richtext_nonces` kèm cờ `allow_unfiltered_html` theo author role) hoặc truyền `&mut RichTextNonceTable` trực tiếp vào `render_entry_body_fragment`. Nhờ đó mọi HTML thô (`entry.body`, RichText field, `core/text`, `core/html`) đều đi qua `RichTextNonceTable` và chỉ bung tại `finalize_document_richtext` sau `finalize_full_document`. Visitor inputs (`contact`, `?s=`, public forms) luôn giữ sanitized chặt.

#### 5.3. Block gốc mới `core/html` (`Custom HTML`)
- `cms/crates/opendash-server/src/builtin_blocks/html/block.json` *(mới)*:
  - `id: "core/html"`, `title: "Custom HTML"`, `category: "content"`, `icon: "code"`, `render: "native"`, `allowed_contexts: ["*"]`.
  - `fields`: `[{ "type": "textarea", "key": "html", "label": "HTML Code", "placeholder": "<section class=\"...\">...</section>", "max_chars": 4194304 }]`.
- `storage/page/types.rs` đăng ký `core/html`; `page/blocks_leaf.rs` nhánh `"core/html"` xuất **raw `{html}` không bọc `<div>` thừa** (đặt trong `richtext_nonces` để mở khóa sau `finalize_full_document`; tự rewrite `/media/` -> `/api/admin/media/` nếu `is_preview`, và fallback `sanitize_richtext` khi chính sách không cho phép tác giả dùng unfiltered HTML).
- Trên Admin UI, field `"html"` của `core/html` render bằng plain `<textarea>` monospace (không ép qua TinyMCE).

#### 5.4. Admin Settings UI, Auth DTO, Bootstrap & TinyMCE / MixedBodyEditor (`cms/admin/src/`, `cms/l10n/`)
- **Settings API (`storage/settings/general.rs`, `storage/settings/runtime_policies.rs`, `routes/settings.rs` giữ `<= 600` LOC):**
  - Thêm `public_csp_mode` & `unfiltered_html_policy` trên `GeneralSettings` (`GET`/`PUT /api/admin/settings/general` với `If-Match` CAS & CSRF), dùng **`Option<PublicCspMode>`** và **`Option<UnfilteredHtmlPolicy>`** trên `GeneralSettingsInput`, tái sử dụng kiểm tra `!is_default_locale` trả `SaveOutcome::Secondary*Locked` (`storage/settings/general.rs#L360-L378`), ghi DB `site_global_option_values`, và gọi `SiteCacheEpoch::bump()`.
- **Session & Bootstrap (`routes/auth.rs`, `routes/settings.rs`, `cms/admin/src/{types.ts, api/auth.ts, i18n/index.tsx}`):**
  - Thêm `unfiltered_html_enabled: bool` và `unfiltered_html_policy: UnfilteredHtmlPolicy` trên `AuthResponse` (`POST /auth/login`, `GET /auth/me` trong `routes/auth.rs`) và thêm `unfiltered_html_policy` (bằng giá trị đã resolve) vào `AdminI18nBootstrap` (`routes/settings.rs` & `cms/admin/src/i18n/index.tsx`). Không tồn tại `api/i18n.ts` rời.
- **Settings UI (`GeneralSettingsPanel.tsx` + `GeneralSecurityPolicyFields.tsx` *(mới, `<= 180` LOC)*):**
  - Hai dropdown rõ nghĩa cho **Public Content Security Policy (CSP)** (`Off` / `Permissive` / `Strict`) và **Unfiltered HTML** (`Admin & Editor` / `Admin Only` / `Disabled`), hiển thị cảnh báo ngắn gọn trade-off bảo mật khi bật `Admin & Editor`.
- **Editor Frontend (`cms/admin/src/`):**
  - `features/editor/{mixedBodyCodec.ts, mixedBodyHtml.ts, mixedBodyProjection.ts, MixedBodyEditor.tsx}`: nâng `BLOCK_BODY_BYTES = 8 * 1024 * 1024`, `TEXT_CHARS = 4_194_304`, đồng bộ giới hạn HTML.
  - `fields/controls/{richTextHtml.ts, TinyMceEditor.tsx, RichTextControl.tsx, InlineRichTextEditor.tsx}` & `builder/StudioRichTextLightbox.tsx`: đọc `unfiltered_html_enabled` từ Auth context; khi `true`, cấu hình TinyMCE `extended_valid_elements: '*[*]'`, `valid_elements: '*[*]'`, `valid_children: '+body[style|link|meta]'`, `verify_html: false` (vẫn bảo toàn `editable_root`, `.od-builder-protected`, `convert_urls: false`, `relative_urls: false`) và `cleanRichText(..., { unfiltered: true })` chỉ chặn spoof marker `<!-- od:` chứ giữ nguyên HTML tác giả.
  - Cập nhật `cms/l10n/{opendash.pot, vi.po, error_codes.json}`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File Path | Action | Slice | LOC Strategy (`<= 600`) & Purpose |
| :--- | :--- | :--- | :--- |
| `cms/crates/opendash-core/src/runtime_policies.rs` | Create | S01 | `PublicCspMode`, `UnfilteredHtmlPolicy`, role checks (`<= 140` LOC). |
| `cms/crates/opendash-core/src/{lib.rs, backup.rs}` | Modify | S01 | Re-export & optional `#[serde(skip_serializing_if = "Option::is_none")]` fields (`backup.rs` stays `<= 595` LOC). |
| `cms/crates/opendash-server/src/template_sec/{block_validator.rs,css_trust.rs,css.rs,nonces.rs,composition/*,policy/*}` | Modify | S01 | Trusted vs Untrusted split, `| safe` in block, Jinja2 filters, increased limits; keep `css.rs` (`594`) `<= 600` by keeping trust helpers in `css_trust.rs`. |
| `cms/crates/opendash-server/src/{page/render.rs,routes/themes/file_editor_validation.rs,theme/types.rs,dev_mode/service.rs,storage/plugin/write.rs,storage/page/read.rs}` | Modify | S01 | Upgrade trusted Theme/Plugin callsites away from untrusted C-SEC walls. |
| `cms/crates/opendash-server/src/document/{types.rs,full_document.rs,normalize/*}` | Modify | S01 | `od_head`/`od_footer` via extends/include, drop after-footer block, `reject_seo` gate, first-attr-wins, `16 MiB` limit. |
| `cms/crates/opendash-server/src/storage/settings/{mod.rs,runtime_policies.rs}` | Create/Modify | S01 | `_`-key resolution in `site_global_option_values` + safe mode override (`<= 220` LOC). |
| `cms/crates/opendash-server/src/{routes/public_csp.rs,state.rs,routes/builder.rs,routes/public.rs,routes/seo.rs,routes/public_content/*,routes/extensions/*,routes/themes/packages_and_overrides/studio_preview.rs,routes/api_v1/themes_preview.rs,routes/mcp_http/tools_theme_lifecycle.rs}`, `cms/admin/src/builder/BuilderPreviewFrame.tsx` | Create/Modify | S01 | Dedicated `routes/public_csp.rs` (`<= 180` LOC, keeps `seo.rs`/`public.rs` `<= 600`); `/admin` + `BuilderPreviewFrame.tsx` CSP; centralized effective public CSP. |
| `cms/admin/src/public-tailwind-runtime/index.ts`, `cms/admin/scripts/build-public-tailwind-runtime.mjs`, `cms/admin/package.json` | Create/Modify | S02 | Virtual `loadStylesheet`, auto-prepend `@import "tailwindcss"`, `esbuild` IIFE + size guard, `MutationObserver`. |
| `cms/crates/opendash-server/src/{builtin_themes/{mod.rs,opendash-tailwind-runtime.js},storage/overrides/candidates/{preview_studio_with_cache_and_locale.rs,wrap_entry_body_in_preview_shell_in_tx_with_budget.rs},storage/builder/read_and_preview/entry_builder_snapshot.rs}` | Create/Modify | S02 | Embed & hash runtime asset, ETag + `304` in `routes/builder.rs`, shared `inject_tailwind_runtime_if_needed` post-`finalize_document_richtext` in public & Studio/Builder preview. |
| `cms/crates/opendash-core/src/theme/{declarations.rs,enqueue.rs,tests/tests/*}`, `cms/admin/src/builder/previewScriptBridge.ts` | Modify | S02 | `ThemeTailwindMode`, strict `include_core_tailwind` derivation, update `mod.rs` test literals, allow runtime script in Studio iframe. |
| `cms/crates/opendash-server/src/theme/{layout_regions.rs,source_validation.rs,source_graph.rs,part_sources.rs}` | Modify | S03 | Optional `od:layout`, container/`{% block %}`/`{% if %}` support, depth `8` / `128`, keep `CsecContentKind::Entry` for single/page. |
| `cms/crates/opendash-server/src/builtin_blocks/template-part/block.json`, `opendash-core/src/builder/validation/checks.rs` | Modify | S03 | Unlock `core/template-part` for Entry & Page Builder (`["*", "!loop_item"]`). |
| `cms/crates/opendash-server/src/storage/overrides/*` (`studio_preview.rs`, `resolve_2axis/resolve_template_2axis_on_connection.rs`, ...), `storage/public_content/entry_lookup.rs`, `storage/builder/*`, `storage/revisions/restore_preflight.rs`, `routes/themes/packages_and_overrides/studio_preview.rs` | Modify | S03 | Safe `editable: false` when `od:layout` absent; thread `themes_root`/`active` & resolve `parts` up to depth `8` without `shared_preview` gating. |
| `cms/crates/opendash-server/src/storage/template_queries/{mod.rs,bridge.rs,queries.rs}` | Create | S04 | `TemplateQueryBridge` + 6 global query helpers + RichText nonce registration (`<= 380` LOC/file). |
| `cms/crates/opendash-server/src/{content_render/{page_render.rs,entry_view.rs,entry_view_helpers.rs,search_view.rs},storage/overrides/preview_samples.rs,page/theme_block_context.rs}` | Create/Modify | S04 | `featured_image` alias + `entry_view_helpers.rs` (`<= 180` LOC) so `entry_view.rs` (`598`) stays `<= 600` LOC. |
| `cms/crates/opendash-server/src/{storage/builder/read_and_preview/{mutate_entry_builder.rs,entry_builder_snapshot.rs},storage/overrides/*,storage/public_content/entry_lookup.rs,page/*,routes/extensions/theme_layout.rs,routes/public_content/html_sitemap_chrome.rs}` | Modify | S04 | Enforce **No-Tx-Across-Render** & wire `TemplateQueryBridge` into all MiniJinja render paths. |
| `cms/crates/opendash-core/src/{richtext/*,block_schema/mod.rs,builder/*,builder_blocks/tokens/*,field_schema/*,content/*,blueprint/mod.rs}` | Modify | S05 | `validate_unfiltered_html`, expanded fallback sanitizer, `validate_field_value.rs` + `4 MiB`/`8 MiB` limits, role-aware field/builder checks. |
| `cms/crates/opendash-server/src/builtin_blocks/html/block.json`, `storage/page/types.rs`, `page/blocks_leaf.rs` | Create/Modify | S05 | Native `core/html` block (`FieldType::Textarea`, `max_chars: 4_194_304`), raw render wrapped via `RichTextNonceTable`. |
| `cms/crates/opendash-server/src/{routes/entries/{types.rs,crud.rs,crud_html_policy.rs},routes/api_v1/entries.rs,routes/operations/blueprint.rs,routes/auth.rs,routes/settings.rs,routes/themes/types.rs,routes/revisions/autosave_handlers.rs,routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs,storage/entries/*,storage/revisions/*,storage/settings/general.rs,storage/options_pages/public.rs,storage/public_content/taxonomy_queries/term_detail.rs,storage/settings/theme_options/public_resolve.rs,storage/overrides/template_preview_data.rs,content_render/entry_body.rs,field_hydrate/mod.rs,page/{loop_declarative.rs,node_renderer.rs},plugin/manager/*}` | Create/Modify | S05 | `crud_html_policy.rs` (`<= 160` LOC, keeps `crud.rs` `<= 600`); `author_role` SQL in `storage/` + all `HydrationContext` callers; classic `entry.body` via `RichTextNonceTable`; `/api/v1` `12 MiB` & blueprint `16 MiB` `DefaultBodyLimit`; `AuthResponse` & `GeneralSettings`. |
| `cms/admin/src/{types.ts,api/auth.ts,api/settings.ts,i18n/index.tsx,features/system/*,features/editor/*,fields/controls/*,builder/StudioRichTextLightbox.tsx}`, `cms/l10n/*` | Modify/Create | S05 | `GeneralSecurityPolicyFields.tsx` (`<= 180` LOC); `AuthUser`/bootstrap sync; TinyMCE/MixedBody/Plain-Textarea controls; `pot`/`po` i18n. |

*(Lưu ý khi triển khai: cập nhật có chọn lọc các unit test legacy khẳng định hành vi C-SEC tĩnh hoặc trần `32 KiB`/`depth 3` cũ trong `template_sec/tests/`, `full_document_tests.rs`, `richtext/tests/`, `theme/tests/`, đồng thời giữ nguyên 100% test untrusted.)*

---

### Slice S01 — Open Trusted Theme/Block Compilation, Loader `od_head`/`od_footer` & Configurable Public CSP (`Off` Default)
- **Dependencies:** None (nền tảng cho S02–S05).
- **File Ownership:**
  - `cms/crates/opendash-core/src/{runtime_policies.rs, lib.rs, backup.rs}`
  - `cms/crates/opendash-server/src/template_sec/{block_validator.rs, css.rs, css_trust.rs, nonces.rs, composition/mod.rs, composition/url_and_css.rs, policy/types.rs, policy/environment.rs, policy/preview.rs, policy/composition_cache.rs, policy/trusted_env.rs, policy/trusted_block_env.rs, policy/trusted_loader.rs, policy/block_render.rs}`
  - `cms/crates/opendash-server/src/{page/render.rs, routes/themes/file_editor_validation.rs, theme/types.rs, dev_mode/service.rs, storage/plugin/write.rs, storage/page/read.rs}`
  - `cms/crates/opendash-server/src/document/{types.rs, full_document.rs, full_document_tests.rs, normalize/html_scanner.rs, normalize/tokenize_and_normalize.rs, tests/tests.rs}`
  - `cms/crates/opendash-server/src/storage/settings/{mod.rs, runtime_policies.rs}` *(mới, `<= 220` LOC)*
  - `cms/crates/opendash-server/src/{routes/public_csp.rs, state.rs, routes/builder.rs, routes/public.rs, routes/seo.rs, routes/public_content/*, routes/extensions/*, routes/themes/packages_and_overrides/studio_preview.rs, routes/api_v1/themes_preview.rs, routes/mcp_http/tools_theme_lifecycle.rs}` & `cms/admin/src/builder/BuilderPreviewFrame.tsx`
- **Acceptance Criteria:**
  1. Toàn bộ Theme templates và Declarative Blocks (`theme` + `plugin`) dùng tự do `| safe`, `href="{{ expr }}"`, `onclick="..."`, `style="..."`, `<style>@import url("https://...");</style>`, `<iframe>`, `<form>`, `<input>` và mọi filter Jinja2 chuẩn; vẫn báo `422` kèm `TemplateDiagnostic` (`file:line:col` + snippet) khi sai cú pháp MiniJinja.
  2. `{{ od_head() }}` và `{{ od_footer() }}` hoạt động kể cả trong `{% extends %}` / `{% include %}`; cho phép markup sau `od_footer()`; đặt `reject_seo = false` và first-attribute-wins khi trusted; nâng `TEMPLATE_FUEL_LIMIT = 1_000_000`, `MAX_RENDERED_HTML_BYTES = 8 MiB`, `MAX_PUBLIC_DOCUMENT_BYTES = 16 MiB`.
  3. Mặc định response công khai (`Off`) không phát `Content-Security-Policy`; chuyển `Permissive` / `Strict` phát đúng CSP tương ứng qua 1 điểm lookup trên toàn bộ public/preview routes; HTML SPA `/admin` luôn phát CSP chặt; mọi unit test untrusted (`validate_template_csec`, `validate_safe_css`) tiếp tục pass.
- **Rollback:** Revert commit `S01` để khôi phục `PublicCspMode::Strict` mặc định và walker C-SEC tĩnh (`0` SQL migration).

### Slice S02 — Offline Zero-Node Tailwind CSS v4 Browser Runtime (`/assets/opendash-tailwind-runtime.js`)
- **Dependencies:** S01.
- **File Ownership:**
  - `cms/admin/package.json`
  - `cms/admin/scripts/build-public-tailwind-runtime.mjs` *(mới, `<= 180` LOC)*
  - `cms/admin/src/public-tailwind-runtime/index.ts` *(mới, `<= 180` LOC)*
  - `cms/admin/src/builder/previewScriptBridge.ts`
  - `cms/crates/opendash-server/src/builtin_themes/{mod.rs, opendash-tailwind-runtime.js}`
  - `cms/crates/opendash-core/src/theme/{declarations.rs, enqueue.rs, tests/tests/suite_01.rs, tests/tests/mod.rs}`
  - `cms/crates/opendash-server/src/{routes/builder.rs, content_render/document_integrations.rs, content_render/document_compose.rs, document/full_document.rs, storage/overrides/candidates/preview_studio_with_cache_and_locale.rs, storage/overrides/candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs, storage/builder/read_and_preview/entry_builder_snapshot.rs}`
- **Acceptance Criteria:**
  1. `npm --prefix cms/admin run build:public-tailwind-runtime` xuất ra `opendash-tailwind-runtime.js` tự chứa (bundle virtual stylesheets `tailwindcss@4.1.17`, không cần Node lúc chạy binary); `/assets/opendash-tailwind-runtime.js?v=<hash>` trả `200 OK` + `ETag` + hỗ trợ `304 Not Modified`.
  2. Theme `"tailwind": "runtime"` hoặc HTML / `core/html` có `<style type="text/tailwindcss">` (kể cả không ghi `@import "tailwindcss";`) tự nạp script runtime ở `<head>`, compile computed CSS đúng cả ngoài public lẫn trong Studio Live Preview iframe, và cập nhật theo `MutationObserver`.
  3. `include_core_tailwind` chỉ `true` khi `tailwind_mode == Core`; các theme cũ (`opendash-starter`, `opendashcms-theme`) giữ nguyên hành vi 100%.
- **Rollback:** Revert commit `S02` và tắt `ThemeTailwindMode::Runtime`.

### Slice S03 — Flexible `<!-- od:layout -->`, Pure-MiniJinja Templates & `core/template-part` in Page Builder
- **Dependencies:** S01.
- **File Ownership:**
  - `cms/crates/opendash-server/src/theme/{layout_regions.rs, source_validation.rs, source_graph.rs, part_sources.rs, diagnostics.rs}`
  - `cms/crates/opendash-server/src/storage/overrides/{root_render.rs, public_render.rs, studio_preview.rs, part_sources.rs, part_usage.rs, preview_document.rs, preview_edit_context.rs, preview_context.rs, surface_inspection.rs, template_document.rs, template_edit_policy.rs, resolve_2axis/resolve_template_2axis_on_connection.rs, resolve_2axis/render_public_builder.rs, candidates/list_studio_targets.rs}`
  - `cms/crates/opendash-server/src/routes/themes/packages_and_overrides/studio_preview.rs`
  - `cms/crates/opendash-server/src/builtin_blocks/template-part/block.json`
  - `cms/crates/opendash-core/src/builder/validation/checks.rs`
  - `cms/crates/opendash-server/src/storage/public_content/entry_lookup.rs`
  - `cms/crates/opendash-server/src/storage/builder/{context_and_lists/builderrendercontext.rs, context_and_lists/render_entry_builder_preview.rs, read_and_preview/entry_builder_snapshot.rs, read_and_preview/mutate_entry_builder.rs}`
  - `cms/crates/opendash-server/src/storage/revisions/restore_preflight.rs`
- **Acceptance Criteria:**
  1. Theme template chạy được cả khi không có `od:layout` (chỉ viết `{{ od_content() }}`) lẫn đặt `<!-- od:layout {"key":"main"} -->` bên trong bất kỳ container / `{% block %}` / `{% if %}` / `{% with %}`; giữ `CsecContentKind::Entry` cho `single`/`page` dùng `{% extends %}`; Studio hiển thị `editable: false` sạch sẽ khi thiếu `od:layout`.
  2. `core/template-part` được chèn và render đúng nội dung + Studio override trong cả Page Builder lẫn Entry Builder (public `entry_lookup.rs` & preview `render_entry_builder_preview.rs` không bị `shared_preview` làm rỗng), với độ sâu tối đa thống nhất `8` tầng (`128` expansions) và bắt vòng lặp đệ quy.
- **Rollback:** Revert `S03` về parser `od:layout` nghiêm ngặt và `allowed_contexts: ["template", "part"]`.

### Slice S04 — Global MiniJinja Query Helpers & `featured_image` Alias
- **Dependencies:** S01, S03.
- **File Ownership:**
  - `cms/crates/opendash-server/src/storage/template_queries/{mod.rs, bridge.rs, queries.rs}` *(mới, mỗi file `<= 380` LOC)*
  - `cms/crates/opendash-server/src/storage/mod.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/{types.rs, composition_cache.rs, preview.rs, block_render.rs}`
  - `cms/crates/opendash-server/src/content_render/{page_render.rs, entry_view.rs, entry_view_helpers.rs, search_view.rs}` & `cms/crates/opendash-server/src/storage/overrides/preview_samples.rs`
  - `cms/crates/opendash-server/src/page/{budget_render.rs, node_renderer.rs, blocks_runtime.rs, render.rs, theme_block_context.rs}`
  - `cms/crates/opendash-server/src/storage/{builder/read_and_preview/mutate_entry_builder.rs, builder/read_and_preview/entry_builder_snapshot.rs, builder/context_and_lists/render_entry_builder_preview.rs, overrides/*, public_content/entry_lookup.rs}`
  - `cms/crates/opendash-server/src/routes/{extensions/theme_layout.rs, public_content/*}`
- **Acceptance Criteria:**
  1. Mọi Caller tuân thủ **No-Tx-Across-Render** (commits/drops tx trước synchronous render); `od_query`, `od_entry`, `od_terms`, `od_menu` (`Option<MenuViewModel>`), `od_option`, `od_site_option` chạy ổn định trong cả server multi-thread lẫn `#[tokio::test]` `current_thread`, không bao giờ deadlock `BEGIN IMMEDIATE` hay pool; RichText trong kết quả query đi qua `RichTextNonceTable`; mặc định `include_body: false` trong `od_query`, escape `LIKE`, ẩn `_`-prefixed option keys, public chỉ thấy `published`.
  2. `entry.featured_image` khả dụng và rewrite preview URL đồng nhất ở `EntryView`, `search_view.rs`, `preview_samples.rs` và `theme_block_context.rs` (`od_image(entry.featured_image, ...)`).
- **Rollback:** Revert `S04` gỡ `TemplateQueryBridge` và các hàm `od_*`.

### Slice S05 — `unfiltered_html` Policy, Nâng trần Payload, `core/html` Block & Admin Sync
- **Dependencies:** S01.
- **File Ownership:**
  - `cms/crates/opendash-core/src/{richtext/*, block_schema/mod.rs, builder/types.rs, builder/document.rs, builder_blocks/tokens/parse.rs, builder_blocks/tokens/serialize.rs, field_schema/*, content/*, blueprint/mod.rs}`
  - `cms/crates/opendash-server/src/builtin_blocks/html/block.json` *(mới)* & `storage/page/types.rs`
  - `cms/crates/opendash-server/src/{content_render/entry_body.rs, field_hydrate/mod.rs, page/blocks_leaf.rs, page/loop_declarative.rs, page/node_renderer.rs}`
  - `cms/crates/opendash-server/src/storage/{entries/body_and_refs/prepare_composite_entry_save.rs, entries/body_and_refs/forbid_generic_pattern_write.rs, entries/slug_resolution/prepare_entry_translation.rs, builder/read_and_preview/mutate_entry_builder.rs, revisions/*, settings/general.rs, settings/runtime_policies.rs, options_pages/public.rs, public_content/taxonomy_queries/term_detail.rs, settings/theme_options/public_resolve.rs, overrides/template_preview_data.rs}`
  - `cms/crates/opendash-server/src/{routes/entries/types.rs, routes/entries/crud.rs, routes/entries/crud_html_policy.rs, routes/api_v1/entries.rs, routes/operations/blueprint.rs, routes/auth.rs, routes/settings.rs, routes/themes/types.rs, routes/revisions/autosave_handlers.rs, routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs, plugin/manager/owner_action/actions.rs, plugin/manager/staged_commit.rs}`
  - `cms/admin/src/{types.ts, api/auth.ts, api/settings.ts, i18n/index.tsx, features/system/GeneralSettingsPanel.tsx, features/system/GeneralSecurityPolicyFields.tsx, features/editor/*, fields/controls/*, builder/StudioRichTextLightbox.tsx}`
  - `cms/l10n/{opendash.pot, vi.po, error_codes.json}`
- **Acceptance Criteria:**
  1. Payload Entry (`<= 12 MiB`), Builder (`<= 8 MiB`), RichText & `core/html` (`<= 4 MiB`) lưu và render trơn tru không cắt xén ở `16 KiB` / `32 KiB` / `64 KiB` / `200 KiB` / `768 KiB`; mọi token nội bộ `OD_*` / marker đều bị `validate_unfiltered_html` từ chối, và HTML thô luôn giải mã hậu kỳ qua `RichTextNonceTable`.
  2. Chuyển đổi `AdminAndEditor` / `AdminOnly` / `None` trong Admin Settings cập nhật tức thì qua `SiteCacheEpoch::bump()` + `AuthResponse` (`/auth/login`, `/auth/me`) + `AdminI18nBootstrap`; kiểm role hoạt động đồng bộ ở mọi luồng save (kể cả bảo toàn HTML cũ khi `Editor` sửa trường khác dưới `AdminOnly`) và kiểm tra `author_user_id -> users.role` lúc render.
  3. Block `core/html` hiển thị trong Catalog & Studio Inspector với plain `<textarea>`, render raw không bọc `<div>` thừa; `check-standards.py`, `check-i18n.mjs --strict`, và mọi unit/integration/E2E test pass 100%.
- **Rollback:** Chuyển mặc định `UnfilteredHtmlPolicy::None` / `PublicCspMode::Strict` và revert `S05` (`0` SQL migration).

---

### Verification Plan

Tuân thủ quy trình kiểm chứng 3 Tầng trong `AGENTS.md`:

- **Tầng 0 (giữa các Slice trung gian `S01`..`S04`):**
  ```bash
  python3 cms/scripts/run-tests.py --check
  npm --prefix cms/admin run typecheck   # từ Slice có sửa cms/admin/
  ```
- **Tầng 1 (chạy một đợt đầy đủ sau khi hoàn thành `S05`, trước Bước 6 báo cáo Owner):**
  ```bash
  python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
  python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
  python3 .agents/scripts/check-agent-artifacts.py
  cargo fmt --manifest-path cms/Cargo.toml --all --check
  npm --prefix cms/admin run build:public-tailwind-runtime
  npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build
  node cms/scripts/check-i18n.mjs --strict
  node --test cms/admin/scripts/test-i18n-completeness.mjs
  npm --prefix cms/admin run test:fields
  npm --prefix cms/admin run test:studio-ux
  npm --prefix cms/admin run test:nav
  python3 cms/scripts/run-tests.py --changed
  cargo test --manifest-path cms/Cargo.toml -p opendash-server --bin opendash -- template_sec document theme page:: content_render settings:: plugin:: runtime_policies template_queries
  RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml -p opendash-server --test builder -- --test-threads=1
  RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml -p opendash-server --test theme -- --test-threads=1
  RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml -p opendash-server --test site_media_seo -- --test-threads=1
  RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml -p opendash-server --test ops -- --test-threads=1
  git diff --check
  ```
- **Browser E2E thực chạy (`Chrome Playwright` trong `.venv-e2e`):**
  - Thêm bộ test `cms/scripts/open_theme_freedom_e2e.py` kiểm chứng thực tế qua trình duyệt: (1) Theme dùng `{% extends %}`, `<iframe>`, `onclick`, `@import` ngoài & Public CSP `Off` -> `Strict` toggle (vẫn giữ CSP `/admin`); (2) Theme `"tailwind": "runtime"` & `<style type="text/tailwindcss">@theme { ... }</style>` (kể cả trong `core/html` & Studio iframe) biên dịch ra computed styles; (3) Template không có `od:layout` dùng `{{ od_content() }}` + `core/template-part` trong Page Builder + `od_query()` hiển thị danh sách CPT; (4) Lưu và render bài viết `> 40 KiB` chứa `<section>`/`<details>`/`<iframe>` qua TinyMCE + block `core/html` plain textarea, kiểm tra `AdminOnly` author-role isolation; đồng thời chạy lại `cms/scripts/builder_ergonomics_e2e.py` và `cms/scripts/live_editable_themes_e2e.py`.
- **Tầng 2 (theo đợt release hoặc khi Owner yêu cầu):**
  - `python3 cms/scripts/run-tests.py --group all --release` (không tự chạy trên mỗi Feature PR theo `AGENTS.md`).
