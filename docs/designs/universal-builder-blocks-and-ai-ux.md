# Nâng cấp Toàn diện Core Builder Blocks (Token-First, Đa năng cho mọi Website) & Tối ưu Trải nghiệm AI Agent

- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner confirmed "kéo code mới về và chạy lại codegraph. Sau đó triển khai bước tiếp theo" / "tiếp tục đi" in chat on 2026-12-05 after Step 3 review of commit 09db7a714 (rebased onto 90c5808c3 at b287a6b16).
- **Scope:** Core Builder Blocks (`49 → 54`), Design Token CSS Bridge, `core/list` Manual Mode & Presets, MCP Compact Digest & Schema V1 Parity
- **Author:** Orion / Elephant
- **Created:** 2026-12-05
- **Baseline:** `90c5808c3`
- **Goldfish Review:** Round 1 (`egm-design`, `egm-codebase-details`, `egm-structural` · 2026-12-05 · `0` unresolved Blocker/Major · see [goldfish_review_report.md](reviews/universal-builder-blocks-and-ai-ux/goldfish_review_report.md))
- **Related Specs & ADRs:** [Spec B — Theme Builder Ergonomics & Seed](theme-builder-ergonomics-and-seed.md), [Spec A3 — Studio Interactive & Starter Blocks](studio-interactive-and-starter-blocks.md), [Package 1 — Open Theme, Content & Query Freedom](open-theme-content-and-query-freedom.md), [Agent API v1 & MCP v2](agent-api-v1-and-mcp-v2.md), [Unified Field Schema](../contracts/UNIFIED_FIELD_SCHEMA.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)
- **Migrations:** `0` (zero SQL schema changes; zero new `sqlite_schema` objects)
- **New Dependencies:** `0` (zero new Rust crates or npm packages)
- **Feature Branch:** `feat/universal-builder-blocks-and-ai-ux`

---

## Overview

OpenDash hiện có **49 `core/*` blocks** chạy trên kiến trúc **Unified Recursive AST V1 (`BuilderDocument`)** và hệ kiểu trường **Unified Field Schema V1**, nhưng qua kiểm tra thực tế trên `opendash-starter` (26 custom blocks) và `opendashcms-theme` (12 custom blocks), phần lớn theme vẫn phải bọc rỗng `core/section → core/row → core/column` rồi tạo hàng loạt custom block thay cho các thành phần phổ thông.

Đặc tả này triển khai **trọn gói 5 nhóm nâng cấp đồng bộ** (`S01`–`S05`, `0` SQL migration, `0` dependency mới) để biến bộ `core/*` blocks (`49 → 54` blocks) thành nền tảng **Token-First, đa năng cho ~90% mẫu website** (SaaS, Doanh nghiệp, E-commerce/Landing, Blog/Tin tức, Portfolio, Docs) mà vẫn giữ schema gọn và thân thiện tuyệt đối với AI Agent qua MCP:

1. **Cầu nối Design Tokens & Layout/Surface Primitives (`S01`):** Nối biến `design_tokens` (`--od-color-*`, `--od-font-*`, `--od-radius-*`) từ `theme.json` thẳng vào `--od-token-*` trong `tailwind-public.css` (đồng nhất cascade giữa static CSS, runtime JS, `opendash-starter/assets/style.css`, và preview/archive/404 override); mở rộng `core/section` (`narrow`, `surface`, `spacing_y`, `border`, header `sticky`), `core/column` & `core/stack` (`surface`, `radius`, `max_width`, `center_box`) và gỡ màu cứng của `core/divider`.
2. **Content, Typography, Action & Chrome theo Token (`S02`):** Xóa màu sáng hardcode khỏi `core/card` và `core/banner` (bảo toàn tương thích `min_height` desktop/tablet/mobile và overlay bảo vệ trên `bg_image`), nâng cấp `core/heading` (`5xl`/`6xl`/`display` fluid, `weight`, `max_width`), `core/text` (`tone: default | muted | lead`), `core/button` (`variant: link | contrast`, `size: xs | xl`, `radius: theme | full`, và liên kết Theme Option an toàn qua `link_source: "option"`), `core/banner` (`content_layout: stacked | split`, `tone`, `text_scheme: "auto"`), `core/site-brand` (`logo_inverse` hydrate đầy đủ cả file-part fallback, `badge_text`) và `core/menu` (`mobile_trigger: icon_only`, `item_style: pills`).
3. **Bộ Block Nguyên tử & Marketing Chuẩn `core/*` (`S03`):** Bổ sung `core/badge` (dùng được cả trong `core/loop-item` và `patterns/*.json`) và chuẩn hóa 4 block marketing phổ biến (`core/stats`, `core/testimonial`, `core/logo-strip`, `core/feature-list`) lên namespace `core/*` với 100% lớp màu theo token, `od_icon()`/`od_image()` chuẩn C-SEC, và mặc định tiếng Anh chuẩn (giữ nguyên các block `opendash-starter/*` hiện có để tương thích ngược).
4. **`core/list` Ghim tay & Lưới rộng (`S04`):** Hỗ trợ `query_mode: "manual"` chọn trực tiếp danh sách bài viết/CPT (`entry_ids` via `entry_ref` `target_types: ["*"]`) qua 1 truy vấn SQL batch Zero-N+1 nhận biết đa ngôn ngữ & mixed-CPT schema (`state.content_schemas`), mở rộng `columns` lên `1..=6` cho `core/list` và `core/archive-loop` (cô lập `core/entry-related` giữ `1..=4`), và bổ sung 3 `presets` dựng sẵn cây `core/loop-item` chuẩn.
5. **Tối ưu AI Agent, Schema Parity, L10n & Portable Theme Kit (`S05`):** Thu gọn mặc định MCP `list_blocks` thành **Compact Block Digest** (`>= 70%` ít token hơn), bổ sung `get_block_schema` (`block_ids <= 20`) + resource `opendash://blocks/digest` đồng bộ HTTP `/mcp` và stdio MCP, đồng bộ `schema_json_for_kind("block")` với `BlockSchema` V1, thêm `schema_json_for_kind("builder")`, nâng cấp `build_outline` tóm tắt được CTA/List/Menu/Form, và cập nhật đồng bộ `cms/l10n/`, `.agents/skills/`, `cms/packages/opendash-theme-kit/`.

---

## The Problem

Qua kiểm chứng mã nguồn trên `f20f0cb02`, có **6 điểm nghẽn thực tế** khiến các block lõi khó dùng rộng rãi cho mọi phong cách website và tốn kém ngữ cảnh với AI Agent:

| Vướng mắc thực tế | Vị trí mã nguồn tại `f20f0cb02` | Nguyên nhân gốc rễ |
| :--- | :--- | :--- |
| **`design_tokens` trong `theme.json` chưa điều khiển thống nhất màu/radius của `bg-od-*`, `ALLOWED_COLOR_TOKENS` và Preview/Archive/404** | `cms/crates/opendash-core/src/theme/design_tokens.rs#L108-L129`, `cms/admin/src/tailwind-public.css#L4-L35`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/assets/style.css#L2`, `cms/admin/src/public-tailwind-runtime/index.ts#L80-L89`, `cms/crates/opendash-core/src/field_schema/spec/limits.rs#L57-L64`, `cms/crates/opendash-server/src/storage/overrides/studio_preview.rs#L348-L359` | `ThemeDesignTokens::to_css_variables()` phát `--od-color-*`, trong khi `tailwind-public.css` và `opendash-starter/assets/style.css#L2` gán cứng hex; `runtime` `<style>` chèn cuối `<head>` đảo thứ tự cascade; `preview_enqueued_styles`/Archive/404 thiếu `apply_design_tokens_override`; `ALLOWED_COLOR_TOKENS` dùng `--od-token-primary` (thiếu `-color-`). |
| **`core/card`, `core/banner`, `core/divider` gán cứng màu sáng/tối vật lý, lệch tông trên theme Dark/Warm** | `cms/crates/opendash-server/src/builtin_blocks/card/{block.json#L141-L146,render.html#L3-L6}`, `banner/{block.json#L53-L103,render.html#L3-L7}`, `divider/block.json#L74-L79`, `cms/crates/opendash-server/src/page/blocks_leaf.rs#L500` | `card` đặt mặc định `#ffffff` và `bg-slate-50`/`bg-blue-50`; `banner` đặt `#0f172a` và khóa 1 cột dọc `max-w-4xl`; `divider` đặt `#e4e4e7` làm mặc định cứng; `.od-prose h1..h4` ép `--od-token-color-text` làm chìm chữ trên nền tối. |
| **Thiếu các option ngữ nghĩa 80/20 trên `section`, `column`, `stack`, `heading`, `text`, `button`, `site-brand`, `menu`** | `cms/crates/opendash-server/src/page/{blocks_layout.rs#L138-L451,blocks_leaf.rs#L55-L478,blocks_chrome.rs#L66-L425}`, `cms/crates/opendash-server/src/builtin_blocks/{section,column,stack,heading,text,button,site-brand,menu}/block.json` | Thiếu `narrow`/`surface`/`spacing_y`/`border`/`sticky` trên `section`; thiếu `surface` Bento trên `column`/`stack`; `heading` khóa `font-bold` & tối đa `4xl`; `text` thiếu `tone`; `button` thiếu `link`/`contrast`/Theme Option link; `menu` chưa gọn mobile `icon_only`; `site-brand` thiếu logo đảo màu & badge. |
| **Thiếu `core/badge` và 4 block Marketing bị khóa trong namespace `opendash-starter/*`** | `cms/crates/opendash-server/src/builtin_themes/opendash-starter/blocks/{stats-bar,testimonial,logo-strip,feature-list}/{block.json,render.html}`, `cms/crates/opendash-server/src/storage/page/types.rs#L36-L197` | Theme khác không dùng được 4 block marketing của `opendash-starter`, khi đổi theme dễ lỗi phụ thuộc; `opendash-starter/*` còn mang chuỗi mặc định tiếng Việt và class sáng cố định (`bg-blue-50`, `bg-slate-100`). |
| **`core/list` chưa hỗ trợ ghim bài chọn tay (`manual`), giới hạn tối đa 4 cột và chưa có `presets`** | `cms/crates/opendash-server/src/builtin_blocks/list/block.json#L17-L190`, `cms/crates/opendash-server/src/storage/builder/context_and_lists/builderrendercontext.rs#L152-L320`, `cms/crates/opendash-server/src/page/{blocks_runtime.rs#L93-L96,blocks_archive.rs#L21-L45,loop_declarative.rs#L43-L45}` | `core/list` chỉ truy vấn động theo 1 `type_key`, khóa `1..=4` cột, chưa có preset tự sinh `core/loop-item`; ngoài ra `loop_declarative.rs` chưa lọc `entry_schema` theo `entry.type_key` cho trường hợp mixed CPT. |
| **MCP `list_blocks` ngốn hàng chục nghìn token, stdio/HTTP `resources` lệch nhau, `schemas.rs` bị drift V1, `build_outline` thiếu tóm tắt cấu trúc** | `cms/crates/opendash-server/src/routes/mcp_http/dispatch.rs#L38-L85,#L146,#L272-L284`, `cms/crates/opendash-server/src/mcp/{tools.rs#L20-L144,resources.rs#L4-L58}`, `cms/crates/opendash-core/src/schemas.rs#L39-L54,#L242-L272`, `cms/crates/opendash-core/src/builder/agent_ops.rs#L19-L33` | `list_blocks` xả toàn bộ `FieldSpec[]` của ~50+ block; `schema_json_for_kind("block")` còn dùng `block_id`/`template` cũ; thiếu `builder` schema & resource listing trên both HTTP và stdio MCP; `extract_node_summary` chỉ đọc 6 khóa string phẳng. |

---

## Goals

1. **Hệ thống `core/*` Token-First thích ứng tự động mọi bảng màu & kiểu dáng Theme:**
   - Khai báo `design_tokens` (`colors`, `fonts`, `radii`) trong `theme.json` tự động định hình toàn bộ khối `core/*` (`bg-od-*`, `text-od-*`, `border-od-*`, `bg-od-contrast`, `text-od-contrast-text`, `--od-token-color-primary-text`, `.rounded-od-card`, `.rounded-od-btn`) ở cả trang công khai, Studio Preview, Entry Preview, Archive và 404.
   - Không còn block lõi nào gán cứng `#ffffff`, `#0f172a`, `#e4e4e7` hoặc màu nền Tailwind sáng cố định mặc định.
2. **Đáp ứng hầu hết bố cục website phổ biến với ít tầng lồng nhất:**
   - `section` hỗ trợ đầy đủ `narrow` / `boxed` / `wide` / `full`, xen kẽ `surface`, nhịp dọc `spacing_y`, viền phân tách `border`, và `sticky` cho header.
   - `column` và `stack` hỗ trợ trực tiếp Bento `surface`; `heading` mở lên `display` fluid với `weight` & `max_width`; `button` hỗ trợ `link`/`contrast`/pill/Theme Option link; `banner` hỗ trợ 2 chế độ `stacked` & `split`.
   - Bổ sung `core/badge`, `core/stats`, `core/testimonial`, `core/logo-strip`, `core/feature-list` và nâng cấp `core/list` (`manual` curated `entry_ids`, `1..=6` cột, 3 `presets`).
3. **Cân bằng hoàn hảo cho AI Agent & Con người:**
   - Giữ lớp prop cấp 1 ngắn gọn theo ngữ nghĩa (`surface`, `tone`, `spacing_y`, `radius: "theme"`), tinh chỉnh chi tiết tách vào `accordion` hoặc trường tùy chọn (đã có `strip_default_props`).
   - MCP HTTP và stdio đồng nhất: `list_blocks` mặc định trả **Compact Digest** đã cache, kèm `get_block_schema`, `opendash://schemas/block` chuẩn V1, `opendash://schemas/builder`, `opendash://blocks/digest`, và `get_page_outline` giàu ngữ nghĩa.
4. **Không phá vỡ dữ liệu & tương thích ngược hoàn toàn:**
   - `0` SQL migration, `0` dependency mới; mọi giá trị mặc định mới bảo toàn cách hiển thị của `opendash-starter`, `opendashcms-theme` và các test hiện hữu (`m6_s05_tests`, `studio_template_blocks`, `metadata_benchmark_tests`, `builder_ergonomics_e2e`).

---

## Non-Goals

- **Không sao chép hệ option đồ sộ kiểu Elementor (50–80 trường/block, CSS tùy biến từng breakpoint cho mọi thuộc tính):** Gây phình JSON, vỡ hệ design system của theme và làm AI Agent sinh giao diện rời rạc.
- **Không xóa hoặc đổi ID các block của `opendash-starter/*` (`opendash-starter/stats-bar`, `testimonial`, `logo-strip`, `feature-list`, `icon-box`):** Các website hoặc test đã lưu AST chứa `opendash-starter/*` tiếp tục hoạt động nguyên vẹn.
- **Không cho `core/list` hoặc `core/contact-form` vào `patterns/*.json` (`ThemePattern`):** Giữ nguyên quy tắc 22 block phụ thuộc ngữ cảnh của `BuilderContextTarget::ThemePattern`.
- **Không thay đổi `sqlite_schema` hay thêm dependency Rust/npm:** Mọi mở rộng thuần code Rust, template MiniJinja, JSON schema và static CSS/JS đã build sẵn.

---

## Open Questions

Không có câu hỏi mở — toàn bộ phạm vi trọn gói (`S01`–`S05`), hợp đồng token, tương thích test và ranh giới C-SEC đã được xác minh trực tiếp trên `f20f0cb02` và rà soát qua Goldfish Round 1.

---

## Critical User Journeys (CUJs)

### CUJ 1: Đổi Theme Tối / Ấm mà không phải viết lại Custom Blocks
- **Given:** Theme mới khai báo `design_tokens` nền tối (`colors.surface: "#111827"`, `colors.surface_alt: "#1f2937"`, `colors.text: "#f9fafb"`, `colors.primary: "#38bdf8"`, `colors.contrast: "#f8fafc"`, `colors.contrast_text: "#0f172a"`, `radii.card: "1rem"`), dùng toàn bộ `core/section`, `core/card`, `core/heading` (`size: "display"`, `weight: "semibold"`), `core/text` (`tone: "muted"`), `core/button` (`variant: "contrast"`), `core/divider`, `core/banner` (`content_layout: "split"`, `tone: "surface_alt"`).
- **When:** Render trang công khai, trang Archive/404 và mở Studio Mode 1 / Entry Mode 2 Preview (kể cả khi dùng `_design_tokens_override` từ Theme Settings hoặc `tailwind: "runtime"`).
- **Then:** Tất cả block tự động ăn màu nền `body`, chữ `.od-prose`, viền và bo góc từ `design_tokens` qua `--od-token-*` mà không xuất hiện mảng trắng `#ffffff` hay chữ đen chìm; CSS inline trên `card`/`banner` chỉ phát khi người dùng chủ động chọn màu ghi đè.

### CUJ 2: Dựng Landing Page SaaS / Doanh nghiệp bằng 100% Core Blocks & Header gọn Mobile
- **Given:** Trang chủ ghép bằng `core/section` (`spacing_y: "lg"`, `surface: "alt"`, `border: "both"`), `core/stack` (`max_width: "lg"`, `center_box: true`), `core/badge` (`variant: "eyebrow"`), `core/stats`, `core/feature-list`, `core/logo-strip`, `core/testimonial`, và `template-part/header.html` dùng `core/site-brand` (`logo_inverse`, `badge_text: "v2.0"`) + `core/menu` (`mobile_trigger: "icon_only"`, `item_style: "pills"`) + `core/button` (`link_source: "option"`, `option_key: "social_linkedin"`, `option_label: "Book Demo"`).
- **When:** Render ở `1440×900`, `1024×768`, `390×844` và `320px`.
- **Then:** Header mobile hiển thị gọn không tràn ngang; `core/button` lấy đúng URL an toàn từ Theme Options / Site Options đã công khai (`Url`/`Link`/`EntryRef`); `core/stats`/`feature-list`/`logo-strip`/`testimonial` render sạch với `0` custom CSS/JS; kiểm tra `0` lỗi C-SEC và `0` horizontal overflow.

### CUJ 3: Ghim tay Bài viết / Dự án tiêu biểu (`core/list` Manual) trên Trang chủ đa ngôn ngữ
- **Given:** Người dùng chèn `core/list` từ preset `cards_3col` (`query_mode: "manual"`, `entry_ids: [12, 5, 9]`, `columns: 3`) chứa `core/loop-item` → `core/entry-featured-image` + `core/badge` + `core/entry-title` + `core/entry-field` (trong đó `#12` là `post`, `#5` là CPT `product` có bản dịch `vi` `#105`, `#9` ở trạng thái `draft`).
- **When:** Truy cập trang chủ ở ngôn ngữ gốc và bản dịch `vi`.
- **Then:** `core/list` trả đúng thứ tự `[12 (hoặc bản dịch nếu có), 105]`, nạp đúng `EffectiveContentSchema` cho từng CPT tương ứng của mỗi mục để `core/entry-field` và custom C-SEC loop block tra đúng trường, loại bỏ tuyệt đối bài `draft` `#9`, không hiển thị thanh phân trang, và giữ nguyên truy vấn batch SQL Zero-N+1 trong `storage/entries/`.

### CUJ 4: AI Agent khám phá Block Catalog & Sửa trang qua MCP với Ngân sách Token tối thiểu
- **Given:** AI Agent kết nối HTTP `/mcp` hoặc stdio MCP gọi `list_blocks` (không truyền tham số), `get_block_schema({ block_ids: ["core/badge", "core/list"] })`, `schema_get({ kind: "builder" })`, đọc `opendash://blocks/digest`, `get_page_outline`, và `patch_page_blocks`.
- **When:** Server xử lý chuỗi MCP tool calls.
- **Then:** `list_blocks` trả bản **Compact Digest** đã cache giảm `>= 70%` byte so với `full: true` nhưng vẫn giữ đủ `owner_kind`, `category`, `allowed_parents`, `allowed_children`, `allowed_contexts`, `presets` và field type/enum; `get_block_schema` trả đúng schema chi tiết theo yêu cầu; `schema_get("block")` khớp 100% `BlockSchema` V1; `get_page_outline` hiện rõ nhãn nút (`cta.label` / `option_label`), `type_key`/`query_mode` của `core/list`, `slot_key` của `core/menu`.

---

## Technical Plan (Architecture)

### 1. Cầu nối Design Tokens, Cascade Parity & Bundled Tailwind (`S01`)
- **2 lớp Token CSS trong `cms/admin/src/tailwind-public.css`:**
  - Chuyển khối `:root` từ hex cố định sang tầng fallback 2 lớp:
    - `--od-token-color-primary: var(--od-color-primary, #2563eb);`
    - `--od-token-color-primary-text: var(--od-color-primary-text, var(--od-color-primary_text, #ffffff));`
    - `--od-token-color-surface: var(--od-color-surface, #ffffff);`
    - `--od-token-color-surface-alt: var(--od-color-surface-alt, var(--od-color-surface_alt, #f8fafc));`
    - `--od-token-color-text: var(--od-color-text, var(--od-color-ink, #0f172a));`
    - `--od-token-color-muted: var(--od-color-muted, #475569);`
    - `--od-token-color-border: var(--od-color-border, #e2e8f0);`
    - `--od-token-color-contrast: var(--od-color-contrast, #0f172a);`
    - `--od-token-color-contrast-text: var(--od-color-contrast-text, var(--od-color-contrast_text, #f8fafc));`
    - `--od-token-font-heading: var(--od-font-heading, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif);`
    - `--od-token-font-body: var(--od-font-body, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif);`
    - `--od-token-radius-card: var(--od-radius-card, var(--od-radius-lg, 0.75rem));`
    - `--od-token-radius-button: var(--od-radius-button, var(--od-radius-md, 0.5rem));`
  - Thêm bí danh ngắn tương thích ngược với `ALLOWED_COLOR_TOKENS` (`limits.rs#L57-L64`), Studio ColorPicker (`color_media.tsx#L29-L34`) và `opendash-starter/assets/style.css#L72-L75`: `--od-token-primary`, `--od-token-accent` (`var(--od-color-accent, var(--od-token-color-primary))`), `--od-token-surface`, `--od-token-surface-alt`, `--od-token-text`, `--od-token-muted`, `--od-token-border`, `--od-token-contrast`, `--od-token-contrast-text`; đồng thời mở rộng `ALLOWED_COLOR_TOKENS` và `TOKEN_SWATCHES` bổ sung `surface-alt`, `contrast`, `contrast-text`.
  - Chuyển `@theme` → `@theme inline` để hỗ trợ ghi đè token ở mức subtree (`.dark` hoặc `core/section`) không bị đóng băng tại `:root`; khai báo `--color-od-contrast` & `--color-od-contrast-text`.
  - Đưa `body { background-color: var(--od-token-color-surface); font-family: var(--od-token-font-body); color: var(--od-token-color-text); overflow-wrap: anywhere; }` vào `@layer base`; đổi `.od-prose h1..h4` thành `color: inherit;` và `.od-prose blockquote` sang `color: color-mix(in srgb, currentColor 72%, transparent);` (chữ tự nổi rõ trên cả nền `contrast` / `brand` lẫn `surface`); dùng `var(--od-token-color-primary-text)` cho `.od-tabs-pills` / `.od-tabs-boxed` active và nút primary để đảm bảo tương phản khi màu chủ đạo sáng (ví dụ `#38bdf8`).
  - Đưa `.rounded-od-card`, `.rounded-od-btn`, `.od-text-display` (`clamp(2.25rem, 4.5vw + 1rem, 4.5rem)`) vào `@layer utilities` để class utility cụ thể như `rounded-none` vẫn ghi đè được khi cần.
- **Đồng nhất Cascade `core` vs `runtime` & Override Preview/Archive/404:**
  - Trong `cms/crates/opendash-server/src/builtin_themes/opendash-starter/assets/style.css#L2`, xóa khối `:root { color-scheme: light; --od-token-color-primary: #2563eb; ... }` gán cứng hex (vì `tailwind-public.css` đã cấp `:root` nối token đầy đủ).
  - Trong `cms/admin/src/public-tailwind-runtime/index.ts#L80-L89`, chèn `<style data-od-tailwind-runtime="1">` **trước** `<style id="od-theme-tokens">` và stylesheet theme trong `<head>` (tránh clobber CSS theme khi bật `tailwind: "runtime"`).
  - Nối `apply_design_tokens_override` vào `preview_enqueued_styles` (`studio_preview.rs`, `preview_studio_with_cache_and_locale.rs`, `wrap_entry_body_in_preview_shell_in_tx_with_budget.rs`), `Archive` (`enqueued_for_route.rs#L542`), và `NotFound` (`enqueued_for_route.rs#L164`).
  - Bổ sung vào `cms/admin/src/tailwind-public-safelist.txt` toàn bộ các class động mới (`bg-od-contrast`, `text-od-contrast-text`, `border-od-contrast`, `bg-od-primary/10`, `bg-od-primary/15`, `border-od-primary/30`, `text-od-primary`, `bg-od-surface-alt`, `max-w-3xl`, `text-5xl`, `text-6xl`, `font-normal..font-extrabold`) và rebuild cả `build:public-tailwind` lẫn `build:public-tailwind-runtime`.

### 2. Kiến trúc Module dưới 600 LOC (`Feature-First`)
Nhiều file renderer và storage list hiện đã chạm hoặc sát ngưỡng 600 LOC (`builderrendercontext.rs`: 599 LOC, `loop_engine.rs`: 586 LOC, `blocks_leaf.rs`: 582 LOC, `blocks_layout.rs`: 550 LOC, `blocks_chrome.rs`: 529 LOC). Để giữ toàn bộ file Rust `<= 600` LOC theo `AGENTS.md`:
- Tách `cms/crates/opendash-server/src/page/blocks_layout_surface.rs` *(new)* chứa helper ánh xạ `surface`, `spacing_y`, `border`, `max_width`, `radius` cho `section`/`column`/`stack`.
- Tách `cms/crates/opendash-server/src/page/blocks_leaf_content.rs` *(new)* chứa `render_heading`, `render_text`, `render_button`, `render_badge`, `render_divider` (đồng thời truyền `options` & `site_options` đã hydrate vào `render_native_leaf` qua 1 tham số nhỏ hoặc struct gọn giữ `loop_engine.rs <= 600` LOC).
- Tách `cms/crates/opendash-server/src/page/blocks_chrome_menu.rs` *(new)* chứa `render_site_brand` (nhận `&state.hydration_media` để hydrate `logo_inverse`) và `render_menu_block` / `render_menu_items_html`.
- Tách `cms/crates/opendash-server/src/storage/builder/context_and_lists/manual_list.rs` *(new)* chứa logic truy vấn `core/list` `query_mode == "manual"`, gom `EffectiveContentSchema` theo từng CPT xuất hiện trong kết quả, và `map_manual_list_entries`, giữ `builderrendercontext.rs <= 600` LOC.
- Tách `cms/crates/opendash-server/src/routes/mcp_http/block_digest.rs` *(new)* chứa builder + cache Compact Block Digest và handler `get_block_schema`.

### 3. Hợp đồng An toàn, Tương thích Ngược & Test Constraints
1. **Giữ nguyên hành vi mặc định trên AST cũ (`m6_s05_tests` & Starter):**
   - `suite_03.rs#L181` & `#L475` kiểm tra chuỗi tiền tố trên `core/column` (`"od-column builder-column flex flex-col ... min-w-0"`): chỉ thêm class `surface` trên `core/column` **khi `surface != "none"`** và đặt trước `"min-w-0"`.
   - `suite_02.rs#L180-L187` kiểm tra `--od-banner-bg` / `--od-banner-fx` / `--od-banner-fy` trên `core/banner`. Giữ `min_height` `default: 360` (`min: 0`) và giữ `min-height:var(--od-banner-h,360px);` cố định trên `<section>` để `min_height` responsive tablet/mobile tiếp tục hoạt động dù `unwrap_responsive_desktop` (`field_hydrate/mod.rs#L158-L164`) mở khóa scalar desktop (`0` → `--od-banner-h:0px`); `.od-banner-overlay` vẫn render khi có `bg_overlay` HOẶC (`bg_image` hợp lệ và `bg_overlay != "transparent"` để bảo toàn scrim đọc chữ trên ảnh); `text_scheme` mặc định `"auto"` (`surface`/`surface_alt` → `text-od-text`, `contrast` → `text-od-contrast-text`, `brand` hoặc có `bg_image` → `text-white`).
   - `core/site-brand`: nối `&state.hydration_media` vào `render_native_runtime -> render_chrome_block -> render_site_brand`, và mở rộng `resolve_and_render_header_footer_with_template_data_for_locale` (`render_public_builder.rs#L259-L279`) để hydrate cả `theme_part_document` dự phòng từ file theme (`part_formats: "blocks"`) khi chưa có `template_overrides` trong DB.
2. **Bảo toàn C-SEC & Xác thực Hợp đồng Nâng cao:**
   - **`core/button` (`link_source: "custom" | "option"`):** Trong `button/block.json`, gắn `conditions` ẩn `cta` (`required: true`) khi `link_source == "option"` (vì `validate_values.rs#L71-L106` bỏ qua `required` trên field bị ẩn), thêm `option_key` (`[a-z][a-z0-9_]{0,63}`, cấm tiền tố `_`), `option_label` (text tùy chọn, `max_length: 120`) và `open_in_new_tab`. Ở cả lúc lưu (`builder_refs.rs`) và lúc render (`render_button`), chỉ cho phép `option_key` thuộc whitelist các option `public: true` có kiểu `FieldType::Url | FieldType::Link | FieldType::EntryRef` (trong active theme options, `site_global` / `theme:*` options pages công khai, hoặc `GLOBAL_PUBLIC_URL_OPTION_KEYS`), giải nén đúng `String` (`Url`), `{url, label, new_tab}` (`Link`) hoặc `{url, title}` (`EntryRef`), lấy chữ hiển thị theo thứ tự `option_label -> value.label -> value.title`, và luôn kiểm tra `valid_safe_url`. Cập nhật `seo/extract.rs#L252` & `builder_blocks/parser.rs#L127` đọc thêm `option_label`.
   - **`core/list` `query_mode: "manual"`:** `list_published_entries_by_ids_in_tx` trong `storage/entries/list_query.rs` dùng `json_each` + lọc cứng `e.trashed_at IS NULL`, `e.publication_status = 'published'`, `e.content_type_key NOT IN ('pattern', 'section')`, CPT `public = 1` & `active`, `sl.enabled = 1 AND sl.deleted_at IS NULL AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)` (áp dụng tương tự lên cả bài gốc khi giải bản dịch để chặn rò bản dịch của bài nguồn chưa public), loại trùng theo ID kết quả sau ánh xạ `active_locale` mà vẫn giữ thứ tự xuất hiện đầu tiên trong `entry_ids`, và ép `page = 1`, `has_next = false`, `show_pagination = false`. Mở rộng `batch_translations_by_group_in_tx` (`fences_and_terms.rs`) hỗ trợ nhiều CPT; cập nhật `loop_declarative.rs#L45` lọc `.filter(|s| s.base.descriptor.key == entry.type_key)` và nạp `state.content_schemas` cho mọi CPT trong danh sách manual trên cả Template, `entry_builder_body.rs` và `render_entry_builder_preview.rs`; bỏ qua kiểm `missing_list_refs` động / single-CPT `child_list_type` trong `builder_refs.rs` và bỏ qua `core/list.entry_ids` khỏi `media_hydration.rs` (`hydration_entries`, tránh chạm ngưỡng 128 và query lặp).
   - **CompiledCsec Blocks & Extractors:** Cả 4 block marketing mới (`stats`, `testimonial`, `logo-strip`, `feature-list`) bắt buộc dùng `{{ od_icon(...) }}` (icon có trong `opendash-core/src/icons.rs`) và `{{ od_image(...) }}` (không viết `<svg>` trực tiếp vì C-SEC `FORBIDDEN_TAGS`), kiểm tra trực tiếp qua `validate_block_template_csec`. Tổng số `EMBEDDED_CORE_BLOCK_SOURCES` tăng `49 → 54` (`45 NativeRust + 9 CompiledCsec`); cập nhật `LOOP_ITEM_CORE_ALLOWLIST` (thêm `core/badge`), repeater `props["items"][*]["image"]` trong `tokens/refs.rs` & `mutations_and_save.rs`, `metadata_benchmark_tests.rs` (`75 → 80`), và `3` builder tests (`49 → 54`).

---

## Alternatives Considered

| Phương án cân nhắc | Lựa chọn trong Đặc tả | Lý do bác bỏ phương án thay thế |
| :--- | :--- | :--- |
| **Đổi prefix biến phát ra từ `ThemeDesignTokens::to_css_variables()` sang `--od-token-color-*`** | Giữ nguyên `--od-{color,font,radius}-*` ở `design_tokens.rs` và bọc cầu nối 2 lớp `var(--od-color-*, fallback)` + bí danh `--od-token-*` trong `tailwind-public.css` (`@theme inline`) | Đổi prefix ở `design_tokens.rs` sẽ làm gãy toàn bộ CSS hiện có của `opendash-starter`, `opendashcms-theme` và theme bên thứ ba đang đọc `--od-color-*` / `--od-font-*`. |
| **Sửa trực tiếp hoặc biến tấu 4 block `opendash-starter/{stats-bar,testimonial,logo-strip,feature-list}`** | Thêm mới 4 block `core/{stats,testimonial,logo-strip,feature-list}` với Token-First & default tiếng Anh, giữ nguyên `opendash-starter/*` | Sửa `opendash-starter/*` phá tương thích giao diện/i18n/seed test của starter theme; ngược lại giữ `opendash-starter/*` không mở được cho theme khác tái sử dụng chuẩn lõi. |
| **Tạo block mới `core/curated-list` tách khỏi `core/list`** | Thêm `query_mode: "dynamic" \| "manual"` + `entry_ids` ngay trên `core/list` (ẩn field không liên quan bằng `conditions`) | Tạo thêm block gần giống nhau làm phình catalog `core/*` và khiến AI Agent lẫn tác giả phân vân giữa 2 block cùng render `core/loop-item`. |
| **Thêm tool mới `list_blocks_compact` song song giữ `list_blocks` mặc định full** | Đặt `list_blocks` mặc định trả Compact Digest (`full: false`), bổ sung `get_block_schema` & `opendash://blocks/digest` | AI Agent mặc định gọi `list_blocks` ở bước đầu; nếu vẫn giữ full JSON làm mặc định thì mọi phiên MCP mới vẫn bị tràn ngữ cảnh ngay lượt gọi đầu tiên. |

---

## Non-Functional Requirements

### 1. Performance & Resource Budgets
- **Bundle CSS/JS công khai:** Sau khi rebuild `tailwind-public.css` + safelist mới, `opendash-tailwind.css` giữ `< 120 KiB` (hiện tại ~39 KiB) và `opendash-tailwind-runtime.js` giữ `< 350 KiB` gzip (hiện tại ~186 KiB gzip).
- **Truy vấn SQL Zero-N+1 (`core/list` `manual`):** `list_published_entries_by_ids_in_tx` thực hiện đúng 1 truy vấn chính bằng `json_each(?)` + batch term/translation/content-schema lookups theo số lượng CPT phân biệt (`<= 24` mục), không lặp query theo từng entry.
- **MCP Digest Token & Cache Budget:** `list_blocks` mặc định (`full: false`) giảm `>= 70%` dung lượng byte so với `full: true` (~50 KB → `< 12 KB`), cache JSON kết quả theo `(SiteCacheEpoch, active_theme_digest)` để không tải lại toàn bộ catalog mỗi request; `get_block_schema` giới hạn `block_ids.len() <= 20` mỗi lần gọi.

### 2. Security & Permissions
- **MCP Authorization:** `list_blocks`, `get_block_schema`, `schema_get` tuân thủ đúng scope `design:read` / `read` hiện hành của HTTP `/mcp` và chế độ read-only schema ở stdio MCP.
- **`core/button` Option Link Safety:** Cấm đọc bất kỳ khóa nào bắt đầu bằng `_` (như `_design_tokens_override`), khóa không `public: true`, hoặc khóa không phải `Url`/`Link`/`EntryRef`; mọi URL xuất ra `<a href>` luôn qua `opendash_core::field_schema::valid_safe_url`.
- **`core/list` Manual Visibility Fence:** Không bao giờ lộ bài `draft`, `scheduled`, `trashed`, `pattern`/`section`, CPT `public = 0`/inactive, hoặc locale đã tắt (`site_locales.enabled = 0` hay locale phụ khi `multilingual_enabled = 0`).
- **C-SEC Template Sandboxing:** 100% block `CompiledCsec` (`49 → 54`, gồm 4 block marketing mới + `card`/`banner` sửa đổi) không dùng inline `{{ ... }}` bẩn trong `style`, không dùng `<svg>` thô, và pass `validate_block_template_csec` & `validate_block_catalog_templates`.

### 3. Risks & Trade-offs

| Rủi ro / Đánh đổi | Tác động & Biện pháp giảm thiểu |
| :--- | :--- |
| **Rollback sau khi lưu nội dung chứa block mới (`core/badge`, `core/stats`, `query_mode: "manual"`)** | Nếu hạ mã server xuống baseline `f20f0cb02` khi DB đã lưu AST dùng 5 block mới, parser vẫn đọc `BuilderDocument` nhưng validator/renderer cũ sẽ báo thiếu block `core/badge`..`core/feature-list`. Giảm thiểu: giữ nguyên AST cũ của `opendash-starter/*`, tách sạch phạm vi rollback theo Slice và chỉ lưu dữ liệu mẫu mới trên môi trường test cô lập. |
| **Màu `colors.primary` sáng trên một số theme (ví dụ cyan `#38bdf8`) làm chữ trắng khó đọc** | Đã bổ sung biến token `--od-token-color-primary-text` (mặc định `#ffffff`, theme nền sáng dùng primary chói có thể đặt `#0f172a` trong `design_tokens.colors.primary_text` hoặc token CSS) áp dụng trên nút primary & tab active. |
| **`core/banner` responsive `min_height` trên tablet/mobile bị ảnh hưởng bởi `unwrap_responsive_desktop`** | Không đặt `{% if min_height > 0 %}` quanh `min-height:var(--od-banner-h,360px);` trong `banner/render.html`; giữ `min_height: 0` phát `--od-banner-h:0px` qua `scoped_css.rs` để tablet/mobile override vẫn hoạt động chuẩn. |

---

## Detailed Implementation Plan

### Target Files to Create/Modify

1. **S01 — Design Tokens CSS Bridge & Layout/Surface Primitives:**
   - `cms/admin/src/tailwind-public.css`, `cms/admin/src/tailwind-public-safelist.txt`, `cms/admin/src/public-tailwind-runtime/index.ts`, `cms/admin/src/builder/StudioFieldControls/color_media.tsx`
   - `cms/crates/opendash-core/src/field_schema/spec/limits.rs`
   - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css`, `opendash-tailwind-runtime.js`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/assets/style.css`
   - `cms/crates/opendash-server/src/storage/overrides/{studio_preview.rs,candidates/preview_studio_with_cache_and_locale.rs,candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs}`, `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs`, `cms/crates/opendash-server/src/storage/settings/theme_options/storage.rs`, `cms/crates/opendash-server/src/routes/{api_v1/design.rs,mcp_http/tools_design.rs}`
   - `cms/crates/opendash-server/src/builtin_blocks/{section,column,stack,divider}/block.json`
   - `cms/crates/opendash-server/src/page/{mod.rs,blocks_layout.rs,blocks_leaf.rs}`, `cms/crates/opendash-server/src/page/blocks_layout_surface.rs` *(new)*
2. **S02 — Token-First Content, Typography, Action & Chrome:**
   - `cms/crates/opendash-server/src/builtin_blocks/{heading,text,button,card,banner,site-brand,menu}/block.json`, `{card,banner}/render.html`
   - `cms/crates/opendash-server/src/page/{mod.rs,blocks_leaf.rs,blocks_chrome.rs,blocks_runtime.rs,node_renderer.rs,loop_engine.rs}`, `cms/crates/opendash-server/src/page/{blocks_leaf_content.rs,blocks_chrome_menu.rs}` *(new)*
   - `cms/crates/opendash-server/src/storage/overrides/resolve_2axis/render_public_builder.rs`, `cms/crates/opendash-server/src/storage/revisions/builder_refs.rs`, `cms/crates/opendash-core/src/{seo/extract.rs,builder_blocks/parser.rs}`
3. **S03 — Universal Core Atomic & Marketing Pack (`49 → 54`):**
   - `cms/crates/opendash-server/src/builtin_blocks/badge/block.json` *(new)*, `cms/crates/opendash-server/src/builtin_blocks/{stats,testimonial,logo-strip,feature-list}/{block.json,render.html}` *(new)*
   - `cms/crates/opendash-server/src/page/blocks_leaf_content.rs`, `cms/crates/opendash-server/src/storage/page/types.rs`, `cms/crates/opendash-core/src/builder/types.rs`
   - `cms/crates/opendash-core/src/builder_blocks/{tokens/refs.rs,parser.rs}`, `cms/crates/opendash-core/src/seo/{mod.rs,extract.rs,extract_blocks.rs}`, `cms/crates/opendash-server/src/storage/builder/mutations_and_save.rs`
   - `cms/crates/opendash-server/src/l10n/metadata_benchmark_tests.rs`, `cms/crates/opendash-server/tests/builder/{interactive_blocks_test,studio_template_blocks,studio_unified_ast}.rs`, `tailwind-public-safelist.txt` + rebuilt CSS/JS assets
4. **S04 — `core/list` Manual Curation, `columns: 1..6` & Presets:**
   - `cms/crates/opendash-server/src/builtin_blocks/{list,archive-loop}/block.json`, `cms/crates/opendash-core/src/builder/validation/checks.rs`
   - `cms/crates/opendash-server/src/storage/entries/{list_query.rs,fences_and_terms.rs}`, `cms/crates/opendash-server/src/storage/revisions/{builder_refs.rs,ref_cache.rs,sanitize.rs}`, `cms/crates/opendash-server/src/storage/fields/write.rs`, `cms/crates/opendash-server/src/storage/page/tests/s04_manual_list_tests.rs`, `cms/crates/opendash-core/src/builder/tests/tests/{mod,suite_02}.rs`
   - `cms/crates/opendash-server/src/storage/builder/context_and_lists/{mod.rs,builderrendercontext.rs,media_hydration.rs,render_entry_builder_preview.rs}`, `cms/crates/opendash-server/src/storage/builder/context_and_lists/manual_list.rs` *(new)*
   - `cms/crates/opendash-server/src/storage/overrides/template_preview_data.rs`, `cms/crates/opendash-server/src/storage/public_content/entry_builder_body.rs`, `cms/crates/opendash-server/src/page/{blocks_runtime.rs,blocks_archive.rs,loop_engine.rs,loop_declarative.rs}`
5. **S05 — AI Agent Ergonomics, Schema Parity, L10n, Theme Kit & Chrome E2E:**
   - `cms/crates/opendash-server/src/routes/mcp_http/{mod.rs,dispatch.rs}`, `cms/crates/opendash-server/src/routes/mcp_http/block_digest.rs` *(new)*
   - `cms/crates/opendash-core/src/{schemas.rs,builder/{agent_ops.rs,agent_ops_tests.rs}}`, `cms/crates/opendash-server/src/mcp/{tools.rs,resources.rs}`, `cms/crates/opendash-server/src/storage/page/read.rs`, `cms/crates/opendash-server/tests/ops/mcp_stdio.rs`
   - `cms/l10n/{opendash.pot,vi.po}`, `.agents/skills/{README.md,opendash-stitch-to-theme/*,opendash-theme-authoring/*}`, `cms/packages/opendash-theme-kit/{README.md,rules/AGENTS.md}`, `cms/scripts/universal_builder_blocks_e2e.py` *(new)*

---

### Slice S01 - Design Token CSS Bridge & Layout/Surface Primitives (`section`, `column`, `stack`, `divider`)

- **Goal:** Thông mạch `design_tokens` từ `theme.json` / Theme Overrides vào toàn bộ CSS token & Tailwind utilities (public, runtime, preview, archive, 404) và nâng cấp 4 layout/divider primitives theo Token-First.
- **Dependencies:** Không có (là nền CSS & layout primitives cho các Slice sau).
- **File Ownership:**
  - `cms/admin/src/tailwind-public.css`
  - `cms/admin/src/tailwind-public-safelist.txt`
  - `cms/admin/src/public-tailwind-runtime/index.ts`
  - `cms/admin/src/builder/StudioFieldControls/color_media.tsx`
  - `cms/crates/opendash-core/src/field_schema/spec/limits.rs`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` *(generated via `npm --prefix cms/admin run build:public-tailwind`)*
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js` *(generated via `npm --prefix cms/admin run build:public-tailwind-runtime`)*
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/assets/style.css`
  - `cms/crates/opendash-server/src/storage/overrides/{studio_preview.rs,candidates/preview_studio_with_cache_and_locale.rs,candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs}`
  - `cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/enqueued_for_route.rs`
  - `cms/crates/opendash-server/src/builtin_blocks/{section,column,stack,divider}/block.json`
  - `cms/crates/opendash-server/src/page/{mod.rs,blocks_layout.rs,blocks_leaf.rs}`
  - `cms/crates/opendash-server/src/page/blocks_layout_surface.rs` *(new)*
- **Reuse / Boundaries:** Giữ nguyên `ThemeDesignTokens::to_css_variables()` trong `opendash-core`; tái sử dụng `apply_design_tokens_override()` sẵn có tại `enqueued_for_route.rs#L12` thay vì viết hàm merge token mới; tách toàn bộ ánh xạ `surface`/`spacing_y`/`border`/`max_width`/`radius` sang `blocks_layout_surface.rs` để không vượt 600 LOC.
- **Edge Cases:** `sticky` trên `core/section` bị bỏ qua hoàn toàn nếu `tag != "header"`; `spacing_y` bỏ qua trục dọc nếu `padding` đã đặt giá trị; `core/column` không chèn class `surface` khi `surface == "none"` để giữ nguyên chuỗi tiền tố của `m6_s05_tests::suite_03`; `public-tailwind-runtime` khi chèn vào `<head>` chưa có `#od-theme-tokens` fallback append cuối nhưng vẫn đứng trước theme style nếu tìm thấy phần tử đích.
- **Acceptance Criteria:**
  1. `tailwind-public.css` dùng `@theme inline`, nối đủ 9 biến token màu (`primary`, `primary-text`, `surface`, `surface-alt`, `text`, `muted`, `border`, `contrast`, `contrast-text`), 2 biến font (`heading`, `body`), 2 biến radius (`card`, `button`), bí danh ngắn `--od-token-{primary,accent,surface,surface-alt,text,muted,border,contrast,contrast-text}` khớp `ALLOWED_COLOR_TOKENS` & `TOKEN_SWATCHES`; `.od-prose h1..h4` dùng `color: inherit`; `body` nằm trong `@layer base` có `background-color: var(--od-token-color-surface)`.
  2. `opendash-starter/assets/style.css#L2` xóa bỏ `:root` gán hex cứng và sửa `#L72-L75` ăn theo token bridge; `public-tailwind-runtime/index.ts` chèn `<style data-od-tailwind-runtime="1">` trước `<style id="od-theme-tokens">` / stylesheet theme; `apply_design_tokens_override` được gọi ở Studio Preview, Entry Preview, Archive và 404.
  3. Rebuild xong `opendash-tailwind.css` `< 120 KiB` và `opendash-tailwind-runtime.js` `< 350 KiB` gzip.
  4. `core/section` hỗ trợ `content_width: "narrow"`, `surface` (`default|surface|alt|brand|contrast`), `spacing_y` (`none|sm|md|lg|xl`), `border` (`none|top|bottom|both`), và `sticky` (chỉ khi `tag == "header"`); `core/column` hỗ trợ `surface` (`none|flat|subtle|bordered|elevated`); `core/stack` hỗ trợ `surface`, `radius`, `max_width`, `center_box`; `core/divider` bỏ `"default": "#e4e4e7"`, fallback sang `var(--od-divider-c,var(--od-token-color-border,#e2e8f0))`.
  5. Mọi file `.rs` trong `page/` có độ dài `<= 600` LOC và pass các unit tests mới + `m6_s05_tests`.
- **Verification:** `python3 cms/scripts/run-tests.py --check`, `npm --prefix cms/admin run typecheck`, `npm --prefix cms/admin run build:public-tailwind`, `npm --prefix cms/admin run build:public-tailwind-runtime`, unit tests `page::` & `field_schema::` (Tầng 1 cuối tính năng).
- **Rollback:** Khôi phục lại danh sách file `S01` về commit baseline `f20f0cb02` (không đụng DB).

### Slice S02 - Token-First Content, Typography, Action & Chrome Blocks (`heading`, `text`, `button`, `card`, `banner`, `site-brand`, `menu`)

- **Goal:** Loại bỏ màu cứng trên `card`/`banner`, bổ sung typography/variant/CTA option-link và nâng cấp Chrome header/brand/menu cho mọi website hiện đại.
- **Dependencies:** `S01` (sử dụng `--od-token-color-contrast*`, `--od-token-color-primary-text`, `.rounded-od-card`, `.rounded-od-btn`, `.od-text-display`).
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/{heading,text,button,card,banner,site-brand,menu}/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/{card,banner}/render.html`
  - `cms/crates/opendash-server/src/page/{mod.rs,blocks_leaf.rs,blocks_chrome.rs,blocks_runtime.rs,node_renderer.rs,loop_engine.rs}`
  - `cms/crates/opendash-server/src/page/{blocks_leaf_content.rs,blocks_chrome_menu.rs}` *(new)*
  - `cms/crates/opendash-server/src/storage/overrides/resolve_2axis/render_public_builder.rs`
  - `cms/crates/opendash-server/src/storage/revisions/builder_refs.rs`
  - `cms/crates/opendash-core/src/{seo/extract.rs,builder_blocks/parser.rs}`
- **Reuse / Boundaries:** Tái sử dụng `BuilderRenderContext.{options, site_options, hydration_media}` và `valid_safe_url` của `opendash-core`; giữ nguyên `theme_url_policy` & `validate_block_template_csec`; giữ `loop_engine.rs` `<= 600` LOC (chú ý hiện tại 586 LOC) khi truyền thêm tham số vào `render_native_leaf`.
- **Edge Cases:** `core/button` khi `link_source == "option"` ẩn `cta` (`required: true`) bằng `conditions`, nếu `option_key` trỏ khóa `_`-prefixed, khóa private, hoặc khóa kiểu không phải `Url`/`Link`/`EntryRef` thì bị từ chối ở `builder_refs.rs` và bỏ qua an toàn khi render; `core/banner` với `min_height: { desktop: 0, tablet: 320 }` vẫn giữ `min-height:var(--od-banner-h,360px);` để breakpoint tablet/mobile ăn `--od-banner-h`; `site-brand` không có DB `template_overrides` vẫn hydrate được `logo_inverse` từ fallback `theme_part_document`.
- **Acceptance Criteria:**
  1. `core/heading` hỗ trợ `size` (`xs..6xl`, `display`), `weight` (`normal..extrabold`, mặc định `bold`), `max_width` (`none|narrow|medium|wide`); `core/text` hỗ trợ `tone` (`default|muted|lead`).
  2. `core/button` hỗ trợ `variant` (`primary|secondary|outline|ghost|contrast|link`), `size` (`xs|sm|md|lg|xl`), `radius` (`theme|none|md|lg|full`), và `link_source: "custom" | "option"` + `option_key` (`[a-z][a-z0-9_]{0,63}`, cấm `_`-prefix) + `option_label` + `open_in_new_tab`; `cta` ẩn qua `conditions` khi `option`; whitelist chặt chẽ `public: true` `Url`/`Link`/`EntryRef` options + `valid_safe_url` ở cả `builder_refs.rs` và `render_button`; `seo/extract.rs` & `parser.rs` đọc được `option_label`.
  3. `core/card` bỏ `"default": "#ffffff"`, `tone` dùng hoàn toàn token/alpha an toàn cho nền sáng lẫn tối, hỗ trợ `featured`, `hover_effect`, `icon_style`, `align`, và `radius: "theme"`.
  4. `core/banner` bỏ mặc định `#0f172a` / `#0f172a59`, giữ `min_height` `default: 360` (`min: 0`) với `min-height:var(--od-banner-h,360px);` tĩnh trên `<section>`, chỉ phát `background-color` / `background-image` khi có giá trị, bật `.od-banner-overlay` khi `bg_overlay` khác rỗng hoặc (`bg_image` hợp lệ và `bg_overlay != "transparent"`), hỗ trợ `tone` (`contrast|brand|surface_alt|surface`), `text_scheme` (`auto|light|dark`, mặc định `auto`), và `content_layout` (`stacked|split`).
  5. `core/site-brand` hỗ trợ `logo_inverse` + `use_inverse_logo` + `badge_text`, nhận `&state.hydration_media` đầy đủ và hydrate fallback file parts trong `render_public_builder.rs`; `core/menu` hỗ trợ `mobile_trigger` (`icon_and_label|icon_only`) + `item_style` (`plain|pills`).
  6. Mọi file `.rs` mới/sửa đều `<= 600` LOC; `card` & `banner` pass `validate_block_template_csec`; `m6_s05_tests` & tests mới pass 100%.
- **Verification:** `python3 cms/scripts/run-tests.py --check`, sau đó (ở Tầng 1 cuối tính năng) unit tests `page::`, `storage::revisions::`, `template_sec::` và `seo::`.
- **Rollback:** Khôi phục các file thuộc `S02` về trạng thái cuối `S01`; dữ liệu AST cũ vẫn render bình thường nhờ giữ prop defaults tương thích.

### Slice S03 - Universal Core Atomic & Marketing Pack (`core/badge`, `core/stats`, `core/testimonial`, `core/logo-strip`, `core/feature-list`)

- **Goal:** Bổ sung `core/badge` dùng được mọi nơi (kể cả trong `core/loop-item`) và chuẩn hóa 4 block marketing phổ biến lên `core/*` với Token-First, tiếng Anh chuẩn, tuân thủ C-SEC.
- **Dependencies:** `S01`, `S02` (dùng token classes, safelist, và đã tách `blocks_leaf_content.rs`).
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/badge/block.json` *(new)*
  - `cms/crates/opendash-server/src/builtin_blocks/{stats,testimonial,logo-strip,feature-list}/{block.json,render.html}` *(new)*
  - `cms/crates/opendash-server/src/page/blocks_leaf_content.rs` *(thêm `render_badge`)*
  - `cms/crates/opendash-server/src/storage/page/types.rs` *(nâng `EMBEDDED_CORE_BLOCK_SOURCES` lên 54)*
  - `cms/crates/opendash-core/src/builder/types.rs` *(thêm `"core/badge"` vào `LOOP_ITEM_CORE_ALLOWLIST`)*
  - `cms/crates/opendash-core/src/builder_blocks/{tokens/refs.rs,parser.rs}`
  - `cms/crates/opendash-core/src/seo/extract.rs`
  - `cms/crates/opendash-server/src/storage/builder/mutations_and_save.rs`
  - `cms/crates/opendash-server/src/l10n/metadata_benchmark_tests.rs` *(`75 → 80`: `54 Core + 26 Starter`)*
  - `cms/crates/opendash-server/tests/builder/{interactive_blocks_test,studio_template_blocks,studio_unified_ast}.rs`
  - `cms/admin/src/tailwind-public-safelist.txt` + rebuild `opendash-tailwind.css` & `opendash-tailwind-runtime.js`
- **Reuse / Boundaries:** Tái sử dụng `od_icon()` (icon hợp lệ trong `opendash-core/src/icons.rs`) và `od_image()` trong cả 4 block `CompiledCsec` (tuyệt đối không nhúng `<svg>` thô); tuân thủ giới hạn `<= 32` field gốc / `<= 48` leaf / `max_items <= 32` trong `UNIFIED_FIELD_SCHEMA.md`; cập nhật fallback media cho `core/logo-strip` bằng duyệt mảng `props["items"]` lấy `.image` trong `tokens/refs.rs` & `mutations_and_save.rs`; giữ nguyên mọi block `opendash-starter/*`.
- **Edge Cases:** Repeater `items` rỗng trên `stats`/`logo-strip`/`feature-list` render rỗng sạch không vỡ layout; `testimonial` không có `avatar` hoặc `link` trên `badge`/`logo-strip` tự bỏ qua phần tử con; `badge.link` rỗng hoặc URL không an toàn chỉ render `<span>` thay vì `<a>`.
- **Acceptance Criteria:**
  1. `core/badge` validate ở mọi ngữ cảnh kể cả `patterns/*.json` và `core/loop-item`; render sạch với `variant` (`subtle|outline|solid|eyebrow`), `tone`, `size`, `icon`, `link`.
  2. `core/stats`, `core/testimonial`, `core/logo-strip`, `core/feature-list` khai báo 100% tiếng Anh trong `block.json`, `allowed_contexts: ["*", "!loop_item"]`, dùng 100% màu token + `od_icon()`/`od_image()`, không có `#` màu cứng hoặc chữ Việt trong default, và pass `validate_block_template_csec` & `validate_block_catalog_templates`.
  3. `EMBEDDED_CORE_BLOCK_SOURCES` đăng ký đủ `54` core blocks (`45 NativeRust + 9 CompiledCsec`), fallback media/text/SEO extractors nhận diện đủ `logo_inverse`, `avatar`, `items[].image`, `badge.text`, `testimonial.quote`, `feature-list.items`.
  4. `metadata_benchmark_tests` (`raw.len() == 80`) và 3 `tests/builder/*` pass với số block `54`; không xóa hay phá vỡ các block `opendash-starter/*`.
- **Verification:** `python3 cms/scripts/run-tests.py --check`, sau đó (Tầng 1) chạy `cargo test` trên `storage::page::`, `l10n::metadata_benchmark_tests`, `template_sec::`, và `--test builder`.
- **Rollback:** Gỡ 5 thư mục block mới trong `builtin_blocks/`, hoàn tác `EMBEDDED_CORE_BLOCK_SOURCES`, `LOOP_ITEM_CORE_ALLOWLIST`, `metadata_benchmark_tests.rs`, và `tests/builder/*` về `49` blocks.

### Slice S04 - Curated & Wide `core/list` (`query_mode: "manual"`, `columns: 1..6`, Declarative `presets`)

- **Goal:** Mở khóa ghim tay bài viết/CPT hỗn hợp đa ngôn ngữ trên `core/list`, lưới 1..6 cột cho `core/list`/`core/archive-loop`, và 3 `presets` `core/loop-item` dựng sẵn.
- **Dependencies:** `S01`, `S03` (`badge` hợp lệ trong `loop_item`, `safelist` đầy đủ `grid-cols-5/6`).
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/{list,archive-loop}/block.json`
  - `cms/crates/opendash-core/src/builder/validation/checks.rs`
  - `cms/crates/opendash-server/src/storage/entries/{list_query.rs,fences_and_terms.rs}`
  - `cms/crates/opendash-server/src/storage/revisions/builder_refs.rs`
  - `cms/crates/opendash-server/src/storage/builder/context_and_lists/{mod.rs,builderrendercontext.rs,media_hydration.rs,render_entry_builder_preview.rs}`
  - `cms/crates/opendash-server/src/storage/builder/context_and_lists/manual_list.rs` *(new)*
  - `cms/crates/opendash-server/src/storage/overrides/template_preview_data.rs`
  - `cms/crates/opendash-server/src/storage/public_content/entry_builder_body.rs`
  - `cms/crates/opendash-server/src/page/{blocks_runtime.rs,blocks_archive.rs,loop_engine.rs,loop_declarative.rs}`
- **Reuse / Boundaries:** 100% SQL nằm trong `storage/entries/`; giữ `builderrendercontext.rs <= 600` LOC (bắt buộc qua việc tách `manual_list.rs`) và `loop_engine.rs <= 600` LOC; tham số hóa `grid_cols_classes(..., max_cols)` để `core/entry-related` giữ clamp `1..=4` trong khi `core/list` & `core/archive-loop` mở `1..=6`; tái sử dụng batch term helpers hiện có trong `list_query.rs`.
- **Edge Cases:** Hai `entry_ids` khác nhau trỏ cùng `translation_group_id` sau ánh xạ `active_locale` được khử trùng giữ thứ tự xuất hiện đầu tiên; bài nguồn `draft`/`trashed`/CPT private không được lộ bản dịch; trường hợp mixed CPT (`post` + `product`) trong một `core/list` `manual` không dùng nhầm `entry_schema` `"post"` ở `loop_declarative.rs` nhờ `.filter(|s| s.base.descriptor.key == entry.type_key)` và `state.content_schemas`; `media_hydration.rs` bỏ qua `core/list.entry_ids` để không chạm trần `MAX_HYDRATE_ENTRY_IDS = 128`.
- **Acceptance Criteria:**
  1. `core/list` hỗ trợ `query_mode: "dynamic" | "manual"` và `entry_ids` (`entry_ref`, `target_types: ["*"]`, `multiple: true`, `max_items: 24`); các field `dynamic` (`type_key`, `taxonomy_key`, `term_id`, `include_descendants`, `sort`, `page_size`, `offset`, `show_pagination`) tự động ẩn qua `conditions` khi `query_mode == "manual"`.
  2. `validate_list_cross_fields` kiểm tra chặt `entry_ids` (`1..=24` số nguyên dương không trùng) khi `manual` và bảo toàn đầy đủ ràng buộc cũ khi `dynamic` (chấp nhận cả khi `type_key` đã được `strip_default_props` rút gọn về mặc định `"post"`); `builder_refs.rs` bỏ qua `missing_list_refs` động & `child_list_type` cứng `"post"` khi `query_mode == "manual"`.
  3. `list_published_entries_by_ids_in_tx` trong `storage/entries/list_query.rs` (kết hợp batch translation đa CPT ở `fences_and_terms.rs` & `manual_list.rs`) chạy Zero-N+1, lọc cứng `trashed_at IS NULL`, `publication_status = 'published'`, `e.content_type_key NOT IN ('pattern', 'section')`, CPT public & active, `sl.enabled = 1 AND sl.deleted_at IS NULL AND (sl.is_default = 1 OR multilingual_enabled = 1)`, khử trùng hậu ánh xạ giữ thứ tự, ép `page = 1`, `has_next = false`, `show_pagination = false`, và nạp đầy đủ `state.content_schemas` (kể cả trên `entry_builder_body.rs` & `render_entry_builder_preview.rs`) với `loop_declarative.rs` lọc khớp `entry.type_key`.
  4. `columns` của `core/list` và `core/archive-loop` mở rộng `1..=6` đồng bộ ở `block.json`, `blocks_runtime.rs`, `blocks_archive.rs` (`grid_cols_classes(..., max_cols)` giữ `entry-related` `1..=4`); `core/list` có 3 `presets` (`cards_3col`, `minimal_list`, `featured_2col`) pass `validate_block_catalog_templates`.
- **Verification:** `python3 cms/scripts/run-tests.py --check`, sau đó (Tầng 1) chạy `cargo test` trên `opendash-core` (`builder::validation`), `storage::entries::`, `storage::revisions::`, `page::`, và `--test builder`.
- **Rollback:** Hoàn tác các file `S04`, gỡ `manual_list.rs`, giữ clamp `1..=4` và `query_mode` cũ như cuối `S03`.

### Slice S05 - AI Agent Ergonomics, Schema Parity, L10n, Portable Theme Kit & Chrome E2E

- **Goal:** Giảm sâu chi phí token cho AI Agent qua MCP Compact Digest (đồng nhất HTTP & stdio), đồng bộ `schemas.rs` V1 + `build_outline`, hoàn thiện i18n, cập nhật Skills/Theme Kit và chạy kiểm thử trình duyệt thật cho CUJ 1–4.
- **Dependencies:** `S01`–`S04` (phản ánh đầy đủ 54 `core/*` blocks và các option cuối cùng).
- **File Ownership:**
  - `cms/crates/opendash-server/src/routes/mcp_http/{mod.rs,dispatch.rs}`
  - `cms/crates/opendash-server/src/routes/mcp_http/block_digest.rs` *(new)*
  - `cms/crates/opendash-core/src/schemas.rs`
  - `cms/crates/opendash-server/src/mcp/{tools.rs,resources.rs}`
  - `cms/crates/opendash-core/src/builder/agent_ops.rs`
  - `cms/l10n/{opendash.pot,vi.po}` *(và `cms/scripts/check-i18n-inventory.json` nếu có nhãn kỹ thuật giữ nguyên)*
  - `.agents/skills/{README.md,opendash-stitch-to-theme/SKILL.md,opendash-stitch-to-theme/references/ia-mapping-matrix.md,opendash-theme-authoring/SKILL.md,opendash-theme-authoring/references/studio-blocks-catalog.md,opendash-theme-authoring/scripts/check_theme_quality.py}`
  - `cms/packages/opendash-theme-kit/{README.md,rules/AGENTS.md}`
  - `cms/scripts/universal_builder_blocks_e2e.py` *(new)*
- **Reuse / Boundaries:** Không thêm `.mo` (repo dùng thuần `.pot`/`.po` qua `i18n-inventory.mjs` + `check-i18n.mjs`); giữ định dạng `Some(json!({...}))` trong `schemas.rs` sạch để regex parser của `sync_contract_check.py#L57` không cắt nhầm chuỗi `}))`; tái sử dụng hàm tạo Compact Digest dùng chung giữa HTTP `/mcp` và stdio `mcp/resources.rs` (`opendash://blocks/digest`), cache theo `(SiteCacheEpoch, active_theme_digest)`.
- **Edge Cases:** `get_block_schema` từ chối lịch sự nếu danh sách `block_ids` vượt quá `20` phần tử hoặc báo rõ `unknown_ids` mà không crash khi xen kẽ ID hợp lệ; `list_blocks` có `category`/`context` không khớp trả danh sách rỗng hợp lệ; `schema_get` trên stdio MCP chấp nhận `"builder"` và ủy quyền `list_blocks`/`get_block_schema` đúng luồng `run_live_http_tool`.
- **Acceptance Criteria:**
  1. MCP `list_blocks` mặc định (`full: false`) trả Compact Digest tinh gọn (`owner_kind`, `id`, `category`, `allowed_parents`, `allowed_children`, `allowed_contexts`, `presets` keys, tóm tắt `type`/enum của field) đã cache, hỗ trợ lọc `category` & `context`, giảm tối thiểu 70% dung lượng byte so với `full: true`; `get_block_schema` (`<= 20` IDs) trả schema đầy đủ; HTTP `list_http_resources_json` và stdio `mcp/{resources,tools}.rs` đồng bộ hoàn toàn cho `list_blocks`, `get_block_schema`, `schema_get("builder")`, `opendash://schemas/builder`, và `opendash://blocks/digest`.
  2. `schema_json_for_kind("block")` khớp 100% `BlockSchema` V1 (`schema_version: 1`, `id`, `render`, `presets`...) khiến `sync_contract_check.py --report-core-drift` trả `0` drift; `schema_json_for_kind("builder")` trả schema cho `BuilderDocument` V1; `ai_docs_markdown()` có mục hướng dẫn súc tích về 54 core blocks và workflow `list_blocks` → `get_block_schema` → `patch_page_blocks`.
  3. `build_outline` (`agent_ops.rs`) hiển thị rõ tóm tắt cho `core/button`, `core/list`, `core/menu`, `core/contact-form`, `core/template-part`, `core/text`, `core/badge`, `core/testimonial`.
  4. `node cms/scripts/check-i18n.mjs --strict`, `python3 cms/scripts/check-plans.py`, `python3 .agents/scripts/check-agent-artifacts.py`, `sync_contract_check.py --report-core-drift`, và bài E2E Chrome `cms/scripts/universal_builder_blocks_e2e.py` pass với `0` lỗi / `0` drift.
- **Verification:** Chạy trọn bộ Tầng 1 và `cms/scripts/universal_builder_blocks_e2e.py` theo mục `Verification Plan` bên dưới.
- **Rollback:** Hoàn tác MCP digest/tools/resources, `schemas.rs`, `agent_ops.rs`, `cms/l10n/`, skills/kit và script E2E về trạng thái cuối `S04`.

---

### Verification Plan

#### Tầng 0 (Giữa các Slice trung gian `S01..S04`)
```bash
python3 cms/scripts/run-tests.py --check
```
*(Khi `S01` sửa `cms/admin/`: chạy thêm `npm --prefix cms/admin run typecheck`.)*

#### Tầng 1 (Chạy một đợt sau khi hoàn tất `S05`, trước Bước 6 báo cáo Owner)
```bash
npm --prefix cms/admin run build:public-tailwind
npm --prefix cms/admin run build:public-tailwind-runtime
npm --prefix cms/admin run typecheck
npm --prefix cms/admin run build
node cms/scripts/check-i18n.mjs --strict
python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
python3 .agents/scripts/check-agent-artifacts.py
python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --report-core-drift --json
python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test
cargo fmt --manifest-path cms/Cargo.toml --all --check
cargo test --manifest-path cms/Cargo.toml -p opendash-core
cargo test --manifest-path cms/Cargo.toml -p opendash-server --lib page::
cargo test --manifest-path cms/Cargo.toml -p opendash-server --lib storage::page::
cargo test --manifest-path cms/Cargo.toml -p opendash-server --lib storage::entries::
cargo test --manifest-path cms/Cargo.toml -p opendash-server --lib l10n::metadata_benchmark_tests
cargo test --manifest-path cms/Cargo.toml -p opendash-server --lib template_sec::
RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml -p opendash-server --test builder
python3 cms/scripts/run-tests.py --changed
git diff --check
```
- **Chrome Playwright E2E cô lập (`cms/scripts/universal_builder_blocks_e2e.py` — cổng động & site root tạm):**
  - **Kịch bản tích cực (CUJ 1–4):** Dark/Warm `design_tokens` + `_design_tokens_override` trên public, Archive, 404 và Studio Preview; Landing SaaS (`core/badge`, `core/stats`, `core/testimonial`, `core/logo-strip`, `core/feature-list`, sticky header `core/site-brand` + `core/menu`) qua 4 viewport `1440×900`, `1024×768`, `390×844`, `320px` (`0` tràn ngang, `0` lỗi CSP/console); `core/list` `query_mode: "manual"` mixed CPT trên ngôn ngữ gốc & bản dịch `vi`; và MCP HTTP/stdio `list_blocks`, `get_block_schema`, `schema_get("builder")`, `opendash://blocks/digest`, `get_page_outline`.
  - **Kịch bản phủ định (Negative / Security Tests):** Từ chối hoặc lọc an toàn URL `javascript:`/`data:` qua `core/button` `option_key` & từ chối khóa `_design_tokens_override` / private options; loại bỏ tuyệt đối bài `draft`, `trashed`, CPT private, và bài ở locale tắt khỏi `core/list` `manual`; từ chối `core/list` / `core/contact-form` trong `patterns/*.json`; giữ `get_block_schema` tôn trọng ngưỡng `<= 20` IDs.

#### Tầng 2 (Theo đợt gom release)
- `python3 cms/scripts/run-tests.py --group all --release` *(chạy theo đợt release định kỳ, không bắt buộc trong từng Feature PR).*
