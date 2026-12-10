# Block Field Sets Engine, 20 Core Field Sets & Core Blocks V4 Restructuring (Wave 1: Query & Commerce)

- **Status:** Approved
- **Approved By:** Owner (chat)
- **Approval Evidence:** Owner confirmed "duyệt" on 2026-12-10 following Step 3 natural-language summary and Goldfish Rounds 1–2
- **Goldfish Review:** Round 1 & Round 2 completed across 4-agent Goldfish swarm (`egm-structural` [`flash`], `egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) on 2026-12-10; 0 Blocker / 0 Major remaining (see [goldfish_review_report.md](reviews/block-field-sets-wave1/goldfish_review_report.md))
- **Date:** 2026-12-10
- **Author:** Orion / Elephant
- **Reserved Migrations:** None (`0` SQL migrations; schema remains at `0084`, `468 / 1,024` `sqlite_schema` objects = `45.7%`)
- **New Dependencies:** `0` (zero new Cargo crates or npm packages)
- **Feature Branch:** `feat/block-field-sets-wave1`
- **Related Contracts:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md), [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md), [UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md), [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)

---

## Overview

OpenDash Studio hiện có **68 built-in `core/*` blocks** và cho phép theme/plugin tự định nghĩa custom blocks (`blocks/<slug>/block.json` + `render.html`) dùng chung hệ kiểu trường thống nhất ([UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md)). Tuy nhiên, cả tác giả theme lẫn hệ thống `builtin_blocks` đang phải khai báo lặp lại thủ công hàng trăm dòng JSON `fields` + `conditions`, đặt tên key/kiểu dữ liệu lệch chuẩn giữa các block (`columns` string vs `responsive` integer, `page_size` vs `limit`, `aspect_ratio` `square|portrait|landscape` vs `1_1|3_4|4_3`, `surface` vs `surface_style`, `product_id: number` thô thay vì `entry_ref`), và thiếu cơ chế tái sử dụng một **bộ trường cấu hình chuẩn (`Block Field Set`)** theo cả dạng gom biến object (`query`) lẫn trải phẳng (`flatten`).

Đặc tả này thiết lập **kiến trúc tổng 3 Đợt (Waves)** cho hệ thống **Block Field Sets** (`20` bộ `core/*` chuẩn + `theme.json -> block_field_sets`) và kế hoạch đại cấu trúc **100% bộ Core Blocks** (`68 -> 69` blocks khi thêm `core/icon` ở Đợt 2), đồng thời **triển khai trọn gói Đợt 1 (`Wave 1`)**:

1. **Lõi `Block Field Set` Load-Time Expansion Engine (`opendash-core` + `opendash-engine`):** Cho phép bất kỳ `block.json` (Core, Theme hoặc Plugin) nhúng lại một Field Set bằng 1 chỉ thị `{"use_field_set": "<owner>/<key>", ...}` ở cả chế độ **Scoped** (`key: "query"` gom vào 1 nested object, dùng được nhiều lần không đụng tên trường) và **Flatten** (`flatten: true` bung ra top-level, hỗ trợ `responsive: true` và `field_conditions`, tùy chọn bọc `accordion`), kèm `pick` / `omit` / `defaults` / `conditions` và kiểm tra an toàn tĩnh (`Static Condition Pruning`, cycle check, giới hạn chiều sâu).
2. **Đăng ký đầy đủ 20 `core/*` Field Sets & Hỗ trợ `theme.json -> block_field_sets`:** Chuẩn hóa 20 bộ trường dùng chung cho Query (`entry_query`, `product_query`, `term_query`, `product_target`), Layout/Carousel/Flex (`grid_layout`, `carousel_controls`, `flex_alignment`), Surface/Spacing/Background/Motion (`box_spacing`, `box_surface`, `background_media`, `motion_reveal`), Content/CTA/Media/Card (`section_header`, `typography_style`, `cta_button`, `media_frame`, `product_card_display`, `entry_card_display`), và Filter/Pagination/Empty (`taxonomy_filter_bar`, `pagination_controls`, `empty_fallback`), đồng thời cho phép theme định nghĩa `block_field_sets` nội bộ trong `theme.json` và tự động dịch đa ngôn ngữ (dựa trên provenance cấu trúc, không suy diễn chuỗi tùy ý) cho nhãn Core Field Set nhúng trong theme.
3. **Nâng cấp Hydration-Aware Template Queries (`od_products`, `od_query`, `od_query_page`, `od_terms`) + C-SEC + `normalize_legacy_block_props`:** Hỗ trợ truyền thẳng object đã hydrate của Studio (`{% set items = od_products(query) %}` / `od_query(query)`) ở cả Trusted Theme lẫn C-SEC Plugin/User blocks, bổ sung truy vấn sản phẩm nâng cao (`query_mode`, `include_ids`, `category_ids`, `tag_ids`, `exclude_ids`, `on_sale_only`, `in_stock_only`, `offset`, `rating_desc`), và bổ sung lớp chuẩn hóa tương thích ngược thuần Rust/TS trên mọi ranh giới nạp/lưu/render để **0 trang, pattern hoặc blueprint cũ bị gãy**.
4. **Đại cấu trúc Nhóm Query & Commerce (11 Core Blocks của Đợt 1):** Tái cấu trúc hoàn chỉnh `core/list`, `core/loop-item`, `core/product-list` (kèm alias `core/product-grid`), `core/product-categories`, `core/product-search`, `core/product-gallery`, `core/product-buy-box`, `core/cart-badge`, `core/mini-cart`, `core/related-products`, `core/product-reviews` dùng trực tiếp Field Sets, Tab `Content` / `Style` rõ ràng trên Studio Sidebar và đồng nhất khóa trường/enum.

### Lộ trình 3 Đợt (Waves) Tổng thể (`11 + 28 + 29 = 68` Blocks Hiện có + `core/icon` = `69`)

- **Đợt 1 (Đặc tả & PR này — `feat/block-field-sets-wave1` — 11 blocks):** Engine `use_field_set` (`core/*` + `theme.json -> block_field_sets`), 20 `core/*` Field Sets, L10n provenance, C-SEC query helpers, `normalize_legacy_block_props`, nâng cấp `od_products` / `od_query` / `od_terms`, và tái cấu trúc **11 blocks Query & Commerce** + custom block mẫu ở `opendash-storefront-theme`.
- **Đợt 2 (PR kế tiếp — 28 blocks hiện có + thêm mới `core/icon` = 29 blocks):** Áp dụng Field Sets + Tab `Content`/`Style` cho `section`, `row`, `column`, `stack`, `card`, `divider`, `spacer` (`7`), `image`, `video`, `gallery`, `embed` (`4`), `tabs`, `tab-panel`, `accordion`, `accordion-item`, `slider`, `slide` có `core/background_media`, `popup`, `social-follow`, `social-share` (`9`), `site-brand`, `menu`, `language-switcher`, `search-form`, `contact-form`, `template-part`, `toc`, `breadcrumbs` (`8`) và thêm **`core/icon`** (`68 -> 69` Core Blocks).
- **Đợt 3 (PR cuối — 29 blocks còn lại & Đồng bộ Hệ sinh thái):** Áp dụng Field Sets cho 14 blocks Content/Marketing (`heading`, `text`, `html`, `button`, `badge`, `banner`, `stats`, `testimonial`, `logo-strip`, `feature-list`, `pricing-card`, `spec-list`, `countdown`, `pattern-ref`), 9 blocks Entry (`entry-{title,featured-image,meta,excerpt,content,terms,field,nav,related}`), 5 blocks Archive (`archive-{title,description,featured-image,loop,pagination}`), và `search-results`, đồng thời đồng bộ 100% `opendash-starter`, `opendash-storefront-theme`, `storefront-demo`, `cms/l10n/` và 4 skills `opendash-*` (`sync_contract_check.py`).

---

## The Problem

Qua kiểm toán toàn bộ 68 file `cms/crates/opendash-server/src/builtin_blocks/*/block.json` và lớp cầu nối dữ liệu hiện tại:

1. **Lặp mã cấu hình & dễ sai sót khi viết custom block:**
   - [list/block.json](../../cms/crates/opendash-server/src/builtin_blocks/list/block.json#L185-L457) phải khai báo tay 458 dòng JSON để mô tả bộ lọc query + hiển thị lưới, không thể tái sử dụng lại bộ query đó cho block mới nếu không copy-paste.
   - Hiện `BlockSchema` ([mod.rs](../../cms/crates/opendash-core/src/block_schema/mod.rs#L71-L94)) chỉ nhận mảng phẳng `fields: Vec<FieldSpec>` với `#[serde(deny_unknown_fields)]`, không có khái niệm tham chiếu preset nhóm trường (`use_field_set`), đồng thời `BlockSchema.presets` đã được dùng cho *Block Variation Presets* (`props` + `children`) và *Field Group* ([UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md#L156-L162)) dùng cho CPT/Taxonomy/Options DB.
2. **Bộ Query của `core/product-list` & `od_products` còn sơ khai, chưa đồng nhất với `entry_ref`/`term_ref` và bị kẹt bởi C-SEC:**
   - [product-list/block.json](../../cms/crates/opendash-server/src/builtin_blocks/product-list/block.json#L8-L61) và `ProductCatalogQuery` ([storefront.rs](../../cms/crates/opendash-engine/src/storage/commerce/storefront.rs#L103-L114)) đang bắt nhập tay slug text cho `category`/`tag`, thiếu chọn sản phẩm thủ công (`include_ids`), loại trừ (`exclude_ids`), `on_sale_only`, `offset`, hay picker tìm sản phẩm cho `product_id` trên `product-gallery` / `product-buy-box` / `related-products` / `product-reviews` (đang là ô `number` thô).
   - [commerce_queries.rs](../../cms/crates/opendash-engine/src/storage/template_queries/commerce_queries.rs#L30-L98) và [args.rs](../../cms/crates/opendash-engine/src/storage/template_queries/args.rs#L62-L160) đã hỗ trợ nhận map `od_products(query)` / `od_query(query)`, nhưng `parse_id_list` ([field_filters.rs](../../cms/crates/opendash-engine/src/storage/template_queries/field_filters.rs#L157-L185)) và parser tham số chỉ nhận `i64` / `str` thô, chưa rút tự động `.id`/`.slug` từ object đã được `hydrate_field_values` của Studio trả về cho `entry_ref` / `term_ref` (`{ id, slug, title, ... }`), `od_terms` ([args.rs](../../cms/crates/opendash-engine/src/storage/template_queries/args.rs#L296-L335)) chưa nhận options map (`pos_map`), và [block_url_scopes.rs](../../cms/crates/opendash-template-sec/src/template_sec/policy/block_url_scopes.rs#L114-L117) / [block_stmt_walker.rs](../../cms/crates/opendash-template-sec/src/template_sec/policy/block_stmt_walker.rs#L425-L429) trong `opendash-template-sec` đang chặn việc truyền biến `Group` (`query`) vào hàm helper ở chế độ C-SEC.
3. **Lệch chuẩn tên khóa, kiểu dữ liệu và quá tải Sidebar Studio:**
   - 64/68 Core Blocks hiện đổ phẳng toàn bộ trường không chia `Tab(Nội dung / Giao diện)`.
   - Các block cùng họ dùng khóa/kiểu lệch nhau: `columns` trên `product-list`/`product-categories`/`related-products` dùng `select` chuỗi `"2"|"3"|"4"` không-responsive trong khi `core/list` dùng `range` responsive `1..6`; `page_size` vs `limit`; `entry_ids` vs `include_ids`; `aspect_ratio: "square"|"portrait"|"landscape"` vs `"1_1"|"3_4"|"4_3"`; `surface_style` (`loop-item`) vs `surface`; `title` vs `heading`; `show_pagination: bool` vs `pagination_style`.
4. **Ràng buộc an toàn giới hạn trường & kích thước file:**
   - [validate_specs.rs](../../cms/crates/opendash-core/src/field_schema/spec/validate_specs.rs#L20-L34) giới hạn mỗi `StudioBlock` tối đa **`32` top-level data fields**, **`48` leaf data fields**, và **`64` tổng phần tử** (`MAX_BLOCK_TOTAL_SPECS`), và tối đa **`8` nhóm OR** cho `conditions` (`MAX_CONDITION_GROUPS = 8`).
   - Một số file chạm vào ở Đợt 1 như `loop_engine.rs` (`577` LOC), `BuilderEditorCore.tsx` (`574` LOC), `storefront_context.rs` (`571` LOC), `plugin/package.rs` (`569` LOC), `file_editor_validation.rs` (`566` LOC), `builderrendercontext.rs` (`562` LOC), `template_queries/queries.rs` (`550` LOC), `block_url_scopes.rs` (`541` LOC), `block_stmt_walker.rs` (`528` LOC), `validation/checks.rs` (`515` LOC), `l10n/extract.rs` (`510` LOC), `field_filters.rs` (`509` LOC), `blocks_runtime.rs` (`498` LOC), `storefront_hydration.rs` (`477` LOC) đều phải giữ dưới ngưỡng ratchet `600` LOC của `check-standards.py` bằng cách tách module con đặt tên theo tính năng (`<= 480` LOC đối với module mới/tách).

---

## Goals & Non-Goals

### Goals

- **Cú pháp `use_field_set` gọn nhẹ & bung tại thời điểm nạp (Load-Time Expansion):**
  - Bất kỳ `block.json` nào đều có thể trộn `FieldSpec` thường với chỉ thị `{"use_field_set": "<owner>/<key>", ...}` dưới dạng **Scoped** (`key: "<snake_case>"`, mặc định an toàn không xung đột tên) hoặc **Flatten** (`flatten: true`, hỗ trợ `responsive: true`/`field_conditions` và tùy chọn bọc `accordion`), kèm `pick`, `omit`, `defaults`, `conditions`.
  - Sau khi bung, `BlockSchema.fields` là `Vec<FieldSpec>` thuần chuẩn V1 — giữ nguyên toàn bộ cơ chế kiểm chứng C-SEC (`block_url_scopes.rs`), pin `media_refs`, `strip_default_props`, `UnifiedFieldForm` React và MCP `get_block_schema`.
- **Hoàn thiện trọn bộ 20 `core/*` Field Sets + `theme.json -> block_field_sets`:**
  - Đăng ký toàn bộ 20 Core Field Sets trong `opendash-core` với toàn bộ nhãn đi qua `mark_msgid`, kèm provenance cấu trúc `field_set_origins` để dịch tiếng Việt tự động cho Core Field Set trên block của Theme trong `metadata_projection.rs` mà không vi phạm nguyên tắc không suy diễn chuỗi tùy ý.
  - Cho phép `theme.json` khai báo tối đa `64` `block_field_sets` dùng nội bộ trong theme (hỗ trợ tái sử dụng `core/*` hoặc set khác trong cùng theme, cấm ghi đè `core/*` hoặc chu trình).
- **Truy vấn đồng bộ 100% từ Studio Picker đến MiniJinja (cả Trusted & C-SEC):**
  - `od_products(query)`, `od_query(query)`, `od_query_page(query)`, và `od_terms(query)` tự động giải mã cả ID thô lẫn object đã hydrate từ `entry_ref`/`term_ref`, khớp trực tiếp 100% với tên khóa của `core/product_query`, `core/entry_query`, `core/term_query`.
  - `opendash-template-sec` allowlist các lệnh gọi query an toàn trên `Scoped` `query` group, cho phép `{% set items = od_products(query) %}` và `{% for p in items %}` vượt qua strict C-SEC.
  - `ProductCatalogQuery` hỗ trợ `query_mode`, `include_ids`, `category_ids`, `tag_ids`, `exclude_ids`, `on_sale`, `in_stock`, `offset`, và sắp xếp `rating_desc`, `title_asc`, `menu_order_asc`.
- **Tái cấu trúc 11 blocks Query & Commerce ở Đợt 1 + Bảo toàn 100% dữ liệu cũ:**
  - Nâng cấp `core/list`, `core/loop-item`, `core/product-list`, `core/product-categories`, `core/product-search`, `core/product-gallery`, `core/product-buy-box`, `core/cart-badge`, `core/mini-cart`, `core/related-products`, `core/product-reviews` đạt chuẩn Tab `Content`/`Style`, responsive `columns`/`gap`, `padding`/`margin`, `entry_ref`/`term_ref` picker, `taxonomy_filter` pill bar, và điều khiển carousel đầy đủ.
  - Chuẩn hóa tự động mọi prop cũ (`normalize_legacy_block_props_for_schema`) tại ranh giới nạp, sửa trong Studio, kiểm chứng catalog, giữ pin `media_refs`, validate lưu (cả current & previous), và render public.
- **Giữ nguyên các bất biến kiến trúc:** `0` SQL migration, `0` thư viện ngoài mới, `100%` SQL trong `opendash-engine/src/storage/`, mọi module mới/tách `<= 480` LOC và mọi file trong repo `< 600` LOC ratchet.

### Non-Goals

- **Chưa sửa `57` Core Blocks còn lại (28 Đợt 2 + 29 Đợt 3) và chưa thêm `core/icon` trong Đợt 1:** Đợt 1 tập trung đóng chắc nền tảng 20 Field Sets + Query/Commerce; 28 blocks Đợt 2 (cùng `core/icon`, trừ việc cập nhật `"surface_style" -> "surface"` trong `default_children`/`presets` của `core/archive-loop` & `core/entry-related` để không vỡ catalog startup) và 29 blocks Đợt 3 + cập nhật hàng loạt starter themes/skills sẽ thực hiện theo 2 PR nối tiếp ngay sau khi Đợt 1 hợp nhất.
- **Không dùng `use_field_set` cho `Content` / `Term` / `Options` / `OwnerSettings`:** Cơ chế này thiết kế chuyên biệt cho `BlockSchema` (`StudioBlock`); các Field Group của CPT/Taxonomy vẫn giữ nguyên mô hình `content_field_groups` hiện hành.
- **Không thay đổi schema SQLite (`0001`–`0084`):** Toàn bộ tính năng mới dùng đúng các bảng `content_entries`, `taxonomy_terms`, `commerce_product_meta`, `commerce_variants`, `installed_packages` sẵn có.
- **Không tự ý xóa giá trị `category`/`tag`/`title` cũ trong DB khi đọc:** `normalize_legacy_block_props` chỉ bổ sung khóa chuẩn mới hoặc ánh xạ đồng bộ mà không phá dữ liệu người dùng đã nhập (kể cả slug `category`/`tag` chưa từng được ánh xạ sang `term_id` sẽ fallback tìm theo slug lúc hydrate).

---

## Critical User Journeys (CUJs)

1. **CUJ 1 — Theme Author nhúng `core/product_query` vào Custom Block chỉ với vài dòng & gọi `od_products(query)`:**
   - *Given* tác giả theme tạo `themes/my-shop/blocks/flash-sale/block.json` khai báo `"fields": [ { "use_field_set": "core/product_query", "key": "query", "label": "Nguồn sản phẩm", "defaults": { "limit": 6, "on_sale_only": true, "sort": "best_selling" }, "omit": ["offset"] }, { "use_field_set": "core/product_query", "key": "backup_query", "label": "Nguồn dự phòng", "omit": ["offset"] } ]` và `render.html` viết `{% set items = od_products(query) %}` (kèm `{% if items | length == 0 %}{% set items = od_products(backup_query) %}{% endif %}`).
   - *When* nạp theme (`check_theme_path_detailed` / kích hoạt / mở Studio Inspector / chạy `check_theme_quality.py`).
   - *Then* hai cụm trường bung thành 2 `group` độc lập `query` và `backup_query` không xung đột tên trường hay `conditions`, hiển thị nhãn tiếng Việt tự động trên Studio Sidebar, C-SEC kiểm tra an toàn thông qua (cả trusted lẫn C-SEC), và `od_products(query)` tự động giải nén `category_ids` (`term_ref[]` đã hydrate) + `include_ids`/`exclude_ids` (`entry_ref[]` đã hydrate) để trả đúng sản phẩm đang giảm giá còn hàng.
2. **CUJ 2 — Theme định nghĩa và tái sử dụng `theme.json -> block_field_sets` nội bộ:**
   - *Given* `theme.json` khai báo `"block_field_sets": { "promo_header": { "title": "Tiêu đề khuyến mãi", "fields": [ { "use_field_set": "core/section_header", "flatten": true, "omit": ["cta"] }, { "type": "color", "key": "badge_color", "label": "Màu nhãn" } ] } }` và 3 custom blocks dùng `{ "use_field_set": "my-shop/promo_header", "key": "header" }`.
   - *When* validate theme qua `validate_theme_files_detailed`, Theme Code Editor `PUT` `theme.json` hoặc từng `blocks/<slug>/block.json`, `dev_mode`, hoặc preview theme chưa active.
   - *Then* cả 3 custom blocks đều nhận bộ `header` đã bung hợp lệ; nếu `block_field_sets` thử định nghĩa đè `core/*` hoặc tạo vòng lặp A -> B -> A, hệ thống từ chối ngay với thông báo lỗi rõ ràng.
3. **CUJ 3 — Editor thao tác `core/product-list` & `core/list` nâng cấp trong Studio:**
   - *Given* Editor kéo `core/product-list` và `core/list` vào trang trên Studio.
   - *When* chuyển qua lại 2 tab **Nội dung** và **Giao diện** trên Inspector: chọn chế độ `manual` để ghim sản phẩm bằng `entry_ref` tìm theo tên, hoặc giữ `dynamic` để lọc theo nhiều danh mục (`product_cat`), loại trừ sản phẩm đang ghim chỗ khác, bật `on_sale_only`, chỉnh cột responsive `1..6` theo Desktop/Tablet/Mobile, chuyển `layout: "slider"` để hiện nhóm `Carousel Controls` (`show_arrows`/`show_dots`/`loop`/`autoplay_seconds`), và bật thanh lọc `taxonomy_filter`.
   - *Then* toàn bộ điều kiện ẩn/hiện hoạt động mượt mà, vượt qua `validate_for_save` (`<= 32` top-level data fields), render đúng cột/gap/slider/thanh lọc canonical ngoài trang công khai và tự động lọc bỏ draft/sản phẩm chưa xuất bản.
4. **CUJ 4 — Tương thích ngược 100% cho nội dung & theme cũ:**
   - *Given* trang/pattern/blueprint cũ có node `core/product-grid` (với `title`, `columns: "3"`, `category: "ao-thun"`, `aspect_ratio: "square"`), `core/product-gallery` (`product_id: 0`), `core/related-products` (`product_id: 12`, `columns: "4"`), `core/loop-item` (`surface_style: "unstyled"` / `"bordered"`), và `core/list` (`entry_ids: [1, 2]`, `page_size: 4`, `term_id: 5`, `show_pagination: true`).
   - *When* trang công khai render, blueprint nạp lại, pin `media_refs` quét giữ ảnh, hoặc Editor mở document đó trong Studio rồi chỉnh sửa & lưu (kể cả khi một ref cũ không chạm tới đã lưu trước đó cần `upgrade_exempt`).
   - *Then* mọi node cũ đều render bình thường không lỗi thiếu trường; khi mở trong Studio, các điều khiển tự hiển thị đúng giá trị đã chuẩn hóa (`columns: 3`, `aspect_ratio: "1_1"`, `include_ids: [1, 2]`, `limit: 4`, `source_mode: "specific"` / `"current"`, `surface: "none"` / `"bordered"`), và khi lưu lại bản ghi sẽ sạch theo chuẩn mới mà không mất `upgrade_exempt`.

---

## Technical Plan (Architecture)

### 1. Kiến trúc `Block Field Set` Load-Time Expansion Engine (`opendash-core::block_schema`)

#### 1.1. Tách biệt tên gọi & cấu trúc dữ liệu
Để tránh nhầm lẫn với:
- **Field Group (`content_field_groups`):** Thực thể DB gắn vào CPT / Taxonomy / Options Page.
- **`FieldType::Group` (`"type": "group"`):** Kiểu trường lồng dữ liệu.
- **`BlockSchema.presets` (`BlockPresetSpec`):** Mẫu variation `props` + `children` khi chèn block.

Cơ chế mới dùng 2 từ khóa dành riêng cho `BlockSchema` và `ThemeManifest`:
- Trong `block.json -> fields[]` (và trong `block_field_sets.<key>.fields[]`): Mỗi phần tử là `RawBlockFieldEntry` (deserialize bằng kiểm tra khóa `"use_field_set"`):
  - **Field thường:** Khớp `RawFieldSpec` (gồm cả `FieldType::Group` và `FieldType::Repeater` mà `fields` bên trong cũng hỗ trợ đệ quy `RawBlockFieldEntry`).
  - **Chỉ thị Field Set (`BlockFieldSetDirective` — `#[serde(deny_unknown_fields)]`):**
    ```rust
    pub struct BlockFieldSetDirective {
        pub use_field_set: String,       // "<owner>/<set_key>": owner là "core" hoặc kebab-case theme_id; set_key là snake_case
        pub key: Option<String>,         // bắt buộc khi flatten == false; cấm khi flatten == true
        pub label: Option<String>,       // đổi nhãn group (Scoped) hoặc mở accordion (Flatten)
        #[serde(default)]
        pub flatten: bool,               // false = Scoped Group; true = bung phẳng tại cấp hiện tại
        #[serde(default)]
        pub open_by_default: bool,       // chỉ hợp lệ khi flatten == true && label là chuỗi không rỗng
        pub pick: Option<Vec<String>>,   // chỉ lấy danh sách key con chỉ định (loại trừ lẫn nhau với omit)
        pub omit: Option<Vec<String>>,   // bỏ danh sách key con chỉ định
        #[serde(default)]
        pub defaults: BTreeMap<String, Value>, // ghi đè field.default của các trường được giữ lại
        pub conditions: Option<ConditionGroups>, // điều kiện áp vào group hoặc AND-phân phối xuống mọi trường con
        #[serde(default)]
        pub field_conditions: BTreeMap<String, ConditionGroups>, // chỉ cho flatten == true: gắn/AND-hợp điều kiện riêng từng trường con (vd: "columns")
    }
    ```
- Trong `theme.json`: Bổ sung trường tùy chọn:
  ```rust
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub block_field_sets: BTreeMap<String, BlockFieldSetDecl>
  ```
  với tối đa **`64` Field Sets** mỗi theme (`MAX_THEME_FIELD_SETS = 64`), mỗi `key` phải thỏa `valid_snake_key` (đăng ký dưới khóa `"<theme_id>/<set_key>"` và kiểm tra trong `ThemeManifest::validate_structural()`):
  ```rust
  pub struct BlockFieldSetDecl {
      pub title: String,                   // 1..=80 ký tự, không ký tự điều khiển
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub description: Option<String>,     // tối đa 240 ký tự
      pub fields: Vec<RawBlockFieldEntry>, // không rỗng, hỗ trợ lồng tối đa MAX_FIELD_SET_DEPTH = 4
  }
  ```

#### 1.2. Thuật toán Bung Schema & Quy tắc An toàn Tĩnh (Fail-Closed)
1. **Điểm bung mặc định khi `Deserialize` (`BlockSchema`) & Sidecar `field_set_origins` (Giữ nguyên 13 trường `BlockSchema`):**
   - Giữ nguyên **đúng 13 `pub` fields** của `pub struct BlockSchema` (không thêm bất kỳ trường mới nào vào `BlockSchema`). Điều này bảo toàn 100% kiểm tra `sync_contract_check.py`, `storage/page/read.rs:100` (`serde_json::from_str::<BlockSchema>`), `metadata_sources.rs:73` (`trusted == Some(schema)`), và MCP `get_block_schema` mà không cần hàm strip nào trên DTO client.
   - Triển khai `Deserialize` cho `BlockSchema` qua struct trung gian `RawBlockSchema` (**giữ nguyên `#[serde(deny_unknown_fields)]`** để không bao giờ nhận nhầm khóa lạ trên `block.json`) + `expand_raw_block_schema(raw, &empty_theme_registry)` (chỉ dùng Core Field Sets) rồi trả về `ExpandedBlockSchema.schema`. Nhờ đó mọi lời gọi `serde_json::from_str::<BlockSchema>` / `serde_json::from_value::<BlockSchema>` sẵn có tự động hỗ trợ `core/*` Field Sets.
   - Bổ sung `pub fn parse_block_schema_with_field_sets(raw_json: &str, expected_owner_prefix: &str, extra_sets: Option<&ResolvedFieldSetMap>) -> Result<ExpandedBlockSchema, FieldSetParseError>` trả về:
     ```rust
     pub struct ExpandedBlockSchema {
         pub schema: BlockSchema,
         pub field_set_origins: BTreeMap<String, String>,
     }
     ```
     (tách lỗi `JsonSyntax(serde_json::Error)` vs `Expansion(&'static str)` để giữ nguyên mã chẩn đoán `file:line:col` trong `theme/package.rs` & Code Editor).
   - **Provenance L10n sidecar (`field_set_origins`):** `field_set_origins` chỉ ghi đường dẫn key chấm `"query.limit" -> "core/product_query"` hoặc `"limit" -> "core/product_query"` cho các field/group có nguồn từ `core/*` và nhãn chưa bị tác giả ghi đè; khi bung `RawBlockSchema`, tác giả hoàn toàn không thể chèn trường này.
   - Thêm `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub(in crate::storage) field_set_origins: BTreeMap<String, String>` vào `StoredBlock` (`storage/plugin/types.rs` và `plugin/package_stored.rs`), đồng nhất việc ghi `installed_packages.blocks_json` qua `StoredBlock { schema, template, field_set_origins }` ở `lifecycle.rs`, `editor_sync.rs`, `activate_revision.rs`, và `storage/plugin/write.rs::canonical_blocks_json` (skip-empty giữ digest cũ 100%).
   - `Serialize` trên `BlockSchema` xuất `fields: Vec<FieldSpec>` đã bung hoàn chỉnh.
2. **Xử lý `theme.json -> block_field_sets`:**
   - `<owner>` trong `use_field_set: "<owner>/<set_key>"` phải là `"core"` hoặc chính `<owner_id>` của gói đang nạp (`manifest.theme_id`), trong đó `<owner>` là kebab-case và `<set_key>` thỏa `valid_snake_key`; cấm đặt `theme_id == "core"` hoặc gọi chéo sang theme/plugin khác.
   - **Plugin (`plugin.json`):** Tạm giữ plugin chỉ gọi `core/*` Field Sets (`extra_sets` rỗng); chỉ `ThemeManifest` (`theme.json`) khai báo `block_field_sets` theo phạm vi Đợt 1.
   - **Phát hiện chu trình & độ sâu:** Chạy 3-color DFS trên đồ thị phụ thuộc giữa các `block_field_sets` trong `theme.json` với `MAX_FIELD_SET_DEPTH = 4`, `MAX_EXPANDED_SPECS_PER_SET = 48`.
3. **Quy tắc `Scoped` (`flatten == false`) vs `Flatten` (`flatten == true`):**
   - Dùng **1 bộ đếm đơn điệu `seq: &mut usize`** truyền xuyên suốt đệ quy toàn bộ `BlockSchema` để tạo khóa UI duy nhất.
   - Cấm mọi trường do tác giả viết tay mang tiền tố **`od_fs_`** (chỉ dành cho accordion sinh tự động khi bung).
   - **`Scoped`:**
     - Bắt buộc có `key` (`valid_snake_key`, không nằm trong `RESERVED_BLOCK_FIELD_KEYS`, không bắt đầu bằng `od_fs_`), và cấm đặt `field_conditions`.
     - **Cấm dùng** nếu bất kỳ trường con nào sau khi `pick`/`omit` có `responsive == true` hoặc `css_var.is_some()` (tuân thủ cứng [UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md#L122)).
     - Kiểm tra độ sâu lồng: mọi trường bên trong Field Set không được tạo ra độ sâu vượt quá `MAX_GROUP_DEPTH (2)` hay `repeater` lồng `repeater` (`MAX_REPEATER_DEPTH = 1`).
     - Kết quả bung: 1 `FieldSpec` kiểu `FieldType::Group` mang `key`, `label` (`directive.label` hoặc `set.title`), `conditions: directive.conditions`, và `fields` là danh sách trường đã lọc.
   - **`Flatten`:**
     - Bắt buộc `key.is_none()`.
     - Nối thẳng các `FieldSpec` đã lọc vào mảng `fields` đang xét.
     - Nếu `directive.open_by_default == true`, bắt buộc `directive.label` phải có chuỗi khác rỗng.
     - Nếu `directive.label` là `Some(lbl)` khác rỗng sau `trim()`: tự động kẹp đầu/cuối bằng cặp UI-only `Accordion` với khóa chữ thường hợp lệ `valid_snake_key`:
       - Đầu: `FieldSpec::new(FieldType::Accordion, format!("od_fs_acc_{n}"), lbl)` với `open_by_default: directive.open_by_default`, `conditions: directive.conditions.clone()`.
       - Cuối: `FieldSpec { endpoint: true, ..FieldSpec::new(FieldType::Accordion, format!("od_fs_end_{n}"), "") }` (trong đó `n = *seq; *seq += 1`).
     - Hợp điều kiện DNF (giới hạn chặt **`MAX_CONDITION_GROUPS = 8`**, không dùng 16!):
       - Mọi khóa trong `directive.field_conditions` phải tồn tại là data field được giữ lại; phân phối AND cho `directive.conditions` ∧ `field_conditions[child.key]` ∧ `child.conditions`. Nếu tổng nhóm OR sau rút gọn vượt quá **`8`** (`MAX_CONDITION_GROUPS`), trả lỗi bung schema ngay.
4. **Quy tắc `pick` / `omit` / `defaults` & Static Condition Pruning:**
   - `pick` và `omit` loại trừ lẫn nhau; mảng rỗng bị từ chối.
   - Mọi key xuất hiện trong `pick`, `omit`, `defaults`, và `field_conditions` **phải tồn tại** là data field trong Field Set đích (để lỗi đánh máy tên trường bị bắt ngay lúc nạp).
   - UI-only primitives (`tab`/`accordion`/`message`) nằm trong Field Set bị loại bỏ nếu không còn trường dữ liệu nào đi kèm sau khi lọc.
   - Khi `pick` hoặc `omit` loại bỏ một trường `F`:
     1. Nếu bất kỳ trường `term_ref` nào được giữ lại có `taxonomy_from_field == Some(F)`, **trả lỗi ngay** (tuyệt đối không đoán/tự sửa taxonomy ngầm).
     2. Nếu bất kỳ trường được giữ lại nào có `conditions` tham chiếu `field == F`: đánh giá tĩnh mỗi rule theo `F` với giá trị hiệu lực được tính qua **`field_schema::effective_value_for_spec` / `canonical_empty_for_spec`** trên `directive.defaults.get(F).or(F.default.as_ref())` (nhờ vậy `Boolean` không đặt default được coi là `Value::Bool(false)` chứ không phải `Null`!):
        - Rule đánh giá thành `true` bị rút khỏi nhóm AND; nếu một nhóm AND rỗng hoàn toàn (`true`), toàn bộ DNF của trường đó thành luôn hiển thị (`conditions = None`).
        - Rule đánh giá thành `false` làm hỏng cả nhóm AND chứa nó (nhóm AND bị loại khỏi DNF); nếu mọi nhóm OR đều bị loại hết (0 nhóm còn lại — trường trở thành vĩnh viễn không bao giờ hiển thị được), **trả lỗi rõ ràng** khi bung schema thay vì để lại `Some(vec![])` gây lỗi mơ hồ hoặc trường chết.
   - Ghi đè `default`: với mỗi `(k, v)` trong `directive.defaults`, gán `child.default = Some(v)` rồi để `validate_field_specs` kiểm tra chặt tính hợp lệ của giá trị mặc định mới theo kiểu trường (`min`/`max`/enum/safe URL).

#### 1.3. Lan truyền `theme.json -> block_field_sets` qua Toàn bộ 12 Điểm Nạp Package & Code Editor
Cập nhật đồng bộ toàn bộ **12 call sites trên 10 file** + Code Editor:
- Thêm `ParsedPackageBlock { pub schema: BlockSchema, pub template: String, pub field_set_origins: BTreeMap<String, String> }`, `collect_package_blocks_with_origins(...)`, và `extract_theme_field_sets_from_sim_files(...)` trong `cms/crates/opendash-engine/src/theme/package.rs`, với `extra_sets: Option<&ResolvedFieldSetMap>` (`None` cho `plugin/package.rs:430`, `Some(&theme_sets)` cho theme; giữ `collect_package_blocks*` trả `Vec<(BlockSchema, String)>` cho caller không lưu `blocks_json`). Nếu `files.get("theme.json")` có sẵn trong map `files`, `collect_package_blocks_detailed_with_options` tự động rút `theme_sets` khi `extra_sets` là `None` & `opts.trusted_theme == true`.
- Truyền `theme_sets` tại toàn bộ các điểm còn lại:
  1. [theme/types.rs](../../cms/crates/opendash-engine/src/theme/types.rs#L161) (`&manifest.block_field_sets`)
  2. [theme/package.rs](../../cms/crates/opendash-engine/src/theme/package.rs#L376) (`&pkg.manifest.block_field_sets`)
  3. [dev_mode/service.rs](../../cms/crates/opendash-engine/src/dev_mode/service.rs#L531) & [dev_mode/types.rs](../../cms/crates/opendash-engine/src/dev_mode/types.rs#L362)
  4. [storage/overrides/preview_theme.rs](../../cms/crates/opendash-engine/src/storage/overrides/preview_theme.rs#L267)
  5. [storage/package_installations/lifecycle.rs](../../cms/crates/opendash-engine/src/storage/package_installations/lifecycle.rs#L264)
  6. [storage/theme/editor_sync.rs](../../cms/crates/opendash-engine/src/storage/theme/editor_sync.rs#L71)
  7. [storage/theme/live_bundle_builder.rs](../../cms/crates/opendash-engine/src/storage/theme/live_bundle_builder.rs#L137)
  8. [storage/theme/read/activate_revision.rs](../../cms/crates/opendash-engine/src/storage/theme/read/activate_revision.rs#L95-L210) *(3 call sites: lines `95`, `128`, `206`)*
  9. [routes/themes/file_editor_validation.rs](../../cms/crates/opendash-server/src/routes/themes/file_editor_validation.rs#L51): cập nhật cả `complete_blocks_from_map` (`L51`), **cả 2 điểm `serde_json::from_slice::<BlockSchema>(jb)` đơn lẻ ở nhánh `class.kind == "block"` (`L350`, `L389`)**, VÀ kiểm tra đầy đủ `block_field_sets` ngay tại nhánh `class.kind == "manifest"` (`L282-L310`) dù theme chưa có file trong `blocks/`!
  10. [plugin/package.rs](../../cms/crates/opendash-engine/src/plugin/package.rs#L430) *(giữ tương thích gọi với `extra_sets = None`, hỗ trợ plugin dùng `core/*` Field Sets)*.

---

### 2. Đặc tả Đầy đủ 20 `core/*` Field Sets

Toàn bộ 20 Core Field Sets được định nghĩa tập trung trong `cms/crates/opendash-core/src/block_schema/field_sets/` (tách file theo nhóm tính năng, mỗi file `<= 350` LOC) và xuất qua registry `core_field_set_registry()`.
> **Quy ước `css_var` trên các bộ dùng chung (`core/box_surface`, `core/background_media`, `core/cta_button`):** Các bộ có hỗ trợ chế độ `Scoped` **không đặt thuộc tính `css_var` trong định nghĩa Field Set** (tránh vi phạm quy tắc cấm `css_var` trùng hoặc trong một số ngữ cảnh `Scoped` nâng cao), thay vào đó renderer dùng class token/utility hoặc inline style an toàn đã kiểm tra (`valid_safe_color`).

| # | Mã Field Set | Chế độ tương thích | Danh sách Field chuẩn (`key: type [mặc định / cấu hình]`) |
|---|---|---|---|
| 1 | `core/entry_query` | Scoped & Flatten | `query_mode: radio_buttons` (`dynamic`\|`manual`, def `"dynamic"`); `include_ids: entry_ref` (`["*"]`, mult, max `24`, cond `query_mode == manual`); `type_key: select` (`options_source: content_types`, req, def `"post"`, cond `!= manual`); `taxonomy_key: select` (`options_source: taxonomies`, `allow_null`, cond `!= manual`); `term_ids: term_ref` (`taxonomy_from_field: taxonomy_key`, mult, max `24`, cond `!= manual && taxonomy_key not_empty`); `include_descendants: boolean` (def `false`, cond `!= manual && term_ids not_empty`); `exclude_ids: entry_ref` (`["*"]`, mult, max `24`, cond `!= manual`); `exclude_current: boolean` (def `true`, cond `!= manual`); `sort: select` (`published_at_desc\|id_desc\|id_asc\|menu_order_asc\|title_asc\|title_desc\|random`, def `"published_at_desc"`, cond `!= manual`); `limit: number` (`1..=48`, def `6`, cond `!= manual`); `offset: number` (`0..=200`, def `0`, cond `!= manual`) |
| 2 | `core/product_query` | Scoped & Flatten | `query_mode: radio_buttons` (`dynamic`\|`manual`, def `"dynamic"`); `include_ids: entry_ref` (`["product"]`, mult, max `24`, cond `== manual`); `category_ids: term_ref` (`taxonomy: "product_cat"`, mult, max `24`, cond `!= manual`); `tag_ids: term_ref` (`taxonomy: "product_tag"`, mult, max `24`, cond `!= manual`); `exclude_ids: entry_ref` (`["product"]`, mult, max `24`, cond `!= manual`); `on_sale_only: boolean` (def `false`, cond `!= manual`); `in_stock_only: boolean` (def `false`, cond `!= manual`); `sort: select` (`newest\|best_selling\|price_asc\|price_desc\|rating_desc\|title_asc`, def `"newest"`, cond `!= manual`); `limit: number` (`1..=24`, def `8`, cond `!= manual`); `offset: number` (`0..=200`, def `0`, cond `!= manual`) |
| 3 | `core/term_query` | Scoped & Flatten | `query_mode: radio_buttons` (`dynamic`\|`manual`, def `"dynamic"`); `taxonomy_key: select` (`options_source: taxonomies`, req, def `"category"`); `include_ids: term_ref` (`taxonomy_from_field: taxonomy_key`, mult, max `24`, cond `== manual`); `parent_only: boolean` (def `false`, cond `!= manual`); `hide_empty: boolean` (def `true`, cond `!= manual`); `limit: number` (`1..=48`, def `6`, cond `!= manual`) *(Ghi chú: block cố định một taxonomy như `core/product-categories` bắt buộc dùng `omit: ["taxonomy_key", "include_ids"]` và tự khai báo lại `include_ids` với `taxonomy: "product_cat"` để tuân thủ tuyệt đối Rule `taxonomy_from_field`)* |
| 4 | `core/product_target` | Scoped & Flatten | `source_mode: radio_buttons` (`current`\|`specific`, def `"current"`); `product_id: entry_ref` (`["product"]`, `multiple: false`, cond `source_mode == specific`) |
| 5 | `core/grid_layout` | Flatten *(chứa `responsive`)* | `columns: range` (`1..=6`, step `1`, def `3`, `responsive: true`); `gap: range` (`0..=64`, step `4`, def `24`, `unit: px`, `responsive: true`) |
| 6 | `core/carousel_controls` | Flatten *(chứa `responsive`)* | `slides_per_view: range` (`1..=6`, step `1`, def `3`, `responsive: true`); `gap: range` (`0..=64`, step `4`, def `16`, `unit: px`, `responsive: true`); `show_arrows: boolean` (def `true`); `show_dots: boolean` (def `true`); `loop: boolean` (def `false`); `autoplay_seconds: range` (`0..=15`, step `1`, def `0`) |
| 7 | `core/flex_alignment` | Flatten *(chứa `responsive`)* | `direction: radio_buttons` (`column`\|`row`, def `"column"`, `responsive: true`); `wrap: boolean` (def `false`); `justify: select` (`start\|center\|end\|between`, def `"start"`); `align: select` (`stretch\|start\|center\|end`, def `"stretch"`); `gap: range` (`0..=64`, step `4`, def `16`, `unit: px`, `responsive: true`) |
| 8 | `core/box_spacing` | Flatten *(chứa `responsive`)* | `padding: spacing` (`property: padding`, `0..=128`, `unit: px`, `responsive: true`); `margin: spacing` (`property: margin`, `-64..=128`, `unit: px`, `responsive: true`) |
| 9 | `core/box_surface` | Scoped & Flatten *(không đặt `css_var`)* | `surface: select` (`none\|flat\|subtle\|bordered\|elevated\|glass`, def `"flat"`); `tone: select` (`default\|muted\|accent\|brand\|contrast\|neutral\|info\|success\|warning`, def `"default"`); `bg_color: color` (`allow_alpha: true`); `radius: select` (`theme\|none\|sm\|md\|lg\|xl\|2xl\|full`, def `"theme"`); `hover_effect: select` (`none\|lift\|border\|glow`, def `"none"`) |
| 10 | `core/background_media` | Scoped & Flatten *(không đặt `css_var`)* | `bg_color: color` (`allow_alpha: true`); `bg_gradient: select` (`none\|brand_soft\|contrast_glow\|surface_fade\|radial_spotlight`, def `"none"`); `bg_image: media` (`media_kind: image`); `bg_video: media` (`media_kind: video`); `bg_overlay: color` (`allow_alpha: true`); `bg_focal_x: range` (`0..=100`, step `5`, def `50`, cond `bg_image not_empty`); `bg_focal_y: range` (`0..=100`, step `5`, def `50`, cond `bg_image not_empty`); `text_scheme: radio_buttons` (`auto\|light\|dark`, def `"auto"`) |
| 11 | `core/motion_reveal` | Scoped & Flatten | `reveal: select` (`none\|fade_up\|fade_in\|zoom_in`, def `"none"`); `reveal_delay: select` (`0\|100\|200\|300`, def `"0"`, cond `reveal != none`) |
| 12 | `core/section_header` | Scoped & Flatten | `eyebrow: text` (`max_chars: 64`); `heading: text` (`max_chars: 160`); `heading_tag: select` (`h1\|h2\|h3\|p`, def `"h2"`); `description: textarea` (`rows: 3`, `max_chars: 600`); `align: radio_buttons` (`left\|center\|right`, def `"left"`); `cta: link` |
| 13 | `core/typography_style` | Flatten *(chứa `responsive`)* | `size: select` (`xs\|sm\|md\|lg\|xl\|2xl\|3xl\|4xl\|5xl\|6xl\|display`, def `"md"`, `responsive: true`); `weight: select` (`normal\|medium\|semibold\|bold\|extrabold`, def `"normal"`); `font_family: select` (`heading\|body\|mono`, def `"body"`); `align: radio_buttons` (`left\|center\|right\|justify`, def `"left"`, `responsive: true`); `color: color`; `max_lines: select` (`none\|1\|2\|3\|4`, def `"none"`) |
| 14 | `core/cta_button` | Scoped & Flatten *(không đặt `css_var`)* | `link: link`; `variant: select` (`primary\|secondary\|outline\|ghost\|contrast\|link`, def `"primary"`); `size: radio_buttons` (`xs\|sm\|md\|lg\|xl`, def `"md"`); `radius: select` (`theme\|none\|md\|lg\|full`, def `"theme"`); `icon: icon`; `icon_pos: radio_buttons` (`left\|right`, def `"left"`, cond `icon not_empty`) |
| 15 | `core/media_frame` | Scoped & Flatten | `aspect_ratio: select` (`auto\|1_1\|4_3\|3_2\|16_9\|21_9\|3_4\|4_5`, def `"auto"`); `object_fit: radio_buttons` (`cover\|contain`, def `"cover"`); `radius: select` (`theme\|none\|sm\|md\|lg\|xl\|2xl\|full`, def `"theme"`) |
| 16 | `core/product_card_display` | Scoped & Flatten | `aspect_ratio: select` (`1_1\|3_4\|4_5\|4_3\|16_9`, def `"1_1"`); `show_category: boolean` (def `false`); `show_rating: boolean` (def `true`); `show_badges: boolean` (def `true`); `show_quick_add: boolean` (def `true`); `card_surface: select` (`flat\|bordered\|elevated`, def `"bordered"`) |
| 17 | `core/entry_card_display` | Scoped & Flatten | `show_image: boolean` (def `true`); `aspect_ratio: select` (`auto\|16_9\|4_3\|3_2\|1_1\|3_4`, def `"16_9"`, cond `show_image == true`); `show_taxonomy: boolean` (def `true`); `show_date: boolean` (def `true`); `show_author: boolean` (def `false`); `show_reading_time: boolean` (def `false`); `show_excerpt: boolean` (def `true`); `excerpt_lines: select` (`none\|2\|3\|4`, def `"2"`, cond `show_excerpt == true`); `readmore_label: text` (`max_chars: 80`, def `"Read more"`) |
| 18 | `core/taxonomy_filter_bar` | Scoped & Flatten | `show_taxonomy_filter: boolean` (def `false`); `filter_taxonomy: select` (`options_source: taxonomies`, `allow_null: true`, cond `show_taxonomy_filter == true`); `filter_all_label: text` (`max_chars: 48`, cond `show_taxonomy_filter == true`); `filter_all_url: text` (`max_chars: 160`, cond `show_taxonomy_filter == true`); `filter_hide_empty: boolean` (def `true`, cond `show_taxonomy_filter == true`) |
| 19 | `core/pagination_controls` | Flatten *(chứa `responsive`)* | `pagination_mode: radio_buttons` (`none\|numbers\|prev_next\|compact`, def `"numbers"`); `prev_label: text` (`max_chars: 48`, cond `pagination_mode != none`); `next_label: text` (`max_chars: 48`, cond `pagination_mode != none`); `align: radio_buttons` (`left\|center\|right`, def `"center"`, `responsive: true`, cond `pagination_mode != none`); `appearance: select` (`outlined\|plain`, def `"outlined"`, cond `pagination_mode != none`) |
| 20 | `core/empty_fallback` | Scoped & Flatten | `hide_if_empty: boolean` (def `false`); `empty_message: text` (`max_chars: 200`, cond `hide_if_empty == false`) |

---

### 3. Tích hợp L10n (Structural Provenance), `schemas.rs` & `check-i18n.mjs --strict`

1. **Nguồn chuỗi dịch (`opendash-core` + `opendash.pot` / `opendash-vi.po`):**
   - Toàn bộ chuỗi hiển thị (`title`, `label`, `instructions`, `placeholder`, `options[].label`, `on_label`, `off_label`) trong `opendash-core::block_schema::field_sets` đều bọc trong `opendash_core::l10n::mark_msgid("...")` và xuất hàm `pub fn is_core_field_set_msgid(msgid: &str) -> bool`.
   - Bổ sung mã lỗi mới từ `field_sets` vào `cms/l10n/error_codes.json` và chạy extractor để cập nhật `cms/l10n/opendash.pot` + dịch đầy đủ tiếng Việt trong `cms/l10n/opendash-vi.po`.
2. **Bổ sung `on_label`/`off_label` & bỏ qua `"defaults"` đồng bộ cả 3 nơi:**
   - Trong [extract.rs](../../cms/crates/opendash-engine/src/l10n/extract.rs#L427-L444), bổ sung `"defaults"` vào skip list và thêm `"on_label"` / `"off_label"` vào metadata keys cần trích xuất.
   - Trong [metadata_sources.rs](../../cms/crates/opendash-engine/src/l10n/metadata_sources.rs#L142-L171), bổ sung `"defaults"` vào skip list và `"on_label"` / `"off_label"` vào metadata keys.
   - Trong [i18n-inventory.mjs](../../cms/scripts/i18n-inventory.mjs#L44-L45), thêm `"on_label"` và `"off_label"` vào `meta` (`authored` đã có `'defaults'`).
   - Trong `cms/admin/src/i18n/metadata.ts:11`, thêm `'defaults'` vào `authored`.
3. **Provenance Cấu trúc trên `PackageSource` & `MetadataBinding` (Không suy diễn chuỗi toàn cục):**
   - Trong `PackageSource` ([metadata_sources.rs](../../cms/crates/opendash-engine/src/l10n/metadata_sources.rs#L10-L16,L242-L261)): bổ sung `pub field_set_origins: Arc<BTreeMap<String, BTreeMap<String, String>>>` (khóa `block_id -> field_path -> "core/<set>"`) được nạp trực tiếp từ `StoredBlock.field_set_origins` trong `installed_packages.blocks_json` (kể cả khi `editor_sync.rs` hoặc `activate_revision.rs` đồng bộ theme), trong khi `schemas` vẫn giữ nguyên thuần `BlockSchema` để `trusted == Some(schema)` (`metadata_sources.rs:73`) khớp chính xác 100%. Cập nhật struct literal trong `completeness_tests.rs:79` & `metadata_benchmark_tests.rs:66`.
   - Trong `MetadataBinding` ([metadata_projection.rs](../../cms/crates/opendash-engine/src/l10n/metadata_projection.rs#L8-L15)): bổ sung `pub allow_core_fallback: bool` (mặc định `false` ở mọi caller khác: `completeness_tests.rs:33`, `metadata_sources.rs:85,93,180`, `routes/fields.rs:125`, `routes/plugin/settings_and_actions.rs:535`).
   - Trong `metadata_sources::walk`: khi duyệt vào phần tử của `schema.fields[]` (và lồng `fields[]` trong `Group`/`Repeater`), theo dõi đường dẫn `field_path` (nối `.` bằng `item["key"]`). Với mỗi metadata key trực tiếp (`label`/`instructions`/`placeholder`/`button_label`/`on_label`/`off_label` và `options/<i>/label`) thuộc block `theme`/`plugin`, chỉ bật `allow_core_fallback = true` khi **đồng thời thỏa mãn 2 điều kiện cấu trúc**: (1) `package.field_set_origins.get(block_id).and_then(|m| m.get(&field_path))` có tiền tố `"core/"` **VÀ** (2) `is_core_field_set_msgid(&msgid) == true`.
   - Trong `AdminLocaleView::translate`: luôn ưu tiên catalog của theme/plugin trước; chỉ khi catalog của gói chưa dịch **và** `binding.allow_core_fallback == true` mới tra tiếp trong `(L10nScope::Core, "opendash")`. Các field viết tay bởi theme/plugin hoặc user **không bao giờ** bị ghép nhầm chuỗi Core.
4. **Đồng bộ JSON Schema (`cms/crates/opendash-core/src/schemas.rs`):**
   - Cập nhật `"theme"` thêm `"block_field_sets": { "type": "object", "maxProperties": 64 }` **và tăng assertion `assert_eq!(theme_props.len(), 33)` trong `schemas.rs:450`** (`32 -> 33`).
   - Cập nhật `"block"` mô tả `fields` hỗ trợ `FieldSpec | BlockFieldSetDirective` (`oneOf`) + đồng bộ bản tóm tắt `opendash://docs/ai` nếu cần.

---

### 4. Lớp Tương thích Ngược `normalize_legacy_block_props` & Toàn bộ Ranh giới Nạp/Lưu/Render

1. **Hàm chuẩn hóa thuần Rust (`cms/crates/opendash-core/src/block_schema/legacy_props.rs`):**
   ```rust
   pub fn normalize_legacy_block_props(canonical_block_id: &str, props: &mut BTreeMap<String, Value>)
   pub fn normalize_legacy_block_props_for_schema(canonical_block_id: &str, schema: &BlockSchema, props: &mut BTreeMap<String, Value>)
   ```
   - `normalize_legacy_block_props_for_schema` kiểm tra trước các trường đích có tồn tại trong `schema.fields` trước khi đổi tên khóa (bảo đảm **synthetic mock `BlockSchema` trong unit test cũ** như `builder/tests/tests/mod.rs` vẫn hoạt động bình thường).
   - Bảng ánh xạ cho **Wave 1 (`11` blocks + alias `core/product-grid`)**:
     - Chung (`core/product-list`, `core/product-categories`, `core/related-products`, `core/list`): ép chuỗi số `"columns": "1".."6"` → số nguyên `1..6`; chuỗi số `"gap"` → số nguyên.
     - `core/product-list` (và alias `core/product-grid`):
       - `"aspect_ratio"`: `"square" -> "1_1"`, `"portrait" -> "3_4"`, `"landscape" -> "4_3"`.
       - Legacy `"category"` / `"tag"` string: giữ nguyên để `storefront_hydration` tra fallback nếu `category_ids` / `tag_ids` chưa có; `checks.rs` bỏ qua kiểm tra khóa lạ cho 2 khóa legacy này (giới hạn `<= 64` ký tự ASCII slug) và `"title"` (`<= 120` ký tự) giống `checks.rs:359-382` hiện nay.
     - `core/list`:
       - `"page_size"` → `"limit"` (khi `"limit"` chưa có và schema có `"limit"`).
       - `"entry_ids"` → `"include_ids"` (khi `"include_ids"` chưa có và schema có `"include_ids"`).
       - `"term_id"`: nếu `N > 0` → `"term_ids": [N]` (khi `"term_ids"` chưa có và schema có `"term_ids"`); luôn xóa khóa `"term_id"` (kể cả khi `0` hoặc `null`).
       - `"show_pagination": true/false` → `"pagination_mode": "numbers"/"none"` (khi `"pagination_mode"` chưa có) và luôn xóa khóa `"show_pagination"`.
     - `core/loop-item`:
       - `"surface_style"` → `"surface"` kèm ánh xạ giá trị **`"unstyled" -> "none"`** (khi `"surface"` chưa có; xóa `"surface_style"`).
     - `core/product-gallery`, `core/product-buy-box`, `core/related-products`, `core/product-reviews`:
       - `"product_id"`: nếu giá trị `0` hoặc `null` → đặt `"source_mode": "current"` (nếu chưa có) và xóa `"product_id"`; nếu `product_id > 0` → đặt `"source_mode": "specific"` (nếu chưa có).
       - `"aspect_ratio"` trên `product-gallery` & `related-products`: `"square" -> "1_1"`, `"portrait" -> "3_4"`, `"landscape" -> "4_3"`.
     - `core/product-categories` & `core/related-products` vs `core/product-reviews`:
       - `core/product-categories` & `core/related-products`: giữ tương thích legacy `"title"` trong `checks.rs` (tối đa `120` ký tự, giống `core/product-list`) và fallback render `"title"` nếu được đặt (khuyến khích dùng block `core/heading` riêng theo chuẩn `#743`).
       - `core/product-reviews`: ánh xạ `"title" -> "heading"` (xóa `"title"` sau khi map).
2. **Toàn bộ ranh giới gắn kết (không bỏ sót điểm nào):**
   - **Startup & Preset Catalog (`validate.rs:308`):** `validate_block_catalog_templates` chuẩn hóa `child.props` trên bản sao theo `child_schema` trước `child_schema.validate_values` (và cập nhật luôn `archive-loop/block.json`, `entry-related/block.json`, `list/block.json` về `"surface"`).
   - **Tất cả `BlockSchema` lookup:** Route 6 chỗ gọi `.get(&node.block_id)` chưa dùng `canonical_legacy_block_id` (`builder/document.rs:213`, `builder_blocks/tokens/refs.rs:189`, `storage/builder/patterns_and_refs.rs:9,128`, `storage/builder/context_and_lists/media_hydration.rs:39`, `storage/fields/write.rs:174`, `storage/overrides/candidates/publictemplatecontext.rs:293,396`) qua `canonical_legacy_block_id`.
   - **Tất cả Parser Lenient/Strict (`parser_state.rs`) & Retention Pin (`media_refs.rs:123`):** Trong `parse_blocks_internal` (`cms/crates/opendash-core/src/builder_blocks/parser_state.rs`), bất cứ khi nào `!catalog.is_empty()`, tự động gọi `normalize_legacy_block_props_for_schema` cho từng node theo schema active/inactive khớp `canonical_legacy_block_id`. Điều này bao phủ **mọi** caller của `parse_blocks_lenient_with_schemas`, `parse_blocks_strict_with_schemas`, và `parse_blocks_strict_preserving_inactive_with_schemas` (bao gồm `storage/entries/body_and_refs/html_policy.rs:191,195`, `storage/fields/write.rs:357-358`, `revisions/builder_refs.rs`, và `media_refs.rs::decode_layout_for_retention`).
   - **Đọc / Render / Lưu (`BuilderDocument` & Direct `resolve_lists_in_tx_for_locale`):**
     - Tích hợp `normalize_legacy_block_props_with_catalog` thẳng vào đầu `strip_document_default_props` (`storage/builder/mutations_and_save.rs:160`), tự động phủ 100% đường lưu & commit (`mutate_entry_builder.rs`, `override_write.rs`, `storage/patterns.rs:302`, `storage/cloud_library/commit.rs:127`) trước `validate_document_block_refs_in_conn`; đồng thời chuẩn hóa `doc` ở `storage/patterns.rs:357` (`duplicate_for_actor`) khi nhân bản pattern cũ.
     - Chuẩn hóa khi nạp snapshot/render (`entry_builder_snapshot.rs`, `render_entry_builder_preview.rs`, `resolve_2axis/render_public_builder.rs`, `entry_builder_body.rs`) **VÀ** chuẩn hóa trực tiếp `node.props` bên trong `resolve_lists_in_tx_for_locale` (`builderrendercontext.rs` / `list_query_resolver.rs`) trước khi đọc `include_ids`/`term_ids`/`limit` (bảo đảm mọi caller trực tiếp trên `BuilderDocument` thô như `storage/page/tests/s04_manual_list_tests.rs:231` chạy nguyên vẹn).
     - Chuẩn hóa bản sao cả `self` và `previous` trong `BuilderDocument::validate_for_save_with_html_policy` (`checks.rs`) lẫn `validate_document_block_refs_in_conn` / `collect_new_relational_checks` (`storage/fields/write.rs:187,308,357-358` + `load_term_ref_hydration_map_in_conn.rs`) để bảo toàn `upgrade_exempt` cho các ref cũ không thay đổi!
   - **Cập nhật rule `core/list` (`list_rules.rs` tách từ `checks.rs`):** Cho phép `taxonomy_key` mà không bắt buộc phải chọn `term_ids` (khớp thiết kế `core/entry_query`, nơi `term_ids` là tùy chọn), đồng thời nếu `term_ids` có giá trị thì bắt buộc `taxonomy_key` phải khác rỗng; cập nhật `taxonomy_builder_ast.rs` theo rule mới và kiểm tra `include_ids` (`1..=24` số nguyên dương không trùng). Cập nhật `storage/fields/write.rs:187,308,357-358` & `media_hydration.rs:47` & `storage/entries/list_query.rs` & `storage/entries/mutations_and_status/*` sang `include_ids` / `term_ids` / `exclude_ids` / `exclude_current`, và `agent_ops.rs` / `block_diff.rs` tương thích cả khóa mới lẫn fallback cũ.
   - **TypeScript (`cms/admin/src/builder/`):** Thêm `legacy_props.ts` (`normalizeLegacyBlockProps`) gọi trong `BuilderInspector.tsx` và sửa `BuilderEditorCore.tsx:200` (`surface: 'bordered'`).

---

### 5. Nâng cấp Hydration-Aware Template Queries (`od_products`, `od_query`, `od_query_page`, `od_terms`), C-SEC & Storage

#### 5.1. Giải mã đối tượng đã Hydrate & C-SEC Safe Query Calls
- Trong `cms/crates/opendash-engine/src/storage/template_queries/hydration_args.rs` *(mới)*:
  - `extract_hydrated_id_list(val, arg_name)` (giới hạn `<= 200` phần tử, mọi phần tử `i64 > 0`): chấp nhận cả `i64` nguyên thủy **LẪN** `ValueKind::Map` có `.id` (`i64 > 0`), bỏ qua phần tử rỗng/undefined.
  - `extract_hydrated_term_ids(val)` & `extract_term_filter(val)`: hỗ trợ `term_ids` (mảng `i64` hoặc mảng `{ id, slug }`), đơn `term_id`/`term_slug`, và `taxonomy_key` bí danh cho `taxonomy`.
  - Hỗ trợ `exclude_current: bool` qua `TemplateQueryBridge.current_entry_id: Option<i64>` — nối `.with_current_entry_id(...)` trên các single-entry callers (`public_render.rs`, `preview_context.rs`, `render_public_builder.rs`, `entry_builder_snapshot.rs`, `entry_builder_body.rs`, `template_data.rs`, `public_storefront.rs`, `wrap_entry_body_in_preview_shell_in_tx_with_budget.rs`, `preview_studio_with_cache_and_locale.rs`, `theme_layout.rs`; sử dụng helper gắn 1 dòng để `preview_studio_with_cache_and_locale.rs` giữ `< 600` LOC). Khi `exclude_current == true`, đưa `current_entry_id` vào cache key `QueryEntriesSpec` / `c_prods` (hoặc bỏ qua shared cross-entry extension cache).
  - Trong `queries.rs` (`od_query` / `od_query_page`):
    - Khi `query_mode == "manual"`: **bỏ qua `type_key` mặc định (`"post"`)** (trừ khi caller truyền `type` tường minh cùng lúc) để `include_ids` mixed CPT từ `core/entry_query` không bị lọc nhầm; nếu `include_ids` rỗng trả về `[]` ngay.
    - Mở rộng `parse_terms_query_spec` (`od_terms`): hỗ trợ truyền `pos_map` (`od_terms(query)`), `taxonomy_key`, `parent_only` (khi `true` & `parent_id.is_none()` lọc `tt.parent_id IS NULL`), `include_ids`, `query_mode`, clamp `limit` (`1..=200`), và đưa đầy đủ các trường này vào `TermsQuerySpec::cache_key`.
- **C-SEC Query Helpers (`opendash-template-sec`):**
  - Tạo `cms/crates/opendash-template-sec/src/template_sec/policy/block_query_helpers.rs` (`<= 200` LOC) và kết nối vào `theme_html_walker.rs`, `block_url_scopes.rs`, `block_stmt_walker.rs`, `block_filter_checks.rs`:
    - Mở rộng `UrlSourceKind` (`theme_html_walker.rs:4-11`) thêm `TrustedProduct` và `TrustedQueryResult(QueryResultKind)` (`Products | Entries | EntryPage | Terms`).
    - Chỉ cho phép truyền `FieldTemplateNode::Group` vào `od_products`/`od_query`/`od_query_page`/`od_terms` nếu **100% sub-field bên trong** thuộc kiểu query-safe (`Scalar`, `Boolean`, `EntryRef`, `TermRef` — từ chối ngay `Group` chứa `Link`, `Media`, `Gallery`, `Richtext`, `Group`, `Repeater`).
    - `Stmt::Set` (`block_stmt_walker.rs:425-437`) cho `{% set res = od_*(...) %}` binding `res` sang `Some(UrlSourceKind::TrustedQueryResult(kind))` mà không kích hoạt lỗi gán biến nhạy cảm; `is_safe_length_filter` (`block_filter_checks.rs:109`) cho phép `res | length` và `res.items | length` (`EntryPage`); `EntryPage` chỉ cho đọc các scalar phân trang (`page`, `per_page`, `total`, `total_pages`, `has_prev`, `has_next`) và cấm xuất thô `{{ res }}`.
    - `resolve_block_collection_source` (`block_filter_checks.rs:188`) ánh xạ `od_products(...)` / `TrustedQueryResult(Products)` → `UrlSourceKind::TrustedProduct`, `od_query(...)` / `TrustedQueryResult(Entries)` / `TrustedQueryResult(EntryPage).items` → `UrlSourceKind::TrustedEntry`, và `od_terms(...)` / `TrustedQueryResult(Terms)` → `UrlSourceKind::TrustedTerm`.
    - `classify_block_sensitive_expr` & `block_expr_touches_sensitive` (`block_url_scopes.rs:188-245`):
      - Với `TrustedProduct`: `.url` → `HrefUrl`, `.thumbnail_url` → `MediaUrl`, các scalar hiển thị an toàn (`.id`, `.slug`, `.title`, `.excerpt`, `.sku`, `.product_kind`, `.price_minor`, `.compare_at_minor`, `.price_formatted`, `.compare_at_formatted`, `.discount_percent`, `.in_stock`, `.on_sale`, `.variant_count`, `.default_variant_id`, `.rating_avg`, `.review_count`) → `None`, xuất thô `{{ p }}` hoặc thuộc tính lạ → `ObjectOrNonScalar`.
      - Với `TrustedEntry` & `TrustedTerm`: đối xứng `theme_url_scopes.rs` (`.url` → `HrefUrl`, `.cover_url` / `.featured_image.{url,thumbnail_url}` → `MediaUrl`, `.fields.<k>` qua `policy.entry_field_nodes` / `taxonomy_term_nodes`, scalar hiển thị an toàn `.id`/`.slug`/`.title`/`.excerpt`/`.name`/`.count`/`.published_at`/`.author_name` → `None`, xuất thô object → `ObjectOrNonScalar`).

#### 5.2. Nâng cấp `ProductCatalogQuery`, `storefront_filters.rs` & `storefront_hydration.rs`
- Tách bộ lọc SQL sang `cms/crates/opendash-engine/src/storage/commerce/storefront_filters.rs` (`<= 300` LOC) và collector sang `storefront_block_collectors.rs` (`<= 300` LOC) để `storefront.rs` & `storefront_hydration.rs` đều `< 450` LOC.
- Bổ sung vào `ProductCatalogQuery` (`storefront.rs` + cập nhật 2 struct literals tại `storefront_context.rs:249` và `storefront_taxonomy.rs:47` dùng `..Default::default()`):
  - `pub query_mode: Option<String>`
  - `pub include_ids: Option<Vec<i64>>` *(khi `query_mode == Some("manual")`: nếu rỗng trả ngay `total = 0, items = []`; khi có IDs, bind qua `json_each(?)`, dịch sang `locale` qua `translation_group_id`, lọc `published + not trashed`, khử trùng và bảo toàn đúng thứ tự ghim ban đầu)*
  - `pub category_ids: Option<Vec<i64>>`, `pub tag_ids: Option<Vec<i64>>`, `pub exclude_ids: Option<Vec<i64>>` *(mọi mảng bound qua `json_each(?)`, tối đa `200` IDs `> 0`; `category_ids` / `tag_ids` dịch sang `locale` qua `resolve_term_id_for_locale_in_conn`; sửa CTE đệ quy `cat_tree` thêm bộ đếm **`depth < 32`** và điều kiện **`tt.locale = locale`** chống chu trình và rò chéo locale)*
  - `pub on_sale: Option<bool>` *(lọc bằng **`EXISTS (SELECT 1 FROM commerce_variants v WHERE v.entry_id = e.id AND v.compare_at_minor IS NOT NULL AND v.price_minor > 0 AND v.compare_at_minor > v.price_minor)`** — chính xác 100% cho cả sản phẩm nhiều biến thể)*
  - `pub offset: Option<i64>` *(clamp `0..=200`, cộng vào `(page - 1) * limit + offset`)*
  - Sắp xếp mới: `"rating_desc"` (từ `commerce_product_reviews`), `"title_asc"`, `"menu_order_asc"`.
- **Ánh xạ `in_stock_only` an toàn trong `od_products` (`commerce_queries.rs`) & `storefront_hydration.rs`:**
  - `in_stock_only == true` → `query.in_stock = Some(true)`; `in_stock_only == false` → **`query.in_stock = None`** (tuyệt đối KHÔNG gán `Some(false)` kẻo lọc thành "chỉ hàng hết"!).
  - Giữ tương thích `in_stock: bool` trực tiếp khi truyền từ template theme (`od_products(in_stock=false)` vẫn chỉ giữ hành vi cũ nếu key là `in_stock` tường minh, còn key Field Set `in_stock_only` luôn tuân thủ quy tắc `true -> Some(true), false -> None`).
  - Cập nhật đầy đủ cache key `c_prods` (`commerce_queries.rs`) và `cat_cache` (`storefront_hydration.rs`) với mọi trường mới (`query_mode`, `include_ids`, `category_ids`, `tag_ids`, `exclude_ids`, `on_sale`, `offset`, `parent_only`) và clamp `limit` (`1..=24` commerce / `1..=48` `list_query_resolver`).
- **Hợp đồng `taxonomy_filter` trên `core/product-list` & `core/list` (Khớp 100% `core/archive-loop`):**
  - Thêm `pub filter_bars: BTreeMap<String, ArchiveTaxonomyFilterBar>` vào `BuilderCommerceHydration` (cho `core/product-list`) và `filter_bar: Option<ArchiveTaxonomyFilterBar>` vào `ResolvedList::Page` (cho `core/list`).
  - Khi `taxonomy_filter.show_taxonomy_filter == true`: pre-hydrate danh sách term theo `taxonomy_filter.filter_taxonomy` (mặc định `"product_cat"` với `core/product-list`, mặc định `type_key` taxonomy với `core/list`, tuân thủ `filter_hide_empty`), giải quyết **canonical term archive URL** qua `batch_canonical_term_paths_for_locale_in_tx`, kiểm chứng `filter_all_url` bằng `valid_safe_url` (fallback `/shop` cho `core/product-list`, archive CPT hoặc `#` cho `core/list`), và đánh dấu active nếu đang xem trang taxonomy tương ứng (`td.term.id == term.id`). Không sinh query param mới trên `QueryScope::Single`.

---

### 6. Cấu trúc Chi tiết 11 Core Blocks của Đợt 1 (Đã Kiểm Toán Chính Xác `<= 32` Top Data / `<= 48` Leaf / `<= 64` Specs)

| # | Block ID | Bố cục Tab & Field Sets sử dụng | Top Data / Leaf / Specs | Thay đổi Renderer, CSS/JS & Tương thích |
|---|---|---|---|---|
| 1 | `core/list` | `Tab(Content)`: `core/entry_query` (`flatten`), `core/taxonomy_filter_bar` (`key: "taxonomy_filter"`, Scoped), `core/pagination_controls` (`flatten`, `omit: ["align"]`, cond `query_mode != manual`), `core/empty_fallback` (`key: "empty_state"`, Scoped)<br>`Tab(Style)`: `layout` (`grid\|list`), `core/grid_layout` (`flatten`, `field_conditions: { "columns": [[{ "field": "layout", "op": "eq", "value": "grid" }]] }`), `core/entry_card_display` (`flatten`, `label: "Entry Card Display"`), `core/box_spacing` (`flatten`, `label: "Spacing"`) | `31` / `36` / `37` *(2 Tabs + 2 Accordions×2 + 31 data)* | `loop_list_renderer.rs` (tách từ `loop_engine.rs` & `blocks_runtime.rs`): hỗ trợ `term_ids[]`, `exclude_ids[]`, `exclude_current`, `limit <= 48`, `taxonomy_filter` bar, `pagination_mode`, `empty_state`, `entry_card_display` (cả default list trong `blocks_runtime` lẫn custom `core/loop-item`), `padding`/`margin`. `BuilderInspector.tsx` lọc bỏ 9 field của `entry_card_display` **VÀ** kiểm tra cấu trúc ẩn mọi cặp accordion `od_fs_acc_*`..`od_fs_end_*` có phần thân rỗng sau lọc (không hardcode index/label, giữ nguyên accordion `Spacing` kế tiếp). |
| 2 | `core/loop-item` | `layout` (`vertical\|horizontal`), `core/box_surface` (`flatten`, `defaults: { "surface": "bordered", "radius": "lg" }`), `core/box_spacing` (`flatten`, `omit: ["margin"]`), `card_link_to_entry` (`boolean`) | `8` / `8` / `8` | `loop_engine.rs` + `blocks_layout_surface.rs` + `scoped_css.rs`: hỗ trợ `surface` (`none\|flat\|subtle\|bordered\|elevated\|glass`), `tone`, `hover_effect` (`none\|lift\|border\|glow`), inline `bg_color` an toàn, `padding`, mapping legacy `"surface_style": "unstyled"` → `"surface": "none"`; sửa `list/archive-loop/entry-related` presets & `BuilderEditorCore.tsx:200`. |
| 3 | `core/product-list` | `Tab(Content)`: `core/product_query` (`flatten`), `core/taxonomy_filter_bar` (`key: "taxonomy_filter"`, Scoped, `defaults: { "filter_taxonomy": "product_cat" }`), `core/empty_fallback` (`flatten`)<br>`Tab(Style)`: `layout` (`grid\|row\|slider`), `core/grid_layout` (`flatten`), `core/carousel_controls` (`flatten`, `omit: ["slides_per_view", "gap"]`, `label: "Carousel Controls"`, `conditions: [[{ "field": "layout", "op": "eq", "value": "slider" }]]`), `core/product_card_display` (`flatten`, `label: "Product Card"`), `core/box_spacing` (`flatten`, `label: "Spacing"`) | `28` / `32` / `36` *(2 Tabs + 3 Accordions×2 + 28 data)* | `product_list.rs`, `product_card.rs`, `opendash-commerce.css`, `opendash-commerce.js`: cột responsive `1..=6` (`--od-cols-d/-t/-m`), `--od-grid-gap`, slider `data-show-arrows`, `data-show-dots`, `data-loop`, `data-autoplay` (pause hover/focus/`prefers-reduced-motion`), `taxonomy_filter` bar, `empty_fallback`, `product_card_display` (`4_5`, `card_surface: flat\|bordered\|elevated`), `box_spacing`, tương thích `core/product-grid` & `category`/`tag`/`title`. |
| 4 | `core/product-categories` | `Tab(Content)`: `core/term_query` (`flatten`, `omit: ["taxonomy_key", "include_ids"]`), `include_ids: term_ref` (`taxonomy: "product_cat"`, mult, max `24`, cond `query_mode == manual`), `show_count` (`boolean`)<br>`Tab(Style)`: `layout` (`cards\|pills`), `core/grid_layout` (`flatten`, `field_conditions: { "columns": [[{ "field": "layout", "op": "eq", "value": "cards" }]] }`), `core/box_spacing` (`flatten`) | `11` / `11` / `13` *(2 Tabs + 11 data)* | `categories_search.rs`: hỗ trợ `columns` responsive `1..=6`, `gap`, `parent_only`, chọn tay `include_ids`, `box_spacing`, giữ fallback render legacy `title`. |
| 5 | `core/product-search` | `placeholder` (`text`), `show_live_suggestions` (`boolean`), `show_button` (`boolean`), `button_label` (`text`, cond `show_button == true`), `core/box_spacing` (`flatten`, `omit: ["padding"]`) | `5` / `5` / `5` | `categories_search.rs`: ẩn `button_label` khi `!show_button`, thêm `margin` spacing. |
| 6 | `core/product-gallery` | `core/product_target` (`flatten`), `core/media_frame` (`flatten`, `omit: ["object_fit"]`, `defaults: { "aspect_ratio": "1_1", "radius": "lg" }`), `show_thumbnails` (`boolean`), `enable_lightbox` (`boolean`), `core/box_spacing` (`flatten`) | `8` / `8` / `8` | `gallery.rs` & `blocks_commerce/mod.rs`: gate `product_id` theo `source_mode == "specific"`, hỗ trợ `1_1|3_4|4_3|4_5|16_9`, `radius`, `box_spacing`. |
| 7 | `core/product-buy-box` | `Tab(Content)`: `core/product_target` (`flatten`), `button_label` (`text`), `show_sku` (`boolean`), `show_stock` (`boolean`), `show_buy_now` (`boolean`), `buy_now_label` (`text`, cond `show_buy_now == true`)<br>`Tab(Style)`: `sticky_mobile` (`boolean`), `core/box_surface` (`flatten`, `omit: ["hover_effect"]`), `core/box_spacing` (`flatten`) | `14` / `14` / `16` *(2 Tabs + 14 data)* | `buy_box.rs`: gate `product_id` theo `source_mode == "specific"`, áp `box_surface` + `box_spacing` lên vỏ ngoài Buy Box. |
| 8 | `core/cart-badge` | `label` (`text`), `href` (`text`), `show_icon` (`boolean`), `open_drawer` (`boolean`), `show_subtotal` (`boolean`), `core/box_spacing` (`flatten`, `omit: ["padding"]`) | `6` / `6` / `6` | `cart_widgets.rs`: thêm `margin` spacing, giữ nguyên `data-od-cart-badge` & `data-od-cart-trigger`. |
| 9 | `core/mini-cart` | `heading` (`text`), `checkout_label` (`text`), `display_mode` (`select`: `dropdown\|inline`), `core/box_surface` (`flatten`, `omit: ["hover_effect", "tone"]`), `core/box_spacing` (`flatten`) | `8` / `8` / `8` | `cart_widgets.rs`: áp `box_surface` + `box_spacing` lên card/dropdown, giữ nguyên `data-od-mini-cart*`. |
| 10 | `core/related-products` | `Tab(Content)`: `core/product_target` (`flatten`), `limit` (`number` `1..=12`, def `4`)<br>`Tab(Style)`: `core/grid_layout` (`flatten`, `defaults: { "columns": 4 }`), `core/product_card_display` (`flatten`, `omit: ["show_category"]`), `core/box_spacing` (`flatten`) | `12` / `12` / `14` *(2 Tabs + 12 data)* | `product_list.rs`: gate `product_id` theo `source_mode == "specific"`, cột responsive `1..=6` + `gap`, `product_card_display`, `box_spacing`, giữ fallback legacy `title`. |
| 11 | `core/product-reviews` | `core/product_target` (`flatten`), `heading` (`text`), `limit` (`number` `1..=20`, def `10`), `show_form` (`boolean`), `core/box_spacing` (`flatten`) | `7` / `7` / `7` | `blocks_commerce_reviews.rs`: gate `product_id` theo `source_mode == "specific"`, đọc `heading` (ánh xạ legacy `title -> heading`), thêm `box_spacing`. |

---

### 7. Phân chia Module & Kiểm soát Ngưỡng 600 LOC (`Feature-First`, Cấm `part_*`)

Mọi module mới hoặc tách ra đều giữ **`<= 480` LOC**, và mọi file cũ sửa trong đợt này giữ nghiêm ngặt **`< 600` LOC** theo `check-standards.py`:
- `cms/crates/opendash-core/src/block_schema/field_sets/` -> `mod.rs` (directive + expansion engine), `core_query_sets.rs`, `core_layout_sets.rs`, `core_content_sets.rs`, `tests.rs` (tất cả `<= 420` LOC).
- `cms/crates/opendash-core/src/block_schema/legacy_props.rs` -> pure-Rust normalizer + tests (`<= 380` LOC).
- `cms/crates/opendash-core/src/builder/validation/list_rules.rs` -> tách `validate_list_cross_fields` & kiểm tra `core/product-list`/`product-categories`/`related-products` khỏi `checks.rs` (`515` -> `~420` LOC).
- `cms/crates/opendash-template-sec/src/template_sec/policy/block_query_helpers.rs` -> tách logic C-SEC `od_products`/`od_query`/`od_terms` khỏi `block_url_scopes.rs` (`541` LOC) & `block_stmt_walker.rs` (`528` LOC).
- `cms/crates/opendash-engine/src/storage/commerce/storefront_filters.rs` & `storefront_block_collectors.rs` -> tách SQL filters & collector khỏi `storefront.rs` (`468` LOC) & `storefront_hydration.rs` (`477` LOC).
- `cms/crates/opendash-engine/src/storage/template_queries/hydration_args.rs` -> helper dùng chung giải nén ID/slug từ hydrated `entry_ref`/`term_ref` và `pos_map` cho `args.rs`, `commerce_queries.rs`, `field_filters.rs`, `queries.rs` (giảm độ phình).
- `cms/crates/opendash-engine/src/storage/builder/context_and_lists/list_query_resolver.rs` -> tách logic đọc props & lọc `core/list` khỏi `builderrendercontext.rs` (`562` -> `~400` LOC).
- `cms/crates/opendash-engine/src/page/loop_list_renderer.rs` -> tách phần render `core/list` (cả default card lẫn `core/loop-item` + pagination + taxonomy filter bar) khỏi `loop_engine.rs` (`577` -> `~410` LOC) và `blocks_runtime.rs` (`498` -> `~320` LOC).
- Các file sát ngưỡng nhưng sửa nhẹ bằng gọi helper 1–3 dòng (`routes/themes/file_editor_validation.rs` `566` LOC ủy thác `extract_theme_field_sets_from_sim_files` sang `theme/package.rs`; `preview_studio_with_cache_and_locale.rs` `585` LOC chỉ nối `.with_current_entry_id`) đều giữ **strict `< 600` LOC**; nếu vượt `585` LOC phải tách helper sang module con cùng tính năng ngay trong Slice tương ứng.

---

## Alternatives Considered

1. **Runtime Expansion (Bung Field Sets động khi API trả catalog hoặc lúc render React):**
   - *Lý do bác bỏ:* Sẽ buộc nhân đôi logic expansion và cycle check sang cả `opendash-template-sec` (`block_url_scopes.rs`), `storage/media_refs.rs`, `metadata_sources.rs`, `BlockSchema::validate_values`, `BuilderInspector.tsx` và MCP `get_block_schema`. Bung một lần ngay tại bước đọc `BlockSchema` biến toàn bộ hệ thống phía sau thành `Vec<FieldSpec>` thuần nhất không thay đổi hợp đồng V1.
2. **Dùng lại từ khóa `"presets"` hoặc `"field_groups"` trong `block.json`:**
   - *Lý do bác bỏ:* `"presets"` đã thuộc về `BlockPresetSpec` (variation `props` + `children`), còn `"field_groups"` là thực thể DB của ACF (`content_field_groups`). Đặt tên `"use_field_set"` / `"block_field_sets"` tạo ranh giới ngữ nghĩa 100% rõ ràng.
3. **Suy diễn chuỗi dịch L10n bằng tra bảng chuỗi tiếng Anh toàn cục (`is_core_field_set_msgid` đơn thuần):**
   - *Lý do bác bỏ:* Vi phạm bất biến `No string-equality inference` của `metadata_sources.rs`, dễ dịch nhầm field tự đặt tên bởi theme. Gắn provenance cấu trúc `field_set_origins` ngay lúc bung `core/*` và kiểm tra kép với `is_core_field_set_msgid` bảo đảm chính xác tuyệt đối 100%.
4. **Duy trì song song tên khóa cũ và mới trên `block.json` của Core Blocks thay vì dùng `normalize_legacy_block_props`:**
   - *Lý do bác bỏ:* Làm phình số lượng field vượt trần `32` top-level data fields, khiến Studio Sidebar hiện hai ô trùng chức năng và AI qua MCP không biết nên dùng tên khóa nào. Chuẩn hóa về 1 tên duy nhất kết hợp `normalize_legacy_block_props_for_schema` trên mọi ranh giới đọc/lưu/render giữ giao diện sạch tuyệt đối mà vẫn tương thích ngược 100%.

---

## Non-Functional Requirements

- **Bảo mật & C-SEC:**
  - `BlockFieldSetDirective` sử dụng `#[serde(deny_unknown_fields)]`; `RawBlockSchema` giữ `#[serde(deny_unknown_fields)]` và cấm `field_set_origins`; mọi khóa `pick`/`omit`/`defaults`/`field_conditions` phải khớp chặt data field tồn tại trong Field Set; giá trị `defaults` bị ép qua đầy đủ `validate_field_specs`.
  - Theme không được phép ghi đè namespace `core/*` hay gọi chéo Field Set của gói khác; phát hiện chu trình bằng 3-color DFS và chặn giới hạn sâu (`MAX_FIELD_SET_DEPTH = 4`, `MAX_THEME_FIELD_SETS = 64`).
  - `opendash-template-sec` chỉ cho phép truyền `Scoped` `Group` chứa các kiểu an toàn vào `od_products`/`od_query`/`od_query_page`/`od_terms`; vẫn chặn tuyệt đối rò `Richtext`/`Secret`/`Media` thô.
  - Các truy vấn mới (`include_ids`, `exclude_ids`, `category_ids`, `tag_ids`, `on_sale`) trong `storefront.rs` / `queries.rs` tiếp tục lọc cứng `publication_status = 'published'`, `trashed_at IS NULL`, `t.provider_status = 'active'`, `public = 1`, `locale` đang bật, và `cat_tree` khóa độ sâu `< 32`, không rò bản nháp ra public.
- **Hiệu năng & Bộ nhớ:**
  - Bộ 20 Core Field Sets lưu dưới dạng dữ liệu tĩnh/lazy `OnceLock` trong `opendash-core` với chi phí zero-SQL lúc bung schema.
  - Pre-hydration `taxonomy_filter` bar của `core/product-list` và `core/list` gộp batch theo node/locale (Zero-N+1).
- **Bảo toàn dữ liệu & Rollback:**
  - `0` SQL migration, không sửa dữ liệu thô trong DB khi nâng cấp; `normalize_legacy_block_props_for_schema` giữ nguyên `upgrade_exempt` cho ref cũ và bảo toàn `media_refs` qua mọi đợt nâng cấp. Có thể revert từng Slice hoặc toàn bộ branch `feat/block-field-sets-wave1` mà không ảnh hưởng dữ liệu site.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **Core Schema, Field Sets, Legacy Normalizer & Validation (`opendash-core`):**
  - `cms/crates/opendash-core/src/block_schema/field_sets/{mod.rs, core_query_sets.rs, core_layout_sets.rs, core_content_sets.rs, directive_rules.rs, expand.rs, tests.rs}` *(new)* — `BlockFieldSetDirective` (kèm `field_conditions`), `RawBlockFieldEntry`, `BlockFieldSetDecl`, `ExpandedBlockSchema`, 20 `core/*` Field Sets với `mark_msgid`, bộ bung Scoped/Flatten + Static Condition Pruning (`effective_value_for_spec`) + DFS cycle check (`<= 4`) + `field_set_origins` + `is_core_field_set_msgid`.
  - `cms/crates/opendash-core/src/block_schema/legacy_props.rs` *(new)* — `normalize_legacy_block_props`, `normalize_legacy_block_props_for_schema` + unit tests.
  - `cms/crates/opendash-core/src/block_schema/{mod.rs, validate.rs, tests.rs}` — Giữ nguyên 13 `pub` fields của `BlockSchema`, custom `Deserialize` qua `RawBlockSchema` (`#[serde(deny_unknown_fields)]`), `parse_block_schema_with_field_sets` trả `ExpandedBlockSchema`, chuẩn hóa `validate_block_catalog_templates` & dự phòng prefix `od_fs_`.
  - `cms/crates/opendash-core/src/theme/{declarations.rs, tests/tests/mod.rs}` — Thêm `block_field_sets: BTreeMap<String, BlockFieldSetDecl>` (`MAX_THEME_FIELD_SETS = 64`) vào `ThemeManifest` và `validate_structural()`.
  - `cms/crates/opendash-core/src/builder/{document.rs, agent_ops.rs, agent_ops_tests.rs, validation/{mod.rs, checks.rs, list_rules.rs}, tests/tests/{mod.rs, suite_02.rs}}`, `cms/crates/opendash-core/src/builder_blocks/{parser_state.rs, strict.rs, tokens/refs.rs}`, `cms/crates/opendash-core/src/revisions/block_diff.rs`, `cms/crates/opendash-core/src/schemas.rs` — `parse_blocks_internal` tự động chuẩn hóa khi `!catalog.is_empty()`, `BuilderDocument::normalize_legacy_block_props*`, routing 100% qua `canonical_legacy_block_id`, tách `list_rules.rs`, đồng bộ `schemas.rs` (`theme_props.len()` = `33`) & test fixtures.
- **Package Ingestion, L10n, C-SEC, Query Engine & Storage (`opendash-engine`, `opendash-template-sec`, `opendash-server`, `cms/l10n`, `cms/scripts`):**
  - `cms/crates/opendash-engine/src/theme/{mod.rs, package.rs, package_blocks.rs, types.rs, tests/s03_package_block_tests.rs}`, `cms/crates/opendash-engine/src/dev_mode/{service.rs, types.rs}`, `cms/crates/opendash-engine/src/plugin/{package.rs, package_stored.rs}`, `cms/crates/opendash-engine/src/storage/{plugin/{types.rs, write.rs}, overrides/preview_theme.rs, package_installations/lifecycle.rs, theme/{editor_sync.rs, live_bundle_builder.rs, read/activate_revision.rs}}`, `cms/crates/opendash-server/src/routes/themes/file_editor_validation.rs` — Hợp nhất `collect_package_blocks*` (`package_blocks.rs`) / `ParsedPackageBlock` truyền `block_field_sets` qua toàn bộ 12 call sites (10 files) + Code Editor `block`/`manifest` endpoints, lưu sidecar `field_set_origins` qua `StoredBlock` trong `installed_packages.blocks_json`.
  - `cms/crates/opendash-engine/src/l10n/{extract.rs, metadata_sources.rs, metadata_projection.rs, completeness_tests.rs, metadata_benchmark_tests.rs}`, `cms/crates/opendash-server/src/routes/{fields.rs, plugin/settings_and_actions.rs}`, `cms/l10n/{error_codes.json, opendash.pot, vi.po}`, `cms/scripts/{check-i18n-inventory.json, i18n-inventory.mjs}` — Bỏ qua `"defaults"`, thêm `"on_label"`/`"off_label"`, fallback provenance cấu trúc qua `PackageSource.field_set_origins` + `MetadataBinding.allow_core_fallback`, đồng bộ i18n strict.
  - `cms/crates/opendash-template-sec/src/template_sec/policy/{mod.rs, theme_html_walker.rs, block_query_helpers.rs, block_url_scopes.rs, block_stmt_walker.rs, block_filter_checks.rs}` & `tests/` — Allowlist query-safe `Group` calls vào `od_products`/`od_query`/`od_query_page`/`od_terms` và `TrustedQueryResult` / `TrustedProduct` / `TrustedEntry` / `TrustedTerm` dưới chính sách template.
  - `cms/crates/opendash-engine/src/storage/template_queries/{hydration_args.rs, args.rs, field_filters.rs, queries.rs, taxonomy_menu_queries.rs, commerce_queries.rs, bridge.rs, tests_rich.rs}` & single-entry callers (`storage/overrides/{public_render.rs, preview_context.rs, candidates/{publictemplatecontext.rs, preview_studio_with_cache_and_locale.rs, wrap_entry_body_in_preview_shell_in_tx_with_budget.rs}}, storage/builder/read_and_preview/entry_builder_snapshot.rs, storage/public_content/entry_builder_body.rs, routes/public_content/template_data.rs, routes/commerce/public_storefront.rs, routes/extensions/theme_layout.rs`) — Giải mã hydrated refs, `od_terms(query)`, `od_products(query)`, `od_query(query)`, `exclude_current` + cache keys; tách `taxonomy_menu_queries.rs` giữ `queries.rs < 600` LOC.
  - `cms/crates/opendash-engine/src/storage/commerce/{storefront.rs, storefront_filters.rs, storefront_hydration.rs, storefront_block_collectors.rs}` & `cms/crates/opendash-server/src/routes/commerce/{public_storefront.rs, storefront_context.rs, storefront_taxonomy.rs}` — `ProductCatalogQuery` nâng cao, `on_sale` `EXISTS`, `cat_tree` `depth < 32`, `taxonomy_filter` canonical bar.
  - `cms/crates/opendash-engine/src/storage/{media_refs.rs, patterns.rs, cloud_library/commit.rs, entries/{list_query.rs, body_and_refs/html_policy.rs, mutations_and_status/{validated_entry_block_refs_in_conn.rs, apply_builder_list_term_remap.rs, validate_filter_in_tx.rs}}, overrides/{override_write.rs, resolve_2axis/render_public_builder.rs, candidates/publictemplatecontext.rs}, public_content/entry_builder_body.rs, builder/{mutations_and_save.rs, patterns_and_refs.rs, read_and_preview/{entry_builder_snapshot.rs, mutate_entry_builder.rs}, context_and_lists/{builderrendercontext.rs, list_query_resolver.rs, list_hydration.rs, manual_list.rs, media_hydration.rs, render_entry_builder_preview.rs}}, fields/{write.rs, read/load_term_ref_hydration_map_in_conn.rs}, revisions/builder_refs.rs}` — Chuẩn hóa mọi ranh giới DB/builder (kể cả `patterns`, `cloud_library`, `html_policy`, `resolve_lists_in_tx_for_locale`), cập nhật `include_ids`/`term_ids`, bảo toàn `upgrade_exempt` & `media_refs`.
- **Builtin Blocks, Renderers, Assets, Admin, Showcase & Tests:**
  - `cms/crates/opendash-server/src/builtin_blocks/{list, loop-item, product-list, product-categories, product-search, product-gallery, product-buy-box, cart-badge, mini-cart, related-products, product-reviews, archive-loop, entry-related}/block.json`
  - `cms/crates/opendash-engine/src/page/{mod.rs, blocks_archive_filters.rs, loop_engine.rs, loop_list_renderer.rs, blocks_runtime.rs, scoped_css.rs, blocks_layout_surface.rs, blocks_commerce/{mod.rs, product_list.rs, product_card.rs, categories_search.rs, gallery.rs, buy_box.rs, cart_widgets.rs}, blocks_commerce_reviews.rs}` & `tests/m6_s05_tests/{suite_01.rs, suite_02.rs, suite_03.rs}`.
  - `cms/crates/opendash-server/src/builtin_themes/{opendash-commerce.css, opendash-commerce.js, opendash-tailwind.css}` & `cms/admin/src/tailwind-public-safelist.txt`.
  - `cms/admin/src/builder/{BuilderInspector.tsx, BuilderEditorCore.tsx, document/{legacy_props.ts, index.ts}}`, `cms/admin/src/i18n/metadata.ts`, `cms/admin/scripts/test-builder-legacy-props.mjs`.
  - `cms/examples/themes/opendash-storefront-theme/{blocks/featured-drop/{block.json, render.html}, patterns/{product_showcase.json, featured_categories.json}, index.html, single-product.html, archive.html, taxonomy.html, languages/*}` & `cms/fixtures/storefront-demo/blueprint.json`.
  - `.agents/skills/opendash-theme-authoring/{references/{theme-contract.md, studio-blocks-catalog.md}, scripts/check_theme_quality.py}`.
  - `cms/crates/opendash-server/tests/{builder.rs, builder/{field_sets_integration.rs, studio_template_blocks.rs}, commerce/storefront_and_blocks.rs, content/taxonomy_builder_ast.rs, i18n/translation_copy_on_create.rs}` & `cms/scripts/{run-tests.py, block_field_sets_wave1_e2e.py}`.

### Slice S01: Core `Block Field Set` Engine, 20 Core Field Sets & Legacy Normalizer (`opendash-core`)

- **Dependencies:** None
- **File Ownership:**
  - `cms/crates/opendash-core/src/block_schema/field_sets/{mod.rs, core_query_sets.rs, core_layout_sets.rs, core_content_sets.rs, directive_rules.rs, expand.rs, tests.rs}`
  - `cms/crates/opendash-core/src/block_schema/{legacy_props.rs, mod.rs, validate.rs, tests.rs}`
  - `cms/crates/opendash-core/src/theme/declarations.rs`
  - `cms/crates/opendash-core/src/builder/{document.rs, agent_ops.rs, agent_ops_tests.rs, validation/{mod.rs, checks.rs, list_rules.rs}, tests/tests/{mod.rs, suite_02.rs}}`
  - `cms/crates/opendash-core/src/builder_blocks/{parser_state.rs, strict.rs, tokens/refs.rs}`
  - `cms/crates/opendash-core/src/revisions/block_diff.rs`
  - `cms/crates/opendash-core/src/schemas.rs`
- **Acceptance Criteria:**
  - [ ] `BlockSchema` giữ nguyên đúng 13 `pub` fields, giải mã được cả `FieldSpec` thường lẫn `BlockFieldSetDirective` (`Scoped` và `Flatten`) qua `RawBlockSchema` (`#[serde(deny_unknown_fields)]`), hỗ trợ `pick`/`omit`/`defaults`/`conditions`/`field_conditions`, tạo accordion key chữ thường `od_fs_acc_{n}` / `od_fs_end_{n}` đơn điệu, giới hạn DNF `<= 8` OR-groups, Static Condition Pruning qua `effective_value_for_spec`, và xuất `ExpandedBlockSchema { schema, field_set_origins }`.
  - [ ] Đủ 20 `core/*` Field Sets đăng ký với `mark_msgid`, đi kèm `is_core_field_set_msgid`; `ThemeManifest.block_field_sets` kiểm tra `valid_snake_key` (`<= 64` sets), cycle DFS (`<= 4` depth) và cấm đè `core/*`.
  - [ ] `normalize_legacy_block_props_for_schema` ánh xạ idempotent toàn bộ legacy props Wave 1 (gồm `"surface_style": "unstyled" -> "none"`, `"term_id"`, `"show_pagination"`, `"product_id": 0`, `"title" -> "heading"` chỉ cho `product-reviews`), tự chạy trong `parse_blocks_internal` (`!catalog.is_empty()`), chuẩn hóa cả current & `previous` trong `checks.rs` + `validate_block_catalog_templates`, và toàn bộ `schemas.get` dùng `canonical_legacy_block_id`.
  - [ ] `list_rules.rs` tách khỏi `checks.rs` (`checks.rs < 450` LOC); `schemas.rs` cập nhật `"theme"` (`assert_eq!(theme_props.len(), 33)`) & `"block"`.
- **Rollback:** Revert commit Slice S01 trên `feat/block-field-sets-wave1`.

### Slice S02: Package Loaders, Strict Template Query Helpers & Cross-Domain L10n Pipeline (`opendash-engine`, `opendash-template-sec`, `opendash-server`, `cms/l10n`)

- **Dependencies:** `Slice S01`
- **File Ownership:**
  - `cms/crates/opendash-engine/src/theme/{mod.rs, package.rs, package_blocks.rs, types.rs, tests/s03_package_block_tests.rs}`
  - `cms/crates/opendash-engine/src/dev_mode/{service.rs, types.rs}`
  - `cms/crates/opendash-engine/src/plugin/{package.rs, package_stored.rs}`
  - `cms/crates/opendash-engine/src/storage/{plugin/{types.rs, write.rs}, overrides/preview_theme.rs, package_installations/lifecycle.rs, theme/{editor_sync.rs, live_bundle_builder.rs, read/activate_revision.rs}}`
  - `cms/crates/opendash-server/src/routes/themes/file_editor_validation.rs`
  - `cms/crates/opendash-engine/src/l10n/{extract.rs, metadata_sources.rs, metadata_projection.rs, completeness_tests.rs, metadata_benchmark_tests.rs}`
  - `cms/crates/opendash-server/src/routes/{fields.rs, plugin/settings_and_actions.rs}`
  - `cms/crates/opendash-template-sec/src/template_sec/policy/{mod.rs, theme_html_walker.rs, block_query_helpers.rs, block_url_scopes.rs, block_stmt_walker.rs, block_filter_checks.rs}`
  - `cms/l10n/{error_codes.json, opendash.pot, vi.po}`
  - `cms/scripts/{check-i18n-inventory.json, i18n-inventory.mjs}`
- **Acceptance Criteria:**
  - [ ] Toàn bộ 12 call sites `collect_package_blocks*` (10 files, gồm cả `plugin/package.rs` với `extra_sets = None`) và Code Editor `file_editor_validation.rs` (`manifest` `L282`, `block` `L350/L389`, `complete_blocks_from_map` `L51`, giữ `< 600` LOC nhờ helper trong `theme/package.rs`) đều nạp & kiểm định đúng `block_field_sets` với chẩn đoán `file:line:col`, và lưu `field_set_origins` vào sidecar `StoredBlock` trong `installed_packages.blocks_json`.
  - [ ] `metadata_sources.rs` giữ `trusted == Some(schema)` trên thuần `BlockSchema` và bật `MetadataBinding.allow_core_fallback` dựa vào `PackageSource.field_set_origins` + `is_core_field_set_msgid`; `extract.rs` / `metadata_sources.rs` / `i18n-inventory.mjs` bỏ qua `"defaults"` và trích xuất `"on_label"`/`"off_label"`; `node cms/scripts/check-i18n.mjs --strict` đạt `0` lỗi.
  - [ ] `opendash-template-sec` (`block_query_helpers.rs` + `theme_html_walker.rs` + `block_url_scopes.rs` + `block_stmt_walker.rs` + `block_filter_checks.rs`) allowlist gọi `od_products`/`od_query`/`od_query_page`/`od_terms` nhận `Scoped` `Group` chỉ gồm `Scalar`/`Boolean`/`EntryRef`/`TermRef` và phân loại đầy đủ `TrustedQueryResult` (`| length`, `page.items`) + `TrustedProduct`/`TrustedEntry`/`TrustedTerm` (chặn raw object/unknown attrs) dưới C-SEC.
- **Rollback:** Revert commit Slice S02 trên `feat/block-field-sets-wave1`.

### Slice S03: Hydration-Aware `od_products` / `od_query` / `od_terms` & DB Storage Normalization (`opendash-engine`, `opendash-server`)

- **Dependencies:** `Slice S01`, `Slice S02`
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/template_queries/{hydration_args.rs, args.rs, field_filters.rs, queries.rs, taxonomy_menu_queries.rs, commerce_queries.rs, bridge.rs, tests_rich.rs}`
  - `cms/crates/opendash-engine/src/storage/commerce/{storefront.rs, storefront_filters.rs, storefront_hydration.rs, storefront_block_collectors.rs}`
  - `cms/crates/opendash-server/src/routes/commerce/{public_storefront.rs, storefront_context.rs, storefront_taxonomy.rs}`
  - `cms/crates/opendash-engine/src/storage/overrides/{public_render.rs, preview_context.rs, override_write.rs, resolve_2axis/render_public_builder.rs, candidates/{publictemplatecontext.rs, preview_studio_with_cache_and_locale.rs, wrap_entry_body_in_preview_shell_in_tx_with_budget.rs}}`
  - `cms/crates/opendash-engine/src/storage/public_content/entry_builder_body.rs`
  - `cms/crates/opendash-engine/src/storage/{patterns.rs, cloud_library/commit.rs}`
  - `cms/crates/opendash-engine/src/storage/entries/{list_query.rs, body_and_refs/html_policy.rs, mutations_and_status/{validated_entry_block_refs_in_conn.rs, apply_builder_list_term_remap.rs, validate_filter_in_tx.rs}}`
  - `cms/crates/opendash-engine/src/storage/builder/{mutations_and_save.rs, patterns_and_refs.rs, read_and_preview/{entry_builder_snapshot.rs, mutate_entry_builder.rs}, context_and_lists/{builderrendercontext.rs, list_query_resolver.rs, list_hydration.rs, manual_list.rs, media_hydration.rs, render_entry_builder_preview.rs}}`
  - `cms/crates/opendash-engine/src/storage/{media_refs.rs, fields/{write.rs, read/load_term_ref_hydration_map_in_conn.rs}, revisions/builder_refs.rs}`
  - `cms/crates/opendash-server/src/routes/{public_content/template_data.rs, extensions/theme_layout.rs}`
- **Acceptance Criteria:**
  - [ ] `od_products(query)`, `od_query(query)`, `od_query_page(query)`, và `od_terms(query)` giải mã được cả ID thô lẫn hydrated refs (`{ id, slug, ... }`), hỗ trợ `query_mode == "manual"` (bỏ qua `type_key` default `"post"`, rỗng `include_ids` trả `[]`), `in_stock_only == false -> None`, `parent_only`, `exclude_current` (nối `current_entry_id` từ mọi single-entry caller + cache keys đầy đủ; giữ `preview_studio_with_cache_and_locale.rs < 600` LOC), và clamp `limit` / `offset`.
  - [ ] `ProductCatalogQuery` hỗ trợ `include_ids` (thứ tự ghim + locale), `category_ids` / `tag_ids` (dịch locale, `cat_tree` `depth < 32` + `tt.locale`), `exclude_ids`, `on_sale` (variant-level `EXISTS`), `offset`, và sắp xếp mới; `storefront_block_collectors.rs` tách khỏi `storefront_hydration.rs` (`< 450` LOC) và pre-hydrate `filter_bars` canonical.
  - [ ] `strip_document_default_props` (`mutations_and_save.rs`), `patterns.rs`, `cloud_library/commit.rs`, `html_policy.rs`, `media_refs.rs`, `mutate_entry_builder.rs`, `override_write.rs`, `entry_builder_snapshot.rs`, `render_public_builder.rs`, `entry_builder_body.rs`, `load_term_ref_hydration_map_in_conn.rs`, `fields/write.rs:187,308,357-358`, `entries/list_query.rs`, `entries/mutations_and_status/*` đồng bộ chuẩn hóa legacy + bảo toàn `upgrade_exempt`; `resolve_lists_in_tx_for_locale` (`builderrendercontext.rs` / `list_query_resolver.rs`, `< 450` LOC) chuẩn hóa `node.props` trực tiếp để `s04_manual_list_tests.rs:231` qua sạch.
- **Rollback:** Revert commit Slice S03 trên `feat/block-field-sets-wave1`.

### Slice S04: Wave 1 `11` Builtin Block Schemas & Page Renderers (`opendash-server`, `opendash-engine`, `cms/admin`)

- **Dependencies:** `Slice S01`, `Slice S03`
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/{list, loop-item, product-list, product-categories, product-search, product-gallery, product-buy-box, cart-badge, mini-cart, related-products, product-reviews, archive-loop, entry-related}/block.json`
  - `cms/crates/opendash-engine/src/page/{loop_engine.rs, loop_list_renderer.rs, blocks_runtime.rs, scoped_css.rs, blocks_layout_surface.rs, blocks_commerce/{mod.rs, product_list.rs, product_card.rs, categories_search.rs, gallery.rs, buy_box.rs, cart_widgets.rs}, blocks_commerce_reviews.rs}`
  - `cms/crates/opendash-server/src/builtin_themes/{opendash-commerce.css, opendash-commerce.js, opendash-tailwind.css}`
  - `cms/admin/src/tailwind-public-safelist.txt`
- **Acceptance Criteria:**
  - [ ] Toàn bộ 11 `block.json` của Đợt 1 sử dụng `use_field_set` chuẩn đúng bảng §6 (`<= 32` top data, `<= 48` leaf, `<= 64` total specs), và `archive-loop`/`entry-related`/`list` cập nhật `"surface"` cho `core/loop-item` presets.
  - [ ] Render `core/list` (`loop_list_renderer.rs` xử lý cả default & `core/loop-item`), `core/loop-item` (`none`/`flat`/`subtle`/`bordered`/`elevated`/`glass` + `tone` + `hover_effect` + `bg_color` + `scoped_css.rs`), và 9 blocks Commerce (`columns` `1..=6` responsive, `carousel_controls` CSS/JS, `taxonomy_filter` canonical bar, `product_target` gate theo `source_mode == "specific"`, `box_surface`, `box_spacing`, fallback legacy `title`/`category`/`tag`).
  - [ ] `loop_engine.rs <= 480` LOC, `blocks_runtime.rs <= 420` LOC, và `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css < 120 KiB` (`122,880` bytes).
- **Rollback:** Revert commit Slice S04 trên `feat/block-field-sets-wave1`.

### Slice S05: Studio Inspector TS Normalizer, Storefront Custom Block Showcase & Skill Contract Docs

- **Dependencies:** `Slice S02`, `Slice S04`
- **File Ownership:**
  - `cms/admin/src/builder/document/{legacy_props.ts, index.ts}`
  - `cms/admin/src/builder/{BuilderInspector.tsx, BuilderEditorCore.tsx}`
  - `cms/admin/src/i18n/metadata.ts`
  - `cms/admin/scripts/test-builder-legacy-props.mjs`
  - `cms/examples/themes/opendash-storefront-theme/{blocks/featured-drop/{block.json, render.html}, patterns/{product_showcase.json, featured_categories.json}, index.html, single-product.html, archive.html, taxonomy.html, languages/*}`
  - `cms/fixtures/storefront-demo/blueprint.json`
  - `.agents/skills/opendash-theme-authoring/{references/{theme-contract.md, studio-blocks-catalog.md}, scripts/check_theme_quality.py}`
  - `.agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py`
- **Acceptance Criteria:**
  - [ ] Studio Inspector chuẩn hóa node legacy qua `normalizeLegacyBlockProps`, lọc bỏ 9 field của `core/entry_card_display` và dùng **kiểm tra cấu trúc** ẩn mọi nhóm accordion `od_fs_acc_*`..`od_fs_end_*` có phần thân rỗng sau lọc khi `core/list` chứa `core/loop-item` (không hardcode index/label); `BuilderEditorCore.tsx:200` chèn `surface: 'bordered'`; `metadata.ts` bỏ qua `'defaults'`; unit test Node đạt 100%.
  - [ ] `opendash-storefront-theme` có custom block `featured-drop` sử dụng `{"use_field_set": "core/product_query", "key": "query", ...}` + `{% set items = od_products(query) %}` và cập nhật `single-product.html` / `product_showcase.json` chuẩn mới.
  - [ ] `check_theme_quality.py` nhận diện `"block_field_sets"` trong `MANIFEST_KEYS` và bung/kiểm tra `use_field_set` trong `_walk_fields_for_block_rules`, đạt 100% cùng `sync_contract_check.py` và `opendash --check-theme`.
- **Rollback:** Revert commit Slice S05 trên `feat/block-field-sets-wave1`.

### Slice S06: Integration Tests, Playwright E2E & Tier 1 Verification Gate

- **Dependencies:** `Slice S01`–`Slice S05`
- **File Ownership:**
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/{suite_01.rs, suite_02.rs, suite_03.rs}`
  - `cms/crates/opendash-server/tests/{builder.rs, builder/{field_sets_integration.rs, studio_template_blocks.rs}, commerce/storefront_and_blocks.rs, content/taxonomy_builder_ast.rs, i18n/translation_copy_on_create.rs}`
  - `cms/scripts/{run-tests.py, block_field_sets_wave1_e2e.py}`
- **Acceptance Criteria:**
  - [ ] Test Rust kiểm chứng: bung `core/*` + `theme.json -> block_field_sets` (`Scoped` 2 lần, `Flatten`, `pick`/`omit`/`defaults`/`field_conditions`/static pruning, cycle reject), provenance L10n fallback, C-SEC allowlist trên `od_products(query)` / `od_query(query)` / `od_terms(query)`, `on_sale` multi-variant, `upgrade_exempt` cho doc cũ, và tương thích ngược `core/product-grid` / `core/list` / `core/loop-item`.
  - [ ] Đồng bộ `taxonomy_builder_ast.rs`, `suite_03.rs`, `v2_blocks_test.rs`, `i18n/translation_copy_on_create.rs:492` (`"term_id"` -> `"term_ids": [cat_en_id]` và `!el.props.contains_key("term_id")`), và thêm `("field_sets/", {"builder", "theme"})` vào `run-tests.py`.
  - [ ] E2E Chrome Playwright (`block_field_sets_wave1_e2e.py` + `commerce_core_e2e.py`) kiểm chứng UI Studio Inspector (nhãn tiếng Việt trên Field Set của Core & Custom Block, chỉnh `core/product-list` `slider` + `taxonomy_filter` + `entry_ref`), storefront render & zero overflow, và đạt 100% Tầng 1.
- **Rollback:** Revert commit Slice S06 trên `feat/block-field-sets-wave1`.

---

### Verification Plan

- **Tầng 0 (giữa các Slice trung gian `S01`–`S05`):**
  ```bash
  python3 cms/scripts/run-tests.py --check
  npm --prefix cms/admin run typecheck
  ```
- **Tầng 1 (gom một đợt cuối Slice S06 sau khi đồng bộ `origin/main` 1 lần):**
  ```bash
  python3 cms/scripts/check-tier1-fast.py
  python3 cms/scripts/check-standards.py --self-test
  python3 cms/scripts/check-plans.py --self-test
  python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py
  node cms/scripts/check-i18n.mjs --strict
  cargo fmt --manifest-path cms/Cargo.toml --all --check
  npm --prefix cms/admin run build
  node cms/admin/scripts/test-builder-legacy-props.mjs
  python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/examples/themes/opendash-storefront-theme --opendash-bin cms/target/debug/opendash
  python3 cms/scripts/run-tests.py --changed
  python3 cms/scripts/block_field_sets_wave1_e2e.py
  python3 cms/scripts/commerce_core_e2e.py
  git diff --check
  ```
