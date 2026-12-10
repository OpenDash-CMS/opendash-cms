# Design Spec: Block Field Sets & Core Blocks V4 Restructuring (Wave 3 — Content, Actions, Marketing, Entry, Archive & Ecosystem Sync)

* **Status:** Approved
* **Approved By:** Owner
* **Approval Evidence:** Owner chat approval ("duyệt") on 2026-12-10
* **Date:** 2026-12-10
* **Author:** Orion / Elephant
* **Feature Branch:** `feat/block-field-sets-wave3`
* **Reserved Migrations:** None (`0` SQL migrations; schema remains at `0084`, `468/1,024` `sqlite_schema` objects = `45.7%`)
* **New Dependencies:** None (`0` new Cargo crates or npm packages)
* **Predecessor Specs:** [Wave 1](block-field-sets-wave1.md), [Wave 2](block-field-sets-wave2.md)
* **Related Contracts:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md), [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md), [UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md)
* **Goldfish Review:** [Goldfish Rounds 1–2](reviews/block-field-sets-wave3/goldfish_review_report.md) (`4`-agent swarm: `egm-structural` [`flash`], `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`; `0` Blocker / `0` Major remaining)

---

## 1. Mục tiêu & Phạm vi (Goals & Non-Goals)

### Mục tiêu (Goals)

Đợt 3 (`block-field-sets-wave3`) hoàn tất lộ trình 3 đợt đại cấu trúc hệ thống Core Blocks & Block Field Sets theo [Wave 1](block-field-sets-wave1.md) và [Wave 2](block-field-sets-wave2.md):

1. **Chuẩn hóa 29 Core Blocks còn lại (`#41..#69`):** Chuyển đổi **18 blocks** phù hợp sang sử dụng `core/*` Field Sets (`use_field_set` với `flatten: true`, `defaults`, `omit`, `field_css_vars`, `Tab`), đồng thời chủ động giữ nguyên **11 minimal/domain blocks** ở mức `0` set để không tạo boilerplate thừa. Sau Đợt 3, toàn bộ **69/69 Core Blocks** (`58 NativeRust + 11 CompiledTemplate`; `60` hoạt động khi tắt Commerce) gồm **48** block dùng `use_field_set` và **21** block giữ `0` sets hoàn tất chuẩn V4 trên **20/20 `core/*` Field Sets**.
2. **Đóng các khe hở runtime & token cho Content / Actions / Marketing / Entry / Archive:**
   - Thống nhất helper `heading_typography_classes` dùng chung trong `html_helpers.rs` cho `core/heading`, `core/entry-title` và `core/archive-title`: giữ chính xác quy tắc `"display" => "od-text-display"`, `"xl".."6xl" => "text-{size}"`, `"base" | "md" => "text-base"`, bổ sung `font_family`, `"justify" => "text-justify"` (cả trong `align_text_classes`), `max_lines` (`line-clamp-1..4`), giữ mặc định `"tracking-tight"` cho `entry-title` / `archive-title`, và CSS vars `--od-heading-color` / `--od-et-color` / `--od-at-color`.
   - Chuẩn hóa spacing thống nhất theo ranh giới single-root vs container: các single-root native blocks (`text`, `button`, `countdown` trong `blocks_embed_toc.rs`, `entry-title`, `entry-featured-image`, `archive-title`, `archive-featured-image`, `archive-pagination`) gắn `spacing_classes_or_attr(fields, &node.props, "margin")` **trực tiếp lên thẻ gốc** (tránh tạo `<div>` bọc phá inline `core/button`); còn container loops (`entry-related`, `archive-loop`) dùng `block_spacing_wrappers(state, &node.block_id, &node.props)` + `wrap_margin_if_needed`.
   - `core/banner` giữ `--od-banner-*` CSS vars, dùng dual spacing (`<section>` gốc gắn `data-od-spacing="margin"`, `.od-banner-inner` giữ `data-od-spacing="padding"`), hỗ trợ đầy đủ 8 radius tokens của `box_radius` (gồm `sm => rounded-sm`, `theme => rounded-od-card`, `full => rounded-full`), và kích hoạt `mark_declarative_reveal_js` (`budget.needs_blocks_js = true`).
   - Gắn `data-od-reveal` + `mark_declarative_reveal_js` cho `banner`, `stats`, `testimonial`, `feature-list`, `pricing-card`.
   - Đồng bộ `core/media_frame` (`cover | contain`, 8 `radius` tokens gồm `theme` / `2xl`, `aspect_ratio` thêm `21_9` / `3_4`) cho `entry-featured-image` và `archive-featured-image`.
   - Hoàn thiện `core/entry-related`, `core/archive-loop` và `core/archive-pagination` (kèm placeholder trên Studio Canvas khi ẩn/rỗng và giữ thanh lọc taxonomy khi đang lọc term rỗng).
3. **Bảo toàn 100% tương thích ngược & giới hạn schema:** Giữ props top-level qua `"flatten": true`; nới `max_chars` trong `core_content_sets.rs` để không cắt chuỗi cũ (`512` cho `empty_message`, `prev_label`, `next_label`); chuẩn hóa `legacy_props.{rs,ts}` cho `style -> pagination_mode` và `"base" -> "md"` ở cả dạng scalar lẫn responsive `{desktop, tablet, mobile}` (chỉ cho 3 block heading); sửa preset `core/list` (`minimal_list`).
4. **Đồng bộ toàn bộ hệ sinh thái (`100% Ecosystem Sync`):** Embedded starter (`cms/crates/opendash-server/src/builtin_themes/opendash-starter/`), Example themes (`cms/examples/themes/opendash-starter-theme/`, `cms/examples/themes/opendash-storefront-theme/`), `cms/l10n/{opendash.pot, vi.po}` qua `--l10n-extract`, docs `PRODUCT_REQUIREMENTS.md` (`68 -> 69`), `cms/packages/opendash-theme-kit/`, và căn chỉnh `check_theme_quality.py` / `check_plugin_quality.py` / `studio-blocks-catalog.md` / `opendash-stitch-to-theme`.

### Ngoài phạm vi (Non-Goals)

- **`core/post-comments`:** Không mở mới trong Đợt 3 (chưa có mã nguồn trong `cms/`, đòi hỏi SQL migration + API POST công khai + kiểm duyệt/chống spam). Giữ nguyên kế hoạch tách thành một đặc tả EGM độc lập trong tương lai.
- **11 minimal/domain blocks giữ `0` Field Sets:** `core/html`, `core/badge`, `core/pattern-ref`, `core/entry-meta`, `core/entry-excerpt`, `core/entry-content`, `core/entry-terms`, `core/entry-field`, `core/entry-nav`, `core/archive-description`, `core/search-results`.
- **Thư mục runtime/ví dụ ngoài phạm vi Wave 3:** Không đụng thư mục runtime gitignored `themes/opendash-starter/` (bản cũ `1.2.1`), `cms/examples/themes/sample-theme/`, `cms/examples/themes/theme-js-starter/`, hay fixture lịch sử `starter-1.2.0-blocks.json`.
- **Không SQL migration & không dependency mới:** Schema giữ nguyên tại `0084`, không thêm crate Rust hoặc npm package.

---

## 2. Kiểm kê & Ánh xạ chính xác 29 Core Blocks Đợt 3

### Tổng quan toàn bộ 69 Core Blocks sau Đợt 3

| Đợt | Số block | Dùng `use_field_set` | Giữ `0` sets (minimal/domain) | Trạng thái |
| --- | ---: | ---: | ---: | --- |
| [Wave 1](block-field-sets-wave1.md) (List/Loop & Commerce) | 11 | 11 | 0 | Implemented |
| [Wave 2](block-field-sets-wave2.md) (Layout/Surface, Media, Interactive, Social, Chrome, `core/icon`) | 29 | 19 | 10 | Implemented |
| **Wave 3 (Content, Actions, Marketing, Entry, Archive)** | **29** | **18** | **11** | **Approved** |
| **Tổng cộng toàn hệ thống** | **69** | **48** | **21** | **100% V4 Coverage** |

> Ký hiệu **T/L/S**: `TopData / LeafData / TotalSpecs` theo `cms/crates/opendash-core/src/field_schema/spec/validate_specs.rs` (`TopData <= 32`, `LeafData <= 48`, `TotalSpecs <= 64`).

### Nhóm A — Content, Actions & Marketing (`14` blocks: `11` migrated, `3` kept at `0` sets)

| # | Block | Engine | T/L/S Before → After | Tabs / Sets / Overrides | Ghi chú Renderer, Token & Tương thích |
| --- | --- | --- | --- | --- | --- |
| 1 | `core/heading` | Native | `15/15/15` → `16/16/18` | `Tab(Content)`: `level`, `text`, `link`<br>`Tab(Style)`: `core/typography_style` (`flatten`, `defaults: {size:"2xl", weight:"bold", font_family:"heading"}`, `field_css_vars: {color:"--od-heading-color"}`), `tracking`, `line_height`, `italic`, `uppercase`, `max_width`, `decoration`, `core/box_spacing` (`flatten`, `omit:["padding"]`) | Không có `tone`; bổ sung `"justify"`, `max_lines` (`line-clamp-1..4`), `font_family`, giữ `margin` trực tiếp trên `<{level}>` (không wrap thêm) |
| 2 | `core/text` | Native | `6/6/6` → `7/7/9` | `Tab(Content)`: `content`<br>`Tab(Style)`: `font_size`, `align`, `tone`, `color`, `max_width`, `core/box_spacing` (`flatten`, `omit:["padding"]`) | `blocks_leaf_content.rs::render_text` gắn `margin` trực tiếp lên root element |
| 3 | `core/html` | Native | `1/1/1` → `1/1/1` | `0` sets (`html` giữ phẳng) | Minimal raw HTML block |
| 4 | `core/button` | Native | `12/12/12` → `13/13/15` | `Tab(Content)`: `link_source`, `cta`, `option_key`, `option_label`, `open_in_new_tab`<br>`Tab(Style)`: `core/cta_button` (`flatten`, `omit:["link"]`), `full_width`, `align`, `core/box_spacing` (`flatten`, `omit:["padding"]`) | Giữ `link_source`/`cta` cho `checks.rs`, `parser.rs`, `agent_ops.rs`, `extract_blocks.rs`, `builder_refs.rs`; gắn `margin` lên `.od-btn-wrap` khi wrapped hoặc lên `<a>` khi inline (không tạo `<div>` quanh inline button) |
| 5 | `core/badge` | Native | `6/6/6` → `6/6/6` | `0` sets (`text`, `variant`, `tone`, `size`, `icon`, `link`) | Micro inline pill |
| 6 | `core/banner` | Template (`render.html`) | `14/14/16` → `17/17/19` | `Tab(Background)`: `core/background_media` (`flatten`, `omit:["bg_video"]`, `field_css_vars: {bg_color:"--od-banner-bg-color", bg_image:"--od-banner-bg", bg_overlay:"--od-banner-overlay", bg_focal_x:"--od-banner-fx", bg_focal_y:"--od-banner-fy"}`)<br>`Tab(Layout)`: `min_height`, `tone`, `content_layout`, `v_align`, `h_align`, `radius` (`theme\|none\|sm\|md\|lg\|xl\|2xl\|full`, def `2xl`), `core/motion_reveal` (`flatten`), `core/box_spacing` (`flatten`, `defaults:{padding:{top:48,right:24,bottom:48,left:24}}`) | Khớp `--od-banner-bg:url(...)` & `--od-banner-fx/fy` cho `m6_s05_tests/suite_02.rs`; dual spacing (`<section>` dùng `data-od-spacing="margin"`, `.od-banner-inner` giữ `data-od-spacing="padding"`); hỗ trợ `sm`/`theme`/`full`; thêm `data-od-reveal` |
| 7 | `core/stats` | Template (`render.html`) | `5/9/5` → `7/11/9` | `Tab(Content)`: `items`<br>`Tab(Style)`: `columns`, `variant`, `align`, `core/motion_reveal` (`flatten`), `core/box_spacing` (`flatten`, `omit:["margin"]`) | Giữ `padding` từ `box_spacing`; thêm `data-od-reveal` + `mark_declarative_reveal_js` |
| 8 | `core/testimonial` | Template (`render.html`) | `8/8/8` → `10/10/12` | `Tab(Content)`: `quote`, `author_name`, `author_role`, `company`, `avatar`, `rating`<br>`Tab(Style)`: `variant`, `core/motion_reveal` (`flatten`), `core/box_spacing` (`flatten`, `omit:["margin"]`, `defaults:{padding:{top:24,right:24,bottom:24,left:24}}`) | Giữ `padding` & `.od-block-testimonial:only-child`; thêm `data-od-reveal` + `mark_declarative_reveal_js` |
| 9 | `core/logo-strip` | Template (`render.html`) | `8/10/8` → `8/10/10` | `Tab(Content)`: `eyebrow`, `items`<br>`Tab(Style)`: `layout`, `speed`, `columns`, `grayscale`, `logo_height`, `core/box_spacing` (`flatten`, `omit:["margin"]`) | `logo-strip/render.html` đã sẵn `data-od-spacing="padding"` |
| 10 | `core/feature-list` | Template (`render.html`) | `5/7/5` → `7/9/9` | `Tab(Content)`: `items`, `icon_default`<br>`Tab(Style)`: `columns`, `variant`, `core/motion_reveal` (`flatten`), `core/box_spacing` (`flatten`, `omit:["margin"]`) | Thêm `data-od-reveal` + `mark_declarative_reveal_js` |
| 11 | `core/pricing-card` | Template (`render.html`) | `11/12/11` → `13/14/15` | `Tab(Content)`: `name`, `badge`, `price`, `period`, `description`, `features`, `cta`<br>`Tab(Style)`: `cta_variant`, `featured`, `tone`, `core/motion_reveal` (`flatten`), `core/box_spacing` (`flatten`, `omit:["margin"]`, `defaults:{padding:{top:28,right:24,bottom:28,left:24}}`) | Giữ `.od-block-pricing-card:only-child` & `padding`; thêm `data-od-reveal` + `mark_declarative_reveal_js` |
| 12 | `core/spec-list` | Template (`render.html`) | `8/12/8` → `8/12/10` | `Tab(Content)`: `heading`, `items`, `col_label`, `col_meta`, `col_value`<br>`Tab(Style)`: `variant`, `columns`, `core/box_spacing` (`flatten`, `omit:["margin"]`) | `spec-list/render.html` đã sẵn `data-od-spacing="padding"` |
| 13 | `core/countdown` | Native | `10/10/10` → `10/10/12` | `Tab(Content)`: `target_datetime`, `label`, `expired_text`, `days_label`, `hours_label`, `minutes_label`, `seconds_label`<br>`Tab(Style)`: `variant`, `align`, `core/box_spacing` (`flatten`, `omit:["padding"]`) | `blocks_embed_toc.rs::render_countdown` đã có `margin` trên `<div data-od-countdown>` (bổ sung luôn lên placeholder preview rỗng ở `L233`) |
| 14 | `core/pattern-ref` | Native | `1/1/1` → `1/1/1` | `0` sets (`pattern_id`) | Minimal synced-pattern pointer |

### Nhóm B — Single Entry (`9` blocks: `3` migrated, `6` kept at `0` sets)

| # | Block | Engine | T/L/S Before → After | Tabs / Sets / Overrides | Ghi chú Renderer, Token & Tương thích |
| --- | --- | --- | --- | --- | --- |
| 15 | `core/entry-title` | Native | `6/6/6` → `9/9/9` | `tag`, `link_to_entry`, `core/typography_style` (`flatten`, `defaults: {size:"3xl", weight:"bold", font_family:"heading"}`, `field_css_vars: {color:"--od-et-color"}`), `core/box_spacing` (`flatten`, `omit:["padding"]`) | `blocks_entry.rs`: dùng `heading_typography_classes` (giữ `tracking-tight`), thêm `font_family`, `"justify"`, `--od-et-color`, `margin`; sửa `list/block.json:114` `"base"` → `"md"` |
| 16 | `core/entry-featured-image` | Native | `5/5/5` → `6/6/6` | `core/media_frame` (`flatten`, `defaults: {aspect_ratio:"16_9", object_fit:"cover", radius:"lg"}`), `link_to_entry`, `hide_if_empty`, `core/box_spacing` (`flatten`, `omit:["padding"]`) | `object_fit` chuẩn `core/media_frame` (`cover\|contain`); thêm `21_9`/`3_4` & `theme`/`2xl`; gắn `margin` trực tiếp lên root `<figure>` |
| 17 | `core/entry-meta` | Native | `5/5/5` → `5/5/5` | `0` sets (`items`, `date_format`, `separator`, `show_icons`, `align`) | Metadata chuyên biệt |
| 18 | `core/entry-excerpt` | Native | `6/6/6` → `6/6/6` | `0` sets (`font_size`, `align`, `color`, `max_chars`, `max_lines`, `hide_if_empty`) | Giữ `font_size: "base"` |
| 19 | `core/entry-content` | Native | `2/2/2` → `2/2/2` | `0` sets (`prose_style`, `fallback_to_fields`) | Nội dung chính |
| 20 | `core/entry-terms` | Native | `8/8/8` → `8/8/8` | `0` sets (`taxonomy_key`, `style`, `prefix_label`, `max_items`, `link_to_term`, `align`, `hide_if_empty`, `primary_only`) | Taxonomy chips |
| 21 | `core/entry-field` | Native | `10/10/10` → `10/10/10` | `0` sets (`field_key`, `label_mode`, `custom_label`, `display_format`, `badge_tone`, `badge_tone_map`, `prefix`, `suffix`, `fallback`, `hide_if_empty`) | Custom field binding |
| 22 | `core/entry-nav` | Native | `5/5/5` → `5/5/5` | `0` sets (`same_taxonomy`, `show_thumbnail`, `prev_label`, `next_label`, `style`) | Prev/Next post links |
| 23 | `core/entry-related` | Native | `5/5/5` → `7/7/7` | `heading`, `limit`, `core/grid_layout` (`flatten`, `defaults: {columns:4, gap:24}`, `field_css_vars: {gap:"--od-rel-gap"}`), `core/empty_fallback` (`flatten`, `defaults: {hide_if_empty:true}`), `core/box_spacing` (`flatten`, `omit:["padding"]`) | `loop_engine.rs`: hỗ trợ `1..=6` cols, `--od-rel-gap`, xử lý rỗng (`hide_if_empty`), bọc `margin` qua `block_spacing_wrappers` |

### Nhóm C — Archive & Search (`6` blocks: `4` migrated, `2` kept at `0` sets)

| # | Block | Engine | T/L/S Before → After | Tabs / Sets / Overrides | Ghi chú Renderer, Token & Tương thích |
| --- | --- | --- | --- | --- | --- |
| 24 | `core/archive-title` | Native | `6/6/6` → `10/10/10` | `tag`, `show_prefix`, `show_total_count`, `core/typography_style` (`flatten`, `defaults: {size:"3xl", weight:"bold", font_family:"heading"}`, `field_css_vars: {color:"--od-at-color"}`), `core/box_spacing` (`flatten`, `omit:["padding"]`) | `blocks_archive.rs`: dùng `heading_typography_classes` (giữ `tracking-tight`), thêm `font_family`, `"justify"`, `max_lines`, `--od-at-color`, `margin` |
| 25 | `core/archive-description` | Native | `4/4/4` → `4/4/4` | `0` sets (`font_size`, `align`, `color`, `hide_if_empty`) | Giữ `font_size: "base"` |
| 26 | `core/archive-featured-image` | Native | `4/4/4` → `5/5/5` | `core/media_frame` (`flatten`, `defaults: {aspect_ratio:"16_9", object_fit:"cover", radius:"lg"}`), `hide_if_empty`, `core/box_spacing` (`flatten`, `omit:["padding"]`) | `object_fit` (`cover\|contain`), `21_9`/`3_4`, `theme`/`2xl`, gắn `margin` trực tiếp lên `<figure>` |
| 27 | `core/archive-loop` | Native | `8/8/8` → `11/11/17` | `Tab(Content)`: `core/taxonomy_filter_bar` (`flatten`, `label:"Taxonomy Filter Bar"`), `core/empty_fallback` (`flatten`, `defaults: {hide_if_empty:false}`)<br>`Tab(Style)`: `core/grid_layout` (`flatten`, `defaults: {columns:3, gap:24}`, `field_css_vars: {columns:"--od-loop-cols", gap:"--od-loop-gap"}`), `core/box_spacing` (`flatten`, `label:"Spacing"`) | Bắt buộc `"flatten": true` cho `core/taxonomy_filter_bar` (`surface_inspection.rs:141-167`); xử lý `hide_if_empty` (giữ `nav_html` khi đang bật filter), `padding` trên `.od-archive-loop`, `margin` bọc ngoài |
| 28 | `core/archive-pagination` | Native | `5/5/5` → `6/6/6` | `core/pagination_controls` (`flatten`), `core/box_spacing` (`flatten`, `omit:["padding"]`) | Đọc `pagination_mode.or_else(style)`; `"none"` trả preview placeholder / `None`; bọc `margin` ở cả `plain` & `outlined`; `legacy_props` chuẩn hóa `style -> pagination_mode` |
| 29 | `core/search-results` | Native | `5/5/5` → `5/5/5` | `0` sets (`show_facets`, `show_excerpt`, `empty_message`, `empty_message_source`, `pagination_style`) | Khóa tìm kiếm & facet chuyên biệt |

---

## 3. Kiến trúc Lõi, Contract & Tương thích Ngược

### 3.1 Bảo toàn trần `max_chars` tương thích ngược trong `core_content_sets.rs`

Hiện tại `archive-loop/block.json#L331-L335` (`empty_message`) và `archive-pagination/block.json#L38-L48` (`prev_label`, `next_label`) không khai báo `max_chars` — tức đang dùng trần mặc định `DEFAULT_TEXT_MAX_CHARS = 512` (`limits.rs#L11`). Để không có bất kỳ document cũ nào bị từ chối khi lưu lại:

- **`core/taxonomy_filter_bar` (`core_content_sets.rs:387-401`):**
  - `filter_all_label.max_chars`: `Some(48)` → `Some(60)`
  - `filter_all_url.max_chars`: `Some(160)` → `Some(200)`
- **`core/pagination_controls` (`core_content_sets.rs:436-443`):**
  - `prev_label.max_chars`: `Some(48)` → `Some(512)`
  - `next_label.max_chars`: `Some(48)` → `Some(512)`
- **`core/empty_fallback` (`core_content_sets.rs:474-478`):**
  - `empty_message.max_chars`: `Some(200)` → `Some(512)`

Mọi điều chỉnh đều chỉ nới trần (strict superset); cập nhật `field_sets/tests.rs` tương ứng. Không có block Đợt 3 nào đưa thêm trường bị cấm bởi `BlockSchema::is_loop_schema_compatible` (`opendash-core/src/block_schema/mod.rs:120-165`).

### 3.2 Thống nhất Typography & Media Frame Helpers

1. **Shared Heading Typography Helper (`cms/crates/opendash-engine/src/page/html_helpers.rs`):**
   - Bổ sung hàm dùng chung (nhận cả props responsive `{desktop, tablet, mobile}` lẫn scalar):
     ```rust
     pub(super) fn heading_typography_classes(
         props: &BTreeMap<String, Value>,
         default_size: &str,
         always_emit_align: bool,
     ) -> (Vec<String>, bool) // returns (tailwind_classes, is_desktop_center)
     ```
   - Ánh xạ chính xác size:
     - `"xs" => "text-xs"`, `"sm" => "text-sm"`, `"base" | "md" => "text-base"`, `"lg" => "text-lg"`, `"xl" => "text-xl"`, `"2xl" => "text-2xl"`, `"3xl" => "text-3xl"`, `"4xl" => "text-4xl"`, `"5xl" => "text-5xl"`, `"6xl" => "text-6xl"`, `"display" => "od-text-display"`.
     - Với `tablet`/`mobile`, giữ guard `class_name != "od-text-display"` để không sinh prefix invalid `md:od-text-display` (`@layer components`).
   - Ánh xạ `weight` (`normal|medium|semibold|bold|extrabold`), `font_family` (`heading => font-od-heading`, `body => font-od-body`, `mono => font-od-mono`), `align` (`left|center|right|justify => text-{align}`; bỏ qua khi `!always_emit_align && !props.contains_key("align")`), và `max_lines` (`"1".."4"` -> `line-clamp-{n}` qua `clamp_max_lines_class`).
   - Cập nhật đồng bộ `blocks_chrome.rs::align_text_classes` thêm nhánh `"justify" => "text-justify"`.
   - Caller wiring:
     - `blocks_leaf_content.rs::render_heading`: `heading_typography_classes(&node.props, "2xl", false)`, giữ `mx-auto` khi `is_desktop_center && max_width != "none"`, giữ `tracking`, `line_height`, `italic`, `uppercase`, `decoration`, `--od-heading-color`.
     - `blocks_entry.rs::render_entry_title`: `heading_typography_classes(&node.props, "3xl", true)` + giữ mặc định `"tracking-tight"` + `--od-et-color`.
     - `blocks_archive.rs::render_archive_title`: `heading_typography_classes(&node.props, "3xl", true)` + giữ mặc định `"tracking-tight"` + `--od-at-color`.
2. **Media Frame Tokens (`blocks_entry.rs:27-47` & `blocks_archive.rs`):**
   - `aspect_ratio_class`: bổ sung `"21_9" => "aspect-[21/9]"`, `"3_4" => "aspect-[3/4]"` (đủ toàn bộ option `core/media_frame`).
   - `radius_class`: bổ sung `"theme" => "rounded-od-card"`, `"2xl" => "rounded-2xl"` (đủ **8** options của `box_radius`: `theme, none, sm, md, lg, xl, 2xl, full`).
   - `object_fit`: giữ chuẩn `core/media_frame` (**`cover` | `contain`** → `"object-cover"` | `"object-contain"`).

### 3.3 Spacing Strategy, Declarative Reveal JS & `core/banner` DOM

1. **Single-Root Native Blocks vs Loop Container Blocks:**
   - **Single-root native blocks (`text`, `button`, `countdown`, `entry-title`, `entry-featured-image`, `archive-title`, `archive-featured-image`, `archive-pagination`; giữ nguyên `heading` đã có sẵn `margin` trực tiếp):**
     - Đổi chữ ký truyền `fields: &[FieldSpec]`: `render_text`, `render_button`, `render_entry_block_with_context` (cập nhật **cả 2 caller** `blocks_runtime.rs:58` và `loop_engine.rs:159`), `render_archive_block` (`blocks_runtime.rs:79`).
     - Gọi `spacing_classes_or_attr(fields, &node.props, "margin")` **trực tiếp lên root element**:
       - `core/text` (`blocks_leaf_content.rs`), `entry-title`, `entry-featured-image`, `archive-title`, `archive-featured-image`: gắn lên `<div class="od-rich-text ...">`/`<h*>`/`<figure>`.
       - `core/button` (`blocks_leaf_actions.rs:186-214`): gắn `margin` lên `.od-btn-wrap` khi wrapped (`align != "inline"`) hoặc **trực tiếp lên `<a>` khi inline** (`align == "inline"`), tuyệt đối không dùng `wrap_margin_if_needed` (tránh biến nút inline thành block `<div>`).
       - `core/archive-pagination` (`blocks_archive.rs:269-289`): gắn `margin` lên `<nav>` trong **cả 2 nhánh** `appearance == "plain"` và `outlined`.
       - `core/countdown` (`blocks_embed_toc.rs:218-307`): đã nhận `fields` và gắn `margin` lên `<div data-od-countdown>`; bổ sung thêm vào preview placeholder rỗng tại `L233`.
   - **Loop Container Blocks (`core/entry-related`, `core/archive-loop`):**
     - Dùng `block_spacing_wrappers(state, &node.block_id, &node.props)` (**lưu ý truyền `&node.block_id`**, không phải `&node.id`) + `wrap_margin_if_needed`.
2. **Entry & Archive Empty States (`is_preview` + public):**
   - **`core/archive-pagination` (`blocks_archive.rs:233-289`):** Đọc `let mode = node.props.get("pagination_mode").and_then(Value::as_str).or_else(|| node.props.get("style").and_then(Value::as_str)).unwrap_or("numbers");` **trước** check `pag.total_pages > 1`. Nếu `mode == "none"`: trả `preview_empty_placeholder("Archive Pagination (Hidden)", is_preview)` (`Some(...)` ở preview để không biến mất khỏi Studio Canvas, `None` ở public).
   - **`core/entry-related` (`loop_engine.rs:436-473`):** Hỗ trợ `columns` `1..=6` + `--od-rel-gap`. Khi `capped.is_empty()`:
     - Nếu `hide_if_empty == true`: trả `preview_empty_placeholder("Related Entries", is_preview)` (bọc `margin` nếu có ở preview, `None` ở public).
     - Nếu `hide_if_empty == false`: render `<section class="od-entry-related space-y-4"><h2>...</h2><p class="od-related-empty text-sm text-od-muted">{msg}</p></section>` wrapped với `margin`, trong đó `{msg}` lấy `empty_message` nếu khác rỗng và fallback sang `l10n.empty_content`.
   - **`core/archive-loop` (`blocks_archive_filters.rs:123-181`):** Gắn `padding` (từ `block_spacing_wrappers`) lên container `.od-archive-loop` (hoặc khung empty state khi `hide_if_empty == false`); khi `capped.is_empty()` và `hide_if_empty == true`, **vẫn giữ `nav_html` nếu `show_taxonomy_filter == true`** (để người dùng đang lọc term rỗng vẫn bấm được `"All"`), còn khi không có filter bar thì trả `preview_empty_placeholder("Archive Loop", is_preview)` ở preview / `None` ở public; bọc outer `margin` bằng `wrap_margin_if_needed` (bọc ngoài cả `<div class="od-archive-loop-wrap">` nếu có filter bar).
3. **`core/banner` (`builtin_blocks/banner/render.html` + `blocks_layout_surface.rs`):**
   - Mapping `radius` trong `banner/render.html:4`: thêm `'sm' => 'rounded-sm'`, `'theme' => 'rounded-od-card'`, `'full' => 'rounded-full'` (đủ 8 giá trị của `box_radius`).
   - Dual spacing: giữ `{{ padding.classes }}" data-od-spacing="padding"` trên `.od-banner-inner` và thêm `{{ margin.classes }}" data-od-spacing="margin"` lên `<section>` gốc (theo pattern `opendash-template-sec/src/template_sec/tests/composition_tests/suite_03.rs#L306` và giữ `m6_s05_tests/suite_02.rs#L180-L186` `--od-banner-bg` / `--od-banner-fx/fy`).
   - Reveal HTML & JS (`card/render.html:12` pattern): gắn `data-od-reveal="{{ reveal }}"` + `{% if reveal_delay and reveal_delay != "0" %} data-od-reveal-delay="{{ reveal_delay }}"{% endif %}` khi `reveal in ["fade_up", "fade_in", "zoom_in"]` trên `<section>`/`<ul>`/`<figure>`/`<article>` của `banner`, `stats`, `testimonial`, `feature-list`, `pricing-card`. Trong `blocks_layout_surface.rs::mark_declarative_reveal_js` (gọi bởi `declarative_renderer.rs:96` & `loop_declarative.rs:131`), mở rộng match thêm 5 block trên khi `!is_preview` để bật `budget.needs_blocks_js = true` (`RenderBudget::needs_blocks_js`). (`logo-strip/render.html` và `spec-list/render.html` đã sẵn `data-od-spacing="padding"` và không dùng `motion_reveal` → không cần sửa.)

### 3.4 Legacy Normalizer (`legacy_props.rs` ↔ `legacy_props.ts`) & `list/block.json`

1. **`core/list` (`cms/crates/opendash-server/src/builtin_blocks/list/block.json:114`):** Đổi `"size": { "desktop": "base" }` → `{ "desktop": "md" }` trong preset `minimal_list`.
2. **Rule `"base" -> "md"` trên `size` (Rust `legacy_props.rs` + TS `legacy_props.ts`):**
   - **Chỉ áp dụng** cho `core/heading`, `core/entry-title`, `core/archive-title` (tuyệt đối không đụng `font_size: "base"` của `core/text`, `entry-excerpt`, `archive-description`).
   - Xử lý **cả 2 hình thái giá trị**: chuỗi đơn `"base" => "md"` **VÀ** object responsive `{"desktop": "base", "tablet": "base", "mobile": "base"}` → `"md"` cho từng key breakpoint có giá trị `"base"` (idempotent 100%, qua được `validate.rs:308-314` cho `list/block.json:114` và mọi site cũ).
3. **Rule `style -> pagination_mode` trên `core/archive-pagination` (Rust & TS):**
   - Khi schema có field `"pagination_mode"`: nếu node có `"style"` và chưa có `"pagination_mode"`, gán `pagination_mode = style`; **luôn xóa `"style"`** kể cả khi `"pagination_mode"` đã tồn tại song song.
4. **Tương thích draft cũ `core/button` (`icon_pos` với `icon == ""`):**
   - Trong `S01`, viết unit test xác nhận draft cũ có `icon: ""` và `icon_pos: "left"` (vốn có `conditions: icon not_empty` trong `core/cta_button`) vẫn hợp lệ khi save/validate (nếu validator nào từ chối field ẩn do condition thì điều chỉnh hoặc bỏ qua field ẩn).

---

## 4. Đồng bộ Toàn bộ Hệ sinh thái (`Themes`, `L10n`, `Skills`, `Theme Kit`, `PRD`)

1. **Embedded & Example Themes:**
   - **`cms/crates/opendash-server/src/builtin_themes/opendash-starter/`:**
     - `theme.json:135`: đổi `"value": "59"` → `"69"` (giữ nguyên `"version": "2.0.0"` theo `starter_theme.rs:144,174`).
     - `theme.json`, `index.html`, `archive.html`, `archive-post.html`, `taxonomy.html`: đổi `"surface_style": "bordered"` → `"surface": "bordered"` (di sản Wave 2 trên `core/loop-item`) và `"style": "numbers"` → `"pagination_mode": "numbers"` trên `core/archive-pagination`.
   - **`cms/examples/themes/opendash-starter-theme/`:**
     - Cập nhật `index.html`, `archive.html`, `archive-post.html`, `taxonomy.html`, `template-part/article-related.html` (`surface_style` → `surface`, `style` → `pagination_mode`; giữ nguyên `"version": "1.2.0"` của theme ví dụ này).
   - **`cms/examples/themes/opendash-storefront-theme/`:**
     - Đổi `"style": "numbers"` → `"pagination_mode": "numbers"` trong `archive.html:35` và `taxonomy.html:35` (và `surface_style` → `surface` nếu còn). Không tự thêm `block_field_sets` thừa vào `theme.json` (`"Featured Drop"`, `"Eyebrow"`, `"Heading"` thuộc về `blocks/featured-drop/block.json` và giữ nguyên nguyên vẹn trong `opendash-storefront.pot`).
2. **Localization (`cms/l10n/`):**
   - Chạy binary CLI trích chuỗi chuẩn (thay cho `i18n-inventory.mjs` vốn chỉ audit):
     `cargo run --manifest-path cms/Cargo.toml -p opendash-server --bin opendash -- --l10n-extract cms --out cms/l10n/opendash.pot --domain opendash`
   - Dịch 100% các chuỗi/Tab mới vào `cms/l10n/vi.po` và chạy `node cms/scripts/check-i18n.mjs --strict`.
3. **Validator & Skills (`opendash-theme-authoring`, `opendash-plugin-authoring`, `opendash-stitch-to-theme`):**
   - **`.agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py`:**
     - Kế thừa luồng đọc `blocks/<slug>/block.json` (`check_plugin_quality.py:1295-1333`), nâng cấp kiểm duyệt `fields` bên trong từng block schema.
     - Hỗ trợ đệ quy `fields` (`group`, `repeater`, `use_field_set`), chỉ chấp nhận **`owner == "core"`** (`20` sets, vì `theme/package_blocks.rs:266` truyền `extra_sets = None` cho plugin), kiểm đủ **11** key hợp lệ của `BlockFieldSetDirective` (`use_field_set`, `flatten`, `key`, `label`, `open_by_default`, `pick`, `omit`, `defaults`, `conditions`, `field_conditions`, `field_css_vars`), ràng buộc `directive_rules.rs` (`flatten: true` cấm `key`; `flatten: false` cấm `field_css_vars`/`field_conditions`/`open_by_default` và set chứa `responsive`/`css_var`; `flatten: true + label` cấm trong `repeater`), cấm prefix `od_fs_*`, và **kích hoạt kiểm `is_loop_schema_compatible`** (`DISALLOWED_LOOP_FIELD_TYPES` + expanded `core/*` theo `pick`/`omit`) + thêm test vào `--self-test`.
   - **`.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py`:**
     - Bỏ `DISALLOWED_LOOP_FIELD_SETS` cứng nhắc (`core/rich_prose`, `core/background_media`, `core/cta_button`); thay bằng mô hình thuộc tính field thực tế của 20 `core/*` sets theo `pick`/`omit` khớp `BlockSchema::is_loop_schema_compatible` (`opendash-core/src/block_schema/mod.rs:133-155`), đồng thời sửa lỗi tại `L675-678` (lọc `t_decl["fields"]` của `theme_sets` theo `pick`/`omit` + visited-set chống cycle), xét `supports_children && render == "native"`, kiểm ràng buộc `flatten: false` (`responsive`/`css_var`) + mở rộng `--self-test`.
   - **`.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md` & `sync_contract_check.py`:**
     - Sửa 2 tên set không tồn tại `core/heading_lockup` / `core/rich_prose` → `core/section_header` / `core/typography_style`, sửa `surface_style` / `entry_ids`, số lượng `22` vs `25`, và đồng bộ bảng props của 29 block Wave 3 + đủ 20 `core/*` sets; thêm kiểm tra đồng bộ số lượng `core/*` sets (`20`) & `core-blocks` (`69`) trong `sync_contract_check.py` (+ `--self-test`).
   - **`.agents/skills/opendash-stitch-to-theme/{SKILL.md, references/ia-mapping-matrix.md}`:** Cập nhật mapping sang V4 props mới (`pagination_mode`, `entry-related` `grid_layout`+`empty_fallback`, `banner` `background_media`+`motion_reveal`, `archive-loop` `taxonomy_filter_bar`+`empty_fallback`, `69` Core Blocks / `20` sets). *(Bỏ qua `opendash-theme-qa/SKILL.md` vì không chứa số/prop cũ.)*
   - **`cms/packages/opendash-theme-kit/{README.md, rules/AGENTS.md}` & `docs/product/PRODUCT_REQUIREMENTS.md`:** Bổ sung checklist ngắn gọn `use_field_set` & 20 `core/*` sets vào `opendash-theme-kit`, cập nhật `PRODUCT_REQUIREMENTS.md` `68 -> 69` Core Blocks.
   - **E2E Script riêng cho Wave 3:** Tạo `cms/scripts/block_field_sets_wave3_e2e.py` (tách khỏi `wave1_e2e.py`/`wave2_e2e.py`).

---

## 5. Ma trận Rủi ro & Biện pháp Giảm thiểu

| Rủi ro | Mức độ | Biện pháp giảm thiểu |
| --- | --- | --- |
| Áp dụng sai `.od-text-display` cho `xl..4xl` hoặc mất `"tracking-tight"` | Cao | Khóa rule chỉ `"display" => "od-text-display"`, `xl..6xl` → `text-{size}`, test HTML output trên `heading`, `entry-title`, `archive-title` |
| Inline `core/button` bị bọc `<div>` hoặc double-margin trên `heading`/`countdown` | Cao | Áp dụng `spacing_classes_or_attr(..., "margin")` trên `<a ...>` khi inline, `.od-btn-wrap` khi wrapped, không `wrap_margin_if_needed` trên single-root blocks |
| `surface_inspection.rs` không quét được `archive-loop` hoặc user kẹt khi lọc term rỗng | Cao | Bắt buộc `"flatten": true` trên `core/taxonomy_filter_bar`; giữ `nav_html` khi `hide_if_empty == true && show_taxonomy_filter == true` |
| `blocks_entry.rs` (`492/600`) hoặc `loop_engine.rs` (`490/600`) vượt trần LOC `600` | Trung bình | Rút `heading_typography_classes` sang `html_helpers.rs` (`97/600`), giữ patch `blocks_entry.rs`/`loop_engine.rs` gọn (`< 540` LOC), kiểm `check-tier1-fast.py` |
| Responsive `{"desktop": "base"}` trong `list/block.json:114` hoặc site cũ fail validation | Trung bình | `legacy_props.{rs,ts}` chuẩn hóa cả scalar lẫn responsive object cho `size` của 3 block heading + fix preset `list/block.json:114` |
| Validator theme/plugin bị recursion hoặc lệch rule với Rust `expand.rs` | Trung bình | Thêm cycle guard & `pick`/`omit` filter ở `check_theme_quality.py` và `core/*` + `is_loop_schema_compatible` + `--self-test` cho `check_plugin_quality.py` |

---

## Detailed Implementation Plan

### Slice S01: Core Field Set Caps, `legacy_props` & Content/Actions/Marketing Schemas (14 Blocks)
- **Dependencies:** None (nền tảng cho S02–S05).
- **File Ownership:**
  - `cms/crates/opendash-core/src/block_schema/field_sets/core_content_sets.rs`
  - `cms/crates/opendash-core/src/block_schema/field_sets/tests.rs`
  - `cms/crates/opendash-core/src/block_schema/legacy_props.rs`
  - `cms/admin/src/builder/document/legacy_props.ts`
  - `cms/admin/scripts/test-builder-legacy-props.mjs`
  - `cms/crates/opendash-server/src/builtin_blocks/heading/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/text/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/button/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/banner/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/stats/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/testimonial/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/logo-strip/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/feature-list/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/pricing-card/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/spec-list/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/countdown/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/list/block.json`
- **Acceptance Criteria:**
  - [ ] Nâng `max_chars` trong `core_content_sets.rs`: `filter_all_label` (`60`), `filter_all_url` (`200`), `empty_message` (`512`), `prev_label` (`512`), `next_label` (`512`); cập nhật `field_sets/tests.rs`.
  - [ ] Chuyển đổi 11 block Content/Actions/Marketing đúng Bảng Nhóm A (không thêm `tone` vào `core/heading`, giữ `core/cta_button` `omit: ["link"]` cho `core/button`); giữ `core/html`, `core/badge`, `core/pattern-ref` ở `0` sets.
  - [ ] Cập nhật `list/block.json:114` (`"base"` → `"md"`); đồng bộ `legacy_props.{rs,ts}` + unit test cho `"base" -> "md"` (scalar + `{desktop, tablet, mobile}` trên 3 heading blocks), `style -> pagination_mode` (luôn xóa `"style"`), và xác nhận draft `core/button` với `icon: ""` + `icon_pos: "left"` không fail validate.
  - [ ] Toàn bộ schema qua được `validate_specs.rs` (`TopData <= 32`, `LeafData <= 48`, `TotalSpecs <= 64`).
- **Rollback:** `git checkout` các `block.json`, `core_content_sets.rs`, `legacy_props.{rs,ts}` trong S01.

### Slice S02: Entry & Archive Block Schemas (15 Blocks: `3` Entry + `4` Archive Migrated, `8` Kept)
- **Dependencies:** `S01`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/entry-title/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/entry-featured-image/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/entry-related/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/archive-title/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/archive-featured-image/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/archive-loop/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/archive-pagination/block.json`
  - `cms/crates/opendash-engine/src/storage/page/tests/s02_block_registry_tests.rs`
- **Acceptance Criteria:**
  - [ ] Chuyển đổi 7 block Entry/Archive đúng Bảng Nhóm B & C (`entry-featured-image` & `archive-featured-image` dùng chuẩn `cover|contain` của `core/media_frame`).
  - [ ] `core/archive-loop` giữ `"flatten": true` cho `core/taxonomy_filter_bar` để `surface_inspection.rs` đọc được top-level props; nhóm UI bằng `"label"`.
  - [ ] Giữ 8 minimal/domain blocks còn lại ở `0` sets; mở rộng `embedded_core_blocks_count_and_declarative_templates_are_valid` trong `s02_block_registry_tests.rs` khẳng định đủ `69` Core Blocks (`48` dùng `use_field_set` + `21` giữ `0` sets) hợp lệ với `validate_specs.rs` và `is_loop_schema_compatible`.
- **Rollback:** `git checkout` 7 `block.json` & `s02_block_registry_tests.rs` của S02.

### Slice S03: Content/Marketing Renderers, Declarative Reveal Templates & Shared Helpers
- **Dependencies:** `S01`, `S02`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/page/html_helpers.rs`
  - `cms/crates/opendash-engine/src/page/blocks_chrome.rs`
  - `cms/crates/opendash-engine/src/page/blocks_leaf.rs`
  - `cms/crates/opendash-engine/src/page/blocks_leaf_content.rs`
  - `cms/crates/opendash-engine/src/page/blocks_leaf_actions.rs`
  - `cms/crates/opendash-engine/src/page/blocks_embed_toc.rs`
  - `cms/crates/opendash-engine/src/page/blocks_layout_surface.rs`
  - `cms/crates/opendash-server/src/builtin_blocks/banner/render.html`
  - `cms/crates/opendash-server/src/builtin_blocks/stats/render.html`
  - `cms/crates/opendash-server/src/builtin_blocks/testimonial/render.html`
  - `cms/crates/opendash-server/src/builtin_blocks/feature-list/render.html`
  - `cms/crates/opendash-server/src/builtin_blocks/pricing-card/render.html`
- **Acceptance Criteria:**
  - [ ] `html_helpers.rs::heading_typography_classes` xử lý `"display" => "od-text-display"`, `"xl".."6xl" => "text-{size}"`, `"base" | "md" => "text-base"`, `weight`, `font_family`, `"justify" => "text-justify"` (kể cả `blocks_chrome::align_text_classes`), `max_lines`; nối vào `render_heading` (giữ `margin` trực tiếp trên `<{level}>`, không double-wrap).
  - [ ] `render_text` và `render_button` nhận `fields` và gắn `spacing_classes_or_attr(fields, &node.props, "margin")` trên `<div class="od-rich-text ...">`/`.od-btn-wrap`/`<a>` (không bọc `<div>` quanh inline button); `blocks_embed_toc.rs::render_countdown` giữ `margin` trực tiếp kể cả preview stub `L233`.
  - [ ] `banner/render.html` hỗ trợ đủ `sm => rounded-sm`, `theme => rounded-od-card`, `full => rounded-full`, giữ `--od-banner-*` & `.od-banner-inner` (`data-od-spacing="padding"`), chuyển `<section>` gốc sang `data-od-spacing="margin"`.
  - [ ] `banner`, `stats`, `testimonial`, `feature-list`, `pricing-card` gắn `data-od-reveal` / `data-od-reveal-delay` theo mẫu `card/render.html:12` và bật `budget.needs_blocks_js = true` trong `mark_declarative_reveal_js` khi `!is_preview`.
- **Rollback:** `git checkout` các file Rust & 5 `render.html` của S03.

### Slice S04: Entry & Archive Renderers + Regression Unit/Integration Tests
- **Dependencies:** `S02`, `S03`.
- **File Ownership:**
  - `cms/crates/opendash-engine/src/page/blocks_runtime.rs`
  - `cms/crates/opendash-engine/src/page/blocks_entry.rs`
  - `cms/crates/opendash-engine/src/page/loop_engine.rs`
  - `cms/crates/opendash-engine/src/page/blocks_archive.rs`
  - `cms/crates/opendash-engine/src/page/blocks_archive_filters.rs`
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/suite_02.rs`
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/v2_blocks_test.rs`
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/v3_blocks_test.rs`
  - `cms/crates/opendash-server/tests/builder/studio_template_blocks.rs`
  - `cms/crates/opendash-server/tests/builder/v3_blocks_integration.rs`
- **Acceptance Criteria:**
  - [ ] Cập nhật chữ ký `render_entry_block_with_context` (tại **cả** `blocks_runtime.rs:58` & `loop_engine.rs:159`) và `render_archive_block` (`blocks_runtime.rs:79`) truyền `&state.declared_blocks` hoặc `fields`.
  - [ ] `blocks_entry.rs`: `entry-title` gọi `heading_typography_classes` (giữ `"tracking-tight"`, `--od-et-color`, `margin`); `entry-featured-image` hỗ trợ `21_9`/`3_4`/`theme`/`2xl`/`object_fit` (`cover|contain`) + `margin`.
  - [ ] `loop_engine.rs`: `core/entry-related` hỗ trợ `columns` `1..=6`, `--od-rel-gap`, empty state (`hide_if_empty`, `empty_message` fallback `l10n.empty_content`, preview placeholder), bọc `margin` bằng `block_spacing_wrappers(state, &node.block_id, &node.props)` + `wrap_margin_if_needed`.
  - [ ] `blocks_archive.rs` & `blocks_archive_filters.rs`: `archive-title` dùng `heading_typography_classes` + `"tracking-tight"` + `--od-at-color` + `margin`; `archive-featured-image` dùng `media_frame` + `margin`; `archive-loop` hỗ trợ `hide_if_empty` (giữ `nav_html` khi `show_taxonomy_filter`), `padding` trên `.od-archive-loop`, `margin` ngoài bằng `block_spacing_wrappers(state, &node.block_id, &node.props)`; `archive-pagination` đọc `pagination_mode.or_else(style)`, `"none"` trả preview placeholder / `None`, bọc `margin` ở cả `plain` & `outlined`.
  - [ ] Viết/cập nhật unit & integration tests trong `m6_s05_tests` & `tests/builder/`, không file nào vượt trần `600` LOC (`blocks_entry.rs` & `loop_engine.rs` giữ `< 550` LOC).
- **Rollback:** `git checkout` các file `page/*` & tests trong S04.

### Slice S05: 100% Ecosystem Sync (`Themes`, `L10n`, `Skills`, `Theme Kit`, `PRD`, `E2E`) & Final Verification
- **Dependencies:** `S01`, `S02`, `S03`, `S04`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/**`
  - `cms/examples/themes/opendash-starter-theme/**`
  - `cms/examples/themes/opendash-storefront-theme/**`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
  - `.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py`
  - `.agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py`
  - `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md`
  - `.agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py`
  - `.agents/skills/opendash-stitch-to-theme/SKILL.md`
  - `.agents/skills/opendash-stitch-to-theme/references/ia-mapping-matrix.md`
  - `cms/packages/opendash-theme-kit/README.md`
  - `cms/packages/opendash-theme-kit/rules/AGENTS.md`
  - `docs/product/PRODUCT_REQUIREMENTS.md`
  - `cms/crates/opendash-server/tests/theme/starter_theme.rs`
  - `cms/crates/opendash-server/tests/theme/starter_blog.rs`
  - `cms/crates/opendash-server/tests/i18n/theme_l10n.rs`
  - `cms/scripts/block_field_sets_wave3_e2e.py`
- **Acceptance Criteria:**
  - [ ] Đồng bộ `builtin_themes/opendash-starter/` (giữ `"version": "2.0.0"`, `59 -> 69`, `surface_style -> surface`, `style -> pagination_mode`), `opendash-starter-theme/` (giữ `"version": "1.2.0"`), và `opendash-storefront-theme/` (`archive.html`, `taxonomy.html`, giữ nguyên `featured-drop` trong `opendash-storefront.pot`).
  - [ ] Trích xuất `.pot` bằng CLI `--l10n-extract cms --out cms/l10n/opendash.pot --domain opendash`, dịch đủ `cms/l10n/vi.po`, pass `node cms/scripts/check-i18n.mjs --strict`.
  - [ ] Cập nhật `check_plugin_quality.py` (`blocks/<slug>/block.json`, `owner == "core"`, 11 keys, `flatten: false`, `is_loop_schema_compatible`, `--self-test`), `check_theme_quality.py` (`pick`/`omit` cho `core/*` + `theme_sets`, cycle guard, `flatten: false`, `--self-test`), `sync_contract_check.py` (`20` sets / `69` blocks, `--self-test`), `studio-blocks-catalog.md`, `opendash-stitch-to-theme`, `opendash-theme-kit`, `PRODUCT_REQUIREMENTS.md` (`69`).
  - [ ] Tạo & chạy pass `cms/scripts/block_field_sets_wave3_e2e.py` + toàn bộ kiểm chứng Tầng 1 sau khi đồng bộ `origin/main` 1 lần.
- **Rollback:** `git checkout` từng nhóm thư mục của S05.

### Verification Plan

- **Tầng 0 (sau mỗi Slice trung gian `S01..S04` — chỉ kiểm biên dịch nhanh, KHÔNG chạy test):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck` *(tại `S01` khi sửa `legacy_props.ts`)*
- **Tầng 1 (1 đợt duy nhất sau khi xong toàn bộ `S01..S05` và `git fetch origin main && git merge origin/main`):**
  1. `python3 cms/scripts/check-tier1-fast.py` *(đã bao gồm `check-standards.py`, `check-plans.py`, `check-i18n.mjs --strict`, `cargo fmt --all --check`, `pack-plugin.py`, `git diff --check`)*
  2. `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`
  3. `node cms/admin/scripts/test-builder-legacy-props.mjs`
  4. `python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test`
  5. `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --self-test`
  6. `python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py --self-test`
  7. `python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/crates/opendash-server/src/builtin_themes/opendash-starter`
  8. `python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/examples/themes/opendash-starter-theme`
  9. `python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/examples/themes/opendash-storefront-theme`
  10. `python3 cms/scripts/run-tests.py --changed` *(gồm `opendash-core`, `opendash-engine` `m6_s05_tests`, `opendash-server` `builder`, `theme`, `i18n`)*
  11. `python3 cms/scripts/block_field_sets_wave3_e2e.py` *(chạy trên isolated `--site` của worktree, kiểm tra Content/Marketing, Entry, Archive, Studio Inspector preview/public, `0` console error / `0` overflow)*

---

## Open Questions

- None.
