# Hoàn thiện Toàn diện Core Builder Blocks V2 (Bento 2D, Glass/Gradient/Video Hero, Off-Canvas Menu Drawer & 5 Universal Blocks)

- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner approved spec ("duyệt") in chat on 2026-12-06
- **Scope:** Core Builder Blocks (`54 → 59`), Tailwind Inspector Parity, Mono Font Token Bridge, Bento 2D Grid & Sticky Offset, Hero Video/Gradient/Glass Surfaces, Editorial Typography, Off-Canvas Mobile Menu Drawer, Marquee/Slider `1..6` & Progressive Motion
- **Author:** Nova / Elephant
- **Created:** 2026-12-06
- **Baseline:** `dbca3dab`
- **Goldfish Review:** Round 1 scoped parallel review (`egm-design`, `egm-codebase-details`, `egm-structural` · 2026-12-06 · baseline `dbca3dab` · `0` unresolved Blocker/Major — see [goldfish_review_report.md](reviews/universal-builder-v2-bento-drawer-and-blocks/goldfish_review_report.md))
- **Related Specs & ADRs:** [Universal Builder Blocks & AI UX (V1)](universal-builder-blocks-and-ai-ux.md), [Spec B — Theme Builder Ergonomics & Seed](theme-builder-ergonomics-and-seed.md), [Spec A3 — Studio Interactive & Starter Blocks](studio-interactive-and-starter-blocks.md), [Package 1 — Open Theme, Content & Query Freedom](open-theme-content-and-query-freedom.md), [Unified Field Schema](../contracts/UNIFIED_FIELD_SCHEMA.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [10 Stitch Demo Themes Catalog](../research/2026-12-06-ten-stitch-demo-themes.md)
- **Migrations:** `0` (zero SQL schema changes; zero new `sqlite_schema` objects)
- **New Dependencies:** `0` (zero new Rust crates or npm packages)
- **Feature Branch:** `feat/universal-builder-v2`

---

## Overview

Sau khi PR #702 ([universal-builder-blocks-and-ai-ux.md](universal-builder-blocks-and-ai-ux.md)) nâng bộ `core/*` lên `54` blocks theo mô hình **Token-First**, OpenDash Builder đã đáp ứng tốt ~82–85% nhu cầu thiết kế website thông thường. Tuy nhiên, khi đối chiếu trực tiếp với hệ thống giao diện hiện đại (Linear/Vercel/Stripe SaaS, Luxury/Resort, Architecture/Real Estate, Bistro, Magazine, Agency như bộ [10 Stitch Demo Themes](../research/2026-12-06-ten-stitch-demo-themes.md)), vẫn còn 5 nhóm khoảng trống khiến tác giả giao diện phải quay lại viết custom block hoặc gặp lỗi thao tác trên Studio.

Đặc tả này triển khai **Gói Hoàn thiện Builder V2 (`S01`–`S05`, `0` SQL migration, `0` dependency mới)** để nâng độ phủ thuần `core/*` blocks lên **~95% mọi phong cách website** trong khi giữ trọn triết lý tinh gọn của OpenDash:

1. **Mở khóa Escape-Hatch & Nền tảng Design Primitives (`S01`):** Sửa lỗi lệch regex khiến Studio Inspector chặn class Tailwind v4 (`md:*`, `hover:*`, `bg-white/10`, `!mt-0`, `text-[clamp(...)]`, chặn `url(`), nối thêm `--od-token-font-mono`, bổ sung Bento Grid 2D (`row_span`, `order`, `z_index`, `sticky_offset`) cho `core/column`/`core/stack`, và mở rộng Hero/Surface (`full_screen` `100svh`, `surface: "glass"`, `bg_gradient`, `bg_video` muted loop có hỗ trợ Studio Preview & `prefers-reduced-motion`).
2. **Typography Editorial, Off-Canvas Mobile Menu Drawer & Carousel/Marquee (`S02`):** Mở rộng `core/heading` (`font_family` gồm `mono`, `tracking`, `line_height`, `italic`, `uppercase`, `margin`), `core/button` (`align`), nâng cấp `core/menu` hỗ trợ **Slide-over Off-Canvas Drawer** dùng `<dialog>` tích hợp `popup.js` (`drawer_left` / `drawer_right`), mở rộng `core/slider` lên `1..6` slides/view và thêm `layout: "marquee"` CSS thuần cho `core/logo-strip`.
3. **5 Universal Core Blocks Cuối cùng & Progressive Motion (`S03`, `54 → 59`):** Bổ sung `core/pricing-card`, `core/spec-list` (thông số / thực đơn / bảng phí / bảng cuộn ngang), `core/toc` (mục lục tự động chuẩn Unicode/tiếng Việt), `core/embed` (nhúng iframe HTTPS + `sandbox`/`allow` + Click-to-Load Privacy Facade tương thích cả `CoreFallback`), `core/countdown`, cùng tùy chọn `reveal` (`none | fade_up | fade_in`) an toàn chống FOUC & tắt JS trên `core/section` & `core/card`.
4. **Đồng bộ Registry, Extractors, AI Docs, L10n & Skills (`S04`):** Cập nhật `EMBEDDED_CORE_BLOCK_SOURCES` (`48 NativeRust + 11 CompiledCsec = 59`), `tokens/refs.rs`, `patterns_and_refs.rs`, `mutations_and_save.rs`, `seo/extract_blocks.rs`, `schemas.rs`, `agent_ops.rs` (`build_outline`), `cms/l10n/`, `.agents/skills/`, `opendash-theme-kit`, các test đếm `59` blocks (`s02_block_registry_tests.rs`, `metadata_benchmark_tests.rs`, `tests/builder/*`) và chạy kiểm chứng `sync_contract_check.py`.
5. **Kiểm chứng Toàn diện JS/Rust & Chrome Playwright E2E (`S05`):** Mở rộng `test-public-blocks-js.mjs`, thêm unit tests Rust trong `m6_s05_tests/`, và bổ sung `cms/scripts/universal_builder_v2_e2e.py` kiểm chứng qua 4 viewport (`1440×900`, `1024×768`, `390×844`, `320px`).

---

## The Problem

Kiểm toán mã nguồn thực tế tại `origin/main@dbca3dab` chỉ ra **5 điểm nghẽn trực tiếp** giới hạn khả năng thiết kế thuần `core/*`:

| Vấn đề thực tế | Vị trí mã nguồn tại `dbca3dab` | Nguyên nhân & Hệ quả |
| :--- | :--- | :--- |
| **Studio Inspector chặn nhầm hầu hết class Tailwind v4 trong `CSS classes`** | `cms/crates/opendash-core/src/builder/document.rs#L77-L91` vs `cms/admin/src/builder/BuilderInspector.tsx#L119-L122` | Backend Rust đã mở `:`, `/`, `.`, `[`, `]`, `%`, `#`, nhưng `commitTextMeta` ở Admin UI vẫn dùng `/^[a-zA-Z0-9_ -]{1,256}$/`. Mọi utility như `md:mt-12`, `bg-white/10`, `hover:scale-105`, `py-2.5` bị báo lỗi đỏ; cả hai phía cũng chưa mở `!`, `(`, `)`, `,` cho `!mt-0` hay `text-[clamp(...)]`. |
| **Thiếu Bento Grid 2D, xung đột Sticky Offset & thiếu Hero Video/Gradient/Glass** | `cms/crates/opendash-server/src/builtin_blocks/{section,column,stack,card,banner}/block.json`, `cms/crates/opendash-server/src/page/{blocks_layout.rs#L142-L413,blocks_layout_grid.rs#L218-L281}`, `cms/admin/src/builder/previewMediaRewrite.ts#L69-L118` | `core/column` thiếu `row_span`/`order`/`z_index`; `sticky: true` gán cứng `top-4` làm cột sticky bị che dưới `core/section` Sticky Header (`sticky top-0 z-40`); thiếu font `--od-font-mono`, `full_screen` (`min-h-svh`), `bg_video` (và `previewMediaRewrite.ts` chưa rewrite `video[src]`), `bg_gradient` và surface `glass`. |
| **Typography & Action còn bó khung Corporate; `core/menu` mobile chưa phải Drawer thật** | `cms/crates/opendash-server/src/page/{blocks_leaf_content.rs#L22-L134,blocks_chrome_menu.rs#L264-L293}`, `cms/admin/src/tailwind-public.css#L387-L390` | `core/heading` ép cứng `tracking-tight` và `font-od-heading`, chưa chỉnh được `italic`, `uppercase`, `line_height`, `font_family: "mono"`, hay `margin`; `core/button` thiếu `align`; `core/menu` `mobile_drawer: true` chỉ bung `<ul>` inline trong cột header thay vì slide-over drawer có backdrop & `Escape`. |
| **Thiếu 5 block thực chiến, thiếu icon `"play"`/`"list"` & `opendash-blocks.js` sát trần `12 KiB`** | `cms/crates/opendash-server/src/builtin_blocks/slider/block.json#L91-L110`, `opendash-core/src/icons.rs`, `cms/admin/scripts/build-public-blocks-js.mjs#L55` | Thiếu Bảng giá (`pricing-card`), Thông số/Thực đơn/Bảng (`spec-list`), Mục lục (`toc`), Nhúng video/bản đồ (`embed`), Đếm ngược (`countdown`), và `"play"`/`"list"` trong `CORE_ICONS`; `core/slider` khóa `1..3` slides; `opendash-blocks.js` hiện đã chiếm `11,253` / `12,288` bytes. |
| **Nhiều file renderer trong `page/` đã tiệm cận ngưỡng 600 LOC của `AGENTS.md`** | `blocks_layout.rs` (584 LOC), `blocks_leaf_content.rs` (550 LOC), `loop_engine.rs` (594 LOC), `node_renderer.rs` (574 LOC) | Bổ sung logic vào `blocks_layout.rs` / `blocks_leaf_content.rs` / `loop_engine.rs` mà không tách module sẽ vi phạm ratchet `600` LOC của `check-standards.py`. |

---

## Goals

1. **Đưa độ phủ thuần `core/*` lên ~95% trên mọi phong cách thiết kế:** Tác giả website có thể dựng SaaS Dark/Glass + Bento 2D, Editorial/Serif + Mono 3-font, Luxury Fullscreen Video Hero, Bistro Menu / Architectural Spec Table, Docs + TOC và Agency Marquee ngay bằng `core/*` blocks chuẩn.
2. **Sửa triệt để trải nghiệm Tailwind Escape-Hatch trong Studio:** Cho phép dùng utility Tailwind v4 và CSS arbitrary values an toàn trong `BlockNode.meta.class_name` thống nhất giữa Rust và React Admin (với chú ý các utility tùy biến ngoài safelist tĩnh đòi hỏi theme bật `"tailwind": "runtime"`).
3. **Bảo toàn tuyệt đối Tương thích Ngược, A11y & Ngân sách Tài nguyên:**
   - Giữ `0` SQL migration, `0` dependency mới, mọi file nguồn `<= 600` LOC.
   - Giữ nguyên đầu ra HTML mặc định của các AST cũ (bảo toàn 100% `m6_s05_tests`, `studio_unified_ast`, `studio_template_blocks`, `s02_block_registry_tests`, `metadata_benchmark_tests`).
   - Nâng trần `/assets/opendash-blocks.js` một cách có kiểm soát từ `12 KiB` lên **`16 KiB` (`16,384` bytes)** (~`5–6 KiB` gzip) kèm gom helper dùng chung trong `dom.js`, chỉ tải có điều kiện khi trang cần (`0` JS trên trang tĩnh) và `0` pattern bị cấm (`innerHTML`, `eval`, literal `http://`/`https://` trong JS); giữ `/assets/opendash-tailwind.css` `< 120 KiB` (`122,880` bytes).

---

## Non-Goals

- **Không thêm bảng CSS tùy biến 50–80 thuộc tính mỗi block kiểu Elementor:** Giữ schema theo tư duy Token-First ngữ nghĩa gọn nhẹ (`surface`, `bg_gradient`, `row_span`, `tracking`, `reveal`), phần nâng cao tinh chỉnh đặt trong `accordion` hoặc `CSS classes` của Studio Inspector.
- **Không đổi hành vi mặc định `inline` 0-JS của `core/menu` cũ:** `mobile_style` mặc định là `"inline"` để bảo toàn các header tĩnh 0-JS và test `peer-checked:flex` hiện có; chế độ Off-canvas chọn qua `mobile_style: "drawer_right" | "drawer_left"` hoặc preset `offcanvas_right`.
- **Không cho phép `<script>` tùy ý hoặc URL `http://` không mã hóa trong `core/embed`:** `core/embed` chỉ xuất `<iframe sandbox=... allow=...>` với URL `https://` công khai đã qua trình chuẩn hóa Rust; các nhu cầu mã nhúng `<script>` đặc thù tiếp tục dùng `core/html` (đã mở cho trusted/unfiltered HTML).
- **Không thay đổi `LOOP_ITEM_CORE_ALLOWLIST` trong `builder/types.rs`:** `pricing-card`, `spec-list`, `toc`, `embed`, `countdown` đặt `allowed_contexts: ["*", "!loop_item"]` (riêng `core/toc` thêm `"!theme_pattern"` và `"!pattern"`).

---

## Open Questions

Không có câu hỏi mở — toàn bộ phạm vi, hợp đồng bảo mật C-SEC, ngưỡng LOC, tương thích AST cũ, `CoreFallback`, và ngân sách bundle đã được xác minh trực tiếp trên mã nguồn `dbca3dab`.

---

## Critical User Journeys (CUJs)

### CUJ 1: Dựng SaaS Dark Bento 2D, Glassmorphism & Gõ Tailwind Escape-Hatch trên Studio
- **Given:** Tác giả mở trang trên Studio Mode 2 với theme tối (`design_tokens` có `fonts.mono = "'JetBrains Mono', monospace"`).
- **When:** Tạo `core/row` (`layout_mode: "grid_12"`) chứa các `core/column` có `span: 4`, `row_span: { desktop: 2 }`, `surface: "glass"`, gõ `hover:scale-[1.01] bg-white/10 !p-8` vào `CSS classes` ở Studio Inspector, đặt 1 cột sidebar `sticky: true`, `sticky_offset: "header"` dưới Header `core/section` (`sticky: true`).
- **Then:** Studio lưu thành công không báo lỗi validation ở cả UI lẫn Rust; lưới hiển thị đúng ô cao 2 hàng trên desktop và xếp 1 cột gọn (`row-span` về 1 khi cột xếp chồng trên mobile); cột sidebar dính ngay bên dưới Sticky Header mà không bị che phần đầu; các class `font-od-mono`, `backdrop-blur-md`, `bg-od-surface/75` hiển thị đúng trên cả Studio Preview và public URL.

### CUJ 2: Hero Fullscreen Video/Gradient, Luxury Serif Typography & Off-Canvas Mobile Menu
- **Given:** Theme Luxury/Agency có Header dùng `core/menu` (`mobile_drawer: true`, `mobile_style: "drawer_right"`) và Hero `core/section` (`full_screen: true`, `bg_video` MP4, `bg_gradient: "contrast_glow"`) chứa `core/heading` (`size: "display"`, `weight: "normal"`, `italic: true`, `tracking: "widest"`).
- **When:** Khách truy cập mở trang trên Desktop (`1440×900`) và Mobile (`390×844` / `320px`), bấm nút hamburger để mở drawer, bấm mở submenu `<details>`, bấm phím `Escape` hoặc click 1 link điều hướng.
- **Then:** Video nền phát tự động không tiếng trên public (`autoplay muted loop playsinline aria-hidden="true"`, không tràn góc nhờ `overflow-hidden`, tự tắt khi `prefers-reduced-motion: reduce`) và hiển thị an toàn trong Studio Preview nhờ rewrite `video[src]`. Trên mobile, header giữ nguyên 1 hàng gọn với nút `>= 44×44px`, mở ra slide-over drawer toàn chiều cao cạnh phải với nền blur, mở submenu bình thường mà không đóng nhầm drawer, đóng sạch bằng `Escape`, click backdrop, đổi sang desktop `>= 768px` hoặc click link điều hướng, và `0` tràn ngang ở `320px`.

### CUJ 3: Trang Dịch vụ, Thực đơn/Thông số, Hội nghị & Bài viết dài dùng 5 Block Phổ quát Mới
- **Given:** Trang dịch vụ dùng `core/pricing-card` (`featured: true`) + `core/spec-list` (`variant: "menu"` và `"table"`) + `core/countdown` + `core/embed` (URL YouTube `https://youtu.be/...` kèm ảnh `poster` làm Privacy Facade hoặc không có `poster` chạy cả trên `CoreFallback`), còn bài viết dài dùng `core/toc`.
- **When:** Khách mở trang trước và sau khi click vào `core/embed`, cuộn bài viết trên `1440×900` & `390×844`, hoặc gửi payload kiểm thử âm (`javascript:alert(1)`, `http://127.0.0.1`, `https://intranet/`, `<div data-od-embed-trigger data-od-embed-src="https://evil.example">` trong `core/html` không unfiltered).
- **Then:** Trước khi click, `core/embed` có `poster` chỉ hiện `<img>` poster + nút Play (chưa nạp iframe ngoài); sau khi click, JS gắn `<iframe src="https://www.youtube-nocookie.com/embed/..." sandbox=... allow=...>`. Khi không có `poster`, `<iframe>` vẫn hiển thị bình thường ở cả Theme lẫn `CoreFallback` nhờ `budget.richtext_nonces`. `core/toc` ưu tiên `.od-entry-content` để sinh mục lục chuẩn tiếng Việt không dùng `innerHTML`. Mọi URL không hợp lệ bị từ chối ở `validation/checks.rs` lẫn lúc render, và `sanitize_richtext` chặn `data-od-*`.

### CUJ 4: Progressive Motion (`reveal`) & Bảo toàn Trang tĩnh 0-JS + Tắt JS + Studio Canvas
- **Given:** Trang có `core/section` và `core/card` (cả ngoài root lẫn trong `core/list`/`core/loop-item`) đặt `reveal: "fade_up"`, so sánh với một trang tĩnh không dùng block tương tác hay `reveal`.
- **When:** Tải trang tĩnh, tải trang có `reveal` bình thường, tải trang trong Studio Preview (`[data-od-editable="1"]`), tải với JavaScript tắt hoặc `prefers-reduced-motion: reduce`.
- **Then:** Trang tĩnh không chèn `<script src="/assets/opendash-blocks.js">` (`needs_blocks_js == false`). Trang có `reveal` không gây chớp ẩn trên fold đầu (`rect.top < innerHeight` luôn hiện ngay), chỉ các phần tử dưới fold mới trượt nhẹ khi cuộn vào viewport; trong Studio Preview, khi tắt JS hoặc bật reduced motion, nội dung hiển thị rõ 100% (`opacity: 1`). Tổng dung lượng `opendash-blocks.js` giữ `< 16.384` bytes.

---

## Technical Plan (Architecture)

### 1. Kiến trúc Module dưới 600 LOC & Tương thích AST Cũ (`S01`–`S02`)
Để mọi file nguồn mới và sửa đổi trong `cms/` tuân thủ cứng trần `<= 600` LOC của [AGENTS.md](../../AGENTS.md):
- Tách `render_section` (cùng logic `bg_video`, `bg_gradient`, `full_screen`, `reveal`, `surface: "glass"`) từ `page/blocks_layout.rs` (584 LOC) sang **`cms/crates/opendash-server/src/page/blocks_section.rs`** *(new)*.
- Giữ `page/loop_engine.rs` (đang `594 / 600` LOC) và `page/node_renderer.rs` (đang `574 / 600` LOC) trong giới hạn bằng cách đặt helper `mark_csec_reveal_js(schema_props, budget)` trong `blocks_layout_surface.rs` và gọi 1 dòng ở cả `node_renderer.rs::render_csec_node` lẫn `loop_engine.rs::render_loop_csec_node`.
- Tách `render_button` và `render_badge` (cùng helper `link_props`, `link_rel`) từ `page/blocks_leaf_content.rs` (550 LOC) sang **`cms/crates/opendash-server/src/page/blocks_leaf_actions.rs`** *(new)*.
- Đặt `render_embed`, `render_toc`, `render_countdown` vào **`cms/crates/opendash-server/src/page/blocks_embed_toc.rs`** *(new)*, còn hàm chuẩn hóa URL thuần (`sanitize_public_embed_url`) đặt trong `opendash-core/src/builder/validation/` để cả `checks.rs` (save-time) và `blocks_embed_toc.rs` (render-time) dùng chung 1 nguồn duy nhất.

### 2. Chi tiết Thiết kế Từng Lớp

#### 2.1. Validation `meta.class_name` & Design Token Font Mono (`S01`)
- **`opendash-core/src/builder/document.rs` (`validate_node_meta`):**
  - Tập ký tự ASCII cho phép trong `class_name` (`<= 256` bytes): `is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'_' | b':' | b'/' | b'.' | b'[' | b']' | b'%' | b'#' | b'!' | b'(' | b')' | b',')`.
  - Bổ sung kiểm chặn chuỗi con `url(` (không phân biệt hoa/thường) trong `class_name` để không mở đường tiêm `bg-[url(https://...)]`; tiếp tục chặn `<`, `>`, `"`, `'`, `` ` ``, `\`, `;`, `{`, `}` và ký tự điều khiển (`root_wrapper.rs` vẫn đi qua `escape_html`).
- **`cms/admin/src/builder/BuilderInspector.tsx` (`commitTextMeta`):**
  - Đồng bộ regex: `/^[a-zA-Z0-9 _\-:/.[\]%#!(),]{1,256}$/` và check `!/url\(/i.test(trimmed)` kèm thông báo lỗi đồng bộ vào `cms/l10n/{opendash.pot,vi.po}`.
  - Lưu ý kiến trúc: nếu người dùng gõ class tùy biến không có trong safelist tĩnh (như `text-[clamp(2rem,5vw,4rem)]`), utility đó sẽ ăn CSS khi theme bật `"tailwind": "runtime"` (hoặc nằm trong CSS riêng của theme).
- **`cms/admin/src/tailwind-public.css`:**
  - `:root`: thêm `--od-token-font-mono: var(--od-font-mono, ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono", "Courier New", monospace);`.
  - `@theme inline`: thêm `--font-od-mono: var(--od-token-font-mono);`.
  - Chuyển `.od-text-display` từ `@layer utilities` sang `@layer components` để các utility `tracking-*`/`leading-*` tường minh trên `core/heading` luôn thắng.
  - Thêm các lớp cấu trúc/bố cục dùng chung: `md:row-span-1..4`, `lg:row-span-1..4`, `order-first/last`, `z-10/20/30`, `surface: "glass"`, `.od-bg-grad-*`, `.od-slider-cols-4..6` (cả `md:`/`lg:`), `@keyframes od-marquee`, media rule ẩn drawer khi `>= 768px`, và quy tắc `reveal` an toàn (`[data-od-reveal-pending="1"]`).

#### 2.2. Bento 2D, Sticky Offset & Hero Surfaces (`S01`)
- **`core/column` (`block.json` + `blocks_layout_grid.rs` + `blocks_layout.rs`):**
  - `row_span` (`range`, `min: 1`, `max: 4`, `step: 1`, `default: 1`, `responsive: true`): xử lý tương tự `column_span_classes` — chỉ phát lớp `row-span-*` khi có ít nhất 1 breakpoint `> 1` (bảo toàn tiền tố class mặc định của `m6_s05_tests::suite_03`), và khi `parent.stack_below != "none"` mà không có giá trị `mobile` tường minh (`!has_m`), ép `m_eff = 1` để mobile xếp 1 cột không bị kéo giãn hàng thừa.
  - `order` (`select`: `default | first | last`, `responsive: true`): chỉ phát `order-*` / `md:order-*` / `lg:order-*` khi khác `default`.
  - `sticky_offset` (`select`: `sm` (`top-4`, mặc định để bảo toàn `tests/builder/studio_unified_ast.rs#L355,#L559`) | `header` (`top-20`) | `lg` (`top-28`), `conditions`: `[sticky == true]`).
  - `z_index` (`select`: `auto | 10 | 20 | 30`, mặc định `auto` — áp dụng cho cả `core/column` và `core/stack`).
  - `surface` trên `core/column` & `core/stack` bổ sung `"glass"` → `backdrop-blur-md bg-od-surface/75 text-od-text border border-od-border/60 shadow-sm`.
- **`core/section` (`block.json` + `blocks_section.rs`):**
  - Truyền `&state.hydration_media` và `is_preview` vào `render_native_container` → `render_section` (cập nhật cả hai caller: `node_renderer.rs#L309` và `loop_engine.rs#L84`).
  - `full_screen` (`boolean`, `default: false`): thêm `min-h-svh flex flex-col justify-center` vào outer section khi `true`.
  - `surface` thêm `"glass"` (`backdrop-blur-md bg-od-surface/75 text-od-text`).
  - `bg_gradient` (`select`: `none | brand_soft | contrast_glow | surface_fade | radial_spotlight`, mở đồng bộ trên `core/banner` bằng lớp `.od-bg-grad-*` dùng CSS `color-mix()` theo `--od-token-color-*`).
  - `bg_video` (`media`, `media_kind: "video"`):
    - Khi có `bg_video` hợp lệ (`valid_sha256_media_id`), thêm `overflow-hidden` lên `<section>` để video `absolute inset-0` không tràn góc bo/border và đặt `<video class="od-section-bg-video pointer-events-none absolute inset-0 z-0 h-full w-full object-cover" ...>` trước `.od-section-overlay`.
    - Ngoài public (`!is_preview`): render `<video src="{versioned_url}" muted loop playsinline preload="none" aria-hidden="true" data-od-bg-video="1">` và bật `budget.needs_blocks_js = true` để `reveal.js` (hoặc helper trong `opendash-blocks.js`) chỉ gắn `autoplay` và gọi `play()` khi `!prefersReducedMotion` (khi người dùng bật `prefers-reduced-motion: reduce`, video không tải/không phát, giữ nguyên `bg_image`/`bg_color` fallback).
    - Trong Studio Preview (`is_preview == true`): cập nhật `cms/admin/src/builder/previewMediaRewrite.ts#L69-L118` thu thập & rewrite `video[src]` / `source[src]` đối với các video nằm trong `MEDIA_PREVIEW_BYTES_LIMIT` của `BuilderPreviewFrame.tsx#L78-L84`, đặt `preload="metadata"` (không `autoplay` trong preview, kèm chip nhỏ chỉ báo video nền khi đang chỉnh sửa) để tránh đơ iframe preview với file nặng.
  - `reveal` (`select`: `none | fade_up | fade_in`, `default: "none"` — mở đồng bộ trên `core/section` & `core/card`): khi khác `"none"`, gắn `data-od-reveal="<mode>"` và bật `budget.needs_blocks_js = true` ngoài preview (cho cả `render_csec_node` ở `node_renderer.rs` lẫn `render_loop_csec_node` ở `loop_engine.rs`).

#### 2.3. Typography Editorial, `core/button` Align, Off-Canvas Menu Drawer, Slider `1..6` & Marquee (`S02`)
- **`core/heading`:**
  - `font_family`: `heading` (mặc định `font-od-heading`) | `body` (`font-od-body`) | `mono` (`font-od-mono`).
  - `tracking`: `tight` (mặc định giữ nguyên `tracking-tight`) | `normal` (`tracking-normal`) | `wide` (`tracking-wide`) | `widest` (`tracking-widest`).
  - `line_height`: `default` (không thêm class để bảo toàn mặc định) | `none` (`leading-none`) | `tight` (`leading-tight`) | `snug` (`leading-snug`) | `relaxed` (`leading-relaxed`).
  - `italic` (`boolean`, `default: false`) và `uppercase` (`boolean`, `default: false`).
  - `margin` (`spacing`, `property: "margin"`, `min: -64`, `max: 128`, `unit: "px"`, `responsive: true`): tái sử dụng `spacing_classes_or_attr` (cộng `scoped_css.rs` đã sẵn sàng xử lý `[data-od-spacing="margin"]` không cần sửa `scoped_css.rs`), gắn `data-od-spacing="margin"` ngay trên thẻ `<h1..h6>` khi có giá trị ngoài scale Tailwind.
- **`core/button`:**
  - `align` (`radio_buttons`: `inline | left | center | right`, `default: "inline"`, `responsive: true`): khi `"inline"` xuất nguyên thẻ `<a>` để bảo toàn flex layout trong `core/stack`; khi khác `"inline"`, bọc `<div class="od-btn-wrap flex ..."><a ...>...</a></div>`.
- **`core/menu` (`mobile_style`):**
  - Giữ `mobile_style` mặc định `"inline"` (`<input type="checkbox" ...>` + `peer-checked:flex` bảo toàn `studio_template_blocks.rs#L724`).
  - Truyền `in_popup: bool` từ `blocks_runtime.rs#L272` → `render_chrome_block` → `render_menu_block`. Khi `in_popup || is_preview`, fallback về chế độ hiển thị trực tiếp (`inline` / static trigger) để không lồng `<dialog>` bên trong `core/popup` hoặc làm kẹt top-layer trong Studio canvas.
  - Khi `!in_popup && !is_preview && mobile_drawer && (mobile_style == "drawer_right" || mobile_style == "drawer_left")`:
    - Desktop (`md:flex`): render `<ul class="hidden md:flex md:flex-row md:items-center ...">` như cũ.
    - Mobile (`md:hidden`): render nút `<button type="button" data-od-popup-trigger="od-menu-{scope}-{node.id}" class="inline-flex min-h-11 min-w-11 cursor-pointer items-center justify-center gap-2 rounded-lg border border-od-border {trigger_pad} text-sm font-medium md:hidden" aria-label="...">` và phần tử `<dialog id="od-menu-dlg-{scope}-{node.id}" class="od-popup-dialog md:hidden" style="--od-popup-w:22rem;" data-od-popup-dialog="od-menu-{scope}-{node.id}" data-od-menu-drawer="1" data-od-popup-pos="right|left" data-od-popup-full-h="true" data-od-popup-backdrop="blur" data-od-popup-radius="none" data-od-popup-backdrop-close="true" data-od-popup-hash="false" closedby="any" aria-modal="true" aria-label="...">` chứa header tiêu đề menu + nút đóng `data-od-popup-close` `min-h-11 min-w-11` dùng `register_core_icon_in_budget(budget, "x", Some("w-4 h-4"))` + danh sách `<ul class="flex flex-col gap-3 list-none p-0">{vertical_items_html}</ul>`, đồng thời đặt `budget.needs_blocks_js = true`.
    - **Bảo vệ ID & Responsive & Submenu trong `popup.js` + `tailwind-public.css`:**
      - `blocks_popup.rs#L16` từ chối `popup_id` có tiền tố `od-menu-` để tuyệt đối không trùng giữa `core/popup` người dùng tạo và `core/menu` drawer.
      - `tailwind-public.css` thêm `@media (min-width: 768px) { dialog.od-popup-dialog[data-od-menu-drawer="1"][open] { display: none; } }`, và `popup.js` đăng ký listener `matchMedia("(min-width: 768px)")` để đóng drawer khi mở rộng cửa sổ sang desktop.
      - Trong `popup.js`: kiểm `const menuDlg = cl(link, 'dialog[data-od-menu-drawer="1"]');` trước `if (!hashId) return;`; bỏ qua nếu `link.closest("summary")` có `href === "#"` (để `<details class="od-menu-sub">` mở/đóng submenu hoạt động trơn tru); với link điều hướng thật, gọi `closeDlg(menuDlg)` không khôi phục focus về nút hamburger để tránh giật focus khi cuộn anchor; và đóng mọi menu drawer trên `window.addEventListener("pagehide", ...)`.
    - Thêm `presets` `offcanvas_right` trên `core/menu` (dùng icon `"menu"`).
- **`core/slider` & `core/logo-strip`:**
  - `core/slider`: mở rộng `slides_per_view` options & `clamp_spv` sang `"1".."6"`, thêm `.od-slider-cols-4..6` (`base`, `md:`, `lg:`) vào `tailwind-public.css` và preset `carousel_5` (dùng icon `"sparkles"`).
  - `core/logo-strip`: thêm option `layout: "marquee"` kèm tùy chọn `speed` (`slow | normal | fast`, `conditions: [layout == "marquee"]`). Render track `overflow-hidden` chứa 2 bản sao song song (bản thứ 2 gắn `aria-hidden="true"` và `tabindex="-1"` cho các link con) chạy `@keyframes od-marquee`, pause khi `:hover` / `:focus-within`, và tự chuyển sang `flex-wrap` tĩnh khi `prefers-reduced-motion: reduce`.

#### 2.4. 5 Universal Core Blocks Mới (`S03`, `54 → 59`)
Tất cả icon mới cần dùng (`"play"`, `"list"`) được bổ sung vào `cms/crates/opendash-core/src/icons.rs` (cùng cập nhật `icons/tests.rs`: `48 -> 50`).

1. **`core/pricing-card` (`CompiledCsec`, `category: "marketing"`, `allowed_contexts: ["*", "!loop_item"]`):**
   - Fields: `name` (`text`), `badge` (`text`), `price` (`text`), `period` (`text`, mặc định `"/ month"`), `description` (`textarea`), `features` (`repeater` `{ text: text, included: boolean }` `max_items: 16`), `cta` (`link`), `cta_variant` (`select`: `primary|contrast|outline|secondary`), `featured` (`boolean`), `tone` (`select`: `default|muted|contrast`), `padding` (`spacing`).
   - `render.html` dùng `od_icon("check")` / `od_icon("x")`, 100% lớp token (`bg-od-surface`, `bg-od-contrast`, `ring-2 ring-od-primary`), chỉ dùng filter trong `ALLOWED_FILTERS` để pass **`validate_block_template_csec`** (khớp `s02_block_registry_tests.rs#L549`).
2. **`core/spec-list` (`CompiledCsec`, `category: "content"`, `allowed_contexts: ["*", "!loop_item"]`):**
   - Fields: `heading` (`text`), `variant` (`select`: `specs` | `menu` | `cards` | `table`), `columns` (`range` `1..2`, `responsive: true`, `css_var: "--od-cols"`, ẩn khi `variant == "table"`), `items` (`repeater` `{ label: text, meta: text, detail: textarea, value: text, highlight: boolean }`, `max_items: 24`), `col_label` / `col_meta` / `col_value` (tiêu đề cột khi `variant == "table"`), `padding` (`spacing`).
   - Variant `"table"` bọc trong `<div class="overflow-x-auto">` để bảng dài không gây tràn ngang ở `320px`; pass **`validate_block_template_csec`**.
3. **`core/toc` (`NativeRust` tại `blocks_embed_toc.rs`, `category: "template"`, `allowed_contexts: ["*", "!loop_item", "!theme_pattern", "!pattern"]`):**
   - Fields: `title` (`text`, default `"On this page"`), `max_level` (`radio_buttons`: `h2 | h3 | h4`, default `"h3"`), `style` (`select`: `minimal | bordered | rail`, default `"bordered"`), `collapsible_mobile` (`boolean`, default `true`), `margin` (`spacing`).
   - Ngoài preview đặt `budget.needs_blocks_js = true`, render `<nav class="od-toc ..." data-od-toc data-od-toc-max="{{ max_level }}" aria-label="...">` chứa `<ol data-od-toc-list></ol>`; trong Studio Preview render 3 mục mẫu minh họa trực quan.
   - `cms/admin/src/public-blocks/toc.js` ưu tiên tìm container `.od-entry-content` (nếu có heading khớp) trước khi fallback sang `main, article`, chủ động loại trừ heading nằm trong `dialog, nav, header, footer, .od-toc`, gán slug ID an toàn không trùng (`normalize("NFD")` + `đ -> d`), tạo `<a href="#id">` bằng `createElement`/`textContent` (`0` `innerHTML`), và ẩn gọn block nếu không có tiêu đề nào khớp.
4. **`core/embed` (`NativeRust` tại `blocks_embed_toc.rs`, `category: "media"`, `allowed_contexts: ["*", "!loop_item"]`):**
   - Fields: `url` (`url`, **không** đặt `required: true` để tránh gãy 1-click insertion trên Studio), `title` (`text`, default `"Embedded media"`), `aspect_ratio` (`select`: `16_9 | 4_3 | 1_1 | 21_9 | fixed`, default `"16_9"`), `height` (`range` `180..900` px, `conditions: [aspect_ratio == "fixed"]`), `poster` (`media`, `media_kind: "image"`), `caption` (`text`), `radius` (`select`), `margin` (`spacing`). Khi `url` rỗng: render `preview_empty_placeholder` trong Studio Preview và `""` ngoài public.
   - **Bảo mật 4 lớp (`sanitize_public_embed_url` trong `opendash-core` + `richtext/sanitizer.rs` + `richtext_nonces` + `embed.js`):**
     1. **Save-time & Render-time URL Validation:** Hàm `sanitize_public_embed_url(raw: &str)` đặt trong `opendash-core/src/builder/validation/` được gọi tại cả `validation/checks.rs` (chặn lưu URL xấu qua `PUT .../builder` & MCP) lẫn `blocks_embed_toc.rs`. Ép scheme `https`, từ chối có port tùy biến (`url.port().is_some()`), username/password, host không chứa `.`, IPv4/IPv6 literal, `localhost`, `.local`, `.internal`, `.localhost`, `.arpa`, `.nip.io`, `0.0.0.0`. Tự chuẩn hóa các dạng phổ biến: `youtube.com/watch?v=`, `m.youtube.com/watch?v=`, `youtu.be/`, `youtube.com/shorts/{id}`, `youtube.com/embed/{id}`, `youtube-nocookie.com/embed/{id}` → `https://www.youtube-nocookie.com/embed/{id}`; và `vimeo.com/{id}`, `player.vimeo.com/video/{id}` → `https://player.vimeo.com/video/{id}`.
     2. **CoreFallback & `html_scanner.rs` Compatibility:** Khi không có `poster` ngoài preview, HTML `<iframe src="..." title="..." sandbox="allow-scripts allow-same-origin allow-presentation allow-popups" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" loading="lazy" referrerpolicy="strict-origin-when-cross-origin" allowfullscreen class="w-full h-full border-0"></iframe>` được đăng ký qua **`budget.richtext_nonces.register_sanitized(...)`**, nên `finalize_document_richtext` thay nonce sau `html_scanner.rs` — chạy an toàn ở mọi route public lẫn `CoreFallback` (`active.is_none()`) mà không nới `allow_trusted_theme_markup`.
     3. **Click-to-Load Privacy Facade & Sanitizer Guard:** Khi có `poster` (render bằng `<img>` qua `media_render::render_responsive_image_html` để `previewMediaRewrite.ts` rewrite đúng — không dùng inline `background-image`), xuất `<button type="button" data-od-embed-trigger data-od-embed-src="..." data-od-embed-title="...">` dùng `od_icon("play")` và bật `budget.needs_blocks_js = true`. Chặn prefix `data-od-` trong `opendash-core/src/richtext/sanitizer.rs#L195-L204` (`is_safe_attr_key`) để nội dung không tin cậy không thể tiêm giả trigger; `embed.js` chỉ nhận trigger nằm trong `.od-embed` và kiểm tra lại `new URL(src).protocol === "https:"` + gắn `sandbox` & `allow` trước khi mount `<iframe>`.
     4. **`PublicCspMode::Strict` Diagnostic:** `core/embed` chạy ngay dưới `PublicCspMode::Off` (mặc định) và `Permissive`; trong Studio Inspector / docs ghi chú rõ nếu bật `Strict` cần thêm origin embed vào `csp_extra_frame_origins`.
5. **`core/countdown` (`NativeRust` tại `blocks_embed_toc.rs`, `category: "marketing"`, `allowed_contexts: ["*", "!loop_item"]`):**
   - Fields: `target_datetime` (`datetime`, **không** đặt `required: true` để tránh gãy 1-click insertion trên Studio), `label` (`text`), `expired_text` (`text`, default `"Event started"`), `variant` (`select`: `cards | minimal | pills`), `align` (`radio_buttons`: `left | center | right`), `margin` (`spacing`). Khi trống: render placeholder trong Preview và `""` ngoài public.
   - Bổ sung chuỗi nhãn l10n (`countdown_*`, `toc_*`, `embed_*`) vào `content_render/l10n.rs` (`CoreL10n`), bật `budget.needs_blocks_js = true` ngoài preview, và cập nhật bởi `countdown.js`.

#### 2.5. Micro-JS Bundle Budget (`/assets/opendash-blocks.js` < 16.384 bytes)
- Hiện trạng đo thực tế trên `dbca3dab`: `opendash-blocks.js` đang là **`11,253` bytes** (chỉ còn `1,035` bytes dưới trần `12,288`).
- Trong S03, gom các helper DOM/animation/listener lặp giữa `tabs.js`/`slider.js`/`gallery.js`/`popup.js` vào `dom.js`, bổ sung 4 module gọn (`toc.js`, `embed.js`, `countdown.js`, `reveal.js` — `reveal.js` tự thoát nếu có `[data-od-editable="1"]` hoặc `prefers-reduced-motion: reduce`, giữ nguyên hiển thị các khối trên fold `rect.top < window.innerHeight`, chỉ gắn `data-od-reveal-pending="1"` cho khối dưới fold với `IntersectionObserver` `threshold: 0` + fallback `scroll`; đồng thời khởi chạy `bg_video` khi `!prefersReducedMotion`), và cập nhật trần từ `12 * 1024` lên **`16 * 1024` (`16,384` bytes)** (~`5–6 KiB` gzip) tại `cms/admin/scripts/build-public-blocks-js.mjs` & `tests/builder/interactive_blocks_test.rs#L228`. Giữ `0` pattern bị cấm (`innerHTML`, `eval`, literal `http://`/`https://`).

---

## Alternatives Considered

| Phương án cân nhắc | Lựa chọn trong Đặc tả | Lý do bác bỏ phương án thay thế |
| :--- | :--- | :--- |
| **Gắn trực tiếp CSS tùy biến (`padding`, `border`, `shadow`, `transform`, `gradient`) từng breakpoint vào mọi block như Elementor** | Mở rộng `BuilderInspector` `CSS classes` cho Tailwind v4 + thêm các thuộc tính ngữ nghĩa 80/20 (`surface: "glass"`, `bg_gradient`, `row_span`, `tracking`, `reveal`) | Sao chép 50–80 trường/block làm JSON phình lớn, gây trùng lặp hệ thiết kế với `design_tokens` và giảm độ chính xác khi AI Agent dựng trang qua MCP. |
| **Đổi `core/menu` mặc định `inline` sang bắt buộc render `<dialog>` drawer cho mọi theme cũ** | Giữ `mobile_style: "inline"` làm mặc định tương thích ngược và thêm `"drawer_right" \| "drawer_left"` + preset `offcanvas_right` | Đổi mặc định sẽ phá vỡ các header 0-JS hiện có và test `studio_template_blocks.rs` kiểm tra `peer-checked:flex`. |
| **Nới `html_scanner.rs` để cho `<iframe>` đi thẳng qua `CoreFallback`, hoặc thêm `EmbedNonceTable` mới sửa 15 file route/preview** | Tái sử dụng `budget.richtext_nonces.register_sanitized(...)` cho `<iframe>` đã chuẩn hóa bởi `sanitize_public_embed_url` | Nới `html_scanner.rs` làm giảm hàng rào bảo mật chung; sửa 15 file caller dễ sót đường preview/archive; tái sử dụng `richtext_nonces` tái xuất qua `finalize_document_richtext` trên mọi route chỉ bằng 1 điểm tích hợp sạch. |
| **Giữ cứng trần `12,288` bytes của `opendash-blocks.js` bằng cách nén thủ công hay tách thêm file JS thứ 2** | Refactor `dom.js` dùng chung + nâng trần hợp lý lên `16,384` bytes (`16 KiB` raw, ~`5–6 KiB` gzip) | Hiện đã chiếm `11,253` B; ép 4 module mới + popup drawer vào `1,035` B rất chật, còn tách thêm file JS thứ 2 tăng HTTP request và phải mở rộng `previewScriptBridge.ts` & nhiều route. |

---

## Non-Functional Requirements

### 1. Performance & Resource Budgets
- **`/assets/opendash-blocks.js`:** Giữ `< 16.384` bytes sau minify (`build-public-blocks-js.mjs`), `0` pattern bị cấm (`innerHTML`, `outerHTML`, `insertAdjacentHTML`, `document.write`, `eval`, `new Function`, `http://`, `https://`).
- **`/assets/opendash-tailwind.css` & `/assets/opendash-tailwind-runtime.js`:** Giữ nguyên trần hiện hành **`< 120 KiB` (`122,880` bytes)** cho `opendash-tailwind.css` (hiện `96,093` B, dư ~26 KiB) và `< 350 KiB` gzip cho runtime JS.
- **Zero JS on Static Pages:** Trang chỉ dùng layout/typography/card/spec-list/pricing-card/marquee giữ `needs_blocks_js == false`.

### 2. Security & Accessibility
- **XSS / URL Injection Prevention:** `BlockNode.meta.class_name` chỉ nhận ASCII whitelist an toàn, cấm `url(` và qua `escape_html` ở `root_wrapper.rs`. `core/embed` kiểm tra URL bằng `sanitize_public_embed_url` ở cả save-time (`validation/checks.rs`) lẫn render-time (`https://` public host, không port lạ, chặn IP literal / loopback / `.internal` / `.local` / `.nip.io` / userinfo), luôn gắn `sandbox` + `allow`. `sanitize_richtext` chặn thuộc tính `data-od-*`. `toc.js` và `embed.js` chỉ dùng `createElement`/`textContent`/`setAttribute`.
- **A11y & Motion Safety:** `core/menu` drawer dùng `<dialog aria-modal="true">`, nút mở/đóng `>= 44×44px`, xử lý submenu `<details>`, `matchMedia`, và `pagehide`; `bg_video`, `marquee` và `reveal` tôn trọng `prefers-reduced-motion: reduce`; `reveal` không gây Reverse-FOUC trên fold và không ẩn nội dung khi tắt JS hoặc trong Studio canvas.
- **`PublicCspMode::Strict`:** Ghi rõ cảnh báo trong UI/tài liệu rằng khi site bật `Strict`, cần cấu hình `csp_extra_frame_origins` trong `site.json` cho domain của `core/embed`.

### 3. File Size & Compatibility
- Mọi file `.rs`, `.ts`, `.tsx`, `.js` mới/sửa giữ `<= 600` LOC theo `check-standards.py` (đặc biệt lưu ý `loop_engine.rs` `594` LOC và `node_renderer.rs` `574` LOC).
- `0` SQL migration, `0` dependency mới; rollback sạch theo từng Slice trên nhánh feature trước khi merge.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

1. **S01 — Escape-Hatch Parity, Mono Token, Bento 2D, Sticky Offset & Hero Surfaces:**
   - `cms/crates/opendash-core/src/builder/document.rs`
   - `cms/admin/src/builder/BuilderInspector.tsx`, `cms/admin/src/builder/previewMediaRewrite.ts`
   - `cms/admin/src/tailwind-public.css`, `cms/admin/src/tailwind-public-safelist.txt`
   - `cms/crates/opendash-server/src/builtin_themes/{opendash-tailwind.css,opendash-tailwind-runtime.js}` *(rebuilt)*
   - `cms/crates/opendash-server/src/builtin_blocks/{section,column,stack,card,banner}/block.json`, `cms/crates/opendash-server/src/builtin_blocks/{card,banner}/render.html`
   - `cms/crates/opendash-server/src/page/blocks_section.rs` *(new)*, `cms/crates/opendash-server/src/page/{mod.rs,blocks_layout.rs,blocks_layout_grid.rs,blocks_layout_surface.rs,node_renderer.rs,loop_engine.rs}`
   - `cms/l10n/{opendash.pot,vi.po}` *(đồng bộ thông báo lỗi `BuilderInspector`)*
2. **S02 — Typography Editorial, `core/button` Align, Off-Canvas Menu Drawer, Slider `1..6` & Marquee:**
   - `cms/crates/opendash-server/src/builtin_blocks/{heading,button,menu,slider,logo-strip}/block.json`, `cms/crates/opendash-server/src/builtin_blocks/logo-strip/render.html`
   - `cms/crates/opendash-server/src/page/blocks_leaf_actions.rs` *(new)*, `cms/crates/opendash-server/src/page/{mod.rs,blocks_leaf.rs,blocks_leaf_content.rs,blocks_chrome.rs,blocks_chrome_menu.rs,blocks_interactive.rs,blocks_popup.rs,blocks_runtime.rs}`
   - `cms/admin/src/public-blocks/popup.js` *(rebuild chung ở S03)*
3. **S03 — 5 Universal Core Blocks (`54 → 59`), Icons, Sanitizers, Micro-JS & Final CSS/JS Bundles:**
   - `cms/crates/opendash-core/src/{icons.rs,icons/tests.rs,richtext/sanitizer.rs,builder/validation/checks.rs,builder/validation/mod.rs,builder/validation/types.rs}`, `cms/admin/src/fields/icons.ts`
   - `cms/crates/opendash-server/src/builtin_blocks/{pricing-card,spec-list}/{block.json,render.html}` *(new)*
   - `cms/crates/opendash-server/src/builtin_blocks/{toc,embed,countdown}/block.json` *(new)*
   - `cms/crates/opendash-server/src/page/blocks_embed_toc.rs` *(new)*, `cms/crates/opendash-server/src/page/{mod.rs,blocks_leaf.rs,blocks_runtime.rs}`
   - `cms/crates/opendash-server/src/content_render/l10n.rs`
   - `cms/admin/src/public-blocks/{dom.js,toc.js,embed.js,countdown.js,reveal.js,opendash-blocks.js}`
   - `cms/admin/scripts/build-public-blocks-js.mjs` *(12 KiB -> 16 KiB)*, `cms/crates/opendash-server/src/builtin_themes/opendash-blocks.js` *(rebuilt)*
   - `cms/admin/src/tailwind-public.css`, `cms/admin/src/tailwind-public-safelist.txt`, `cms/crates/opendash-server/src/builtin_themes/{opendash-tailwind.css,opendash-tailwind-runtime.js}` *(rebuilt cuối)*
4. **S04 — Registry (`59`), Media/SEO/Outline Extractors, AI Docs, L10n & Portable Skills Kit:**
   - `cms/crates/opendash-server/src/storage/page/{types.rs,tests/s02_block_registry_tests.rs}`
   - `cms/crates/opendash-core/src/{schemas.rs,builder_blocks/tokens/refs.rs,seo/extract_blocks.rs,builder/agent_ops.rs,builder/agent_ops_tests.rs,builder/tests/tests/suite_02.rs}`
   - `cms/crates/opendash-server/src/{storage/builder/mutations_and_save.rs,storage/builder/patterns_and_refs.rs,l10n/metadata_benchmark_tests.rs,routes/mcp_http/block_digest.rs}`
   - `cms/crates/opendash-server/tests/builder/{interactive_blocks_test.rs,studio_template_blocks.rs,studio_unified_ast.rs}`
  - `cms/crates/opendash-server/tests/theme/chrome_cache_icons.rs`
   - `cms/l10n/{opendash.pot,vi.po}`, `.agents/skills/{README.md,opendash-theme-authoring/SKILL.md,opendash-theme-authoring/references/studio-blocks-catalog.md,opendash-stitch-to-theme/SKILL.md,opendash-stitch-to-theme/references/ia-mapping-matrix.md}`, `cms/packages/opendash-theme-kit/{README.md,rules/AGENTS.md}`
5. **S05 — Unit Tests & Chrome Playwright E2E:**
   - `cms/admin/scripts/test-public-blocks-js.mjs`
   - `cms/crates/opendash-server/src/page/tests/m6_s05_tests/{mod.rs,v2_blocks_test.rs}` *(new test module)*
   - `cms/scripts/universal_builder_v2_e2e.py` *(new)*
   - `cms/scripts/check-i18n-inventory.json`, `.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md` *(post-merge sync cho `origin/main` PR `#704`/`#706`)*

---

### Slice S01 - Tailwind Inspector Parity, Mono Token, Bento 2D Grid, Sticky Offset & Hero Surfaces

- **Goal:** Sửa lỗi chặn Tailwind classes trên Studio Inspector (cấm `url(`), thêm `--od-token-font-mono`, hỗ trợ preview `video[src]`, tách `blocks_section.rs` dưới 600 LOC, và nâng cấp `section`/`column`/`stack`/`card`/`banner` hỗ trợ Bento 2D, Sticky Offset, `glass`, `bg_gradient`, `full_screen`, `bg_video` & `reveal`.
- **Dependencies:** Không có (là nền tảng CSS & layout container cho các Slice sau).
- **File Ownership:**
  - `cms/crates/opendash-core/src/builder/document.rs`
  - `cms/admin/src/builder/{BuilderInspector.tsx,previewMediaRewrite.ts}`
  - `cms/admin/src/{tailwind-public.css,tailwind-public-safelist.txt}`
  - `cms/crates/opendash-server/src/builtin_themes/{opendash-tailwind.css,opendash-tailwind-runtime.js}`
  - `cms/crates/opendash-server/src/builtin_blocks/{section,column,stack,card,banner}/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/{card,banner}/render.html`
  - `cms/crates/opendash-server/src/page/blocks_section.rs` *(new)*
  - `cms/crates/opendash-server/src/page/{mod.rs,blocks_layout.rs,blocks_layout_grid.rs,blocks_layout_surface.rs,node_renderer.rs,loop_engine.rs}` *(tuần tự trước S02/S03)*
  - `cms/l10n/{opendash.pot,vi.po}`
- **Acceptance Criteria:**
  1. `validate_node_meta` (`document.rs`) và `commitTextMeta` (`BuilderInspector.tsx`) chấp nhận tập `[a-zA-Z0-9 _\-:/.[\]%#!(),]{1,256}`, từ chối `url(` (case-insensitive) và các ký tự HTML/CSS nguy hiểm; đồng bộ thông báo lỗi vào `cms/l10n/`.
  2. `tailwind-public.css` khai báo `--od-token-font-mono`, `--font-od-mono`, chuyển `.od-text-display` sang `@layer components`, bổ sung safelist Bento/Surface/Typography/Slider/Drawer và rebuild `opendash-tailwind.css` (`< 120 KiB`) & `opendash-tailwind-runtime.js` (`< 350 KiB` gzip).
  3. `core/column` hỗ trợ `row_span` (`1..4`, responsive, ép `m_eff = 1` khi `!has_m && stack_below != "none"`), `order` (`default|first|last`, responsive), `z_index` (`auto|10|20|30`), `sticky_offset` (`sm` mặc định `top-4` giữ nguyên test cũ | `header` `top-20` | `lg` `top-28`), và `surface: "glass"` (cùng `core/stack` & `core/card`).
  4. `core/section` tách sang `blocks_section.rs`, nhận `&state.hydration_media` + `is_preview` (từ cả `node_renderer.rs` và `loop_engine.rs`), hỗ trợ `full_screen`, `surface: "glass"`, `bg_gradient`, `bg_video` (có `overflow-hidden`, `z-0`, `reduced-motion` safe, rewrite `video[src]` trong `previewMediaRewrite.ts`), và `reveal` (bật `needs_blocks_js = true` cho `section` & `CompiledCsec` `card` ở cả `node_renderer.rs` lẫn `loop_engine.rs` qua helper trong `blocks_layout_surface.rs`, giữ `loop_engine.rs <= 600` LOC).
  5. Mọi test hiện có (`m6_s05_tests`, `studio_unified_ast`) giữ 100% PASS.
- **Verification:** `python3 cms/scripts/run-tests.py --check` và `npm --prefix cms/admin run typecheck`.
- **Rollback:** Khôi phục các file thuộc `S01` và xóa `blocks_section.rs` về `dbca3dab` (`0` migration).

### Slice S02 - Typography Editorial, `core/button` Align, Off-Canvas Menu Drawer, Slider `1..6` & Marquee

- **Goal:** Tách `blocks_leaf_actions.rs` dưới 600 LOC, mở khóa Typography Editorial/Mono trên `core/heading` (tái sử dụng `scoped_css.rs` cho `margin`), căn lề trên `core/button`, Off-Canvas Slide-Over Drawer trên `core/menu`, Carousel `1..6` cột trên `core/slider` và CSS Marquee trên `core/logo-strip`.
- **Dependencies:** `S01` (`--font-od-mono`, `tailwind-public.css` đã có safelist và media query drawer).
- **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_blocks/{heading,button,menu,slider,logo-strip}/block.json`
  - `cms/crates/opendash-server/src/builtin_blocks/logo-strip/render.html`
  - `cms/crates/opendash-server/src/page/blocks_leaf_actions.rs` *(new)*
  - `cms/crates/opendash-server/src/page/{mod.rs,blocks_leaf.rs,blocks_leaf_content.rs,blocks_chrome.rs,blocks_chrome_menu.rs,blocks_interactive.rs,blocks_popup.rs,blocks_runtime.rs}` *(tuần tự sau S01, trước S03)*
  - `cms/admin/src/public-blocks/popup.js` *(được build thành `opendash-blocks.js` ở S03)*
- **Acceptance Criteria:**
  1. `core/heading` hỗ trợ `font_family` (`heading|body|mono`), `tracking` (`tight|normal|wide|widest`), `line_height`, `italic`, `uppercase`, và `margin` responsive; `core/button` hỗ trợ `align` (`inline|left|center|right`, responsive).
  2. `core/menu` giữ nguyên `"inline"` làm mặc định của `mobile_style` (bảo toàn `studio_template_blocks.rs#L724`); truyền `in_popup` qua `blocks_runtime.rs` → `blocks_chrome.rs` → `blocks_chrome_menu.rs` (fallback `inline` khi `in_popup || is_preview`), cấm prefix `od-menu-` trong `blocks_popup.rs`, dùng `od_icon("x")` và `--od-popup-w: 22rem`; `popup.js` đóng drawer khi bấm link điều hướng (bỏ qua `summary a[href="#"]`), `matchMedia("(min-width: 768px)")` và `pagehide`.
  3. `core/slider` hỗ trợ `slides_per_view` `"1".."6"` và preset `carousel_5`; `core/logo-strip` hỗ trợ `layout: "marquee"` với `speed`, bản sao `aria-hidden="true"`, pause khi hover/focus và dừng dưới `prefers-reduced-motion: reduce`.
  4. Mọi file trong `page/` `<= 600` LOC.
- **Verification:** `python3 cms/scripts/run-tests.py --check`.
- **Rollback:** Khôi phục các file thuộc `S02` và gỡ `blocks_leaf_actions.rs` về trạng thái cuối `S01`.

### Slice S03 - 5 Universal Core Blocks Mới (`54 → 59`), Icons, Sanitizers & Progressive Micro-JS

- **Goal:** Bổ sung icon `"play"`/`"list"`, hardening `sanitize_richtext` (`data-od-*`), bổ sung 5 block phổ quát mới (`pricing-card`, `spec-list`, `toc`, `embed`, `countdown`), 4 module micro-JS nhỏ gọn, refactor `dom.js` và rebuild sạch các asset bundle cuối.
- **Dependencies:** `S01`, `S02`.
- **File Ownership:**
  - `cms/crates/opendash-core/src/{icons.rs,icons/tests.rs,richtext/sanitizer.rs,builder/validation/checks.rs,builder/validation/mod.rs,builder/validation/types.rs}`
  - `cms/admin/src/fields/icons.ts`
  - `cms/crates/opendash-server/src/builtin_blocks/{pricing-card,spec-list}/{block.json,render.html}` *(new)*
  - `cms/crates/opendash-server/src/builtin_blocks/{toc,embed,countdown}/block.json` *(new)*
  - `cms/crates/opendash-server/src/page/blocks_embed_toc.rs` *(new)*
  - `cms/crates/opendash-server/src/page/{mod.rs,blocks_leaf.rs,blocks_runtime.rs}`
  - `cms/crates/opendash-server/src/content_render/l10n.rs`
  - `cms/admin/src/public-blocks/{dom.js,toc.js,embed.js,countdown.js,reveal.js,opendash-blocks.js}`
  - `cms/admin/scripts/build-public-blocks-js.mjs`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-blocks.js` *(rebuilt)*
  - `cms/admin/src/{tailwind-public.css,tailwind-public-safelist.txt}` + `cms/crates/opendash-server/src/builtin_themes/{opendash-tailwind.css,opendash-tailwind-runtime.js}` *(final rebuild)*
- **Acceptance Criteria:**
  1. `CORE_ICONS` bổ sung `"play"` và `"list"` (`icons/tests.rs` cập nhật `50`); `sanitize_richtext` từ chối mọi thuộc tính prefix `data-od-`.
  2. `core/pricing-card` và `core/spec-list` khai báo 100% tiếng Anh, dùng màu token + `od_icon()`, `overflow-x-auto` trên `spec-list` `variant: "table"`, và pass **`validate_block_template_csec`** + `validate_block_catalog_templates`.
  3. `core/embed` (không `required: true` trên `url`) chuẩn hóa URL qua `sanitize_public_embed_url` (chạy ở cả `validation/checks.rs` và `blocks_embed_toc.rs`), xuất `<iframe sandbox=... allow=...>` qua `budget.richtext_nonces.register_sanitized(...)` để chạy cả trên `CoreFallback`, và khi có `poster` render `<img>` + `data-od-embed-src` Click-to-Load Privacy Facade.
  4. `core/toc` (`allowed_contexts: ["*", "!loop_item", "!theme_pattern", "!pattern"]`, ưu tiên `.od-entry-content`) và `core/countdown` (không `required: true` trên `target_datetime`) dùng l10n từ `CoreL10n` (`content_render/l10n.rs`).
  5. `reveal.js` tự thoát trong Studio `[data-od-editable="1"]` / `prefers-reduced-motion: reduce`, không gây Reverse-FOUC trên fold; `npm --prefix cms/admin run build:public-blocks-js` pass với kích thước `< 16.384` bytes (`0` pattern bị cấm) và `opendash-tailwind.css` `< 120 KiB`.
- **Verification:** `python3 cms/scripts/run-tests.py --check`, `npm --prefix cms/admin run build:public-blocks-js`, `npm --prefix cms/admin run build:public-tailwind`, `npm --prefix cms/admin run build:public-tailwind-runtime`.
- **Rollback:** Gỡ 5 thư mục block mới, `blocks_embed_toc.rs` và 4 file `.js` mới về cuối `S02`.

### Slice S04 - Registry (`54 → 59`), Media/SEO/Outline Extractors, AI Docs, L10n & Portable Theme Kit

- **Goal:** Đăng ký đủ `59` core blocks (`48 NativeRust + 11 CompiledCsec`), cập nhật pin media (`section.bg_video`, `embed.poster`), SEO extraction, `schemas.rs`, `build_outline`, `cms/l10n/`, skills và cập nhật các assertion số lượng `59`.
- **Dependencies:** `S03`.
- **File Ownership:**
  - `cms/crates/opendash-server/src/storage/page/{types.rs,tests/s02_block_registry_tests.rs}`
  - `cms/crates/opendash-core/src/{schemas.rs,builder_blocks/tokens/refs.rs,seo/extract_blocks.rs,builder/agent_ops.rs,builder/agent_ops_tests.rs,builder/tests/tests/suite_02.rs}`
  - `cms/crates/opendash-server/src/{storage/builder/mutations_and_save.rs,storage/builder/patterns_and_refs.rs,l10n/metadata_benchmark_tests.rs,routes/mcp_http/block_digest.rs}`
  - `cms/crates/opendash-server/tests/builder/{interactive_blocks_test.rs,studio_template_blocks.rs,studio_unified_ast.rs}`
  - `cms/crates/opendash-server/tests/theme/chrome_cache_icons.rs`
  - `cms/l10n/{opendash.pot,vi.po}`
  - `.agents/skills/{README.md,opendash-theme-authoring/SKILL.md,opendash-theme-authoring/references/studio-blocks-catalog.md,opendash-stitch-to-theme/SKILL.md,opendash-stitch-to-theme/references/ia-mapping-matrix.md}`
  - `cms/packages/opendash-theme-kit/{README.md,rules/AGENTS.md}`
- **Acceptance Criteria:**
  1. `EMBEDDED_CORE_BLOCK_SOURCES` (`storage/page/types.rs`) đăng ký đủ `59` core blocks (`48 NativeRust + 11 CompiledCsec`, sửa cả comment L157); `s02_block_registry_tests.rs` pass với `59` & `11` + `validate_block_template_csec`.
  2. `tokens/refs.rs`, `patterns_and_refs.rs`, `mutations_and_save.rs` và `seo/extract_blocks.rs` pin & trích xuất đủ `section.bg_video` (`video_ids`), `embed.poster` (`poster_image_ids`), `pricing-card`, `spec-list`, `toc`, `countdown`.
  3. `schemas.rs#L331-L332` (`ai_docs_markdown`), `agent_ops.rs` (`build_outline`), `metadata_benchmark_tests` (`85`: `59 Core + 26 Starter`), và 3 file `tests/builder/*` (`interactive_blocks_test.rs` cập nhật `< 16384` và `59`) pass 100%.
  4. `node cms/scripts/check-i18n.mjs --strict`, `sync_contract_check.py --report-core-drift` và `check-agent-artifacts.py` pass với `0` drift / `0` lỗi.
- **Verification:** `python3 cms/scripts/run-tests.py --check`.
- **Rollback:** Khôi phục registry, extractors, `schemas.rs`, l10n, skills và test counts về `54` blocks.

### Slice S05 - Bộ Test Unit Rust/JS & Chrome Playwright E2E Cô lập (`universal_builder_v2_e2e.py`)

- **Goal:** Hoàn thiện kiểm chứng tự động cho toàn bộ tính năng Builder V2 qua mock DOM JS tests, Rust unit/integration tests và trình duyệt Chrome thật ở cả Desktop lẫn Mobile `320px`.
- **Dependencies:** `S01`–`S04`.
- **File Ownership:**
  - `cms/admin/scripts/test-public-blocks-js.mjs`
  - `cms/crates/opendash-server/src/page/tests/m6_s05_tests/{mod.rs,v2_blocks_test.rs}` *(new)*
  - `cms/scripts/universal_builder_v2_e2e.py` *(new)*
  - `cms/scripts/check-i18n-inventory.json` *(post-merge sync từ `origin/main` PR `#704`)*
- **Acceptance Criteria:**
  1. `test-public-blocks-js.mjs` pass 100% cho cả 9 module (`tabs`, `slider`, `gallery`, `share`, `popup` + menu drawer & `summary a[href="#"]` + `pagehide`, `toc`, `embed` facade, `countdown`, `reveal`).
  2. Rust unit tests (`v2_blocks_test.rs`) kiểm chứng đầy đủ Bento `row_span`/`order`/`sticky_offset`, `bg_video`, `drawer_right` + `in_popup`, `sanitize_public_embed_url` (từ chối `http://`, `javascript:`, `127.0.0.1`, `intranet`, port lạ), `core/embed` qua `CoreFallback`, `core/toc`, `core/countdown`, `core/pricing-card`, `core/spec-list`, và `sanitize_richtext` chặn `data-od-*`.
  3. `cms/scripts/universal_builder_v2_e2e.py` chạy trên site root tạm & cổng động pass 100% các hành trình CUJ 1–4 ở `1440×900`, `1024×768`, `390×844` và `320px` (`0` overflow, `0` lỗi console/CSP, drawer mở/đóng sạch, và kiểm thử âm từ chối embed độc hại).
- **Verification:** Toàn bộ Tầng 1 và script E2E bên dưới.
- **Rollback:** Gỡ `universal_builder_v2_e2e.py`, `v2_blocks_test.rs` và các test bổ sung của `S05`.

---

### Verification Plan

#### Tầng 0 (Giữa các Slice trung gian `S01..S04`)
```bash
python3 cms/scripts/run-tests.py --check
```
*(Tại `S01` sửa `BuilderInspector.tsx` & `previewMediaRewrite.ts`: chạy thêm `npm --prefix cms/admin run typecheck`.)*

#### Tầng 1 (Chạy một đợt sau khi hoàn tất `S05`, trước Bước 6 báo cáo Owner)
```bash
npm --prefix cms/admin run build:public-blocks-js
npm --prefix cms/admin run test:public-blocks
npm --prefix cms/admin run build:public-tailwind
npm --prefix cms/admin run build:public-tailwind-runtime
npm --prefix cms/admin run typecheck
npm --prefix cms/admin run build
node cms/scripts/check-i18n.mjs --strict
python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
python3 .agents/scripts/check-agent-artifacts.py
python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --report-core-drift --json
cargo fmt --manifest-path cms/Cargo.toml --all --check
cargo test --manifest-path cms/Cargo.toml -p opendash-core
cargo test --manifest-path cms/Cargo.toml -p opendash-server --lib page::
cargo test --manifest-path cms/Cargo.toml -p opendash-server --lib storage::page::
cargo test --manifest-path cms/Cargo.toml -p opendash-server --lib l10n::metadata_benchmark_tests
cargo test --manifest-path cms/Cargo.toml -p opendash-server --lib template_sec::
RUST_TEST_THREADS=1 cargo test --manifest-path cms/Cargo.toml -p opendash-server --test builder
python3 cms/scripts/run-tests.py --changed
git diff --check
```
- **Chrome Playwright E2E cô lập (`cms/scripts/universal_builder_v2_e2e.py` — cổng động & site root tạm):**
  - **Kịch bản tích cực (CUJ 1–4):** Lưu class Tailwind v4 (`md:*`, `bg-white/10`, `!p-8`, `text-[clamp(...)]`) qua Studio Inspector; render Bento Grid 2D (`row_span: 2`) + Sticky Header không đè cột `sticky_offset: "header"`; render Hero `full_screen` + `bg_video` (cả preview & public) + `bg_gradient` + `glass` + font `mono` + `italic` + `tracking-widest`; kiểm chứng Off-canvas `core/menu` drawer ở `390×844` và `320px` (`0` overflow, nút `>= 44×44px`, mở submenu `<details>`, đóng bằng `Escape` / click link / mở rộng viewport); kiểm chứng 5 block mới (`pricing-card`, `spec-list`, `toc` Unicode, `embed` Click-to-Load Privacy Facade + `CoreFallback` không `poster`, `countdown`), `logo-strip` marquee, `slider` 5 cột, và trang tĩnh `0` JS + `reveal` hiển thị 100% khi tắt JS hoặc trong Studio canvas.
  - **Kịch bản phủ định (Negative / Security Tests):** Từ chối `<script>`, `"`, `url(...)` trong `CSS classes`; từ chối `core/embed` dùng `http://`, `javascript:`, `127.0.0.1`, `intranet`, `:8443` ở cả save-time và render-time; chặn `data-od-*` trong `core/html` không unfiltered; từ chối `core/toc` trong `patterns/*.json`; chặn tràn ngang ở `320px` trên `core/spec-list` bảng rộng.

#### Tầng 2 (Theo đợt gom release)
- `python3 cms/scripts/run-tests.py --group all --release` *(chạy theo đợt release định kỳ, không bắt buộc trong từng Feature PR).*
