# Cloud Template Library — Universal Studio/Admin Cloud Catalog, Media Sideloader & Public Gallery

- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner approved the 5-pillar architecture and 3 scope choices (`"1. cả 2 nút đi / 2. dựng luôn mẫu hoàn chỉnh / 3. mở thêm 1 trang duyệt công khai. Mình chốt theo hướng bên trên"`) and directed executing Phase 1 (`"làm phần khung đi"`) in chat on 2026-12-06.
- **Scope:** Cloud Template Library (`CloudLibraryV1`), Studio & Admin Cloud Catalog UI, SSRF-Safe Backend Proxy & SHA-256 Deduplicating Single-Tx Media Sideloader, Cloud Packaging Pipeline & Public `/templates` Gallery Framework (`opendashcms-theme`)
- **Author:** Orion / Elephant
- **Created:** 2026-12-06
- **Baseline:** `c00ab2c82`
- **Goldfish Review:** Round 1 (`egm-design`, `egm-codebase-details`, `egm-structural` · 2026-12-06 · `0` unresolved Blocker/Major · see [goldfish_review_report.md](reviews/cloud-template-library/goldfish_review_report.md))
- **Related Specs & ADRs:** [Nâng cấp Toàn diện Core Builder Blocks (Token-First)](universal-builder-blocks-and-ai-ux.md), [OpenDash Admin Design System Style A](../contracts/ADMIN_UI_STYLE_A.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [M8 Writer & Recovery Inventory](../contracts/M8_WRITER_INVENTORY.md), [Product Requirements](../product/PRODUCT_REQUIREMENTS.md)
- **Migrations:** `0` *(không thay đổi `sqlite_schema`; pattern lưu ở `entry_builder_documents`, page lưu ở `content_entries.values_json["body"]` với `content_mode = 'builder'`, ảnh lưu ở `media_assets` & `media_variants`)*
- **New Dependencies:** `0` *(không thêm Rust crate hay npm package; dùng lại `reqwest`, `sha2`, `url`, `serde`, `tokio`)*
- **Feature Branch:** `feat/cloud-template-library`

---

## Overview

OpenDash CMS hiện chỉ cho phép chèn mẫu có sẵn từ **Active Theme Patterns** (`theme.json` `patterns[]`) hoặc tạo **Synced Patterns** thủ công ở [PatternsPage.tsx](../../cms/admin/src/features/patterns/PatternsPage.tsx). Khi người dùng cài đặt bất kỳ website mới nào và muốn kéo nhanh các Section (Hero, Features, Pricing, Testimonials, Stats, CTA...) hoặc Full Page Layouts (Landing, About, Services...) từ thư viện chung của **OpenDash (`https://opendashcms.com`)**, hệ thống chưa có cơ chế kết nối Cloud Library đồng bộ cho cả **Explore all patterns** trong Studio ([PatternLibraryModal.tsx](../../cms/admin/src/builder/PatternLibraryModal.tsx)) lẫn màn hình **Appearance → Patterns** trong Admin Web.

Đặc tả này chia làm **2 Pha rõ ràng** để khớp lộ trình nâng cấp Core Blocks & Skills đang diễn ra của Owner:
- **Pha 1 (PR này — `S01`–`S04`):** Hoàn thiện toàn bộ **Phần Khung Kỹ thuật & Giao diện**:
  1. Chuẩn hợp đồng `CloudLibraryV1` độc lập theme (chỉ dùng `core/*` blocks di động theo ngữ cảnh, kiểm tra tương thích động đối chiếu `RegistryCatalog<RegisteredBlockSchema>` hiện hành, hỗ trợ placeholder ảnh `$media:<key>`).
  2. Proxy backend SSRF-safe + RAM cache `ETag` + tự động sideload & khử trùng ảnh về `media_assets` nội bộ qua `/api/admin/cloud-library*` (`0` SQL migration, không vi phạm Admin CSP `connect-src 'self'`, ghi DB nguyên tử trong **1 `BEGIN IMMEDIATE` transaction** và không giữ `MutationLease` qua HTTP hay decode ảnh).
  3. Giao diện dùng chung `<CloudLibraryBrowser />` + `<CloudTemplatePreviewModal />` chuẩn Style A gắn vào **cả 2 nơi**: tab `Cloud library` trong Studio (`Insert a copy`) và tab `#/patterns/cloud` trên Admin Patterns (**cả 2 nút**: `Save to My Patterns` & `Create draft page`).
  4. Công cụ đóng gói & kiểm chuẩn `cms/scripts/build-cloud-library.py` kèm 2 mẫu smoke-test có `.webp` media thật, và khung trang công khai `/templates` trên [opendashcms-theme](../../cms/examples/themes/opendashcms-theme/theme.json).
- **Pha 2 (`S05` — đã hoàn tất trong mã nguồn repo trên `feat/cloud-library-pack`):** Đồng bộ `FORBIDDEN_CLOUD_BLOCKS` với Builder V2, bổ sung route tĩnh zero-proxy `GET /cloud-library/v1/{*rel_path}`, dựng trọn bộ **26 mẫu Token-First V2 (`20` Sections + `6` Full Pages)** kèm **15 asset `.webp` (`148.7 KiB`)**, công cụ chụp preview CMS thật [capture-cloud-library-previews.py](../../cms/scripts/capture-cloud-library-previews.py) (**52** ảnh Desktop/Mobile `.webp`), đấu nối `opendashcms-site`, và viết runbook phát hành [cloud-library-publishing.md](../operations/cloud-library-publishing.md). Live deploy `https://opendashcms.com` chờ Owner thực hiện theo [live-main-demo.md](../operations/live-main-demo.md).

---

## The Problem

Qua kiểm chứng mã nguồn trực tiếp trên `origin/main@c00ab2c82`, có **6 điểm kỹ thuật bắt buộc** phải xử lý chuẩn xác:

| Điểm kỹ thuật / rào cản thực tế | Vị trí mã nguồn tại `c00ab2c82` | Nguyên nhân gốc rễ |
| :--- | :--- | :--- |
| **Admin SPA bị CSP khóa `connect-src 'self'`** | `cms/crates/opendash-server/src/routes/public_csp.rs#L207-L226` | Trình duyệt trong `/admin` không thể `fetch()` trực tiếp `https://opendashcms.com/cloud-library/v1/*`, chỉ tải được ảnh `<img>` qua `img-src ... https:`. |
| **Builder bắt buộc ảnh phải là `media_id` nội bộ trong `media_assets`** | `cms/crates/opendash-server/src/storage/builder/patterns_and_refs.rs#L48-L105`, `cms/crates/opendash-server/src/media/service.rs#L38-L76` | Mọi block ảnh lưu `media_id` (64-hex); lưu URL ngoài sẽ bị `validate_media_refs_in_tx` từ chối `400 Bad Request`. |
| **`media_assets.content_sha256` băm bytes sau re-encode & có `media_replace`** | `cms/crates/opendash-server/src/media/ingest.rs#L103-L145`, `cms/crates/opendash-server/src/media/service.rs#L6-L35`, `cms/crates/opendash-server/src/storage/media/queries.rs#L168-L200` | `decode_image` re-encode ảnh trước khi tạo `decoded.id` (`content_sha256`), còn `media_replace` đổi `content_sha256` giữ nguyên `media_assets.id`. Cache RAM theo `raw_sha256` phải lưu kèm `decoded_sha256` và đối chiếu cả `id` lẫn `content_sha256` trong DB. |
| **`page` lưu Builder AST trong `values_json.body`, không phải `entry_builder_documents`** | `cms/crates/opendash-server/src/storage/builder/read_and_preview/mutate_entry_builder.rs#L115-L282`, `entry_builder_snapshot.rs#L146-L168`, `mutations_and_save.rs#L305-L372` | Chỉ `type_key == "pattern"` dùng `entry_builder_documents`; `page` serialize comment-blocks vào `values_json["body"]` (`content_mode = 'builder'`) và xóa dòng trong `entry_builder_documents`. |
| **Tách nguyên tử Transaction & không giữ `MutationLease` lúc decode/staging** | `cms/crates/opendash-server/src/media/ingest.rs#L104-L129`, `cms/crates/opendash-server/src/storage/media/queries.rs#L168-L335` | `decode_image` + WebP encoding giữ CPU & `DECODE_SLOTS(2)`; gọi decode/staging từng ảnh ngoài `MutationLease` rồi gom media insert + tạo Pattern/Page + `sync_claims_in_tx` + `entry_search_fts` + `entry_revisions` vào **1 `BEGIN IMMEDIATE` tx** tránh leak file/dòng rác và tránh `DrainTimeout (30s)`. |
| **Khóa cứng danh sách block & `BuilderDocument` `deny_unknown_fields` sẽ vỡ khi nâng cấp** | `cms/crates/opendash-core/src/builder/document.rs#L8-L116`, `cms/admin/src/builder/PatternLibraryModal.tsx#L93-L170`, `cms/scripts/check_admin_style_a.py#L291-L358` | Khi Owner thêm block/prop mới, `CloudTemplatePackageV1.document` cần parse qua `Value` trước khi ép `BuilderDocument` để báo đúng `requires_newer_cms`, đồng thời `features/cloud-library/` chạy strict Style A (0 `shadow-*`, 0 raw `<button>`, 0 `slate`/`sky`). |

---

## Goals

1. **Tương thích mọi Theme & Không phụ thuộc cứng phiên bản Block:**
   - Gói `CloudTemplatePackageV1` chỉ sử dụng block `core/*` di động (chặn `core/pattern-ref`, `core/contact-form`, `core/template-part`, `core/entry-*`, `core/archive-*`, `core/search-*`, `core/menu`, `core/site-brand`, `core/video`, `core/html`; chỉ cho `core/list` ở `kind: "page"` và từ chối nếu import vào `save_pattern`).
   - Remote JSON DTOs (`CloudCatalogIndexV1`, `CloudTemplatePackageV1`, ...) **không dùng `#[serde(deny_unknown_fields)]`**; `document` được đọc qua `serde_json::Value` trước khi giải mã sang `BuilderDocument`; tính tương thích động (`compatible`, `missing_blocks`, `requires_newer_cms`) bằng `evaluate_item_compatibility` (pure-Rust SemVer + `RegistryCatalog<RegisteredBlockSchema>`).
2. **Sideload & Khử trùng Media Nguyên tử (`0` Hotlink, `0` Migration, Anti-SSRF):**
   - Backend dùng HTTP client tạo mới theo từng lần `resolve_and_pin_addrs_async` + `PinnedDnsResolver`, tắt redirect, tắt proxy, `https_only(true)` mặc định (chỉ cho loopback HTTP khi `OPENDASH_CLOUD_LIBRARY_ALLOW_LOOPBACK=1` **và** host của base URL là loopback), giới hạn kích thước từng loại tải (`index <= 2 MiB`, `item <= 2 MiB`, `total_assets <= 48 MiB`) và timeout (`connect 5s`, `per-request 15s`, `total_import 45s`, `Semaphore(2)`).
   - Cache RAM `asset_sha_cache` (giới hạn `1,024` mục) map `raw_sha256 -> { media_id, decoded_sha256 }` và xác thực `id` + `content_sha256` + `lifecycle_state = 'active'` trước & trong writer tx để an toàn tuyệt đối trước `media_replace` hay media vừa bị xóa.
3. **Đồng bộ Trải nghiệm trên Studio, Admin Patterns & Trang Công khai `/templates`:**
   - **Studio (`Explore all patterns`):** Tab thứ 3 `Cloud library` (`admin` và `editor` đang soạn bài/trang), xem trước Desktop/Mobile và `Insert a copy` chèn bản sao vào bản nháp (không cho đổi tab khi đang insert, hủy `AbortController` khi đóng, vô hiệu hóa khi `!csrfToken`).
   - **Admin Web (`Appearance → Patterns → Cloud library`, `#/patterns/cloud`):** Tuân thủ chuẩn IA OpenDash (`admin`-only như các màn hình khác trong `Appearance`, bảo toàn [test-admin-navigation.mjs](../../cms/admin/scripts/test-admin-navigation.mjs)); hiển thị đủ cả **2 nút** trên từng mẫu và modal xem trước: **`Save to My Patterns`** (tạo `pattern`, gắn badge `Saved`, tự sinh `-2..-99` cắt gọn trong 64 ký tự nếu lưu lại) và **`Create draft page`** (tạo `page` luôn ở trạng thái **`draft`**, dùng `resolve_auto_unique_slug_for_locale_in_tx`, lưu AST vào `values_json.body` với `page_layout_key = None`, mở thẳng `#/studio/entry/page/{id}`).
   - **Public Website (`opendashcms-theme` `/templates`):** Block `opendashcms-theme/cloud-library-gallery` (`data-cloud-catalog-url` mặc định `/cloud-library/v1/index.json`) + `assets/cloud-gallery.mjs` dựng DOM bằng `createElement` + `textContent` (`0` `innerHTML`, chữ đã localized đi qua `render.html` để `check-i18n --strict` quét đủ), tương thích `PublicCspMode::Strict`.

---

## Non-Goals

- **Chưa dựng bộ ~24+ mẫu sản phẩm đầy đủ & chưa deploy lên `opendashcms.com` live trong PR Pha 1 (`S05`):** Để tránh làm lại bộ mẫu khi Owner đang nâng cấp Core Blocks & Skills, Pha 1 chỉ tạo **2 mẫu smoke-test chuẩn** (`hero-split-token` Section + `saas-landing-starter` Full Page) để kiểm thử end-to-end thật qua Studio, Admin, Media Sideloader và `/templates`.
- **Không lưu trạng thái Cloud Catalog vào SQLite hay tạo SQL migration mới:** Catalog `index.json` chỉ cache trong RAM của `opendash-server` (`TTL = 15 phút` + `ETag` `If-None-Match` + cooldown `15s` + singleflight cho `?refresh=true`).
- **Không mở nhóm `Appearance` (`#/patterns/cloud`) cho `editor` trong Admin Web:** Theo chuẩn phân quyền IA của OpenDash ([AdminShellMenu.tsx](../../cms/admin/src/shell/AdminShellMenu.tsx)), nhóm `Appearance` thuộc `adminOnly: true`; `editor` sử dụng Cloud Library trực tiếp trong Studio (`Explore all patterns -> Cloud library`) và API backend `prepare_document` / `create_draft_page` vẫn kiểm đủ `page` Builder & field ACL cho cả `admin` và `editor`.
- **Không biến `POST /api/admin/cloud-library/import` thành trình tạo `page` tự xuất bản (`published`):** `create_draft_page` luôn ghi `publication_status = 'draft'`.

---

## Alternatives Considered

| Phương án đã cân nhắc | Lý do chọn / từ chối |
| :--- | :--- |
| **Gọi `fetch('https://opendashcms.com/cloud-library/v1/...')` thẳng từ React Admin (Browser)** | **Từ chối.** Vi phạm Admin CSP `connect-src 'self'`, không thể tự động sideload ảnh từ Cloud vào `media_assets` nội bộ và buộc phải gửi raw JSON không có `media_id` thật khiến Builder save lỗi `400`. |
| **Mở bảng SQLite mới `cloud_catalog_cache` / `cloud_imported_assets`** | **Từ chối.** Gây tốn 1 SQL migration và tăng `compiled_schema_budget` không cần thiết trong khi catalog chỉ cần RAM cache + `ETag`, còn media dedup đã có sẵn `media_assets.content_sha256` & `asset_sha_cache` trong RAM. |
| **Mở chuỗi 3 transaction rời (`upload_image` × N → `create_entry` → `save_entry_builder`)** | **Từ chối (sau Goldfish Round 1).** Dễ để lại ảnh mồ côi hoặc page/pattern rỗng nếu bước giữa lỗi hoặc bị plugin `ContentBeforeSave` veto, đồng thời giữ `MutationLease` qua `DECODE_SLOTS`. Chọn preflight + decode/staging hoàn toàn ngoài lease, sau đó gom trọn bộ write vào **1 `BEGIN IMMEDIATE` transaction**. |
| **Dùng SQLite/API động trên `opendashcms.com` thay cho bundle tĩnh `/cloud-library/v1/*`** | **Từ chối.** Endpoint tĩnh (`index.json` ~25–40 KB gzip, `items/<slug>.json`, `assets/*`, `previews/*`) chịu tải cực cao, CDN-friendly, kiểm chứng SHA-256 deterministic tại build time và không cần nâng cấp binary live khi thêm mẫu mới ở Pha 2. |

---

## Non-Functional Requirements

- **Hiệu năng & Bộ nhớ:**
  - `GET /api/admin/cloud-library` phục vụ từ RAM cache `< 5 ms` khi còn hạn (`TTL = 15m`), dùng singleflight + cooldown `15s` khi `?refresh=true`.
  - Giới hạn kích thước mạng: `index.json <= 2 MiB`, `items/<slug>.json <= 2 MiB`, mỗi ảnh `<= crate::media::MAX_MEDIA_BYTES (8 MiB)`, tổng dung lượng ảnh tải về trong 1 lần import `<= 48 MiB`, giải mã & staging tuần tự từng ảnh và giải phóng ngay buffer raw bytes.
  - Concurrency & Timeout: `Semaphore(2)` đồng thời cho import; `connect_timeout = 5s`, `per_request_timeout = 15s`, `total_import_timeout = 45s`; **0s** giữ `MutationLease` trong lúc gọi HTTP hoặc `decode_image`.
- **Bảo mật & Cách ly Dữ liệu:**
  - Chặn SSRF qua `resolve_and_pin_addrs_async` + `PinnedDnsResolver` + `.redirect(Policy::none())` + `.no_proxy()`, `.https_only(true)` cho mọi origin không phải loopback, và kiểm tra hậu chuẩn hóa đường dẫn trong `resolve_safe_cloud_asset_url` (`%2e`, `\`, `\0`, userinfo, `base_url.path()` prefix).
  - Bật Safe Mode (`503 Service Unavailable`) và biến `OPENDASH_CLOUD_LIBRARY_DISABLED=1` (`503 Service Unavailable`) chặn hoàn toàn outbound egress.
  - Chuỗi CSP `PublicCspMode::Strict` được tôn trọng trên `/templates`: DOM dựng bằng `createElement` + `textContent` (`0` `innerHTML`), chỉ nhận URL preview bắt đầu bằng `/` hoặc `https://` (`http://` chỉ ở test loopback không strict).
- **Khả năng Bảo trì & Ràng buộc Codebase:**
  - `opendash-core` không I/O/HTTP/SQL; 100% SQLite queries nằm trong `storage/cloud_library.rs` & `storage/media/queries.rs`; mọi route mới wire qua `routes/mod.rs` & `app_setup.rs` (giữ nguyên `app.rs` dưới trần `883` LOC).
  - Mọi file `.rs`/`.ts`/`.tsx` mới `<= 600` LOC; `BuilderEditorCore.tsx` không vượt quá `600` LOC; 100% chuỗi UI/lỗi mới qua `check-i18n.mjs --strict` & `check_admin_style_a.py` (`0` failures).

---

## Open Questions

Không có câu hỏi mở — toàn bộ hướng triển khai (cả 2 nút `Save to My Patterns` + `Create draft page`, trang công khai `/templates`, phân quyền IA, single-tx atomic ingest và chia Pha 1/Pha 2) đã được Owner chốt và kiểm chứng qua Goldfish Round 1.

---

## Critical User Journeys (CUJs)

### CUJ 1: Người dùng Chèn Mẫu Cloud Trực tiếp trong Studio (`Explore all patterns`)
- **Given:** Quản trị viên (`admin`) hoặc Biên tập viên (`editor`) đang chỉnh sửa `page`/`post` trong Studio, mở modal **Explore all patterns** và chuyển sang tab **`Cloud library`**.
- **When:** Hệ thống gọi `GET /api/admin/cloud-library`, người dùng lọc theo `Sections` / `Full pages`, danh mục hoặc `Collection`, mở `<CloudTemplatePreviewModal />` xem trước Desktop/Mobile, rồi bấm **`Insert a copy`**.
- **Then:** Frontend gửi `POST /api/admin/cloud-library/import` (`mode: "prepare_document"`, kèm `target_context` & CSRF token); server giải mã/sideload ảnh chưa có (ngoài lease), ghi media mới trong lease ngắn, thay toàn bộ `$media:<key>` bằng `media_id` nội bộ và trả `BuilderDocument` (`200 OK`). Studio nhân bản ID node mới chèn vào tài liệu nháp mà chưa công khai ra site; hỗ trợ `Undo`, không cho đổi tab trong lúc đang insert và giữ nguyên nháp nếu gặp `401`.

### CUJ 2: Quản trị viên Lưu Cloud Section thành Synced Pattern hoặc Tạo Draft Page từ `#/patterns/cloud`
- **Given:** Quản trị viên truy cập **Appearance → Patterns → Cloud library** (`#/patterns/cloud`).
- **When:** Chọn một mẫu Section bấm **`Save to My Patterns`**, bấm **`Save to My Patterns`** lần 2 trên cùng mẫu, hoặc chọn một mẫu Full Page bấm **`Create draft page`**.
- **Then:** Lần 1 tạo Pattern nội bộ với slug gốc (lưu AST ở `entry_builder_documents`) và hiện badge **`Saved`**, ảnh chỉ tải **1 lần**; lần 2 tự sinh slug `<slug>-2` (cắt tiền tố bảo đảm `<= 64` ký tự) và tái sử dụng ảnh qua `asset_sha_cache` (`media_id` + `decoded_sha256` active); còn `Create draft page` dùng **1 `BEGIN IMMEDIATE` transaction** tạo `page` ở trạng thái **`draft`** (`content_mode = 'builder'`, AST comment-blocks lưu trong `values_json.body`, `page_layout_key = None`, slug qua `resolve_auto_unique_slug_for_locale_in_tx`, công khai trả `404`) rồi chuyển thẳng tới `#/studio/entry/page/{id}`.

### CUJ 3: Chống SSRF, Cô lập Quyền hạn & Bền bỉ khi Tải Lỗi / Safe Mode
- **Given:** Catalog remote trả `asset.url` trỏ origin khác hoặc `%2e%2e` traversal / IP nội bộ, hoặc `editor` gửi `mode: "save_pattern"`, hoặc `page` bị tắt `Builder` / khóa `body` ACL cho `admin`, hoặc site ở Safe Mode (`recovery_safe_mode = true`) / `OPENDASH_CLOUD_LIBRARY_DISABLED=1`, hoặc mẫu yêu cầu block chưa có / `min_cms_version` cao hơn.
- **When:** Server xử lý catalog hoặc import.
- **Then:** `resolve_safe_cloud_asset_url` + `PinnedDnsResolver` chặn SSRF; `editor` bị `403 Forbidden` ở `save_pattern` (vẫn dùng được `prepare_document`, và dùng được `create_draft_page` nếu `page` còn `Builder` & không khóa ACL); Safe Mode hoặc Disabled trả `503 Service Unavailable`; mẫu thiếu block hoặc lỗi schema hiển thị rõ trạng thái không tương thích và bị chặn import trước khi tải ảnh.

### CUJ 4: Duyệt Toàn Bộ Thư Viện Công Khai trên `/templates` (`opendashcms-theme`) & Đóng gói Tĩnh
- **Given:** Nguồn mẫu trong `cms/cloud-library/` được build bằng `python3 cms/scripts/build-cloud-library.py --output-dir <dist>/v1`.
- **When:** Khách truy cập mở `/templates` trên `opendashcms-theme` có reverse proxy cùng origin phục vụ `/cloud-library/v1/index.json` (và `previews/*`).
- **Then:** Trang dựng DOM an toàn không cần đăng nhập, lọc `All | Sections | Full Pages`, danh mục, collection, tìm kiếm, mở `<dialog>` xem ảnh lớn Desktop/Mobile + hướng dẫn sử dụng trong Studio/Admin, đạt `0` console error, `0` lỗi CSP kể cả ở `Strict`, và `0` tràn ngang trên `1440×900` & `390×844`.

---

## Technical Plan (Architecture)

### 1. Giao thức Dữ liệu & Kiểm tra Tĩnh (`opendash-core::cloud_library`)
- **DTOs mở rộng (`#![forbid(DenyUnknownFields)]` — không gắn `deny_unknown_fields`):**
  - `CloudCatalogIndexV1` (`schema_version: 1`, `generated_at`, `categories`, `collections`, `items` max `1,000`).
  - `CloudCatalogItemV1` (`slug`, `title`, `kind: Section | Page`, `category`, `collection`, `tags`, `description`, `preview_url`, `mobile_preview_url`, `item_url`, `block_count`, `required_blocks`, `min_cms_version`, `content_sha256`, `updated_at`).
  - `CloudTemplatePackageRawV1`: `document: serde_json::Value`, giải mã sang `BuilderDocument` kèm phân loại lỗi cấu trúc mới vs lỗi block không hợp lệ (`parse_cloud_document_value`).
  - `CloudTemplateAssetV1` (`key` `[a-z0-9_-]`, `url`, `sha256` 64-hex raw bytes, `mime_type` thuộc `image/webp | image/png | image/jpeg`, `filename`, `title`, `alt`).
- **Kiểm tra Portable Core Blocks & Placeholder `$media:<key>`:**
  - Chặn toàn bộ block không thuộc `core/*` và danh sách `FORBIDDEN_CLOUD_BLOCKS`: `core/pattern-ref`, `core/contact-form`, `core/template-part`, `core/entry-title`, `core/entry-featured-image`, `core/entry-meta`, `core/entry-excerpt`, `core/entry-terms`, `core/entry-field`, `core/entry-content`, `core/entry-author-box`, `core/entry-prev-next`, `core/entry-related`, `core/archive-loop`, `core/archive-title`, `core/archive-pagination`, `core/taxonomy-filter`, `core/search-results`, `core/search-title`, `core/menu`, `core/site-brand`, `core/video`, `core/html`. Riêng `core/list` chỉ cho phép khi `kind == Page` (và bị chặn khi `mode == save_pattern`).
  - `validate_template_package_assets(&pkg, catalog: Option<&RegistryCatalog<RegisteredBlockSchema>>)`: duyệt `FieldSpec` (`Media`, `Gallery`, đệ quy `Group`/`Repeater`) khi có `catalog` (tránh false-positive trên text/code) để cấm rò rỉ raw 64-hex `media_id` cục bộ; quét toàn bộ prop string thu thập mọi `"$media:<key>"` và bắt buộc tồn tại trong `pkg.assets`.
  - `evaluate_item_compatibility`: so sánh SemVer pure-Rust (`major.minor.patch`) giữa `min_cms_version` với `env!("CARGO_PKG_VERSION")` và kiểm tra từng `required_blocks` có tồn tại `active + declared` trong `catalog`.
  - `resolve_safe_cloud_asset_url(base_url, raw)`: từ chối `\`, `\0`, userinfo, `#`, `%2e`/`%2E` trước khi gọi `base_url.join(raw)`, rồi kiểm tra URL sau chuẩn hóa giữ đúng `(scheme, host, port)` và `resolved.path().starts_with(base_url.path())`.

### 2. Backend Proxy, RAM Cache & Single-Tx Sideloader (`opendash-server`)
- **Tách Module & Ranh giới Storage:**
  - `cms/crates/opendash-server/src/cloud_library/{mod.rs, transport.rs}` *(mới)*: đọc `OPENDASH_CLOUD_LIBRARY_URL` (mặc định `https://opendashcms.com/cloud-library/v1/`), `OPENDASH_CLOUD_LIBRARY_ALLOW_LOOPBACK`, `OPENDASH_CLOUD_LIBRARY_DISABLED`. Tái sử dụng `resolve_and_pin_addrs_async` + `PinnedDnsResolver` cho từng request (`pool_max_idle_per_host(0)`, `redirect(Policy::none())`, `no_proxy()`), giữ `.https_only(true)` trừ khi `allow_loopback == true && is_loopback_host(base_url)`.
  - Cache catalog trong RAM (`TTL = 15m` + `ETag` `If-None-Match` + cooldown `15s` & `tokio::sync::Mutex` singleflight cho `?refresh=true`); `Semaphore(2)` giới hạn concurrent imports; `asset_sha_cache` giới hạn `1,024` mục lưu `raw_sha256 -> { media_id, decoded_sha256 }`.
  - `cms/crates/opendash-server/src/storage/media/queries.rs`: tách internal helper `allocate_or_save_with_variants_in_tx(tx, store, template, stage_path, decoded_image, variants)` để cả `allocate_or_save_with_variants` lẫn `storage/cloud_library.rs` dùng chung một logic dedup + promote file mà không lặp code.
  - `cms/crates/opendash-server/src/storage/cloud_library.rs` *(mới)*: sở hữu 100% SQLite queries (`list_existing_pattern_slugs`, `verify_active_media_sha_in_conn`, `next_available_pattern_slug` với prefix trim giữ `<= 64` chars, `commit_cloud_pattern_import_in_tx`, `commit_cloud_draft_page_import_in_tx`).
  - `cms/crates/opendash-server/src/routes/cloud_library.rs` *(mới, gắn vào `routes/mod.rs::merged_extension_routers()` và `app_setup.rs::attach_pre_origin_extensions`)*:
    - `GET /api/admin/cloud-library`: `require_session`, `Cache-Control: no-store`.
    - `POST /api/admin/cloud-library/import` (`DefaultBodyLimit::max(16 * 1024)`): gọi trực tiếp `require_session_with_csrf(&headers, &state.db).await?` ngay đầu handler (đáp ứng `check-standards.py` `direct_csrf_guard`); nếu `mode == SavePattern` kiểm thêm `Role::Admin` (`403`).
- **Two-Stage Atomic Flow:**
  1. *Preflight ngoài `MutationLease`:* Kiểm Safe Mode / Disabled (`503`), kiểm RBAC & `page` effective schema (`load_effective_content_schema`, `ContentSupport::Builder`, `check_entry_role_gate_before_lookup`, `check_entry_body_edit_acl`, mặc định hóa trường non-defaulted nếu cần / trả `422` nếu thiếu trường `required`), tải item (verify `content_sha256`, retry 1 lần forced refresh catalog nếu lệch, vẫn lệch trả `502`), kiểm `evaluate_item_compatibility` & context target (`prepare_document` nhận `target_context` mặc định `EntryBody("page")`, `SavePattern` dùng `BuilderContextTarget::Pattern`), giải phóng byte tải về sau khi chạy `decode_image` + `stage_image_bundle` (`StagingCleanupGuard`) từng ảnh một ngoài `MutationLease`; với `SavePattern`/`CreateDraftPage` chạy luôn `hooks.dispatch_content_before_save_for_actor` ngoài writer lock.
  2. *Single `BEGIN IMMEDIATE` Commit (`state.coordinator.admit_mutation()`):* Tái kiểm `verify_active_media_sha_in_conn`, promote các ảnh đã staged qua `allocate_or_save_with_variants_in_tx`, rewrite `$media:<key>` -> verify `0` placeholder sót, chạy `sanitize_disallowed_builder_doc` (dùng `resolve_caller_unfiltered_html_in_conn(..., &state.runtime_config.portable, state.recovery.is_safe_mode(), actor.user.role)`) + `validate_for_save_with_html_policy` + `has_nested_pattern_or_list_with_schemas` + `validate_document_block_refs_in_conn` + `validate_media_refs_in_tx`, rồi lưu:
     - `PrepareDocument`: commit media (nếu có ảnh mới) và trả `{ mode: "prepare_document", slug, title, kind, document }`.
     - `SavePattern`: insert `content_entries` (`pattern`, `draft`, `builder`) + `entry_builder_documents` + `replace_entry_builder_refs` + `record_entry_revision_and_clear_autosave_in_tx`, trả `201 Created` `{ mode: "save_pattern", pattern_id, slug, title, studio_hash }`.
     - `CreateDraftPage`: dùng `resolve_auto_unique_slug_for_locale_in_tx`, serialize AST qua `serialize_builder_document_to_blocks(&normalized)` vào `values_json["body"]` (`content_mode = 'builder'`, `publication_status = 'draft'`, `page_layout_key = None`), insert `content_entries` + `replace_entry_builder_refs` + `sync_claims_in_tx` + `sync_entry_search_index_in_conn` + `record_entry_revision_and_clear_autosave_in_tx`, trả `201 Created` `{ mode: "create_draft_page", entry_id, slug, title, studio_hash }`. Nếu có lỗi trước `commit()`, rollback SQL tự động và `MediaStore::remove_paths_best_effort(&promoted)` xóa sạch file vừa promote!

### 3. Giao diện Style A cho Studio & Admin (`cms/admin/src/` + `cms/l10n/`)
- `cms/admin/src/api/cloudLibrary.ts`: định nghĩa response DTO đồng nhất và gọi `requestJson` từ `client.ts`.
- `cms/admin/src/features/cloud-library/`:
  - `CloudLibraryBrowser.tsx` & `CloudTemplatePreviewModal.tsx`: tuân thủ `check_admin_style_a.py` strict mode (`rounded-xl border border-zinc-200 bg-white` phẳng **không `shadow-*`**, mọi nút bấm dùng `<AdminButton>`, category pills dùng `<AdminButton>` hoặc `role="tab"`, modal dùng `<ModalDialog>` + `<ModalDialogHeader>`).
  - Hiển thị title/description qua biến cục bộ (`const cardTitle = item.title;`) để không phạm rule `metadata-sink` trong `i18n-inventory.mjs#L94`.
- `cms/admin/src/builder/PatternLibraryModal.tsx` & `BuilderEditorCore.tsx`: truyền `csrfToken`, thêm tab thứ 3 `Cloud library` (`data-testid="pattern-tab-cloud"`), dọn sạch `slate-*`/`sky-*`/`shadow-*` trên các thành phần trong `PatternLibraryModal.tsx` sang token Style A (`zinc-*`, `od-accent`, `<AdminAlert>`), khóa đổi tab khi `inserting !== null`, abort request khi đóng/chuyển tab, và vô hiệu hóa nút chèn khi `!csrfToken`. Giữ `BuilderEditorCore.tsx` dưới `600` LOC (chỉ thêm prop `csrfToken={csrfToken}`).
- `cms/admin/src/shell/{router.ts, AdminShellMenu.tsx}` & `cms/admin/src/features/patterns/PatternsPage.tsx`:
  - Hỗ trợ `#/patterns/cloud` (chỉ Admin, bảo toàn `test-admin-navigation.mjs`), thêm `{ label: __("Cloud library"), hash: '#/patterns/cloud' }` dưới `Patterns` (cùng `'cloud'` trong `getAdminSubLabel`), gắn `<AdminTabs wrap>` chuyển `My patterns` | `Cloud library`, hiển thị **cả 2 nút** `Save to My Patterns` & `Create draft page`.

### 4. Công cụ Đóng gói (`cms/cloud-library/`) & Trang Công khai `/templates` (`opendashcms-theme`)
- `cms/scripts/build-cloud-library.py`: Python 3.11+ stdlib (`--output-dir`, `--check`, `--self-test`) kiểm tra 100% `core/*` hợp lệ, verify SHA-256 asset thực tế, xuất `v1/{index.json,items/*.json,assets/*,previews/*}`.
- `cms/cloud-library/`: 2 mẫu smoke-test Pha 1 (`hero-split-token.json` & `saas-landing-starter.json` đều trỏ `"$media:hero_preview"` tới `assets/sample-dashboard-preview.webp`, kèm `previews/*.webp`).
- `cms/examples/themes/opendashcms-theme/`:
  - Block mới `blocks/cloud-library-gallery/{block.json, render.html}`, module `assets/cloud-gallery.mjs`, pattern `patterns/templates-cloud-library.json` (đăng ký trong `theme.json`, giữ nguyên không thêm `functions`).
  - Tất cả nhãn hiển thị cho JS đọc từ `data-i18n-*` / `<template>` trong `render.html` (sử dụng `__(..., "opendashcms-theme")`) để `check-i18n.mjs` thu thập trọn vẹn vào `.pot`/`.po`/`.mo`; JS dùng thuần `createElement` + `textContent` (`0` `innerHTML`), chỉ chấp nhận URL ảnh `/...` hoặc `https://...` trong `Strict` CSP.
  - Đăng ký page `templates` vào `cms/fixtures/opendashcms-site/pages.json` và cập nhật đủ cả `counts.published_pages` (`4 -> 5`) lẫn `sha256["pages.json"]` trong `cms/fixtures/opendashcms-site/manifest.json`.
  - `cms/scripts/cloud_template_library_e2e.py` chạy reverse proxy cùng origin phục vụ `/cloud-library/v1/*` trước `opendash` để test `/templates` trên Chrome thật sạch `0` lỗi mạng / CSP.

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- **Core (`S01`):** Sửa `cms/crates/opendash-core/src/lib.rs`; tạo mới `cms/crates/opendash-core/src/cloud_library/{mod.rs,validation.rs,tests.rs}`.
- **Server (`S02`):** Sửa `cms/crates/opendash-server/src/{main.rs,app_setup.rs,media/ingest.rs,routes/mod.rs,storage/mod.rs,storage/media/queries.rs}`, `cms/l10n/{error_codes.json,opendash.pot,vi.po}`, `docs/contracts/M8_WRITER_INVENTORY.md`, `cms/crates/opendash-server/tests/builder.rs`; tạo mới `cms/crates/opendash-server/src/cloud_library/{mod.rs,transport.rs}`, `storage/cloud_library/{mod.rs,commit.rs}`, `routes/cloud_library/{mod.rs,import.rs}`, `tests/builder/cloud_template_library.rs`.
- **Admin UI (`S03`):** Sửa `cms/admin/src/builder/{PatternLibraryModal.tsx,BuilderEditorCore.tsx}`, `cms/admin/src/features/patterns/PatternsPage.tsx`, `cms/admin/src/shell/{AdminShellMenu.tsx,router.ts}`, `cms/admin/scripts/test-admin-navigation.mjs`, `cms/l10n/{opendash.pot,vi.po}`; tạo mới `cms/admin/src/api/cloudLibrary.ts`, `cms/admin/src/features/cloud-library/{CloudLibraryBrowser.tsx,CloudTemplatePreviewModal.tsx}`.
- **Packaging, Theme Gallery & E2E (`S04`):** Sửa `cms/examples/themes/opendashcms-theme/{theme.json,assets/{site.mjs,style.css},languages/{opendashcms-theme.pot,opendashcms-theme-vi.po,opendashcms-theme-vi.mo}}`, `cms/fixtures/opendashcms-site/{pages.json,manifest.json}`; tạo mới `cms/scripts/{build-cloud-library.py,cloud_template_library_e2e.py}`, `cms/cloud-library/{categories.json,collections.json,items/hero-split-token.json,items/saas-landing-starter.json,assets/sample-dashboard-preview.webp,previews/hero-split-token.webp,previews/saas-landing-starter.webp}`, `cms/examples/themes/opendashcms-theme/{assets/cloud-gallery.mjs,blocks/cloud-library-gallery/{block.json,render.html},patterns/templates-cloud-library.json}`.

### Slice S01 - Core Schema, Compatibility Evaluator & Media Placeholder Validator (`opendash-core`)

- **Goal:** Xây dựng hợp đồng kiểu dữ liệu `CloudLibraryV1`, kiểm tra cấu trúc tĩnh độc lập theme, kiểm tra URL cùng origin + prefix và đánh giá tương thích động với `RegistryCatalog<RegisteredBlockSchema>`.
- **Dependencies:** Không (`c00ab2c82`).
- **File Ownership:**
  - *Modify:* `cms/crates/opendash-core/src/lib.rs`
  - *Create:* `cms/crates/opendash-core/src/cloud_library/mod.rs` *(new)*, `cms/crates/opendash-core/src/cloud_library/validation.rs` *(new)*, `cms/crates/opendash-core/src/cloud_library/tests.rs` *(new)*
- **Acceptance Criteria:**
  1. `opendash-core::cloud_library` biên dịch sạch với `serde`, `serde_json`, `url` (0 I/O, 0 HTTP, 0 SQL, `< 600` LOC/file); DTO remote không dùng `deny_unknown_fields`; `document` phân tách lỗi AST tương lai (`requires_newer_cms`) vs AST hỏng; lỗi dùng enum `CloudLibraryError` (không chứa raw `Err("...")`).
  2. `validate_template_package_assets` chặn toàn bộ block ngoài `core/*` và danh sách `FORBIDDEN_CLOUD_BLOCKS` (`core/pattern-ref`, `core/contact-form`, `core/template-part`, `core/entry-*`, `core/archive-*`, `core/search-*`, `core/menu`, `core/site-brand`, `core/video`, `core/html`; chỉ cho `core/list` ở `kind == Page`), quét `FieldSpec` (`Media`/`Gallery` qua `Group`/`Repeater`) khi có `catalog` để cấm rò rỉ 64-hex `media_id` mà không false-positive trên văn bản, và kiểm tra 100% `"$media:<key>"` có mặt trong `pkg.assets`.
  3. `evaluate_item_compatibility` so sánh SemVer pure-Rust với `min_cms_version` + kiểm tra động `required_blocks` trên `RegistryCatalog<RegisteredBlockSchema>`; `rewrite_document_media_placeholders` thay toàn bộ `$media:<key>` và xác nhận `0` placeholder sót lại; `resolve_safe_cloud_asset_url` chặn `%2e`/traversal/userinfo/fragment và ép cùng `(scheme, host, port)` + `base_url.path()` prefix hậu chuẩn hóa.
  4. Unit tests trong `cloud_library::tests` bao phủ đầy đủ ca hợp lệ và ca lỗi và pass 100%.
- **Rollback:** Gỡ `pub mod cloud_library;` khỏi `lib.rs` và xóa thư mục `cms/crates/opendash-core/src/cloud_library/`.

### Slice S02 - Backend Proxy, RAM Cache, Single-Tx Sideloader & Admin Endpoints (`opendash-server`)

- **Goal:** Cài đặt `CloudLibraryService`, Pinned-DNS HTTP transport, helper chung `allocate_or_save_with_variants_in_tx` trong `storage/media/queries.rs`, `storage/cloud_library.rs`, và 2 route `/api/admin/cloud-library` + `/api/admin/cloud-library/import` (`0` SQL migration, không sửa `app.rs` hay `state.rs`).
- **Dependencies:** `S01`.
- **File Ownership:**
  - *Modify:* `cms/crates/opendash-server/src/{main.rs,app_setup.rs,media/ingest.rs,routes/mod.rs,storage/mod.rs,storage/media/queries.rs}`, `cms/l10n/{error_codes.json,opendash.pot,vi.po}`, `docs/contracts/M8_WRITER_INVENTORY.md`, `cms/crates/opendash-server/tests/builder.rs`
  - *Create:* `cms/crates/opendash-server/src/cloud_library/{mod.rs,transport.rs}` *(new)*, `cms/crates/opendash-server/src/storage/cloud_library/{mod.rs,commit.rs}` *(new)*, `cms/crates/opendash-server/src/routes/cloud_library/{mod.rs,import.rs}` *(new)*, `cms/crates/opendash-server/tests/builder/cloud_template_library.rs` *(new)*
- **Acceptance Criteria:**
  1. 100% SQLite queries nằm trong `storage/cloud_library.rs` & `storage/media/queries.rs`; wire service qua `app_setup::attach_pre_origin_extensions` & `routes::merged_extension_routers()`; **không** giữ `MutationLease` trong khi fetch mạng hay chạy `decode_image`/staging (`DECODE_SLOTS`); gom toàn bộ DB writes + promote file của `SavePattern` / `CreateDraftPage` vào **1 `BEGIN IMMEDIATE` transaction** kèm xóa file bồi hoàn nếu rollback (`M8_WRITER_INVENTORY.md` được cập nhật).
  2. `GET /api/admin/cloud-library` yêu cầu `require_session`, trả `503` khi Safe Mode hoặc `OPENDASH_CLOUD_LIBRARY_DISABLED=1`, dùng RAM cache 15 phút + `ETag` (`If-None-Match`) + `15s` singleflight cooldown cho `?refresh=true`, lọc `kind`/`category`/`collection`/`q`, trả `compatibility` và `saved_pattern_id`.
  3. `POST /api/admin/cloud-library/import` gọi trực tiếp `require_session_with_csrf` trong handler body, kiểm tra `Admin` cho `SavePattern`, kiểm tra `page` `Builder` support + `check_entry_role_gate_before_lookup` + `check_entry_body_edit_acl` + required custom fields cho `CreateDraftPage`, kiểm tra `content_sha256` & `Sha256(raw_bytes)` từng ảnh trong giới hạn byte/timeout/concurrency (`Semaphore(2)`), xác thực `{ media_id, decoded_sha256 }` trong `asset_sha_cache` (`max 1,024`) trước `media_replace`, lưu `pattern` vào `entry_builder_documents` và lưu `draft` `page` (`page_layout_key = None`, slug qua `resolve_auto_unique_slug_for_locale_in_tx`) dưới dạng comment-blocks trong `values_json.body` (`content_mode = 'builder'`), dùng `resolve_caller_unfiltered_html_in_conn` theo `state.runtime_config.portable` và `validate_media_refs_in_tx` trong tx; cập nhật đủ `error_codes.json` + `.pot`/`.po`.
  4. Integration test `cloud_template_library.rs` dùng mock HTTP server kiểm chứng `401`, cache `ETag`, `editor` `403` trên `save_pattern` vs `200/201` trên `prepare_document` & `create_draft_page` (`draft`-only public `404`), dedup media qua 2 lần import + sau `media_replace`, slug `-2` khi lưu trùng, Safe Mode / Disabled `503`, và SSRF/cross-origin rejection đều pass.
- **Rollback:** Gỡ module `cloud_library` khỏi `main.rs`, `app_setup.rs`, `routes/mod.rs`, `storage/mod.rs`, khôi phục `storage/media/queries.rs`, `error_codes.json`, `M8_WRITER_INVENTORY.md`, và xóa các file mới của `S02`.

### Slice S03 - Shared Cloud Browser, Studio Tab & Admin Patterns Cloud Integration (`cms/admin` + `cms/l10n`)

- **Goal:** Xây dựng UI dùng chung `<CloudLibraryBrowser />` + `<CloudTemplatePreviewModal />` chuẩn Style A, tích hợp vào Studio `PatternLibraryModal` và Admin `#/patterns/cloud` với đủ 2 nút hành động.
- **Dependencies:** `S02`.
- **File Ownership:**
  - *Modify:* `cms/admin/src/builder/{PatternLibraryModal.tsx,BuilderEditorCore.tsx}`, `cms/admin/src/features/patterns/PatternsPage.tsx`, `cms/admin/src/shell/{AdminShellMenu.tsx,router.ts}`, `cms/admin/scripts/test-admin-navigation.mjs`, `cms/l10n/{opendash.pot,vi.po}`
  - *Create:* `cms/admin/src/api/cloudLibrary.ts` *(new)*, `cms/admin/src/features/cloud-library/{CloudLibraryBrowser.tsx,CloudTemplatePreviewModal.tsx}` *(new)*
- **Acceptance Criteria:**
  1. `PatternLibraryModal` nhận `csrfToken`, có tab thứ 3 `Cloud library` (`data-testid="pattern-tab-cloud"`), dọn token Style A (`zinc-*`, `od-accent`, `<AdminAlert>`), khóa đổi tab khi đang chèn, abort khi đóng modal, vô hiệu hóa insert khi `!csrfToken`, và chèn bản sao vào Studio draft.
  2. `#/patterns` và `#/patterns/cloud` (`adminOnly` nhất quán IA) dùng `<AdminTabs wrap>` chuyển giữa `My patterns` và `Cloud library`, submenu trái có `Cloud library` (+ `getAdminSubLabel` `'cloud'`); mỗi thẻ & modal preview trong Admin hiển thị đủ 2 nút **`Save to My Patterns`** (refresh danh sách & hiện badge `Saved` + mở Studio) và **`Create draft page`** (tạo trang nháp + mở `#/studio/entry/page/{id}`).
  3. Toàn bộ file mới/sửa tuân thủ `check_admin_style_a.py` (strict mode `0` exception: thẻ phẳng `bg-white` không `shadow-*`, dùng `<AdminButton>`, `<ModalDialogHeader>`), `BuilderEditorCore.tsx <= 600` LOC, không tràn ngang `1440×900` & `390×844`, và `node cms/scripts/check-i18n.mjs --strict` + `test:nav` pass `0` lỗi.
- **Rollback:** Xóa `api/cloudLibrary.ts` và `features/cloud-library/`, khôi phục `PatternLibraryModal.tsx`, `BuilderEditorCore.tsx`, `PatternsPage.tsx`, `AdminShellMenu.tsx`, `router.ts`, `test-admin-navigation.mjs` và các key i18n liên quan.

### Slice S04 - Cloud Packaging Pipeline (`cms/cloud-library/`) & Public `/templates` Gallery Framework (`opendashcms-theme`)

- **Goal:** Hoàn thiện công cụ build/validate `build-cloud-library.py`, 2 mẫu smoke-test chuẩn Token-First kèm media `.webp` thật, khung trang công khai `/templates` trong `opendashcms-theme`, bài Chrome Playwright E2E và kiểm chứng Tầng 1.
- **Dependencies:** `S01`–`S03`.
- **File Ownership:**
  - *Modify:* `cms/examples/themes/opendashcms-theme/{theme.json,assets/{site.mjs,style.css},languages/opendashcms-theme.pot,languages/opendashcms-theme-vi.po,languages/opendashcms-theme-vi.mo}`, `cms/fixtures/opendashcms-site/{pages.json,manifest.json}`
  - *Create:* `cms/scripts/build-cloud-library.py` *(new)*, `cms/scripts/cloud_template_library_e2e.py` *(new)*, `cms/cloud-library/{categories.json,collections.json,items/hero-split-token.json,items/saas-landing-starter.json,assets/sample-dashboard-preview.webp,previews/hero-split-token.webp,previews/saas-landing-starter.webp}` *(new)*, `cms/examples/themes/opendashcms-theme/assets/cloud-gallery.mjs` *(new)*, `cms/examples/themes/opendashcms-theme/blocks/cloud-library-gallery/{block.json,render.html}` *(new)*, `cms/examples/themes/opendashcms-theme/patterns/templates-cloud-library.json` *(new)*
- **Acceptance Criteria:**
  1. `python3 cms/scripts/build-cloud-library.py --self-test` và `python3 cms/scripts/build-cloud-library.py --check` pass `0` lỗi; xuất ra `v1/{index.json,items/*.json,assets/*,previews/*}` hợp chuẩn `CloudLibraryV1`.
  2. `opendashcms-theme` pass `opendash --check-theme`, `tests/theme opendashcms_theme`, `cms/scripts/opendashcms-site.py`, và `node cms/scripts/check-i18n.mjs --strict`; `manifest.json` cập nhật đồng bộ `published_pages: 5` và `sha256["pages.json"]`; `cloud-gallery.mjs` dùng thuần `createElement` + `textContent` và lấy toàn bộ chuỗi giao diện đã dịch từ `render.html` (`data-i18n-*`).
  3. Chrome Playwright E2E `cms/scripts/cloud_template_library_e2e.py` (chạy reverse proxy cùng origin cho `/cloud-library/v1/*`) pass trên `1440×900` và `390×844` với `0` console error, `0` CSP error và `0` horizontal overflow cho Admin `#/patterns/cloud` (cả 2 nút), Studio `Cloud library` (`Insert a copy`), và Public `/templates`.
- **Rollback:** Gỡ `cms/cloud-library/`, `build-cloud-library.py`, `cloud_template_library_e2e.py`, và hoàn tác block/pattern/l10n trong `opendashcms-theme` + `pages.json`/`manifest.json`.

### Slice S05 - Production Cloud Template Pack (26 Templates), Automated `.webp` Preview Capture & Single-Binary Feed Serving

- **Goal:** Hoàn thiện bộ sưu tập 26 mẫu Cloud Template (`20` Sections + `6` Full Pages) chuẩn Token-First & Builder V2, phục vụ `/cloud-library/v1/{*rel_path}` trực tiếp từ binary `opendash` (zero-proxy) và cung cấp runbook phát hành lên `https://opendashcms.com`.
- **Dependencies:** `S04`, Builder V2 (`PR #705`), Skills Suite V3 (`PR #706`).
- **File Ownership:**
  - *Modify:* `cms/crates/opendash-core/src/cloud_library/{mod.rs,tests.rs}`, `cms/crates/opendash-server/src/routes/cloud_library/mod.rs`, `cms/crates/opendash-server/tests/{builder.rs,builder/cloud_template_library.rs}`, `cms/scripts/{build-cloud-library.py,cloud_template_library_e2e.py,opendashcms_site/seed.py,opendashcms_site_e2e.py}`, `cms/fixtures/opendashcms-site/{docs.json,manifest.json}`, `cms/cloud-library/{categories.json,collections.json,items/*.json,assets/*,previews/*}`, `docs/{README.md,designs/cloud-template-library.md,designs/SITEMAP.md}`
  - *Create:* `cms/crates/opendash-server/src/routes/cloud_library/public_feed.rs`, `cms/crates/opendash-server/tests/builder/cloud_library_static_feed.rs`, `cms/scripts/generate-cloud-library-assets.py`, `cms/scripts/capture-cloud-library-previews.py`, `docs/operations/cloud-library-publishing.md`
- **Acceptance Criteria:**
  1. Đủ 26 mẫu đa ngành (`20` Sections + `6` Full Pages với `15` `.webp` media và `52` ảnh Desktop `800×500` / Mobile `390×620` `.webp` chụp từ CMS thật qua `capture-cloud-library-previews.py`, tổng `~1.5 MB`) đều import thành công (`201 Created`) và vượt qua `build-cloud-library.py --check`.
  2. Binary `opendash` phục vụ `GET /cloud-library/v1/{*rel_path}` từ `<site_root>/cloud-library/v1/` kèm `ETag`/`304`/`nosniff`/chặn traversal/symlink (`404` trên site thường); `cloud_template_library_e2e.py` (zero-proxy) và `opendashcms_site_e2e.py` pass với `>= 24` thẻ mẫu.
  3. Tài liệu vận hành [cloud-library-publishing.md](../operations/cloud-library-publishing.md) sẵn sàng để Owner cập nhật `https://opendashcms.com` thủ công.
- **Rollback:** Khôi phục snapshot `v1.prev` trên server theo runbook hoặc revert commit Pha 2.

---

### Verification Plan

#### Tầng 0 (Giữa các Slice trung gian `S01..S03`, `S05a`)
```bash
python3 cms/scripts/run-tests.py --check
# (Khi sửa cms/admin/: chạy thêm `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`)
```

#### Tầng 1 (Gom một đợt sau khi hoàn tất tính năng, trước Bước 6 báo cáo Owner)
```bash
python3 cms/scripts/build-cloud-library.py --self-test && python3 cms/scripts/build-cloud-library.py --check
python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
python3 .agents/scripts/check-agent-artifacts.py
cargo fmt --manifest-path cms/Cargo.toml --all --check
npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build
npm --prefix cms/admin run test:nav
node cms/scripts/check-i18n.mjs --strict
cargo test --manifest-path cms/Cargo.toml -p opendash-core
RUST_TEST_THREADS=2 python3 cms/scripts/run-tests.py --changed
cargo test --manifest-path cms/Cargo.toml -p opendash-server --test builder cloud_library_static_feed
cargo test --manifest-path cms/Cargo.toml -p opendash-server --test builder cloud_template_library
cargo test --manifest-path cms/Cargo.toml -p opendash-server --test theme opendashcms_theme
"/Users/thientran/Local Sites/opendash-workspace/.venv-e2e/bin/python" cms/scripts/cloud_template_library_e2e.py
"/Users/thientran/Local Sites/opendash-workspace/.venv-e2e/bin/python" cms/scripts/opendashcms_site_e2e.py
git diff --check
```

#### Tầng 2 (Theo đợt release)
- `python3 cms/scripts/run-tests.py --group all --release` *(chạy theo đợt release gom nhiều tính năng).*

#### Kết quả Kiểm chứng Pha 1 & Pha 2 (`S01`–`S05`)
- **Pha 1 (`PR #708`, merge `f65ac8e39`):** `run-tests.py --changed` trước merge tại `873cef3b0` (`1,116 passed; 0 failed; 3 ignored`), hậu merge `#705–#707` tại `e540446b9`..`571f7bb94` (`opendash-core` `240/240`, `builder::cloud_template_library` `2/2`, `theme::opendashcms_theme` `2/2`, `cloud_template_library_e2e.py` `PASS`).
- **Pha 2 (`feat/cloud-library-pack`, `S05`, [PR #710](https://github.com/thientran2359/opendash-cms/pull/710) — Owner chốt merge 2026-12-06):** Tầng 1 PASS trên codebase `e6f335b85` + đồng bộ fixture `docs.json`/`manifest.json` (`check-standards` + `--self-test`, `check-plans` + `--self-test`, `check-agent-artifacts`, `cargo fmt --check`, `check-i18n --strict`, Admin `typecheck`/`build`/`test:nav` `8/8`, `build-cloud-library --self-test`/`--check` `26` mẫu, `capture-cloud-library-previews.py` `26/26` import + `52` `.webp`, `run-tests.py --changed` `613 passed; 0 failed; 1 ignored` gồm `opendash-core` `240/240`, server unit `230/230`, `--test builder` `28/28`, `--test theme` `115/115` + `1` ignored; `cloud_template_library_e2e.py` PASS không cần proxy rời; `opendashcms_site_e2e.py` PASS `13` bề mặt gồm `/templates` `>= 24` thẻ mẫu) và tái kiểm chứng hậu đồng bộ `origin/main` (`28db42023` `#709`). **Chưa chạy (`NOT RUN`):** `run-tests.py --group all --release` (giữ theo đợt release Tầng 2) và thao tác deploy live lên host `https://opendashcms.com` (giữ ở bước Owner vận hành theo [`live-main-demo.md`](../operations/live-main-demo.md) & [`cloud-library-publishing.md`](../operations/cloud-library-publishing.md)).
