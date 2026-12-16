# Customize Studio IA, Core Built-in Page Layouts & Inspector UX (`studio-layout-ux-and-core-page-layouts`)

- **Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
- **Slug:** `studio-layout-ux-and-core-page-layouts`
- **Date:** 2026-12-16
- **Author:** Orion / Elephant
- **Approved By:** Owner
- **Approval Evidence:** Owner approved in chat on 2026-12-16 ("duyệt").
- **Baseline:** `main` @ `8a35118d`
- **Migrations:** None (`0` SQL migrations)
- **Dependencies:** None (zero new Cargo crates or npm packages; no Plugin ABI change)
- **Goldfish Review:** Round 1 across Design Critic (`0 Blocker, 4 Major, 5 Minor, 1 Nit`), Codebase Quality Auditor (`2 Blocker, 4 Major, 3 Minor, 1 Nit`), and Implementation Readiness Lead (`3 Blocker, 6 Major, 4 Minor, 1 Nit`) — all findings resolved; Round 2 verified **0 Blocker / 0 Major** across all 3 reviewers (applied the shared Round 2 Nit placing `resolveInspectorPolicyPlacement` in pure `.ts` module `nodePolicy.ts`).

---

## 1. Overview & Goals

Customize Studio (`#/studio/*`) hiện có bốn điểm chưa khớp kỳ vọng người dùng khi làm việc với theme thực tế (ví dụ `gom-lang-moc` hoặc theme tối giản không khai báo đủ `page_layouts`):

1. **Mục `Header & footer` bị phình to bởi mọi template part:** [`studioTemplateGroups.ts`](../../cms/admin/src/studio/studioTemplateGroups.ts#L81-L84) đẩy toàn bộ `group === 'parts' || kind === 'part'` vào bucket `headerFooter`, làm danh sách `Header & footer` lẫn cả các part nội dung/cửa hàng/tin tức (`shop-picks`, `news-intro`, `Part: byline`, ...).
2. **Mục `Pages` thiếu các trang hệ thống và Core chưa cung cấp sẵn bộ `page_layouts` chuẩn:**
   - Trong Studio IA, các trang hệ thống (`index`, `search`, `not_found`, `singular`) đang nằm ở `Core templates` thay vì `Pages`.
   - Khi theme chỉ khai báo một phần `page_layouts` (như `gom-lang-moc` chỉ khai báo `full_width`) hoặc không khai báo `page_layouts`, cả `Pages` trong Studio lẫn trình chọn `Page Template / Layout` của trình sửa Page đều thiếu các layout chuẩn (`default`, `full_width`, `canvas`).
3. **Khung `Shared component` chiếm nhiều diện tích và che phần chỉnh thuộc tính:** [`StudioSharedUsage.tsx`](../../cms/admin/src/studio/StudioSharedUsage.tsx#L1-L12) render đoạn mô tả dài cố định và danh sách bullet dọc ngay phía trên cây block lẫn Inspector, đẩy vùng thao tác chính xuống dưới.
4. **Hộp `Editing policy` đứng đầu Inspector ở mọi block:** [`BuilderInspector.tsx`](../../cms/admin/src/builder/BuilderInspector.tsx#L204-L220) đặt hộp dropdown `Editing policy` lên trên các trường thiết kế chính (`Content Width`, `Height`, `Surface`, ...) ngay cả khi block đang ở trạng thái mặc định `Inherit`.

### Mục tiêu cụ thể

1. `Header & footer` trong Studio **chỉ hiển thị đúng `part:header` và `part:footer`**. Các part dùng chung khác được tách thành mục riêng **`Shared parts`** ngay bên dưới (chỉ hiện khi theme có ít nhất 1 part ngoài `header`/`footer`, đồng thời vẫn tra cứu được trong `All templates & parts`).
2. Nhóm **`Pages`** trong Studio chứa đầy đủ **Page templates & layouts** (kể cả theme và Core) và **System pages** (`index`, `search`, `not_found`, `singular`); đồng thời **tầng Core** cung cấp sẵn bộ 3 Page Layout chuẩn (`default`, `full_width`, `canvas`) cho mọi active theme (theme tự khai báo cùng `key` luôn thắng và giữ nguyên nhãn/chrome/HTML riêng).
3. Thanh **`Shared component`** thu gọn theo **Phương án A**: thanh 1 dòng cố định phía trên vùng cuộn kèm popover danh sách layout sử dụng, và tự ẩn khi đang ở màn hình Inspector thuộc tính block (`builderView === 'properties'`).
4. Hộp **`Editing policy`** chỉ giữ cảnh báo/selector ở đầu Inspector khi block đang chịu khóa (`source`) hoặc tự sở hữu khóa (`source.id === node.id`); với block không khóa (`!source`) hoặc kế thừa khóa không cứng (`source.id !== node.id && !fixed`), dropdown `Editing policy` được chuyển gọn vào nhóm thu gọn `Block attributes & visibility` ở cuối Inspector.

### Non-Goals

- Không tạo SQL migration mới, không đổi schema bảng `template_overrides` hoặc `content_entries.page_layout_key`.
- Không thay đổi/đột biến `ThemeManifest.page_layouts` hay `ActiveTheme.page_layouts`: Theme File Editor, Theme Audit nguồn file, Theme Export, `source_media_graph::capture()` và `override_awareness` tiếp tục đọc đúng file/manifest do theme sở hữu.
- Không cho phép tạo hay lưu `template_overrides` khi site chưa chọn active theme (`active.is_none()` / `templates.is_none()`): chế độ không có active theme vẫn rơi về `CoreFallback` chỉ đọc như cũ.
- Không thêm nút tạo layout mới tùy ý trên UI (`canCreateLayout`), không đổi cơ chế `X-OpenDash-Policy-Only: 1` hay `NodeEditPolicy` của server ([`node_policy.rs`](../../cms/crates/opendash-core/src/builder/node_policy.rs#L6-L16)).

---

## 2. Technical Architecture

### 2.1. Strict `Header & footer` vs Dedicated `Shared parts` (`cms/admin/src/studio/`)

- **Phân loại bucket tại [`studioTemplateGroups.ts`](../../cms/admin/src/studio/studioTemplateGroups.ts#L11-L94):**
  - Thêm `sharedParts: StudioTargetItem[]` vào `StudioTemplateBuckets`.
  - Khi `item.group === 'parts' || kind === 'part'`, trích `partKey`:
    ```ts
    const partKey = item.target.part_key
      ?? (item.canonical_target_key.startsWith('part:') ? item.canonical_target_key.slice(5) : '');
    ```
  - Nếu `partKey === 'header' || partKey === 'footer'` → đẩy vào `headerFooter`.
  - Mọi `part` khác (`partKey !== 'header' && partKey !== 'footer'`) → đẩy vào `sharedParts`.
  - Export hàm thuần `partitionSharedPartsGroup(items: readonly StudioTargetItem[])` trả `{ primary: StudioTargetItem[]; advanced: StudioTargetItem[] }` (`advanced` gồm các item có `item.part_editor?.group === 'advanced'`).
- **Điều hướng gốc tại [`StudioRootMenu.tsx`](../../cms/admin/src/studio/StudioRootMenu.tsx#L91-L105):**
  - Giữ hàng `Header & footer` (`testId="studio-nav-group-header-footer"`, hash `#/studio/templates-group/header-footer`, badge `String(templateBuckets.headerFooter.length)`).
  - Ngay bên dưới `Header & footer`, render hàng **`Shared parts`** (`testId="studio-nav-group-parts"`, hash `#/studio/templates-group/parts`, badge `String(templateBuckets.sharedParts.length)`) **chỉ khi `templateBuckets.sharedParts.length > 0`**.
- **Hiển thị nhóm `parts` tại [`StudioTemplateGroupList.tsx`](../../cms/admin/src/studio/StudioTemplateGroupList.tsx#L49-L103) và [`useStudioMode1Controller.ts`](../../cms/admin/src/studio/useStudioMode1Controller.ts#L197-L209):**
  - `useStudioMode1Controller.ts`: ánh xạ `gk === 'parts'` sang `__('Shared parts')`.
  - `StudioTemplateGroupList.tsx`: bổ sung nhánh early-return tường minh cho `groupKey === 'parts'`:
    - Nếu `buckets.sharedParts.length === 0`, gọi `renderTargetRows([])` (`"No templates in this section."`).
    - Dùng `partitionSharedPartsGroup(buckets.sharedParts)`:
      - `primary` render trong `<StudioGroupSection>` **không gắn nhãn** (`label={undefined}`, tránh thêm chuỗi phụ không cần thiết).
      - `advanced` render trong `<StudioGroupSection label={__('Advanced parts')}>` (chỉ ẩn section nào rỗng), đảm bảo mọi part đều mở được trực tiếp từ `Shared parts` lẫn `All templates & parts`.

### 2.2. Complete `Pages` Group & Core Built-in Page Layouts

#### 2.2.A. Studio `Pages` IA (`studioTemplateGroups.ts` & `StudioTemplateGroupList.tsx`)

- **Phân loại bucket tại [`studioTemplateGroups.ts`](../../cms/admin/src/studio/studioTemplateGroups.ts#L86-L124):**
  - Đưa toàn bộ template thuộc trang vào `buckets.pages` (kiểm tra trước nhánh `blog`/`commerce`/`cpt`):
    - `kind === 'page'` (`Default Page`),
    - `kind === 'page_layout'` (cả theme lẫn Core built-in),
    - `(kind === 'single' || kind === 'singular') && contentType === 'page'` (ví dụ `single:type:page:slug:*`),
    - `kind === 'single_custom' && (!contentType || contentType === 'page')`,
    - **System / Core page templates:** `(kind === 'index' || kind === 'search' || kind === 'not_found' || kind === 'singular') && !contentType`.
  - **Giới hạn đã biết (Known Limitation):** Vì [`ThemeTemplateDecl::candidate()`](../../cms/crates/opendash-core/src/theme/declarations.rs#L224-L236) gán `content_type: None` cho mọi `SingleCustom`, mọi `single_custom` tiếp tục nằm trong `Pages` (giữ đúng hành vi hiện tại, không thay đổi hợp đồng `StudioTargetItem` để thêm `allowed_types`).
  - `buckets.core` giữ lại các generic fallback không thuộc trang (`single`, `archive`, `taxonomy` và các fallback chưa phân nhóm khác).
  - Export hàm thuần `partitionPagesGroup(items: readonly StudioTargetItem[])` trả `{ layouts: StudioTargetItem[]; systemPages: StudioTargetItem[] }`:
    - `systemPages`: `(item.target.kind === 'index' || item.target.kind === 'search' || item.target.kind === 'not_found' || item.target.kind === 'singular') && !item.target.content_type`
    - `layouts`: phần còn lại (`page`, `page_layout`, `single_custom`, `page-*`).
- **Hiển thị phân đoạn trong `groupKey === 'pages'` tại [`StudioTemplateGroupList.tsx`](../../cms/admin/src/studio/StudioTemplateGroupList.tsx#L49-L103):**
  - Bổ sung nhánh early-return tường minh cho `groupKey === 'pages'`: giữ nút `+ New page layout` khi `canCreateLayout && onOpenCreateLayout`; nếu `buckets.pages.length === 0` thì render `renderTargetRows([])`; ngược lại dùng `partitionPagesGroup(buckets.pages)` render `<StudioGroupSection label={__('Page templates & layouts')}>` và `<StudioGroupSection label={__('System pages')}>` (ẩn section rỗng).
- **Màn hình `All templates & parts` & lọc `"Editable only"` tại [`StudioTargetList.tsx`](../../cms/admin/src/studio/StudioTargetList.tsx#L44-L56):**
  - `All templates & parts` (`StudioTargetList.tsx`) tiếp tục phân nhóm theo `item.group` từ backend (`Core templates` cho `index`/`search`/`not_found`, `Page layouts` cho `page_layout:*`), giữ nguyên cấu trúc cho người dùng kỹ thuật.
  - Cập nhật điều kiện `editable` tại `#L46` để nhận diện `item.target.kind === 'page_layout'` (vì Core Page Layout có `has_theme_source = false` khi theme không tự khai báo nhưng vẫn chỉnh sửa được trong Studio khi có active theme):
    ```ts
    (!editable || (
      item.editor_kind === 'builder'
      && !item.inherited_target_key
      && (item.has_theme_source || item.override_id !== null || item.target.kind === 'page_layout')
    ))
    ```

#### 2.2.B. Core Built-in Page Layouts trong Rust (`opendash-core`, `opendash-engine`, `opendash-server`)

1. **Module thuần Core `cms/crates/opendash-core/src/theme/core_page_layouts.rs` (export từ `opendash_core::theme`):**
   - Định nghĩa hai kiểu thuần:
     - `CorePageLayout { pub key: &'static str, pub label: &'static str, pub chrome: PageLayoutChrome, pub html: &'static str }`
     - `EffectivePageLayout { pub key: String, pub label: String, pub chrome: PageLayoutChrome, pub is_core_default: bool }`
   - Toàn bộ 3 Core Page Layouts đều dùng vỏ HTML đầy đủ hợp chuẩn [`full_document.rs`](../../cms/crates/opendash-template-sec/src/document/full_document.rs#L103-L209) (đúng 1 `<!doctype html>`, 1 `<html>`, 1 `<head>` chứa `<meta charset="utf-8">`, `<meta name="viewport" content="width=device-width,initial-scale=1">`, `{{ od_head() }}`, và 1 `<body>` kết thúc bằng `{{ od_footer() }}`):
     ```html
     <!doctype html>
     <html lang="{{ locale.language_tag }}" dir="{{ locale.direction }}">
     <head>
     <meta charset="utf-8">
     <meta name="viewport" content="width=device-width,initial-scale=1">
     {{ od_head() }}
     </head>
     <body>
     <!-- [optional header/footer + <main> + od:layout] -->
     {{ od_footer() }}
     </body>
     </html>
     ```
   - Chi tiết 3 layout chuẩn cố định theo thứ tự:
     - **`default`** (`label: "Default (Standard Container)"`, `chrome: PageLayoutChrome::Default`):
       - Có `{{ od_part("header") }}` trước `<main id="main-content" class="od-core-layout od-core-layout-default py-8">` và `{{ od_part("footer") }}` sau `</main>`.
       - Bên trong `<!-- od:layout {"key":"main"} -->`:
         - `core/section` (`id: "core-layout-default-section"`, `props: {"tag":"section","content_width":"boxed"}`, `meta: {"class_name":"od-route-section","name":"Layout Content"}`) — chủ đích dùng `"boxed"` để layout mặc định tự có khung chứa căn giữa qua Core Tailwind mà không phụ thuộc class riêng của theme.
         - `core/row` (`id: "core-layout-default-row"`, `props: {"columns":1,"layout_mode":"equal","gap":0}`, `meta: {"class_name":"od-template-row"}`)
         - `core/column` (`id: "core-layout-default-column"`, `props: {"span":12}`)
         - `core/entry-title` (`id: "core-layout-default-title"`, `props: {"tag":"h1","size":"4xl"}`, `meta: {"class_name":"od-route-title mb-8"}`)
         - `core/entry-content` (`id: "core-layout-default-content"`, `props: {"prose_style":"none"}`, `meta: {"class_name":"od-route-content"}`)
     - **`full_width`** (`label: "Full Width (Builder)"`, `chrome: PageLayoutChrome::Default`):
       - Có `{{ od_part("header") }}` trước `<main id="main-content" class="od-core-layout od-core-layout-full-width w-full">` và `{{ od_part("footer") }}` sau `</main>`.
       - Bên trong `<!-- od:layout {"key":"main"} -->`:
         - `core/section` (`id: "core-layout-wide-section"`, `props: {"tag":"section","content_width":"full"}`, `meta: {"class_name":"od-route-section","name":"Layout Content"}`)
         - `core/row` (`id: "core-layout-wide-row"`, `props: {"columns":1,"layout_mode":"equal","gap":0}`, `meta: {"class_name":"od-template-row"}`)
         - `core/column` (`id: "core-layout-wide-column"`, `props: {"span":12}`)
         - `core/entry-content` (`id: "core-layout-wide-content"`, `props: {"prose_style":"none"}`, `meta: {"class_name":"od-route-content"}`, không ép `entry-title`).
     - **`canvas`** (`label: "Blank Canvas (Hide Header & Footer)"`, `chrome: PageLayoutChrome::None`):
       - **Không gọi `{{ od_part("header") }}` và `{{ od_part("footer") }}`**; `<main id="main-content" class="od-core-layout od-core-layout-canvas w-full">`.
       - Bên trong `<!-- od:layout {"key":"main"} -->`:
         - `core/section` (`id: "core-layout-canvas-section"`, `props: {"tag":"section","content_width":"full"}`, `meta: {"class_name":"od-route-section","name":"Layout Content"}`)
         - `core/row` (`id: "core-layout-canvas-row"`, `props: {"columns":1,"layout_mode":"equal","gap":0}`, `meta: {"class_name":"od-template-row"}`)
         - `core/column` (`id: "core-layout-canvas-column"`, `props: {"span":12}`)
         - `core/entry-content` (`id: "core-layout-canvas-content"`, `props: {"prose_style":"none"}`, `meta: {"class_name":"od-route-content"}`).
   - Mọi node trong 3 HTML mẫu đều có `id` duy nhất và khớp [`cms/contracts/core-catalog.json`](../../cms/contracts/core-catalog.json).
   - Các hàm thuần đi kèm:
     - `core_page_layouts() -> &'static [CorePageLayout]`
     - `find_core_page_layout(key: &str) -> Option<&'static CorePageLayout>`
     - `is_available_page_layout(manifest: Option<&ThemeManifest>, key: &str) -> bool`: trả `true` khi `manifest` có `Some(m)` và (`m.page_layouts.iter().any(|l| l.key == key)` || `find_core_page_layout(key).is_some()`). Khi `manifest` là `None`, trả `false`.
     - `merged_page_layouts(manifest: Option<&ThemeManifest>) -> Vec<EffectivePageLayout>`: nếu `manifest` là `None` trả `Vec::new()`; nếu `Some(m)` đưa toàn bộ `m.page_layouts` **lên trước** (giữ nguyên thứ tự, `label`, `chrome`, `is_core_default: false`), sau đó mới nối thêm các `CorePageLayout` chưa có `key` trong `m.page_layouts` (`is_core_default: true`). Nhờ vậy:
       - Theme tự khai báo luôn giữ vị trí ưu tiên đầu (bảo toàn [`template_overrides.rs`](../../cms/crates/opendash-server/tests/theme/template_overrides.rs#L869) và [`starter_theme.rs`](../../cms/crates/opendash-server/tests/theme/starter_theme.rs#L226)).
       - `ThemeManifest.page_layouts` không bị đột biến nên `validate_theme_files`, `auto_discover`, Theme Editor, Theme Export và Blueprint Demo không đổi.

2. **Mở rộng `TemplateResolution`, helper dùng chung & bộ phân giải 2 trục:**
   - Tại [`studio_preview.rs`](../../cms/crates/opendash-engine/src/storage/overrides/studio_preview.rs#L40-L93):
     - Thêm biến thể `TemplateResolution::CorePageLayout { target_key: String, html: String }`.
     - `effective_source(&self)` cho `CorePageLayout` trả về `EffectiveSourceDescriptor { kind: "core_fallback", label: format!("Core layout: {target_key}"), target_key: Some(target_key.clone()) }`.
     - Thêm các phương thức helper trên `TemplateResolution` để tránh lặp match nhiều dòng (và giữ các file `template_preview_data.rs` [597 LOC] / `preview_studio_with_cache_and_locale.rs` [586 LOC] dưới ngưỡng 600 LOC):
       - `pub(in crate::storage) fn is_canvas_layout(&self, active: Option<&ActiveTheme>) -> bool`
       - `pub(in crate::storage) fn theme_or_core_root(&self) -> Option<(&str, &str)>`
       - `pub(in crate::storage) fn is_theme_or_core_root(&self) -> bool`
     - Thêm 1 helper dùng chung bên cạnh [`theme_source_for_candidate`](../../cms/crates/opendash-engine/src/storage/overrides/studio_preview.rs#L255-L277):
       ```rust
       pub(in crate::storage) fn effective_layout_source_for_candidate<'a>(
           candidate: &TemplateCandidate,
           target_key: &str,
           active: Option<&'a ActiveTheme>,
       ) -> Option<(&'a str, bool)>
       ```
       Trả về `Some((html, true))` nếu `theme_source_for_candidate` tìm thấy; hoặc `Some((core.html, false))` khi `active.is_some()`, `candidate.kind == TemplateCandidateKind::PageLayout`, và `find_core_page_layout(layout_key)` khớp; ngược lại `None`.
   - Tại [`resolve_template_2axis_on_connection.rs`](../../cms/crates/opendash-engine/src/storage/overrides/resolve_2axis/resolve_template_2axis_on_connection.rs#L3-L25):
     - Sau kiểm tra `theme_source_for_candidate`, nếu `candidate.kind == TemplateCandidateKind::PageLayout`, **`templates.is_some() && layouts.is_some()`** (chỉ bật khi có active theme context đầy đủ, giữ nguyên kết quả `CoreFallback` cho các unit test cô lập như [`suite_01.rs`](../../cms/crates/opendash-engine/src/storage/theme_tests/suite_01.rs#L243-L255)), và `find_core_page_layout` trả `Some(core)` → trả về `Ok(TemplateResolution::CorePageLayout { target_key: key, html: core.html.to_owned() })`.
   - Tại [`publictemplatecontext.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/publictemplatecontext.rs#L32-L47):
     - Cập nhật `is_canvas_page_layout` kiểm tra `active.manifest.page_layouts` trước, sau đó fallback sang `find_core_page_layout(layout_key).is_some_and(|c| c.chrome == PageLayoutChrome::None)`.
   - Tại [`candidates/list_studio_targets.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/list_studio_targets.rs#L151-L239):
     - Thay vòng lặp `for layout in &theme.manifest.page_layouts` bằng `for layout in opendash_core::theme::merged_page_layouts(Some(&theme.manifest))` (giữ format nhãn `format!("Page layout: {}", layout.label)`).
     - Trong `push_studio_target_item` (`studio_preview.rs#L497-L508`): khi `!existing && !has_theme_source`, nếu `target.kind == PageLayout` và `active.is_some()` và `find_core_page_layout` khớp → dùng `CorePageLayout { target_key: key.clone(), html: String::new() }.effective_source()`.
     - Vòng hậu xử lý `inherited_target_key` ở `#L212-L233` tự động giữ `None` vì `winner.target_key == Some(canonical_target_key)`.
   - Cập nhật toàn bộ nhánh khớp `TemplateResolution` bằng các helper trên tại:
     - [`public_content/types.rs`](../../cms/crates/opendash-server/src/routes/public_content/types.rs#L379-L420)
     - [`public_content/template_data.rs`](../../cms/crates/opendash-server/src/routes/public_content/template_data.rs#L82-L95) (truyền `Some(target_key.as_str())` cho cả `CorePageLayout` để giữ nguyên `active_theme_url_policy_for_route` / `ThemeUrlPolicy`)
     - [`candidates/preview_placeholders.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_placeholders.rs#L308-L375) (dùng `inspect_theme_root_in_tx` và `is_theme_or_core_root()` tránh lặp `header`/`footer`)
     - [`candidates/preview_studio_with_cache_and_locale.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_studio_with_cache_and_locale.rs#L347-L357,L497-L505) (dùng `resolved.is_canvas_layout(active.as_ref())` và `r.theme_or_core_root()`)
     - [`candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs#L150-L191,L253-L261)
     - [`template_preview_data.rs`](../../cms/crates/opendash-engine/src/storage/overrides/template_preview_data.rs#L131-L173) (dùng `res.theme_or_core_root()` cho `inspect_theme_root_in_tx` và `!res.is_theme_or_core_root()` để tránh lặp `header`/`footer`, giữ <= 600 LOC).

3. **Phân tách `has_effective_source` vs `is_theme_source`, Theme Audit, Media Graph & Revision Restore:**
   - **[`template_document.rs`](../../cms/crates/opendash-engine/src/storage/overrides/template_document.rs#L83-L300,L423-L429):**
     - `base_theme_document_in_conn` (`#L88-L103`) dùng `effective_layout_source_for_candidate` so `effective_prior_document_in_tx` và Reset (`delete_override_fenced`) đối chiếu đúng baseline Core Page Layout.
     - Trong `template_document_in_tx`: tách rõ 2 biến:
       - `let effective_pair = effective_layout_source_for_candidate(target, &key, active.as_ref());`
       - `let is_theme_source = effective_pair.is_some_and(|(_, from_theme)| from_theme);`
       - `let is_core_layout = effective_pair.is_some_and(|(_, from_theme)| !from_theme);`
       - `let has_layout_source = effective_pair.is_some();`
       - `let effective_source_html = effective_pair.map(|(html, _)| html).or_else(|| virtual_shop.then(|| commerce_shop_shell_html()));`
     - Gate `row` (`#L166-L168`): `active.is_some() && (has_layout_source || virtual_shop || target.kind == TemplateCandidateKind::Part)` → đảm bảo DB override của Core Page Layout luôn được nạp khi `GET`.
     - `source_token` `kind` (`#L173-L181`): `incompatible` → `"incompatible_override"`, `row.is_some()` → `"db_override"`, `is_theme_source` → `"active_theme"`, ngược lại (`is_core_layout` hoặc fallback) → `"core_fallback"`.
     - Parse `document` (`#L195-L243`): `row` → `effective_pair.map(|(s, _)| s)` → `virtual_shop` → fallback read-only.
     - `effective_source` (`#L260-L270`): `row` → `DbOverride`, `is_theme_source` → `ActiveTheme`, `is_core_layout` → `CorePageLayout { target_key: key.clone(), html: String::new() }.effective_source()`, ngược lại → `CoreFallback`.
     - Skip inheritance (`#L272`): `!has_layout_source && !virtual_shop && target.kind != TemplateCandidateKind::Part`.
   - **[`candidate_fence.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidate_fence.rs#L5-L23):** dùng `effective_layout_source_for_candidate` để `dependency_fingerprint` khớp tuyệt đối với `template_document_in_tx`.
   - **[`preview_document.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_document.rs#L30-L44,L71-L86):** chỉ fallback sang `effective_layout_source_for_candidate` khi `inputs.active.is_some()` để preview draft của Core Page Layout lấy được shell HTML đúng, vẫn giữ nguyên nhánh `raw.is_some()` cho pure MiniJinja / fallback.
   - **[`part_usage.rs`](../../cms/crates/opendash-engine/src/storage/overrides/part_usage.rs#L39-L55), [`template_edit_policy.rs`](../../cms/crates/opendash-engine/src/storage/overrides/template_edit_policy.rs#L128-L150), [`preview_edit_context.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_edit_context.rs#L160-L185):** dùng `merged_page_layouts` + `effective_layout_source_for_candidate`.
   - **[`theme/audit.rs`](../../cms/crates/opendash-engine/src/storage/theme/audit.rs#L344-L353):** khi kiểm tra các dòng `template_overrides`, công nhận `t.kind == TemplateCandidateKind::PageLayout && t.layout_key.as_deref().and_then(opendash_core::theme::find_core_page_layout).is_some()` là có editable region hợp lệ (không phát sinh lỗi giả `"override.stale"`, giữ nguyên AST/context check ở `#L359-L375` và giữ nguyên `theme.manifest.page_layouts`).
   - **[`theme/source_media.rs`](../../cms/crates/opendash-engine/src/storage/theme/source_media.rs#L74-L95) & [`theme/source_media_graph.rs`](../../cms/crates/opendash-engine/src/storage/theme/source_media_graph.rs#L25-L31):** thêm helper `core_page_layout_source(layout, catalog, manifest)` và trong `source_media::project()` nạp các Core Page Layout chưa có trong `sources` trước khi gọi `Graph::build`, giúp ảnh/media/pattern gắn trong DB override của Core Page Layout luôn hiện diện trong `theme_media_nodes` / `theme_media_links` và phục vụ HTTP 200 ngoài public (`media_is_referenced.rs#L99-L104`).
   - **[`revisions/field_refs.rs`](../../cms/crates/opendash-engine/src/storage/revisions/field_refs.rs#L326-L337):** đổi kiểm tra `inspect_missing_templates` sang `opendash_core::theme::is_available_page_layout(manifest.as_ref(), key)` để khôi phục revision của Page có Core `page_layout_key` không bị báo thiếu hay ghi đè mất.

4. **Các điểm chọn/kiểm tra `page_layout_key` cho Page & UI Studio:**
   - [`override_if_match.rs` (`active_layouts`)](../../cms/crates/opendash-server/src/routes/themes/packages_and_overrides/override_if_match.rs#L279-L323): dùng `merged_page_layouts(Some(&active.manifest))` trả theme layouts trước rồi đến Core layouts bổ sung. *(Ghi chú thiết kế: `active_layouts` và `cloud_library/mod.rs` giữ nguyên `load_active_theme*` hiện hành; khi theme trên đĩa lỗi, `fallback_theme()` là `opendash-starter` đã khai báo đủ 3 key nên hành vi nhất quán).*
   - [`validate_filter_in_tx.rs`](../../cms/crates/opendash-engine/src/storage/entries/mutations_and_status/validate_filter_in_tx.rs#L258-L267): dùng `is_available_page_layout(Some(&manifest), key)`.
   - [`cloud_library/mod.rs`](../../cms/crates/opendash-engine/src/storage/cloud_library/mod.rs#L168-L195):
     - Nhánh `requested` (`#L168-L182`): dùng `is_available_page_layout(active.as_ref().map(|t| &t.manifest), key)`.
     - Nhánh `default_layout` (`#L183-L195`): ưu tiên `["full_width", "full-width"]` khai báo trong `theme.manifest.page_layouts` trước; nếu không có và `active.is_some()`, fallback sang `Some("full_width".to_owned())`; nếu `active.is_none()`, giữ `None`.
   - [`entry_lookup.rs`](../../cms/crates/opendash-engine/src/storage/public_content/entry_lookup.rs#L234-L247), [`render_entry_response_with_cache.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs#L46-L58), [`preview_resolution.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_resolution.rs#L15-L27): dùng `is_available_page_layout(active.as_ref().map(|t| &t.manifest), key)`.
   - Tại [`StudioWorkspace.tsx`](../../cms/admin/src/studio/StudioWorkspace.tsx#L1046-L1060,L1310) (trích helper thuần `studioHeaderSourceBadge` và `studioSaveStatusText` sang `studioTemplateGroups.ts` để giữ `StudioWorkspace.tsx` an toàn dưới trần `1394` LOC trong `loc-baseline.json`):
     - Header badge: `db_override` → `Customized` (`'success'`); `inherited_target_key` → `Inherited` (`'neutral'`, đồng bộ với `StudioTargetList.tsx#L19`); `core_fallback` → `Core default` (`'warning'`); mặc định → `Theme` (`'neutral'`).
     - Status bar cuối sidebar: thêm nhánh `effective_source.kind === 'core_fallback'` → `__('Using core default')`.
     - `resetLabel` (`#L1058`): dùng `__('Restore core default')` khi `!selectedTarget.has_theme_source && selectedTarget.target.kind === 'page_layout'`, ngược lại giữ `__('Restore theme defaults')`.

### 2.3. Compact `Shared component` Bar + Popover — Phương án A (`StudioSharedUsage.tsx`, `StudioWorkspace.tsx`)

- **Vị trí ngoài vùng cuộn trong [`StudioWorkspace.tsx`](../../cms/admin/src/studio/StudioWorkspace.tsx#L1173-L1177):**
  - Đặt khối `data-testid="studio-shared-scope"` (`shrink-0 relative z-20 border-b border-zinc-200 bg-zinc-50/70 px-3 py-2 text-xs`) **ngay phía trên `<div data-studio-field-scroll="">`**, không nằm bên trong vùng `overflow-y-auto`, tránh bị thanh cuộn hoặc cắt mép popover trên các part ít block.
  - Điều kiện hiển thị khối: `!isMode2 && panel === 'templates' && templateDocument.snapshot && (templateScope.parent || (selectedTarget?.target.kind === 'part' && builderView === 'tree'))`.
  - Render `<StudioSharedUsage key={selectedTarget.canonical_target_key} ... />` **chỉ khi `selectedTarget?.target.kind === 'part' && builderView === 'tree'`**. Khi `builderView === 'properties'`, `StudioSharedUsage` ẩn đi để Inspector dùng toàn bộ chiều cao sidebar; đổi nút `← Return to template` ở `#L1175` từ `text-sky-700` sang `text-od-accent hover:underline` theo Style A.
- **Giao diện & A11y trong [`StudioSharedUsage.tsx`](../../cms/admin/src/studio/StudioSharedUsage.tsx#L1-L12):**
  - Thanh kích hoạt 1 dòng (~34px) với nút toggle (`type="button"`, `aria-expanded={open}`, `aria-haspopup="dialog"`, `data-testid="studio-shared-usage-trigger"`): icon component `14×14` SVG (`aria-hidden="true"`), nhãn `usage ? __('Shared component · {{count}} layouts', { count: usage.total }) : __('Shared component')`, và chevron xoay nhẹ.
  - Reset `open` về `false` khi `snapshot?.canonical_target_key` thay đổi (cộng với `key={selectedTarget.canonical_target_key}`).
  - Popover (`role="dialog"`, `aria-label={__('Shared component')}`, `data-testid="studio-shared-usage-popover"`, đóng khi bấm `Escape` và trả focus về nút trigger, đóng khi click/pointerdown bên ngoài hoặc chọn 1 layout):
    - Vỏ chuẩn Style A (`absolute left-0 right-0 top-full z-30 mt-1 rounded-lg border border-zinc-200 bg-white p-3 shadow-lg ring-1 ring-black/5`).
    - Nội dung: câu nhắc `__('Shared component: saving updates every template that uses this part in the active theme.')`; danh sách layout bọc trong `<ul className="mt-2 max-h-60 space-y-1 overflow-y-auto">` (giữ gọn trên tối đa 50 item); tên layout ưu tiên `match?.part_editor?.label ?? match?.label ?? key`; link dùng `text-od-accent hover:underline`; khi `usage?.total === 0` hiện `__('Not directly referenced by any active theme layout.')`; khi `usage && usage.total > usage.items.length` hiện `__('Showing the first 50 uses.')`.

### 2.4. Relocate `Editing policy` in [`BuilderInspector.tsx`](../../cms/admin/src/builder/BuilderInspector.tsx#L204-L378)

- Trích hàm thuần vào module pure TypeScript [`nodePolicy.ts`](../../cms/admin/src/builder/document/nodePolicy.ts) (import lại vào [`BuilderInspector.tsx`](../../cms/admin/src/builder/BuilderInspector.tsx) để `test-studio-ux.mjs` bundle bằng `esbuild` không kéo theo React/JSX):
  ```ts
  export function resolveInspectorPolicyPlacement(input: {
    locked: boolean;
    hasSchema: boolean;
    sourceId: string | null;
    nodeId: string;
    fixed: boolean;
    hasSavePolicy: boolean;
  }): { showTopBanner: boolean; showTopSelector: boolean; showDetailsSelector: boolean }
  ```
- Quy tắc xác định chính xác theo từng trạng thái (`selfOwnedPolicy = Boolean(sourceId && sourceId === nodeId)`, `canEditPolicy = Boolean(hasSavePolicy && (!fixed || selfOwnedPolicy))`):
  1. `locked` (`true`, inactive provider): `{ showTopBanner: false, showTopSelector: false, showDetailsSelector: false }`.
  2. Block không khóa (`!sourceId`): `{ showTopBanner: false, showTopSelector: false, showDetailsSelector: hasSchema && canEditPolicy }` — ẩn hoàn toàn ở đầu Inspector; chỉ hiện trong `<details>` `Block attributes & visibility` khi block có schema (`hasSchema === true`; khi `!hasSchema && !locked && !selfOwnedPolicy`, phần `<details>` bị bỏ qua ở `#L221` nên không hiện dropdown trên block inactive).
  3. Block thừa hưởng khóa từ cha (`sourceId && sourceId !== nodeId`): `{ showTopBanner: true, showTopSelector: false, showDetailsSelector: hasSchema && canEditPolicy }` — đầu Inspector chỉ giữ banner 1 dòng (`Structure protected by ...` hoặc `Locked by ...`); nếu `!fixed && hasSchema && canEditPolicy`, dropdown nằm gọn trong `<details>` ở cuối Inspector.
  4. Block tự sở hữu khóa (`selfOwnedPolicy === true`): `{ showTopBanner: true, showTopSelector: canEditPolicy, showDetailsSelector: false }` — giữ status + dropdown ngay đầu Inspector (không lặp lại trong `<details>`), bảo đảm Admin luôn mở khóa được dù block đang `locked` (lúc thân dưới bị ẩn) và tương thích trực tiếp với [`theme_builder_queries_e2e.py`](../../cms/scripts/e2e/themes/theme_builder_queries_e2e.py#L144).

---

## Detailed Implementation Plan

### Slice S01: Core Page Layouts, `TemplateResolution::CorePageLayout` & Exhaustive Resolution Updates

- **Dependencies:** Owner approval (`Status: Approved`).
- **File Ownership:**
  - `cms/crates/opendash-core/src/theme/core_page_layouts.rs` (new, `<= 250` LOC)
  - [`cms/crates/opendash-core/src/theme/mod.rs`](../../cms/crates/opendash-core/src/theme/mod.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/studio_preview.rs`](../../cms/crates/opendash-engine/src/storage/overrides/studio_preview.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/resolve_2axis/resolve_template_2axis_on_connection.rs`](../../cms/crates/opendash-engine/src/storage/overrides/resolve_2axis/resolve_template_2axis_on_connection.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/candidates/publictemplatecontext.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/publictemplatecontext.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/candidates/list_studio_targets.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/list_studio_targets.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/template_preview_data.rs`](../../cms/crates/opendash-engine/src/storage/overrides/template_preview_data.rs) *(giữ <= 600 LOC)*
  - [`cms/crates/opendash-engine/src/storage/overrides/candidates/preview_placeholders.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_placeholders.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/candidates/preview_studio_with_cache_and_locale.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/preview_studio_with_cache_and_locale.rs) *(giữ <= 600 LOC)*
  - [`cms/crates/opendash-engine/src/storage/overrides/candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidates/wrap_entry_body_in_preview_shell_in_tx_with_budget.rs)
  - [`cms/crates/opendash-server/src/routes/public_content/types.rs`](../../cms/crates/opendash-server/src/routes/public_content/types.rs)
  - [`cms/crates/opendash-server/src/routes/public_content/template_data.rs`](../../cms/crates/opendash-server/src/routes/public_content/template_data.rs)
- **Acceptance Criteria:**
  - `core_page_layouts.rs` cung cấp 3 layout (`default`, `full_width`, `canvas`) có vỏ HTML đầy đủ hợp chuẩn `full_document.rs` và `<!-- od:layout {"key":"main"} -->` hợp lệ (khớp `core-catalog.json`); `merged_page_layouts` xếp theme trước rồi mới bổ sung Core layouts còn thiếu mà không đột biến `ThemeManifest.page_layouts`.
  - `TemplateResolution::CorePageLayout` và 3 helper (`is_canvas_layout`, `theme_or_core_root`, `is_theme_or_core_root`) cùng `effective_layout_source_for_candidate` được cập nhật đồng bộ tại toàn bộ 6 consumer exhaustive match (`template_preview_data.rs`, `preview_placeholders.rs`, `preview_studio_with_cache_and_locale.rs`, `wrap_entry_body_in_preview_shell_in_tx_with_budget.rs`, `public_content/types.rs`, `public_content/template_data.rs`), giữ `template_preview_data.rs` và `preview_studio_with_cache_and_locale.rs` <= 600 LOC.
  - `resolve_template_2axis_on_connection` trả `CorePageLayout` khi `templates.is_some() && layouts.is_some()`; `list_studio_targets` trả đầy đủ `page_layout:*` với `inherited_target_key: None`.
  - `python3 cms/scripts/run-tests.py --check` PASS ngay cuối Slice S01.
- **Rollback:** Revert commit Slice S01.

### Slice S02: Studio Document, Audit, Media Graph, Revisions & Entry Layout Validation

- **Dependencies:** Slice S01.
- **File Ownership:**
  - [`cms/crates/opendash-engine/src/storage/overrides/template_document.rs`](../../cms/crates/opendash-engine/src/storage/overrides/template_document.rs) *(giữ <= 600 LOC)*
  - [`cms/crates/opendash-engine/src/storage/overrides/preview_document.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_document.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/candidate_fence.rs`](../../cms/crates/opendash-engine/src/storage/overrides/candidate_fence.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/part_usage.rs`](../../cms/crates/opendash-engine/src/storage/overrides/part_usage.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/template_edit_policy.rs`](../../cms/crates/opendash-engine/src/storage/overrides/template_edit_policy.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/preview_edit_context.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_edit_context.rs)
  - [`cms/crates/opendash-engine/src/storage/overrides/preview_resolution.rs`](../../cms/crates/opendash-engine/src/storage/overrides/preview_resolution.rs)
  - [`cms/crates/opendash-engine/src/storage/theme/audit.rs`](../../cms/crates/opendash-engine/src/storage/theme/audit.rs)
  - [`cms/crates/opendash-engine/src/storage/theme/source_media.rs`](../../cms/crates/opendash-engine/src/storage/theme/source_media.rs)
  - [`cms/crates/opendash-engine/src/storage/theme/source_media_graph.rs`](../../cms/crates/opendash-engine/src/storage/theme/source_media_graph.rs)
  - [`cms/crates/opendash-engine/src/storage/revisions/field_refs.rs`](../../cms/crates/opendash-engine/src/storage/revisions/field_refs.rs)
  - [`cms/crates/opendash-engine/src/storage/public_content/entry_lookup.rs`](../../cms/crates/opendash-engine/src/storage/public_content/entry_lookup.rs)
  - [`cms/crates/opendash-engine/src/storage/entries/mutations_and_status/validate_filter_in_tx.rs`](../../cms/crates/opendash-engine/src/storage/entries/mutations_and_status/validate_filter_in_tx.rs)
  - [`cms/crates/opendash-engine/src/storage/cloud_library/mod.rs`](../../cms/crates/opendash-engine/src/storage/cloud_library/mod.rs)
  - [`cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs`](../../cms/crates/opendash-server/src/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs)
  - [`cms/crates/opendash-server/src/routes/themes/packages_and_overrides/override_if_match.rs`](../../cms/crates/opendash-server/src/routes/themes/packages_and_overrides/override_if_match.rs)
- **Acceptance Criteria:**
  - `template_document.rs` tách chính xác `is_theme_source` vs `is_core_layout`: mở, sửa, preview (read-only & draft), PUT save (`Customized`), `candidate_token` fence, Reset về `Core default`, contextual navigation sang `header`/`footer` và `part_usage` của `header`/`footer` đều hoạt động trên mọi theme.
  - `theme/audit.rs` không báo lỗi giả `override.stale` cho Core Page Layout overrides; `source_media::project` nạp đủ Core Page Layouts để media trong override Core Page Layout trả HTTP 200 ngoài public; `revisions/field_refs.rs` công nhận Core `page_layout_key` khi inspect/restore revision.
  - `GET /api/admin/themes/active/layouts` trả theme layouts trước rồi đến Core layouts bổ sung; `validate_filter_in_tx` & `cloud_library` hỗ trợ Core layouts (mặc định draft page dùng `full_width` khi có active theme).
  - `python3 cms/scripts/run-tests.py --check` PASS.
- **Rollback:** Revert commit Slice S02.

### Slice S03: Studio Sidebar IA (`Header & footer`, `Shared parts`, `Pages`), Popover `Shared component` & `Editing policy` UX

- **Dependencies:** Slice S02.
- **File Ownership:**
  - [`cms/admin/src/studio/studioTemplateGroups.ts`](../../cms/admin/src/studio/studioTemplateGroups.ts)
  - [`cms/admin/src/studio/StudioRootMenu.tsx`](../../cms/admin/src/studio/StudioRootMenu.tsx)
  - [`cms/admin/src/studio/StudioTemplateGroupList.tsx`](../../cms/admin/src/studio/StudioTemplateGroupList.tsx)
  - [`cms/admin/src/studio/useStudioMode1Controller.ts`](../../cms/admin/src/studio/useStudioMode1Controller.ts)
  - [`cms/admin/src/studio/StudioTargetList.tsx`](../../cms/admin/src/studio/StudioTargetList.tsx)
  - [`cms/admin/src/studio/StudioSharedUsage.tsx`](../../cms/admin/src/studio/StudioSharedUsage.tsx)
  - [`cms/admin/src/studio/StudioWorkspace.tsx`](../../cms/admin/src/studio/StudioWorkspace.tsx) *(<= 1394 LOC theo `loc-baseline.json`)*
  - [`cms/admin/src/builder/document/nodePolicy.ts`](../../cms/admin/src/builder/document/nodePolicy.ts)
  - [`cms/admin/src/builder/BuilderInspector.tsx`](../../cms/admin/src/builder/BuilderInspector.tsx)
  - [`cms/admin/src/studio/README.md`](../../cms/admin/src/studio/README.md)
- **Acceptance Criteria:**
  - `Header & footer` chỉ chứa `part:header` và `part:footer`; `Shared parts` hiện ngay bên dưới (chỉ khi `sharedParts.length > 0`) với nhóm `primary` (không label) và `Advanced parts` rõ ràng; `Pages` chứa `Page templates & layouts` + `System pages`.
  - Trích `studioHeaderSourceBadge` / `studioSaveStatusText` sang `studioTemplateGroups.ts`, giữ `StudioWorkspace.tsx` <= `1394` LOC; badge `Inherited` dùng tone `'neutral'`, `Core default` dùng tone `'warning'`, status bar dùng `Using core default`, `resetLabel` dùng `Restore core default` khi phù hợp.
  - `StudioSharedUsage` gắn bên ngoài `data-studio-field-scroll`, hiển thị thanh 1 dòng + popover `role="dialog"` (`max-h-60 overflow-y-auto`, Escape khôi phục focus, click ngoài/chọn item tự đóng, reset khi đổi part), ẩn khi `builderView === 'properties'`; Style A chuẩn (`text-od-accent`).
  - `BuilderInspector` dùng `resolveInspectorPolicyPlacement` (từ `builder/document/nodePolicy.ts` để unit test không phụ thuộc JSX): block không khóa & block thừa hưởng khóa không hiện dropdown ở đầu Inspector, đặt trong `Block attributes & visibility`; block tự sở hữu khóa giữ selector ở đầu.
  - `python3 cms/scripts/run-tests.py --check`, `npm --prefix cms/admin run typecheck`, `python3 cms/scripts/check_admin_style_a.py` PASS.
- **Rollback:** Revert commit Slice S03.

### Slice S04: Localization, Automated Unit/Integration Tests & Chrome E2E

- **Dependencies:** Slice S03.
- **File Ownership:**
  - [`cms/l10n/opendash.pot`](../../cms/l10n/opendash.pot)
  - [`cms/l10n/vi.po`](../../cms/l10n/vi.po)
  - [`cms/crates/opendash-core/src/theme/tests/tests/mod.rs`](../../cms/crates/opendash-core/src/theme/tests/tests/mod.rs)
  - [`cms/crates/opendash-engine/src/storage/theme_tests/layout_documents.rs`](../../cms/crates/opendash-engine/src/storage/theme_tests/layout_documents.rs)
  - [`cms/crates/opendash-server/tests/theme/template_overrides.rs`](../../cms/crates/opendash-server/tests/theme/template_overrides.rs)
  - [`cms/crates/opendash-server/tests/builder/cloud_library_api_mcp.rs`](../../cms/crates/opendash-server/tests/builder/cloud_library_api_mcp.rs)
  - [`cms/admin/scripts/test-studio-ux.mjs`](../../cms/admin/scripts/test-studio-ux.mjs)
  - `cms/scripts/e2e/studio/studio_layout_ux_and_core_page_layouts_e2e.py` (new)
- **Acceptance Criteria:**
  - Bổ sung đầy đủ đúng 9 chuỗi i18n mới trong `opendash.pot` & `vi.po`: `"Shared parts"`, `"Advanced parts"`, `"Page templates & layouts"`, `"System pages"`, `"Using core default"`, `"Restore core default"`, `"Shared component"`, `"Shared component · {{count}} layouts"`, `"Not directly referenced by any active theme layout."`; `node cms/scripts/check-i18n.mjs --strict` PASS.
  - Rust tests: `opendash-core` xác minh `core_page_layouts`, `find_core_page_layout`, `is_available_page_layout` và `merged_page_layouts` (giữ theme trước, không đột biến `ThemeManifest`); `opendash-engine` (`layout_documents.rs`) xác minh HTML của `core_page_layouts` qua `prepare_full_document_source` + `parse_optional_layout_region` + `core-catalog.json`, cùng edit/save/reset/audit/source_media/revision restore trên minimal theme; `template_overrides.rs` (`active/layouts`, Core `canvas` không render header/footer, public media HTTP 200) + `cloud_library_api_mcp.rs` mặc định `full_width` trên minimal theme.
  - Node tests (`test-studio-ux.mjs`): cập nhật assertion cũ tại `#L961, #L964` (`buckets3.pages.length === 2`, `buckets3.core.length === 0`) + bổ sung unit tests cho `sharedParts`, `partitionSharedPartsGroup`, `partitionPagesGroup`, `studioHeaderSourceBadge`, `studioSaveStatusText`, và `resolveInspectorPolicyPlacement` (tất cả trạng thái policy).
  - Chrome E2E (`cms/scripts/e2e/studio/studio_layout_ux_and_core_page_layouts_e2e.py`) chạy trên site tạm cô lập xác nhận cả 4 hạng mục UX (gồm mở/đóng/Escape popover `Shared component`, ẩn khi vào Inspector, Editing policy cuối/đầu Inspector, mở/sửa/lưu Core Page Layout) + `cms/scripts/e2e/themes/theme_builder_queries_e2e.py` PASS.
- **Rollback:** Revert commit Slice S04.

### Verification Plan

- **Tier 0 (giữa các Slice trung gian S01..S03):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck` *(từ S03 trở đi)*
- **Tier 1 (gom 1 đợt sau khi code xong toàn bộ S01..S04 và merge `origin/main` cuối Bước 5):**
  - `python3 cms/scripts/check-tier1-fast.py` (bao gồm `check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `git diff --check`)
  - `npm --prefix cms/admin run build`
  - `node --test cms/admin/scripts/test-studio-ux.mjs cms/admin/scripts/test-builder-policy.mjs cms/admin/scripts/test-admin-navigation.mjs`
  - `python3 cms/scripts/run-tests.py --changed`
  - Targeted integration tests: `cargo test --manifest-path cms/Cargo.toml -p opendash-server --test theme template_overrides` , `starter_theme` và `builder::cloud_library_api_mcp`
  - Chrome Playwright E2E trên site tạm cô lập (`--site <temp_dir>` cổng riêng): `cms/scripts/e2e/studio/studio_layout_ux_and_core_page_layouts_e2e.py` và `cms/scripts/e2e/themes/theme_builder_queries_e2e.py`.
- **Tier 2:** Không chạy trong Feature PR (theo quy trình gom đợt của [`AGENTS.md`](../../AGENTS.md)).
