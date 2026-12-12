# Design Spec: Token-First Section Container & Per-Side Spacing Longhands (`section-container-tokens`)

* **Status:** Verified (Tier-2 `--release` [2026-12-12](../verification/2026-12-12-v0-4-0-release-verified.md))
* **Approved By:** Owner
* **Approval Evidence:** Owner chat approval ("duyệt") on 2026-12-11
* **Goldfish Review:** [Goldfish Rounds 1–2](reviews/section-container-tokens/goldfish_review_report.md) (`5` personas: `egm-structural` [`flash`], `egm-zoom-out`, `egm-implementation-readiness`, `egm-design`, `egm-codebase-details`; `0` Blocker / `0` Major remaining)
* **Date:** 2026-12-11
* **Author:** Orion / Elephant
* **Feature Branch:** `feat/section-container-tokens` (từ `origin/main` @ `5f08711d`)
* **Reserved Migrations:** None (`0` SQL migrations; schema remains at `0084`, `468/1,024` `sqlite_schema` objects = `45.7%`)
* **New Dependencies:** None (`0` new Cargo crates or npm packages)
* **Predecessor Specs:** [Block Field Sets Wave 2](block-field-sets-wave2.md), [Block Field Sets Wave 3](block-field-sets-wave3.md)
* **Related Contracts:** [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md), [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md), [UNIFIED_FIELD_SCHEMA.md](../contracts/UNIFIED_FIELD_SCHEMA.md)

---

## 1. Overview & Problem Statement

### Overview

Mọi thành phần khung ngang của một website OpenDash (`Header`, `Footer`, các `core/section` trong trang và vùng `<main>` dùng class `.od-container`) cần đứng trên một trục thẳng đứng thống nhất ở mọi viewport (`mobile`, `tablet`, `desktop`) và đọc kích thước từ hệ thống `design_tokens` thay vì con số cố định rời rạc. Đặc tả này chuẩn hóa cơ chế container của `core/section` theo mô hình **Token-First + Tách lớp trách nhiệm 2 phần tử**, bổ sung class `.od-container`, đồng thời sửa cách phát CSS cho `[data-od-spacing]` sang longhands theo từng cạnh để việc chỉnh `padding`/`margin` một vài cạnh không làm triệt tiêu rãnh lề an toàn hay ghi đè các cạnh bỏ trống.

### The Problem

Đối chiếu mã nguồn thực tế trên `main` (`5f08711d`) trong `cms/` cho thấy 4 khuyết tật cấu trúc ở lớp layout cốt lõi:

1. **`core/section` hardcode chiều rộng Tailwind và trộn chung outer viewport gutter với inner padding (`cms/crates/opendash-engine/src/page/blocks_section.rs#L138-L152`, `#L204-L216`):**
   - `render_section` gán cứng `"max-w-3xl"`, `"max-w-7xl"`, `"max-w-screen-2xl"` trên `.od-section-inner` thay vì đọc token container từ `ThemeDesignTokens` (`design_tokens.spacing`).
   - Biến `auto_px = !has_spacing_axis(&node.props, "padding", &["left", "right"])` (`cms/crates/opendash-engine/src/page/blocks_layout_surface.rs#L11-L31`) sẽ **tắt hoàn toàn `px-4 sm:px-6 lg:px-8`** trên `.od-section-inner` ngay khi props có bất kỳ số nào cho `padding.left` hoặc `padding.right` — kể cả giá trị `0` (trường hợp thực tế trong `cms/examples/themes/opendash-storefront-theme/template-part/header.html#L1`, `footer.html#L1`, `404.html#L12`, `single-product.html#L12` hay khi Studio `SpacingControl` ghi object 4 cạnh).
   - Hệ quả thực đo ở desktop `1440px`: một section `boxed` bình thường không đặt `padding.left/right` có nội dung rộng `80rem - 2×2rem = 76rem` (`1216px`), trong khi Header/Footer đặt `padding: {right: 0, left: 0}` mất `lg:px-8` nên giãn ra `1280px`, gây **lệch mép trái/phải `32px`** trên desktop và dính sát mép màn hình (`0px`) ở mobile.
2. **Mỗi theme phải tự định nghĩa container riêng không khớp với `core/section` và gây lồng gutter:**
   - `opendash-storefront-theme` trên `main` tự định nghĩa `.od-sf-container` (`max-width: 78rem; padding-inline: 1.25rem;` trong `cms/examples/themes/opendash-storefront-theme/assets/style.css#L17-L21`) và gắn lên `<main>` của 9 template dù bên trong vẫn chứa `core/section` `boxed`; ngược lại `opendash-starter-theme/assets/style.css#L8,L142-L143,L162,L173-L174` phải ghép selector vá tay `.od-editable-header>.od-section-inner.max-w-7xl` để ép trùng `.ods-container` (`min(1140px, 100% - 96px)`).
3. **Fallback `[data-od-spacing]` ép `None` thành `0px` (`cms/crates/opendash-core/src/field_schema/spec/types.rs#L392-L411`, `cms/crates/opendash-engine/src/page/scoped_css.rs#L276-L295`):**
   - Với các giá trị padding/margin không chia hết cho `4px` (như `padding: {top: 14, bottom: 14}` hoặc `{top: 37}`) hay đơn vị `rem`, `scoped_css.rs` gọi `SpacingValue::format_css()`. Hàm này biến mọi cạnh `None` thành `0px` rồi xuất shorthand 4 giá trị (`padding:37px 0px 0px 0px;`), âm thầm ghi đè mọi quy tắc `padding-inline` của CSS hoặc giá trị breakpoint khác.
4. **Các route E-Commerce và Plugin Theme-Layout chưa áp dụng `_design_tokens_override` (`cms/crates/opendash-server/src/routes/commerce/public_storefront.rs#L336-L340, #L511-L513`, `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs#L310-L314`):**
   - Trong khi các route trang/bài viết/tìm kiếm/Studio Preview đều gọi `apply_design_tokens_override`, cả 2 hàm render trong `public_storefront.rs` (`render_storefront_route` cho `/shop`, `/cart`, `/checkout`, `/account` lẫn `wrap_commerce_fragment_to_response` cho `/product-category/*`, `/product-tag/*`) và `extensions/theme_layout.rs` lấy `a.enqueued_assets(...)` trực tiếp nên token override bị bỏ qua trên các route này.

---

## 2. Goals & Non-Goals

### Goals

1. **Tái sử dụng `ThemeDesignTokens.spacing` làm Single Source of Truth với đúng 4 token container chuẩn:**
   - Hỗ trợ trực tiếp `theme.json -> design_tokens.spacing`, `blueprint.json -> theme.design_tokens_override`, REST `PUT /api/v1/design-tokens` và MCP `update_design_tokens` thông qua 4 biến cầu nối trong `cms/admin/src/tailwind-public.css`:
     - `--od-token-container-narrow` (từ `container-narrow` / `container_narrow`, mặc định `45rem` = `720px`)
     - `--od-token-container-boxed` (từ `container-boxed` / `container_boxed`, fallback `container`, mặc định `76rem` = `1216px`)
     - `--od-token-container-wide` (từ `container-wide` / `container_wide`, mặc định `92rem` = `1472px`)
     - `--od-token-container-gutter` (từ `container-gutter` / `container_gutter`, mặc định responsive `1rem` `<640px`, `1.5rem` `>=640px`, `2rem` `>=1024px`)
   - Chuẩn hóa `ThemeDesignTokens::merge` & `validate`/`to_css_variables` (`design_tokens.rs`) để chống alias shadowing (`-` vs `_` và `container` cũ) và chống gãy `calc()` khi `container-gutter` nhận `"0"` không đơn vị hoặc giá trị phi chiều dài.
2. **Tách rõ trách nhiệm 2 phần tử trên `core/section` (`narrow | boxed | wide | full | bleed`) & khử lồng gutter:**
   - Phần tử ngoài `<{tag} class="od-section od-section-{mode} ...">` luôn giữ width `100%` (trừ khi user đặt margin ngang trực tiếp), nền/surface/border/bg-video full-bleed theo padding-box và **sở hữu viewport gutter** (`padding-inline: var(--od-token-container-gutter)` cho `narrow|boxed|wide`).
   - Phần tử trong `<div class="od-section-inner ...">` sở hữu `max-width: var(--od-token-container-{mode}); margin-inline: auto;` (hoặc `max-w-none` cho `full|bleed`) và chỉ nhận `padding` người dùng (`core/box_spacing`) hoặc `spacing_y` — loại bỏ hoàn toàn `auto_px`.
   - Khử tự động gutter lồng khi một `.od-section-{narrow,boxed,wide}` nằm bên trong `.od-container` hoặc một `.od-section-{narrow,boxed,wide}` khác (qua `core/entry-content`, `core/template-part`, `core/pattern-ref`).
3. **Bổ sung class `.od-container` đơn phần tử dùng chung:**
   - Cung cấp `.od-container` (`boxed` + gutter) trong `@layer components` của `tailwind-public.css` bảo đảm khớp tới `0.00px` với `.od-section-boxed > .od-section-inner` dưới `box-sizing: border-box`.
4. **Sửa fallback `[data-od-spacing]` chỉ xuất CSS longhands theo từng cạnh có giá trị:**
   - Thêm `SpacingValue::format_css_longhands(&self, property: SpacingProperty, unit: CssUnit) -> Option<String>` dùng chung bộ định dạng số với `format_css`, đảm bảo `scoped_css.rs` chỉ phát các cạnh `Some(...)` (`padding-top:14px;padding-bottom:14px;`).
5. **Đồng bộ đầy đủ Public SSR (gồm cả `public_storefront.rs`), Tailwind Runtime, Studio Preview & hệ sinh thái Theme/Skills/Docs.**

### Non-Goals

- **Không thêm SQL migration hoặc thay đổi schema `ThemeDesignTokens` (`cms/crates/opendash-core/src/theme/design_tokens.rs`):** Tái sử dụng 100% nhóm `spacing` có sẵn (`0` migration, schema giữ nguyên ở `0084`).
- **Không thêm dependency mới:** Không cài thêm Cargo crate hoặc npm package.
- **Không thêm token per-breakpoint hay alias thừa:** Không mở rộng hợp đồng với `container-gutter-{mobile,tablet,desktop}`, `container_x`, `.od-container-wide`, hay `.od-container-narrow` (`YAGNI`; các theme cần gutter theo viewport riêng chỉ cần truyền `clamp(...)` hoặc rule CSS cục bộ).
- **Không đổi JSON props schema của `core/section` (`block.json`) hay cấu trúc DOM 2 thẻ:** Giữ nguyên các props `content_width` (`narrow|boxed|wide|full`), `bleed`, `padding`, `margin`, `spacing_y` và DOM `<{tag} class="od-section ..."><div class="od-section-inner ...">` để giữ 100% Studio selectors (`> .od-section-inner`) và dữ liệu trang đã lưu.
- **Không tự tạo UI chỉnh `design_tokens.spacing` mới trong Admin Sidebar ở spec này:** Chủ site/AI tiếp tục cấu hình qua `theme.json`, `blueprint.json`, `PUT /api/v1/design-tokens` hoặc MCP `update_design_tokens`.
- **Không áp đặt CSS vào theme tắt Tailwind (`"tailwind": "none"`):** Theme `"tailwind": "none"` tự quản lý stylesheet riêng; tuy nhiên thay đổi HTML ở `blocks_section.rs` (gắn `od-section-{narrow,boxed,wide,full,bleed}` thay vì `max-w-7xl px-4`) vẫn áp dụng đồng nhất cho mọi theme dùng `core/section`.

---

## 3. Critical User Journeys (CUJs)

### CUJ-1: Đồng trục mặc định giữa Header, Footer, Hero và các Section trên mọi viewport
- **Given:** Một site dùng theme chuẩn (như `opendash-storefront-theme`) có `core/section` ở Header (`padding: {top: 14, right: 0, bottom: 14, left: 0}`), Footer (`padding: {top: 32, right: 0, bottom: 32, left: 0}`), các `section` `boxed` trong `<main>` (không bọc `.od-container` chồng lên `<main>`) và route dùng `<main class="od-container">` (như built-in `opendash-starter` `/` & `/shop`).
- **When:** Render trang trên Public SSR ở `1440×900`, `768×1024` và `390×844`.
- **Then:** Tọa độ mép trái (`getBoundingClientRect().left`) của logo Header, brand Footer, khối nội dung mọi section `boxed` và nội dung bên trong `.od-container` khớp nhau với sai số `<= 0.5px`; trên `390×844`, Header/Footer luôn giữ đúng viewport gutter (`16px` mặc định) không chạm sát mép màn hình.

### CUJ-2: Sửa Padding/Margin một vài cạnh không làm mất cạnh còn lại ở `[data-od-spacing]`
- **Given:** Một block (như `core/section`, `core/row`, `core/contact-form`, `core/button`) đặt giá trị không thuộc thang `4px` chỉ ở trục dọc, ví dụ `padding: {top: 14, bottom: 14}` (không có `left`/`right`), khiến compiler chọn nhánh `[data-od-spacing="padding"]` trong `scoped_css.rs`.
- **When:** Hệ thống biên dịch `<style data-od-scope>` cho Desktop/Tablet/Mobile.
- **Then:** CSS chỉ sinh `padding-top:14px;padding-bottom:14px;`, tuyệt đối **không** sinh `padding-right:0px` hay `padding-left:0px`, giữ nguyên toàn bộ `padding-inline` của component.

### CUJ-3: Theme & Blueprint & Commerce Routes cập nhật container qua `design_tokens.spacing`
- **Given:** Theme đặt `design_tokens.spacing` (`container-boxed`, `container-narrow`, `container-wide`, `container-gutter`) hoặc Site Owner gọi `GET` lấy `ETag: "vN"` rồi `PUT /api/v1/design-tokens` với `If-Match: "vN"` và body `{"tokens": {"spacing": {"container_boxed": "1000px", "container_gutter": "40px"}}}` (dù `theme.json` dùng kebab-case hay snake_case).
- **When:** Truy cập trang blog/page (`/`, `/*`), trang thương mại (`/shop`, `/cart`, `/checkout`, `/products/*`), và Studio Preview (`<iframe sandbox>`).
- **Then:** Toàn bộ route (cả `"tailwind": "core"` lẫn `"tailwind": "runtime"`, các route Commerce `/shop`, `/product-category/*`, `/cart`, `/checkout`, `/account` và plugin theme-layout routes nhờ nối `apply_design_tokens_override`) đều nhận giá trị override `1000px` + gutter `40px`, không bị bóng mờ key `-` vs `_`.

### CUJ-4: Giữ nguyên hành vi nền Full-Bleed cho Section có Surface/Media và chế độ `full`/`bleed`
- **Given:** Một section đặt `content_width: "boxed", surface: "brand", bg_image: ...` hoặc đặt `content_width: "full"` / `bleed: true` (hoặc một section `boxed` được nhúng lồng qua `core/entry-content` / `core/pattern-ref` bên trong `.od-container`).
- **When:** Render section ra HTML.
- **Then:** Section `boxed` có nền/video vẫn trải hết `100%` chiều rộng viewport trên thẻ ngoài `<section>`, nội dung trong `.od-section-inner` căn giữa theo `--od-token-container-boxed`; section `full` hoặc `bleed: true` giữ `padding-inline: 0` và `max-width: none`; và section `boxed` nếu vô tình lồng trong `.od-container`/section `boxed` khác tự động bị triệt tiêu `padding-inline` lồng để không co hẹp thêm lần thứ 2.

### CUJ-5: Nhất quán giữa Public SSR và Studio Live Preview
- **Given:** Người dùng mở Visual Studio và đổi `Content Width` (`narrow`/`boxed`/`wide`/`full`), bật/tắt `bleed`, hoặc chỉnh `padding.left/right = 0`.
- **When:** `BuilderPreviewFrame` biên dịch HTML qua `previewTailwindCompiler.ts` (`opendash-tailwind-runtime.js`) bên trong `<iframe sandbox>`.
- **Then:** Vì `OPENDASH_BASE_CSS` lấy trực tiếp từ `tailwind-public.css` trước `#od-theme-tokens`, kích thước container, gutter và hành vi nested-neutralization trong Studio Preview khớp 100% với Public SSR trên mọi viewport.

---

## 4. Technical Architecture

### 4.1. Luồng 4 Token Container Chuẩn (`ThemeDesignTokens.spacing` -> CSS)

Tận dụng trọn vẹn đường ống sẵn có trong `cms/crates/opendash-core/src/theme/design_tokens.rs` (`L110-L170`):

```text
theme.json -> design_tokens.spacing
   + _design_tokens_override (SiteGlobalOptionValues / Blueprint / REST / MCP)
        │
        ▼ (ThemeDesignTokens::merge khử alias -/_ & validate chiều dài cho container*)
        ▼ (ThemeDesignTokens::to_css_variables -> #od-theme-tokens <style>)
:root { --od-spacing-<key>: <normalized_value>; }
        │
        ▼ (cms/admin/src/tailwind-public.css — tiêm vào cả tailwind.css & tailwind-runtime.js)
:root {
  --od-token-container-narrow : var(--od-spacing-container-narrow, var(--od-spacing-container_narrow, 45rem));
  --od-token-container-boxed  : var(--od-spacing-container-boxed, var(--od-spacing-container_boxed, var(--od-spacing-container, 76rem)));
  --od-token-container-wide   : var(--od-spacing-container-wide, var(--od-spacing-container_wide, 92rem));
  --od-token-container-gutter : var(--od-spacing-container-gutter, var(--od-spacing-container_gutter, 1rem));
}
@media (min-width: 640px) {
  :root {
    --od-token-container-gutter: var(--od-spacing-container-gutter, var(--od-spacing-container_gutter, 1.5rem));
  }
}
@media (min-width: 1024px) {
  :root {
    --od-token-container-gutter: var(--od-spacing-container-gutter, var(--od-spacing-container_gutter, 2rem));
  }
}
```

#### Bảng 4 Token Chuẩn hóa & Độ tương thích ngược Pixel-Exact

| Token `design_tokens.spacing` (`-` hoặc `_`) | Biến CSS trong `#od-theme-tokens` | Cầu nối (`tailwind-public.css`) | Giá trị mặc định & Đối chiếu Tailwind cũ (`opendash-tailwind.css`) |
| --- | --- | --- | --- |
| `container-narrow` / `container_narrow` | `--od-spacing-container-narrow` | `--od-token-container-narrow` | **`45rem` (`720px`)** = `--container-3xl` (`48rem`) − `2 × sm:px-6` (`3rem`) |
| `container-boxed` / `container_boxed` *(fallback: `container`)* | `--od-spacing-container-boxed` / `--od-spacing-container` | `--od-token-container-boxed` | **`76rem` (`1216px`)** = `--container-7xl` (`80rem`) − `2 × lg:px-8` (`4rem`) |
| `container-wide` / `container_wide` | `--od-spacing-container-wide` | `--od-token-container-wide` | **`92rem` (`1472px`)** = `--breakpoint-2xl` (`96rem`) − `2 × lg:px-8` (`4rem`) |
| `container-gutter` / `container_gutter` | `--od-spacing-container-gutter` | `--od-token-container-gutter` | Mobile `<640px`: **`1rem` (`16px`)** · Tablet `>=640px`: **`1.5rem` (`24px`)** · Desktop `>=1024px`: **`2rem` (`32px`)** |

#### Bảo vệ `ThemeDesignTokens::merge`, Chuẩn hóa `"0"` và Chống Self-Cycle (`design_tokens.rs`)

1. **Chống alias shadowing khi `merge` (`design_tokens.rs#L90-L108`):** Nếu `theme.json` đặt `"container-boxed": "1200px"` và override qua API/Blueprint truyền snake_case `"container_boxed": "1000px"`, việc giữ cả hai trong `BTreeMap` làm CSS đọc fallback đầu tiên (`container-boxed` = `1200px`) và bỏ qua override. Trong `merge`, khi ghi đè mỗi `(k, v)` vào `out.spacing`:
   - Tìm tên chuẩn hóa `norm = k.replace('_', "-")`. Nếu `norm` thuộc `{"container", "container-narrow", "container-boxed", "container-wide", "container-gutter"}`: xóa mọi key cũ trong `out.spacing` có `old.replace('_', "-") == norm` nhưng `old != k`; thêm nữa, để đối xứng, nếu `norm == "container-boxed"` thì xóa `"container"` cũ, và ngược lại nếu `norm == "container"` thì xóa cả `"container-boxed"` lẫn `"container_boxed"` cũ khỏi `out.spacing` (tránh override bị bóng mờ).
2. **An toàn cho `calc()` và chống giá trị phi chiều dài (`design_tokens.rs#L64-L88`, `#L110-L132`):**
   - Với các spacing key có `k.replace('_', "-")` thuộc 5 tên `container*` trên:
     - `validate()` kiểm thêm: không được là từ khóa không phải `<length>` (`none`, `auto`, `inherit`, `initial`, `unset`), không phải số trần khác `0` (như `"1200"` thiếu đơn vị), không bắt đầu bằng `"-"` (trừ `-0` sẽ quy về `0px`), có dấu ngoặc `()` cân bằng và không chứa tự tham chiếu vòng (`--od-token-container-`, `--od-spacing-container`).
     - Trong `to_css_variables()`, nếu giá trị đã trim là `"0"`, `"+0"` hoặc `"-0"`, tự chuẩn hóa xuất thành `"0px"` (cần có đơn vị để `calc(var(--od-token-container-boxed) + 2 * var(--od-token-container-gutter))` hợp lệ theo CSS Values & Units thay vì `<length> + <number>` làm trình duyệt drop `max-width`).

---

### 4.2. Tách lớp 2 phần tử trên `core/section` & `.od-container`

#### A. Đầu ra HTML của `render_section` (`cms/crates/opendash-engine/src/page/blocks_section.rs`)

Giữ nguyên 100% cấu trúc DOM 2 phần tử `<{tag}><div class="od-section-inner">...</div></{tag}>`:

1. **Lớp ngoài (`outer_cls` trên `<{tag}>`):**
   - Đặt `"w-full"` chỉ khi section **không** khai báo `margin.left` / `margin.right` (`!has_spacing_axis(&node.props, "margin", &["left", "right"])`), tránh tràn ngang `100% + margin-inline`.
   - Gắn **đúng 1** class chiều rộng:
     - Nếu `bleed == true` → `"od-section-bleed"`
     - Ngược lại theo `content_width`: `"narrow"` → `"od-section-narrow"`, `"wide"` → `"od-section-wide"`, `"full"` → `"od-section-full"`, mặc định (`"boxed"`) → `"od-section-boxed"`.
2. **Lớp trong (`inner_cls` trên `<div class="od-section-inner ...">`):**
   - Giữ `["od-section-inner", "relative", "z-10", "w-full"]`.
   - Khi `bleed == true` hoặc `content_width == "full"`, đẩy thêm `"max-w-none"` vào `inner_cls` (giữ khớp `suite_03.rs#L473` và bảo toàn utility override rõ ràng).
   - Loại bỏ hoàn toàn `auto_px`, `max-w-3xl`, `max-w-7xl`, `max-w-screen-2xl`, `mx-auto` và `px-4 sm:px-6 lg:px-8`. Giữ `has_spacing_axis(&node.props, "padding", &["top", "bottom"])` tại `#L211` cho `spacing_y`.

#### B. Quy tắc `@layer components` trong `cms/admin/src/tailwind-public.css`

Đặt trong `@layer components` (ưu tiên thấp hơn `@layer utilities` nên mọi utility cố ý như `px-0` trên `meta.class_name` vẫn thắng được khi cần):

```css
.od-section-narrow,
.od-section-boxed,
.od-section-wide {
  padding-inline: var(--od-token-container-gutter);
}

:is(.od-container, .od-section-narrow, .od-section-boxed, .od-section-wide)
  :is(.od-section-narrow, .od-section-boxed, .od-section-wide) {
  padding-inline: 0;
}

.od-section-narrow > .od-section-inner,
.od-section-boxed > .od-section-inner,
.od-section-wide > .od-section-inner {
  margin-inline: auto;
}

.od-section-narrow > .od-section-inner {
  max-width: var(--od-token-container-narrow);
}

.od-section-boxed > .od-section-inner {
  max-width: var(--od-token-container-boxed);
}

.od-section-wide > .od-section-inner {
  max-width: var(--od-token-container-wide);
}

.od-container {
  width: 100%;
  margin-inline: auto;
  padding-inline: var(--od-token-container-gutter);
  max-width: calc(var(--od-token-container-boxed) + 2 * var(--od-token-container-gutter));
}
```

**Tính nhất quán toán học (`box-sizing: border-box`):**
- Với `B = var(--od-token-container-boxed)` và `G = var(--od-token-container-gutter)`:
  - `2-element` (`.od-section-boxed > .od-section-inner`): vùng khả dụng `W_vp - 2G`; hộp trong `max-width: B; margin-inline: auto` → **content-area = `min(B, W_vp - 2G)`**.
  - `1-element` (`.od-container`): `width: 100%; padding-inline: G; max-width: B + 2G` → hộp ngoài `min(B + 2G, W_vp)` trừ `2G` padding → **content-area = `min(B, W_vp - 2G)`**. Hai cơ chế trùng khớp **`0.00px`** ở mọi kích thước màn hình.
  - `.od-section-full` và `.od-section-bleed` không cần CSS thêm vì `<{tag}>` mặc định có `padding-inline: 0` và `.od-section-inner` mang `"max-w-none"` (`@layer utilities`).
- Safelist 6 class (`od-section-narrow`, `od-section-boxed`, `od-section-wide`, `od-section-full`, `od-section-bleed`, `od-container`) trong `cms/admin/src/tailwind-public-safelist.txt`, thêm 4 assertion bắt buộc (`.od-section-narrow`, `.od-section-boxed`, `.od-section-wide`, `.od-container`) vào `cms/admin/scripts/build-public-tailwind.mjs#L81`, rồi rebuild cả `opendash-tailwind.css` (`< 120 KiB`) và `opendash-tailwind-runtime.js` (`< 350 KiB` gzip).

---

### 4.3. Sửa `[data-od-spacing]` thành CSS Longhands theo từng cạnh (`S01`)

- Hiện trạng tại `cms/crates/opendash-core/src/field_schema/spec/types.rs#L392-L411`: `SpacingValue::format_css()` ép cạnh `None` thành `0.0`, khiến `scoped_css.rs#L276-L295` phát 4-value shorthand `padding:37px 0px 0px 0px;` đè toàn bộ các cạnh bỏ trống.
- **Giải pháp chuẩn (type-safe & không lặp formatter):**
  1. Tách một helper dùng chung nội bộ `fn format_css_scalar(raw: f64, unit: CssUnit) -> Option<String>` dùng `canonicalize_f64` (đưa `-0.0` -> `0.0`), kiểm `is_finite()`, rồi trả về chuỗi `"<num><suffix>"` dùng chung cho cả `format_css` lẫn `format_css_longhands`.
  2. Giữ nguyên `SpacingValue::format_css(&self, unit: CssUnit) -> Option<String>` cho các callers biến `--od-*` (`scoped_css.rs#L258-L264`, `field_hydrate/media_and_links.rs#L237,L250`).
  3. Bổ sung phương thức type-safe nhận enum `SpacingProperty` sẵn có (`types.rs#L192`):
     `pub fn format_css_longhands(&self, property: SpacingProperty, unit: CssUnit) -> Option<String>`
     - Ánh xạ `SpacingProperty::Padding => "padding"`, `SpacingProperty::Margin => "margin"`.
     - Duyệt 4 cạnh `[("top", self.top), ("right", self.right), ("bottom", self.bottom), ("left", self.left)]`. Nếu bất kỳ cạnh nào `Some(n)` có `!n.is_finite()`, hoặc `property == SpacingProperty::Padding && canonicalize_f64(n) < 0.0` (khớp guard ở `block_render.rs#L71-L75`), trả về `None` ngay. Nếu cả 4 cạnh đều `None`, trả về `None`.
     - Chỉ phát `format!("{prop}-{edge}:{val};")` cho những cạnh là `Some(...)`. Ví dụ `{top: 14, bottom: 14}` + `Padding` + `Px` → `Some("padding-top:14px;padding-bottom:14px;")`.
  4. Tại `cms/crates/opendash-engine/src/page/scoped_css.rs#L276-L295`, thay `sv.format_css(css_unit)` bằng `sv.format_css_longhands(spacing_prop, css_unit)` và phát trực tiếp vào rule `[data-od-spacing]` (tất cả rules sau đó đi qua `validate_safe_scoped_block_css` trong `cms/crates/opendash-template-sec/src/template_sec/composition/url_and_css.rs#L5` tại `scoped_css.rs#L491`).
  5. **Đồng bộ kiểm thử:** Cập nhật `suite_03.rs#L185` (`padding:37px 0px 0px 0px;` → `padding-top:37px;`) và `suite_04.rs#L127-L130`: vì `suite_04.rs#L96-L97` truyền tường minh `"right": 0, "left": 0` (`Some(0.0)`), output đúng sau `S01` là `margin-top:-1.5rem;margin-right:0rem;margin-bottom:2rem;margin-left:0rem;` (desktop) và `margin-top:-1rem;margin-right:0rem;margin-bottom:1rem;margin-left:0rem;` (mobile), đồng thời bổ sung test riêng trong `suite_04.rs` (hoặc `suite_05.rs`) cho trường hợp omit `left`/`right` xác minh không sinh `margin-left`/`margin-right`.

---

### 4.4. Chiến lược Áp dụng lên Codebase & Themes Hiện tại (`S02`–`S03`)

1. **Built-in `opendash-starter` (`v2.0.0`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/`):**
   - `index.html`, `archive.html`, `archive-post.html`, `taxonomy.html`: chuyển `<main id="main-content">` sang `flex-1 w-full od-container py-12 md:py-16` (các section bên trong giữ `"content_width": "full"`, không lồng gutter).
   - `page.html`, `page-layouts/default.html`, `single.html`, `single-post.html`, `search.html`: giữ nguyên chiều rộng bài viết (`max-w-4xl` / `max-w-3xl` + `px-4 sm:px-6`, inner sections `"full"`).
   - `404.html`: đổi `<section id="section-not-found">` từ `"content_width": "narrow"` sang `"content_width": "full"` (`404.html#L13`) vì `<main>` đã giữ `max-w-2xl px-4` (`404.html#L11`), tránh lồng 2 lớp padding ngang.
   - `assets/style.css`: thêm `.od-starter-header > .od-section-inner { position: static; }` vào `@media (max-width: 767px)` (`#L51`) để menu xổ ngang toàn màn hình neo theo `<header>` thay vì thụt theo hộp con `.od-section-inner`.
2. **Reference Theme `opendash-storefront-theme` & `storefront-demo/blueprint.json` (đối chiếu trạng thái thực trên `main` @ `5f08711d`):**
   - `theme.json#L33-L36`: đổi `"container_x": "1.25rem"` thành `"container_boxed": "76rem", "container_gutter": "1.25rem"`.
   - Tất cả 9 file mẫu hiện có bọc `.od-sf-container` trên `<main>` (`index.html`, `archive.html`, `taxonomy.html`, `search.html`, `404.html`, `page.html`, `single.html`, `single-product.html` tại thư mục gốc theme, cùng `page-layouts/default.html` — lưu ý `page-layouts/single.html` **không tồn tại**):
     - Gỡ `.od-sf-container` khỏi `<main>` trên tất cả 9 file (chỉ giữ `py-8` hoặc `py-16` ở `404.html`), trao quyền container `boxed` hoàn toàn cho các `core/section` bên trong giống `page-layouts/full-width.html`.
     - Trong `page-layouts/default.html#L12`, chuyển `sf-layout-default-sec` từ `"full"` sang `"boxed"` để nội dung trang dùng Default layout không bị tràn sát mép khi bỏ `.od-sf-container` ở `<main>`.
   - Gỡ `"left": 0, "right": 0` khỏi `template-part/header.html#L1`, `template-part/footer.html#L1`, `404.html#L12` và `single-product.html#L12`.
   - Cập nhật `.od-sf-container` trong `assets/style.css#L17-L21` trỏ trực tiếp về biến `--od-token-container-boxed` và `--od-token-container-gutter` theo đúng công thức `.od-container` để bất kỳ plugin/markup ngoài `core/section` nào dùng `.od-sf-container` đều đồng trục `0.00px`.
   - **Đồng bộ PR #751:** Nếu nhánh `feat/english-core-block-demos` (PR #751) merge vào `main` trước khi triển khai `S03`, cần kéo `origin/main` ở bước đồng bộ và gỡ thêm override `max-width: min(76rem, calc(100% - 2rem))` trên `.od-sf-hero > .od-section-inner` (vì `.od-section-boxed > .od-section-inner` đã tự đặt `max-width: var(--od-token-container-boxed)` và `<section>` ngoài đã mang gutter).
3. **Reference Theme `opendash-starter-theme` (`cms/examples/themes/opendash-starter-theme/`):**
   - Trong `theme.json#L330-L346`, khai báo `"spacing": { "container_boxed": "1140px", "container_gutter": "2rem" }` (cần thiết để `Header` / `Footer` đồng bộ với kích thước `1140px` của theme).
   - Trong `assets/style.css`: cập nhật `.ods-container` (`#L8`) dùng `width: 100%; margin-inline: auto; padding-inline: var(--od-token-container-gutter); max-width: calc(var(--od-token-container-boxed) + 2 * var(--od-token-container-gutter));`, xóa `@media(max-width:1023px)` & `@media(max-width:767px)` `.ods-container` width overrides (`#L142-L143`), và xóa toàn bộ rule `.od-editable-header>.od-section-inner.max-w-7xl, .od-editable-footer>.od-section-inner.max-w-7xl` (`#L162`, `#L173-L174`). Khi đó cả `<header>`, `<footer>` lẫn `<main class="ods-container">` dùng chung một token/breakpoint và thẳng mép tại mọi độ rộng màn hình (không xảy ra trừ hai lần gutter).
4. **Rủi ro tương thích cho theme bên thứ ba (`External Themes`) — Đánh đổi chấp nhận được:**
   - Kể cả với `"tailwind": "core"` lẫn `"tailwind": "none"`, `core/section` sẽ không còn phát `.max-w-3xl`/`.max-w-7xl`/`.max-w-screen-2xl`/`.px-4 sm:px-6 lg:px-8` trên `.od-section-inner`. Mọi theme bên thứ ba muốn target hộp trong phải nhắm `.od-section > .od-section-inner` (không gắn kèm `.max-w-7xl`), và muốn nội dung chạm sát mép màn hình phải bật `bleed: true` hoặc `content_width: "full"` thay vì đặt `padding.left/right = 0`. Quy tắc này được ghi rõ trong `.agents/skills/opendash-theme-authoring/references/{theme-contract.md,studio-blocks-catalog.md}` và `schemas.rs#L386`.

---

## 5. Alternatives Considered

1. **Phương án A (Bác bỏ): Giữ nguyên `blocks_section.rs`, chỉ xóa `left: 0, right: 0` trong template từng theme.**
   - *Lý do bác bỏ:* Không giải quyết tận gốc. Bất kỳ lúc nào người dùng mở Studio chỉnh `Padding` (nhập `left: 0` hoặc chỉnh mỗi `top: 14` khiến fallback `scoped_css` ghi `0px` cho 3 cạnh kia), trục container vẫn vỡ lại; đồng thời vẫn không thể đổi bề rộng container qua `design_tokens.spacing`.
2. **Phương án B (Bác bỏ): Thêm nhóm `containers` mới vào `ThemeDesignTokens` và bảng 15 biến responsive (`container-gutter-{mobile,tablet,desktop}`, `container_x`).**
   - *Lý do bác bỏ:* Phá vỡ JSON schema của `theme.json`, `blueprint.json`, MCP `update_design_tokens`, REST `/api/v1/design-tokens` (nếu thêm group mới), và tạo bẫy UX khi khai báo thêm token theo từng breakpoint mà không theme nào trong core cần. Chỉ giữ đúng 4 token (`container-narrow`, `container-boxed`, `container-wide`, `container-gutter`) trong `spacing` đã sẵn có là tối giản và đủ đáp ứng.
3. **Phương án C (Bác bỏ): Gộp 2 thẻ DOM của `core/section` thành 1 thẻ `<div>` duy nhất (`.od-section.od-container`).**
   - *Lý do bác bỏ:* Phá vỡ `surface`/`bg_image`/`bg_video`/`border` full-bleed và làm gãy selector Studio E2E `> .od-section-inner` (`cms/scripts/studio_template_regions_e2e.py#L183`).

---

## 6. Non-Functional Requirements

- **Kích thước gói Static & Runtime:** Sau khi cập nhật `tailwind-public.css` và `tailwind-public-safelist.txt`, bundle biên dịch `opendash-tailwind.css` giữ nguyên dưới trần `120 KiB` (`build-public-tailwind.mjs`) và `opendash-tailwind-runtime.js` dưới `350 KiB` gzip (`build-public-tailwind-runtime.mjs`).
- **Giới hạn độ dài tệp nguồn (`<= 600 LOC`):** Tôn trọng `check-standards.py#L773-L810`; mọi test mới bổ sung vượt ngưỡng `600` dòng (cụ thể `suite_03.rs` đã `582/600` LOC) được tách sang module mới `suite_05.rs` trong `m6_s05_tests/`.
- **Bảo mật CSS & Validation:** Mọi override `design_tokens.spacing.*` đi qua `ThemeDesignTokens::validate()` (`design_tokens.rs#L64-L88`); longhands từ `format_css_longhands` nhận enum `SpacingProperty`, kiểm `f64::is_finite()`, chặn padding âm, và đầu ra `scoped_css.rs` đi qua `validate_safe_scoped_block_css` (`url_and_css.rs#L5`).
- **Bảo toàn dữ liệu & Zero Migration:** Không sửa bảng SQLite nào (`0` migrations); mọi `BuilderDocument` hiện có tiếp tục parse và render hợp lệ `100%`.
- **Tương thích CSP & Trình duyệt:** `max-width: calc(...)` (luôn có đơn vị ở số hạng `"0px"`) và CSS Custom Properties `:root` + `@media (min-width: ...)` là CSS chuẩn, hoạt động đồng nhất trong `<iframe sandbox>` (`script-src 'none'`) của Studio.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| Action | File | Role & Planned Changes |
| --- | --- | --- |
| Modify | `cms/crates/opendash-core/src/field_schema/spec/types.rs` | Thêm helper `format_css_scalar` dùng chung và `pub fn format_css_longhands(&self, property: SpacingProperty, unit: CssUnit) -> Option<String>`. |
| Modify | `cms/crates/opendash-core/src/field_schema/tests/tests/suite_02.rs` | Bổ sung unit tests cho `format_css_longhands` (partial sides, `-0.0 -> 0px`, padding âm trả `None`, margin âm hợp lệ, `NaN -> None`). |
| Modify | `cms/crates/opendash-engine/src/page/scoped_css.rs` | Đổi nhánh `[data-od-spacing]` (`L276-L295`) sang gọi `sv.format_css_longhands(spacing_prop, css_unit)`. |
| Modify | `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/suite_04.rs` | Cập nhật `L127-L130` (`margin-top:-1.5rem;margin-right:0rem;margin-bottom:2rem;margin-left:0rem;` / bản mobile tương ứng) khớp input `L96-L97`. |
| Modify | `cms/crates/opendash-core/src/theme/design_tokens.rs` | Cập nhật `merge` xóa alias `-`/`_` & `container` khi bị ghi đè; `validate` & `to_css_variables` chuẩn hóa `"0"` -> `"0px"` và chặn giá trị phi `<length>` / tự chu trình cho 4 token `container*`. |
| Modify | `cms/crates/opendash-core/src/theme/tests/tests/mod.rs` | Thêm unit test cho `ThemeDesignTokens` merge alias shadowing (`-` vs `_`), chuẩn hóa `"0px"`, và từ chối giá trị `"none"` / `"1200"` / vòng lặp trên `container*`. |
| Modify | `cms/crates/opendash-engine/src/page/blocks_section.rs` | Gỡ bỏ `auto_px` và `max-w-* px-4 sm:px-6 lg:px-8`; gán `od-section-{narrow,boxed,wide,full,bleed}` lên `<{tag}>`, bỏ `w-full` khi có margin ngang, giữ `max-w-none` trên `.od-section-inner` chỉ khi `full` hoặc `bleed`. |
| Modify | `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/suite_03.rs` | Cập nhật `L185` (trong S01: `padding-top:37px;`), `L172` (trong S02: `od-section-boxed` + `od-section-inner relative z-10 w-full px-4 py-10`) và `L507-L582` (`section_content_width_*`), giữ file `<= 585` LOC. |
| Create | `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/suite_05.rs` | Module test mới cho nested section gutter context, margin ngang bỏ `w-full`, partial longhand omit `left/right` và CSS `container*` token verification. |
| Modify | `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/mod.rs` | Đăng ký `mod suite_05;`. |
| Modify | `cms/crates/opendash-server/src/routes/commerce/public_storefront.rs` | Gọi `crate::routes::public_content::apply_design_tokens_override` tại cả 2 điểm `#L336-L340` và `#L511-L513` để toàn bộ route Commerce (`/shop`, `/product-category/*`, `/cart`, `/checkout`, `/account`) honor container override. |
| Modify | `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs` | Gọi `crate::routes::public_content::apply_design_tokens_override` tại `#L310-L314` để plugin theme-layout routes đồng bộ container override. |
| Modify | `cms/admin/src/tailwind-public.css` | Khai báo `:root` 4 biến `--od-token-container-{narrow,boxed,wide,gutter}` (`@media 640px` / `1024px`) + `@layer components` rules cho `.od-section-{narrow,boxed,wide}`, nested gutter neutralization và `.od-container`. |
| Modify | `cms/admin/src/tailwind-public-safelist.txt` | Safelist `od-section-narrow`, `od-section-boxed`, `od-section-wide`, `od-section-full`, `od-section-bleed`, `od-container`. |
| Modify | `cms/admin/scripts/build-public-tailwind.mjs` | Thêm `.od-section-narrow`, `.od-section-boxed`, `.od-section-wide`, `.od-container` vào danh sách required CSS checks (`L81`). |
| Modify | `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` | Artifact build lại từ `npm --prefix cms/admin run build:public-tailwind`. |
| Modify | `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js` | Artifact build lại từ `npm --prefix cms/admin run build:public-tailwind-runtime`. |
| Modify | `cms/crates/opendash-server/src/builtin_themes/opendash-starter/{index,archive,archive-post,taxonomy,404}.html`, `assets/style.css` | Đổi `<main>` sang `od-container` cho 4 route danh mục/trang chủ; sửa `404.html#L13` sang `"content_width": "full"`; thêm `.od-starter-header > .od-section-inner { position: static; }` mobile trong `style.css`. |
| Modify | `cms/examples/themes/opendash-storefront-theme/{theme.json,assets/style.css,template-part/{header,footer}.html,page-layouts/default.html,index.html,page.html,single.html,single-product.html,archive.html,taxonomy.html,search.html,404.html}` | Chuẩn hóa `design_tokens.spacing`, `.od-sf-container`, gỡ `.od-sf-container` khỏi `<main>` trên toàn bộ 9 template (chuyển `default.html#L12` sang `"boxed"`), bỏ `left: 0, right: 0` trên `header/footer/404/single-product` *(và dọn `.od-sf-hero > .od-section-inner` nếu PR #751 đã merge)*. |
| Modify | `cms/examples/themes/opendash-starter-theme/{theme.json,assets/style.css}` | Khai báo `container_boxed: "1140px"` + `container_gutter: "2rem"` trong `theme.json`; đồng bộ `.ods-container` & bỏ `.od-editable-header>.od-section-inner.max-w-7xl` overrides trong `assets/style.css`. |
| Modify | `cms/crates/opendash-core/src/schemas.rs`, `.agents/skills/opendash-theme-authoring/references/{assets-js-and-functions.md,theme-contract.md,studio-blocks-catalog.md}` | Cập nhật tài liệu 4 token `container-*`, `.od-container`, quy tắc không bọc `core/section` boxed trong `.od-container`, và hành vi full-bleed `bleed: true`. |
| Create | `cms/scripts/section_container_tokens_e2e.py` | Kịch bản Chrome Playwright E2E kiểm tra đồng trục `<= 0.5px`, token override trên SSR + Commerce + Studio Preview ở `1440×900`, `768×1024`, `390×844`. |

---

### Slice S01: Per-Side Spacing Longhands (`[data-od-spacing]`) & Container Token Validation

* **Dependencies:** None
* **File Ownership:**
  - `cms/crates/opendash-core/src/field_schema/spec/types.rs` *(Modify)*
  - `cms/crates/opendash-core/src/field_schema/tests/tests/suite_02.rs` *(Modify)*
  - `cms/crates/opendash-core/src/theme/design_tokens.rs` *(Modify)*
  - `cms/crates/opendash-core/src/theme/tests/tests/mod.rs` *(Modify)*
  - `cms/crates/opendash-engine/src/page/scoped_css.rs` *(Modify)*
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/suite_03.rs` *(Modify: dòng `L185`)*
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/suite_04.rs` *(Modify: dòng `L127-L130`)*
* **Acceptance Criteria:**
  1. `SpacingValue::format_css_longhands(&self, property: SpacingProperty, unit: CssUnit) -> Option<String>` dùng enum `SpacingProperty`, chia sẻ `format_css_scalar` với `format_css`, phát đúng các cạnh `Some(...)`, trả `None` khi cả 4 cạnh `None` / gặp non-finite / `Padding` có số âm, và giữ nguyên `SpacingValue::format_css`.
  2. `scoped_css.rs` sinh CSS longhands cho nhánh `[data-od-spacing]` trên cả 3 breakpoint (`desktop`, `tablet`, `mobile`), đi qua `validate_safe_scoped_block_css`.
  3. `ThemeDesignTokens` khử shadowing alias (`-` / `_` và `container`) khi `merge`, chuẩn hóa `"0"` -> `"0px"` cho các key `container*` trong `to_css_variables`, và từ chối giá trị phi `<length>` hoặc vòng lặp trên key `container*` trong `validate`.
  4. Toàn bộ assertions `suite_02.rs`, `suite_03.rs#L185`, `suite_04.rs#L127-L130` và `theme/tests/tests/mod.rs` phản ánh đúng logic mới và `python3 cms/scripts/run-tests.py --check` đạt Tầng 0.
* **Rollback:** `git checkout` 7 file thuộc `S01`; không tác động DB hay public asset.

### Slice S02: Token-First Section Container Engine, Public Tailwind Bundles & Commerce Token Hook

* **Dependencies:** `S01`
* **File Ownership:**
  - `cms/crates/opendash-engine/src/page/blocks_section.rs` *(Modify)*
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/suite_03.rs` *(Modify: dòng `L172` và `L507-L582`)*
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/suite_05.rs` *(Create)*
  - `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/mod.rs` *(Modify)*
  - `cms/crates/opendash-server/src/routes/commerce/public_storefront.rs` *(Modify: dòng `L336-L340` và `L511-L513`)*
  - `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs` *(Modify: dòng `L310-L314`)*
  - `cms/admin/src/tailwind-public.css` *(Modify)*
  - `cms/admin/src/tailwind-public-safelist.txt` *(Modify)*
  - `cms/admin/scripts/build-public-tailwind.mjs` *(Modify)*
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` *(Modify — generated)*
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js` *(Modify — generated)*
* **Acceptance Criteria:**
  1. `render_section` gắn đúng class `od-section-{narrow|boxed|wide|full|bleed}` lên thẻ ngoài `<{tag}>` (bỏ `"w-full"` khi có margin ngang), bỏ hoàn toàn `auto_px` / `max-w-{3xl,7xl,screen-2xl}` / `px-4 sm:px-6 lg:px-8` khỏi `.od-section-inner` (chỉ giữ `"max-w-none"` khi `full` hoặc `bleed`).
  2. `tailwind-public.css` định nghĩa 4 token `--od-token-container-{narrow,boxed,wide,gutter}` (responsive `@media 640px` & `1024px`) cùng `.od-section-{narrow,boxed,wide}`, nested-gutter neutralization và `.od-container` trong `@layer components`.
  3. `npm --prefix cms/admin run build:public-tailwind` (`< 120 KiB`, assert đủ 4 selector `.od-section-narrow`, `.od-section-boxed`, `.od-section-wide`, `.od-container`) và `npm --prefix cms/admin run build:public-tailwind-runtime` (`< 350 KiB` gzip) thành công.
  4. `public_storefront.rs` (`#L336-L340` & `#L511-L513`) và `extensions/theme_layout.rs` (`#L310-L314`) áp dụng `apply_design_tokens_override` đồng bộ với các route công khai khác; `suite_03.rs` (`<= 600` LOC) và `suite_05.rs` bao phủ đầy đủ 5 width modes, margin ngang, partial longhands & nested container; `run-tests.py --check` và `npm --prefix cms/admin run typecheck` đạt Tầng 0.
* **Rollback:** `git checkout` các file thuộc `S02` và rebuild 2 public Tailwind artifacts về gốc.

### Slice S03: Theme Adoption (Built-in Starter, Reference Themes) & Authoring Contract Sync

* **Dependencies:** `S02` *(đồng bộ `origin/main` trước khi sửa 2 example themes nếu PR #751 đang chờ merge)*
* **File Ownership:**
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/index.html` *(Modify)*
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/archive.html` *(Modify)*
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/archive-post.html` *(Modify)*
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/taxonomy.html` *(Modify)*
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/404.html` *(Modify)*
  - `cms/crates/opendash-server/src/builtin_themes/opendash-starter/assets/style.css` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/theme.json` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/assets/style.css` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/template-part/header.html` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/template-part/footer.html` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/page-layouts/default.html` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/index.html` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/page.html` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/single.html` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/single-product.html` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/archive.html` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/taxonomy.html` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/search.html` *(Modify)*
  - `cms/examples/themes/opendash-storefront-theme/404.html` *(Modify)*
  - `cms/examples/themes/opendash-starter-theme/theme.json` *(Modify)*
  - `cms/examples/themes/opendash-starter-theme/assets/style.css` *(Modify)*
  - `cms/crates/opendash-core/src/schemas.rs` *(Modify)*
  - `.agents/skills/opendash-theme-authoring/references/assets-js-and-functions.md` *(Modify)*
  - `.agents/skills/opendash-theme-authoring/references/theme-contract.md` *(Modify)*
  - `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md` *(Modify)*
* **Acceptance Criteria:**
  1. `opendash-starter` (`index`, `archive`, `archive-post`, `taxonomy` dùng `od-container`, `404.html` bỏ double-padding, mobile drawer `position: static` toàn màn hình), `opendash-storefront-theme` (bỏ `.od-sf-container` khỏi `<main>` trên 9 template, đổi `default.html` sang `"boxed"`, bỏ `left: 0, right: 0` và `container_x`) và `opendash-starter-theme` (đặt `"container_boxed": "1140px", "container_gutter": "2rem"`, đồng bộ `.ods-container` và bỏ rule `.od-editable-header>.od-section-inner.max-w-7xl`) đều không còn lệch mép Header/Footer vs Body.
  2. `schemas.rs` và `.agents/skills/opendash-theme-authoring/` tài liệu hóa chính xác 4 token `container-*`, `.od-container`, nested gutter behavior và quy tắc full-bleed `bleed: true`.
  3. Sau bước build binary ở Tầng 1, `check_theme_quality.py` đạt `0` lỗi / `0` cảnh báo trên cả 3 themes; `pack-plugin.py --verify` (`cms/packages/opendash-theme-kit/`) và `sync_contract_check.py` đạt `0` drift.
* **Rollback:** `git checkout` toàn bộ files của `S03`; rebuild nếu đã thay đổi embedded `opendash-starter`.

### Slice S04: Browser Container Alignment E2E & Verification Suite

* **Dependencies:** `S03`
* **File Ownership:**
  - `cms/scripts/section_container_tokens_e2e.py` *(Create)*
* **Acceptance Criteria:**
  1. Site A (`opendash-storefront-theme` + `storefront-demo/blueprint.json`) và Site B (built-in `opendash-starter` kiểm chứng route `.od-container` trên `/` cùng `header`/`footer` `core/section`) đo `getBoundingClientRect().left/right` ở `1440×900`, `768×1024`, `390×844`: Header, Footer, các section `boxed` và `.od-container` lệch tối đa `<= 0.5px`; section `full` / `bleed: true` tràn sát biên `0px` / `innerWidth`.
  2. Gọi `GET /api/v1/design-tokens` lấy `ETag: "vN"` rồi `PUT /api/v1/design-tokens` kèm `If-Match: "vN"` và body `{"tokens": {"spacing": {"container_boxed": "1000px", "container_gutter": "40px"}}}` (sử dụng token `design:write`), xác minh cả Public `/`, Commerce `/shop`, `/product-category/*` và Studio Preview `<iframe sandbox>` co về đúng bề rộng `1000px` với gutter `40px`, không có lỗi console/CSP/overflow ngang.
  3. Các bài E2E hồi quy `studio_template_regions_e2e.py` và `studio_tailwind_and_blueprint_import_e2e.py` pass (`studio_editable_parts_e2e.py` so pixel với `--baseline-binary` chưa sửa nên không nằm trong tiêu chí regression này).
* **Rollback:** Xóa `cms/scripts/section_container_tokens_e2e.py`.

### Verification Plan

Tuân thủ quy trình kiểm chứng 3 tầng theo `AGENTS.md` (lưu ý `worktree.py` đặt binary tại `CARGO_TARGET_DIR/debug/opendash` hoặc `cms/target/debug/opendash`):

- **Tầng 0 (giữa các Slice trung gian `S01`–`S03`):**
  ```bash
  python3 cms/scripts/run-tests.py --check
  npm --prefix cms/admin run typecheck
  ```
- **Tầng 1 (gom 1 đợt sau khi xong `S01`–`S04` và đồng bộ `origin/main` ở cuối Bước 5):**
  ```bash
  npm --prefix cms/admin run build:public-tailwind
  npm --prefix cms/admin run build:public-tailwind-runtime
  npm --prefix cms/admin run build
  npm --prefix cms/admin run test:studio-components
  node --test cms/scripts/test_starter_theme_browser.mjs
  cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server
  BIN="${CARGO_TARGET_DIR:-cms/target}/debug/opendash"
  python3 cms/scripts/check-tier1-fast.py
  python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py
  python3 cms/packages/opendash-theme-kit/pack-plugin.py --verify
  python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --opendash-bin "$BIN" cms/crates/opendash-server/src/builtin_themes/opendash-starter
  python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --opendash-bin "$BIN" cms/examples/themes/opendash-starter-theme
  python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --opendash-bin "$BIN" cms/examples/themes/opendash-storefront-theme
  cargo test --manifest-path cms/Cargo.toml --locked -p opendash-core
  python3 cms/scripts/run-tests.py --changed
  .venv-e2e/bin/python cms/scripts/section_container_tokens_e2e.py --binary "$BIN"
  .venv-e2e/bin/python cms/scripts/studio_template_regions_e2e.py --binary "$BIN"
  .venv-e2e/bin/python cms/scripts/studio_tailwind_and_blueprint_import_e2e.py --binary "$BIN"
  git diff --check
  ```
- **Tầng 2 (theo đợt release sau khi gom 3–5 tính năng hoặc khi Owner yêu cầu):**
  ```bash
  python3 cms/scripts/run-tests.py --group all --release
  ```
