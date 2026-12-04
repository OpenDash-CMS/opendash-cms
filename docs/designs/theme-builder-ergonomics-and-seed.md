# Responsive Builder Layout, Contact Form Schema UX, Dynamic CPT Loops & Theme Demo Seed (Spec B)

- **Status:** Draft
- **Author:** Orion / Elephant
- **Created:** 2026-12-04
- **Baseline:** `1761884e4`
- **Related Specs & ADRs:** [Spec A — Live-Editable Auto-Discovered Themes](live-editable-auto-discovered-themes.md) (PR #674, `1761884e4`), [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md), [Studio Template Blocks & Loop](studio-template-blocks-and-loop.md), [Phase 2 Blueprint & MCP](ai-agent-blueprint-mcp-and-tokens.md)
- **Migrations:** `0` (zero SQL schema changes; zero new `sqlite_schema` objects)
- **New Dependencies:** `0` (zero new Rust crates or npm packages)
- **Feature Branch:** `feat/theme-builder-ergonomics-and-seed`

---

## Overview

Sau khi **Spec A** (PR #674, `1761884e4`) hoàn tất việc gỡ khóa SHA-256 runtime cho theme thư mục, bổ sung auto-discovery template thẳng tại root theme, đồng bộ ADR-0020 Trusted Theme Engine (`scroll-behavior:`, `partials/`/`layouts/`/`macros/`, `url('')`, `<input type="email|date">`, `diagnostics[]` `file:line:col`) và Admin Theme Code Editor, **Spec B** xử lý trọn vẹn nhóm vướng mắc còn lại trong thực tế dựng theme (`THEME_DEV_NOTES.md`) xoay quanh **Page Builder Layout, Responsive Media, Contact Form Schema, Dynamic CPT Queries, Block C-SEC Ergonomics và Theme Demo Seeding**:

1. **Responsive `<picture>` & Layout Primitives (`od_image`, `core/section`, `core/row`, `core/column`):** Hỗ trợ `picture_class` (và tự thêm `class="contents"` khi ảnh dùng `h-full` / `inset-0` / `absolute` / `fixed`), thêm `bleed` + tối ưu inline `style` có điều kiện cho `core/section` để không xung đột độ ưu tiên CSS, tự động kích hoạt `grid_12` khi cột có `span`, sửa cascade responsive `columns` để không bỏ mất `grid-cols-1` trên mobile, bổ sung `stack_below` (`md` | `lg` | `none`) và `min-w-0` chống tràn ngang cột.
2. **Contact Form Schema & UX (`FormField` + SSR + Admin UI):** Cho phép cấu hình `placeholder`, `default_value` và `col_span` (`1..=12`) ngay trong `FormSchema` (`0` SQL migration), dựng lưới 12 cột `.builder-contact-grid` trong `core/contact-form`, bản địa hóa chuỗi nút gửi mặc định qua `CoreL10n`, và cập nhật giao diện `ContactPanel.tsx` + `en`/`vi` l10n.
3. **Page Builder Dynamic CPT Loops & C-SEC Block Ergonomics:** Mở đầy đủ sắp xếp (`published_at_desc`, `menu_order_asc`, `title_asc`), `show_pagination` và `gap` cho `core/list`; thêm `surface_style: "unstyled"` cho `core/loop-item`; mở khóa chiếu dữ liệu công khai đầy đủ (`slug`, `type_key`, `cover_url`, `cover_media`, `terms`, `fields.*` kể cả trường media có provenance) vào declarative blocks trong `core/loop-item` để hiển thị trực tiếp CPT (`tour`, `post`, ...) trong Page Builder mà không trùng lặp nguồn dữ liệu; đồng thời truyền `ThemeUrlPolicy` của active theme vào validator/cache block, mở filter đọc kích thước an toàn (`| length`, `| count`, `| first`, `| last`) và `| default("<static-safe-url>")` cho `href`.
4. **Theme Demo Seeding (`SiteBlueprintV1` + `opendash seed`):** Mở rộng `SiteBlueprintV1` hỗ trợ `media[]`, `contact_forms[]`, `entries[].{excerpt,page_layout_key,terms}` cùng tham chiếu `"$media:<key>"` / `"$form:<slug>"` và lệnh CLI `opendash seed <dir-or-file>` (kèm `--assets-dir`), chặn tuyệt đối đọc file cục bộ `media[].file` qua HTTP/MCP để chống LFI.

---

## The Problem

Qua kiểm tra trực tiếp mã nguồn tại `1761884e4`, một số điểm trong ghi chú ban đầu (`THEME_DEV_NOTES.md`) đã được giải quyết sẵn ở `main`:
- `CoreL10n::select_placeholder` (`cms/crates/opendash-server/src/content_render/l10n.rs#L156`) đã dùng `tr("-- Select --")` kèm bản dịch `vi.po` thay cho chuỗi hardcode.
- `css_trust.rs` (`cms/crates/opendash-server/src/template_sec/css_trust.rs#L6-L55`) và Spec A đã mở `scroll-behavior: smooth;`, `@import` nội bộ hợp lệ, `<input type="email|date">`, `| length` trên repeater `theme.json`, và `style="background-image: url('{{ entry.cover_url }}')"`.
- `cms/admin/src/tailwind-public-safelist.txt` (`#L3-L126`) đã safelist sẵn `contents`, `col-span-1..12`, `md:col-span-1..12`, `lg:col-span-1..12`, `aspect-[4/5]`.

Tuy nhiên **4 nhóm vướng mắc thực tế sau đây vẫn đang tồn tại trên `main@1761884e4`:**

| Vướng mắc thực tế | Vị trí mã nguồn tại `1761884e4` | Nguyên nhân gốc rễ |
| :--- | :--- | :--- |
| **`<picture>` của `od_image()` không nhận class, làm xẹp chiều cao `h-full` và đẩy chữ hero xuống ngoài `overflow-hidden`** | `cms/crates/opendash-core/src/media/render.rs#L147-L233`, `cms/crates/opendash-server/src/template_sec/image_nonces.rs#L244-L460`, `cms/crates/opendash-server/src/page/media_render.rs#L58-L74` | `render_responsive_picture_html` chỉ gắn `input.class` vào `<img>`, luôn xuất `<picture>` trơn (mặc định `display: inline`), không có tham số `picture_class` cũng như không nhận diện class layout (`h-full`, `absolute`, `inset-0`). |
| **`core/section` luôn gắn inline `style="background-color:var(--od-sec-bg,transparent)"` và padding cố định; chưa có `bleed`** | `cms/crates/opendash-server/src/builtin_blocks/section/block.json#L16-L163`, `cms/crates/opendash-server/src/page/blocks_layout.rs#L142-L206` | Không có prop `bleed`; mọi section đều phát `inline style` (`background-color`, `background-image`, `min-height`) khiến class custom trên section phải dùng `!important` để thắng specificity hoặc căn tràn viền. |
| **`core/row` không tự kích `grid_12` khi cột đặt `span`, bỏ mất `grid-cols-1` ở mobile khi responsive thiếu `mobile`, thiếu `min-w-0`** | `cms/crates/opendash-server/src/page/blocks_layout.rs#L208-L390`, `cms/crates/opendash-server/src/page/blocks_interactive.rs#L119-L128`, `cms/crates/opendash-server/src/page/loop_engine.rs#L131-L147`, `cms/crates/opendash-server/src/builtin_blocks/row/block.json` | Chỉ bật `col-span-*` khi `layout_mode == "grid_12"`; khi `responsive` có `{desktop: 2}` nhưng bỏ qua `mobile`, `responsive_i64_cascade` chép `d -> t -> m`, nên `grid-cols-{m}` trở thành `grid-cols-2` trên `390px`; `core/column` thiếu `min-w-0` nên dễ tràn ngang lưới; `md:` cứng (`768px`) chưa có tùy chọn stack `< 1024px` (`lg:`). |
| **`core/contact-form` thiếu `placeholder`, `default_value`, `col_span`; default `submit_label` hardcode tiếng Anh** | `cms/crates/opendash-core/src/contact.rs#L28-L214`, `cms/crates/opendash-server/src/page/cache_types/cache.rs#L20-L112`, `cms/crates/opendash-server/src/page/blocks_runtime.rs#L328-L335`, `cms/admin/src/features/contact/ContactPanel.tsx` | `FormField` chỉ có 5 trường cơ bản (`#[serde(deny_unknown_fields)]`), SSR dựng mọi field thành `div` dọc `1` cột không hỗ trợ `placeholder`/`default_value`, và `blocks_runtime.rs#L335` đặt `"Send Message"` trực tiếp thay vì qua `CoreL10n`. |
| **`core/list` + `core/loop-item` + block context hạn chế CPT dynamic cards trong Page Builder** | `cms/crates/opendash-server/src/builtin_blocks/list/block.json`, `cms/crates/opendash-server/src/builtin_blocks/loop-item/block.json#L38-L104`, `cms/crates/opendash-server/src/storage/builder/context_and_lists/builderrendercontext.rs#L187-L303`, `cms/crates/opendash-server/src/page/loop_engine.rs#L220-L552`, `cms/crates/opendash-server/src/page/theme_block_context.rs#L5-L43`, `cms/crates/opendash-server/src/template_sec/policy/part_block_scopes.rs#L120-L168` | `builderrendercontext.rs#L187-L190` chỉ map 2 giá trị `sort` dù `PublishedListSort` đã hỗ trợ 7 mode; `core/list` luôn ép `gap:16px` và hiện phân trang; `core/loop-item` luôn bọc border + `padding: 16px`; nghiêm trọng nhất là `theme_block_context.rs#L23-L26` lọc bỏ toàn bộ `entry.fields` trừ `"summary"`, và `part_block_scopes.rs` không khai báo `entry.slug`, `entry.type_key`, `entry.cover_media`, `entry.terms` hay custom fields cho block trong loop dù `inspect_loop_projection_nodes` (`cms/crates/opendash-core/src/builder/types.rs#L143-L145`) đã tải đủ data. |
| **C-SEC block validator thiếu active theme `options` policy, chặn `| length` trên collection nhạy cảm, chặn `| default("#id")` trong `href`** | `cms/crates/opendash-server/src/template_sec/policy/block_url_scopes.rs#L3-L61,#L400-L428,#L511-L533`, `cms/crates/opendash-server/src/template_sec/policy/block_stmt_walker.rs#L516-L582`, `cms/crates/opendash-server/src/template_sec/policy/theme_url_scopes.rs#L357-L384`, `cms/crates/opendash-server/src/page/render.rs#L35-L79` | `BlockSchemaTemplateContext::from_schema_with_children` tạo `ThemeUrlPolicy` rỗng nên block không biết schema `repeater` của `theme.json`; `block_url_scopes.rs#L404-L420` chặn mọi filter khác ngoài `media \| default(...)` trên biến nhạy cảm (chặn cả `\| length`); `is_href_only_expr` và `is_valid_block_url_expr` không cho phép fallback `\| default("<safe_url>")` cho `HrefUrl`. |
| **`SiteBlueprintV1` chưa seed được media file cục bộ, `entry.terms`/`excerpt`/`page_layout_key` và `contact_forms`** | `cms/crates/opendash-core/src/blueprint/mod.rs#L106-L164`, `cms/crates/opendash-server/src/storage/blueprint/mod.rs#L25-L456`, `cms/crates/opendash-server/src/cli.rs#L78-L193` | Developer dựng demo/theme mới vẫn phải viết script Python gọi hàng chục API riêng lẻ để upload ảnh, gán taxonomy term cho bài/CPT, tạo `contact_forms` và điền ID ảnh thật vào `builder_blocks`/`fields`. |

---

## Goals

1. **Responsive Media & Layout Builders mượt mà chuẩn Tailwind:**
   - `od_image()` hỗ trợ `picture_class` tường minh và mặc định layout-transparent (`class="contents"`) khi `class` có `h-full` / `inset-0` / `absolute` / `fixed` (trừ khi truyền `picture_class`).
   - `core/section` có tùy chọn `bleed: true`, không phát inline style rỗng (`min-height:0px`, `bg:transparent`, `bg-img:none`) khi không cấu hình thuộc tính tương ứng.
   - `core/row` + `core/column` tự bật `grid_12` khi có cột khai `span` (và `layout_mode` không bị khóa khác), sửa mobile default `grid-cols-1` khi `responsive.mobile` không đặt, hỗ trợ `stack_below` (`md` | `lg` | `none`) và `min-w-0` chống tràn nội dung.
2. **Contact Form linh hoạt & bản địa hóa hoàn chỉnh:**
   - Thêm `placeholder`, `default_value`, `col_span` (`1..=12`) vào `FormField` trong `opendash-core` với validation chặt chẽ, dựng grid 12 cột + rendered attributes an toàn ở `core/contact-form`, bản địa hóa nút gửi mặc định qua `CoreL10n`, và UI Admin đầy đủ tại Contact Forms.
3. **Page Builder truy vấn CPT động một nguồn dữ liệu & C-SEC Block chính xác hơn:**
   - `core/list` hỗ trợ chọn `sort` (mới nhất theo ID/ngày đăng, cũ nhất, `menu_order`, tiêu đề), tắt/bật phân trang (`show_pagination`), chỉnh `gap`, sửa cột mobile; `core/loop-item` có `surface_style: "unstyled"`.
   - `theme_block_context.rs` + `part_block_scopes.rs` mở chiếu đầy đủ thông tin công khai (`slug`, `type_key`, `cover_url`, `cover_media`, `terms`, `fields.*` gồm media provenance) cho custom block trong `core/loop-item`.
   - Block validator nhận biết schema `options` + CPT fields của active theme (kèm cache key `theme_policy_digest` trong `BlockTemplateCache`), cho phép filter đếm an toàn (`length`, `count`), `first`/`last` trên collection có scope, và `| default("<static-safe-url>")` cho `HrefUrl` ở cả theme & block.
4. **Demo Seed 1-lệnh qua `SiteBlueprintV1` + `opendash seed`:**
   - Mở rộng `SiteBlueprintV1` để khai báo `media`, `contact_forms`, `entries[].{excerpt,page_layout_key,terms}` cùng cơ chế resolve `"$media:<key>"` và `"$form:<slug>"`.
   - Bổ sung lệnh CLI `opendash seed <dir-or-file>` (và `blueprint apply --assets-dir`), giữ tường lửa bảo mật: **HTTP & MCP chỉ nhận JSON thuần, từ chối mọi `media[].file` cục bộ** để không mở vector đọc file máy chủ (LFI).

## Non-Goals

- **Không nhúng Node.js hoặc Tailwind CLI/JIT vào binary Rust đơn:** Giữ nguyên kiến trúc 1 file thực thi Rust (`core_tailwind` + Spec A live CSS đã hỗ trợ phát triển Tailwind thuận tiện).
- **Không cho phép `core/template-part` lồng tùy ý vào nội dung Page Builder:** Việc hiển thị danh sách/thành phần động trong Builder đi qua `core/list` + `core/loop-item` (`unstyled`) + Custom Blocks hoặc `core/pattern-ref`, tránh vòng lặp vô hạn và phá biên ranh giới Studio template vs nội dung Page.
- **Không nới lỏng `sanitize_richtext` trên `entry.body` hay hạ chuẩn bảo mật Plugin/Editor XSS:** `| safe` vẫn bị cấm trong block; mọi trường text/URL/media trong loop và form đều thoát HTML qua MiniJinja `AutoEscape::Html` / `escape_html`, và trường private/draft vẫn bị loại bỏ.
- **Không thêm SQL migration (`0` migration):** Toàn bộ mở rộng nằm trong JSON hiện có (`contact_forms.schema_json`, `block.json`, `SiteBlueprintV1`).

---

## Open Questions

Không có câu hỏi mở — các hạng mục trong `Spec B` được kế thừa trực tiếp từ phần tách riêng đã chốt giữa Owner và Agent trong `THEME_DEV_NOTES.md` ngày `2026-12-04`. (Rà soát qua Goldfish Review và xác nhận chốt ở Bước 3–4 trước khi triển khai.)

---

## Critical User Journeys (CUJs)

### CUJ 1: Ảnh `<picture>` `h-full` / hero overlay & Section/Row responsive không cần `!important`
- **Given:** Theme dùng `{{ od_image(entry.cover_media, "100vw", "w-full h-full object-cover") }}` trong thẻ card `aspect-[4/5]` hoặc dùng `{{ od_image(hero_img, "100vw", "w-full h-full object-cover", picture_class="block w-full h-full") }}`, kết hợp Page Builder với `core/section` (`bleed: true`, custom class `bg-soft-cream`) và `core/row` chứa 2 `core/column` đặt `span: 7` và `span: 5`, `stack_below: "lg"`.
- **When:** Render trang công khai trên desktop (`1440px`) và mobile (`390px`).
- **Then:**
  - Thẻ `<picture>` tự động có `class="contents"` (khi `class` chứa `h-full` và không truyền `picture_class`) hoặc dùng đúng `picture_class` đã khai báo, giúp ảnh phủ khít 100% khung `aspect-[4/5]` mà không đẩy text overlay ra ngoài `overflow-hidden`; lệnh gọi `od_image(media)` cũ giữ nguyên `<picture><source ...>` tương thích 100%.
  - `core/section` khi `bleed: true` không giới hạn `max-w-7xl` hay ép padding thừa, và khi không đặt `bg_color`/`bg_image`/`min_height` thì không phát inline style đè `bg-soft-cream`.
  - `core/row` tự nhận biết `span` trên các cột con để áp dụng lưới 12 cột (`lg:col-span-7` / `lg:col-span-5`), và xếp dọc `col-span-12` dưới `1024px` không gây tràn ngang ở `390px`.

### CUJ 2: Form liên hệ 2 cột có `placeholder`, `default_value` và đa ngôn ngữ
- **Given:** Admin tạo `ContactForm` trong Admin → Contact (hoặc qua Blueprint) gồm các trường `full_name` (`col_span: 6`, `placeholder: "Nguyen Van A"`), `phone` (`col_span: 6`), `topic` (`kind: "select"`, `placeholder: "-- Chọn chủ đề --"`, `options: [...]`, `default_value: "Tour"`), và `notes` (`kind: "textarea"`, `col_span: 12`).
- **When:** Nhúng block `core/contact-form` vào trang `/contact` và xem ở ngôn ngữ `vi` lẫn `en`.
- **Then:** Form render đúng lưới 12 cột (`col-span-12 md:col-span-6` và `col-span-12`), giữ đúng `placeholder`, `default_value` (được HTML-escape an toàn), và nhãn nút gửi mặc định tự dịch (`"Gửi tin nhắn"` ở `vi`, `"Send Message"` ở `en`).

### CUJ 3: Trang chủ Page Builder hiển thị danh sách CPT `tour` động theo thẻ Custom Block
- **Given:** Theme `hmrc-vintage` định nghĩa custom block `hmrc-vintage/tour-card` (`allowed_contexts: ["loop_item"]`, đọc `entry.title`, `entry.slug`, `entry.url`, `entry.cover_media`, `entry.fields.duration`, `entry.fields.price`, `entry.terms`) và Page `Home` chứa `core/list` (`type_key: "tour"`, `sort: "menu_order_asc"`, `page_size: 4`, `show_pagination: false`, `gap: 24`) bọc `core/loop-item` (`surface_style: "unstyled"`) → `hmrc-vintage/tour-card`.
- **When:** Admin chỉnh một Tour trong CPT `tour` (đổi tiêu đề, giá, ảnh đại diện) và mở trang `/`.
- **Then:** Trang chủ `/` phản ánh ngay dữ liệu Tour mới nhất qua duy nhất 1 nguồn dữ liệu CPT, với card custom HTML/Tailwind thuần không bị wrapper border/padding mặc định của `core/loop-item` phá vỡ, không phát sinh truy vấn N+1, và các field private/chưa công khai vẫn bị lọc bỏ hoàn toàn.

### CUJ 4: Author block & theme dùng `| length`, `| default("#sec")`, và seed demo 1 lệnh
- **Given:** Theme block viết `{% if options.featured_cards | length > 0 %}` hoặc `<a href="{{ cta.url | default('#contact') }}">`, và thư mục theme/site đi kèm `blueprint.json` + ảnh `seed-images/hero.jpg` + `contact_forms` + `entries[].terms`.
- **When:** Chạy `opendash check theme`, render trang và chạy `opendash seed themes/my-theme/blueprint.json` tại site local.
- **Then:** Theme/block pass C-SEC mà vẫn chặn `| default("javascript:alert(1)")` hoặc `| safe`; lệnh `opendash seed` upload/tạo variant ảnh hợp lệ, tạo form liên hệ, bài/CPT kèm taxonomy terms và thay `"$media:hero"` / `"$form:contact"` thành ID thực trong DB; các endpoint HTTP `/api/admin/blueprint/apply` và MCP `site_blueprint_apply` từ chối rõ ràng nếu JSON chứa `media[].file`.

---

## Technical Plan (Architecture)

### 1. Responsive `<picture>` & Core Layout Primitives

#### 1.1. `od_image()` `picture_class` & tự động layout-transparent `contents`
- **`cms/crates/opendash-core/src/media/render.rs` (`#L147-L233`):**
  - Thêm `pub picture_class: &'a str` vào `ResponsivePictureInput<'a>`.
  - Tạo constructor/default hoặc cập nhật đầy đủ các call-site hiện có (`template_sec/image_nonces.rs`, `page/media_render.rs`, và unit tests trong `media/render.rs`).
  - Xác thực `input.picture_class` bằng `crate::icons::valid_icon_class_attr` khi không rỗng (cùng whitelist token `[A-Za-z0-9_:/\.\[\]-]` an toàn chống XSS thuộc tính).
  - Quy tắc xuất `<picture>` khi có `webp_srcset`:
    1. Nếu `!input.picture_class.is_empty()` → dùng đúng `input.picture_class`.
    2. Ngược lại, nếu `input.class` chứa ít nhất 1 token layout fill/positioning (`h-full`, `min-h-full`, `size-full`, `absolute`, `fixed`, `inset-0`) → tự động gắn `class="contents"` trên `<picture>`. Thuộc tính CSS `display: contents` làm `<picture>` "vô hình" trong layout flex/grid/positioning để `<img>` con hưởng thẳng khung chứa (`aspect-[4/5]`, `h-80`, `relative overflow-hidden`) mà không tạo inline box đẩy nội dung overlay.
    3. Ngược lại (ảnh inline thông thường hoặc ảnh không có class đặc biệt) → xuất `<picture><source ...>{img}</picture>` giữ nguyên 100% tương thích ngược với mọi test hiện tại.
- **`cms/crates/opendash-server/src/template_sec/image_nonces.rs` (`#L244-L460`):**
  - Mở rộng `IMAGE_PARAM_NAMES` thành 7 tham số: `["sizes", "class", "alt", "loading", "decoding", "fetchpriority", "picture_class"]`.
  - Xác thực `picture_class` ở cả AST (`validate_od_image_param_expr` slot `6`) và runtime (`pos.len() <= 8`, `kwargs.get("picture_class")`).

#### 1.2. `core/section`: `bleed` & Conditional Inline Styles
- **`cms/crates/opendash-server/src/builtin_blocks/section/block.json` & `cms/crates/opendash-server/src/page/blocks_layout.rs` (`#L142-L206`):**
  - Thêm field `bleed` (`type: "boolean"`, `default: false`) vào `core/section`.
  - Khi `bleed == true`:
    - Gắn class `od-section-bleed` vào outer container `<tag>`.
    - Ép inner container dùng `max-w-none` (ghi đè `width_cls`), giữ `z-10 relative w-full`.
    - Nếu người dùng không khai báo `padding` (tất cả 4 cạnh đều rỗng/`None`) → giữ padding `0` (không thêm padding mặc định).
  - **Conditional Inline Styles cho `render_section`:** Chỉ nối từng thuộc tính vào chuỗi `style="..."` khi giá trị thực sự được cấu hình (hoặc khác giá trị rỗng mặc định):
    - `min-height:var(--od-sec-min-h,0px);` chỉ phát khi prop `min_height` có mặt và khác `0` (hoặc dạng responsive object có ít nhất 1 breakpoint `> 0`).
    - `background-color:var(--od-sec-bg,transparent);` chỉ phát khi prop `bg_color` không rỗng và khác `"transparent"`.
    - `background-image:var(--od-sec-bg-img,none);background-size:cover;background-position:var(--od-sec-fx,50%) var(--od-sec-fy,50%);` chỉ phát khi `bg_image` không rỗng (hoặc kiểm `bg_image` prop present/non-null).
    - Nếu không có thuộc tính nào active → bỏ hẳn thuộc tính `style="..."` rỗng trên thẻ `<tag>`, cho phép utility/custom CSS (như `bg-soft-cream`) hoạt động không cần `!important`.
    - *(Kiểm tra các unit test cũ trong `blocks_layout.rs` / `m6_s05_tests` xem có assert chuỗi `min-height:var(--od-sec-min-h` khi prop mặc định hay chỉ khi đặt prop, cập nhật tương ứng nếu cần và giữ tương thích CSS `scoped_css.rs`.)*

#### 1.3. `core/row` & `core/column`: Auto `grid_12`, Mobile Stack `has_m`, `stack_below`, `min-w-0`
- **`cms/crates/opendash-server/src/builtin_blocks/row/block.json`:**
  - Thêm prop `stack_below` (`select` / `radio_buttons`: `"md"` (`< 768px`, default), `"lg"` (`< 1024px`), `"none"` (không tự stack 1 cột nếu không đặt mobile)).
  - Thêm các preset `grid_7_5` (`7 / 5 Grid`), `grid_5_7` (`5 / 7 Grid`), `grid_6_6` bên cạnh `grid_8_4` và `grid_4_8`.
- **Tách helper layout sang `cms/crates/opendash-server/src/page/blocks_layout_grid.rs` *(mới)* để giữ `blocks_layout.rs` (hiện `572` LOC) luôn dưới trần `600` LOC:**
  - **Auto-detect `effective_layout_mode` (`resolve_row_layout_mode`):**
    - Nếu `node.props.get("layout_mode")` được đặt tường minh là `"grid_12"` → `"grid_12"`.
    - Nếu `node.props.get("layout_mode")` được đặt tường minh là `"equal"` **và** không có child `core/column` nào đặt `span`, hoặc người dùng chủ động chọn `"equal"` → `"equal"`; nhưng nếu `layout_mode` **vắng mặt trong `node.props`** (mặc định khi import JSON / agent AST) mà có ít nhất 1 child active `core/column` khai báo `span` khác default → tự suy thành `"grid_12"`.
    - Gọi chung `resolve_row_layout_mode` tại cả `node_renderer.rs` (`compute_child_native_parent` trong `blocks_interactive.rs#L119-L128`) và `loop_engine.rs#L131-L147`!
  - **Responsive `has_m` fix (`render_row`):**
    - Sửa `blocks_layout.rs#L226-L248`: dùng `has_m` từ `responsive_i64_cascade`. Khi `is_resp == true` và `has_m == false` (ví dụ `columns: { desktop: 3 }` chỉ định ở desktop mà không đặt mobile), lớp base trên mobile phải là `grid-cols-1` thay vì chép `t -> m` thành `grid-cols-3`! Khi `has_m == true`, dùng `grid-cols-{m}`.
  - **Breakpoint prefix theo `stack_below`:**
    - `"md"` (mặc định): giữ nguyên prefix `md:` (`md:grid-cols-{t}`, `md:col-span-{t}`, `lg:` khi `d != t`). Bảo toàn 100% test `m6_s05_tests/suite_03.rs#L176-L188` đang kiểm `md:grid-cols-3`.
    - `"lg"`: dùng `grid-cols-1` (hoặc `grid-cols-{m}` nếu có `has_m`) trên `< 1024px`, và `lg:grid-cols-{d}` / `lg:col-span-{d}` trên `>= 1024px` (hoặc `md:grid-cols-{t}` chỉ khi tablet được đặt riêng).
    - `"none"`: áp `grid-cols-{d}` / `col-span-{d}` ngay từ mobile trừ khi `mobile`/`tablet` được đặt tường minh.
  - **`min-w-0` trên `core/column`:** Luôn thêm `min-w-0` vào class danh sách của `render_column` (ngay sau `flex-col`) để CSS Grid không ép cột nở quá viewport mobile khi chứa chuỗi không ngắt (`URL`, `09:30`, bảng nhỏ).

---

### 2. Contact Form Schema UX & Bản địa hóa

#### 2.1. `FormField` trong `opendash-core/src/contact.rs` (`#L26-L214`)
- Mở rộng `FormField` (`#[serde(deny_unknown_fields)]`):
  - `#[serde(default, skip_serializing_if = "Option::is_none")] pub placeholder: Option<String>`
  - `#[serde(default, skip_serializing_if = "Option::is_none")] pub default_value: Option<String>`
  - `#[serde(default, skip_serializing_if = "Option::is_none")] pub col_span: Option<u8>`
- Ràng buộc kiểm tra trong `validate_form_schema`:
  - `placeholder`: tối đa `160` ký tự, không chứa ký tự điều khiển (`has_disallowed_control_chars(p, false)`). Không cho phép đặt trên `FormKind::Checkbox`. Chuỗi rỗng hoặc toàn khoảng trắng khi chuẩn hóa nên từ chối hoặc chuẩn hóa thành `None`? Để an toàn chặt chẽ với JSON người dùng gửi lên: nếu `Some(p)` có `p.trim().is_empty()` thì báo lỗi hoặc bỏ qua rõ ràng — từ chối nếu không hợp lệ (`> 160` chars / control char / `FormKind::Checkbox`), cho phép chuỗi rỗng? Tốt hơn: chuẩn hóa kiểm `p.chars().count() <= 160 && !has_disallowed_control_chars(p, false)` (bên UI sẽ chuyển `""` thành `undefined`/`None`).
  - `default_value`: kiểm tra theo từng `FormKind`:
    - `Select`: giá trị khác rỗng phải tồn tại trong `field.options`.
    - `Checkbox`: chỉ nhận `"true"` hoặc `"false"`.
    - `Email`: khác rỗng phải thỏa `valid_ascii_email(val)`.
    - `Text`: tối đa `MAX_TEXT_EMAIL_CHARS` (`254`), không chứa control char.
    - `Textarea`: tối đa `MAX_TEXTAREA_CHARS` (`4000`), cho phép `\n`.
  - `col_span`: nếu `Some(n)` bắt buộc `(1..=12).contains(&n)`.

#### 2.2. SSR & Grid 12 cột (`cache_types/cache.rs`, `blocks_runtime.rs`, `content_render/l10n.rs`)
- **`content_render/l10n.rs` + `cms/l10n/{opendash.pot,vi.po}`:** Thêm `pub contact_default_submit: Cow<'static, str>` (`tr("Send Message")`, dịch tiếng Việt `"Gửi tin nhắn"`), dùng thay thế chuỗi `"Send Message"` cứng tại `blocks_runtime.rs#L335`.
- **`page/cache_types/cache.rs#L20-L112`:**
  - Bao bọc nhóm các field bằng `<div class="builder-contact-grid grid grid-cols-12 gap-4">...</div>` (đã có `grid`, `grid-cols-12`, `gap-4`, `col-span-1..12`, `md:col-span-1..12` trong `tailwind-public-safelist.txt`).
  - Mỗi `.builder-contact-field` mang thêm class `min-w-0` + span: mặc định (`None` hoặc `12`) → `col-span-12`; khi `Some(n)` với `1..=11` → `col-span-12 md:col-span-{n}`.
  - Render an toàn các thuộc tính mới:
    - `Text` / `Email`: thêm `placeholder="{escaped}"` và `value="{escaped}"` khi có giá trị không rỗng.
    - `Textarea`: thêm `placeholder="{escaped}"` và nội dung `{escaped_default}` bên trong `<textarea>...</textarea>`.
    - `Select`: nếu có `field.placeholder` (non-empty) → dùng `escape_html(placeholder)` làm nhãn của `<option value="">` (giữ `selected` nếu không có `default_value`); nếu không có `placeholder` → giữ `l10n.select_placeholder` (`-- Select --` / `-- Chọn --`); nếu `opt == default_value` → thêm ` selected`. **Lưu ý tương thích `required` HTML5:** Khi `Select` có `placeholder` (hoặc `required` + chưa chọn mặc định), `<option value="">` hợp lệ HTML5 giúp người dùng thấy gợi ý mà browser vẫn bắt buộc chọn một option khác rỗng! Với `required == true` và không có `placeholder`, giữ hành vi cũ hoặc chỉ thêm `<option value="" disabled selected>{l10n.select_placeholder}</option>` khi chưa có `default_value` — giữ nhất quán để không tự động chọn item #1 ngoài ý muốn khi có `placeholder`!
    - `Checkbox`: thêm ` checked` khi `default_value.as_deref() == Some("true")`.
- **Admin UI (`cms/admin/src/api/contact.ts`, `cms/admin/src/features/contact/ContactPanel.tsx`):**
  - Cập nhật `ContactFormField` interface thêm `placeholder?: string`, `default_value?: string`, `col_span?: number`.
  - Bổ sung controls gọn cho mỗi field row trong `ContactPanel.tsx` (hiện `424` LOC; tách subcomponent `ContactFieldRowEditor.tsx` nếu tiến gần `500` LOC để luôn `<= 450` LOC) gồm Placeholder, Default value, và Width (`Full width`, `1/2`, `1/3`, `2/3`).

---

### 3. Page Builder Dynamic CPT Queries & C-SEC Block Ergonomics

#### 3.1. `core/list` & `core/loop-item` Dynamic CPT Ergonomics
- **`builtin_blocks/list/block.json` & `builderrendercontext.rs#L187-L307`:**
  - Mở rộng field `sort` trong `list/block.json` và match ở `builderrendercontext.rs#L187` để hỗ trợ đầy đủ:
    - `id_desc` (`PublishedListSort::IdDesc`, default), `id_asc` (`IdAsc`), `published_at_desc` (`PublishedAtDesc`), `menu_order_asc` (`MenuOrderAsc`), `title_asc` (`TitleAsc`).
  - Thêm `show_pagination` (`boolean`, `default: true`) và `gap` (`range`, `min: 0`, `max: 64`, `step: 4`, `default: 16`, `unit: "px"`, `responsive: true`).
  - Trong `loop_engine.rs#L479-L552` và `blocks_runtime.rs#L27-L160`:
    - Chỉ render `.builder-list-nav` (Prev/Next) khi `bool_prop(&node.props, "show_pagination", true) == true`.
    - Thay thế `style="gap:16px;"` / `gap-4` cứng bằng helper `gap_classes_and_fallback` dùng chung với `core/row` (từ `blocks_layout.rs` / `blocks_layout_grid.rs`).
    - Sửa bug `has_m` cho `columns` trong `render_list` (`blocks_runtime.rs#L84-L108`) tương tự `render_row` (`grid-cols-1` trên mobile nếu không đặt `mobile`).
- **`builtin_blocks/loop-item/block.json` & `loop_engine.rs#L220-L310`:**
  - Thêm option `surface_style: "unstyled"` vào `loop-item/block.json`.
  - Khi `surface_style == "unstyled"` (và người dùng không tự đặt `padding` khác trong `node.props`): không ép border/background/shadow, bỏ class padding mặc định `data-od-spacing` ép `16px` nếu `node.props.get("padding").is_none()` (để thẻ custom HTML/Tailwind bên trong kiểm soát hoàn toàn khoảng cách và viền card). Khi `surface_style != "unstyled"`, giữ nguyên `padding` mặc định `16px` như hiện hành (chú ý bỏ `"default"` cố định ở JSON hoặc xử lý thông minh ở `apply_loop_item_defaults` để `surface_style: "unstyled"` thực sự không áp `16px` padding mặc định nếu user không tự chỉnh padding!).

#### 3.2. Chiếu dữ liệu CPT công khai đầy đủ cho Loop Custom Blocks
- **`cms/crates/opendash-server/src/page/theme_block_context.rs` (`#L5-L63`, hiện `63` LOC):**
  - Hiện tại `loop_entry_value` xóa hết key trừ 11 key và gán cứng `"fields": {"summary": entry.fields.get("summary")}`.
  - Nâng cấp `loop_entry_value(entry: &EntryView)` (với `EntryView` đã được `hydrate_entry_views_projected_in_conn` lọc theo `FieldRole::Editor` công khai, loại `draft`/`trashed`/`cross-locale` và loại bỏ `is_entry_content`):
    - Giữ tất cả các khóa công khai an toàn của `EntryView`: thêm `"slug"`, `"type_key"`, `"cover_url"`, `"cover_media"`, `"terms"` bên cạnh `"id"`, `"title"`, `"url"`, `"excerpt"`, `"published_at"`, `"reading_time_minutes"`, `"cover"`, `"cover_media"`, `"author"`, `"primary_category"`, `"field_list"`, `"fields"`.
    - Trên **cả** `"cover"` và `"cover_media"`, gắn `MEDIA_PROVENANCE_KEY = media_provenance_token()` để cả `od_image(entry.cover, ...)` lẫn `od_image(entry.cover_media, ...)` đều chạy mượt.
    - Giữ nguyên `"fields": entry.fields` (thay vì xóa toàn bộ chỉ chừa `"summary"`!). Vì các trường nhạy cảm/private đã bị lọc từ bước `hydrate_entry_views_projected_in_conn` ở `storage/public_content/entry_lookup` & `hydration_and_related`, đồng thời đính kèm đệ quy `MEDIA_PROVENANCE_KEY` vào các đối tượng media hợp lệ nằm trong `fields` (hoặc repeater/group bên trong `fields` nếu đã được `hydrate_field_view_value` gắn tag `kind`/`id`/`url` hợp lệ của server — chú ý luôn verify provenance trước khi copy để không gắn bừa cho object thường: thực ra `field_hydrate` nhận `tag_media_provenance: true` ở `hydrator`, ta có thể truyền `tag_media_provenance = true` hoặc đính kèm có kiểm tra chỉ cho `HydratedMediaRow` đã giải mã từ DB!).
- **`cms/crates/opendash-server/src/template_sec/policy/part_block_scopes.rs` (`#L115-L168`, hiện `182` LOC):**
  - Bổ sung vào `entry` scope khi `allowed_contexts` chứa `"loop_item"` hoặc `"part_entry"`:
    - `"slug": Scalar`, `"type_key": Scalar`, `"cover_url": Url` (MediaUrl? Trong `TrustedEntry` của theme, `cover_url` là `MediaUrl`; kiểm tra nhất quán để `od_image` & `<img src>` & `style="background-image:url(...)"` đều dùng được!), `"cover_media": Media`.
    - `"terms": Repeater({ "id": Scalar, "kind": Scalar, "name": Scalar, "slug": Scalar, "url": Url })`.
    - `"fields"`: thay vì chỉ map cố định `{"summary": Scalar}`, hỗ trợ map động từ danh sách field CPT của active theme (khi truyền `ThemeUrlPolicy` vào validator) + **khai báo fallback an toàn (`FieldTemplateNode::ScalarMap`? — CHÚ Ý BẢO MẬT!):**
      - *Cẩn trọng bảo mật (Editor-prop vs Entry.fields):* Các `entry.fields.<key>` lấy từ database bài viết đã xuất bản (nội dung Editor nhập). Nếu không có schema biết chắc kiểu của `<key>`, không thể coi `<key>` là `HrefUrl` hay `Richtext` thô vì Editor có thể nhập chuỗi tùy ý vào field text! Do đó:
        1. Nếu active theme có khai báo `content_types` / `field_groups` trong `theme.json` (hoặc runtime `ContentType` registry), map chính xác từng field theo kiểu thực (`Text` → `Scalar`, `Media` → `Media`, `Url`/`Link` → `Url`/`Link`, `Repeater` → `Repeater`).
        2. Với các key chưa biết schema tĩnh trên `entry.fields` (tránh báo lỗi C-SEC sai cho theme/site CPT tạo bằng UI Admin → Content Models mà không khai báo lại trong `theme.json`!): cho phép tra cứu scalar thoát HTML (`AutoEscape::Html` bảo vệ `<script>`) qua `entry.fields.<key>` (tức nếu không nằm trong danh sách field đã khai báo kiểu `Richtext`/`Url`/`Media`/`Repeater`, coi là `FieldTemplateNode::Scalar` chỉ đọc, **bị chặn** khi truyền vào `href="..."` / `src="..."` / `action="..."` / `| safe`!). Như vậy: `{{ entry.fields.price }}`, `{{ entry.fields.duration }}` hoạt động **ngay cả với CPT tạo qua Admin UI** mà hoàn toàn **không mở lỗ hổng XSS hay `javascript:` URL**!
        3. Còn nếu field là `Media` / `Url` của CPT khai báo trong `theme.json` (hoặc đọc qua `field_list` đã chuẩn hóa `{ key, label, field_type, text, media, gallery, link }` vốn đã có trong `part_block_scopes.rs#L136-L147`), cả `od_image(item.media)` lẫn `entry.cover_media` đều pass strict C-SEC!

#### 3.3. Truyền Theme `options` Policy & Mở Filter Đếm / URL Fallback An toàn
- **`BlockSchemaTemplateContext::from_schema_with_theme_policy(...)` trong `template_sec/policy/block_url_scopes.rs` (`#L13-L62`, hiện `598` LOC → tách phần filter/policy sang file mới `template_sec/policy/block_filter_checks.rs` ~`150` LOC để giữ `block_url_scopes.rs <= 550` LOC và `block_stmt_walker.rs <= 590` LOC):**
  - Bổ sung tham số tùy chọn `theme_policy: Option<&ThemeUrlPolicy>` vào chuỗi hàm:
    - `validate_block_template_csec_with_policy(block_id, source, schema, supports_children, theme_policy)`
    - Giữ wrapper `validate_block_template_csec` & `validate_block_template_csec_with_children` truyền `None` để không gãy 30+ test caller hiện có.
  - Khi validate block của theme (`theme/package.rs`, `routes/themes/file_editor_validation.rs`) và khi biên dịch/cache lúc render (`page/render.rs::BlockTemplateCache::get_or_validate_with_policy`, gọi từ `node_renderer.rs` & `loop_declarative.rs`):
    - Truyền `url_policy` của active theme vào `BlockSchemaTemplateContext`.
    - Gắn thêm **`theme_policy_digest: String`** vào cache key của `BlockTemplateCache` (`(block_id, digest, cache_epoch, supports_children, theme_policy_digest)`) để khi `theme.json` đổi schema `options` (ví dụ đổi type một field `options.nav_cta` từ `text` sang `url` hay thêm repeater), cache block tự invalidate ngay!
    - Trong `BlockSchemaTemplateContext`, **giữ nguyên ưu tiên phạm vi**: `props` (do Editor nhập cho instance block) luôn ghi đè / khóa theo `schema.fields`, còn `options` / `theme_options` / `site_options` kế thừa schema từ `theme_policy` của active theme (nên block tác giả có thể lặp `{% for item in options.highlights %}` và đọc `{{ item.url }}` hợp lệ trong `<a href>`).
- **Whitelist Filter An Toàn trong `block_filter_checks.rs` (gọi từ `block_url_scopes.rs#L400-L428`):**
  1. `| length` và `| count` được phép áp dụng lên `Repeater`, `Gallery`, `EntryRef`, `TermRef`, `Media`, `Url`, `Richtext` (đầu ra luôn là số nguyên không mang payload HTML/URL). Bổ sung thêm: bản thân kết quả của `expr | length` / `expr | count` **không còn nhạy cảm** (`BlockSensitiveKind` trả `None` trong `classify_block_sensitive_expr` và `block_expr_touches_sensitive` khi outer filter là `length` hoặc `count`!), nên viết `data-count="{{ options.tours | length }}"` hay `{% if options.tours | length > 0 %}` đều hoạt động an toàn!
  2. `| first` / `| last` trên `Gallery` (trả `Media`), `EntryRef` (trả single `EntryRef`), `TermRef` (trả single `TermRef`), `Repeater(fields)` (trả `Group(fields)`): chỉ cho phép nằm trong các ngữ cảnh đọc trường con hợp lệ hoặc `| length`, không được xuất trực tiếp thành HTML/URL trần.
  3. **`| default("<static-safe-url>")` cho `HrefUrl` ở cả Theme & Block (`theme_url_scopes.rs#L357-L384` và `block_url_scopes.rs#L511-L533`):**
     - Hiện tại `default_media_ok` mới chỉ mở cho `MediaUrl` (chủ yếu cho `cover_url | default("")` để kết hợp `url('')`), còn `HrefUrl` như `href="{{ cta.url | default('#contact') }}"` hay `href="{{ link.url | default('/') }}"` vẫn bị chặn ở cả theme lẫn block!
     - Mở helper dùng chung `is_safe_url_default_filter(expr) -> Option<&Expr>`: nếu `expr` là `Expr::Filter(f)` với `f.name == "default"` và đúng 1 `CallArg::Pos(Expr::Const(c))` chứa chuỗi `s` thỏa `s.is_empty()` hoặc `opendash_core::field_schema::valid_safe_url(s)` (chú ý kiểm chặt từ chối `javascript:`, `data:`, `vbscript:`!), đồng thời nội biểu thức `f.expr` là `HrefUrl` hợp lệ → cho phép trong slot `AnchorHref` / `Cite` (cả ở `theme_url_scopes.rs` và `block_url_scopes.rs`)!

---

### 4. Theme Demo Seeding (`SiteBlueprintV1` + CLI `opendash seed`)

#### 4.1. Mở rộng Schema `SiteBlueprintV1` (`opendash-core/src/blueprint/mod.rs`)
- Bổ sung các cấu trúc tương thích ngược hoàn toàn (`#[serde(default)]`):
  - `BlueprintMediaSpec`: `{ pub key: String, #[serde(default)] pub file: Option<String>, #[serde(default)] pub url_hint: Option<String>, #[serde(default)] pub alt: Option<String>, #[serde(default)] pub title: Option<String> }` (`key` phải thỏa `valid_snake_key` hoặc `[a-z0-9][a-z0-9_-]*` giới hạn 64 ký tự).
  - `BlueprintEntryTermRef`: `{ pub taxonomy: String, pub slug: String }`.
  - Mở rộng `BlueprintEntrySpec`: thêm `pub excerpt: Option<String>`, `pub page_layout_key: Option<String>`, `#[serde(default)] pub terms: Vec<BlueprintEntryTermRef>`.
  - `BlueprintContactFormSpec`: `{ pub slug: String, pub title: String, #[serde(default)] pub status: Option<String>, pub schema: crate::contact::FormSchema }`.
  - Mở rộng `SiteBlueprintV1`: thêm `#[serde(default)] pub media: Vec<BlueprintMediaSpec>` và `#[serde(default)] pub contact_forms: Vec<BlueprintContactFormSpec>`.
  - Mở rộng `BlueprintApplyCounts`: thêm `pub media: usize` và `pub contact_forms: usize`.
- `SiteBlueprintV1::validate()`: validate thêm định danh `media[].key` không trùng lặp, tối đa `64` items, `contact_forms[].schema` qua `validate_form_schema`, và kiểm tra `entries[].terms` (không rỗng).

#### 4.2. Thực thi An toàn, Giải mã Placeholder `"$media:<key>"` & `"$form:<slug>"`, Tách Modular `storage/blueprint/`
- Tách `cms/crates/opendash-server/src/storage/blueprint/mod.rs` (hiện `456` LOC) thành 4 file gọn gàng dưới `300` LOC mỗi file:
  - `storage/blueprint/mod.rs`: `apply_blueprint`, transaction orchestration, `dry_run`, `CreateOnly` checks, `blueprint.site`/`theme`/`reading` (kèm thay thế `"$media:<key>"` trong `theme.options` sau khi ingest media).
  - `storage/blueprint/media.rs`: ingest danh sách `BlueprintMediaSpec` (chỉ khi caller CLI truyền `assets_root: Option<&Path>`!), kiểm tra từng segment trong `assets_root` bằng `ensure_no_reparse_or_symlink`, chống path traversal (`..`, absolute, `\0`), kiểm kích thước qua `V2_MAX_RASTER_BYTES`, giải mã + tạo variants bằng `MediaStore` + `generate_variants_for_decoded` + `storage::media::allocate_or_save_with_variants` (dedup idempotent theo SHA-256) → trả map `media_key -> media_id` (64 hex chars).
  - `storage/blueprint/forms.rs`: upsert `contact_forms` theo `slug` (tái sử dụng `storage::contact`) → trả map `form_slug -> form_id` (i64); resolve đệ quy các placeholder string `"$media:<key>"` trong JSON `fields`/`builder_blocks`/`theme.options` và `"$form:<slug>"` trong prop `form_id` của `core/contact-form` (nếu placeholder không tồn tại trong map tương ứng → trả `BlueprintApplyError::Validation` rõ đường dẫn thay vì ghi dữ liệu gãy!).
  - `storage/blueprint/entries.rs`: upsert `entries` kèm `excerpt`, `page_layout_key`, `terms` (tra cứu `term_id` theo `(taxonomy, locale, slug)` và ghi vào `entry_terms`), và `entry_builder_documents`.
- **Ranh giới Bảo mật Chống LFI (CRITICAL):**
  - Mọi endpoint HTTP (`routes/operations/blueprint.rs`) và MCP (`routes/mcp_http/tools_design.rs`) luôn gọi `apply_blueprint_with_options(..., assets_root = None)`. Nếu `blueprint.media` chứa bất kỳ mục nào có `file.is_some()` khi `assets_root.is_none()`, hàm **từ chối ngay** trước khi chạm DB (`BlueprintApplyError::Validation`, HTTP `400`).
  - Lệnh CLI offline:
    - Cập nhật `opendash blueprint apply <file.json> [--assets-dir <dir>]` giữ `SiteCoordinator::acquire(&paths)` trước khi ghi DB.
    - Thêm shorthand `opendash seed <dir-or-file> [--assets-dir <dir>] [--dry-run] [--mode upsert|create_only] [--json]` (nếu `<dir-or-file>` là thư mục → tự tìm `<dir>/blueprint.json` và dùng `<dir>` làm `assets_dir`; nếu là file → dùng `file.parent()` làm `assets_dir`).

---

## Detailed Implementation Plan

### Slice S01 — `od_image()` `<picture>` Class & Layout Primitives (`core/section`, `core/row`, `core/column`)

- **Dependencies:** None
- **File Ownership:**
  - `cms/crates/opendash-core/src/media/render.rs`
  - `cms/crates/opendash-server/src/template_sec/image_nonces.rs`
  - `cms/crates/opendash-server/src/page/media_render.rs`
  - `cms/crates/opendash-server/src/builtin_blocks/section/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/row/block.json`
  - `cms/crates/opendash-server/src/page/blocks_layout.rs` *(rút gọn helper lưới sang file mới)*
  - `cms/crates/opendash-server/src/page/blocks_layout_grid.rs` *(mới, `<= 250` LOC)*
  - `cms/crates/opendash-server/src/page/blocks_interactive.rs`
  - `cms/crates/opendash-server/src/page/loop_engine.rs`
  - `cms/crates/opendash-server/src/page/mod.rs`
- **Acceptance Criteria:**
  - `ResponsivePictureInput` hỗ trợ `picture_class` (validated qua `valid_icon_class_attr`), `od_image()` hỗ trợ đối số thứ 7 / kwarg `"picture_class"`, và khi `picture_class` rỗng nhưng `class` có `h-full`/`min-h-full`/`size-full`/`absolute`/`fixed`/`inset-0` thì `<picture>` tự xuất `class="contents"` (bảo toàn 100% đầu ra `<picture><source ...>` khi không có các token đó).
  - `core/section` hỗ trợ `bleed: true` (`od-section-bleed`, `max-w-none`, padding 0 khi không override) và không phát inline `min-height`/`background-color`/`background-image` rỗng khi các prop tương ứng không được đặt.
  - `core/row` tự kích `grid_12` khi thiếu `layout_mode` tường minh mà cột có `span`; sửa `has_m` để responsive desktop không chép sang mobile (giữ `grid-cols-1` trên `< 768px` hoặc `< 1024px` khi `stack_below: "lg"`); thêm preset `7/5` và `5/7`; `core/column` luôn có `min-w-0`.
  - Mọi file `.rs` `<= 600` LOC; unit tests trong `opendash-core::media::render` và `opendash-server::page` / `image_nonces` xanh.
- **Rollback:** Revert commit của Slice S01; không thay đổi DB hay format document.

### Slice S02 — Contact Form Schema (`placeholder`, `default_value`, `col_span`), SSR Grid & Localization

- **Dependencies:** Slice S01 *(chia sẻ lưới Tailwind builder & l10n)*
- **File Ownership:**
  - `cms/crates/opendash-core/src/contact.rs`
  - `cms/crates/opendash-server/src/content_render/l10n.rs`
  - `cms/crates/opendash-server/src/page/cache_types/cache.rs`
  - `cms/crates/opendash-server/src/page/blocks_runtime.rs`
  - `cms/admin/src/api/contact.ts`
  - `cms/admin/src/features/contact/ContactPanel.tsx`
  - `cms/admin/src/features/contact/ContactFieldRowEditor.tsx` *(mới nếu tách gọn form row, `<= 250` LOC)*
  - `cms/l10n/opendash.pot`, `cms/l10n/vi.po`
- **Acceptance Criteria:**
  - `FormField` chấp nhận & validate chặt `placeholder`, `default_value` (theo từng `FormKind`), `col_span` (`1..=12`), vẫn giữ `#[serde(deny_unknown_fields)]` và tương thích ngược 100% form JSON cũ.
  - `render_contact_form_html` render lưới `.builder-contact-grid grid grid-cols-12 gap-4`, class `col-span-12 md:col-span-{n}`, escaped `placeholder` / `value` / `<textarea>` / `selected` / `checked`; default nút gửi lấy qua `CoreL10n`.
  - Admin UI `ContactPanel.tsx` chỉnh được `placeholder`, `default_value`, `col_span`; không có chuỗi tiếng Việt hardcode trong `cms/admin/src/`; `check-i18n.mjs --strict` pass.
- **Rollback:** Revert commit của Slice S02; JSON cũ không bị ảnh hưởng do các trường mới đều `Option<...>` mặc định `None`.

### Slice S03 — Page Builder Dynamic CPT Queries (`core/list`, `core/loop-item` & Public `EntryView` Loop Projection)

- **Dependencies:** Slice S01
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/list/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/loop-item/block.json`
  - `cms/crates/opendash-server/src/storage/builder/context_and_lists/builderrendercontext.rs`
  - `cms/crates/opendash-server/src/page/blocks_runtime.rs`
  - `cms/crates/opendash-server/src/page/loop_engine.rs`
  - `cms/crates/opendash-server/src/page/theme_block_context.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/part_block_scopes.rs`
- **Acceptance Criteria:**
  - `core/list` hỗ trợ `sort` (`id_desc`, `id_asc`, `published_at_desc`, `menu_order_asc`, `title_asc`), `show_pagination`, responsive `gap`, và sửa `has_m` mobile columns (`grid-cols-1`).
  - `core/loop-item` hỗ trợ `surface_style: "unstyled"` không sinh border/bg/padding `16px` mặc định.
  - `theme_block_context.rs::loop_entry_value` và `part_block_scopes.rs` chiếu đầy đủ trường công khai (`slug`, `type_key`, `cover_url`, `cover_media` kèm `MEDIA_PROVENANCE_KEY`, `terms`, `fields.*`) vào declarative custom block trong `core/loop-item` (với fallback `entry.fields.<key>` dạng scalar an toàn thoát HTML cho CPT tạo qua Admin UI, chặn `href`/`| safe` trên trường text chưa khai báo), vẫn loại bỏ trường private/draft/`is_entry_content`.
- **Rollback:** Revert commit của Slice S03.

### Slice S04 — C-SEC Block Policy Threading, Safe Collection Filters & Static Safe URL `| default`

- **Dependencies:** Slice S03 *(dùng chung `part_block_scopes.rs` và `block_url_scopes.rs`)*
- **File Ownership:**
  - `cms/crates/opendash-server/src/template_sec/policy/mod.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/block_filter_checks.rs` *(mới, `<= 250` LOC)*
  - `cms/crates/opendash-server/src/template_sec/policy/block_url_scopes.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/block_stmt_walker.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/theme_url_scopes.rs`
  - `cms/crates/opendash-server/src/template_sec/mod.rs`
  - `cms/crates/opendash-server/src/theme/package.rs`
  - `cms/crates/opendash-server/src/routes/themes/file_editor_validation.rs`
  - `cms/crates/opendash-server/src/page/cache_types/cache.rs`
  - `cms/crates/opendash-server/src/page/render.rs`
  - `cms/crates/opendash-server/src/page/node_renderer.rs`
  - `cms/crates/opendash-server/src/page/loop_declarative.rs`
  - `cms/crates/opendash-server/src/storage/builder/context_and_lists/builderrendercontext.rs`
  - `cms/crates/opendash-server/src/template_sec/tests/`
- **Acceptance Criteria:**
  - Block templates nhận `ThemeUrlPolicy` từ active theme `options` + CPT fields qua `BlockTemplateCache` (có `theme_policy_digest` trong key cache) và CLI/Code Editor theme validation, mở khóa lặp `options.<repeater>` trong custom block.
  - Whitelist `| length` / `| count` (kết quả scalar an toàn), `| first` / `| last` có bảo toàn kiểu nhạy cảm trên collection, và `| default("<static-safe-url>")` cho `HrefUrl` trong cả theme & block templates (giữ từ chối mọi `javascript:`/`data:`/`vbscript:` ở literal fallback lẫn mọi trường hợp `| safe`).
  - Mọi file trong `template_sec/policy/` giữ nghiêm `<= 590` LOC (`block_url_scopes.rs` và `block_stmt_walker.rs` không vượt 600).
- **Rollback:** Revert commit của Slice S04.

### Slice S05 — Theme Demo Seed (`SiteBlueprintV1`, CLI `opendash seed`), Regression Tests & Chrome E2E

- **Dependencies:** Slice S01, Slice S02, Slice S03, Slice S04
- **File Ownership:**
  - `cms/crates/opendash-core/src/blueprint/mod.rs`
  - `cms/crates/opendash-core/src/schemas.rs` *(cập nhật JSON Schema blueprint nếu export tại đây)*
  - `cms/crates/opendash-server/src/storage/blueprint/mod.rs`
  - `cms/crates/opendash-server/src/storage/blueprint/{media,forms,entries}.rs` *(mới, mỗi file `<= 300` LOC)*
  - `cms/crates/opendash-server/src/cli.rs`
  - `cms/crates/opendash-server/src/cli_dev.rs` *(chỉ nếu cập nhật dòng `--help`)*
  - `cms/crates/opendash-server/src/routes/operations/blueprint.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs`
  - `cms/crates/opendash-server/tests/{builder.rs,builder/*,theme/*,ops/*}`
  - `cms/scripts/builder_ergonomics_e2e.py` *(mới, Chrome Playwright E2E)*
- **Acceptance Criteria:**
  - `SiteBlueprintV1` hỗ trợ `media[]`, `contact_forms[]`, `entries[].{excerpt,page_layout_key,terms}`, giải mã `"$media:<key>"` & `"$form:<slug>"` idempotent (chống duplicate trên rerun).
  - HTTP `/api/admin/blueprint/apply` & MCP `site_blueprint_apply` từ chối mọi `media[].file` (`400`); CLI `opendash seed <dir-or-file>` & `opendash blueprint apply --assets-dir` giữ `SiteCoordinator::acquire`, kiểm `ensure_no_reparse_or_symlink`, ingest qua `MediaStore` + variant generator chuẩn.
  - Unit tests (`opendash-core` + `opendash-server`), integration tests (`builder`, `theme`, `ops`), và Chrome Playwright E2E (`cms/scripts/builder_ergonomics_e2e.py`) kiểm chứng `<picture>` `h-full`, `core/section bleed`, `core/row span` mobile `390px` `0` horizontal overflow, `core/contact-form` 2 cột + l10n, Page `Home` render `core/list` CPT loop custom block, và `opendash seed` pass 100%.
- **Rollback:** Revert commit của Slice S05.

---

### Verification Plan

- **Tầng 0 (giữa các Slice S01..S04 — chỉ biên dịch nhanh, không build/test nặng):**
  - `python3 cms/scripts/run-tests.py --check`
  - *(Thêm `npm --prefix cms/admin run typecheck` sau S02)*
- **Tầng 1 (chạy một đợt đầy đủ sau khi xong toàn bộ S01..S05 trên feature worktree):**
  1. Quy chuẩn & tài liệu:
     - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
     - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
     - `python3 .agents/scripts/check-agent-artifacts.py`
     - `cargo fmt --manifest-path cms/Cargo.toml --all --check && git diff --check`
  2. Admin:
     - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`
     - `node cms/scripts/check-i18n.mjs --strict`
     - `npm --prefix cms/admin run test:fields && npm --prefix cms/admin run test:studio-ux`
  3. Rust unit & integration (xuất `TMPDIR` canonical trên macOS):
     - `python3 cms/scripts/run-tests.py --changed`
     - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-core`
     - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test builder`
     - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test theme`
     - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test ops`
     - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test site_media_seo`
     - *Kiểm tra bảo mật bắt buộc:* từ chối `| default("javascript:alert(1)")` trên `href`, từ chối `| safe` & text-field `href` trong block loop, từ chối private/draft CPT fields trong `core/list` loop, và từ chối `media[].file` qua HTTP `/api/admin/blueprint/apply` + MCP `site_blueprint_apply`.
  4. Chrome Playwright E2E (`cms/scripts/builder_ergonomics_e2e.py`): kiểm chứng giao diện thật tại `1440×900` và `390×844` (không tràn ngang, `<picture>` lấp đầy khung, form 2 cột, CPT loop card trên trang chủ, `opendash seed`).
  5. Kiểm tra drift (`/egm-drift-report`) trước khi mở 1 Feature PR duy nhất ở Bước 6.
- **Tầng 2 (theo đợt release sau khi gom nhiều tính năng):** `python3 cms/scripts/run-tests.py --group all --release`.

---

## Security, Risks & Trade-offs

| Rủi ro / Đánh đổi | Biện pháp giảm thiểu |
| :--- | :--- |
| **`display: contents` trên `<picture>`** từng có bug lịch sử về focus/a11y ở trình duyệt rất cũ, hoặc theme đã tự CSS `.box picture { display: block; height: 100%; }` | Chỉ tự bật `class="contents"` khi `picture_class` rỗng **và** `class` của `<img>` chứa rõ layout-fill/overlay token (`h-full`, `min-h-full`, `size-full`, `absolute`, `fixed`, `inset-0`); đồng thời cho phép `picture_class` tường minh để tác giả theme toàn quyền override bất cứ lúc nào. |
| **Mở `entry.fields.*` cho declarative block trong `core/loop-item`** có thể vô tình rò trường private hoặc chèn XSS nếu tin kiểu dữ liệu | `hydrate_entry_views_projected_in_conn` vẫn lọc trường theo `FieldRole::Editor` công khai; mọi key `entry.fields.<key>` chưa rõ schema trong `part_block_scopes.rs` chỉ được phép coi là `Scalar` (thoát HTML qua `AutoEscape::Html`, cấm truyền vào `href`/`src`/`action`/`\| safe`); trường media chỉ nhận diện qua `MEDIA_PROVENANCE_KEY` do server gắn lúc hydrate. |
| **Mở `\| default(...)` trên `HrefUrl`** nếu nhận biến động có thể vượt whitelist typed URL | Chỉ chấp nhận biểu thức hằng chuỗi (`Expr::Const`) vượt qua `valid_safe_url` (`#anchor`, `/relative`, `https://...`, từ chối mọi `javascript:`/`data:`/`vbscript:`), còn phần trước `\| default(...)` vẫn phải là biểu thức `HrefUrl` hợp lệ. |
| **`BlockTemplateCache` stale khi `theme.json` thay đổi `options` schema** | Bổ sung `theme_policy_digest` (hash chuẩn của `ThemeUrlPolicy` hiện hành) vào khóa cache của `BlockTemplateCache`, giữ tính nhất quán cả ở live-editable folder themes. |
| **`media[].file` trong `SiteBlueprintV1` đọc file đĩa** (nguy cơ LFI nếu mở qua API web/MCP) | Ranh giới cứng: `assets_root` chỉ bật qua CLI `opendash seed` / `opendash blueprint apply --assets-dir` với kiểm tra canonical + `ensure_no_reparse_or_symlink` trên từng segment; đường HTTP và MCP từ chối `media[].file` ngay lập tức (`400 Validation`). |
