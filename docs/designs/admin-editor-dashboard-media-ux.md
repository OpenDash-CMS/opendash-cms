# Nâng cấp Trải nghiệm Biên tập, Dashboard & Thư viện Media (Gói 2)

* **Status:** Verified
* **Approved By:** Owner
* **Approval Evidence:** Owner approved all 4 Admin UX specs in chat on 2026-11-28 ("đồng ý triển khai toàn bộ")
* **Author:** Orion / Elephant
* **Date:** 2026-11-28
* **Baseline:** `main@4bd2427` (Triển khai tuần tự **sau Gói 1**: Gói 1 → **Gói 2** → Gói 3 → Gói 4)
* **Migrations:** Đặt trước số `0067_media_metadata_alt_title.sql` (`ALTER TABLE media_assets ADD COLUMN ...`, **+0** `sqlite_schema` objects, nhường `0064_entry_author.sql` cho `docs/designs/open-theme-engine-and-p0-dx.md`, giữ tổng schema `<= 247 / 256`)
* **Worktree / Branch:** `feat/admin-editor-dashboard-media-ux`
* **Goldfish Review:** 3-agent Goldfish (egm-design, egm-codebase-details, egm-implementation-readiness) · 2026-11-28 · main@4bd2427 · all Blockers/Majors resolved

---

## Overview

Đặc tả này là **Gói 2** (merge tuần tự sau Gói 1) trong lộ trình 4 gói nâng cấp UX quản trị viên OpenDash CMS, tập trung vào các màn hình mà biên tập viên dùng nhiều nhất hằng ngày: **Khung điều hướng & Dashboard**, **Trình soạn thảo Single Edit** (Inline RichText đầy đủ + chèn ảnh từ Media Library + thanh Lưu cố định + `Cmd+S` + SEO hoàn chỉnh), **Danh sách bài viết (`entry-table`) & Quick Edit**, và **Thư viện Media** (tìm kiếm/sắp xếp toàn thư viện phía server, kéo-thả upload, xóa hàng loạt với CAS từng mục, sửa `title`/`alt_text` tách biệt `metadata_version`, và drawer chi tiết trên mobile).

---

## The Problem

1. **Khung điều hướng & Dashboard quá sơ khai:**
   - Topbar (`AdminShell.tsx#L429-L475`) thiếu nút mở nhanh trang web công khai (`View site ↗`), logo OpenDash không dẫn về Dashboard và không hiển thị `site_title`; `pageTitle` khi sửa bài chỉ hiện đúng 1 chữ `Edit`.
   - `DashboardPage.tsx` chỉ hiển thị 4 con số tĩnh không bấm lọc được, thiếu nút tạo nhanh (`+ Bài viết`, `+ Trang`, `Mở Studio`), thiếu danh sách bài mới sửa/bản nháp gần đây, thiếu số liệu CPT và tóm tắt tin Liên hệ/404 dành riêng cho Admin.
2. **Trình soạn thảo Single Edit gò bó & thiếu bảo vệ ảnh nội bộ trong RichText:**
   - Trường `richtext` (bao gồm `body`) co thành hộp xem trước 2 dòng (`link_richtext.tsx#L118-L165`) và bắt mở popup `StudioRichTextLightbox.tsx`, **thiếu H2–H4, không chèn được ảnh Media Library vào giữa bài, thiếu bảng/code/hr/gạch ngang/undo-redo**.
   - Hiện tại: `field_media_refs.rs#L27` bỏ qua `key == "body"`; `collect_media_ids` & `collect_public_media_ids` (`validate_field_value.rs#L218-L343`) bỏ qua `FieldType::Richtext`; `media_is_referenced.rs#L420` bỏ qua `body`; `body` cho phép tối đa `200 * 1024` bytes trong khi `sanitize_richtext` mặc định giới hạn `64 KiB` / `32 KiB`; và `render_entry_body_fragment` chưa có cờ `is_preview` để phát `/api/admin/media/<id>/file` cho preview ảnh bài nháp trong Studio (`BuilderPreviewFrame.tsx`).
   - Thiếu `Cmd+S / Ctrl+S`, thanh lưu cố định (`sticky bar`), `MediaPicker` + `canonical_url` + bộ đếm ký tự + SERP preview trong hộp SEO bài viết.
3. **Danh sách bài viết (`entry-table`) & Quick Edit nặng thao tác:**
   - `EntryListPage.tsx` gọi `GET /api/admin/content-types/{type_key}/entry-table` (`parse_table_query` ở `is_builtin.rs#L71-L200` và `storage/entry_table/*`). Hiện tại `parse_table_query#L178-L185` cấm kết hợp `category_id`/`tag_id` với `(taxonomy_key, term_id)`, và `crud.rs#L25` chặn `include_descendants` khi thiếu `category_id`.
   - Thiếu thao tác Nhân bản (`Duplicate`) và `Dọn sạch Thùng rác (Empty Trash)`; ngày giờ hiện `UTC` thô; Quick Edit bắt nhập chuỗi ISO, chỉ sửa 1 taxonomy/lần, thiếu `parent_id`/`menu_order`, và kẹt cuộn ngang `<td colSpan>` trên mobile; `bulkEntryActions.ts#L82-L85` chặn cả Trash/Purge đa ngôn ngữ.
4. **Thư viện Media thiếu tìm kiếm toàn thư viện, sửa metadata & xóa hàng loạt:**
   - `GET /api/admin/media` (`routes/media/upload_and_read.rs#L31-L59`) thiếu `q`, `sort`, và header tổng số (`X-Total-Count`, trong khi `api/client.ts` chỉ trả JSON mà bỏ qua headers).
   - `media_assets` chưa có `title`, `alt_text`, `metadata_version` (nếu tăng `media_assets.version` sẽ làm gãy khóa chính `media_variants(media_id, version, ...)` ở `0058` và kích hoạt re-encode lại ảnh!); `GET /api/admin/media/{id}` chưa trả `pins` có `label` & `admin_hash` từ các bảng ref có chỉ mục (`storage/media_refs.rs` đang ở `594/600` LOC nên không thể viết thêm vào đó); chưa có xóa hàng loạt theo CAS từng mục; card Variants luôn chiếm chỗ dù `pending_images === 0`; mobile `<= 1100px` đẩy chi tiết xuống cuối trang.

---

## Goals

- Nâng cấp Single Edit với **Inline RichText Editor** (H2–H4, chèn ảnh nội bộ an toàn từ Media Library, code/pre, table, hr, Undo/Redo, HTML toggle) không thêm dependency ngoài.
- Đảm bảo mọi ảnh trong RichText (`body` classic 200 KiB và custom `FieldType::Richtext` 64/32 KiB) được **pin bảo vệ xóa**, **cấp/thu hồi public ACL (`media_is_referenced`) theo trạng thái `published`**, và **hiển thị đúng trong draft/Studio preview** qua `/api/admin/media/<id>/file`.
- Hoàn thiện Dashboard thực dụng (tách dữ liệu Admin vs Editor), Topbar `View site ↗`, `entry-table` kết hợp bộ lọc taxonomy, `Duplicate`, `Empty Trash`, Quick Edit modal theo múi giờ site, và Media Library tìm kiếm/sắp xếp toàn thư viện kèm sửa `title`/`alt_text` (không phá `media_variants`) và xóa hàng loạt CAS.

---

## Non-Goals

- **Không thêm Scheduled Publish (`Hẹn giờ xuất bản` / cron tự đăng):** Ngoài phạm vi OpenDash V1 theo [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md) §7.
- **Không thêm bộ lọc `author_id` / `author_username` trên `content_entries` trong Gói 2:** Cột `content_entries.author_user_id` thuộc migration `0064_entry_author.sql` trong `docs/designs/open-theme-engine-and-p0-dx.md` (`In Review`), nên Gói 2 giữ phạm vi độc lập không phụ thuộc `0064`.
- **Không cho phép `<img src="https://...">` URL ngoài hoặc cài thư viện RichText bên thứ 3.**

---

## Critical User Journeys (CUJs)

1. **CUJ-1 (Soạn bài với Inline RichText & Chèn ảnh an toàn C-SEC):**
   - *Given* biên tập viên soạn bài không dùng Studio Builder. *When* định dạng `H2`, bảng, code, và chèn ảnh qua `MediaPicker`. *Then* editor hiển thị ảnh qua `/api/admin/media/<id>/file`, serialize ra `<img src="/media/<id>/file" data-od-media-id="<id>" alt="...">`; khi bài `draft`, ảnh vẫn bị chặn ở `/media/<id>/file` (`404`) nhưng được pin chống xóa; khi `published`, ảnh hiển thị công khai và cả trong Studio preview.
2. **CUJ-2 (Lưu nhanh & SEO đầy đủ):**
   - *Given* bài viết dài trên Single Edit. *When* nhấn `Cmd/Ctrl+S` hoặc thanh sticky bar, chọn OG image bằng `MediaPicker` và nhập `canonical_url`. *Then* bài lưu nguyên tử kèm bộ đếm ký tự (`60/160`) và xem trước SERP.
3. **CUJ-3 (Dashboard, Topbar & `entry-table` nâng cao):**
   - *Given* Admin hoặc Editor mở Admin. *When* bấm `View site ↗`, dùng Dashboard (Editor chỉ thấy Post/Page/CPT/Recent entries; Admin thấy thêm Contact/404), lọc `entry-table` kết hợp Category/Tag + Custom Taxonomy, nhân bản bài (`Duplicate`), dọn Thùng rác (`Empty Trash`), hoặc sửa nhanh nhiều taxonomy + `datetime-local` qua Quick Edit modal. *Then* thao tác mượt trên cả Desktop và Mobile.
4. **CUJ-4 (Quản trị Thư viện Media toàn diện):**
   - *Given* thư viện có hàng trăm tệp. *When* tìm kiếm `q` & sắp xếp toàn thư viện qua server (`X-Total-Count`), kéo-thả nhiều tệp, xóa hàng loạt có kiểm tra CAS `(generation, version)`, sửa `title`/`alt_text` (không gây re-encode variants), hoặc bấm link `Used in` trên pin chi tiết. *Then* dữ liệu chính xác và mobile `<= 1100px` tự mở drawer chi tiết.

---

## Technical Plan (Architecture)

1. **Mở rộng bộ lọc RichText thuần Rust (`cms/crates/opendash-core/src/richtext/`):**
   - Allowlist mở rộng: `h2, h3, h4, s, del, code, pre, hr, table, thead, tbody, tr, th, td` (cập nhật `is_plain_break_tag` thêm `table, tr, th, td, pre`; bảo toàn cân bằng lồng bảng trong `MAX_RICHTEXT_DEPTH = 16`; cấm hoàn toàn `style`, `on*`, `class` lạ) và thẻ rỗng `<img>` chỉ giữ `src`, `data-od-media-id`, `alt` (`<= 300` ký tự):
     - Chuẩn hóa các đường dẫn nội bộ hợp lệ (`/media/<64-hex>/file`, `/media/<64-hex>/thumbnail`, `/media/<64-hex>`, `/api/admin/media/<64-hex>/file`) về dạng chuẩn `src="/media/<64-hex>/file"` + `data-od-media-id="<64-hex>"`. Mọi URL ngoài/sai 64-hex/không khớp ID bị loại bỏ.
   - Thêm hàm tham số hóa giới hạn `extract_richtext_media_ids_with_limits(raw, max_in, max_out)` (dùng `200 * 1024` cho `body` classic khớp `entry_body.rs`, và `64 KiB` / `32 KiB` cho custom `FieldType::Richtext`).
2. **Pin, Public ACL & Preview URL cho RichText Media:**
   - Cập nhật `collect_media_ids` và `collect_public_media_ids` trong `cms/crates/opendash-core/src/field_schema/spec/validate_field_value.rs` để trích xuất media ID từ `FieldType::Richtext` (kể cả trong `Group` và `Repeater`).
   - Gỡ bỏ ngoại lệ `key == "body"` tại `field_media_refs.rs#L27` (khi `!contains_blocks(raw)`) và tại `media_is_referenced.rs#L420`; chỉ chấp nhận `media_assets.kind == 'image'` cho RichText `<img>` refs (`field_media_refs.rs#L50` đối với khóa RichText); đảm bảo bài `draft`/`trashed` luôn trả `false` ở `media_is_referenced`.
   - Truyền cờ `is_preview: bool` vào `render_entry_body_fragment` (`content_render/entry_body.rs`) và RichText hydration: khi `is_preview == true` đổi `src="/media/<id>/file"` thành `src="/api/admin/media/<id>/file"` để `BuilderPreviewFrame.tsx` inline được ảnh bài nháp trong Studio; khi `is_preview == false` giữ `/media/<id>/file`.
3. **Migration `0067_media_metadata_alt_title.sql` (`+0` `sqlite_schema` objects):**
   ```sql
   ALTER TABLE media_assets ADD COLUMN title TEXT NOT NULL DEFAULT '';
   ALTER TABLE media_assets ADD COLUMN alt_text TEXT NOT NULL DEFAULT '';
   ALTER TABLE media_assets ADD COLUMN metadata_version INTEGER NOT NULL DEFAULT 1;
   ```
   - **Tách `metadata_version` khỏi `media_assets.version`:** `PATCH /api/admin/media/{id}` (`DefaultBodyLimit::max(4096)`, `require_session_with_csrf`, `AdmittedMutation`, `#[serde(deny_unknown_fields)]`, body `{ title?: String, alt_text?: String }` giới hạn `title <= 200`, `alt_text <= 300`, kiểm soát control chars) chỉ kiểm tra `If-Match: "mv<metadata_version>"` (`412` nếu lệch) và tăng `metadata_version`, **tuyệt đối không tăng `media_assets.version`** để không làm gãy `media_variants` hoặc kích hoạt transcode lại. Trả `200 OK` + `MediaAsset` + `ETag: "mv<n>"`.
   - Cập nhật đầy đủ danh sách cột `SELECT` trong `storage/media/{queries.rs,variants.rs,replace_jobs.rs}`.
   - `GET /api/admin/media`: thêm `q`, `sort` (`newest|oldest|largest|name`), trả mảng JSON `Vec<MediaAsset>` + header `X-Total-Count`; thêm `requestJsonWithHeaders<T>` vào `cms/admin/src/api/client.ts`.
   - `POST /api/admin/media/bulk-delete` (`DefaultBodyLimit::max(16 * 1024)`, `require_admin_with_csrf`, `AdmittedMutation`): nhận `{ items: [{ id, expected_generation, expected_version }] }` (`1..=50`), áp dụng CAS từng mục + `collect_pins_in_tx`, trả `200 OK` `{ deleted, pinned, conflicts, errors }`.
   - Tạo mới `cms/crates/opendash-server/src/storage/media_pin_views.rs` (`<= 220` LOC, giữ `storage/media_refs.rs` nguyên dưới `594/600`!) đọc trực tiếp từ các bảng ref có chỉ mục (`entry_builder_media_refs`, `seo_public_media_refs`, `template_override_media_refs`, `site_global_option_media_refs`, `theme_option_media_refs`, `site_home_seo`, `taxonomy_terms`, tối đa 50 pins) để gắn `pins: Vec<MediaPinView>` (`{ source_kind, entity_id, label, admin_hash }`) vào `MediaAssetDetails` trên `GET /api/admin/media/{id}` (giữ nhẹ và nhanh).
4. **Dashboard, `entry-table` Filters, Duplicate & Empty Trash (và giữ `app.rs` dưới `883` LOC):**
   - Tách hàm khởi tạo router/static/layer phụ trợ không chứa `.route(...)` từ `app.rs` (`876/883`) sang `cms/crates/opendash-server/src/app_setup.rs` (`<= 200` LOC) để `app.rs` giữ nguyên mọi `.route(...)` cho `check-standards.py` kiểm CSRF mà vẫn đủ chỗ đăng ký 4 route mới.
   - `GET /api/admin/dashboard`: giữ nguyên `post` và `page`, bổ sung `cpt_counts`, `recent_entries` (tối đa 8 bài non-trashed ở locale còn hoạt động, chỉ gồm `id, content_type_key, title, publication_status, locale, updated_at`), và **chỉ truy vấn + trả `recent_contact_count`, `recent_404_count` khi `actor.user.role == Role::Admin`** (Editor nhận `None`).
   - Mở rộng **`GET /api/admin/content-types/{type_key}/entry-table`** (`parse_table_query` tại `routes/entries/lifecycle_and_translations/is_builtin.rs#L71-L200` và `storage/entry_table/{types.rs,read.rs,write.rs}` — không đụng `validate_filter_in_tx` của `list_published_page` hay test `suite_02.rs`): cho phép kết hợp `category_id` / `tag_id` đồng thời với `(taxonomy_key, term_id)` và hỗ trợ `include_descendants` cho cả `category_id` lẫn `taxonomy_key`/`term_id`.
   - Tạo mới `cms/crates/opendash-server/src/routes/entries/lifecycle_and_translations/duplicate_and_empty_trash.rs` (`<= 280` LOC):
     - `POST /api/admin/content-types/{type_key}/entries/{id}/duplicate` (`require_session_with_csrf`, `AdmittedMutation`, `DefaultBodyLimit::max(4096)` nhận `{ confirm_immediate_duplicate?: bool }`): từ chối `403` cho `pattern`/`section` và `409` cho bài đang trong Thùng rác; nếu `draft_publish` tạo bản sao `draft`, nếu `immediate` yêu cầu `confirm_immediate_duplicate: true` và tạo bản sao `published`; xóa `custom_path = None` & `canonical_url = None`; sinh `translation_group_id` mới; ẩn/bỏ qua các giá trị Admin-only khi caller là `Editor`; copy `content_mode`, builder AST/refs, terms, `parent_id`/`menu_order`/layout/template/SEO; cắt gọn `title` (`<= 200`, thêm `" (Copy)"`) & cấp `slug` duy nhất (`<= 64`); chạy `HookDispatcher` (`ContentPrepareSave`, `ContentBeforeSave`, `ContentAfterSave`); trả `201 Created` + `ContentEntryRecord`.
     - `POST /api/admin/content-types/{type_key}/trash/empty` (`require_admin_with_csrf`, `AdmittedMutation`, bắt buộc header `X-Confirm-Purge: true`, `DefaultBodyLimit::max(4096)` nhận `{ locale?: String, retained_trash?: bool }`): từ chối `403` cho `pattern`/`section`; duyệt theo thứ tự con trước cha (bottom-up theo độ sâu cây `parent_id`) qua `physical_delete_cleanup_in_tx` trong từng batch `<= 50` mục; bỏ qua và ghi vào `skipped` những mục bị Reading Settings hoặc plugin lifecycle confirmation khóa; trả `200 OK` `{ purged_count, skipped }`.
5. **Inline RichText Editor & Nâng cấp Frontend (`InlineRichTextEditor.tsx` & Sub-components):**
   - Tạo `cms/admin/src/fields/controls/InlineRichTextEditor.tsx` (`<= 520` LOC): dùng DOM `Selection/Range` + toolbar H2–H4, Bold/Italic/Underline/Strike, UL/OL, Blockquote, Inline Code/Code block, HR, chèn bảng `MxN`, Link, MediaPicker Image (preview `/api/admin/media/<id>/file`, serialize `/media/<id>/file`), Undo/Redo, HTML toggle, đếm từ/bytes.
   - Giữ `RichTextControl.tsx` (`<= 120` LOC) chuyển sang `InlineRichTextEditor` trên Single Edit / Options / Term Meta, giữ trigger gọn + `StudioRichTextLightbox` trên sidebar 320px của Studio.
   - Tách `EntrySeoPanel.tsx` (`<= 220` LOC), `QuickEditModal.tsx` (`<= 240` LOC), `DashboardWidgets.tsx` (`<= 260` LOC) để giữ `SingleEditWorkspace.tsx <= 1354`, `PanelRegionRenderer.tsx <= 781`, `EntryListPage.tsx <= 1757`, `QuickEditForm.tsx <= 876`.

---

## Alternatives Considered

- **Tích hợp TipTap/ProseMirror từ npm:** Bị bác bỏ vì vi phạm kỷ luật zero-dependency bloat và tăng nguy cơ lệch rule C-SEC so với `opendash-core::richtext`.
- **Tăng `media_assets.version` khi đổi `title`/`alt_text`:** Bị bác bỏ vì `media_variants` gắn chặt khóa chính `(media_id, version, spec, format)` — dùng `metadata_version` riêng bảo toàn 100% cache/variants.

---

## Non-Functional Requirements

- **Bảo mật XSS & Media ACL:** 100% RichText HTML đi qua `sanitize_richtext`; ảnh trong bài `draft`/`trashed` tuyệt đối không qua `media_is_referenced`.
- **Hiệu năng & Ngân sách DB:** Migration `0067` bổ sung `+0` `sqlite_schema` objects (`<= 247 / 256`); `media_pin_views.rs` truy vấn có giới hạn theo bảng ref thay vì full scan `values_json`.
- **Giới hạn LOC:** Tách module gọn theo đúng trần `loc-baseline.json` và `<= 600` LOC.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | LOC / Cap | Summary |
| --- | --- | --- | --- |
| `cms/migrations/0067_media_metadata_alt_title.sql` | Create | `<= 20` | Thêm `title`, `alt_text`, `metadata_version` vào `media_assets` (`+0` `sqlite_schema` objects). |
| `cms/crates/opendash-core/src/richtext/{entities.rs,sanitizer.rs,tests/tests.rs}` & `field_schema/spec/validate_field_value.rs` | Modify | `<= 450` / `<= 682` | Mở rộng allowlist (`h2..h4, s, del, code, pre, hr, table..., img` nội bộ), `extract_richtext_media_ids_with_limits`, `collect_media_ids`/`collect_public_media_ids` cho `FieldType::Richtext`. |
| `cms/crates/opendash-server/src/storage/entries/body_and_refs/field_media_refs.rs`, `storage/public_content/taxonomy_queries/media_is_referenced.rs`, `content_render/entry_body.rs` | Modify | `<= 150` / `<= 520` / `<= 90` | Bỏ qua `body` skip khi `!contains_blocks`, chỉ nhận `kind == 'image'` cho RichText, thread `is_preview` cho ảnh draft. |
| `cms/crates/opendash-server/src/storage/media/{types.rs,queries.rs,variants.rs,replace_jobs.rs}` & `storage/media_pin_views.rs` | Modify / Create | `<= 350` each / `<= 220` | Cập nhật `MediaAsset` (`title, alt_text, metadata_version`); `q`, `sort`, `X-Total-Count`; tạo `media_pin_views.rs` cho `MediaAssetDetails.pins`. |
| `cms/crates/opendash-server/src/routes/media/{mod.rs,upload_and_read.rs}` | Modify | `<= 500` | Thêm `PATCH /api/admin/media/{id}` (`metadata_version` CAS) & `POST /api/admin/media/bulk-delete` (`(generation, version)` CAS từng mục). |
| `cms/crates/opendash-server/src/storage/dashboard.rs` & `routes/dashboard.rs` | Modify | `<= 220` / `<= 70` | Thêm `cpt_counts`, `recent_entries`, và Admin-only `recent_contact_count`/`recent_404_count`. |
| `cms/crates/opendash-server/src/storage/entry_table/{types.rs,read.rs,write.rs}` & `routes/entries/lifecycle_and_translations/{is_builtin.rs,duplicate_and_empty_trash.rs}` | Modify / Create | `<= 480` each / `<= 280` | Cho phép kết hợp filters trên `entry-table`; thêm `duplicate` và `trash/empty`. |
| `cms/crates/opendash-server/src/{app.rs,app_setup.rs}` & `docs/contracts/M8_WRITER_INVENTORY.md` | Modify / Create | `<= 883` / `<= 200` | Tách non-route setup vào `app_setup.rs`; đăng ký 4 route mới kèm `DefaultBodyLimit` trong `app.rs` & cập nhật Writer Inventory. |
| `cms/admin/src/api/{client.ts,dashboard.ts,media.ts,content.ts}` | Modify | `<= 350` each | Thêm `requestJsonWithHeaders` đọc `X-Total-Count`, client wrappers mới. |
| `cms/admin/src/shell/AdminShell.tsx` & `features/dashboard/{DashboardPage.tsx,DashboardWidgets.tsx}` | Modify / Create | `<= 598` / `<= 220` / `<= 260` | Link `View site ↗`, brand clickable + `site_title`, `pageTitle` ngữ cảnh, Dashboard rich widgets. |
| `cms/admin/src/fields/controls/{InlineRichTextEditor.tsx,RichTextControl.tsx}` & `builder/StudioRichTextLightbox.tsx` | Create / Modify | `<= 520` / `<= 120` / `<= 380` | Inline RichText editor với toolbar đầy đủ + chèn ảnh MediaPicker; đồng bộ allowlist. |
| `cms/admin/src/features/editor/{EntrySeoPanel.tsx,PanelRegionRenderer.tsx,SingleEditWorkspace.tsx}` | Create / Modify | `<= 220` / `<= 781` / `<= 1354` | Sticky save bar + `Cmd/Ctrl+S`; `EntrySeoPanel` (`MediaPicker`, `canonical_url`, đếm ký tự, SERP). |
| `cms/admin/src/features/content/{QuickEditModal.tsx,EntryListPage.tsx,EntryListColumns.tsx,QuickEditForm.tsx,bulkEntryActions.ts}` | Create / Modify | `<= 240` / Under caps | Site-timezone dates, debounced search, combined taxonomy filters, Duplicate, Empty Trash, Quick Edit modal (`datetime-local`, multi-taxonomy, `parent_id`/`menu_order`), cross-locale bulk Trash/Purge. |
| `cms/admin/src/features/media/{MediaLibraryPage.tsx,MediaDetailsPanel.tsx,MediaPicker.tsx,MediaVariantsRegenerateCard.tsx,media-library.css}` | Modify | `<= 450` each | Server search/sort/`X-Total-Count`, drag-drop & continue-on-error batch upload, bulk delete, sửa `title`/`alt_text`, Copy URL, clickable `Used in`, collapsible technical info & variants card, drawer mobile. |
| `cms/scripts/editor_dashboard_media_ux_e2e.py` & `cms/l10n/{opendash.pot,vi.po}` | Create / Modify | — | E2E Chrome kiểm chứng toàn bộ Gói 2 và cập nhật chuỗi gettext. |

---

### Slice S01: Rust Core RichText Mở rộng, Media Pinning, Public ACL & Preview URLs

- **Dependencies:** Gói 1 đã merge vào `main`.
- **File Ownership:** `cms/crates/opendash-core/src/{richtext/*,field_schema/spec/validate_field_value.rs}`, `cms/crates/opendash-server/src/{storage/entries/body_and_refs/field_media_refs.rs,storage/public_content/taxonomy_queries/media_is_referenced.rs,content_render/entry_body.rs,storage/overrides/template_preview_data.rs}`.
- **Acceptance Criteria:**
  - [ ] `sanitize_richtext` hỗ trợ `h2..h4, s, del, code, pre, hr, table..., img` nội bộ (`/media/<64-hex>/file` + `data-od-media-id`) và chặn triệt để XSS/protocol/external URLs; `is_plain_break_tag` gồm cả `table/tr/th/td/pre`.
  - [ ] `extract_richtext_media_ids_with_limits` (`200 KiB` cho `body`, `64/32 KiB` cho custom `richtext`) nối vào `collect_media_ids`, `collect_public_media_ids`, `field_media_refs.rs` (chỉ `kind == 'image'`) và `media_is_referenced.rs` (không bỏ qua `body` classic).
  - [ ] Bài `draft`/`trashed` ghim xóa ảnh nhưng `media_is_referenced` trả `false`; `is_preview = true` đổi `/media/<id>/file` → `/api/admin/media/<id>/file` để ảnh draft hiển thị trong Studio preview.
- **Rollback:** `git revert` commit `S01` trên `feat/admin-editor-dashboard-media-ux`.

### Slice S02: Backend Migration `0067` & Admin APIs (Media, Dashboard, `entry-table`, Duplicate, Empty Trash)

- **Dependencies:** `S01`.
- **File Ownership:** `cms/migrations/0067_media_metadata_alt_title.sql`, `cms/crates/opendash-server/src/{app.rs,app_setup.rs}`, `routes/{dashboard.rs,media/*,entries/lifecycle_and_translations/*}`, `storage/{dashboard.rs,media/*,media_pin_views.rs,entry_table/*}`, `docs/contracts/M8_WRITER_INVENTORY.md`.
- **Acceptance Criteria:**
  - [ ] Migration `0067` thêm `title`, `alt_text`, `metadata_version` (`+0` `sqlite_schema` objects); cập nhật mọi `SELECT` của `MediaAsset`; `PATCH /api/admin/media/{id}` chỉ tăng `metadata_version` không làm hỏng `media_variants`; `POST /api/admin/media/bulk-delete` kiểm tra CAS từng mục.
  - [ ] `GET /api/admin/media` trả `q`, `sort`, `X-Total-Count`; `GET /api/admin/media/{id}` trả `pins` giàu dữ liệu qua `media_pin_views.rs` không chạm `media_refs.rs`.
  - [ ] `GET /api/admin/dashboard` chỉ trả `recent_contact_count`/`recent_404_count` cho `Role::Admin`.
  - [ ] `entry-table` (`parse_table_query`) cho phép kết hợp `category_id`/`tag_id` + `(taxonomy_key, term_id)`; `duplicate` & `trash/empty` tuân thủ đầy đủ guards (`pattern`, `immediate`, `X-Confirm-Purge`, `parent_id`, hooks, `AdmittedMutation`).
- **Rollback:** `git revert` commit `S02` trên `feat/admin-editor-dashboard-media-ux`.

### Slice S03: Shell Topbar, Ngữ cảnh Tiêu đề & Dashboard Thực dụng

- **Dependencies:** `S02`.
- **File Ownership:** `cms/admin/src/shell/AdminShell.tsx`, `cms/admin/src/api/dashboard.ts`, `cms/admin/src/features/dashboard/{DashboardPage.tsx,DashboardWidgets.tsx}`.
- **Acceptance Criteria:**
  - [ ] Topbar có nút `View site ↗`; sidebar brand bấm về `#/dashboard` và hiện `site_title`; `pageTitle` hiển thị ngữ cảnh cụ thể.
  - [ ] Dashboard có thẻ đếm bấm được, Quick Actions, Recent Entries, CPT counts và Admin-only Contact/404 widgets.
- **Rollback:** `git revert` commit `S03` trên `feat/admin-editor-dashboard-media-ux`.

### Slice S04: Inline RichText Editor, Single Edit Sticky/SEO & Entry List / Quick Edit

- **Dependencies:** `S01`, `S02`, `S03`.
- **File Ownership:** `fields/controls/{InlineRichTextEditor.tsx,RichTextControl.tsx}`, `builder/StudioRichTextLightbox.tsx`, `features/editor/{EntrySeoPanel.tsx,PanelRegionRenderer.tsx,SingleEditWorkspace.tsx}`, `features/content/{QuickEditModal.tsx,EntryListPage.tsx,EntryListColumns.tsx,QuickEditForm.tsx,bulkEntryActions.ts}`, `api/content.ts`.
- **Acceptance Criteria:**
  - [ ] `InlineRichTextEditor` hoạt động mượt trên Single Edit (H2–H4, ảnh MediaPicker preview draft, bảng, code, hr, Undo/Redo, HTML toggle); Studio Inspector giữ trigger gọn.
  - [ ] Single Edit có sticky save bar, `Cmd/Ctrl+S`, `EntrySeoPanel` (`MediaPicker`, `canonical_url`, đếm ký tự, SERP preview).
  - [ ] `EntryListPage` hiển thị giờ theo múi giờ site, debounced search, kết hợp taxonomy filters, `Duplicate`, `Empty Trash`, bulk Trash/Purge đa ngôn ngữ; `QuickEditModal` hoạt động trên mobile không kẹt cuộn ngang với `datetime-local`, multi-taxonomy và `parent_id`/`menu_order`.
- **Rollback:** `git revert` commit `S04` trên `feat/admin-editor-dashboard-media-ux`.

### Slice S05: Nâng cấp Media Library/Picker, L10n, Kiểm chứng Tầng 1 & Drift Audit

- **Dependencies:** `S02`, `S04`.
- **File Ownership:** `api/{client.ts,media.ts}`, `features/media/{MediaLibraryPage.tsx,MediaDetailsPanel.tsx,MediaPicker.tsx,MediaVariantsRegenerateCard.tsx,media-library.css}`, `cms/scripts/editor_dashboard_media_ux_e2e.py`, `cms/l10n/{opendash.pot,vi.po}`, `docs/designs/SITEMAP.md`.
- **Acceptance Criteria:**
  - [ ] Media Library & Picker dùng `q`, `sort`, `X-Total-Count` server-side via `requestJsonWithHeaders`, hỗ trợ kéo-thả & batch tiếp tục khi 1 tệp lỗi, bulk delete có CAS, sửa `title`/`alt_text`, Copy URL, clickable `Used in`, thu gọn technical info & variants card, drawer chi tiết trên `<= 1100px`.
  - [ ] Toàn bộ kiểm chứng Tầng 1, Playwright E2E `editor_dashboard_media_ux_e2e.py`, `test-studio-ux.mjs` và Drift Audit PASS.
- **Rollback:** `git revert` commit `S05` trên `feat/admin-editor-dashboard-media-ux`.

---

### Verification Plan

- **Tầng 0 (giữa `S01`–`S04`):** `python3 cms/scripts/run-tests.py --check && npm --prefix cms/admin run typecheck`
- **Tầng 1 (một đợt sau `S05`):**
  ```bash
  python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
  python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
  python3 .agents/scripts/check-agent-artifacts.py
  cargo fmt --manifest-path cms/Cargo.toml --all --check
  npm --prefix cms/admin run build
  node cms/scripts/check-i18n.mjs
  npm --prefix cms/admin run test:nav && npm --prefix cms/admin run test:fields && npm --prefix cms/admin run test:media-preview
  node cms/admin/scripts/test-studio-ux.mjs
  python3 cms/scripts/run-tests.py --changed
  git diff --check
  ```
- **Playwright E2E:** Chạy `python3 cms/scripts/editor_dashboard_media_ux_e2e.py` trên Chrome thực tế (kiểm Inline RichText + ảnh draft/published ACL, Duplicate/Empty Trash, Media search/`title`/`alt_text`/bulk-delete) và thực hiện `/egm-drift-report`.

## Baseline reconciliation sau Gói 1 (2026-11-29)

- Đổi số migration dự phòng theo chỉ thị Owner vì main đã dùng `0065` và `0066` cho Phase 2/3.
- `features/dashboard/DashboardWidgetsSection.tsx` đã hiển thị plugin widgets từ Phase 3. Gói 2 mở rộng UX thống kê/recent entries và tái sử dụng widget host hiện hữu; không tạo host plugin widgets thứ hai.
- Đo lại các con số schema/LOC baseline trước khi triển khai; các số liệu baseline cũ không phải bằng chứng runtime của main mới. Chưa triển khai Gói này trong PR #639.

## Implementation reconciliation (2026-11-30)

- Triển khai trên `feat/admin-editor-dashboard-media-ux` từ `origin/main@3156b972`; giữ migration `0067` và tái sử dụng plugin widget host hiện hữu. Spec giữ `Approved` cho đến khi Owner chốt Feature PR.
- `GET /api/admin/site-context` cung cấp đúng `site_title` và `timezone` cho session Admin/Editor; không nới quyền đọc/ghi General Settings. Shell, ngày trong bảng và Quick Edit dùng chung context này.
- Quick Edit hỗ trợ `taxonomies` theo mảng cùng `parent_id`/`menu_order` trong metadata writer hiện hữu; giữ khóa schema/version, bản nháp, xác nhận Replace và kiểm tra chu trình. Trường `taxonomy` cũ vẫn tương thích. Plugin filter đòi sửa term ngoài phạm vi metadata tiếp tục yêu cầu Single Edit.
- Classic root `body` dùng giới hạn 200 KiB đầu vào/đầu ra theo byte; custom/nested RichText giữ 64/32 KiB. Visual surfaces dùng serializer an toàn trước `innerHTML`; ảnh/bảng/HR/code chèn qua lịch sử chỉnh sửa của trình duyệt để Undo/Redo hoạt động.
- Metadata Media dùng `UPDATE ... RETURNING` để phản hồi đúng phiên bản vừa ghi. Khi `412`, UI giữ nội dung đang nhập và tải lại phiên bản trước khi người dùng lưu lại. Bulk Media tái sử dụng tombstone/pin/delete jobs.
- Empty Trash kiểm tra Reading Settings và pending plugin confirmation dưới cùng writer reservation với purge; ghi nhận mục bị bảo vệ vào `skipped`, không tự xác nhận thay plugin.
- Các đường đi mới được liệt kê trong [Writer Inventory](../contracts/M8_WRITER_INVENTORY.md). Bộ kiểm chứng riêng: `cms/scripts/editor_dashboard_media_ux_e2e.py`, kèm regressions Rust cho media metadata, hydration body và bảo vệ purge.

## Closure (2026-11-30)

Owner chốt merge trong chat (“chốt”); [PR #640](https://github.com/thientran2359/opendash-cms/pull/640) đã merge tại `9c59a103`. [Biên bản kiểm chứng](../verification/2026-11-30-admin-editor-dashboard-media-ux.md) ghi đầy đủ Tầng 1, E2E và gỡ blocker plugin. Không chạy Tầng 2 release trong gói này.
