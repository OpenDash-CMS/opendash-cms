# Responsive Builder Layout, Contact Form Schema UX, Dynamic CPT Loops & Theme Demo Seed (Spec B)

- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner confirmed "duỵet" in chat on 2026-12-04 after Step 3 review of commit d6525bef7.
- **Goldfish Review:** Round 1 (egm-design, egm-structural, plus verified codebase audit · 2026-12-04 · reviewed ae74987b7, resolved in d6525bef7; see [goldfish_review_report.md](reviews/theme-builder-ergonomics-and-seed/goldfish_review_report.md))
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

1. **Responsive `<picture>` & Layout Primitives (`od_image`, `core/section`, `core/row`, `core/column`):** Hỗ trợ `picture_class` (và tự thêm `class="contents"` khi class ảnh sau tách variant prefix chứa `h-full` / `min-h-full` / `size-full` / `absolute` / `fixed` / `inset-0`), thêm `bleed` + đồng bộ inline `style` có điều kiện của `core/section` 1-to-1 với `scoped_css.rs` (kèm fallback `@layer base` cho `.od-section` trong `tailwind-public.css` để không làm gãy `opendash-starter`), tự động kích hoạt `grid_12` an toàn khi không khóa `columns`/`layout_mode`, sửa cascade responsive `columns` để không bỏ mất `grid-cols-1` trên mobile, bổ sung `stack_below` (`md` | `lg` | `none`) truyền tới `core/column`/`reverse_mobile`, và `min-w-0` chống tràn ngang cột.
2. **Contact Form Schema & UX (`FormField` + SSR + Admin UI):** Cho phép cấu hình `placeholder`, `default_value` và `col_span` (`1..=12`) ngay trong `FormSchema` (`0` SQL migration), dựng lưới 12 cột `.builder-contact-grid` trong `core/contact-form`, gỡ default cứng `"Send Message"` trong `contact-form/block.json` để kích hoạt bản địa hóa `CoreL10n`, và cập nhật giao diện `ContactPanel.tsx` (+ `ContactFieldRowEditor.tsx`) cùng `en`/`vi` l10n.
3. **Page Builder Dynamic CPT Loops & C-SEC Block Ergonomics:** Mở đầy đủ sắp xếp (`published_at_desc`, `menu_order_asc`, `title_asc`), `show_pagination` (ép `page = 1` khi `false`) và `gap` (`--od-list-gap`) cho `core/list`; thêm `surface_style: "unstyled"` cho `core/loop-item` (bỏ border/bg/shadow/`rounded-lg`/`gap-3`/padding mặc định); mở khóa chiếu dữ liệu công khai đầy đủ (`slug`, `type_key`, `cover_url` kiểu `MediaUrl`, `cover_media`, `all_terms` + `terms.<tax>`, và `fields.*` đã lọc `is_entry_content`/un-nonced `Richtext`) vào declarative blocks trong `core/loop-item` kèm nối DB `EffectiveContentSchema` của CPT vào `ThemeUrlPolicy`; đồng thời truyền `ThemeUrlPolicy` của active theme (kèm `canonical_digest` SHA-256) vào validator & cache block, giữ/siết `| length`, hỗ trợ `| first`/`| last` có giữ nguyên typed node, và thống nhất `extract_safe_default_filter` (`| default("<safe-url>"[, true])` / `| d(...)`) cho `HrefUrl` và `MediaUrl` ở cả theme & block.
4. **Theme Demo Seeding (`SiteBlueprintV1` + `opendash seed`):** Mở rộng `SiteBlueprintV1` hỗ trợ `media[]`, `contact_forms[]`, `entries[].{excerpt,page_layout_key,terms}` cùng tham chiếu `"$media:<key>"` / `"$form:<slug>"` (ghi `builder_blocks` thẳng vào `content_entries.values_json["body"]` + refs + FTS index để hiển thị ngay không cần restart server) và lệnh CLI `opendash seed <dir-or-file>` (kèm `--assets-dir`), chặn tuyệt đối đọc file cục bộ `media[].file` qua HTTP (`422`)/MCP/remote CLI để chống LFI.

---

## The Problem

Qua kiểm tra trực tiếp mã nguồn tại `1761884e4`, một số điểm trong ghi chú ban đầu (`THEME_DEV_NOTES.md`) đã được giải quyết sẵn ở `main`:
- `CoreL10n::select_placeholder` (`cms/crates/opendash-server/src/content_render/l10n.rs#L156`) đã dùng `tr("-- Select --")` kèm bản dịch `vi.po` thay cho chuỗi hardcode.
- `css_trust.rs` (`cms/crates/opendash-server/src/template_sec/css_trust.rs#L6-L55`) và Spec A đã mở `scroll-behavior: smooth;`, `@import` nội bộ hợp lệ, `<input type="email|date">`, `| length` trên repeater `theme.json`, và `style="background-image: url('{{ entry.cover_url }}')"`.
- `cms/admin/src/tailwind-public-safelist.txt` (`#L3-L128`) đã safelist sẵn `contents`, `col-span-1..12`, `md:col-span-1..12`, `lg:col-span-1..12`, `md:grid`, `lg:grid`, `aspect-[4/5]`.

Tuy nhiên **các nhóm vướng mắc thực tế sau đây vẫn đang tồn tại trên `main@1761884e4`:**

| Vướng mắc thực tế | Vị trí mã nguồn tại `1761884e4` | Nguyên nhân gốc rễ |
| :--- | :--- | :--- |
| **`<picture>` của `od_image()` không nhận class, làm xẹp chiều cao `h-full` và đẩy chữ hero xuống ngoài `overflow-hidden`** | `cms/crates/opendash-core/src/media/render.rs#L147-L233`, `cms/crates/opendash-server/src/template_sec/image_nonces.rs#L244-L460`, `cms/crates/opendash-server/src/content_render/template_types.rs#L80-L105`, `cms/crates/opendash-server/src/page/media_render.rs#L58-L74` | `render_responsive_picture_html` chỉ gắn `input.class` vào `<img>`, luôn xuất `<picture>` trơn (mặc định `display: inline`), không có tham số `picture_class` cũng như không nhận diện class layout (`h-full`, `absolute`, `inset-0`); non-WebP bỏ rơi `<picture>` nếu truyền `picture_class`. |
| **`core/section` luôn gắn inline `style="background-color:var(--od-sec-bg,transparent)"` và padding cố định; chưa có `bleed`** | `cms/crates/opendash-server/src/builtin_blocks/section/block.json#L16-L163`, `cms/crates/opendash-server/src/page/blocks_layout.rs#L142-L206`, `cms/crates/opendash-server/src/page/scoped_css.rs#L149-L342` | Không có prop `bleed`; mọi section đều phát inline `style` (`background-color`, `background-image`, `min-height`) khiến utility/custom CSS trên section phải dùng `!important` để thắng specificity; nhưng nếu gỡ inline `--od-sec-bg` mà thiếu CSS base fallback sẽ làm `opendash-starter` mất màu header/footer. |
| **`core/row` không tự kích `grid_12` khi cột đặt `span`, bỏ mất `grid-cols-1` ở mobile khi responsive thiếu `mobile`, thiếu `stack_below` & `min-w-0`** | `cms/crates/opendash-server/src/page/blocks_layout.rs#L208-L390`, `cms/crates/opendash-server/src/page/blocks_interactive.rs#L119-L128`, `cms/crates/opendash-server/src/page/loop_engine.rs#L131-L147`, `cms/crates/opendash-server/src/builtin_blocks/row/block.json`, `cms/crates/opendash-server/src/builtin_blocks/column/block.json#L17-L26` | Chỉ bật `col-span-*` khi `layout_mode == "grid_12"`; khi `responsive` có `{desktop: 2}` mà bỏ qua `mobile`, `responsive_i64_cascade` chép `t -> m`, nên `grid-cols-{m}` thành `grid-cols-2` trên `390px`; `NativeParentInfo` thiếu `stack_below`; `core/column` thiếu `min-w-0` (`opendash-starter` header/footer vẫn khai `columns: 3` + `span: 12` nên luật auto-detect phải giữ nguyên tương thích!). |
| **`core/contact-form` thiếu `placeholder`, `default_value`, `col_span`; default `submit_label` hardcode tiếng Anh ở `block.json`** | `cms/crates/opendash-core/src/contact.rs#L28-L214`, `cms/crates/opendash-server/src/builtin_blocks/contact-form/block.json#L20-L26`, `cms/crates/opendash-server/src/page/cache_types/cache.rs#L20-L112`, `cms/crates/opendash-server/src/page/blocks_runtime.rs#L328-L335`, `cms/admin/src/features/contact/ContactPanel.tsx` | `FormField` chỉ có 5 trường cơ bản (`#[serde(deny_unknown_fields)]`), `block.json#L25` hardcode `"default": "Send Message"` chặn fallback `CoreL10n`, SSR dựng mọi field thành `div` dọc `1` cột không hỗ trợ `placeholder`/`default_value`. |
| **`core/list` + `core/loop-item` + block context hạn chế CPT dynamic cards trong Page Builder** | `cms/crates/opendash-server/src/builtin_blocks/list/block.json`, `cms/crates/opendash-server/src/builtin_blocks/loop-item/block.json#L38-L104`, `cms/crates/opendash-server/src/storage/builder/context_and_lists/builderrendercontext.rs#L187-L303`, `cms/crates/opendash-server/src/page/loop_engine.rs#L220-L552`, `cms/crates/opendash-server/src/page/theme_block_context.rs#L5-L43`, `cms/crates/opendash-server/src/template_sec/policy/part_block_scopes.rs#L115-L181` | `builderrendercontext.rs#L187-L190` chỉ map 2 giá trị `sort`; `core/list` luôn ép `gap:16px` (`--od-row-gap`) và hiện phân trang; `core/loop-item` luôn bọc border + `rounded-lg` + `gap-3` + `padding: 16px`; `theme_block_context.rs#L23-L26` xóa toàn bộ `entry.fields` trừ `"summary"` và thiếu `all_terms`/`terms`/`slug`/`type_key`; `part_block_scopes.rs` thiếu `all_terms`, `terms`, typed `cover_url` (`MediaUrl`), và schema CPT thực từ DB. |
| **C-SEC block validator thiếu active theme `options` policy, chặn `\| length` / `\| first` trên collection nhạy cảm, `\| default(...)` thiếu kiểm tham số & empty-string** | `cms/crates/opendash-server/src/template_sec/policy/block_url_scopes.rs#L3-L61,#L400-L428,#L511-L533`, `cms/crates/opendash-server/src/template_sec/policy/trusted_block_env.rs#L11-L26`, `cms/crates/opendash-server/src/template_sec/policy/theme_url_scopes.rs#L357-L384`, `cms/crates/opendash-server/src/page/render.rs#L35-L79`, `cms/crates/opendash-server/src/theme/types.rs#L151-L162` | `BlockSchemaTemplateContext` tạo `ThemeUrlPolicy` rỗng; `BuilderRenderContext` chưa giữ `ThemeUrlPolicy` active; `theme/types.rs` validate block trước khi dựng xong `url_policy`; `default_media_ok` & `is_block_style_media_expr` không kiểm `f.args` (hở Editor CSS injection!); `\| default('#id')` 1 đối số không thay được chuỗi rỗng `""` nếu thiếu tham số thứ 2 `true`; `\| first`/`\| last` chưa giữ được typed schema node. |
| **`SiteBlueprintV1` chưa seed được media cục bộ, `terms`/`excerpt`/`page_layout_key`/`contact_forms`, và `builder_blocks` đang ghi bảng legacy** | `cms/crates/opendash-core/src/blueprint/mod.rs#L106-L164`, `cms/crates/opendash-server/src/storage/blueprint/mod.rs#L25-L456`, `cms/crates/opendash-server/src/storage/public_content/entry_lookup.rs#L255-L278`, `cms/crates/opendash-server/src/cli.rs#L78-L193` | Developer dựng demo phải gọi API ngoài để upload media, gán term, tạo form; `blueprint/mod.rs` hiện thiếu `valid_folder_slug` trước `themes_root.join`, ghi `builder_blocks` vào `entry_builder_documents` thay vì `values_json["body"]` nên page Builder seed ra bị rỗng khi chưa restart server. |

---

## Goals

1. **Responsive Media & Layout Builders mượt mà chuẩn Tailwind:**
   - `od_image()` hỗ trợ `picture_class` tường minh và tự động gắn `class="contents"` khi token class gốc (đã bỏ modifier prefix kiểu `md:`/`hover:`) chứa `h-full` / `min-h-full` / `size-full` / `absolute` / `fixed` / `inset-0`; nếu truyền `picture_class` rõ ràng thì bọc `<picture class="...">` ngay cả với ảnh không có `webp_srcset`.
   - `core/section` có tùy chọn `bleed: true` (`conditions` ẩn `content_width`), giữ tương thích `opendash-starter` qua `@layer base` trên `.od-section` trong `tailwind-public.css`, và đồng bộ 100% điều kiện phát inline `style` với `scoped_css.rs` (không phát inline style rỗng).
   - `core/row` + `core/column` tự bật `grid_12` an toàn khi không khóa `layout_mode` lẫn `columns` mà có cột con đặt `span`, sửa mobile default `grid-cols-1` khi `responsive.mobile` không đặt, hỗ trợ `stack_below` (`md` | `lg` | `none`) nhất quán trên `render_row`/`render_column`/`reverse_mobile`, và thêm `min-w-0` vào cuối danh sách class cột.
2. **Contact Form linh hoạt & bản địa hóa hoàn chỉnh:**
   - Thêm `placeholder`, `default_value`, `col_span` (`1..=12`) vào `FormField` trong `opendash-core` với validation chặt chẽ, bỏ `"default": "Send Message"` trong `contact-form/block.json`, dựng grid 12 cột + rendered attributes an toàn ở `core/contact-form`, bản địa hóa nút gửi mặc định qua `CoreL10n`, và UI Admin đầy đủ tại Contact Forms.
3. **Page Builder truy vấn CPT động một nguồn dữ liệu & C-SEC Block chính xác hơn:**
   - `core/list` hỗ trợ chọn `sort` (`id_desc`, `id_asc`, `published_at_desc`, `menu_order_asc`, `title_asc`), tắt/bật phân trang (`show_pagination`, ép `page = 1` khi `false`), chỉnh `gap` với CSS var `--od-list-gap`, sửa cột mobile; `core/loop-item` có `surface_style: "unstyled"` thật sự sạch style wrapper mặc định.
   - `theme_block_context.rs` + `part_block_scopes.rs` mở chiếu đầy đủ thông tin công khai (`slug`, `type_key`, `cover_url` kiểu `MediaUrl`, `cover_media`, `all_terms`, `terms.<tax>`, `fields.*` đã loại bỏ `is_entry_content` / un-nonced `Richtext`), truyền DB `EffectiveContentSchema` từ `ResolvedList::Page` vào C-SEC validator cho custom block trong `core/loop-item`.
   - Block validator nhận biết `ThemeUrlPolicy` của active theme (chỉ cho `ResourceOwner::Theme`, không lẫn với props block hay rò cho plugin) qua `BlockTemplateCache` với khóa `ThemeUrlPolicy::canonical_digest()` (SHA-256 đầy đủ 8 trường), bảo đảm mọi điểm gọi theme/editor/dev-mode dựng `url_policy` trước khi validate block; siết an toàn `| length`, hỗ trợ `| first`/`| last` bảo toàn typed node, và dùng chung `extract_safe_default_filter` (`| default(...)` / `| d(...)` hỗ trợ tham số thứ 2 `boolean`) cho `HrefUrl` và `MediaUrl`.
4. **Demo Seed 1-lệnh qua `SiteBlueprintV1` + `opendash seed`:**
   - Mở rộng `SiteBlueprintV1` để khai báo `media` (local file path + `alt`/`title`, không có field URL ngoài), `contact_forms`, `entries[].{excerpt,page_layout_key,terms}` cùng cơ chế resolve `"$media:<key>"` và `"$form:<slug>"`.
   - Ghi đúng chuẩn OpenDash (`values_json["excerpt"]`, `values_json["body"]` + `replace_entry_builder_refs` + `sync_entry_search_index_in_conn`, `replace_term_ids`, `content_type_taxonomy_eligibility`), chạy dưới `SiteCoordinator::acquire` + `admit_mutation` cho CLI `opendash seed <dir-or-file>` / `opendash blueprint apply --assets-dir`, và chặn tuyệt đối `media[].file` qua HTTP (`422`), MCP, và remote CLI (`--url`/`--token`).

---

## Non-Goals

- **Không nhúng Node.js hoặc Tailwind CLI/JIT vào binary Rust đơn:** Giữ nguyên kiến trúc 1 file thực thi Rust (`opendash-tailwind.css` được build sẵn ở repo admin).
- **Không cho phép `core/template-part` lồng tùy ý vào nội dung Page Builder:** Hiển thị danh sách/thành phần động trong Builder đi qua `core/list` + `core/loop-item` (`unstyled`) + Custom Blocks hoặc `core/pattern-ref`, tránh vòng lặp vô hạn.
- **Không nới lỏng `sanitize_richtext` hay bật `| safe` trong block / không tin tưởng `entry.fields.*` chưa khai báo schema cho URL/CSS:** `| safe` vẫn bị cấm trong mọi `block.json` template; chuỗi không rõ schema hay `ScalarMap` vẫn bị cấm trong `style="..."`, `href`, `src`, và `od_image()`.
- **Không cho phép blueprint tải media từ URL ngoài (`url_hint` / remote fetch) qua server hay CLI seed:** Tránh mở bề mặt SSRF; asset chỉ nhập từ đĩa cục bộ qua offline CLI dưới `--assets-dir` đã kiểm tra traversal/symlink.
- **Không thêm SQL migration (`0` migration):** Toàn bộ mở rộng dùng đúng schema SQLite `0001`–`0043` hiện có.

---

## Open Questions

Không có câu hỏi mở — toàn bộ chi tiết kỹ thuật đã được đối chiếu và chốt giải pháp ở vòng Goldfish Round 1 trước khi trình Owner duyệt.

---

## Critical User Journeys (CUJs)

### CUJ 1: Ảnh `<picture>` `h-full` / hero overlay & Section/Row responsive không cần `!important`
- **Given:** Theme dùng `{{ od_image(entry.cover_media, "100vw", "w-full h-full object-cover") }}` trong thẻ card `aspect-[4/5]` hoặc `{{ od_image(hero_img, "100vw", "w-full h-full object-cover", picture_class="block w-full h-full") }}`, kết hợp Page Builder với `core/section` (`bleed: true`, custom class `bg-soft-cream`) và `core/row` (không khóa `columns`/`layout_mode`, `stack_below: "lg"`) chứa 2 `core/column` đặt `span: 7` và `span: 5`; trong khi `Header` của `opendash-starter` dùng `columns: 3` + `span: 12` vẫn giữ nguyên bố cục 3 cột.
- **When:** Render trang công khai trên desktop (`1440px`) và mobile (`390px`).
- **Then:**
  - Thẻ `<picture>` tự động có `class="contents"` (khi `class` chứa `h-full` và không truyền `picture_class`) hoặc dùng đúng `picture_class` đã khai báo (kể cả ảnh không có WebP), giúp ảnh phủ khít 100% khung mà không đẩy text overlay ra ngoài `overflow-hidden`.
  - `core/section` khi `bleed: true` dùng `max-w-none`, không phát inline style rỗng đè `bg-soft-cream`, trong khi `.od-starter-header` vẫn giữ `--od-sec-bg` nhờ rule `@layer base`.
  - `core/row` tự nhận `grid_12` cho bộ 2 cột `span: 7` / `span: 5`, xếp dọc `col-span-12` dưới `1024px` (`lg:col-span-7` / `lg:col-span-5` ở desktop), còn Header `opendash-starter` giữ `equal` `grid-cols-3`; `min-w-0` chống tràn ngang ở `390px`.

### CUJ 2: Form liên hệ 2 cột có `placeholder`, `default_value` và đa ngôn ngữ
- **Given:** Admin tạo `ContactForm` trong Admin → Contact (hoặc qua Blueprint) gồm các trường `full_name` (`col_span: 6`, `placeholder: "Nguyen Van A"`), `phone` (`col_span: 6`), `topic` (`kind: "select"`, `required: true`, `placeholder: "-- Chọn chủ đề --"`, `options: [...]`, `default_value: "Tour"`), và `notes` (`kind: "textarea"`, `col_span: 12`), đặt trong `core/contact-form` mà không sửa `submit_label`.
- **When:** Render trang `/contact` ở ngôn ngữ `vi` và `en`.
- **Then:** Form render đúng lưới `.builder-contact-grid grid grid-cols-12 gap-4` (`col-span-12 md:col-span-6` và `col-span-12`), giữ đúng `placeholder` (`<option value="" disabled>` khi `<select required>`), `default_value` thoát HTML an toàn (`selected`), và nhãn nút gửi mặc định tự dịch (`"Gửi tin nhắn"` ở `vi`, `"Send Message"` ở `en`).

### CUJ 3: Trang chủ Page Builder hiển thị danh sách CPT `tour` động theo thẻ Custom Block
- **Given:** Theme `hmrc-vintage` định nghĩa custom block `hmrc-vintage/tour-card` (`allowed_contexts: ["loop_item"]`, đọc `entry.title`, `entry.slug`, `entry.url`, `entry.cover_media`, `entry.fields.duration`, `entry.fields.price`, `entry.all_terms`) và Page `Home` chứa `core/list` (`type_key: "tour"`, `sort: "menu_order_asc"`, `page_size: 4`, `show_pagination: false`, `gap: 24`) bọc `core/loop-item` (`surface_style: "unstyled"`) → `hmrc-vintage/tour-card`.
- **When:** Admin chỉnh một Tour trong CPT `tour` (đổi tiêu đề, giá, ảnh đại diện) và mở trang `/` (kể cả thử `?list_<id>=99`).
- **Then:** Trang chủ `/` phản ánh ngay dữ liệu Tour mới nhất qua duy nhất 1 nguồn dữ liệu CPT, trang luôn khóa `page = 1` không render phân trang, card custom không bị wrapper border/`rounded-lg`/`gap-3`/`padding: 16px` mặc định của `core/loop-item` phá vỡ, `entry.fields` đã loại bỏ `is_entry_content`/raw un-nonced `Richtext`, và các field private/draft vẫn bị loại bỏ hoàn toàn.

### CUJ 4: Author block & theme dùng `| length`, `| first`, `| default('#contact', true)`, và seed demo 1 lệnh
- **Given:** Theme block viết `{% if options.featured_cards | length > 0 %}` / `{{ (options.featured_cards | first).title }}` / `<a href="{{ cta.url | default('#contact', true) }}">`, và thư mục theme/site đi kèm `blueprint.json` + ảnh `seed-images/hero.jpg` + `contact_forms` + `entries[].{excerpt,page_layout_key,terms,builder_blocks}`.
- **When:** Chạy `opendash check theme`, mở trang chủ, và chạy `opendash seed themes/my-theme/blueprint.json` tại site local.
- **Then:** Theme/block pass C-SEC mà vẫn chặn `| default("javascript:alert(1)")`, `{{ entry.cover_url | default(editor_prop) }}` trong `style="..."`, hay `| safe`; `opendash seed` ingest ảnh tạo variant hợp lệ, tạo `contact_forms`, bài/CPT Builder (render được ngay trên server không cần restart), gán `entry_terms` & `content_type_taxonomy_eligibility`, và thay `"$media:hero"` / `"$form:contact"` thành ID thực; trong khi HTTP `/api/admin/blueprint/apply`, MCP `blueprint_apply` và remote CLI từ chối rõ ràng (`422` HTTP / lỗi validation) nếu JSON chứa `media[].file`.

---

## Technical Plan (Architecture)

### 1. Responsive `<picture>` & Core Layout Primitives

#### 1.1. `od_image()` `picture_class` & tự động layout-transparent `contents`
- **`cms/crates/opendash-core/src/media/render.rs` (`#L147-L233`):**
  - Thêm `pub picture_class: &'a str` vào `ResponsivePictureInput<'a>` (cập nhật 2 call-site struct ngoài test là `cms/crates/opendash-server/src/content_render/template_types.rs#L91` đặt `picture_class: ""`, `cms/crates/opendash-server/src/page/media_render.rs#L59` đặt `picture_class: ""`, và `cms/crates/opendash-server/src/template_sec/image_nonces.rs#L446`).
  - Xác thực `input.picture_class` bằng `crate::icons::valid_icon_class_attr` khi không rỗng.
  - Chuẩn hóa nhận diện token layout trên `input.class`: tách theo `split_whitespace()`, bỏ mọi Tailwind modifier prefix bằng `tok.rsplit(':').next().unwrap_or(tok)`, kiểm tra khớp chính xác `matches!(base, "h-full" | "min-h-full" | "size-full" | "absolute" | "fixed" | "inset-0")`.
  - Quy tắc xuất thẻ `<picture>`:
    1. Nếu `!input.picture_class.is_empty()` → dùng `class="{picture_class}"` trên `<picture>` **kể cả khi `input.webp_srcset.is_none()`** (bọc `<picture class="...">{img}</picture>` để thống nhất kiểu phần tử DOM cho CSS `aspect-*` / overlay ở mọi định dạng ảnh).
    2. Ngược lại, nếu `input.webp_srcset.is_some()` **và** `has_layout_fill_class(input.class)` → xuất `<picture class="contents"><source ...>{img}</picture>`.
    3. Ngược lại → giữ nguyên 100% đầu ra hiện tại (`<picture><source ...>{img}</picture>` khi có `webp_srcset`, hoặc `{img}` khi không có `webp_srcset`).
- **`cms/crates/opendash-server/src/template_sec/image_nonces.rs` (`#L238-L460`) & `cms/crates/opendash-server/src/template_sec/policy/block_stmt_walker.rs` (`#L73-L94`):**
  - Mở rộng `IMAGE_PARAM_NAMES` thành 7 tham số: `["sizes", "class", "alt", "loading", "decoding", "fetchpriority", "picture_class"]`.
  - Xác thực `picture_class` ở cả AST (`validate_od_image_param_expr` slot `6` dùng `s.is_empty() || valid_icon_class_attr(s)`) và runtime (`pos.len() <= 8`). **Quan trọng:** đọc và consume `picture_class` (`extract_str_arg(pos, &kwargs, 7, "picture_class", "")?`) **trước** `kwargs.assert_all_used()` và áp dụng sớm cho nhánh null/non-image (`media.is_none()` / `kind != "image"`) hoặc extract đủ kwargs trước khi kiểm `safe_media` để không báo lỗi `kwargs.assert_all_used()` sai trên nhánh null!
  - Bổ sung `pub param_exprs: Vec<&'a Expr<'a>>` vào `OdImageCall<'a>` cho các biểu thức động trong slot `0..=6` và kiểm tra từng biểu thức qua `check_block_expr_restrictions` trong `block_stmt_walker.rs` để ngăn biểu thức nhạy cảm/object lọt vào thuộc tính `od_image`.

#### 1.2. `core/section`: `bleed`, tương thích `opendash-starter` qua `@layer base` & Conditional Inline Styles
- **`cms/admin/src/tailwind-public.css` + rebuild `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css`:**
  - Hiện `opendash-starter/assets/style.css#L16-L17` đặt `.od-starter-header{--od-sec-bg:var(--od-color-surface,#fff)}` và `.od-starter-footer{--od-sec-bg:var(--od-color-surface-alt,#f8fafc)}` nhưng không tự viết `background-color: var(--od-sec-bg)`. Để vừa giữ màu header/footer của starter vừa không ép inline `style="background-color:..."` thắng mọi Tailwind utility class, thêm quy tắc specificity `(0, 1, 0)` bên trong `@layer base`:
    `@layer base { .od-section { background-color: var(--od-sec-bg, transparent); } }`
    Do thuộc `@layer base`, mọi utility class của Tailwind (như `bg-soft-cream`, `bg-slate-900`) tự động thắng mà không cần `!important`, còn `.od-starter-header`/`.od-starter-footer` vẫn ăn `--od-sec-bg` bình thường!
- **`cms/crates/opendash-server/src/builtin_blocks/section/block.json` & `cms/crates/opendash-server/src/page/blocks_layout.rs` (`#L142-L206`):**
  - Thêm field `bleed` (`type: "boolean"`, `default: false`) vào `core/section`, và gắn `"conditions": [[{"field": "bleed", "op": "not_equals", "value": true}]]` lên field `content_width` trong `section/block.json`.
  - Khi `bleed == true`: thêm class `od-section-bleed` vào outer `<tag>`, ép inner container dùng `max-w-none` (ghi đè `width_cls`). (Kiểm chứng `section/block.json#L146-L152` hiện không đặt `default` padding nên khi user không cấu hình padding thì `pad_tw`/`pad_fb` rỗng = padding `0`).
  - **Đồng bộ 100% điều kiện phát inline `style` với `scoped_css.rs#L149-L342`:**
    - `min-height:var(--od-sec-min-h,0px);`: phát khi `min_height` có ít nhất 1 giá trị hữu hạn `> 0.0` (kiểm cả scalar hoặc responsive object `desktop`/`tablet`/`mobile`, hoặc field spec `default > 0`).
    - `background-color:var(--od-sec-bg,transparent);`: phát khi `bg_color` (sau `.trim()`) khác rỗng, khác `"transparent"`, và thỏa `valid_color_value(s)`.
    - `background-image:var(--od-sec-bg-img,none);background-size:cover;background-position:var(--od-sec-fx,50%) var(--od-sec-fy,50%);`: phát khi `bg_image` thỏa `valid_sha256_media_id(s)` (hoặc `has_overlay == true` thì vẫn giữ overlay inner `div` riêng như hiện tại, không ép outer `background-image`).
    - Nếu không có phần tử nào được đẩy vào `style_parts` → không xuất thuộc tính `style="..."`.

#### 1.3. `core/row` & `core/column`: Auto `grid_12` an toàn, `has_m` mobile, `stack_below`, `min-w-0`
- **`cms/crates/opendash-server/src/builtin_blocks/row/block.json` & `cms/admin/src/tailwind-public-safelist.txt`:**
  - Thêm prop `stack_below` (`"type": "select"`, options: `"md"` `"< 768px (Default)"`, `"lg"` `"< 1024px"`, `"none"` `"Never (Keep Columns)"`, `"default": "md"`).
  - Thêm preset options `grid_7_5`, `grid_5_7`, `grid_6_6` bên cạnh `grid_8_4`, `grid_4_8`.
  - Thêm `min-w-0` vào `cms/admin/src/tailwind-public-safelist.txt` (xác nhận `md:grid`, `lg:grid`, `lg:grid-cols-1..12`, `lg:col-span-1..12` đã có sẵn ở `#L47-L130`).
- **Tách `cms/crates/opendash-server/src/page/blocks_layout_grid.rs` *(mới, `<= 250` LOC)* để giữ `blocks_layout.rs` (`572` LOC) luôn `<= 550` LOC:**
  - **Quy tắc `resolve_row_layout_mode(row_node: &BlockNode, active_children: &[(&BlockNode, &RegisteredBlockDef)]) -> &'static str`:**
    1. Nếu `row_node.props.get("layout_mode").and_then(Value::as_str)` có mặt: `"grid_12"` → `"grid_12"`; giá trị khác (`"equal"`) → `"equal"`.
    2. Nếu `row_node.props.get("layout_mode")` **vắng mặt** nhưng `row_node.props.get("columns").is_some()` → **`"equal"`** (bảo toàn 100% template cũ như `opendash-starter/template-part/header.html` đặt `"columns": 3` và con `"span": 12`!).
    3. Ngược lại (cả `layout_mode` và `columns` đều vắng mặt trong `row_node.props`), nếu có ít nhất 1 child `core/column` trong `active_children` chứa key `"span"` trong `child.props` → tự suy thành `"grid_12"`; nếu không → `"equal"`.
  - **Truyền `active_children` & `stack_below` đồng bộ:**
    - Cập nhật `render_native_container` và `render_row` để nhận `active_children: &[(&BlockNode, &RegisteredBlockDef)]` từ `node_renderer.rs#L296` và `loop_engine.rs#L168`.
    - Thêm `pub stack_below: &'static str` (giá trị `"md" | "lg" | "none"`, mặc định `"md"`) vào `NativeParentInfo` (`blocks_layout.rs#L12-L20`), tính một lần trong `compute_child_native_parent` (`blocks_interactive.rs#L119`) và `loop_engine.rs#L131`.
    - Trong `render_row`: áp dụng `stack_below` nhất quán cho **cả `reverse_mobile`** (`flex flex-col-reverse md:grid` với `"md"`, `flex flex-col-reverse lg:grid` với `"lg"`, `grid` với `"none"`) lẫn các lớp `grid-cols-*`:
      - Mode `grid_12`: dùng `grid-cols-12` nếu `stack_below == "none"`, `lg:grid-cols-12` nếu `stack_below == "lg"` (+ `grid-cols-1` ở mobile khi `!reverse_mobile`), và `md:grid-cols-12` nếu `stack_below == "md"`.
      - Mode `equal`: dùng `responsive_i64_cascade(&node.props, "columns", 2)` (trả về `(is_resp, has_t, d, t, m, has_m)` — bổ sung thêm `has_t = obj.get("tablet").and_then(Value::as_i64).is_some()`). Khi `is_resp && !has_m`, `m` cơ sở phải xuất `grid-cols-1` thay vì lấy `t`; và phân phối breakpoint theo `stack_below`:
        - `"md"` (default): giữ nguyên hành vi chuẩn + bảo toàn test `m6_s05_tests/suite_03.rs#L176-L188` (`grid-cols-{m}`, `md:grid-cols-{t}` khi `has_t || !is_resp && d > 1`, `lg:grid-cols-{d}` khi `d != t`).
        - `"lg"`: `grid-cols-{1 hoặc m nếu has_m}`, `md:grid-cols-{t}` chỉ khi `has_t`, `lg:grid-cols-{d}`.
        - `"none"`: đặt `grid-cols-{m nếu has_m else t nếu has_t else d}` làm lớp base không đợi breakpoint `md:`.
    - Trong `render_column`: áp dụng `parent.stack_below` tương ứng cho `col-span-*` (`col-span-12` dưới ngưỡng stack trừ khi `span.mobile` đặt riêng; `md:col-span-{t}` khi `has_t` hoặc `stack_below == "md"`; `lg:col-span-{d}` khi `stack_below == "lg"` hoặc `d != t`). Và **thêm `"min-w-0"` ở cuối danh sách `cls`** (ngay trước `.join(" ")`) để không phá các assertion tiền tố trong `m6_s05_tests/suite_03.rs#L181` (`"od-column builder-column flex flex-col text-justify justify-start"`).

---

### 2. Contact Form Schema UX & Bản địa hóa

#### 2.1. `FormField` trong `opendash-core/src/contact.rs` (`#L26-L214`)
- Mở rộng `FormField` (giữ `#[serde(deny_unknown_fields)]`):
  - `#[serde(default, skip_serializing_if = "Option::is_none")] pub placeholder: Option<String>`
  - `#[serde(default, skip_serializing_if = "Option::is_none")] pub default_value: Option<String>`
  - `#[serde(default, skip_serializing_if = "Option::is_none")] pub col_span: Option<u8>`
- Ràng buộc kiểm tra chặt trong `validate_form_schema(&FormSchema)`:
  - `placeholder`: khi là `Some(p)`:
    - Từ chối nếu `field.kind == FormKind::Checkbox`.
    - Từ chối nếu `p.trim().is_empty()` (UI phải gửi `None`/omit key khi để trống).
    - Yêu cầu `p.chars().count() <= 160` và `!has_disallowed_control_chars(p, false)`.
  - `default_value`: khi là `Some(v)`:
    - Từ chối nếu `v.trim().is_empty()` (`Checkbox` cũng bắt buộc rõ `"true"` hoặc `"false"`).
    - `Select`: `field.options.iter().any(|o| o == v)` phải là `true`.
    - `Checkbox`: `v == "true" || v == "false"`.
    - `Email`: `valid_ascii_email(v)`.
    - `Text`: `v.chars().count() <= MAX_TEXT_EMAIL_CHARS` (`254`) và `!has_disallowed_control_chars(v, false)`.
    - `Textarea`: `v.chars().count() <= MAX_TEXTAREA_CHARS` (`4000`) và `!has_disallowed_control_chars(v, true)`.
  - `col_span`: nếu `Some(n)` bắt buộc `(1..=12).contains(&n)`.

#### 2.2. SSR & Grid 12 cột (`contact-form/block.json`, `cache_types/cache.rs`, `blocks_runtime.rs`, `content_render/l10n.rs`)
- **`cms/crates/opendash-server/src/builtin_blocks/contact-form/block.json` (`#L20-L26`) & `content_render/l10n.rs` & `cms/l10n/{opendash.pot,vi.po}`:**
  - Xóa `"default": "Send Message"` khỏi field `submit_label` trong `contact-form/block.json` để khi Builder tạo block mới không lưu cứng chuỗi tiếng Anh vào `node.props` (giúp runtime fallback qua `CoreL10n` thực sự kích hoạt theo locale!).
  - Thêm `pub contact_default_submit: Cow<'static, str>` (`tr("Send Message")`, dịch tiếng Việt `"Gửi tin nhắn"`) vào `CoreL10n` và thay cho literal `"Send Message"` tại `blocks_runtime.rs#L335`.
- **`cms/crates/opendash-server/src/page/cache_types/cache.rs#L20-L112`:**
  - Bọc các field trong `<div class="builder-contact-grid grid grid-cols-12 gap-4">...</div>`.
  - Mỗi `.builder-contact-field` mang thêm class `min-w-0` + span: mặc định (`None` hoặc `12`) → `col-span-12`; khi `Some(n)` với `1..=11` → `col-span-12 md:col-span-{n}`.
  - Quy tắc render từng `FormKind` (mọi giá trị đều escape qua `escape_html`):
    - `Text` / `Email`: thêm ` placeholder="{escaped}"` nếu `placeholder.is_some()` và ` value="{escaped}"` nếu `default_value.is_some()`.
    - `Textarea`: thêm ` placeholder="{escaped}"` nếu có, và nội dung `{escaped}` bên trong `<textarea ...>{escaped}</textarea>`.
    - `Select`:
      - Nếu `field.placeholder.is_some()` **hoặc** `!field.required`: chèn `<option value=""{disabled_attr}{selected_attr}>{label}</option>` ở đầu `<select>`, trong đó:
        - `{label}` là `escape_html(placeholder)` nếu có `placeholder`, ngược lại `escape_html(&l10n.select_placeholder)`;
        - `{disabled_attr}` là `" disabled"` khi `field.required` (buộc HTML5 constraint validation bắt chọn option khác rỗng), rỗng khi `!field.required`;
        - `{selected_attr}` là `" selected"` khi `field.default_value.is_none()`.
      - Nếu `field.required && field.placeholder.is_none()`: giữ nguyên hành vi cũ (không chèn option rỗng để bảo toàn 100% test `contact` hiện tại).
      - Mỗi option trong `field.options`: thêm `" selected"` khi `field.default_value.as_deref() == Some(opt.as_str())`.
    - `Checkbox`: thêm `" checked"` khi `field.default_value.as_deref() == Some("true")`.
- **Admin UI (`cms/admin/src/api/contact.ts`, `ContactPanel.tsx` -> tách `ContactFieldRowEditor.tsx` `<= 250` LOC):**
  - Cập nhật interface `ContactFormField` (`placeholder?: string`, `default_value?: string`, `col_span?: number`).
  - Normalize input rỗng `""` / toàn khoảng trắng về `undefined` khi gửi lên và khi so sánh dirty-check để tránh false positive.
  - Khi đổi `kind` của field (ví dụ sang `checkbox` hoặc giữa `select` và `text`), tự động dọn `placeholder`/`default_value` không tương thích để tránh lỗi 422.
  - Control Width có presets (`Full width` = `undefined`/`12`, `1/2` = `6`, `1/3` = `4`, `2/3` = `8`) + luôn hiển thị fallback option `<option value={n}>{n}/12</option>` nếu `col_span` mang giá trị `1..=11` tùy chỉnh từ API/Blueprint. Đồng bộ chuỗi mới sang `cms/l10n/{opendash.pot,vi.po}`.

---

### 3. Page Builder Dynamic CPT Queries & C-SEC Block Ergonomics

#### 3.1. `core/list` & `core/loop-item` Dynamic CPT Ergonomics
- **`builtin_blocks/list/block.json` & `builderrendercontext.rs#L187-L307` & `loop_engine.rs#L479-L552` & `blocks_runtime.rs#L27-L160`:**
  - Mở rộng field `sort` trong `list/block.json` và match ở `builderrendercontext.rs#L187`:
    - `id_desc` (`PublishedListSort::IdDesc`, default), `id_asc` (`IdAsc`), `published_at_desc` (`PublishedAtDesc`), `menu_order_asc` (`MenuOrderAsc`), `title_asc` (`TitleAsc`).
  - Thêm `show_pagination` (`boolean`, `default: true`) và `gap` (`range`, `min: 0`, `max: 64`, `step: 4`, `default: 16`, `unit: "px"`, `responsive: true`, `"css_var": "--od-list-gap"`).
  - Trong `builderrendercontext.rs#L213-L217`: khi `bool_prop(&node.props, "show_pagination", true) == false`, **ép `page = 1`** (bỏ qua tham số `?list_<id>=N` trên URL để không kích hoạt trạng thái `out_of_range` sai).
  - Trong `blocks_runtime.rs` & `loop_engine.rs`:
    - Chỉ render `.builder-list-nav` khi `show_pagination == true`.
    - Tham số hóa helper dùng chung `gap_classes_and_fallback_with_var(props, "gap", 16, "--od-list-gap")` từ `blocks_layout_grid.rs` để `core/list` dùng `gap:var(--od-list-gap,...)` thay cho `gap:16px;` cứng hay `--od-row-gap`.
    - Sửa bug `has_m` cho `columns` trong `blocks_runtime.rs#L84-L108` (`render_list` + kiểm tra `blocks_archive.rs` nếu dùng chung helper cột lưới).
- **`builtin_blocks/loop-item/block.json` & `loop_engine.rs#L220-L310`:**
  - Thêm option `surface_style: "unstyled"` vào `loop-item/block.json`.
  - Khi `surface_style == "unstyled"`: trong `loop_engine.rs`, xuất class tối giản (`od-loop-item builder-loop-item`) — **không** thêm border/background/shadow mặc định, **không** ép `rounded-lg` khi user không tự đổi `radius`, **không** ép `flex flex-col gap-3` khi không dùng layout vertical/horizontal có khoảng đệm mặc định, và **bỏ** `data-od-spacing="padding"`/`padding: 16px` mặc định trừ khi `loop_item.props.get("padding")` được user khai báo tường minh.

#### 3.2. Chiếu dữ liệu CPT công khai đầy đủ cho Loop Custom Blocks
- **`cms/crates/opendash-server/src/page/theme_block_context.rs` (`#L5-L43`, hiện `63` LOC):**
  - `loop_entry_value(entry: &EntryView)` vẫn giữ allowlist `.retain(...)` rõ ràng trên JSON serialized của `EntryView` (đảm bảo `ext`, `theme_ext`, `richtext_html`, `parent`, `created_at`, `updated_at` không bao giờ lọt ra): thêm `"slug"`, `"type_key"`, `"all_terms"`, `"terms"`, `"cover_url"`, `"cover_media"`, `"fields"` vào danh sách giữ lại.
  - Trên `"cover_media"` và `"cover"`: `hydrate_entry_views_projected_in_conn` (`hydration_and_related.rs#L494`) đã bật `tag_media_provenance: true` nên cả `cover_media` lẫn các đối tượng media trong `entry.fields` đều đã có sẵn `MEDIA_PROVENANCE_KEY` từ DB hydrator (chỉ sao `cover_media` sang `"cover"` nếu thiếu, **không** dùng đệ quy tự đoán object trong `theme_block_context.rs` để tránh giả mạo `SafeMediaObject`).
  - Trong object `"fields"` giữ các trường của `entry.fields`, **trừ** các key thuộc tập `{ f.key | f.is_entry_content }` trên `entry.field_list` **và** các key thuộc `entry.richtext_html.keys()` (vì `builderrendercontext.rs#L284` hydrate với `richtext_nonces = None`, tránh để chuỗi HTML thô của `Richtext`/`body` đi vào `entry.fields`).
- **`cms/crates/opendash-server/src/template_sec/policy/part_block_scopes.rs` (`#L115-L182`) & `types.rs`:**
  - Thêm variant **`FieldTemplateNode::MediaUrl`** (ánh xạ sang `BlockSensitiveKind::MediaUrl` trong `block_url_scopes.rs`) để dùng cho `entry.cover_url` và `featured_story.cover_url`, giúp cả `<img src="{{ entry.cover_url }}">`, `style="background-image:url('{{ entry.cover_url }}')"`, và `| default('', true)` đều hoạt động đúng.
  - Bổ sung vào `entry` scope (`loop_item` / `part_entry`) các khóa:
    - `"slug": Scalar`, `"type_key": Scalar`, `"cover_url": MediaUrl`, `"cover_media": Media`,
    - `"all_terms": Repeater({ "id": Scalar, "kind": Scalar, "name": Scalar, "slug": Scalar, "url": Url })`,
    - `"terms": TrustedLink` *(hoặc node ánh xạ theo taxonomy giống `theme_url_scopes.rs#L150-L191`, cho phép `{% for t in entry.terms.category %}` khớp với `EntryView::terms: BTreeMap<String, Vec<PublicTermView>>`, trong khi `all_terms` phục vụ duyệt phẳng `{% for t in entry.all_terms %}`)*.
  - Schema cho `entry.fields`:
    - Khi `ResolvedList::Page` (`builderrendercontext.rs#L288-L292`) có `entry_schema: Some(eff)` (CPT từ `theme.json` **lẫn CPT do Admin tạo qua Content Models**), `loop_declarative.rs` nạp các trường công khai (`FieldRole::Editor`, không `is_entry_content`, không `Richtext` không nonce) vào `ThemeUrlPolicy::with_cpt_entry_fields` (hoặc merge an toàn qua nhiều CPT nếu cần; nếu hai CPT cùng page trùng key nhưng khác type thì hạ xuống `Scalar` khi xung đột!).
    - Với phần dự phòng cho key chưa có trong bản đồ tĩnh lúc validate theme package (khi không có DB runtime): chỉ cho phép `entry.fields.<tên_trường_đơn>` ở ngữ cảnh văn bản HTML thoát ký tự (`{{ entry.fields.price }}`), **tuyệt đối đánh dấu riêng** (ví dụ `BlockSensitiveKind::OpaqueScalar` / không trả `None` như scalar prop thông thường) để `block_stmt_walker.rs` **từ chối** nếu dùng trong `style="..."`, `href`, `src`, `action`, `.css`/`.classes`, hay `| tojson`!

#### 3.3. Truyền Theme `options` Policy, `canonical_digest` & Filter An Toàn / `| default`
- **Tách `cms/crates/opendash-server/src/template_sec/policy/block_filter_checks.rs` *(mới, `<= 250` LOC)* và giữ `block_url_scopes.rs` (`598` LOC) + `block_stmt_walker.rs` (`582` LOC) nghiêm ngặt `<= 550` LOC.**
- **Truyền `ThemeUrlPolicy` đầy đủ & chống stale cache (`theme_url_policy`, `BlockTemplateCache`, mọi validator theme):**
  1. Thêm `ThemeUrlPolicy::canonical_digest(&self) -> String` trong `template_sec/policy/types.rs` tính **SHA-256 trên toàn bộ 8 trường** của `ThemeUrlPolicy` (`media_urls`, `href_urls`, `options_tree`, `custom_options_pages`, `cpt_entry_fields`, `term_fields`, `extra_site_options`, `extra_theme_options`) thay vì `entry_fields_fingerprint()` vốn chỉ băm độ dài `so={len}|to={len}`.
  2. Thêm `pub theme_url_policy: ThemeUrlPolicy` vào `BuilderRenderContext` (`builderrendercontext.rs`), nạp trong `read_render_context_for_locale_tx` qua helper `storage/overrides/theme_policy.rs::active_theme_url_policy_in_conn` (hỗ trợ cả active live folder theme); truyền `Some(&state.theme_url_policy)` vào `BlockTemplateCache::get_or_validate_with_policy` tại `node_renderer.rs` và `loop_declarative.rs` **chỉ khi `def.owner` là `ResourceOwner::Theme`** (plugin block vẫn nhận `None` để không tự dưng đọc option của theme).
  3. Cập nhật khóa của `BlockTemplateCache` (`page/cache_types/types.rs`, `page/render.rs#L35-L79`) thành `(block_id, digest, cache_epoch, supports_children, theme_policy_digest)` với `theme_policy_digest = policy.canonical_digest()`.
  4. Sắp xếp lại thứ tự build `url_policy` trước `collect_package_blocks*` và truyền `Some(&url_policy)` tại **toàn bộ 5 điểm validate theme**: `theme/types.rs#L151-L162`, `theme/package.rs#L394`, `routes/themes/file_editor_validation.rs#L94-L100,#L240-L290`, `dev_mode/types.rs#L240-L355`, và `storage/package_installations/lifecycle.rs` + `storage/theme/read/activate_revision.rs`.
  5. Tách bạch phạm vi trong `BlockSchemaTemplateContext` (`block_url_scopes.rs#L19-L24`): không trộn `schema.fields` của block vào `policy.options_tree` (tránh prop block làm ô nhiễm `options.*`); với `theme_options.<unknown>` chưa khai báo trong `policy` thì trả `Some(BlockSensitiveKind::ObjectOrNonScalar)` (fail-closed thống nhất với `options.<unknown>`).
- **Filter An Toàn (`block_filter_checks.rs` + `block_url_scopes.rs`):**
  1. **Giữ chuẩn `| length`** (loại bỏ `"count"` khỏi Spec vì `ALLOWED_FILTERS` và `environment.rs` chỉ đăng ký `length` — dùng 1 tên thống nhất tránh phình allowlist): cho phép `| length` trên `Repeater`, `Gallery`, `EntryRef`, `TermRef`, `Media`, `Url`, `MediaUrl` (chú ý: **không** cho phép `| length` trên `Richtext` để tránh đo độ dài chuỗi nonce `__OD_RT_...__`; và bắt buộc `f.args.is_empty()` để không giấu biến nhạy cảm trong tham số filter). Khi outer filter là `| length` với `f.args.is_empty()` trên node không phải `Richtext`/`OpaqueScalar` → kết quả là số nguyên không nhạy cảm (`classify` trả `None`, `touches_sensitive` trả `false`).
  2. **`| first` / `| last` có giải mã node tĩnh (`resolve_expr_field_node`):** Khi gặp `Expr::Filter(f)` với `f.name` là `"first" | "last"` và `f.args.is_empty()`:
     - `Gallery` → `Media`
     - `EntryRef { multiple: true }` → `EntryRef { multiple: false }`
     - `TermRef { multiple: true }` → `TermRef { multiple: false }`
     - `Repeater(fields)` → `Group(fields)`
     Cho phép dùng cả `(options.highlights | first).title` lẫn `od_image(entry.gallery | first, ...)` mà vẫn chặn xuất thô `{{ options.highlights | first }}` hay dùng làm URL/CSS nếu trường con không phải URL/Media hợp lệ.
  3. **Hàm dùng chung `extract_safe_default_filter(expr, allow_empty: bool) -> Option<&Expr>` cho cả Theme & Block (`theme_url_scopes.rs`, `block_url_scopes.rs`, `trusted_block_env.rs`):**
     - Khớp `Expr::Filter(f)` với `f.name == "default" || f.name == "d"`.
     - Kiểm tra chặt `f.args`: bắt buộc `1..=2` đối số positional (từ chối mọi keyword arg hay splat):
       - `args[0]` phải là `CallArg::Pos(Expr::Const(c))` kiểu `str` thỏa `validate_theme_option_url(s).is_ok()` (hoặc `s.is_empty()` **chỉ khi** `allow_empty == true`, dành riêng cho `MediaUrl` bên trong `style="background-image:url('...')"`). Với `HrefUrl`, luôn bắt buộc `allow_empty == false` (`""` không hợp lệ ở `href`).
       - `args[1]` (nếu có) phải là `CallArg::Pos(Expr::Const(c))` kiểu `bool` (cho phép `| default('#contact', true)` để thay thế cả chuỗi rỗng `""` do `field_hydrate` trả về ở `Url`/`Link` rỗng!).
     - Gọi thống nhất helper này trong:
       - `block_url_scopes.rs::is_valid_block_url_expr` (`allow_empty = false` cho `HrefUrl`) & `check_block_expr_restrictions` & `classify_block_sensitive_expr` (giữ nguyên `BlockSensitiveKind::HrefUrl` / `MediaUrl` xuyên qua wrapper `| default` để không lọt sang slot sai!).
       - `trusted_block_env.rs::is_block_style_media_expr` (`allow_empty = true`, đóng lỗ hổng `{{ entry.cover_url | default(editor_prop) }}` trong `style="..."`!).
       - `theme_url_scopes.rs::is_valid_theme_url_expr` (`allow_empty = false` cho `HrefUrl`).

---

### 4. Theme Demo Seeding (`SiteBlueprintV1` + CLI `opendash seed`)

#### 4.1. Mở rộng Schema `SiteBlueprintV1` (`opendash-core/src/blueprint/mod.rs` & `schemas.rs`)
- Bổ sung các cấu trúc tương thích ngược hoàn toàn (`#[serde(default)]`):
  - `BlueprintMediaSpec`: `{ pub key: String, #[serde(default)] pub file: Option<String>, #[serde(default)] pub alt: Option<String>, #[serde(default)] pub title: Option<String> }` (`key` phải thỏa `valid_snake_key` hoặc `[a-z0-9][a-z0-9_-]*` giới hạn 64 ký tự; không thêm `url_hint` để không gợi ý remote fetch).
  - `BlueprintEntryTermRef`: `{ pub taxonomy: String, pub slug: String }`.
  - Mở rộng `BlueprintEntrySpec`: thêm `pub excerpt: Option<String>`, `pub page_layout_key: Option<String>`, `#[serde(default)] pub terms: Vec<BlueprintEntryTermRef>`.
  - `BlueprintContactFormSpec`: `{ pub slug: String, pub title: String, #[serde(default)] pub status: Option<String>, pub schema: crate::contact::FormSchema }`.
  - Mở rộng `SiteBlueprintV1`: thêm `#[serde(default)] pub media: Vec<BlueprintMediaSpec>` và `#[serde(default)] pub contact_forms: Vec<BlueprintContactFormSpec>`.
  - Mở rộng `BlueprintApplyCounts`: thêm `pub media: usize` và `pub contact_forms: usize`.
- `SiteBlueprintV1::validate()`: kiểm trùng lặp `media[].key` (tối đa `64` items), `media[].alt` / `media[].title` không chứa control char và giới hạn độ dài, `contact_forms[].slug` & `schema` qua `validate_form_schema`, và `entries[].terms` (`taxonomy`/`slug` không rỗng). Đồng bộ schema `"blueprint"` trong `opendash-core/src/schemas.rs`.

#### 4.2. Thực thi An toàn, Tách Modular `storage/blueprint/`, Chống Deadlock & LFI
- Tách `cms/crates/opendash-server/src/storage/blueprint/mod.rs` (hiện `456` LOC) thành 4 file dưới `300` LOC mỗi file:
  - `storage/blueprint/mod.rs`: `apply_blueprint`, `apply_blueprint_with_options`, quy trình tiền kiểm (`preflight`), transaction `BEGIN IMMEDIATE` (chính SQLite lock ngay đầu để tránh upgrade lock), `CreateOnly` checks trong tx (gồm cả `contact_forms`), `site`/`theme`/`reading`. **Sửa traversal cũ tại `#L51`:** kiểm tra `opendash_core::id::valid_folder_slug(slug)` trước `themes_root.join(slug)` và không lộ đường dẫn đĩa tuyệt đối trong thông báo lỗi HTTP.
  - `storage/blueprint/media.rs`:
    - Kiểm cứng đầu vào ngay trước mọi bước khác (kể cả khi `dry_run == true`): nếu `assets_root.is_none()` mà `blueprint.media.iter().any(|m| m.file.is_some())` → trả ngay `BlueprintApplyError::Validation` (HTTP **`422 Unprocessable Entity`** theo `routes/operations/blueprint.rs#L59-L67`).
    - Nếu `assets_root = Some(root)`: canonicalize `root`, duyệt từng segment của `file` kiểm tra không có `..`, root/prefix, NUL, chạy `ensure_no_reparse_or_symlink` ở từng thư mục con + `symlink_metadata` xác nhận là file thường + canonical path nằm gọn trong `root`, kiểm dung lượng `<= MAX_MEDIA_BYTES` **trước** khi `fs::read`.
    - Ở bước validate/dry_run: decode thử kiểm tra ảnh hợp lệ mà **không** ghi đĩa/DB. Khi `!dry_run`: chạy ingest & `allocate_or_save_with_variants` **trước khi mở main DB transaction** (vì `allocate_or_save_with_variants` tự mở `BEGIN IMMEDIATE` trên pool, gọi lồng bên trong `tx` sẽ gây `SQLITE_BUSY` deadlock!), cập nhật `title`/`alt` qua `storage::media::update_metadata` nếu cần, trả về `media_map` + danh sách ID mới tạo; nếu bước DB transaction sau đó lỗi thì ghi nhận cảnh báo/dọn các media orphan chưa tham chiếu.
  - `storage/blueprint/forms.rs`:
    - Thêm helper `upsert_contact_form_in_conn` nhận `&mut SqliteConnection` trong `storage/contact.rs` để thực thi chung trong transaction duy nhất của `apply_blueprint` (hỗ trợ cả `CreateOnly` vs `Upsert`), trả map `form_slug -> form_id (i64)`.
    - Hàm resolve đệ quy placeholder trên `Value`:
      - `"$media:<key>"` → `Value::String(sha256_id)` trong `fields`, `builder_blocks`, `theme.options`.
      - `"$form:<slug>"` → `Value::String(id.to_string())` (khớp `core/contact-form` nhận chuỗi ID từ `options_source: "contact_forms"` / `parse_positive_i64_prop`) ở prop `form_id` của `core/contact-form`. Nếu placeholder không tồn tại → trả `BlueprintApplyError::Validation` chỉ rõ JSON path trước khi ghi DB!
  - `storage/blueprint/entries.rs`:
    - Upsert `entries` (sau khi resolve placeholders):
      - Gộp `entry.excerpt` (nếu có) vào `values_json["excerpt"]` và ghi cột `page_layout_key` nếu được chỉ định.
      - Nếu có `builder_blocks`: dùng `serialize_builder_document_to_blocks(&doc)` ghi thẳng vào `values_json["body"]` (cột mà `entry_lookup.rs#L255-L278` đọc khi render live!) + cập nhật `entry_builder_media_refs` qua `replace_entry_builder_refs` + đồng bộ `sync_entry_search_index_in_conn` (thay cho chỉ ghi `entry_builder_documents`).
      - Cho phép blueprint gán `entries[].terms`: tra cứu `term_id` theo `(taxonomy, locale, slug)`, bảo đảm `taxonomy` được bật trong `content_type_taxonomy_eligibility` cho `(content_type, taxonomy)`, và gọi `replace_term_ids` để gán idempotent (xóa term thừa nếu chạy lại `Upsert`).
- **Ranh giới Bảo mật & Vận hành CLI / HTTP / MCP:**
  - HTTP (`routes/operations/blueprint.rs`) trả `422 Unprocessable Entity` khi `media[].file` xuất hiện (`assets_root = None`).
  - MCP (`routes/mcp_http/tools_design.rs#L360-L396`) gọi `apply_blueprint(..., assets_root = None)` và gọi `SiteCacheEpoch::global().bump()` khi `!dry_run` thành công!
  - CLI (`cms/crates/opendash-server/src/cli.rs`):
    - Cập nhật `opendash blueprint apply <file.json> [--assets-dir <dir>]` và thêm `opendash seed <dir-or-file> [--assets-dir <dir>] [--dry-run] [--mode upsert|create_only] [--json]` (tự suy `blueprint.json` và `assets_dir` khi offline).
    - Ở chế độ offline (không truyền `--url`/`--token`), bắt buộc giữ `SiteCoordinator::acquire(&paths)` + kiểm tra `admit_mutation` trước khi ghi DB; ở chế độ remote (`--url`/`--token`), **từ chối rõ ràng** nếu người dùng truyền `--assets-dir` hoặc file JSON chứa `media[].file`.

---

## Alternatives Considered

| Phương án cân nhắc | Lý do chọn phương án trong Spec B | Lý do bác bỏ phương án thay thế |
| :--- | :--- | :--- |
| **Cho phép `core/row` tự thành `grid_12` ngay khi bất kỳ cột con nào có `span` (bất kể `row.props.columns` hay giá trị `span: 6`)** | Chỉ tự bật `grid_12` khi **cả** `row.props.layout_mode` và `row.props.columns` đều vắng mặt mà có cột con đặt `span`. | Trong `opendash-starter`, `header.html` và `footer.html` khai báo `"columns": 3` và mỗi cột mang `"span": 12`. Đổi bừa sang `grid_12` sẽ làm Header 3 cột xếp dọc 3 hàng! |
| **Gỡ bỏ hoàn toàn CSS `--od-sec-bg` khỏi `.od-section` bằng cách xóa khỏi mọi nơi** | Chuyển default `--od-sec-bg` xuống `@layer base { .od-section { background-color: var(--od-sec-bg, transparent); } }` trong `tailwind-public.css`, và chỉ phát inline `style` khi `bg_color`/`bg_image`/`min_height` thực sự được đặt. | Xóa hẳn rule tiêu thụ `--od-sec-bg` sẽ làm `.od-starter-header`/`.od-starter-footer` mất màu nền từ `style.css`; ngược lại giữ inline `style` luôn làm Tailwind class như `bg-soft-cream` bị thua specificity. |
| **Cho phép `entry.fields.<unknown>` dùng kiểu `Scalar` thường (thoát C-SEC như prop tĩnh)** | Dùng marker riêng (chỉ thoát HTML trong thân văn bản) + truyền `EffectiveContentSchema` thật từ DB vào `loop_declarative.rs` cho các CPT đã đăng ký. | Trong block template (`forbid_trusted_markup = false`), `Scalar` thông thường được phép đứng trong `style="..."` và qua `.classes`/`.css` — nếu `entry.fields.*` do Editor nhập lại dùng được trong `style="..."` sẽ tạo lỗ hổng CSS injection. |
| **Giữ `| default('<url>')` 1 đối số hoặc thêm filter mới `| count`** | Giữ chuẩn `| length` của MiniJinja và mở rộng `extract_safe_default_filter` nhận `| default("<url>"[, true])` (`| d(...)`) kèm `validate_theme_option_url`. | `field_hydrate` trả `""` cho URL rỗng; 1 đối số trong MiniJinja chỉ thay `None`/`Undefined` chứ không thay `""` (cần tham số thứ 2 `true`). Còn `| count` chưa tồn tại trong runtime/allowlist, dùng chung `| length` giữ nhỏ gọn bề mặt filter. |
| **Ghi `SiteBlueprintV1` `media[]` bằng đọc file trực tiếp qua HTTP API** | Chỉ nhận `media[].file` tại CLI offline (`opendash seed` / `blueprint apply --assets-dir`) sau kiểm tra traversal & symlink; chặn ngay tại HTTP (`422`) / MCP / remote CLI. | Cho phép `file` đường dẫn server qua HTTP/MCP sẽ biến bất kỳ admin/token nào có `design:write` thành lỗ hổng đọc file bất kỳ (LFI) trên máy chủ. |

---

## Non-Functional Requirements

- **Hiệu năng & Bộ nhớ (`Performance & Budgets`):**
  - Toàn bộ mở rộng loop `EntryView` đọc theo batch sẵn có (`hydrate_entry_views_projected_in_conn`), không phát sinh N+1 query SQLite trên mỗi thẻ card.
  - `BlockTemplateCache` keyed theo `(block_id, digest, cache_epoch, supports_children, theme_policy_digest)` giữ số template biên dịch tối đa `256` entry; mọi `FileTemplateNode`/JS limits giữ nguyên ngưỡng C-SEC hiện tại (`TEMPLATE_FUEL_LIMIT = 200_000`, `MAX_IMAGES_PER_REQUEST = 128`).
  - Media ingest trong `opendash seed` kiểm kích thước tệp `<= MAX_MEDIA_BYTES` trên metadata trước khi đọc buffer vào RAM.
- **Bảo mật & Toàn vẹn Dữ liệu (`Security, Risks & Trade-offs`):**

| Rủi ro / Đánh đổi | Biện pháp giảm thiểu |
| :--- | :--- |
| **`display: contents` trên `<picture>`** từng có bug lịch sử về focus/a11y ở trình duyệt rất cũ, hoặc theme đã tự CSS `.box picture { display: block; height: 100%; }` | Chỉ tự bật `class="contents"` khi `picture_class` rỗng **và** token class trên `<img>` (sau tách Tailwind variant prefix `:`) khớp chính xác `h-full` / `min-h-full` / `size-full` / `absolute` / `fixed` / `inset-0`; đồng thời hỗ trợ `picture_class` tường minh để override mọi lúc (cả non-WebP). |
| **Mở `entry.fields.*` cho declarative block trong `core/loop-item`** có thể vô tình rò `body`/raw `Richtext` hoặc mở CSS/URL injection từ Editor | `hydrate_entry_views_projected_in_conn` lọc `FieldRole::Editor` công khai; `loop_entry_value` loại `is_entry_content` và key trong `richtext_html`; `loop_declarative.rs` nạp `EffectiveContentSchema` thật cho CPT; mọi key chưa có schema chỉ cho phép làm `OpaqueScalar` thoát HTML ở body text (cấm vào `style`, URL, `\| safe`, `od_image`); không re-tag `MEDIA_PROVENANCE_KEY` bằng heuristic trong `theme_block_context.rs`. |
| **Mở `\| default(...)` trên `HrefUrl` / `MediaUrl`** nếu thiếu kiểm tham số có thể vượt typed URL / chèn CSS (`style`) | Hợp nhất qua 1 helper `extract_safe_default_filter` kiểm `args[0]` là literal thỏa `validate_theme_option_url` (hoặc `""` chỉ với `MediaUrl` ở `style`), `args[1]` tùy chọn là `bool`, từ chối mọi biến/kwarg/splat ở `default_media_ok`, `is_block_style_media_expr`, và theme/block URL checks; giữ phân loại `HrefUrl` / `MediaUrl` qua filter wrapper. |
| **`BlockTemplateCache` stale khi `theme.json` thay đổi `options` / CPT schema** | Thay `entry_fields_fingerprint()` bằng `ThemeUrlPolicy::canonical_digest()` (SHA-256 trên cả 8 trường policy), và khóa plugin block không nhận active `ThemeUrlPolicy`. |
| **Rollback Spec S02 khi đã lưu `FormField` mới với `#[serde(deny_unknown_fields)]`** | Nếu revert mã S02 sau khi DB `contact_forms` hoặc `contact_submissions.schema_snapshot_json` đã lưu `placeholder`/`default_value`/`col_span`, code cũ sẽ lỗi deserialize (`500`). Ghi nhận rõ ràng trước khi deploy/rollback S02 không kèm dọn dữ liệu mẫu thử. |
| **`media[].file` trong `SiteBlueprintV1` đọc file đĩa & deadlock SQLite transaction** | Tách ranh giới: HTTP (`422`), MCP, và remote CLI từ chối mọi `media[].file` ngay trước `dry_run`/DB; offline CLI qua `SiteCoordinator::acquire` + `admit_mutation` + kiểm từng segment `ensure_no_reparse_or_symlink` + `MAX_MEDIA_BYTES`; giải mã & lưu media trước `BEGIN IMMEDIATE` transaction chính để tránh deadlock `SQLITE_BUSY` với `allocate_or_save_with_variants`. |

---

## Detailed Implementation Plan

### Target Files to Create/Modify

1. **Responsive `<picture>` & Layout (`S01`):**
   - `cms/crates/opendash-core/src/media/render.rs` — thêm `picture_class` vào `ResponsivePictureInput`, hàm khớp modifier token `has_layout_fill_class`, bọc `<picture class="...">` kể cả non-WebP khi có `picture_class`.
   - `cms/crates/opendash-server/src/content_render/template_types.rs` — truyền `picture_class: ""` tại `HydratedMedia::as_picture_input`.
   - `cms/crates/opendash-server/src/page/media_render.rs` — truyền `picture_class: ""` tại `render_responsive_image_html_with_priority`.
   - `cms/crates/opendash-server/src/template_sec/image_nonces.rs` — thêm slot `6` (`picture_class`), consume arg trước null/non-image early return, thu thập `param_exprs` vào `OdImageCall`.
   - `cms/crates/opendash-server/src/template_sec/policy/block_stmt_walker.rs` — chạy `check_block_expr_restrictions` cho toàn bộ `call.param_exprs` trong `OdImageCall` (cùng kiểm tra `| length` / `| default` ở S04).
   - `cms/admin/src/tailwind-public.css`, `cms/admin/src/tailwind-public-safelist.txt`, `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` — thêm `@layer base { .od-section { background-color: var(--od-sec-bg, transparent); } }`, safelist `min-w-0`, rebuild CSS công khai.
   - `cms/crates/opendash-server/src/builtin_blocks/section/block.json` — thêm `bleed` boolean + `conditions` ẩn `content_width` khi `bleed == true`.
   - `cms/crates/opendash-server/src/builtin_blocks/row/block.json` — thêm `stack_below` (`md`|`lg`|`none`) và presets `grid_7_5`/`grid_5_7`/`grid_6_6`.
   - `cms/crates/opendash-server/src/page/blocks_layout_grid.rs` *(mới)* — `resolve_row_layout_mode`, `responsive_i64_cascade_flags`, `gap_classes_and_fallback_with_var`, tính class responsive theo `stack_below` (`md`|`lg`|`none`).
   - `cms/crates/opendash-server/src/page/blocks_layout.rs` — cập nhật `NativeParentInfo` (`stack_below`), `render_section` (`bleed` + inline style khớp 1-to-1 `scoped_css.rs`), `render_row` (nhận `active_children`), `render_column` (`stack_below` + `min-w-0` cuối danh sách).
   - `cms/crates/opendash-server/src/page/blocks_interactive.rs`, `cms/crates/opendash-server/src/page/node_renderer.rs`, `cms/crates/opendash-server/src/page/loop_engine.rs`, `cms/crates/opendash-server/src/page/mod.rs` — nối `resolve_row_layout_mode`, `active_children`, và `stack_below`.
2. **Contact Form Schema UX & Localization (`S02`):**
   - `cms/crates/opendash-core/src/contact.rs` — thêm `placeholder`, `default_value`, `col_span` vào `FormField` và quy tắc `validate_form_schema`.
   - `cms/crates/opendash-server/src/builtin_blocks/contact-form/block.json` — xóa `"default": "Send Message"` trên `submit_label`.
   - `cms/crates/opendash-server/src/content_render/l10n.rs`, `cms/l10n/opendash.pot`, `cms/l10n/vi.po` — thêm `contact_default_submit` (`"Send Message"` / `"Gửi tin nhắn"`) và khóa dịch Admin Contact UI mới.
   - `cms/crates/opendash-server/src/page/cache_types/cache.rs`, `cms/crates/opendash-server/src/page/blocks_runtime.rs` — dựng `.builder-contact-grid grid grid-cols-12 gap-4`, thuộc tính HTML5 an toàn cho 5 `FormKind`, nút gửi qua `CoreL10n`.
   - `cms/admin/src/api/contact.ts`, `cms/admin/src/features/contact/ContactPanel.tsx`, `cms/admin/src/features/contact/ContactFieldRowEditor.tsx` *(mới)* — UI chỉnh `placeholder`, `default_value`, `col_span` + dọn field không tương thích khi đổi `kind` + normalize chuỗi rỗng.
3. **Dynamic CPT Loops & `EntryView` Projection (`S03`):**
   - `cms/crates/opendash-server/src/builtin_blocks/list/block.json` — thêm `sort` options (`published_at_desc`, `menu_order_asc`, `title_asc`), `show_pagination`, `gap` (`--od-list-gap`).
   - `cms/crates/opendash-server/src/builtin_blocks/loop-item/block.json` — thêm `surface_style: "unstyled"`.
   - `cms/crates/opendash-server/src/storage/builder/context_and_lists/builderrendercontext.rs` — map đủ 5 mode `PublishedListSort`, ép `page = 1` khi `show_pagination == false` (và thêm trường `theme_url_policy` ở S04).
   - `cms/crates/opendash-server/src/page/blocks_runtime.rs`, `cms/crates/opendash-server/src/page/blocks_archive.rs`, `cms/crates/opendash-server/src/page/loop_engine.rs` — bật `show_pagination`, `--od-list-gap`, sửa `has_m` mobile columns, xử lý `surface_style == "unstyled"` sạch border/radius/gap/padding mặc định.
   - `cms/crates/opendash-server/src/page/theme_block_context.rs` — mở `slug`, `type_key`, `all_terms`, `terms`, `cover_url`, `fields` (lọc bỏ `is_entry_content` & keys trong `richtext_html`), giữ nguyên server `MEDIA_PROVENANCE_KEY`.
   - `cms/crates/opendash-server/src/template_sec/policy/types.rs`, `cms/crates/opendash-server/src/template_sec/policy/part_block_scopes.rs` — thêm `FieldTemplateNode::MediaUrl`, mở `slug`, `type_key`, `cover_url: MediaUrl`, `cover_media`, `all_terms`, `terms.<tax>`, và map `entry.fields` động từ `ThemeUrlPolicy`.
4. **C-SEC Block Policy Threading, Safe Filters & Static URL Default (`S04`):**
   - `cms/crates/opendash-server/src/template_sec/policy/types.rs` — bổ sung `ThemeUrlPolicy::canonical_digest(&self) -> String` (SHA-256 trên 8 trường).
   - `cms/crates/opendash-server/src/template_sec/policy/block_filter_checks.rs` *(mới)* — `extract_safe_default_filter`, `resolve_expr_field_node`, kiểm tra `| length` (`!args.is_empty()` & không `Richtext`) và `| first` / `| last`.
   - `cms/crates/opendash-server/src/template_sec/policy/block_url_scopes.rs`, `cms/crates/opendash-server/src/template_sec/policy/trusted_block_env.rs`, `cms/crates/opendash-server/src/template_sec/policy/theme_url_scopes.rs`, `cms/crates/opendash-server/src/template_sec/policy/mod.rs`, `cms/crates/opendash-server/src/template_sec/mod.rs` — nhận `Option<&ThemeUrlPolicy>`, không trộn `schema.fields` vào `options_tree`, `theme_options.<unknown>` fail-closed, `OpaqueScalar` cho `entry.fields` chưa biết, áp `extract_safe_default_filter` đồng nhất.
   - `cms/crates/opendash-server/src/page/cache_types/types.rs`, `cms/crates/opendash-server/src/page/render.rs`, `cms/crates/opendash-server/src/page/node_renderer.rs`, `cms/crates/opendash-server/src/page/loop_declarative.rs`, `cms/crates/opendash-server/src/storage/overrides/theme_policy.rs` — nối `ThemeUrlPolicy` (+ DB `EffectiveContentSchema` của CPT trong `loop_declarative`) cho `ResourceOwner::Theme` block và khóa cache `theme_policy_digest`.
   - `cms/crates/opendash-server/src/theme/types.rs`, `cms/crates/opendash-server/src/theme/package.rs`, `cms/crates/opendash-server/src/routes/themes/file_editor_validation.rs`, `cms/crates/opendash-server/src/dev_mode/types.rs`, `cms/crates/opendash-server/src/storage/package_installations/lifecycle.rs`, `cms/crates/opendash-server/src/storage/theme/read/activate_revision.rs` — dựng `url_policy` trước khi validate `collect_package_blocks*` và truyền `Some(&url_policy)`.
5. **Blueprint Seed (`SiteBlueprintV1` + `opendash seed`), Tests & Chrome E2E (`S05`):**
   - `cms/crates/opendash-core/src/blueprint/mod.rs`, `cms/crates/opendash-core/src/schemas.rs` — mở rộng schema & validation `media[]`, `contact_forms[]`, `entries[].{excerpt,page_layout_key,terms}`.
   - `cms/crates/opendash-server/src/storage/contact.rs` — thêm `upsert_contact_form_in_conn` nhận `&mut SqliteConnection`.
   - `cms/crates/opendash-server/src/storage/blueprint/mod.rs`, `cms/crates/opendash-server/src/storage/blueprint/media.rs` *(mới)*, `cms/crates/opendash-server/src/storage/blueprint/forms.rs` *(mới)*, `cms/crates/opendash-server/src/storage/blueprint/entries.rs` *(mới)* — tách module `<= 300` LOC, chặn LFI/symlink/traversal, giải mã `"$media:<key>"` & `"$form:<slug>"`, ingest media trước `BEGIN IMMEDIATE`, lưu `builder_blocks` vào `values_json["body"]` + refs + FTS index + `entry_terms` + `content_type_taxonomy_eligibility`.
   - `cms/crates/opendash-server/src/routes/operations/blueprint.rs`, `cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs`, `cms/crates/opendash-server/src/cli.rs`, `cms/crates/opendash-server/src/cli_dev.rs` — chặn `assets_root = None`, bump `SiteCacheEpoch` ở MCP, thêm `opendash seed` + `--assets-dir` với `SiteCoordinator::acquire` / `admit_mutation` và chặn remote CLI `--assets-dir`.
   - Tests & E2E: `cms/crates/opendash-server/src/page/tests/m6_s05_tests/suite_03.rs`, `cms/crates/opendash-server/src/template_sec/tests/spec1_s01_tests.rs`, `cms/crates/opendash-server/src/template_sec/tests/s02_trusted_engine_tests.rs`, `cms/crates/opendash-server/tests/builder/studio_template_blocks.rs`, `cms/crates/opendash-server/tests/ops/blueprint_apply.rs`, `cms/scripts/builder_ergonomics_e2e.py` *(mới)*.

---

### Slice S01 — `od_image()` `<picture>` Class & Layout Primitives (`core/section`, `core/row`, `core/column`)

- **Dependencies:** None
- **File Ownership:**
  - `cms/crates/opendash-core/src/media/render.rs`
  - `cms/crates/opendash-server/src/content_render/template_types.rs`
  - `cms/crates/opendash-server/src/page/media_render.rs`
  - `cms/crates/opendash-server/src/template_sec/image_nonces.rs`
  - `cms/admin/src/tailwind-public.css`
  - `cms/admin/src/tailwind-public-safelist.txt`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css`
  - `cms/crates/opendash-server/src/builtin_blocks/section/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/row/block.json`
  - `cms/crates/opendash-server/src/page/blocks_layout.rs`
  - `cms/crates/opendash-server/src/page/blocks_layout_grid.rs`
  - `cms/crates/opendash-server/src/page/blocks_interactive.rs`
  - `cms/crates/opendash-server/src/page/node_renderer.rs`
  - `cms/crates/opendash-server/src/page/loop_engine.rs`
  - `cms/crates/opendash-server/src/page/mod.rs`
- **Acceptance Criteria:**
  - `ResponsivePictureInput` hỗ trợ `picture_class` (validated qua `valid_icon_class_attr`), `od_image()` hỗ trợ đối số thứ 7 / kwarg `"picture_class"` (consume kể cả nhánh null/non-image), và tự xuất `class="contents"` khi `picture_class` rỗng và class gốc (sau tách modifier `:`) có `h-full`/`min-h-full`/`size-full`/`absolute`/`fixed`/`inset-0`, hoặc bọc `<picture class="...">` cả non-WebP khi có `picture_class`.
  - `core/section` hỗ trợ `bleed: true` (`od-section-bleed`, `max-w-none`, ẩn `content_width`), thêm `@layer base { .od-section { background-color: var(--od-sec-bg, transparent); } }` bảo toàn starter theme, và đồng bộ phát inline style 1-to-1 với `scoped_css.rs`.
  - `core/row` tự kích `grid_12` chỉ khi cả `layout_mode` lẫn `columns` đều vắng mặt trong `node.props` mà có cột con đặt `span` (giữ `opendash-starter` `columns: 3` + `span: 12` là `equal`); sửa `has_m` giữ `grid-cols-1` trên mobile; truyền `stack_below` (`md`|`lg`|`none`) tới cả `reverse_mobile`, `render_row` và `render_column`; `core/column` thêm `min-w-0` vào cuối class.
  - Mọi file `.rs` `<= 600` LOC; test trong `opendash-core::media::render` và `opendash-server::page` / `image_nonces` xanh.
- **Rollback:** Revert commit của Slice S01; không thay đổi DB hay format document.

### Slice S02 — Contact Form Schema (`placeholder`, `default_value`, `col_span`), SSR Grid & Localization

- **Dependencies:** Slice S01 *(chia sẻ lưới Tailwind builder & safelist)*
- **File Ownership:**
  - `cms/crates/opendash-core/src/contact.rs`
  - `cms/crates/opendash-server/src/builtin_blocks/contact-form/block.json`
  - `cms/crates/opendash-server/src/content_render/l10n.rs`
  - `cms/crates/opendash-server/src/page/cache_types/cache.rs`
  - `cms/crates/opendash-server/src/page/blocks_runtime.rs`
  - `cms/admin/src/api/contact.ts`
  - `cms/admin/src/features/contact/ContactPanel.tsx`
  - `cms/admin/src/features/contact/ContactFieldRowEditor.tsx`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
- **Acceptance Criteria:**
  - `FormField` chấp nhận & validate chặt `placeholder` (cấm ở `Checkbox`, cấm rỗng/whitespace-only), `default_value` (theo từng `FormKind`, cấm rỗng/whitespace-only), `col_span` (`1..=12`), vẫn giữ `#[serde(deny_unknown_fields)]` và tương thích ngược 100% form JSON cũ.
  - Xóa `"default": "Send Message"` trong `contact-form/block.json` để `CoreL10n::contact_default_submit` hoạt động thực tế; `render_contact_form_html` render lưới `.builder-contact-grid grid grid-cols-12 gap-4`, class `min-w-0 col-span-12 [md:col-span-{n}]`, HTML5 `<select required>` placeholder option có `disabled`, và thoát HTML mọi thuộc tính.
  - Admin UI chỉnh được `placeholder`, `default_value`, `col_span` (kèm giữ giá trị custom `1..=12` và dọn khi đổi `kind`); không còn chuỗi hardcoded; `check-i18n.mjs --strict` pass.
- **Rollback:** Revert commit của Slice S02 **chỉ trước khi dữ liệu production lưu các trường mới** (`placeholder`/`default_value`/`col_span`): do `FormField` dùng `#[serde(deny_unknown_fields)]`, nếu đã lưu form hoặc snapshot có 3 trường này thì phải dọn/nâng schema song song trước khi hạ code xuống bản cũ.

### Slice S03 — Page Builder Dynamic CPT Queries (`core/list`, `core/loop-item` & Public `EntryView` Loop Projection)

- **Dependencies:** Slice S01
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/list/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/loop-item/block.json`
  - `cms/crates/opendash-server/src/storage/builder/context_and_lists/builderrendercontext.rs`
  - `cms/crates/opendash-server/src/page/blocks_runtime.rs`
  - `cms/crates/opendash-server/src/page/blocks_archive.rs`
  - `cms/crates/opendash-server/src/page/loop_engine.rs`
  - `cms/crates/opendash-server/src/page/theme_block_context.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/types.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/part_block_scopes.rs`
- **Acceptance Criteria:**
  - `core/list` hỗ trợ `sort` (`id_desc`, `id_asc`, `published_at_desc`, `menu_order_asc`, `title_asc`), `show_pagination` (ép `page = 1` khi `false`), responsive `gap` dùng CSS var `--od-list-gap`, và sửa `has_m` mobile columns (`grid-cols-1`).
  - `core/loop-item` hỗ trợ `surface_style: "unstyled"` không sinh border/bg/shadow/`rounded-lg`/`gap-3`/padding `16px` mặc định.
  - `theme_block_context.rs::loop_entry_value` và `part_block_scopes.rs` mở `slug`, `type_key`, `cover_url` (`FieldTemplateNode::MediaUrl`), `cover_media`, `all_terms` (flat repeater), `terms.<tax>` (`TrustedLink`), và `fields.*` đã lọc `is_entry_content` & `richtext_html` (kèm `MEDIA_PROVENANCE_KEY` từ DB hydrator, không heuristic re-tag).
- **Rollback:** Revert commit của Slice S03.

### Slice S04 — C-SEC Block Policy Threading, Safe Collection Filters & Static Safe URL `| default`

- **Dependencies:** Slice S01, Slice S03 *(dùng chung `part_block_scopes.rs`, `types.rs`, `builderrendercontext.rs`, `node_renderer.rs`)*
- **File Ownership:**
  - `cms/crates/opendash-server/src/template_sec/policy/mod.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/types.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/block_filter_checks.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/block_url_scopes.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/block_stmt_walker.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/trusted_block_env.rs`
  - `cms/crates/opendash-server/src/template_sec/policy/theme_url_scopes.rs`
  - `cms/crates/opendash-server/src/template_sec/mod.rs`
  - `cms/crates/opendash-server/src/theme/types.rs`
  - `cms/crates/opendash-server/src/theme/package.rs`
  - `cms/crates/opendash-server/src/routes/themes/file_editor_validation.rs`
  - `cms/crates/opendash-server/src/dev_mode/types.rs`
  - `cms/crates/opendash-server/src/storage/package_installations/lifecycle.rs`
  - `cms/crates/opendash-server/src/storage/theme/read/activate_revision.rs`
  - `cms/crates/opendash-server/src/storage/overrides/theme_policy.rs`
  - `cms/crates/opendash-server/src/storage/builder/context_and_lists/builderrendercontext.rs`
  - `cms/crates/opendash-server/src/page/cache_types/types.rs`
  - `cms/crates/opendash-server/src/page/render.rs`
  - `cms/crates/opendash-server/src/page/node_renderer.rs`
  - `cms/crates/opendash-server/src/page/loop_declarative.rs`
- **Acceptance Criteria:**
  - Toàn bộ caller validate/render block thuộc theme (CLI, Code Editor, dev-mode, package install/activate, `BlockTemplateCache`) build xong `ThemeUrlPolicy` trước và truyền `Some(&policy)` (kèm `EffectiveContentSchema` của CPT trong `loop_declarative`); plugin block luôn nhận `None`.
  - `BlockTemplateCache` khóa theo `ThemeUrlPolicy::canonical_digest()` (SHA-256 trên cả 8 trường policy), tách biệt `options_tree` khỏi block `schema.fields`, `theme_options.<unknown>` fail-closed, và `entry.fields.<unknown>` là `OpaqueScalar` bị chặn tại `style`/URL/`| safe`/`od_image`.
  - `| length` (`!Richtext`, `args.is_empty()`), `| first`/`| last` bảo toàn typed node (`resolve_expr_field_node`), và `extract_safe_default_filter` (`| default` / `| d` với 1–2 positional args literal `validate_theme_option_url` + optional `bool`) hoạt động đồng bộ ở `block_url_scopes`, `trusted_block_env`, và `theme_url_scopes`.
  - Mọi file trong `template_sec/policy/` giữ nghiêm `<= 590` LOC (`block_url_scopes.rs` và `block_stmt_walker.rs` không vượt `600`).
- **Rollback:** Revert commit của Slice S04.

### Slice S05 — Theme Demo Seed (`SiteBlueprintV1`, CLI `opendash seed`), Regression Tests & Chrome E2E

- **Dependencies:** Slice S01, Slice S02, Slice S03, Slice S04
- **File Ownership:**
  - `cms/crates/opendash-core/src/blueprint/mod.rs`
  - `cms/crates/opendash-core/src/schemas.rs`
  - `cms/crates/opendash-server/src/storage/contact.rs`
  - `cms/crates/opendash-server/src/storage/blueprint/mod.rs`
  - `cms/crates/opendash-server/src/storage/blueprint/media.rs`
  - `cms/crates/opendash-server/src/storage/blueprint/forms.rs`
  - `cms/crates/opendash-server/src/storage/blueprint/entries.rs`
  - `cms/crates/opendash-server/src/routes/operations/blueprint.rs`
  - `cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs`
  - `cms/crates/opendash-server/src/cli.rs`
  - `cms/crates/opendash-server/src/cli_dev.rs`
  - `cms/crates/opendash-server/src/page/tests/m6_s05_tests/suite_03.rs`
  - `cms/crates/opendash-server/src/template_sec/tests/spec1_s01_tests.rs`
  - `cms/crates/opendash-server/src/template_sec/tests/s02_trusted_engine_tests.rs`
  - `cms/crates/opendash-server/tests/builder/studio_template_blocks.rs`
  - `cms/crates/opendash-server/tests/ops/blueprint_apply.rs`
  - `cms/scripts/builder_ergonomics_e2e.py`
- **Acceptance Criteria:**
  - `SiteBlueprintV1` hỗ trợ `media[]`, `contact_forms[]`, `entries[].{excerpt,page_layout_key,terms}`, giải mã `"$media:<key>"` & `"$form:<slug>"` idempotent (chống duplicate trên rerun, ghi `builder_blocks` vào `values_json["body"]` + `replace_entry_builder_refs` + FTS index + `content_type_taxonomy_eligibility`), kiểm `valid_folder_slug` & giấu host path.
  - HTTP `/api/admin/blueprint/apply` trả `422` khi có `media[].file`; MCP `blueprint_apply` từ chối `media[].file` và bump `SiteCacheEpoch`; CLI `opendash seed <dir-or-file>` & `opendash blueprint apply --assets-dir` giữ `SiteCoordinator::acquire` + `admit_mutation`, kiểm symlink/traversal + `MAX_MEDIA_BYTES`, chạy ingest trước `BEGIN IMMEDIATE`, và từ chối `--assets-dir`/`media[].file` ở chế độ remote.
  - Regression unit/integration tests + Chrome Playwright E2E (`cms/scripts/builder_ergonomics_e2e.py`) kiểm chứng `<picture>` `h-full`, `core/section bleed`, `core/row span` mobile `390px` `0` tràn ngang, `core/contact-form` 2 cột + l10n, Page `Home` `core/list` CPT loop custom block, và `opendash seed` pass 100%.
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
     - *Kiểm tra bảo mật bắt buộc:* từ chối `| default("javascript:alert(1)")` trên `href`, từ chối `{{ entry.cover_url | default(editor_prop) }}` trong `style="..."`, từ chối `| safe` & `entry.fields.*` chưa khai báo trong `style`/URL/`od_image`, từ chối private/draft/`body` trong `core/list` loop, và từ chối `media[].file` (`422` HTTP / lỗi MCP / remote CLI).
  4. Chrome Playwright E2E (`cms/scripts/builder_ergonomics_e2e.py`): kiểm chứng giao diện thật tại `1440×900` và `390×844` (không tràn ngang, `<picture>` lấp đầy khung, header `opendash-starter` giữ nền/3 cột, form 2 cột, CPT loop card trên trang chủ, `opendash seed`).
  5. Kiểm tra drift (`/egm-drift-report`) trước khi mở 1 Feature PR duy nhất ở Bước 6.
- **Tầng 2 (theo đợt release sau khi gom nhiều tính năng):** `python3 cms/scripts/run-tests.py --group all --release`.
