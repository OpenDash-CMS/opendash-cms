# Core Blocks V3 Ergonomics & Public `/studio` Route (`core-blocks-v3-and-studio-route`)

**Status:** Implemented
**Author:** Nova / Elephant
**Created:** 2026-12-07
**Last Updated:** 2026-12-07
**Baseline SHA:** `5aad10c9`
**Approved By:** Owner (thientran2359)
**Approval Evidence:** Owner chat approval ("duyệt", 2026-12-07T12:39:30+07:00)
**SQL Migrations:** `0` *(không thay đổi `sqlite_schema`; tái sử dụng các bảng taxonomy, content type, permalinks, options pages và contact forms hiện hành)*
**New Dependencies:** `0` *(không thêm crate Rust hay npm package mới; tái sử dụng Tailwind v4 có sẵn trong `cms/admin`)*
**Target Branch / Worktree:** `feat/core-blocks-v3-and-studio-route` (`../worktrees/nova-core-blocks-v3-and-studio-route`)
**Goldfish Review:** Round 1 completed (`egm-design`, `egm-implementation-readiness`, `egm-structural` — 4 Blockers / 12 Majors / 8 Minors found & resolved in spec; `0` Blocker / `0` Major remaining; see [report](reviews/core-blocks-v3-and-studio-route/goldfish_review_report.md))
**Related Contracts:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [Unified Field Schema](../contracts/UNIFIED_FIELD_SCHEMA.md), [Zero-Workaround Offline Seeding (Đợt 1)](blueprint-offline-seeding-v2.md), [Studio Static Tailwind & Admin Blueprint Import (Đợt 2)](studio-tailwind-and-blueprint-import.md)

---

## Overview

Đây là **Đợt 3 (Feature PR cuối cùng)** trong lộ trình 3 Đợt xử lý toàn bộ phản hồi thực tế từ quá trình xây dựng **10 showcase themes** (`../opendash-themes/docs/2026-12-06-cms-feedback-and-theme-dev-retrospective.md`), sau khi Đợt 1 ([PR #716](blueprint-offline-seeding-v2.md)) và Đợt 2 ([PR #720](studio-tailwind-and-blueprint-import.md)) đã được hợp nhất vào `main`.

Trong `10` showcase themes, `59` block `core/*` đã phủ `94.2%` cấu trúc giao diện; **`5.8%`** custom blocks còn lại tập trung vào 3 nhu cầu lặp đi lặp lại trên archive/loop cards/forms/countdown cộng thêm 1 rào cản định tuyến URL `/studio`:

1. **Thanh lọc Taxonomy Pills tích hợp sẵn trong `core/archive-loop`:** 5/10 themes (`ember-hearth`, `aura-dental`, `shift-summit`, `moc-da-objects`, `suong-mai-retreat`) phải viết custom directory block chỉ để hiển thị hàng pill `All` + các term của taxonomy phía trên danh sách CPT.
2. **`prefix`, `suffix`, `fallback` và mapping màu badge theo giá trị trên `core/entry-field`:** Thẻ `core/loop-item` cần gắn đơn vị/tiền tố (`$`, ` min`, ` mm`), chuỗi thay thế khi trống, và đổi màu badge theo nhãn (`V:success`, `GF:warning`, `Spicy:danger`) mà không phải viết custom template HTML.
3. **Ghi đè nhãn UI trên `core/countdown` & placeholder `<select>` trên `core/contact-form`:** Cho phép theme cấu hình trực tiếp nhãn `days_label` / `hours_label` / `minutes_label` / `seconds_label` và `select_placeholder` trên block schema.
4. **Mở khóa route public `/studio` an toàn:** Gỡ `"studio"` khỏi `RESERVED_SYSTEM_ROOTS` (sau kiểm toán bảo mật router chứng minh Admin Studio dùng `/admin/#/studio/...` và API dùng `/api/admin/studio/*`) đồng thời giữ chặn `"studio"` làm language locale code (`valid_content_language_code`) và options page key (`RESERVED_OPTIONS_PAGE_KEYS`), giúp theme agency/kiến trúc/phòng khám (`kuro-studio`, `kien-architects`, `aura-dental`) dùng được URL tự nhiên `/studio`.

---

## The Problem

1. **`core/archive-loop` thiếu thanh lọc taxonomy, chạy đồng bộ & chịu ràng buộc single-root wrapper:**
   - [block.json](../../cms/crates/opendash-server/src/builtin_blocks/archive-loop/block.json#L306-L336) hiện chỉ có `columns`, `gap`, `empty_message`.
   - [render_loop_container_block](../../cms/crates/opendash-engine/src/page/loop_engine.rs#L417-L470) chạy **đồng bộ**, `OwnedPreviewTemplateData` ([template_preview_data.rs](../../cms/crates/opendash-engine/src/storage/overrides/template_preview_data.rs#L518-L536)) gán `query_bridge: None`, `loop_engine.rs` đã đạt **595 LOC** (ngưỡng trần `check-standards.py` = `600 LOC`), và [apply_single_root_wrapper](../../cms/crates/opendash-engine/src/page/root_wrapper.rs#L152-L154) đòi hỏi đầu ra của block chỉ có **1 phần tử HTML gốc** (nếu trả hai anh em `<nav>...</nav><div class="od-archive-loop ...">` thì `root_wrapper.rs` sẽ bọc thêm `<div>` vô danh, kéo `node.meta.class_name` như `od-starter-post-grid` ra khỏi `.od-archive-loop`).
   - Trên preview `K::Taxonomy` có 0 term ([template_preview_data.rs](../../cms/crates/opendash-engine/src/storage/overrides/template_preview_data.rs#L259-L261,L455-L461)), `td.term` và `td.content_type` đều là `None`; ngoài ra archive hỗ trợ query filter `?category_id=`/`?tag_id=`/`?term_id=` ([enqueued_for_route.rs](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs#L222-L229)) nhưng `td.term` vẫn `None`.
2. **`core/entry-field` đã chạm `533 LOC`, `hide_if_empty` chưa xử lý & stale `build-public-tailwind.mjs`:**
   - [blocks_entry_field.rs](../../cms/crates/opendash-engine/src/page/blocks_entry_field.rs#L1-L533) thiếu `prefix`, `suffix`, `fallback`, `badge_tone`, `badge_tone_map`, chưa đọc `hide_if_empty`, và còn ít headroom dưới `600 LOC`.
   - [build-public-tailwind.mjs](../../cms/admin/scripts/build-public-tailwind.mjs#L21-L25) sau đợt tách crate PR `#711` vẫn trỏ dòng 22–23 vào `cms/crates/opendash-server/src/{content_render,page}` (đường dẫn cũ đã chuyển sang `cms/crates/opendash-engine/src/{content_render,page}`), khiến các utility class Tailwind mới thêm trong `page/` không vào `opendash-tailwind.css`.
3. **`core/countdown` & `core/contact-form` phụ thuộc hoàn toàn vào `CoreL10n` tĩnh:**
   - [blocks_embed_toc.rs](../../cms/crates/opendash-engine/src/page/blocks_embed_toc.rs#L287-L300) đọc cứng `l10n.countdown_{days,hours,minutes,seconds}`.
   - [cache.rs](../../cms/crates/opendash-engine/src/page/cache_types/cache.rs#L97-L110) chỉ lấy `field.placeholder` hoặc fallback `l10n.select_placeholder`, chưa có prop ghi đè ở cấp block `core/contact-form`.
4. **`"studio"` nằm trong `RESERVED_SYSTEM_ROOTS` dù không có route public `/studio`:**
   - Kiểm tra toàn bộ [app.rs](../../cms/crates/opendash-server/src/app.rs#L125-L853) xác nhận hệ thống **không mount route nào tại `/studio` hoặc `/studio/*`** (Admin Studio SPA chạy tại `/admin/#/studio/...` và `/builder`; REST Studio nằm tại `/api/admin/studio/*`). Tuy nhiên [RESERVED_SYSTEM_ROOTS](../../cms/crates/opendash-core/src/id.rs#L53-L82) vẫn khóa `"studio"`, khiến `seo.rs`, `redirects/`, `permalinks`, và [public_routes.rs](../../cms/crates/opendash-server/tests/site_media_seo/public_routes.rs#L842) chặn trang public `/studio`.

---

## Goals

1. **Giải quyết trọn vẹn 4 nhu cầu cuối từ retrospective, giữ nguyên `59` `core/*` blocks:**
   - `core/archive-loop` hỗ trợ dải filter pills taxonomy chuẩn WCAG (`<nav aria-label="...">`, `aria-current="page"`) trên cả archive/taxonomy/query-filtered archive công khai và Studio preview (`is_preview`), bọc đơn gốc gọn gàng và vẫn hiện khi danh sách entry đang rỗng.
   - `core/entry-field` hỗ trợ `prefix`, `suffix`, `fallback`, `badge_tone`, `badge_tone_map` HTML-escaped an toàn trên cả nhánh có schema lẫn `schema == None`, tách `blocks_entry_field_format.rs` giữ mọi file `<= 600 LOC`.
   - `core/countdown` và `core/contact-form` hỗ trợ props ghi đè nhãn đơn vị và placeholder `<select>` tương thích ngược `100%` khi để trống.
   - `/studio` (và `/studio/<child>`) được mở khóa cho public pages, CPT rewrite, taxonomy rewrite, menu links và redirects mà không ảnh hưởng `/admin/#/studio/...`, `/api/admin/studio/*`, language codes hay options page keys.
2. **Bảo toàn tuyệt đối bất biến kiến trúc OpenDash:**
   - `0` SQL migration, `0` crate Rust hay npm package mới.
   - `100%` SQL đặt trong `cms/crates/opendash-engine/src/storage/`; mọi file nguồn `.rs` đều `<= 600 LOC`; `opendash-tailwind.css` giữ `< 122,880` bytes; đồng bộ `cms/l10n/{opendash.pot,vi.po}`, `.agents/skills/opendash-theme-authoring/` và kiểm chứng gói `opendash-theme-kit` qua `pack-plugin.py --verify`.

---

## Non-Goals

- Không thêm block ID mới ngoài `59` `core/*` blocks hiện hành (và giữ nguyên 23 `ThemePattern` exclusions).
- Không triển khai multi-taxonomy faceted filter JS hay AJAX/infinite scroll trong `core/archive-loop`; các pill sử dụng `<a href="...">` SSR tới URL canonical của term và archive gốc.
- Không mở khóa `"studio"` cho `valid_content_language_code` hay `RESERVED_OPTIONS_PAGE_KEYS`, và không hồi sinh hay chỉnh sửa dữ liệu cũ từng bị migration `0045` chuẩn hóa slug `/studio` (trang muốn dùng `/studio` chỉ cần gán/lưu lại slug `"studio"`).
- Không thay đổi bảng SQLite (`0` migrations) hoặc thêm `"danger"` vào `core/badge` (chỉ thêm ở `core/entry-field`).

---

## Critical User Journeys (CUJs)

### CUJ-1: Thanh lọc Taxonomy Pills trong `core/archive-loop`
- **Given:** Site có CPT `treatment` gắn taxonomy `treatment_category` với các term `"Preventive"`, `"Cosmetic"` (có bài) và `"Archived"` (0 bài), dùng template `archive-treatment.html` chứa `core/archive-loop` đặt `show_taxonomy_filter: true`, `filter_hide_empty: true`.
- **When:** Khách truy cập mở `/treatments`, `/treatments?taxonomy_key=treatment_category&term_id=<id>`, `/treatment-category/preventive`, hoặc tác giả mở template / template-part đó trong OpenDash Studio preview.
- **Then:** Phía trên lưới `core/archive-loop` xuất hiện `<nav class="od-archive-filters ..." aria-label="...">` gồm pill `All` (trỏ `/treatments`, mang `aria-current="page"` chỉ khi không lọc theo term và không phải trang search) và các pill term công khai không rỗng (term đang xem hoặc lọc mang `aria-current="page"`). Nếu term lọc đang rỗng ở locale hiện tại, thanh pills vẫn hiển thị bên trên thông báo rỗng để khách bấm về `All`.

### CUJ-2: Định dạng `prefix`, `suffix`, `fallback` và `badge_tone_map` trên `core/entry-field`
- **Given:** CPT `menu_item` / `treatment` có field `price` (`number`), `duration_min` (`number`), `dietary_tags` (`select` multiple: `["V", "GF"]`), và `spice_level` (`select` single: `"Spicy"`). Template `core/loop-item` cấu hình `core/entry-field`:
  - `price`: `prefix: "$"`, `fallback: "Market price"`, `hide_if_empty: true`
  - `duration_min`: `suffix: " min"`, `fallback: "30 min"`
  - `dietary_tags` & `spice_level`: `display_format: "badge"`, `badge_tone: "neutral"`, `badge_tone_map: "V:success, GF:warning, Spicy:danger"`
- **When:** Render danh sách và trang chi tiết cho entry có `price = null`, `duration_min = 45`, `dietary_tags = ["V", "GF"]`, `spice_level = "Spicy"`.
- **Then:** `price` hiển thị `<span class="text-od-muted">Market price</span>` (không kèm `"$"` và vượt qua `hide_if_empty`); `duration_min` hiển thị `<span>45 min</span>` (giữ nguyên khoảng trắng đầu `" min"`); `V` mang class `success`, `GF` mang class `warning`, `Spicy` mang class `danger`. Field bị ẩn bởi ACL, field chưa khai báo, hoặc field `Secret`/`Spacing`/UI-only không bao giờ lộ `fallback`.

### CUJ-3: Tùy biến nhãn đơn vị `core/countdown` & placeholder `<select>` trên `core/contact-form`
- **Given:** Trang sự kiện đặt `core/countdown` với `days_label: "D"`, `hours_label: "H"`, `minutes_label: "M"`, `seconds_label: "S"`; trang đặt lịch đặt `core/contact-form` với `select_placeholder: "Choose your clinic location"` trên form có `<select required>` chưa điền `field.placeholder`.
- **When:** Render HTML trên public route (cả locale `vi` lẫn `en`).
- **Then:** `core/countdown` hiển thị nhãn `D` / `H` / `M` / `S` thay cho nhãn mặc định `Ngày/Giờ/Phút/Giây` hoặc `Days/Hours/Minutes/Seconds` (tương thích hoàn toàn với `countdown.js`). `core/contact-form` hiển thị `<option value="" disabled selected>Choose your clinic location</option>` (ưu tiên: `field.placeholder` > block `select_placeholder` > `l10n.select_placeholder`).

### CUJ-4: Công bố trang public tại `/studio`
- **Given:** Chủ website tạo Page mới với slug `"studio"`, gắn vào menu `/studio`, trong khi hệ thống vẫn chạy Admin Studio tại `/admin/#/studio/...`.
- **When:** Khách truy cập `GET /studio`, `GET /studio/`, `GET /sitemap.xml`, và `GET /admin/#/studio/...`.
- **Then:** `GET /studio` trả `200 OK` hiển thị nội dung Page `"studio"`, canonical trỏ `<origin>/studio`, xuất hiện trong sitemap; `GET /studio/` trả `301` về `/studio`; `/admin/` và `/api/admin/studio/*` hoạt động nguyên vẹn; đăng ký locale code `"studio"` hay custom options page `"studio"` tiếp tục bị từ chối.

---

## Technical Plan (Architecture)

### 1. Pre-Hydration đồng bộ & Single-Root Wrapper cho `core/archive-loop` (`S01`)

#### 1.1 Luồng dữ liệu từ `SurfaceScanAcc` -> `storage/public_content/archive_filters.rs` -> `TemplateRenderData`

```text
SurfaceScanAcc (storage/overrides/surface_inspection.rs)
  ├── scan_builder_nodes_template_requirements():
  │     gặp "core/archive-loop" có props.show_taxonomy_filter == true
  │     -> chèn ArchiveTaxonomyFilterRequest {
  │          taxonomy_override: Option<String>,  // trimmed non-empty string or None
  │          hide_empty: bool,                   // default true
  │        } vào acc.archive_filter_requests (merge tự động qua merge_preview_surface / parts)
  ▼
Storage Pre-Hydration (storage/public_content/archive_filters.rs)
  ├── Gọi từ build_public_template_data() & build_preview_template_data_in_tx()
  │   (trên TẤT CẢ Target preview gồm K::Archive | K::Taxonomy | K::Index | K::Search | K::Part
  │    bất cứ khi nào !requests.is_empty())
  ├── Ngữ cảnh đầu vào ArchiveFilterQueryContext<'a>:
  │     locale, is_preview, route_kind ("archive"|"taxonomy"|"index"|"home"|"search"|"part"),
  │     content_type_key: Option<&'a str>,   // chuẩn hóa: nếu route_kind == "home" && has_entry -> None (không dùng "page")
  │     term_kind: Option<&'a str>,          // lấy từ input.target.taxonomy hoặc td.term.kind (an toàn cả khi term rỗng)
  │     active_term_id: Option<i64>,         // từ td.term.id hoặc query filter term_id/category_id/tag_id
  │     home_url: &'a str
  ▼
TemplateRenderData<'a>:
  ├── pub archive_taxonomy_filters: &'a [ArchiveTaxonomyFilterBar]
  └── pub active_term_id: Option<i64>
  ▼
render_archive_loop_block() (cms/crates/opendash-engine/src/page/blocks_archive_filters.rs)
```

#### 1.2 Quy tắc SQL & định tuyến trong `archive_filters.rs`
1. **Giải quyết `resolved_taxonomy`:**
   - Nếu `req.taxonomy_override = Some(k)`: kiểm tra `taxonomy_definitions WHERE key = ? AND provider_status = 'active' AND declaration_state = 'declared' AND (? = 1 OR public = 1)` (bind `is_preview`).
   - Nếu `None`:
     - Nếu `ctx.term_kind = Some(k)` (route `taxonomy` — ưu tiên kiểm **trước** `content_type_key` để không bị `K::Taxonomy` preview gán `content_type = detail.kind` làm nhiễu): dùng `k`.
     - Ngược lại, đặt `ct_key = ctx.content_type_key.unwrap_or("post")`. Kiểm tra bảng `content_type_taxonomy_overrides` cho `ct_key`:
       - Nếu tồn tại dòng override cho `ct_key`: đọc `taxonomies_json` (nếu rỗng `[]`, trả `None` — tuyệt đối **không** fallback sang eligibility); chọn key đầu tiên còn active/declared/(public khi `!is_preview`).
       - Nếu không có dòng override: chọn key đầu tiên trong `content_type_taxonomy_eligibility` joined `taxonomy_definitions` (active/declared, `ORDER BY e.taxonomy_kind ASC`).
2. **Giải quyết `default_all_url`:**
   - Hỗ trợ helper nội bộ `canonical_live_post_archive_path_in_conn(conn, locale)`: kiểm tra `canonical_archive_path_in_tx(conn, "post", locale)` **và** xác nhận `site_reading_settings.posts_page_id` nếu `IS NOT NULL` thì trang đó phải `publication_status = 'published' AND trashed_at IS NULL`; nếu `Missing`, trả `None` (rơi về `ctx.home_url`, tránh sinh link `/posts` 404).
   - Nếu `ctx.route_kind == "archive"`: lấy `canonical_archive_path_in_tx(conn, ct_key, locale)` (nếu `"post"` thì qua helper kiểm `ReadingPageState`), fallback `ctx.home_url`.
   - Nếu `ctx.route_kind == "taxonomy"`: tìm các CPT gắn `resolved_taxonomy` (tôn trọng overrides nếu tồn tại dòng override của CPT đó, ngược lại kiểm eligibility; lọc `ct.key NOT IN ('pattern','section','page') AND ct.provider_status = 'active' AND ct.declaration_state = 'declared' AND json_extract(definition_json,'$.settings.public')=1 AND has_archive=1`):
     - Nếu `"post"` nằm trong danh sách và `canonical_live_post_archive_path_in_conn` trả `Some(url)`, chọn URL đó (tránh cướp route `/category/<slug>` sang CPT lạ cùng dùng `category`);
     - Ngược lại chọn CPT đầu tiên theo thứ tự xác định `ORDER BY ct.key ASC` có `canonical_archive_path_in_tx == Some(url)`;
     - Fallback cuối cùng về `ctx.home_url`.
   - Nếu `ctx.route_kind` thuộc `"index" | "home" | "search" | "part"`: thử `canonical_live_post_archive_path_in_conn`, fallback `ctx.home_url`.
3. **Truy vấn terms (`LIMIT 50`) & Preview non-public URL:**
   - Truy vấn `taxonomy_terms tt` lọc `tt.kind = resolved_taxonomy AND tt.locale = ctx.locale` (cùng gate `site_locales`).
   - Khi `req.hide_empty == true`:
     - Nếu đang ở route `"archive"` với explicit `ct_key` (`on_cpt_archive`): thêm `AND e.content_type_key = ?` trong `EXISTS (SELECT 1 FROM entry_terms et JOIN content_entries e ...)` để archive `/case-studies` chỉ hiện các term có `case_study` published.
     - Ở các route khác (`taxonomy`, `index`, `search`, `part`): kiểm `e.content_type_key NOT IN ('pattern', 'section')` với gate published/active CPT như `queries.rs#L490-L497`.
   - Lấy `ORDER BY tt.name ASC, tt.id ASC LIMIT 50`. Nếu `ctx.active_term_id = Some(tid)` chưa nằm trong 50 dòng này nhưng thuộc `resolved_taxonomy` + `ctx.locale`, nạp bổ sung đúng 1 dòng đó (chèn theo thứ tự `name ASC`) để pill đang xem không bị rớt khi site có `> 50` terms.
   - Gọi `batch_canonical_term_paths_for_locale_in_tx(conn, locale, &term_ids)`. Nếu `url.is_none()` **và** `is_preview == true` (ví dụ taxonomy `public = 0` được chọn trong Studio Inspector), gán `Some(format!("#preview-term-{}", slug))` để Studio preview giữ kiểu nút điều hướng hợp lệ; ở live (`is_preview == false`), chỉ render các term có `url.is_some()`.

#### 1.3 Single-Root Wrapper & HTML/Tailwind cho `core/archive-loop`
- Khi `filter_bar` **không** kích hoạt hoặc không resolve được taxonomy/term nào (tổng term + All rỗng): trả về `<div class="od-archive-loop ...">{cards_or_empty}</div>` y hệt hiện nay (giữ `100%` DOM & `meta.class_name` trên `.od-archive-loop` cho mọi theme cũ).
- Khi `<nav>` filter được render: **bọc cả `<nav>` lẫn `<div class="od-archive-loop ...">` trong đúng 1 thẻ cha `<div class="od-archive-loop-wrap">...</div>`** để `apply_single_root_wrapper` gắn `id` / `node_id` / `extra_classes` ngay lên `.od-archive-loop-wrap` mà không tạo `<div>` bọc thừa ngoài ý muốn:
  - Container `<nav class="od-archive-filters mb-6 flex flex-wrap gap-2" aria-label="{escape(nav_aria)}">`
  - Link `All`: `all_url` lấy `non_empty(filter_all_url).filter(|u| valid_safe_url(u))` ngược lại `bar.all_url`; `all_label` lấy `non_empty(filter_all_label)` ngược lại `l10n.archive_filter_all` (`"All"` / `"Tất cả"`). Active (`aria-current="page"`) IFF `active_tid.is_none() && !is_search_route`.
  - Class pill active: `"od-filter-pill inline-flex items-center rounded-full px-3 py-1.5 text-xs font-medium bg-od-primary text-od-primary-text transition-colors"` + `aria-current="page"`.
  - Class pill inactive: `"od-filter-pill inline-flex items-center rounded-full px-3 py-1.5 text-xs font-medium border border-od-border bg-od-surface text-od-text hover:border-od-primary hover:text-od-primary transition-colors"`.
  - Tất cả class trên đều là Tailwind utilities + `--od-token-*` chuẩn, **không** cần sửa `tailwind-public.css` hay build lại `opendash-tailwind-runtime.js`.

#### 1.4 Chi tiết JSON `FieldSpec` cho `builtin_blocks/archive-loop/block.json` (`S01`)

```json
{
  "type": "boolean",
  "key": "show_taxonomy_filter",
  "label": "Show Taxonomy Filter Bar",
  "default": false
},
{
  "type": "select",
  "key": "filter_taxonomy",
  "label": "Filter Taxonomy",
  "instructions": "Leave blank to detect automatically from the current archive or taxonomy route.",
  "options_source": "taxonomies",
  "allow_null": true,
  "conditions": [[{"field": "show_taxonomy_filter", "op": "eq", "value": true}]]
},
{
  "type": "text",
  "key": "filter_all_label",
  "label": "All Filter Label",
  "max_chars": 60,
  "default": "",
  "conditions": [[{"field": "show_taxonomy_filter", "op": "eq", "value": true}]]
},
{
  "type": "text",
  "key": "filter_all_url",
  "label": "All Filter URL",
  "placeholder": "/treatments",
  "max_chars": 200,
  "default": "",
  "conditions": [[{"field": "show_taxonomy_filter", "op": "eq", "value": true}]]
},
{
  "type": "boolean",
  "key": "filter_hide_empty",
  "label": "Hide Empty Terms",
  "default": true,
  "conditions": [[{"field": "show_taxonomy_filter", "op": "eq", "value": true}]]
}
```
*(Ghi chú kiểm chứng schema: `filter_all_url` sử dụng `"type": "text"` với `"max_chars": 200` vì `validate_single_spec.rs#L72-L75` cấm `max_chars` trên `FieldType::Url`; an toàn URL vẫn được cưỡng chế qua `valid_safe_url` khi render.)*

---

### 2. Formatter Tách Module & Tone Badge Mapping cho `core/entry-field` (`S02`)

#### 2.1 Kiểu dữ liệu & chữ ký chính xác (`blocks_entry_field_format.rs`, `blocks_entry_field.rs`, `blocks_entry_field_complex.rs`)
- Tạo `cms/crates/opendash-engine/src/page/blocks_entry_field_format.rs` (`<= 200 LOC`):
  ```rust
  #[derive(Clone, Default)]
  pub(super) struct EntryFieldFormatOptions<'a> {
      pub prefix: &'a str,       // KHÔNG trim() để giữ khoảng trắng chủ ý như ": "
      pub suffix: &'a str,       // KHÔNG trim() để giữ khoảng trắng chủ ý như " min"
      pub fallback: &'a str,     // Đã trim()
      pub badge_tone: &'a str,   // "neutral" | "primary" | "contrast" | "success" | "warning" | "danger"
      pub badge_tone_rules: Vec<(&'a str, &'a str)>, // Tối đa 32 cặp từ badge_tone_map
  }
  ```
- `parse_badge_tone_map(raw: &str) -> Vec<(&str, &str)>`: tách theo `,` hoặc `\n`; với mỗi mục, tách tại dấu `:` đầu tiên (chỉ fallback sang `=` đầu tiên nếu không có `:`, tránh hỏng giá trị chứa `=`), `trim()` key/value, chuyển `tone` sang `.to_ascii_lowercase()`, chỉ giữ 6 tone hợp lệ (`primary`, `neutral`, `contrast`, `success`, `warning`, `danger`), bỏ qua mục rỗng/lệch, giới hạn `take(32)`.
- `resolve_badge_tone<'a>(raw_text: &str, raw_code: Option<&str>, opts: &'a EntryFieldFormatOptions<'a>) -> &'static str`: so khớp không phân biệt hoa/thường trước theo `raw_code` (`trim()`), tiếp theo `raw_text` (`trim()`), mặc định về `canonical_badge_tone(opts.badge_tone)` (rơi về `"neutral"`).
- `badge_tone_classes(tone: &str) -> &'static str`: tái sử dụng class Token-First của `core/badge` ([blocks_leaf_actions.rs](../../cms/crates/opendash-engine/src/page/blocks_leaf_actions.rs#L277-L292)) + `"danger"`:
  - `"primary"` -> `"bg-od-primary/10 text-od-primary"`
  - `"contrast"` -> `"bg-od-contrast text-od-contrast-text"`
  - `"success"` -> `"bg-emerald-500/10 text-od-text border border-emerald-500/30"`
  - `"warning"` -> `"bg-amber-500/10 text-od-text border border-amber-500/30"`
  - `"danger"` -> `"bg-rose-500/10 text-od-text border border-rose-500/30"`
  - `_` -> `"bg-od-surface-alt text-od-muted"`
- Cập nhật chữ ký `render_spec_value` (`blocks_entry_field.rs`) và `render_complex_spec_value` (`blocks_entry_field_complex.rs`) thêm `fmt_opts: &EntryFieldFormatOptions<'_>`:
  - Tại `blocks_entry_field.rs#L466` truyền `&fmt_opts`; tại `blocks_entry_field_complex.rs#L204` (`FieldType::Group`) và `#L246` (`FieldType::Repeater`) truyền **`&EntryFieldFormatOptions::default()`** để affix/badge bên ngoài không rò vào từng trường con.
  - Cập nhật cả 2 nhánh `schema == None` tại `blocks_entry_field.rs#L483-L516`: `richtext_html` qua `render_sanitized_richtext_field(..., fmt_opts, ...)` và `entry.field_list` qua `render_scalar_with_opts(txt, None, display_format, in_loop, fmt_opts)`.

#### 2.2 Quy tắc xử lý Clamping, Affixes, Badges & `fallback`

| Nhánh / `FieldType` | Tone lookup vs Clamping | Vị trí `prefix` / `suffix` | Xử lý giá trị rỗng (`fallback` & `hide_if_empty`) |
| --- | --- | --- | --- |
| Scalar (`title`, `slug`, `Text`, `Textarea`, `RadioButtons`, `Select` single, `Number`, `Range`, `Date*`, `Boolean`, `field_list` fallback) | `resolve_badge_tone` chạy trên **giá trị gốc trước khi clamp** (`raw_code` là `"true"`/`"false"` cho `Boolean`) | Sau khi clamp `LOOP_TEXT_CLAMP_CHARS`: `wrap_scalar_with_affixes` ghép `{prefix}{clamped}{suffix}` rồi `escape_html(...)` | Đọc `hide_if_empty` (`bool_prop`, default `true`). Nếu `entry` thiếu/`field_key` rỗng (`L424`), field không tồn tại/bị ACL chặn (`L450-459`), hoặc `Secret`/`Spacing`/UI-only (`L164-L169`), **cấm hiện `fallback`** (`suppress_fallback = true`, giữ `preview_empty_placeholder`). Chỉ tại `L518` với field public hợp lệ đang rỗng: nếu `!opts.fallback.is_empty()` trả `<span class="text-od-muted">{escape(fallback)}</span>` (không chèn `prefix`/`suffix`, vượt qua `hide_if_empty`) bọc trong `.od-entry-field` theo `label_mode`. Nếu `fallback` rỗng, giữ nguyên `preview_empty_placeholder` (tương thích 100% hành vi cũ). |
| `Url` / `Email` / `Link` | `Link` `display_format == "badge"` tra tone theo `label`; `Url`/`Email` khi `display_format == "badge"` dùng badge link `<a>` với tone | Chỉ ghép `{prefix}{label}{suffix}` vào text hiển thị bên trong `<a>` hoặc `<span>`; **không sửa `href`** | Như trên |
| Multi-select `Select` / `Checkbox` (`render_string_list_pills`) | Text mode: ghép `{prefix}{items.join(", ")}{suffix}`; Pill mode: resolve `badge_tone_map` **riêng từng item pill** (không gắn `prefix`/`suffix` lặp lại lên mỗi pill) | Pill mode: nếu `prefix`/`suffix` khác rỗng, đặt `<span>{escape(prefix)}</span>` trước và `<span>{escape(suffix)}</span>` sau nhóm pill | Như trên |
| `EntryRef` / `TermRef` (`blocks_entry_field_complex.rs#L176-L196`) | Với cả item có link (`url.is_some()`) lẫn không link: áp `resolve_badge_tone(text, slug_opt, opts)` + `badge_tone_classes` khi `display_format == "badge"` | Đặt `prefix`/`suffix` bọc ngoài `<span class="inline-flex ...">`, không lặp theo từng ref & không sửa `href` | Như trên |
| `Richtext` | Bỏ qua tone | Nếu `in_loop || display_format == "text"` (xuất `<span>`), áp `prefix`/`suffix`; nếu `<div class="od-prose">`, bỏ qua `prefix`/`suffix` | Như trên |
| `Media` / `Gallery` / `Color` / `Icon` / `Group` / `Repeater` | Bỏ qua tone | Bỏ qua `prefix`/`suffix` để giữ toàn vẹn HTML/SVG/media | Nếu giá trị rỗng ở top-level (`val == None`), `fallback` (không affix) vẫn hiển thị bình thường |

#### 2.3 Chi tiết JSON `FieldSpec` cho `builtin_blocks/entry-field/block.json` (`S02`)

```json
{
  "type": "text",
  "key": "prefix",
  "label": "Value Prefix",
  "max_chars": 40,
  "default": ""
},
{
  "type": "text",
  "key": "suffix",
  "label": "Value Suffix",
  "max_chars": 40,
  "default": ""
},
{
  "type": "text",
  "key": "fallback",
  "label": "Empty Fallback Text",
  "max_chars": 120,
  "default": ""
},
{
  "type": "select",
  "key": "badge_tone",
  "label": "Badge Tone",
  "options": [
    { "value": "neutral", "label": "Neutral" },
    { "value": "primary", "label": "Primary" },
    { "value": "contrast", "label": "Contrast" },
    { "value": "success", "label": "Success" },
    { "value": "warning", "label": "Warning" },
    { "value": "danger", "label": "Danger" }
  ],
  "default": "neutral",
  "conditions": [[{"field": "display_format", "op": "eq", "value": "badge"}]]
},
{
  "type": "textarea",
  "key": "badge_tone_map",
  "label": "Badge Tone Value Map",
  "instructions": "Optional comma- or newline-separated rules (`value:tone`, tones: neutral, primary, contrast, success, warning, danger).",
  "placeholder": "V:success, GF:warning, Spicy:danger",
  "max_chars": 400,
  "rows": 2,
  "default": ""
}
```
- **Sửa `build-public-tailwind.mjs` (`#L21-L25`):** Cập nhật **chỉ 2 dòng** `cms/crates/opendash-server/src/content_render` -> `cms/crates/opendash-engine/src/content_render` và `cms/crates/opendash-server/src/page` -> `cms/crates/opendash-engine/src/page`, **giữ nguyên** dòng 24 `'cms/crates/opendash-server/src/routes/public_content'`, rồi chạy `npm --prefix cms/admin run build:public-tailwind` và xác minh dung lượng `< 122,880` bytes (cùng `studio_unified_ast` + `interactive_blocks_test`).

---

### 3. `core/countdown` Unit Labels & `core/contact-form` Select Placeholder (`S03`)

- **`builtin_blocks/countdown/block.json` (`#L10-L37`):** Thêm 4 field sau `expired_text`:
  ```json
  { "type": "text", "key": "days_label", "label": "Days Unit Label", "max_chars": 24, "default": "" },
  { "type": "text", "key": "hours_label", "label": "Hours Unit Label", "max_chars": 24, "default": "" },
  { "type": "text", "key": "minutes_label", "label": "Minutes Unit Label", "max_chars": 24, "default": "" },
  { "type": "text", "key": "seconds_label", "label": "Seconds Unit Label", "max_chars": 24, "default": "" }
  ```
- **Render `core/countdown` (`blocks_embed_toc.rs#L287-L300`):** Dùng helper sẵn có `super::blocks_layout::str_prop` (tự `trim()` và fallback khi rỗng):
  ```rust
  let units = [
      ("d", str_prop(&node.props, "days_label", l10n.countdown_days.as_ref())),
      ("h", str_prop(&node.props, "hours_label", l10n.countdown_hours.as_ref())),
      ("m", str_prop(&node.props, "minutes_label", l10n.countdown_minutes.as_ref())),
      ("s", str_prop(&node.props, "seconds_label", l10n.countdown_seconds.as_ref())),
  ];
  ```
- **`builtin_blocks/contact-form/block.json` (`#L12-L42`):** Thêm sau `submit_label`:
  ```json
  {
    "type": "text",
    "key": "select_placeholder",
    "label": "Default Select Placeholder",
    "max_chars": 80,
    "default": ""
  }
  ```
- **Render `core/contact-form` (`blocks_runtime.rs#L366` & `cache_types/cache.rs#L20-L110`):**
  - Chữ ký mới: `pub(crate) fn render_contact_form_html(node_id: &str, form: &ContactFormRecord, submit_label: &str, select_placeholder: Option<&str>, is_preview: bool, l10n: &CoreL10n) -> String` (cập nhật 1 caller duy nhất tại `blocks_runtime.rs#L366` truyền `select_ph = node.props.get("select_placeholder").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())`).
  - Tại `FormKind::Select` (`cache.rs#L97-L110`): `let effective_ph = custom_ph.or(select_placeholder);` — xuất `<option value=""{disabled_attr}{selected_attr}>{escape_html(effective_ph.unwrap_or(&l10n.select_placeholder))}</option>`.
- **`cms/l10n/{opendash.pot,vi.po}`:** Không thêm trùng `msgid "All"` (đã tồn tại ở `opendash.pot#L1021` / `vi.po#L1017` cho `search_all_types`); chỉ thêm `"Filter by taxonomy"` -> `"Lọc theo phân loại"` và các `label` / `instructions` / option `"Danger"` mới từ 4 `block.json` (bản tiếng Việt tương ứng).

---

### 4. Audit Bảo mật & Mở khóa Route Public `/studio` (`S04`)

- **Kiểm chứng bề mặt router (`app.rs` & toàn workspace):**
  - Không có route Axum nào đăng ký `/studio` hoặc `/studio/*`: Studio UI chạy dưới `/admin` (`/admin/`, `#/studio/...`) và `/builder`; API chạy dưới `/api/admin/studio/*`, `/api/v1/studio*` (khóa bởi `"admin"` và `"api"`).
  - `try_dispatch_root_mutation` ([public.rs](../../cms/crates/opendash-server/src/routes/public.rs#L141-L168)) chỉ can thiệp `POST/PUT/PATCH/DELETE` khi có plugin root route khai báo, không chạm `GET/HEAD /studio`.
- **Thay đổi an toàn:**
  1. Gỡ `"studio"` khỏi `RESERVED_SYSTEM_ROOTS` trong [id.rs](../../cms/crates/opendash-core/src/id.rs#L53-L82) (số lượng `26` -> `25`).
  2. Thêm `"studio"` tường minh vào [`valid_content_language_code`](../../cms/crates/opendash-core/src/id.rs#L104) (`matches!(code.as_str(), "multilingual" | "orphans" | "studio")`) để cấm đăng ký `/studio/` làm prefix ngôn ngữ, và thêm `"studio"` vào [`RESERVED_OPTIONS_PAGE_KEYS`](../../cms/crates/opendash-core/src/content/options_pages.rs#L7-L18) để giữ bảo vệ key trang tùy chọn.
  3. Giữ nguyên migration lịch sử `0045_wordpress_permalinks.sql` và `suite_04.rs`; cập nhật [public_routes.rs](../../cms/crates/opendash-server/tests/site_media_seo/public_routes.rs#L842) (`"/studio/"` -> `"/preview/"`) cùng test dương tính cho Page `slug = "studio"` (`GET /studio` `200 OK`, `GET /studio/` `301 -> /studio`, `<link rel="canonical">` + `/sitemaps/pages.xml`).

---

## Alternatives Considered

1. **Tạo mới block riêng (`core/taxonomy-filter`) thay vì thêm prop vào `core/archive-loop`:**
   - **Bị bác bỏ:** Phản hồi retrospective chỉ rõ `core/archive-loop` nên tích hợp sẵn thanh filter pills để 5/10 themes không cần thêm block/pattern thừa; giữ gọn `59` `core/*` blocks.
2. **Dùng `query_bridge` đồng bộ hoặc query DB trực tiếp trong `page/loop_engine.rs`:**
   - **Bị bác bỏ:** Vi phạm ranh giới `100% SQL nằm trong storage/`, đồng thời Studio `OwnedPreviewTemplateData` đặt `query_bridge: None`. Pre-hydrate qua `SurfaceScanAcc` + `archive_filters.rs` bảo đảm cả live và Studio preview giống nhau.
3. **Nới `loc-baseline.json` thay vì tách file `blocks_archive_filters.rs` & `v3_blocks_test.rs`:**
   - **Bị bác bỏ:** `check-standards.py` dùng ratchet chống phình file trên `600 LOC`; `loop_engine.rs` (`595 LOC`) và `v2_blocks_test.rs` (`582 LOC`) phải được giữ `< 600 LOC` bằng tách module theo trách nhiệm (`Feature-First`).

---

## Non-Functional Requirements

- **Hiệu năng:** `SurfaceScanAcc` chỉ chạy truy vấn `archive_filters` khi template/part chứa `core/archive-loop` bật `show_taxonomy_filter: true` (`0` query phụ cho trang thường); khóa cứng `LIMIT 50` và dùng `batch_canonical_term_paths_for_locale_in_tx` tránh N+1.
- **Bảo mật & XSS:** Mọi chuỗi hiển thị (`filter_all_label`, `prefix`, `suffix`, `fallback`, `days_label`..`seconds_label`, `select_placeholder`) qua `escape_html(...)`; `filter_all_url` qua `valid_safe_url(...)`; field ẩn bởi ACL / chưa khai báo / `Secret` / `Spacing` / UI-only cấm xuất `fallback`; `"studio"` bị chặn ở cả `valid_content_language_code` lẫn `RESERVED_OPTIONS_PAGE_KEYS`.
- **Độ dài file & Tailwind budget:** Mọi file mới & sửa đổi `<= 600 LOC`; `opendash-tailwind.css` giữ `< 122,880` bytes sau khi sửa `build-public-tailwind.mjs`.
- **Khả năng hoàn tác:** `0` SQL migrations nên có thể revert sạch 1 commit/PR mà không để lại rác schema.

---

## Detailed Implementation Plan

### Slice S01 — `core/archive-loop` Taxonomy Filter Pills (`block.json`, `SurfaceScanAcc`, `archive_filters.rs`, `blocks_archive_filters.rs`)

- **Dependencies:** None (`TemplateRenderData` và `PublicRouteContext` mở rộng tại chỗ, `0` migration).
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/archive-loop/block.json`
  - `cms/crates/opendash-engine/src/content_render/{template_types.rs,l10n.rs}`
  - `cms/crates/opendash-engine/src/storage/public_content/{mod.rs,archive_filters.rs}` *(tạo mới `archive_filters.rs` `<= 260 LOC`)*
  - `cms/crates/opendash-engine/src/storage/overrides/{surface_inspection.rs,template_preview_data.rs}`
  - `cms/crates/opendash-server/src/routes/public_content/{template_data.rs,types.rs,assets_and_sitemap/enqueued_for_route.rs,assets_and_sitemap/render_entry_response_with_cache.rs,index_home_render.rs,search_render.rs,taxonomy_render.rs}`
  - `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs`
  - `cms/crates/opendash-engine/src/page/{mod.rs,loop_engine.rs,blocks_archive_filters.rs}` *(tạo mới `blocks_archive_filters.rs` `<= 160 LOC`, giữ `loop_engine.rs <= 598 LOC`)*
- **Implementation Steps:**
  1. Cập nhật `builtin_blocks/archive-loop/block.json` thêm chính xác 5 `FieldSpec` ở mục Technical Plan `1.4` (`filter_all_url` là `"type": "text"`, `"max_chars": 200`).
  2. Thêm `pub archive_filter_all: Cow<'static, str>` (`tr("All")`, tái sử dụng `msgid "All"` đã có) và `pub archive_filter_nav: Cow<'static, str>` (`tr("Filter by taxonomy")`) vào `CoreL10n` (`content_render/l10n.rs`).
  3. Thêm `ArchiveTaxonomyFilterRequest`, `ArchiveTaxonomyFilterBar` và 2 trường `pub archive_taxonomy_filters: &'a [ArchiveTaxonomyFilterBar]`, `pub active_term_id: Option<i64>` vào `TemplateRenderData<'a>` (`content_render/template_types.rs`).
  4. Mở rộng `SurfaceScanAcc` & `PublicSurfaceInspection` (`storage/overrides/surface_inspection.rs`) thu thập `archive_filter_requests: BTreeSet<ArchiveTaxonomyFilterRequest>` (hợp nhất trong `merge_preview_surface`).
  5. Tạo `storage/public_content/archive_filters.rs` với struct `ArchiveFilterQueryContext<'a>` và hàm `pub async fn resolve_archive_taxonomy_filters_in_conn(conn: &mut SqliteConnection, ctx: &ArchiveFilterQueryContext<'_>, requests: &BTreeSet<ArchiveTaxonomyFilterRequest>) -> ApiResult<Vec<ArchiveTaxonomyFilterBar>>` thực thi đầy đủ logic mục `1.2` (kể cả empty overrides, `ReadingPageState`, `hide_empty` scope theo CPT archive vs non-archive, ép giữ `active_term_id` trong cap 50, fallback `#preview-term-{slug}` cho preview non-public taxonomy). Export từ `storage/public_content/mod.rs`.
  6. Nối `active_filter_term_id: Option<i64>` trên `PublicRouteContext` (truyền `query.filters.term_id.or(query.filters.category_id).or(query.filters.tag_id)` từ `enqueued_for_route.rs#L465`; truyền `None` tại 5 điểm khởi tạo còn lại) -> `BuildPublicTemplateDataInput` -> `OwnedPublicTemplateData` (mở 1 connection khi `!input.inspection.archive_filter_requests.is_empty()`; chuẩn hóa `route_kind == "home" && input.entry.is_some()` không dùng `"page"`). Trong `template_preview_data.rs`, hydrate khi `!input.surface.archive_filter_requests.is_empty()` trên `K::Archive | K::Taxonomy | K::Index | K::Search | K::Part` (truyền `term_kind: input.target.taxonomy.as_deref()` và `active_term_id: input.resolved_term.map(|(t, _)| t.id)`). Truyền `archive_taxonomy_filters: &[]` & `active_term_id: None` tại `theme_layout.rs#L226`.
  7. Tạo `page/blocks_archive_filters.rs` (`mod blocks_archive_filters;` trong `page/mod.rs`) chứa `pub(super) fn render_archive_loop_block(...) -> ApiResult<Option<String>>`: tìm bar khớp, render `<nav class="od-archive-filters ...">` + bọc `<div class="od-archive-loop-wrap">` **chỉ khi `<nav>` được render** (giữ nguyên single-root `.od-archive-loop` cũ khi tắt filter), kiểm tra `context.and_then(|c| c.search).is_some_and(|s| s.is_search_route)` và `active_tid == Some(term.id)` cho `aria-current="page"`. Thay thân `"core/archive-loop"` trong `loop_engine.rs#L441-L470` bằng 1 lời gọi sang `blocks_archive_filters::render_archive_loop_block`.
- **Acceptance Criteria:**
  - `loop_engine.rs <= 598 LOC`, `blocks_archive_filters.rs <= 160 LOC`, `archive_filters.rs <= 260 LOC`, `template_preview_data.rs <= 560 LOC`, `100%` SQL nằm trong `storage/`.
  - Live `/treatments`, `/treatments?taxonomy_key=...&term_id=...`, `/treatment-category/<slug>`, archive rỗng, và Studio preview (`K::Archive`, `K::Taxonomy` kể cả 0 term, `K::Part`) đều render đúng `<nav class="od-archive-filters">` và bảo toàn single-root `extra_classes`.
- **Rollback:** Revert các commit `S01`; không có thay đổi DB.

### Slice S02 — `core/entry-field` Affixes, Fallback, Value-Mapped Badges & Public Tailwind Build Fix (`block.json`, `blocks_entry_field_format.rs`, `build-public-tailwind.mjs`)

- **Dependencies:** Independent of `S01`; chạy tuần tự trên cùng nhánh `feat/core-blocks-v3-and-studio-route`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/entry-field/block.json`
  - `cms/crates/opendash-engine/src/page/{mod.rs,blocks_entry_field.rs,blocks_entry_field_complex.rs,blocks_entry_field_format.rs}` *(tạo mới `blocks_entry_field_format.rs` `<= 200 LOC`)*
  - `cms/admin/scripts/build-public-tailwind.mjs`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css`
- **Implementation Steps:**
  1. Cập nhật `builtin_blocks/entry-field/block.json` thêm chính xác 5 `FieldSpec` ở mục Technical Plan `2.3`.
  2. Tạo `page/blocks_entry_field_format.rs` (`mod blocks_entry_field_format;` trong `page/mod.rs`) chứa `EntryFieldFormatOptions<'a>`, `parse_badge_tone_map`, `resolve_badge_tone`, `badge_tone_classes`, `wrap_scalar_with_affixes` (không `trim()` `prefix`/`suffix`), và `escape_badge_with_tone`.
  3. Cập nhật `blocks_entry_field.rs` & `blocks_entry_field_complex.rs` truyền `fmt_opts: &EntryFieldFormatOptions<'_>` vào `render_spec_value`, `render_complex_spec_value`, `render_core_field_value`, `render_string_list_pills`, `FieldType::Link` badge branch (`#L269-L274`), `Url`/`Email` (`badge` branch), `EntryRef`/`TermRef` (`#L176-L196`), và 2 nhánh `schema == None` (`#L483-L516`); truyền `&EntryFieldFormatOptions::default()` tại `Group` (`#L204`) & `Repeater` (`#L246`). Trong `render_entry_field`, chỉ áp `fallback` (đã `trim()`, không affix, qua `.od-entry-field` `label_mode`) tại `#L518` khi `!suppress_fallback && !fmt_opts.fallback.is_empty()` (`suppress_fallback = true` khi field không thuộc schema, bị chặn ACL, hoặc `Secret`/`Spacing`/UI-only); giữ nguyên hành vi cũ khi `fallback == ""`.
  4. Sửa 2 dòng `rustDirs` trong `cms/admin/scripts/build-public-tailwind.mjs#L22-L23` sang `cms/crates/opendash-engine/src/{content_render,page}` (giữ nguyên dòng 24 `cms/crates/opendash-server/src/routes/public_content`), chạy `npm --prefix cms/admin run build:public-tailwind` và kiểm kích thước `< 122,880` bytes.
- **Acceptance Criteria:**
  - `blocks_entry_field.rs <= 580 LOC`, `blocks_entry_field_format.rs <= 200 LOC`.
  - Tone badge match trên text gốc trước khi clamp; affix áp sau clamp; XSS payload bị `escape_html`; `Secret`/ACL-blocked không lộ `fallback`.
  - `opendash-tailwind.css` `< 122,880` bytes, chứa `bg-rose-500/10` và `border-rose-500/30`.
- **Rollback:** Revert các commit `S02` và khôi phục `opendash-tailwind.css`.

### Slice S03 — `core/countdown` Unit Labels, `core/contact-form` Select Placeholder & L10n Parity (`block.json`, `blocks_embed_toc.rs`, `blocks_runtime.rs`, `cache.rs`, `cms/l10n/`)

- **Dependencies:** Independent code changes; `cms/l10n/{opendash.pot,vi.po}` tổng hợp các chuỗi mới từ `S01` + `S02` + `S03`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/countdown/block.json`
  - `cms/crates/opendash-engine/src/page/blocks_embed_toc.rs`
  - `cms/crates/opendash-server/src/builtin_blocks/contact-form/block.json`
  - `cms/crates/opendash-engine/src/page/{blocks_runtime.rs,cache_types/cache.rs}`
  - `cms/l10n/{opendash.pot,vi.po}`
- **Implementation Steps:**
  1. Cập nhật `builtin_blocks/countdown/block.json` thêm `days_label`, `hours_label`, `minutes_label`, `seconds_label`; cập nhật `render_countdown` (`blocks_embed_toc.rs`) dùng `super::blocks_layout::str_prop` + `escape_html`.
  2. Cập nhật `builtin_blocks/contact-form/block.json` thêm `select_placeholder`; cập nhật `render_contact_form_html` (`cache_types/cache.rs#L20-L110`) và 1 caller duy nhất tại `blocks_runtime.rs#L366`.
  3. Bổ sung vào `cms/l10n/{opendash.pot,vi.po}` chuỗi `"Filter by taxonomy"` -> `"Lọc theo phân loại"` cùng toàn bộ nhãn/option/instructions mới của 4 `block.json` (tuyệt đối không thêm trùng `msgid "All"`).
- **Acceptance Criteria:**
  - `cargo test --manifest-path cms/Cargo.toml -p opendash-engine l10n::` PASS `100%`.
  - `node cms/scripts/check-i18n.mjs --strict` exit `0` với `0` failures.
  - `test:public-blocks` PASS; `field.placeholder` luôn thắng `select_placeholder` và `select_placeholder` thắng `l10n.select_placeholder`.
- **Rollback:** Revert `S03`; không ảnh hưởng DB.

### Slice S04 — Mở khóa `/studio`, Đồng bộ Skill/`theme-kit`, Unit Tests & Chrome E2E (`id.rs`, `options_pages.rs`, `skills`, `tests/`, `cms/scripts/`)

- **Dependencies:** Chạy sau `S01`–`S03` vì đồng bộ tài liệu Quick-Ref của cả 4 block và chạy bộ kiểm chứng tích hợp cuối cùng.
- **File Ownership:**
  - `cms/crates/opendash-core/src/{id.rs,content/options_pages.rs}`
  - `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md`
  - `cms/crates/opendash-server/tests/site_media_seo/public_routes.rs`
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/{mod.rs,v2_blocks_test.rs,v3_blocks_test.rs}` *(tạo mới `v3_blocks_test.rs <= 350 LOC`, chỉ sửa 1 dòng ở `v2_blocks_test.rs#L318`)*
  - `cms/crates/opendash-server/tests/builder.rs` / `cms/crates/opendash-server/tests/builder/` *(bổ sung test render live Studio/Public integration cho filter pills + formatters)*
  - `cms/scripts/core_blocks_v3_and_studio_route_e2e.py` *(file mới `<= 280 LOC`)*
- **Implementation Steps:**
  1. Gỡ `"studio"` khỏi `RESERVED_SYSTEM_ROOTS` (`id.rs#L53-L82`, `26` -> `25`), thêm `"studio"` vào `valid_content_language_code` (`id.rs#L104`) và `RESERVED_OPTIONS_PAGE_KEYS` (`options_pages.rs#L7-L18`); thêm unit tests trong `opendash-core`.
  2. Cập nhật `tests/site_media_seo/public_routes.rs#L842` (`"/studio/"` -> `"/preview/"`) và bổ sung test Page `slug = "studio"` kiểm `GET /studio` (`200 OK`), `GET /studio/` (`301 -> /studio`), canonical + `/sitemaps/pages.xml`.
  3. Cập nhật 1 dòng `archive_taxonomy_filters: &[], active_term_id: None` trong `v2_blocks_test.rs#L304`; viết toàn bộ unit tests Wave 3 vào file mới `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/v3_blocks_test.rs` (đăng ký `mod v3_blocks_test;` trong `mod.rs`) và bổ sung integration test trong `tests/builder/` kiểm `core/archive-loop` live/preview + `core/entry-field` + `core/countdown` + `core/contact-form`.
  4. Cập nhật `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md` (giữ `59` core blocks, ghi rõ các props mới của 4 block + ghi chú `/studio` hợp lệ cho public pages), chạy `sync_contract_check.py --json` (`0` drift) và `pack-plugin.py --verify` (xác thực đóng gói `opendash-theme-kit` sạch).
  5. Tạo `cms/scripts/core_blocks_v3_and_studio_route_e2e.py` (`<= 280 LOC`) khởi tạo thư mục `--site` cô lập dùng theme thật `../../opendash-themes/themes/aura-dental` + `blueprints/aura-dental` (và `--fallback-fixture`), tạo Page `/studio`, dựng block dùng đủ 4 nâng cấp Wave 3, kiểm `GET /studio`, filter `/treatments` <-> `/treatment-category/...` <-> `All`, render trong `#/studio` (`sandbox=""` & `allow-scripts`) với `0` console error / `0` CSP violation / `0` overflow tại `1440×900` và `390×844`.
- **Acceptance Criteria:**
  - `check-standards.py` (`0` vi phạm LOC), `sync_contract_check.py`, `pack-plugin.py --verify`, `public_routes.rs`, `m6_s05_tests`, và `core_blocks_v3_and_studio_route_e2e.py` (cả `aura-dental` và `--fallback-fixture`) đều PASS.
- **Rollback:** Revert `S04` và chạy `pack-plugin.py --verify`.

---

### Target Files to Create/Modify

| File Path | Action | Reason / Key Symbols |
| --- | --- | --- |
| `cms/crates/opendash-server/src/builtin_blocks/archive-loop/block.json` | Modify | Thêm 5 props filter taxonomy (`S01`) |
| `cms/crates/opendash-engine/src/content_render/template_types.rs` | Modify | Thêm `ArchiveTaxonomyFilterRequest`, `ArchiveTaxonomyFilterBar`, `TemplateRenderData.{archive_taxonomy_filters,active_term_id}` (`S01`) |
| `cms/crates/opendash-engine/src/content_render/l10n.rs` | Modify | Thêm `archive_filter_all`, `archive_filter_nav` vào `CoreL10n` (`S01`) |
| `cms/crates/opendash-engine/src/storage/public_content/archive_filters.rs` | Create | Pre-hydration SQLite (`resolve_archive_taxonomy_filters_in_conn`, `<= 260 LOC`) (`S01`) |
| `cms/crates/opendash-engine/src/storage/public_content/mod.rs` | Modify | Export `archive_filters::*` (`S01`) |
| `cms/crates/opendash-engine/src/storage/overrides/surface_inspection.rs` | Modify | Quét `core/archive-loop` filter requests vào `SurfaceScanAcc` & `PublicSurfaceInspection` (`S01`) |
| `cms/crates/opendash-engine/src/storage/overrides/template_preview_data.rs` | Modify | Hydrate `archive_taxonomy_filters` cho `OwnedPreviewTemplateData` (`<= 560 LOC`) (`S01`) |
| `cms/crates/opendash-server/src/routes/public_content/{template_data,types,taxonomy_render,index_home_render,search_render}.rs` | Modify | Truyền `active_filter_term_id` & `archive_taxonomy_filters` qua `PublicRouteContext` / `OwnedPublicTemplateData` (`S01`) |
| `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/{enqueued_for_route,render_entry_response_with_cache}.rs` | Modify | Truyền `active_filter_term_id` từ archive query filters & `None` ở entry (`S01`) |
| `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs` | Modify | Khởi tạo `archive_taxonomy_filters: &[]`, `active_term_id: None` (`S01`) |
| `cms/crates/opendash-engine/src/page/blocks_archive_filters.rs` | Create | Tách render `<nav class="od-archive-filters">` + wrapper `.od-archive-loop-wrap` (`<= 160 LOC`) (`S01`) |
| `cms/crates/opendash-engine/src/page/{mod,loop_engine}.rs` | Modify | Khai báo `blocks_archive_filters` & gọi từ `loop_engine.rs` (`<= 598 LOC`) (`S01`) |
| `cms/crates/opendash-server/src/builtin_blocks/entry-field/block.json` | Modify | Thêm `prefix`, `suffix`, `fallback`, `badge_tone`, `badge_tone_map` (`S02`) |
| `cms/crates/opendash-engine/src/page/blocks_entry_field_format.rs` | Create | Tách formatter `EntryFieldFormatOptions`, `parse_badge_tone_map`, `badge_tone_classes` (`<= 200 LOC`) (`S02`) |
| `cms/crates/opendash-engine/src/page/{blocks_entry_field,blocks_entry_field_complex}.rs` | Modify | Áp `prefix`/`suffix`/`fallback`/`badge_tone*` giữ `< 580 LOC` & an toàn `Group`/`Repeater` (`S02`) |
| `cms/admin/scripts/build-public-tailwind.mjs` | Modify | Cập nhật `rustDirs` dòng 22–23 sang `opendash-engine/src/{content_render,page}` (`S02`) |
| `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` | Modify | Rebuild Tailwind công khai (`< 122,880` bytes) (`S02`) |
| `cms/crates/opendash-server/src/builtin_blocks/countdown/block.json` | Modify | Thêm `days_label`, `hours_label`, `minutes_label`, `seconds_label` (`S03`) |
| `cms/crates/opendash-engine/src/page/blocks_embed_toc.rs` | Modify | Áp `str_prop` cho nhãn đơn vị `render_countdown` (`S03`) |
| `cms/crates/opendash-server/src/builtin_blocks/contact-form/block.json` | Modify | Thêm `select_placeholder` (`S03`) |
| `cms/crates/opendash-engine/src/page/{blocks_runtime.rs,cache_types/cache.rs}` | Modify | Truyền & áp `select_placeholder` sau `field.placeholder` (`S03`) |
| `cms/l10n/{opendash.pot,vi.po}` | Modify | Bổ sung chuỗi mới (`Filter by taxonomy` + 4 `block.json`, không trùng `"All"`) (`S03`) |
| `cms/crates/opendash-core/src/{id.rs,content/options_pages.rs}` | Modify | Gỡ `"studio"` khỏi `RESERVED_SYSTEM_ROOTS` (`26 -> 25`), giữ khóa ở `valid_content_language_code` & `RESERVED_OPTIONS_PAGE_KEYS` (`S04`) |
| `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md` | Modify | Đồng bộ Quick-Ref props mới của 4 block & lưu ý `/studio` (`S04`) |
| `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/{mod.rs,v2_blocks_test.rs,v3_blocks_test.rs,v3_entry_field_test.rs}` | Modify / Create | Tách unit test Wave 3 thành `v3_blocks_test.rs` & `v3_entry_field_test.rs` (`<= 350 LOC`) (`S04`) |
| `cms/crates/opendash-server/tests/{builder.rs,builder/v3_blocks_integration.rs}` | Modify / Create | Bổ sung integration test Studio/archive/entry-field cho filter pills & formatters (`S04`) |
| `cms/crates/opendash-server/tests/{site_media_seo.rs,site_media_seo/public_routes.rs,site_media_seo/studio_route.rs}` | Modify / Create | Thay `"/studio/"` -> `"/preview/"` & test `/studio` `200 OK` / `301` / canonical / sitemap (`S04`) |
| `cms/scripts/core_blocks_v3_and_studio_route_e2e.py` | Create | Chrome Playwright & HTTP E2E với showcase theme `aura-dental` & `--fallback-fixture` (`<= 280 LOC`) (`S04`) |

---

### Verification Plan

- **Tầng 0 (giữa các Slice trung gian `S01`–`S03`):**
  ```powershell
  python cms/scripts/run-tests.py --check
  ```
- **Tầng 1 (một đợt khi code xong toàn bộ `S01`–`S04`, sau khi `git fetch origin main && git merge origin/main`):**
  ```powershell
  npm --prefix cms/admin run build:public-tailwind
  npm --prefix cms/admin run test:public-blocks
  python cms/scripts/check-tier1-fast.py
  python .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --json
  python cms/packages/opendash-theme-kit/pack-plugin.py --verify
  cargo test --manifest-path cms/Cargo.toml -p opendash-core --locked
  cargo test --manifest-path cms/Cargo.toml -p opendash-engine l10n::
  cargo test --manifest-path cms/Cargo.toml -p opendash-engine m6_s05_tests
  cargo test --manifest-path cms/Cargo.toml -p opendash-engine archive_filters
  cargo test --manifest-path cms/Cargo.toml -p opendash-server --test builder
  cargo test --manifest-path cms/Cargo.toml -p opendash-server --test site_media_seo public_routes
  python cms/scripts/run-tests.py --changed
  cargo build --manifest-path cms/Cargo.toml -p opendash-server --bin opendash
  python cms/scripts/core_blocks_v3_and_studio_route_e2e.py
  python cms/scripts/core_blocks_v3_and_studio_route_e2e.py --fallback-fixture
  ```
- **Kiểm tra Showcase Theme thật (`../opendash-themes`):**
  - Chạy thực tế với `aura-dental` (taxonomy `treatment_category`, CPT `treatment`, `core/contact-form`, `core/archive-loop`) và `kuro-studio` (`/studio` + Studio preview) bằng `visual_qa_runner.py` trong `--site` tạm cô lập qua 4 viewports (`1440×900`, `1024×768`, `390×844`, `320×568`).
- **Tầng 2:** Chạy theo đợt release (`python3 cms/scripts/run-tests.py --group all --release`), không gộp vào PR tính năng riêng lẻ.
