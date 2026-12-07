# Field Controls Decoupling, Label-Left Layout & Content Models UX Overhaul (`field-controls-and-models-ux`)

- **Status:** Verified
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("merge PR #717 và duyệt cả 2 spec để /swarm triển khai", 2026-12-07)
- **Goldfish Review:** Round 1 PASS-after-fixes (`verifier` · 2026-12-07 · baseline `3b4bf942` · `0` Blocker / `4` Major + `4` Minor resolved — [goldfish_review_report.md](reviews/field-controls-and-models-ux/goldfish_review_report.md))
- **Scope:** Decouple Shared Admin Field Controls from Studio Styles (`fields/` + `StudioFieldControls/` + `check_admin_style_a.py`), Fix `.od-label-left` CSS Grid & `labelPlacement` Forwarding, `CustomOptionsPageView` Validation/Discard/`Ctrl+S`, `FieldGroupEditorPage` & `FieldSpecEditorCard` Overhaul, and Unify All 4 `Content Models` Screens (`ContentTypeSchemaSettings`, `EditorLayoutConfigurator`, `TaxonomyDefinitionsPage`, `FieldGroupsListPage`, `OptionsPagesListPage`)
- **Author:** Nova / Elephant
- **Date:** 2026-12-07
- **Baseline SHA:** `3b4bf942`
- **Related Contracts & Specs:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md) · [Core Foundation](../contracts/CORE_FOUNDATION.md) · [Unified Field Schema V1](../contracts/UNIFIED_FIELD_SCHEMA.md) · [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md) · [Unified Field Engine](unified-field-engine.md) · [ACF Content Structure](acf-content-structure.md) · [Admin Design System Style A](admin-design-system-and-ui-polish.md) · [Admin UI Polish Batches 1–10](admin-ui-polish-batches-1-to-10.md)
- **Migrations:** `0` *(không thay đổi `sqlite_schema`, không thêm SQL migration)*
- **New Dependencies:** `0` *(không thêm Rust crate hoặc npm package ngoài mới; thuần frontend React Admin + `check_admin_style_a.py` + test/E2E)*
- **Feature Branch:** `feat/field-controls-and-models-ux`

---

## Overview

OpenDash CMS đã có bộ khung trường thống nhất (`UnifiedFieldForm` với 25 kiểu dữ liệu + 3 layout UI-only) và mô hình cấu trúc nội dung 3 trụ cột (`Content Types`, `Taxonomies`, `Field Groups`, cùng `Options Pages`). Tuy nhiên, qua kiểm tra mã nguồn và rà soát toàn diện Admin UI/UX tại `1440×900` và `390×844`, hai lớp hạ tầng dùng chung hàng ngày đang có nợ kỹ thuật và ma sát UX lớn:

1. **Rò rỉ giao diện Studio sang toàn bộ form Admin nền sáng & gãy bố cục `.od-label-left`:**
   - 7/12 module trong `cms/admin/src/fields/controls/` nhập trực tiếp `STUDIO_INPUT_CLASS` (`h-8 text-xs outline-sky-600`) và 6 control bọc thẳng các widget compact `sky-*` của Studio (`RangeNumberControl`, `ToggleSwitchControl`, `SegmentedButtonsControl`, `ColorSwatchControl`, `MediaCardControl`, `SpacingBoxControl`) khiến Single Edit, Custom Options Pages, Term Meta và Plugin/Theme Settings bị lẫn chiều cao `h-8`, viền focus `sky-600`, drag-scrubbing hoặc ô số hẹp `w-24`.
   - Rule CSS `.od-label-left > div > label:first-child` tại [styles.css](../../cms/admin/src/styles.css#L476) không khớp cấu trúc `<FieldLabelHeader>` nên tùy chọn `Label placement: Left aligned` của Field Group gần như vô tác dụng trên Custom Options & Term Meta và phải vá tạm bằng flex hack trong [PanelFieldSliceForm.tsx](../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx#L99).
   - `CustomOptionsPageView` chưa đưa `fieldErrors` từ kiểm tra trường bắt buộc xuống `UnifiedFieldForm`, thiếu nút `Discard changes` và thiếu phím tắt `Ctrl/Cmd+S`.
2. **Ma sát thao tác trên `FieldGroupEditorPage` & không đồng nhất giữa 4 màn hình `Content Models`:**
   - Khi thiết kế Field Group nhiều trường, mọi field mới thêm, nhân bản (`Duplicate`) hoặc sub-field lồng nhau đều khởi tạo ở trạng thái đóng gọn; nhân bản bị đẩy xuống cuối mảng thay vì đặt tại `idx + 1`; thiếu `Expand all`/`Collapse all`, outline nhảy nhanh, thanh lưu sticky cuối trang, tự mở card lỗi khi submit, và bắt nhập tay chuỗi phẩy `target_types` / khóa `taxonomy`.
   - 4 màn hình dưới nhóm `Content Models` (`Content Types`, `Taxonomies`, `Field Groups`, `Options Pages`) chưa đồng nhất `AdminPageHeader`, `AdminEmptyState`, `AdminSubPanel`, `ModalDialogHeader`; cấu hình gắn Taxonomy–CPT bị phân tán ở 3 nơi (trong đó tab Eligibility của `TaxonomyDefinitionsPage` quên loại bỏ `pattern` gây lỗi `400`); tab Overview của CPT lưu im lặng không báo thành công, `Reload` xóa nháp không hỏi xác nhận, ô số tự nhảy về mặc định khi xóa trống, `Icon` dùng `<select>` thô; và `EditorLayoutConfigurator` thiếu sơ đồ 2 cột, dùng chung một state `newSubgroupTitle` giữa các panel, thiếu đổi tên/thứ tự subgroup và thiếu banner phục hồi `412`/`409`.

Đặc tả này thiết kế trọn gói cải tiến thuần frontend + cổng kiểm tra Style A (`0` migration, `0` Rust changes, `0` dependency mới) để tách sạch theme biến thể `admin` vs `studio` cho hệ thống Field Controls, sửa triệt để `.od-label-left`, nâng cấp `FieldGroupEditorPage`, và thống nhất toàn diện 4 màn hình `Content Models` cùng `EditorLayoutConfigurator`.

---

## The Problem

| Vấn đề xác minh trong mã nguồn | Vị trí hiện trạng (`3b4bf942`) | Hệ quả UX / Vi phạm chuẩn |
|---|---|---|
| **1. Rò `STUDIO_INPUT_CLASS` & `sky-*` vào `fields/`** | [BasicControls.tsx](../../cms/admin/src/fields/controls/BasicControls.tsx#L6-L99), [ChoiceControls.tsx](../../cms/admin/src/fields/controls/ChoiceControls.tsx#L6-L385), [DateTimeControls.tsx](../../cms/admin/src/fields/controls/DateTimeControls.tsx#L3-L106), [LinkControl.tsx](../../cms/admin/src/fields/controls/LinkControl.tsx#L5-L145), [SecretControl.tsx](../../cms/admin/src/fields/controls/SecretControl.tsx#L3-L100), [EntryRefControl.tsx](../../cms/admin/src/fields/controls/EntryRefControl.tsx#L4-L287), [TermRefControl.tsx](../../cms/admin/src/fields/controls/TermRefControl.tsx#L8-L350), [VisualControls.tsx](../../cms/admin/src/fields/controls/VisualControls.tsx#L3-L64), [MediaControl.tsx](../../cms/admin/src/fields/controls/MediaControl.tsx#L3-L38), [SpacingControl.tsx](../../cms/admin/src/fields/controls/SpacingControl.tsx#L6-L56) | Form Admin (`SingleEditWorkspace`, `CustomOptionsPageView`, `TermMetaFieldGroups`, `OwnerOptionsForm`) bị lẫn input `h-8 text-xs`, màu `sky-600`, checkbox/radio thiếu `accent-od-accent`, `NumberControl` bị bó `w-24` (`BasicControls.tsx#L163`), `EntryRefControl` phơi enum thô `publication_status` (`#L195, #L291`). [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py#L291-L300) bỏ qua thư mục `fields/`. |
| **2. Touch target `<24px` & tab mobile cắt chữ** | [LayoutPrimitives.tsx](../../cms/admin/src/fields/controls/LayoutPrimitives.tsx#L68-L98), [EntryRefControl.tsx](../../cms/admin/src/fields/controls/EntryRefControl.tsx#L207-L235), [StructureControls.tsx](../../cms/admin/src/fields/controls/StructureControls.tsx#L181-L276), [GalleryControl.tsx](../../cms/admin/src/fields/controls/GalleryControl.tsx#L95-L121) | Các nút `↑`/`↓`/`⧉`/`✕` dùng `px-1 py-0.5` (`~18–20px` chiều cao), `FieldTabLayout` top thiếu `wrap`, left tab dùng `bg-sky-50 text-sky-800`. |
| **3. Gãy CSS `.od-label-left` & thiếu truyền `labelPlacement`** | [styles.css](../../cms/admin/src/styles.css#L476), [PanelFieldSliceForm.tsx](../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx#L99-L158), [TermMetaFieldGroups.tsx](../../cms/admin/src/features/taxonomy/TermMetaFieldGroups.tsx#L85-L107) | Selector `.od-label-left > div > label:first-child` không khớp `<FieldLabelHeader>` (`div` bọc `label`); `PanelFieldSliceForm` dùng flex hack làm vỡ field lồng (`LinkControl`); `PanelFieldSliceForm` & `TermMetaFieldGroups` không truyền `labelPlacement` vào `UnifiedFieldForm`. |
| **4. `CustomOptionsPageView` thiếu `fieldErrors`, `Discard`, `Ctrl/Cmd+S`** | [CustomOptionsPageView.tsx](../../cms/admin/src/features/options-pages/CustomOptionsPageView.tsx#L207-L411), [OptionsPageFormCard.tsx](../../cms/admin/src/features/options-pages/OptionsPageFormCard.tsx#L210-L223) | Validate thiếu chỉ báo 1 lỗi đầu ở banner trên cùng (`find(...)`) và không highlight input lỗi hay tự mở group đang đóng; không có `Discard changes`; không có `Ctrl/Cmd+S`. |
| **5. `FieldGroupEditorPage` khó thao tác nhiều field & nhập raw string** | [FieldGroupEditorPage.tsx](../../cms/admin/src/features/field-groups/FieldGroupEditorPage.tsx#L122-L340), [FieldSpecEditorCard.tsx](../../cms/admin/src/features/field-groups/FieldSpecEditorCard.tsx#L71-L420), [FieldConditionalLogicEditor.tsx](../../cms/admin/src/features/field-groups/FieldConditionalLogicEditor.tsx#L99-L225), [LocationRulesBuilder.tsx](../../cms/admin/src/features/field-groups/LocationRulesBuilder.tsx#L163-L290) | Field thêm mới/nhân bản/lồng nhau đều đóng; `Duplicate` đẩy xuống cuối; thiếu `Expand all`/`Collapse all`, field outline, sticky save bar/Discard/`Ctrl+S`; submit lỗi không mở card sai; `entry_ref.target_types` bắt gõ dấu phẩy & `term_ref.taxonomy` gõ tay; lộ `"DNF"`, raw `domain`, raw `options_source`; dùng index key `orIdx`/`andIdx` và nút thô. |
| **6. Không đồng nhất 4 màn `Content Models` & lỗi CPT/Layout/Taxonomy** | [ContentTypeSchemaSettings.tsx](../../cms/admin/src/features/content/ContentTypeSchemaSettings.tsx#L282-L1110), [ContentTypeForm.tsx](../../cms/admin/src/features/content/ContentTypeForm.tsx#L209-L396), [ContentTypeGeneralPanel.tsx](../../cms/admin/src/features/content/ContentTypeGeneralPanel.tsx#L85-L345), [ContentTypeColumnsEditor.tsx](../../cms/admin/src/features/content/ContentTypeColumnsEditor.tsx#L78), [ContentTypeRetainedTrashPanel.tsx](../../cms/admin/src/features/content/ContentTypeRetainedTrashPanel.tsx#L93-L117), [EditorLayoutConfigurator.tsx](../../cms/admin/src/features/content/EditorLayoutConfigurator.tsx#L29-L465), [TaxonomyDefinitionsPage.tsx](../../cms/admin/src/features/taxonomy/TaxonomyDefinitionsPage.tsx#L140-L573), [TaxonomySettingsPanel.tsx](../../cms/admin/src/features/taxonomy/TaxonomySettingsPanel.tsx#L29-L226), [OptionsPagesListPage.tsx](../../cms/admin/src/features/options-pages/OptionsPagesListPage.tsx#L214-L398) | Eyebrow lệch nhau (`Structure`, `Content`, `Content Structure`); double-cards & raw `<dialog>`; CPT lưu im lặng, `Reload` mất nháp không hỏi, numeric snap về `12`/`0`, icon `<select>`, lộ `(list_columns)`/`(draft_publish)`; Retained Trash thiếu `formatSiteDateTime` & `min-w-[640px]`; `EditorLayoutConfigurator` thiếu preview 2 cột, dùng 1 `newSubgroupTitle` cho mọi panel, thiếu rename/reorder/thông báo chuyển field/banner `412`; 3 nơi trùng Taxonomy–CPT (`TaxonomyDefinitionsPage` tab 2 quên lọc `pattern`); `Taxonomy`/`Options` thiếu search & `Discard`, thiếu cross-link `"Attach field group"`. |

---

## Goals

1. **Tách sạch ngữ cảnh giao diện `admin` vs `studio` cho toàn bộ Field Controls (`0` `sky-*` và `0` `STUDIO_INPUT_CLASS` trong `fields/`):**
   - Bổ sung context & prop `variant?: 'admin' | 'studio'` cho `UnifiedFieldForm` và 6 widget trong `StudioFieldControls`: tự động dùng `'admin'` (`ADMIN_CONTROL_CLASS`, `ADMIN_CHECKBOX_CLASS`, `od-accent`, responsive `NumberControl`, nút `>= 28–32px`) trên các form Admin nền sáng (`SingleEditWorkspace`, `CustomOptionsPageView`, `TermMetaFieldGroups`, `OwnerOptionsForm` tab Admin) và giữ giao diện compact `'studio'` cho `BuilderInspector` (`studio_block`) và sidebar Studio (`StudioOptionsPanel`).
   - Mở rộng [check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py) để tự động chặn `sky-*`, màu lệch hệ, `STUDIO_INPUT_CLASS`, và checkbox/radio thiếu `accent-od-accent` trong `cms/admin/src/fields/**`.
2. **Khắc phục triệt để `.od-label-left`, truyền `labelPlacement` và hoàn thiện UX `CustomOptionsPageView`:**
   - Chuẩn hóa lớp `.od-field-control` + CSS Grid `@layer components` tại `>= 768px` (xếp dọc trên mobile `< 768px`), bỏ flex hack ở `PanelFieldSliceForm`, truyền `labelPlacement` từ `PanelFieldSliceForm` và `TermMetaFieldGroups` vào `UnifiedFieldForm`.
   - `CustomOptionsPageView` báo lỗi tới từng trường (`fieldErrors`) kèm tự động mở group đang thu gọn, bổ sung `Discard changes` và phím tắt `Ctrl/Cmd+S` qua hook dùng chung `useAdminSaveShortcut` (áp dụng cả cho `OptionsPageFormCard`).
3. **Nâng cấp trải nghiệm thiết kế Field Group (`FieldGroupEditorPage` & `FieldSpecEditorCard`):**
   - Tự mở rộng card mới thêm / nhân bản / sub-field lồng nhau; chèn bản nhân bản ngay tại `idx + 1`; thêm `Expand all` / `Collapse all` + thanh nhảy nhanh tới field (field jump outline); thêm thanh hành động sticky đáy màn hình (`Save`, `Discard changes`, chỉ báo dirty, `Ctrl/Cmd+S`); tự động mở & tô đỏ các card có lỗi validation khi submit.
   - Thay ô nhập chuỗi phẩy `entry_ref.target_types` và ô nhập tự do `term_ref.taxonomy` bằng picker động từ `listContentTypes()` & `listTaxonomyDefinitions()`; nhân văn hóa toàn bộ nhãn `"DNF"`, `domain`, `options_source`, `<optgroup>` kiểu trường; chuyển `ConditionalLogicEditor` & `LocationRulesBuilder` sang `useRowUids` và `AdminButton`/`AdminTabs`.
4. **Thống nhất chuẩn Style A & tinh gọn luồng cho cả 4 màn `Content Models` + `EditorLayoutConfigurator`:**
   - Đồng nhất `<AdminPageHeader eyebrow={__("Content Models / ...")} />`, `<AdminEmptyState>`, `<AdminSubPanel>`, `<ModalDialog>` + `<ModalDialogHeader>` trên toàn bộ 4 màn hình.
   - Sửa lưu im lặng, `Reload` chưa hỏi xác nhận, numeric snapping (`archive_per_page`, `menu_position`), thay `<select>` icon bằng `<IconPickerControl>`, bỏ hậu tố dev `(list_columns)`/`(draft_publish)`/tương đương, chuẩn hóa `ContentTypeRetainedTrashPanel` (`formatSiteDateTime`, `min-w-[640px]`).
   - Nâng cấp `EditorLayoutConfigurator` (nhãn vùng dịch `enumLabel`, sơ đồ xem trước 2 cột, badge loại panel + link tới Field Group, `newSubgroupTitles` theo từng panel, đổi tên/đổi thứ tự subgroup + thông báo chuyển field giữa subgroup, banner `412`/`409` + reload).
   - Bổ sung tìm kiếm/lọc + `Discard changes`/`Close` cho `TaxonomyDefinitionsPage` và `OptionsPagesListPage`, đổi `"Term"` thành `"Manage terms"`, gom gọn cấu hình Taxonomy–CPT về 2 hướng rõ ràng không trùng lặp (bỏ tab 2 thừa của `TaxonomyDefinitionsPage` và thống nhất loại trừ `pattern` + `section` ở mọi nơi), và thêm liên kết sau khi tạo mới `"Attach field group"` mở thẳng `#/content-structure/field-groups/new` đã điền sẵn Location Rule.

## Non-Goals

- **Không sửa backend Rust (`cms/crates/`), SQLite schema/migrations (`0` migration), hoặc API HTTP contracts.**
- **Không thêm npm package hoặc Rust crate ngoài mới.**
- **Không sửa các file ngoài ranh giới lane song song:** giữ nguyên hoàn toàn `cms/admin/src/App.tsx`, `cms/admin/src/shell/AdminShellMenu.tsx`, `cms/admin/src/shell/router.ts`, `cms/admin/src/features/patterns/*`, `cms/admin/src/features/settings/*`, và `cms/admin/src/features/users/*` (liên thông giữa các màn `Content Models` dùng `<a href="#/content-structure/field-groups/new?param=...&value=...">` hoặc `onNavigateHash` sẵn có; `App.tsx:265-295, 316-340` giữ nguyên query hash khi `router.ts:120-129` không đặt `redirectHash`, và `FieldGroupEditorPage` chỉ đọc `parseFieldGroupPrefillFromHash(window.location.hash)` sau khi `mayLeave()` đã cho phép chuyển trang, tránh rò state nếu user bấm Cancel trên hộp thoại dirty).
- **Không đổi hành vi hiển thị của Visual Studio canvas/sidebar (`BuilderInspector`, `StudioOptionsPanel`)** ngoài việc giữ nguyên biến thể `'studio'` thông qua `variant` prop/context.
- **Không phát sinh file nguồn `.ts`/`.tsx` vượt quá `600` LOC** (`UnifiedFieldForm.tsx` giữ `<= 580` LOC bằng cách đặt context/helper trong `fieldControlTheme.ts`; `TaxonomyDefinitionsPage.tsx` tỉa sạch ~200 LOC dead code của tab 2 để giữ `< 450` LOC; `ContentTypeSchemaSettings.tsx` giảm từ `1,255` xuống `< 600` LOC).

---

## Critical User Journeys (CUJs)

### CUJ 1: Biểu mẫu Admin dùng Field Controls chuẩn Style A & `Label placement = Left`

- **Given** một Field Group gắn với Content Type, Taxonomy Term hoặc Custom Options Page có `label_placement: "left"`, chứa các kiểu `text`, `number`, `range`, `boolean`, `select`, `radio_buttons`, `color`, `media`, `spacing`, `entry_ref`, `term_ref`, `repeater`, và `tab` (≥ 3 tab).
- **When** Admin/Editor mở màn hình nhập liệu (Single Edit, Term Edit, Custom Options Page hoặc Plugin/Theme Settings) trên Desktop (`1440×900`) và Mobile (`390×844`).
- **Then** mọi input hiển thị chiều cao chuẩn `h-9` (`text-sm`), focus/active/switch/checkbox dùng đồng nhất `--color-od-accent` (không có `sky-600`, không có `w-24` bó hẹp `NumberControl`, không có drag-scrub label); nhãn của các trường đơn đặt ở cột trái (`minmax(9rem, 28%)`) và control/hướng dẫn/lỗi đặt gọn ở cột phải trên `>= 768px`, tự xếp dọc 1 cột không tràn ngang trên `390×844`; các nút reorder/remove trên `EntryRefControl`/`RepeaterControl`/`GalleryControl` đạt tối thiểu `28–32px`; `EntryRefControl` dịch trạng thái `Draft`/`Published` qua `enumLabel`; các tab `FieldTabLayout` tự xuống dòng (`wrap`) trên mobile.
- **And** trong Studio (`BuilderInspector` và `StudioOptionsPanel`), các block và options sidebar vẫn giữ nguyên chế độ `'studio'` gọn nhẹ (`h-8 text-xs`) không gãy layout sidebar `355px`.

### CUJ 2: Validate từng trường, `Discard changes` và `Ctrl/Cmd+S` trên Custom Options Page

- **Given** Admin đang mở `#/options/<page_key>` có Field Group chứa trường bắt buộc (`required: true`) nằm trong một panel đang thu gọn (`collapsed_by_default: true`) hoặc đang hiển thị.
- **When** Admin sửa một trường khác, để trống trường bắt buộc rồi bấm `Save options` hoặc nhấn `Ctrl/Cmd+S`.
- **Then** form không gọi `PUT`, tự động mở rộng panel đang thu gọn chứa trường thiếu, gắn thông báo lỗi đỏ ngay dưới đúng control đó qua `fieldErrors` và cuộn tới lỗi đầu tiên. Nếu Admin bấm `Discard changes` và xác nhận, giá trị trở về snapshot ban đầu, xóa sạch lỗi và `dirty` về `false`.

### CUJ 3: Thiết kế Field Group nhanh, ít thao tác sai trên `FieldGroupEditorPage`

- **Given** Admin mở `#/content-structure/field-groups/new` hoặc đang sửa một Field Group có nhiều trường và `group`/`repeater` lồng nhau.
- **When** Admin bấm `+ Add field`, `+ Add sub-field`, hoặc `Duplicate` trên trường ở vị trí `idx`; dùng `Expand all` / `Collapse all` / thanh jump outline; chọn đối tượng cho `entry_ref` hoặc `term_ref`; cấu hình điều kiện hiển thị và nhấn `Ctrl/Cmd+S` hoặc nút trên thanh sticky dưới đáy.
- **Then** card mới thêm hoặc sub-field tự động mở rộng; `Duplicate` chèn bản sao vào đúng `idx + 1` và tự mở rộng; thanh jump outline cuộn & mở card được chọn; `entry_ref` hiển thị danh sách checkbox CPT thật từ `listContentTypes()` (loại trừ `pattern`/`section`) và `term_ref` hiển thị `<select>` từ `listTaxonomyDefinitions()`; nhãn điều kiện không hiện `"DNF"` và mọi danh sách rule dùng `useRowUids` ổn định; nếu submit có lỗi (ví dụ khóa trùng, thiếu lựa chọn, `adminOnlyLocation` với field public), mọi card lỗi (kể cả sub-field lồng nhau) tự động mở rộng và hiển thị viền/thông báo đỏ rõ ràng.

### CUJ 4: Quản lý thống nhất trên 4 màn `Content Models` & Cấu hình `EditorLayoutConfigurator`

- **Given** Admin điều hướng qua `Content types`, `Taxonomies`, `Field groups`, `Options pages` trong nhóm `Content Models`.
- **When** Admin: (a) tạo mới CPT / Taxonomy / Options Page; (b) chỉnh `Overview & settings` của CPT, xóa trống ô số `Items per archive page` / `Menu position` để gõ số mới, chọn icon qua `<IconPickerControl>`, bấm `Save configuration` hoặc `Reload`; (c) kiểm tra Retained Trash của CPT dormant trên `390×844`; (d) sắp xếp panel & subgroup trong `Editor layout`; (e) lọc tìm kiếm ở `Taxonomies` & `Options pages` và bấm `"Attach field group"` ngay sau khi tạo mới.
- **Then** tất cả 4 màn dùng chung `<AdminPageHeader eyebrow="Content Models / ..." />`, `<AdminEmptyState>`, `<AdminSubPanel>`, `<ModalDialogHeader>`; sau khi tạo mới CPT/Taxonomy/Options Page có ngay nút/link `"Attach field group"` mở `#/content-structure/field-groups/new` đã điền sẵn Location Rule tương ứng; gắn Taxonomy–CPT chỉ tồn tại đúng 2 góc nhìn tự nhiên (CPT → Taxonomies ở tab `Taxonomies`, Taxonomy → CPTs ở `TaxonomySettingsPanel`, đều loại trừ nhất quán `pattern` và `section`); lưu Overview CPT hiện `<AdminAlert tone="success">`, `Reload` hỏi xác nhận khi dirty, ô số không nhảy giá trị giữa chừng, Retained Trash hiển thị ngày theo `formatSiteDateTime` trong bảng `min-w-[640px]`; `EditorLayoutConfigurator` hiển thị sơ đồ 2 cột trực quan, nhãn vùng dịch chuẩn, badge loại panel + link `Edit field group`, ô nhập `New subgroup title` riêng theo panel, hỗ trợ đổi tên/đổi thứ tự subgroup + thông báo rõ khi field tự chuyển từ subgroup khác, và có banner inline khôi phục khi gặp `412`/`409`.

---

## Technical Plan (Architecture)

### 1. Kiến trúc Phân tách Variant `admin` vs `studio` cho Field Controls

```text
Caller Surface                        UnifiedFieldForm                     FieldAppearanceContext           Controls & Studio Widgets
──────────────                        ────────────────                     ──────────────────────           ─────────────────────────
PanelFieldSliceForm (grid)   ───┐
CustomOptionsPageView (grid) ───┼─▶ context != 'studio_block'        ───▶  variant = 'admin'          ───▶  ADMIN_CONTROL_CLASS (h-9 text-sm)
TermMetaFieldGroups (grid)   ───┤   && layoutMode != 'sidebar'                                              ADMIN_CHECKBOX_CLASS / od-accent
OwnerOptionsForm (grid)      ───┘                                                                           NumberControl full-width, buttons >= 28-32px

BuilderInspector (sidebar)   ───┐
StudioOptionsPanel (sidebar) ───┼─▶ context == 'studio_block'        ───▶  variant = 'studio'         ───▶  STUDIO_INPUT_CLASS (h-8 text-xs)
OwnerOptionsForm (hideSubmit)───┘   || layoutMode == 'sidebar'                                              compact widgets, sky-600 / drag-scrub
```

- **Module mới [inline code]:** `cms/admin/src/fields/fieldControlTheme.ts`:
  - Kiểu `export type FieldSurfaceVariant = 'admin' | 'studio';`
  - Context `FieldVariantContext = React.createContext<FieldSurfaceVariant>('admin')` và hook `useFieldVariant()`.
  - Các helper thuần CSS class theo variant:
    - `fieldInputClass(variant)`: trả `ADMIN_CONTROL_CLASS` khi `'admin'`, trả `STUDIO_INPUT_CLASS` khi `'studio'`.
    - `fieldTextareaClass(variant, isCode)`: dùng `ADMIN_CONTROL_CLASS`-compatible `text-sm px-3 py-2 focus:border-od-accent focus-visible:outline-od-accent` khi `'admin'`, giữ `text-xs px-2.5 py-1.5` khi `'studio'`.
    - `fieldCheckboxClass(variant)`: dùng `ADMIN_CHECKBOX_CLASS` (`h-4 w-4 accent-od-accent ...`) khi `'admin'`, dùng `h-3.5 w-3.5 accent-od-accent rounded border-zinc-300` (không còn `text-sky-600 focus:ring-sky-600`) khi `'studio'`.
    - `fieldRadioClass(variant)`: dùng `h-4 w-4 shrink-0 border-zinc-300 accent-od-accent focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50` khi `'admin'`.
    - `fieldChoiceChipClass(variant, active)` và `fieldAccentLinkClass(variant)`: dùng `border-od-accent bg-od-accent-soft text-od-accent` / `bg-od-accent text-white` ở `'admin'` (và `od-accent` hoặc `sky-*` tùy widget ở `'studio'`, nhưng **tuyệt đối không có literal `sky-*` hoặc `STUDIO_INPUT_CLASS` trong bất kỳ file nào thuộc `cms/admin/src/fields/`** — Studio class chỉ nằm trong `builder/StudioFieldControls/shared.tsx`!).
    - Wait — để `cms/admin/src/fields/` sạch 100% không import `STUDIO_INPUT_CLASS`, `fieldControlTheme.ts` định nghĩa `COMPACT_STUDIO_CONTROL_CLASS` hoặc nhận tham số từ `StudioFieldControls`? Không: `fieldControlTheme.ts` chỉ cần chứa các token Style A của `fields/` (`ADMIN_CONTROL_CLASS`, `od-accent`) và `StudioFieldControls` đọc `variant` để chọn `STUDIO_INPUT_CLASS` (`'studio'`) vs `ADMIN_CONTROL_CLASS` (`'admin'`)! Với các input thô trong `fields/controls/*`, trong nhánh `'studio'` chúng dùng `h-8 w-full min-w-0 rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:bg-zinc-100` (cùng hình học compact `h-8 text-xs`, nhưng không import `STUDIO_INPUT_CLASS` hay dùng `sky-*`), giúp `check_admin_style_a.py` kiểm soát 100% `fields/` sạch `sky-*` và sạch import `STUDIO_INPUT_CLASS`!
- **6 Widget chia sẻ trong `cms/admin/src/builder/StudioFieldControls/`:**
  - `ToggleSwitchControl`, `RangeNumberControl`, `SegmentedButtonsControl`, `ColorSwatchControl`, `MediaCardControl`, `SpacingBoxControl` nhận thêm prop tùy chọn `variant?: FieldSurfaceVariant` (mặc định `'studio'` để không làm thay đổi bất kỳ caller trực tiếp nào trong `Studio*` / `BuilderInspector`).
  - Các wrapper trong `fields/controls/` (`BasicControls.RangeControl`, `ChoiceControls.SelectControl` / `RadioButtonsControl` / `BooleanControl`, `LinkControl`, `VisualControls.ColorControl`, `MediaControl`, `SpacingControl`) đọc `const variant = useFieldVariant()` và truyền `variant={variant}` xuống các widget trên.
  - Khi `variant === 'admin'`:
    - `ToggleSwitchControl`: track dùng `bg-od-accent` & `focus-visible:outline-od-accent`; label `text-sm font-medium text-zinc-800`.
    - `RangeNumberControl`: tắt drag-scrubbing (`cursor-ew-resize` và `onPointerDown` chỉ bật khi `variant === 'studio'`); thanh range dùng `accent-od-accent`, các ô grid `1..12` và input số dùng `h-9` + `border-od-accent`/`bg-od-accent`; tách phần nhãn (`:first-child`) khỏi toolbar `readout`/`Reset` (`:nth-child(2)`) và thân input (`:nth-child(3)`) bên trong `.od-field-control`.
    - `SegmentedButtonsControl`: nút active dùng `bg-od-accent text-white` (với `py-1.5 text-xs` vừa chiều cao Admin `h-9`); tách nhãn (`:first-child`) khỏi toolbar (`:nth-child(2)`) và nhóm nút (`:nth-child(3)`).
    - `ColorSwatchControl`: swatch chọn dùng `border-od-accent ring-od-accent/25`, token chip dùng `border-od-accent bg-od-accent-soft text-od-accent`, input hex dùng `ADMIN_CONTROL_CLASS` + `font-mono`, nút phụ dùng `AdminButton` hoặc Style A secondary/ghost; nhận thêm `testId?: string` và `footer?: React.ReactNode` (cho thanh Opacity của `ColorControl` tại `VisualControls.tsx:40-64`, đồng thời đổi `accent-sky-600` ở dòng 64 sang `accent-od-accent`) để bỏ `<div>` bọc thừa ngoài `ColorControl`, và tách nhãn (`:first-child`) khỏi nút `Theme tokens`/`Clear` (`:nth-child(2)`) và bảng màu (`:nth-child(3)`).
    - `MediaCardControl`: dùng nút Style A (`AdminButton` / `border-zinc-300 focus-visible:outline-od-accent`) và điểm lấy nét `bg-od-accent`.
    - `SpacingBoxControl`: giữ nguyên `data-testid={`${testIdPrefix}-mode-*`}`, `data-testid={`${testIdPrefix}-unit-*`}`, `data-testid={`${testIdPrefix}-top/right/bottom/left`}` để bảo toàn tương thích `studio_template_regions_e2e.py`; đổi active tabs/pills sang `bg-od-accent text-white`, input/select sang `h-9 text-sm` khi `variant === 'admin'`; bỏ `<div>` bọc thừa trong `SpacingControl.tsx:43-57` và tách nhãn (`:first-child`) khỏi bộ nút mode/unit (`:nth-child(2)`) và thân ô nhập (`:nth-child(3)`).
- **Cổng kiểm tra tự động `cms/scripts/check_admin_style_a.py`:**
  - Mở rộng kiểm tra palette và control sang `top_dir == 'fields'`:
    1. Bổ sung `'fields'` vào `OFF_PALETTE_RE` và `FEATURE_SKY_RE` + chặn toàn bộ `-(?:sky)-\d+` (gồm `outline-sky-*`, `border-sky-*`, `ring-sky-*`, `accent-sky-*`, `bg-sky-*`, `text-sky-*`) trong `cms/admin/src/fields/`.
    2. Cấm import/sử dụng `STUDIO_INPUT_CLASS` bên trong `cms/admin/src/fields/`.
    3. Áp dụng kiểm tra `CHECK_RADIO_INPUT_RE` (bắt buộc `accent-od-accent` hoặc `ADMIN_CHECKBOX_CLASS`) trên mọi file `.tsx` trong `cms/admin/src/fields/`.
    4. **Giữ ranh giới rõ:** không áp dụng `RAW_BUTTON_RE`, `FIELDSET_RE` hay `DOUBLE_SHADOW_CARD_RE` cho `fields/` (vẫn chỉ siết trên `features/` strict-mode) để các micro-button và tab đặc thù trong `InlineRichTextEditor`, `LayoutPrimitives`, `StructureControls`, `GalleryControl`, `EntryRefControl` tiếp tục hợp lệ.
  - Cập nhật `self_test()` trong `check_admin_style_a.py` với fixture âm bản cho `cms/admin/src/fields/controls/Sample.tsx` (test `sky-*`, `STUDIO_INPUT_CLASS`, và checkbox thiếu `accent-od-accent`).

### 2. Sửa CSS `.od-label-left`, Sửa `fieldPathPrefix` lồng nhau, Truyền `labelPlacement` & Shared `useAdminSaveShortcut`

- **Chuẩn hóa DOM control & CSS Grid `.od-label-left` ([styles.css](../../cms/admin/src/styles.css#L476)):**
  - Trong `fieldControlTheme.ts` (được `UnifiedFieldForm.tsx` import để giữ `UnifiedFieldForm.tsx <= 580` LOC trên headroom `559/600`), định nghĩa `LEFT_LABEL_EXEMPT_TYPES = new Set<FieldType>(['group', 'repeater', 'richtext', 'boolean', 'message'])` (các khối tự chứa hộp hoặc cần toàn chiều rộng như TinyMCE / ToggleSwitchControl 2 đầu).
  - Mọi control còn lại trong `fields/controls/*` (gồm cả `NumberControl` tại `BasicControls.tsx:157-189` chuyển sang bố cục dọc chuẩn full-width khi `variant === 'admin'`, chỉ giữ `flex items-center justify-between` + `w-24 shrink-0` khi `variant === 'studio'`) và 4 widget đa phần (`RangeNumberControl`, `SegmentedButtonsControl`, `ColorSwatchControl`, `SpacingBoxControl`) bọc gốc bởi `.od-field-control grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-2 gap-y-1.5`:
    - **Con thứ nhất (`:first-child`)**: luôn **chỉ** là phần nhãn (`<FieldLabelHeader>` hoặc wrapper chứa `<label>`/`<span>` + `<ResponsiveDot>`).
    - **Con thứ hai tùy chọn (toolbar)**: các nút phụ/mode/readout/Reset/Theme tokens/Clear nằm ở hàng 1 cột phải trong stacked/`'studio'`, và khi lên `.od-label-left` desktop sẽ đi vào cột 2.
    - **Thân control (`col-span-full` / `:not(:first-child)`)**: input, bảng màu, danh sách ref, nút chọn, lỗi nội bộ.
  - Trong `@layer components` của `cms/admin/src/styles.css`:
    ```css
    @media (min-width: 768px) {
      .od-label-left {
        display: grid;
        grid-template-columns: minmax(9rem, 28%) minmax(0, 1fr);
        column-gap: 1rem;
        row-gap: 0.25rem;
        align-items: start;
      }
      .od-label-left > * { margin-top: 0; }
      .od-label-left > .od-field-control { display: contents; }
      .od-label-left > .od-field-control > :first-child {
        grid-column: 1;
        padding-top: 0.4375rem;
      }
      .od-label-left > .od-field-control > :not(:first-child),
      .od-label-left > .od-field-instructions,
      .od-label-left > .od-field-error {
        grid-column: 2;
      }
    }
    ```
  - Trên mobile (`< 768px`) và trong `'studio'`, `.od-field-control` giữ lưới `grid-cols-[minmax(0,1fr)_auto]` nên tiêu đề và nút Reset/Mode luôn nằm cùng hàng ngang gọn gàng mà không vỡ khi bật `.od-label-left` trên desktop (`>= 768px`).
- **Sửa lỗi nhân đôi `fieldPathPrefix` ở field lồng nhau (`UnifiedFieldForm` + `StructureControls`):**
  - Hiện tại `UnifiedFieldForm.tsx:420, 434` truyền `fieldPathPrefix={fullKey}` (đã chứa sẵn `field.key`), nhưng `StructureControls.tsx:55` (`GroupControl`) nối thêm `${fieldPathPrefix}.${field.key}` và `L177, L286` (`RepeaterControl`) nối `${fieldPathPrefix}.${field.key}[${idx}]`, tạo ra khóa sai dạng `hero.hero.title` / `slides.slides[0].heading`.
  - Sửa `GroupControl` truyền nguyên `fieldPathPrefix || field.key` và `RepeaterControl` truyền `${fieldPathPrefix || field.key}[${idx}]` xuống `renderNestedFields`, giúp `data-field-key`, `data-testid="unified-field-..."`, và `fieldErrors` dùng đúng đường dẫn chuẩn (`hero.title`, `slides[0].heading`).
- **Truyền `labelPlacement` & Gỡ flex hack:**
  - `PanelFieldSliceForm.tsx`: xóa `[&_.space-y-1]:md:flex [&_.space-y-1]:md:items-start [&_.space-y-1]:md:gap-3` khỏi wrapper và truyền `labelPlacement={labelPlacement}` xuống `<UnifiedFieldForm>`.
  - `TermMetaFieldGroups.tsx`: truyền `labelPlacement={grp.presentation.label_placement}` xuống `<UnifiedFieldForm>`, đồng thời thay hộp nhóm trắng bằng `<AdminSubPanel as="fieldset">` (khi `style !== 'seamless'`).
- **Hook phím tắt `useAdminSaveShortcut` & `CustomOptionsPageView`:**
  - Tạo `cms/admin/src/components/useAdminSaveShortcut.ts`:
    - `export function useAdminSaveShortcut(enabled: boolean, onSave: () => void): void`
    - Lắng nghe `keydown` trên `window`; khi `enabled` là `true`, `(event.metaKey || event.ctrlKey) && !event.altKey && event.key.toLowerCase() === 's'`, và không có `<dialog open>` nào đang mở (`!document.querySelector('dialog[open]')`), gọi `event.preventDefault()` và kích hoạt callback qua `useRef`.
  - Trong `CustomOptionsPageView.tsx`:
    - Đặt kiểm tra thiếu trường bắt buộc **trước** nhánh short-circuit `if (Object.keys(patch).length === 0)` tại `CustomOptionsPageView.tsx:202-211`: thu thập tất cả trường bắt buộc bị thiếu qua helper đệ quy `collectMissingRequiredErrors(fields, values, isDefaultLocale, readOnlyKeys)` (tôn trọng `evaluateConditions` để trường đang ẩn không bắt buộc, trả map path chuẩn `field.key` / `group.child` / `repeater[0].child`), gán `fieldErrors` vào `<UnifiedFieldForm>`, tự động mở (`collapsed[grp.group_id] = false`) mọi group chứa trường lỗi, xóa lỗi của field khi user sửa lại, và cuộn tới phần tử `[data-field-key="..."]` đầu tiên.
    - Thêm nút `Discard changes` (khi `dirty`, xác nhận qua `useAdminConfirm` rồi khôi phục `draft = { ...baseline }`, xóa `pageDrafts` scope và xóa `fieldErrors`).
    - Gắn `useAdminSaveShortcut(Boolean(snapshot && !loading && !saving && csrfToken && dirty), () => formRef.current?.requestSubmit())`.
    - Đổi header sang `<AdminPageHeader>` và group card sang `<AdminSubPanel>` (đảm bảo `0` `bg-white shadow-*`, `0` raw `<button>` và `0` `<fieldset>` chưa reset theo strict Style A).
  - Trong `OptionsPageFormCard.tsx`:
    - Nhận `onDiscard?: () => void`, hiển thị nút `Discard changes` (khi `dirty`), và gắn `useAdminSaveShortcut(canEditForm && !busy && Boolean(csrfToken) && (isNew || dirty), () => formRef.current?.requestSubmit())`.

### 3. Nâng cấp `FieldGroupEditorPage` & `FieldSpecEditorCard`

1. **Mở rộng tự động & chèn `Duplicate` tại `idx + 1`:**
   - Quản lý trạng thái mở thẻ theo `rowUid` (từ `useRowUids`):
     - `FieldGroupEditorPage` lưu `expandedByUid: Record<string, boolean>` + `knownUidsRef` và `expandCmd: { seq: number; open: boolean }` để đồng bộ xuống `FieldSpecEditorCard` (kể cả `group`/`repeater` lồng nhau).
     - Mặc định khi load lần đầu: thẻ đầu tiên (`index === 0`) mở; mọi thẻ mới được tạo (`+ Add field`, `+ Add sub-field`) hoặc mới nhân bản (`Duplicate`) được đánh dấu mở ngay khi xuất hiện (`expanded = true`) và thông báo qua `liveStatus` + `focus` vào ô nhãn của thẻ vừa thêm/nhân bản.
     - Thao tác `Duplicate` (ở cả top-level và nested sub-fields) chèn bản sao vào đúng `[...list.slice(0, idx + 1), clone, ...list.slice(idx + 1)]` thay vì cuối danh sách.
2. **Thanh công cụ Fields (`Expand all`, `Collapse all`, Field Jump Outline) & Thanh Sticky đáy:**
   - Đầu khối `Fields`: thêm nút `Expand all` và `Collapse all` (`AdminButton size="sm" variant="secondary"`).
   - Bên dưới tiêu đề `Fields` (khi `fields.length >= 1`): render **Field Jump Outline** gồm các `<AdminButton size="sm">` đánh số `#1 · <label>` (nếu trường lỗi thì viền/nền `rose`), bấm vào sẽ mở thẻ đó và gọi `scrollIntoView({ behavior: 'smooth', block: 'nearest' })` tới `[data-testid="field-builder-card-..."]`.
   - Cuối `<form>` đặt **Sticky Bottom Bar** (`sticky bottom-3 z-10 rounded-xl border border-zinc-200 bg-zinc-50/95 px-4 py-3 backdrop-blur-xs` — không dùng `bg-white` kèm `shadow-*` để tránh vi phạm `DOUBLE_SHADOW_CARD_RE` trong strict Style A):
     - Trái: badge/text trạng thái (`Unsaved changes` / `All changes saved`), số field `N/64`, gợi ý phím tắt `Ctrl/Cmd+S`.
     - Phải: `Discard changes` (`AdminButton variant="secondary"`, xác nhận qua `useAdminConfirm` trước khi khôi phục toàn bộ `title`/`localKey`/`description`/`active`/`location`/`presentation`/`fields` về `initialSerialized`) và nút lưu chính `data-testid="save-field-group-btn"` (nút lưu ở header trên dùng `data-testid="save-field-group-top-btn"` để `get_by_test_id("save-field-group-btn")` luôn duy nhất 1 phần tử cho Playwright).
   - Gắn `useAdminSaveShortcut(!isReadOnlyProvider && !saving && Boolean(csrfToken), () => formRef.current?.requestSubmit())`.
3. **Validation đệ quy & Tự mở thẻ lỗi khi submit:**
   - Tách helper thuần `fieldGroupValidation.ts`: `validateFieldGroupFields(fields, domain, adminOnlyLoc, location)` duyệt đệ quy tới sub-fields của `group`/`repeater`, trả về `Record<string, { message: string; tab: FieldTab }>` theo đường dẫn/UID field (kiểm tra label rỗng, key sai regex `[a-z][a-z0-9_]*` hoặc trùng anh em, choices rỗng khi không có `options_source`, `entry_ref` thiếu `target_types`, `term_ref` thiếu `taxonomy`, `group`/`repeater` chưa có sub-field, `min > max`, `css_var` sai regex, xung đột `adminOnlyLocation` với field public, xung đột `sync_entry_terms` với `entry_taxonomy`).
   - Khi submit thất bại ở client validation (hoặc nhận lỗi `422`/`400` từ server có nhắc key/path), tự mở tất cả thẻ cha và thẻ con lỗi, chuyển `tab` của thẻ tới tab chứa lỗi, tô viền `border-rose-400 ring-1 ring-rose-300`, hiện `<AdminAlert tone="error">` / thông báo lỗi trong card và cuộn tới thẻ lỗi đầu tiên.
4. **Pickers dữ liệu thật cho `entry_ref` & `term_ref`, nhân văn hóa copy, ổn định `useRowUids` & Strict Style A:**
   - `FieldGroupEditorPage` tải 1 lần danh mục `{ contentTypes, taxonomies, layouts, themeIds, optionsPages }` (qua helper dùng chung với `LocationRulesBuilder` để không fetch trùng) và truyền xuống `FieldSpecEditorCard` -> `FieldRelationalSettings.tsx`:
     - `entry_ref`: danh sách checkbox CPT active (đã loại bỏ `pattern` và `section`) thay cho `<input>` dấu phẩy; giữ chip cảnh báo kèm nút xóa cho giá trị cũ không còn trong danh sách.
     - `term_ref`: `<select className={ADMIN_CONTROL_CLASS}>` liệt kê `taxonomies` (`${label} (${key})`), giữ option fallback nếu taxonomy đã tắt/xóa.
   - Copy thân thiện & Strict Style A (`RAW_BUTTON_RE`, `DOUBLE_SHADOW_CARD_RE`, `FIELDSET_RE` với `0` lỗi trong `check_admin_style_a.py`):
     - `FieldGroupEditorPage.tsx`: chuyển các khung metadata (`L239`), `Fields` (`L283`), và `Group presentation settings` (`L348` `<fieldset>`) sang `<AdminSubPanel>` / `<AdminSubPanel as="fieldset">`, bảo đảm `0` raw `<button>` và `0` `bg-white shadow-*`.
     - `FieldGroupsListPage.tsx`: chuyển nút tiêu đề ở dòng 177 và nút `Disable`/`Enable` ở dòng 199 sang `<AdminButton variant="ghost" ...>` (hoặc `<a href>`), không dùng `bg-white shadow-*`.
     - `FieldSpecEditorCard.tsx`: bỏ `shadow-2xs` ở thẻ `<article>` dòng 99 (`rounded-lg border border-zinc-200 bg-white`); chuyển nút mở rộng dòng 104 sang `<AdminButton variant="ghost" size="sm" aria-expanded={expanded}>` (giữ nguyên `button[aria-expanded]` cho E2E), chuyển các nút `↑`/`↓`/`Duplicate`/`Delete` (dòng 118–129) sang `<AdminButton>`, và chuyển 4 tab cấu hình field (dòng 137–158) sang `<AdminTabs wrap>`; dùng `<optgroup label={__(ft.group)}>` với `<option value={ft.type}>{__(ft.label)}</option>`; ánh xạ `options_source` sang nhãn dịch (`Navigation menus`, `Theme menu slots`, `Contact forms`, `Content types`, `Taxonomies`, `Context fields`, `Template parts`, `Patterns`).
     - `FieldConditionalLogicEditor.tsx`: bỏ `"DNF: OR of AND groups"` → `"Show this field conditionally"` + mô tả `"Matches when any group passes (all rules inside a group must match)."`; dùng `useRowUids` cho cả OR groups và AND rules (`ConditionGroupCard`); chuyển nút `Remove group` (dòng 106), `+ AND`, `×` sang `<AdminButton>`.
     - `LocationRulesBuilder.tsx`: dùng `<AdminSubPanel as="fieldset">` (dòng 163), `useRowUids` cho từng OR branch & từng AND rule (`LocationRuleBranch`), chuyển **toàn bộ** raw `<button>` gồm nút domain (dòng 180 — giữ `role="button"` cho `acf_content_structure_e2e.py:168, 256`), `Remove OR group` (dòng 215), `+ AND` (dòng 269), và `×` (dòng 278) sang `<AdminButton>`, và ánh xạ badge domain sang nhãn dịch.
     - **Kiểm soát LOC:** Tách `FieldRelationalSettings.tsx`, `FieldPresentationTab.tsx`, `fieldGroupValidation.ts`, `fieldGroupPrefill.ts` để `FieldGroupEditorPage.tsx` và `FieldSpecEditorCard.tsx` đều `< 450` LOC (`<= 600`).

### 4. Thống nhất 4 màn `Content Models` & Nâng cấp `EditorLayoutConfigurator`

| Màn hình | Header chuẩn (`AdminPageHeader`) | Chuẩn hóa Style A & UX chính |
|---|---|---|
| **1. Content Types** (`ContentTypeSchemaSettings`, `ContentTypeForm`, `ContentTypeGeneralPanel`, `ContentTypeColumnsEditor`, `ContentTypeRetainedTrashPanel`, `ContentTypeDeleteModal`) | `eyebrow={__("Content Models / Content types")}` · `title={__("Content types")}` | Tách `ContentTypeTaxonomiesPanel.tsx` & `contentTypeDraftHelpers.ts` (đưa `ContentTypeSchemaSettings.tsx` xuống `< 600` LOC); dùng `<AdminSubPanel>` / `<AdminSubPanel as="fieldset">` thay card lồng & chuyển pill chọn CPT (`L966`) sang `<AdminButton>` (giữ nguyên tên `{label} ({key})` cho `acf_content_structure_e2e.py:88, 99`, `0` raw `<button>`, `0` `bg-white shadow-*`); thông báo thành công (`settingsNotice`) khi lưu Overview; thêm `Discard changes` + hỏi xác nhận `confirmActionMessage` khi bấm `Reload` nếu đang dirty; giữ string state cho `archive_per_page` & `menu_position` (hết tự nhảy `12`/`0`); thay `<select>` icon bằng `<IconPickerControl>`; bỏ hậu tố dev (`(list_columns)`, `(draft_publish)`, `(immediate)`, `(public)`, `(has_archive)`, `(hierarchical)`, `(editor)`, `(featured_image)`, `(builder)`, `(excerpt)`, `(menu_order)`); Retained Trash dùng `formatSiteDateTime` + `<table className="w-full min-w-[640px]">` + `<AdminEmptyState>` (giữ nguyên chuỗi `"No retained Trash entries"` cho `entry_lifecycle_trash_e2e.py:302`); Delete modal dùng `<ModalDialog>` + `<ModalDialogHeader>`; thêm `<a href>` `"Attach field group"` ngay trên banner sau tạo CPT. |
| **1b. Editor Layout** (`EditorLayoutConfigurator` + `EditorLayoutSchematic` + `EditorLayoutSubgroups`) | Sub-section chuẩn bên trong tab `Editor layout` | Thay chữ thô `main_top`/`sidebar` bằng `enumLabel(rk)`; thêm sơ đồ xem trước 2 cột (`main_top / main_primary / main_bottom \| sidebar`) phản ánh trạng thái bật/ẩn trực tiếp; badge loại panel (`Core`, `Field group`, `Plugin action`, `Plugin metabox`) + link `<a href="#/content-structure/field-groups/...">Edit field group</a>`; đổi `newSubgroupTitle` thành map theo từng `panel_id`; cho phép đổi tên inline & sắp xếp `↑`/`↓` subgroup; hiển thị thông báo rõ khi tick field tự di chuyển từ subgroup khác; thêm banner inline phục hồi `412`/`409` + nút `Reload latest layout` + phím tắt `Ctrl/Cmd+S`. |
| **2. Taxonomies** (`TaxonomyDefinitionsPage`, `TaxonomySettingsPanel`, `taxonomyDefinitionsHelpers`) | `eyebrow={__("Content Models / Taxonomies")}` · `title={__("Taxonomies")}` | Thêm thanh tìm kiếm (`ADMIN_TOOLBAR_INPUT_CLASS`) + bộ lọc (`All` / `Custom` / `Built-in & Provider`) + `<AdminEmptyState>`; đổi `"Term"` → `"Manage terms"` (`L490`); thêm `Discard changes` và `Close` trong form tạo/sửa; gộp cấu hình Taxonomy–CPT về **đúng 1 điểm trên màn này (`TaxonomySettingsPanel` — Attach to content types)** và **loại bỏ tab 2 trùng lặp `Content type eligibility`** cùng toàn bộ dead state/effect/handler/helper đi kèm (~200 LOC tại `TaxonomyDefinitionsPage.tsx:48-58, 72-79, 134-194, 234-274, 358-406, 527-573` & `taxonomyDefinitionsHelpers.ts:11-80`, chỉ giữ `types` từ `listContentTypes()` cho `TaxonomySettingsPanel`); thống nhất lọc `key !== 'pattern' && key !== 'section'` ở cả `ContentTypeSchemaSettings` lẫn `TaxonomySettingsPanel` (giữ nguyên nhãn checkbox `{label} ({key})` cho `acf_content_structure_e2e.py:156`); chuyển `<fieldset>` (`TaxonomySettingsPanel.tsx:93, 206`) sang `<AdminSubPanel as="fieldset">` và form tạo/sửa sang `<AdminSubPanel>` (`0` raw `<button>`, `0` `bg-white shadow-*`); thêm `"Attach field group"` sau tạo Taxonomy. |
| **3. Field Groups** (`FieldGroupsWorkspace`, `FieldGroupsListPage`, `FieldGroupEditorPage`) | `eyebrow={__("Content Models / Field groups")}` · `title={__("Field groups")}` | Dùng `<AdminEmptyState>`, `AdminButton` lọc domain & thao tác dòng, `<ModalDialog>` + `<ModalDialogHeader>` cho modal Purge, badge domain/owner đã dịch qua `enumLabel`; `FieldGroupEditorPage` tự nhận prefill từ `parseFieldGroupPrefillFromHash(window.location.hash)` khi mở `#/content-structure/field-groups/new?param=...&value=...` (chỉ áp dụng khi mount sau `mayLeave()`). |
| **4. Options Pages** (`OptionsPagesListPage`, `OptionsPageFormCard`, `CustomOptionsPageView`) | `eyebrow={__("Content Models / Options pages")}` · `title={__("Options pages")}` | Thêm thanh tìm kiếm + lọc theo `parent_menu` (`ADMIN_TOOLBAR_SELECT_CLASS`) + `<AdminEmptyState>`; dịch nhãn `parent_menu`/`min_edit_role`/`owner.kind`; thêm `Discard changes` + `Ctrl/Cmd+S` vào `OptionsPageFormCard` và `CustomOptionsPageView`; giữ `0` raw `<button>` và `0` `bg-white shadow-*`; nâng modal xóa lên `<ModalDialog ariaLabelledBy="delete-options-page-title">` + `<ModalDialogHeader titleId="delete-options-page-title">` (`acf_content_structure_e2e.py:309`); thêm `"Attach field group"` ngay trên banner sau tạo Options Page. |

#### Kiến trúc Hợp nhất 3-way Taxonomy–CPT Eligibility (Không đụng Backend)

```text
Direction 1 (CPT → Taxonomies)                     Direction 2 (Taxonomy → CPTs)
──────────────────────────────                     ─────────────────────────────
ContentTypeSchemaSettings → Taxonomies tab         TaxonomyDefinitionsPage → Definitions → TaxonomySettingsPanel
+ ContentTypeForm (create)                         ("Attach to content types" checkboxes)
• Calls PUT /api/admin/taxonomy/eligibility/{cpt}  • Calls POST/PATCH /api/admin/taxonomy/definitions
• CAS-safe rebase / discard / inactive-provider    • Syncs content_type_taxonomy_overrides in 1 tx
• Excludes 'pattern' AND 'section'                 • Excludes 'pattern' AND 'section'
        ▲                                                          │
        └──────── Cross-link: "Manage CPT overrides" ──────────────┘

[REMOVED] TaxonomyDefinitionsPage Tab 2 ("Content type eligibility")
          (redundant CPT-first selector with missing 'pattern' exclusion & split dirty state)
```

---

## Alternatives Considered

| Phương án đã cân nhắc | Lý do chọn / từ chối |
|---|---|
| **Nhân bản toàn bộ 25 field controls thành `fields/admin/*` và `fields/studio/*` riêng** | **Từ chối.** Nhân đôi code validation, `resolveResponsiveValue`, media pinning, DNF condition evaluation và vi phạm quy tắc DRY trong `AGENTS.md`. Dùng `FieldVariantContext` (`'admin' \| 'studio'`) giữ 100% logic dùng chung mà tách sạch hoàn toàn giao diện. |
| **Chỉnh CSS `.od-label-left` bằng selector phỏng đoán cấp DOM (`> div > div:first-child`) không gắn class đánh dấu** | **Từ chối.** Rất dễ vỡ khi control có wrapper lồng nhau (`LinkControl`, `ColorSwatchControl`, `EntryRefControl`) hoặc khi `instructions`/`errMsg` xuất hiện phía dưới. Gắn lớp ngữ nghĩa `.od-field-control` + `.od-field-instructions` + `.od-field-error` đảm bảo căn cột tuyệt đối ở `>= 768px` cho mọi control. |
| **Sửa `App.tsx` và `router.ts` để thêm route/prop điều hướng cross-link `"Attach field group"` (hoặc lưu RAM prefill trước `mayLeave()`)** | **Từ chối.** Sửa `App.tsx`/`router.ts` vi phạm ranh giới lane song song; còn ghi biến RAM trước `mayLeave()` sẽ làm rò prefill cũ nếu user bấm Cancel khi đang dirty. Dùng thẻ `<a href="#/content-structure/field-groups/new?param=...&value=...">` (hoặc `onNavigateHash`) để `App.tsx` giữ nguyên query hash khi `router.ts:127` không đặt `redirectHash`, và chỉ parse sau khi `mayLeave()` cho phép mở `FieldGroupEditorPage` — vừa an toàn dirty-leave vừa `0` xung đột merge. |
| **Gỡ bỏ hoàn toàn phần chọn CPT khỏi `TaxonomySettingsPanel`, chỉ giữ ở `ContentTypeSchemaSettings`** | **Từ chối.** Khi Admin vừa tạo một Taxonomy mới (ví dụ `Brand`), việc tick chọn luôn các CPT áp dụng (`Products`, `Posts`) ngay trong form tạo Taxonomy rất tự nhiên và được `acf_content_structure_e2e.py:156` kiểm chứng trực tiếp. Bỏ tab 2 thừa ở `TaxonomyDefinitionsPage` giúp gom về đúng 2 góc nhìn sạch sẽ (1 cho Taxonomy→CPT, 1 cho CPT→Taxonomies). |

---

## Non-Functional Requirements

1. **Bảo toàn dữ liệu & Dirty-State Safety:**
   - Mọi thao tác `Reload` (CPT Overview, Layout), chuyển item đang chỉnh sửa (Taxonomies, Options Pages), hoặc `Discard changes` (`CustomOptionsPageView`, `OptionsPageFormCard`, `FieldGroupEditorPage`, `ContentTypeGeneralPanel`) khi `dirty === true` đều yêu cầu xác nhận hoặc giữ nguyên draft trong RAM (kể cả khi gặp `401`/`412`) theo [Core Foundation](../contracts/CORE_FOUNDATION.md).
   - Loại bỏ tab 2 `Content type eligibility` ở `TaxonomyDefinitionsPage` không xóa dữ liệu backend; mọi `content_type_taxonomy_overrides` và association vẫn đọc/ghi qua `ContentTypeSchemaSettings` và `TaxonomySettingsPanel`.
2. **Tuân thủ Style A & Responsive (`1440×900` và `390×844`):**
   - `0` tràn ngang (`scrollWidth <= innerWidth`) trên cả desktop và mobile; bảng dữ liệu `FieldGroupsListPage` và `ContentTypeRetainedTrashPanel` đặt trong khung cuộn ngang `min-w-[640px]`/`[700px]`.
   - `check_admin_style_a.py` quét cả `cms/admin/src/fields/` và các module strict-mode trong `content/`, `field-groups/`, `options-pages/`, `taxonomy/` đạt `0` lỗi.
3. **Giới hạn LOC & Tổ chức Module (`<= 600` LOC):**
   - Tách module theo tính năng thực tế (không dùng tên `part_*`): `UnifiedFieldForm.tsx` giữ `<= 580` LOC (trên nền `559` LOC hiện tại); `TaxonomyDefinitionsPage.tsx` xóa sạch dead code tab 2 để giữ `< 450` LOC; `ContentTypeSchemaSettings.tsx` giảm từ `1,255` xuống `< 600` LOC; mọi file mới/sửa trong `cms/admin/src/` đều `<= 600` LOC; gỡ hoặc hạ ngưỡng trong `cms/scripts/loc-baseline.json`.
4. **Bản địa hóa (`check-i18n.mjs --strict`):**
   - Mọi chuỗi hiển thị dùng `__()` / `_x()` / `_n()` / `enumLabel()`, đồng bộ `cms/l10n/{opendash.pot,vi.po}` và `cms/scripts/check-i18n-inventory.json`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **Shared Field Theme, Hooks, Dialogs, CSS & L10n Helpers:**
  - `cms/admin/src/fields/fieldControlTheme.ts` *(Create)*: `FieldSurfaceVariant`, `FieldVariantContext`, `useFieldVariant()`, `fieldInputClass()`, `fieldTextareaClass()`, `fieldCheckboxClass()`, `fieldRadioClass()`, `fieldChoiceChipClass()`, `LEFT_LABEL_EXEMPT_TYPES`.
  - `cms/admin/src/components/useAdminSaveShortcut.ts` *(Create)*: `useAdminSaveShortcut(enabled: boolean, onSave: () => void): void` (chặn mặc định trình duyệt khi nhấn `Ctrl/Cmd+S`, tự bỏ qua nếu đang mở `<dialog open>`).
  - `cms/admin/src/components/ModalDialog.tsx` *(Modify)*: hỗ trợ tùy chọn `ariaLabelledBy?: string` trên `ModalDialog` và `titleId?: string` trên `ModalDialogHeader`.
  - `cms/admin/src/styles.css` *(Modify)*: sửa `.od-label-left` trong `@layer components` thành CSS Grid 2 cột responsive (`>= 768px`) phối hợp `.od-field-control` + `.od-field-instructions` + `.od-field-error`.
  - `cms/admin/src/i18n/enumLabels.ts` *(Modify)*: bổ sung khóa `draft`, `published`, `content`, `term`, `options_page`, `core`, `user`, `theme`, `plugin`, `provider_inactive`, `withdrawn`, `editor`, `admin`, `settings`, `system`, `appearance`, `top_level` vào `statusLabels`.
- **Field Engine & Shared Controls (`fields/` + `StudioFieldControls/` + `PanelFieldSliceForm` + `TermMetaFieldGroups` + Gate):**
  - `cms/admin/src/fields/types.ts` *(Modify)*: định nghĩa chung `ResponsiveDotInfo` và `FieldSurfaceVariant` để `fields/` không phải phụ thuộc chéo vào style của `StudioFieldControls`.
  - `cms/admin/src/fields/UnifiedFieldForm.tsx` *(Modify)*: thêm prop `variant?: FieldSurfaceVariant` (mặc định `context === 'studio_block' || layoutMode === 'sidebar' ? 'studio' : 'admin'`), bọc `FieldVariantContext.Provider`, gắn `.od-field-instructions`/`.od-field-error` và áp dụng `.od-label-left` có điều kiện qua `LEFT_LABEL_EXEMPT_TYPES`.
  - `cms/admin/src/builder/StudioFieldControls/shared.tsx`, `basic.tsx`, `color_media.tsx`, `spacing.tsx` *(Modify)*: hỗ trợ prop `variant?: FieldSurfaceVariant` (mặc định `'studio'`), dùng `ADMIN_CONTROL_CLASS` / `od-accent` / tắt drag-scrubbing / giữ đầy đủ `data-testid` khi `variant === 'admin'`.
  - `cms/admin/src/fields/controls/BasicControls.tsx`, `ChoiceControls.tsx`, `DateTimeControls.tsx`, `LinkControl.tsx`, `SecretControl.tsx`, `VisualControls.tsx`, `MediaControl.tsx`, `SpacingControl.tsx`, `EntryRefControl.tsx`, `TermRefControl.tsx`, `GalleryControl.tsx`, `StructureControls.tsx`, `LayoutPrimitives.tsx` *(Modify)*: gỡ 100% `STUDIO_INPUT_CLASS` và `sky-*`; dùng `useFieldVariant()` + `.od-field-control`; sửa `NumberControl` full-width ở `'admin'`; nâng nút `<24px` lên `h-8 w-8` (Admin) / `h-7 w-7` (Studio); ánh xạ `publication_status` qua `enumLabel`; bật `<AdminTabs wrap>` ở `FieldTabLayout`.
  - `cms/admin/src/features/editor/PanelFieldSliceForm.tsx` *(Modify)*: gỡ flex hack ở dòng 99 và truyền `labelPlacement={labelPlacement}` vào `<UnifiedFieldForm>`.
  - `cms/admin/src/features/taxonomy/TermMetaFieldGroups.tsx` *(Modify)*: truyền `labelPlacement={grp.presentation.label_placement}` + `fieldErrors` tùy chọn vào `<UnifiedFieldForm>`, dùng `<AdminSubPanel as="fieldset">`.
  - `cms/scripts/check_admin_style_a.py` *(Modify)*: quét `cms/admin/src/fields/` (cấm `sky-*`, màu off-palette, import `STUDIO_INPUT_CLASS`, kiểm `accent-od-accent`/`ADMIN_CHECKBOX_CLASS`) và thêm negative tests trong `self_test()`.
- **Custom Options & Field Groups Overhaul:**
  - `cms/admin/src/features/options-pages/CustomOptionsPageView.tsx` *(Modify)*: thu thập đủ `fieldErrors` đệ quy, tự mở collapsed groups chứa lỗi, thêm `Discard changes`, gắn `useAdminSaveShortcut`, dùng `<AdminPageHeader>` + `<AdminSubPanel>`.
  - `cms/admin/src/features/options-pages/OptionsPageFormCard.tsx` *(Modify)*: thêm `Discard changes`, gắn `useAdminSaveShortcut`, chuẩn hóa `ADMIN_CONTROL_CLASS`.
  - `cms/admin/src/features/field-groups/fieldGroupPrefill.ts` *(Create)*: helper thuần stateless `buildAttachFieldGroupHash(param, value)` và `parseFieldGroupPrefillFromHash(hash)` (validate allowlist `content_type | taxonomy_term | options_page` và pattern giá trị an toàn; đọc từ `window.location.hash` chỉ sau khi `mayLeave()` thông qua).
  - `cms/admin/src/features/field-groups/fieldGroupValidation.ts` *(Create)*: `validateFieldGroupForm(input, ctx)` trả bản đồ lỗi theo path/UID & tab cần mở.
  - `cms/admin/src/features/field-groups/FieldRelationalSettings.tsx` *(Create)*: picker checkbox CPT cho `entry_ref` (loại trừ `pattern`/`section`) và `<select>` taxonomy cho `term_ref` từ `listContentTypes()`/`listTaxonomyDefinitions()`.
  - `cms/admin/src/features/field-groups/FieldPresentationTab.tsx` *(Create)*: tách tab `Presentation & Access` khỏi `FieldSpecEditorCard.tsx` để giữ `< 450` LOC.
  - `cms/admin/src/features/field-groups/FieldGroupsWorkspace.tsx`, `FieldGroupsListPage.tsx`, `FieldGroupEditorPage.tsx`, `FieldSpecEditorCard.tsx`, `FieldConditionalLogicEditor.tsx`, `LocationRulesBuilder.tsx`, `FieldChoicesEditor.tsx` *(Modify)*: đồng bộ Style A, tự mở thẻ mới/nhân bản/lồng nhau/lỗi, nhân bản tại `idx + 1`, `Expand all`/`Collapse all`, field jump outline, sticky bottom bar + `Discard changes` + `Ctrl/Cmd+S`, `useRowUids` cho rule rows, nhân văn hóa `"DNF"`/`domain`/`options_source`/`<optgroup>`.
- **4 Màn `Content Models` & `EditorLayoutConfigurator`:**
  - `cms/admin/src/features/content/contentTypeDraftHelpers.ts` *(Create)*: tách hằng số, `copySettings`, `settingsDiffer`, `rebaseSettingsDraft` helper ra khỏi `ContentTypeSchemaSettings.tsx`.
  - `cms/admin/src/features/content/ContentTypeTaxonomiesPanel.tsx` *(Create)*: tách tab `Taxonomies` (kèm loại trừ nhất quán `pattern` và `section`) khỏi `ContentTypeSchemaSettings.tsx`.
  - `cms/admin/src/features/content/useContentTypeSettings.ts` *(Create)*: tách state/load/save/discard/reload của `Overview & settings` khỏi `ContentTypeSchemaSettings.tsx`.
  - `cms/admin/src/features/content/useContentTypeTaxonomies.ts` *(Create)*: tách state/gắn/bỏ/override/reorder của `Taxonomies` khỏi `ContentTypeSchemaSettings.tsx`.
  - `cms/admin/src/features/content/useContentTypeRetainedTrash.ts` *(Create)*: tách truy vấn và xóa vĩnh viễn `Retained Trash` cho dormant CPT khỏi `ContentTypeSchemaSettings.tsx`.
  - `cms/admin/src/features/content/EditorLayoutSchematic.tsx` *(Create)*: sơ đồ trực quan 2 cột (`main_top / main_primary / main_bottom | sidebar`) hiển thị tóm tắt panel bật/ẩn.
  - `cms/admin/src/features/content/EditorLayoutSubgroups.tsx` *(Create)*: quản lý subgroup riêng từng panel (thêm mới, đổi tên inline, sắp xếp `↑`/`↓`, gắn field kèm thông báo khi di chuyển field từ subgroup khác).
  - `cms/admin/src/features/content/ContentTypeSchemaSettings.tsx`, `ContentTypeForm.tsx`, `ContentTypeGeneralPanel.tsx`, `ContentTypeColumnsEditor.tsx`, `ContentTypeRetainedTrashPanel.tsx`, `ContentTypeDeleteModal.tsx`, `EditorLayoutConfigurator.tsx` *(Modify)*: thống nhất `<AdminPageHeader>`/`<AdminSubPanel>`/`<ModalDialogHeader>`, thông báo lưu Overview, xác nhận `Reload` + `Discard changes`, numeric text states, `<IconPickerControl>`, bỏ hậu tố dev, `formatSiteDateTime` + `min-w-[640px]`, nâng cấp layout configurator (`enumLabel`, badge loại panel + link Field Group, banner `412`/`409` + reload, `Ctrl/Cmd+S`), cross-link `"Attach field group"`.
  - `cms/admin/src/features/taxonomy/TaxonomyEditorPanel.tsx` *(Create)*: tách panel chỉnh sửa/tạo taxonomy khỏi `TaxonomyDefinitionsPage.tsx` để giữ `< 450` LOC.
  - `cms/admin/src/features/taxonomy/TaxonomyDefinitionsPage.tsx`, `TaxonomySettingsPanel.tsx`, `taxonomyDefinitionsHelpers.ts` *(Modify)*: bỏ tab 2 trùng lặp `Content type eligibility`, thêm tìm kiếm/lọc + `<AdminEmptyState>`, `Discard changes` + `Close`, `"Manage terms"`, thống nhất loại trừ `pattern`/`section`, cross-link `"Attach field group"` & `"Manage CPT overrides"`.
  - `cms/admin/src/features/options-pages/OptionsPagesListPage.tsx` *(Modify)*: thêm tìm kiếm + lọc theo parent menu + `<AdminEmptyState>`, dịch nhãn enum, `<ModalDialog ariaLabelledBy="delete-options-page-title">` + `<ModalDialogHeader>`, cross-link `"Attach field group"`.
- **Tests, Ratchets & L10n:**
  - `cms/scripts/loc-baseline.json`, `cms/scripts/check-i18n-inventory.json`, `cms/l10n/opendash.pot`, `cms/l10n/vi.po` *(Modify)*
  - `cms/admin/scripts/test-field-engine.mjs`, `cms/admin/src/features/field-groups/fieldGroupControls.test.mjs`, `cms/scripts/acf_content_structure_e2e.py` *(Modify)*
  - `cms/scripts/field_controls_and_models_ux_e2e.py` *(Create)*

---

### Slice S01: Admin vs. Studio Field Variant, `.od-label-left` CSS Grid, `labelPlacement` Forwarding & Shared Hooks

- **Dependencies:** `origin/main` (`3b4bf942`).
- **File Ownership:**
  - `cms/admin/src/fields/fieldControlTheme.ts` *(Create)*
  - `cms/admin/src/components/useAdminSaveShortcut.ts` *(Create)*
  - `cms/admin/src/components/ModalDialog.tsx` *(Modify)*
  - `cms/admin/src/styles.css` *(Modify)*
  - `cms/admin/src/i18n/enumLabels.ts` *(Modify)*
  - `cms/admin/src/fields/types.ts` *(Modify)*
  - `cms/admin/src/fields/UnifiedFieldForm.tsx` *(Modify)*
  - `cms/admin/src/features/editor/PanelFieldSliceForm.tsx` *(Modify)*
  - `cms/admin/src/features/taxonomy/TermMetaFieldGroups.tsx` *(Modify)*
- **Acceptance Criteria:**
  - `UnifiedFieldForm` cung cấp `FieldVariantContext` mặc định `'studio'` khi `context === 'studio_block' || layoutMode === 'sidebar'`, và `'admin'` cho các form Admin; nhận tùy chọn `variant?: FieldSurfaceVariant`; nhập `FieldSurfaceVariant`, `FieldVariantContext`, `useFieldVariant`, và `LEFT_LABEL_EXEMPT_TYPES` từ `fieldControlTheme.ts` để giữ `UnifiedFieldForm.tsx <= 580` LOC (`<= 600` trên nền `559` LOC hiện tại).
  - `.od-label-left` trong `@layer components` của `styles.css` chia lưới 2 cột `minmax(9rem, 28%) minmax(0, 1fr)` tại `>= 768px` cho `.od-field-control` (cột 1 label, cột 2 control + `.od-field-instructions` + `.od-field-error`) và xếp 1 cột trên `< 768px`.
  - `PanelFieldSliceForm.tsx` xóa bỏ flex hack cũ và truyền `labelPlacement`; `TermMetaFieldGroups.tsx` truyền `labelPlacement={grp.presentation.label_placement}` và dùng `<AdminSubPanel as="fieldset">`.
  - `useAdminSaveShortcut` bắt `Ctrl/Cmd+S` an toàn khi không có `<dialog open>` và không rò rỉ listener; `ModalDialog` hỗ trợ `ariaLabelledBy` và `ModalDialogHeader` hỗ trợ `titleId`.
  - `enumLabels.ts` ánh xạ đầy đủ `draft`, `published`, domain, owner, parent menu và status tokens cần thiết.
  - Mọi file sửa/tạo `<= 600` LOC; Tier 0 (`typecheck`) PASS.
- **Rollback:** `git revert` commit Slice S01.

### Slice S02: Decouple `fields/controls/*` & `StudioFieldControls/*` + `check_admin_style_a.py` Enforcement

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/builder/StudioFieldControls/shared.tsx` *(Modify)*
  - `cms/admin/src/builder/StudioFieldControls/basic.tsx` *(Modify)*
  - `cms/admin/src/builder/StudioFieldControls/color_media.tsx` *(Modify)*
  - `cms/admin/src/builder/StudioFieldControls/spacing.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/BasicControls.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/ChoiceControls.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/DateTimeControls.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/LinkControl.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/SecretControl.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/VisualControls.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/MediaControl.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/SpacingControl.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/EntryRefControl.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/TermRefControl.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/GalleryControl.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/StructureControls.tsx` *(Modify)*
  - `cms/admin/src/fields/controls/LayoutPrimitives.tsx` *(Modify)*
  - `cms/scripts/check_admin_style_a.py` *(Modify)*
- **Acceptance Criteria:**
  - `0` import `STUDIO_INPUT_CLASS` và `0` class `sky-*` trong toàn bộ `cms/admin/src/fields/**`.
  - Mọi control (gồm cả `SpacingControl` không còn `<div>` bọc thừa, `ColorControl` dùng prop `testId`/`footer` trên `ColorSwatchControl` không còn `accent-sky-600`, và `RangeNumberControl`/`SegmentedButtonsControl`/`ColorSwatchControl`/`SpacingBoxControl`) tách sạch nhãn (`:first-child`) khỏi toolbar (`:nth-child(2)`) và thân nhập liệu (`col-span-full` / `:not(:first-child)`) trong `.od-field-control`, giúp `.od-label-left` chia đúng cột trên `>= 768px` mà vẫn giữ label + toolbar cùng 1 dòng ở stacked/`'studio'`.
  - `NumberControl` trong variant `'admin'` chuyển sang bố cục dọc full-width trong `.od-field-control` (không bó `w-24 shrink-0`); `RangeNumberControl` tắt drag-scrubbing khi `'admin'`; 6 widget của `StudioFieldControls` chuyển toàn bộ active/focus/accent sang `od-accent` & `h-9` khi `variant === 'admin'`, giữ nguyên hình học compact và `data-testid` khi `variant === 'studio'`.
  - `StructureControls.tsx` sửa lỗi nhân đôi prefix ở `GroupControl` (`L55` dùng `fieldPathPrefix || field.key`) và `RepeaterControl` (`L177, L286` dùng `${fieldPathPrefix || field.key}[${idx}]`) để `data-field-key` và `fieldErrors` khớp path chuẩn (`hero.title`, `slides[0].heading`).
  - `FieldTabLayout` dùng `<AdminTabs wrap>` ở chế độ top và `od-accent` tokens ở chế độ left.
  - Mọi nút thao tác `↑`/`↓`/`⧉`/`✕` trong `EntryRefControl`, `StructureControls` và `GalleryControl` đạt kích thước chạm `>= 28px` (`h-8 w-8` ở `'admin'`, `h-7 w-7` ở `'studio'`).
  - `EntryRefControl` hiển thị `enumLabel(summary.publication_status)` / `enumLabel(row.publication_status)` thay cho raw `'draft'`/`'published'`.
  - `python cms/scripts/check_admin_style_a.py` và `python cms/scripts/check_admin_style_a.py --self-test` PASS (bao gồm negative fixtures mới cho `cms/admin/src/fields/` mà vẫn giữ `RAW_BUTTON_RE`/`FIELDSET_RE`/`DOUBLE_SHADOW_CARD_RE` chỉ áp dụng trên strict `features/`).
- **Rollback:** `git revert` commit Slice S02.

### Slice S03: `CustomOptionsPageView` Validation/Shortcut/Discard & `FieldGroupEditorPage` / `FieldSpecEditorCard` Overhaul

- **Dependencies:** Slice S01, Slice S02.
- **File Ownership:**
  - `cms/admin/src/features/options-pages/CustomOptionsPageView.tsx` *(Modify)*
  - `cms/admin/src/features/options-pages/OptionsPageFormCard.tsx` *(Modify)*
  - `cms/admin/src/features/field-groups/fieldGroupPrefill.ts` *(Create)*
  - `cms/admin/src/features/field-groups/fieldGroupValidation.ts` *(Create)*
  - `cms/admin/src/features/field-groups/FieldRelationalSettings.tsx` *(Create)*
  - `cms/admin/src/features/field-groups/FieldPresentationTab.tsx` *(Create)*
  - `cms/admin/src/features/field-groups/FieldGroupsWorkspace.tsx` *(Modify)*
  - `cms/admin/src/features/field-groups/FieldGroupsListPage.tsx` *(Modify)*
  - `cms/admin/src/features/field-groups/FieldGroupEditorPage.tsx` *(Modify)*
  - `cms/admin/src/features/field-groups/FieldSpecEditorCard.tsx` *(Modify)*
  - `cms/admin/src/features/field-groups/FieldConditionalLogicEditor.tsx` *(Modify)*
  - `cms/admin/src/features/field-groups/LocationRulesBuilder.tsx` *(Modify)*
  - `cms/admin/src/features/field-groups/FieldChoicesEditor.tsx` *(Modify)*
- **Acceptance Criteria:**
  - `CustomOptionsPageView` chạy `collectMissingRequiredErrors` **trước** nhánh short-circuit `Object.keys(patch).length === 0`, gắn đủ `fieldErrors` xuống `UnifiedFieldForm`, tự mở group đang thu gọn khi lỗi required, có nút `Discard changes`, `<AdminPageHeader>`, `<AdminSubPanel>`, và phím tắt `Ctrl/Cmd+S`; `OptionsPageFormCard` có `Discard changes` và `Ctrl/Cmd+S`.
  - `FieldGroupsListPage` dùng `<AdminPageHeader eyebrow={__("Content Models / Field groups")} />`, `<AdminEmptyState>`, `<ModalDialog>` + `<ModalDialogHeader>`, badge domain/owner dịch qua `enumLabel`, chuyển raw `<button>` dòng 177 & 199 sang `<AdminButton>` (hoặc `<a href>`).
  - `FieldGroupEditorPage` và `FieldSpecEditorCard`: card mới thêm, nhân bản (`idx + 1`), và sub-field lồng nhau tự động mở rộng; có `Expand all` / `Collapse all` + Field Jump Outline (`<AdminButton>`); có thanh sticky bottom bar (`bg-zinc-50/95` không dùng `bg-white shadow-*`, nút `Save` với `data-testid="save-field-group-btn"`, `Discard changes`, trạng thái dirty, `Ctrl/Cmd+S`); submit lỗi tự mở card (cả cha lẫn con lồng nhau), chuyển tab lỗi và tô đỏ viền/cảnh báo; `entry_ref` chọn CPT bằng checkbox từ `listContentTypes()` (loại trừ `pattern`/`section`) và `term_ref` chọn `<select>` từ `listTaxonomyDefinitions()`; bỏ chuỗi `"DNF"` và raw `options_source`/`domain`; `FieldSpecEditorCard` bỏ `shadow-2xs`, dùng `<AdminTabs wrap>` và `<AdminButton>` (giữ `button[aria-expanded]`); `FieldConditionalLogicEditor` và `LocationRulesBuilder` dùng `useRowUids`, `<AdminSubPanel as="fieldset">` và `<AdminButton>` (giữ `role="button"` cho domain selector).
  - `FieldGroupEditorPage.tsx`, `FieldSpecEditorCard.tsx`, và các file mới đều `<= 600` LOC; Tier 0 (`typecheck`) và `check_admin_style_a.py` PASS với `0` lỗi strict Style A (`RAW_BUTTON_RE`, `DOUBLE_SHADOW_CARD_RE`, `FIELDSET_RE`).
- **Rollback:** `git revert` commit Slice S03.

### Slice S04: Unify `ContentTypeSchemaSettings`, `EditorLayoutConfigurator`, `TaxonomyDefinitionsPage`, `OptionsPagesListPage` & Eligibility Consolidation

- **Dependencies:** Slice S01, Slice S03 (`fieldGroupPrefill.ts`).
- **File Ownership:**
  - `cms/admin/src/features/content/contentTypeDraftHelpers.ts` *(Create)*
  - `cms/admin/src/features/content/ContentTypeTaxonomiesPanel.tsx` *(Create)*
  - `cms/admin/src/features/content/useContentTypeSettings.ts` *(Create)*
  - `cms/admin/src/features/content/useContentTypeTaxonomies.ts` *(Create)*
  - `cms/admin/src/features/content/useContentTypeRetainedTrash.ts` *(Create)*
  - `cms/admin/src/features/content/EditorLayoutSchematic.tsx` *(Create)*
  - `cms/admin/src/features/content/EditorLayoutSubgroups.tsx` *(Create)*
  - `cms/admin/src/features/content/ContentTypeSchemaSettings.tsx` *(Modify)*
  - `cms/admin/src/features/content/ContentTypeForm.tsx` *(Modify)*
  - `cms/admin/src/features/content/ContentTypeGeneralPanel.tsx` *(Modify)*
  - `cms/admin/src/features/content/ContentTypeColumnsEditor.tsx` *(Modify)*
  - `cms/admin/src/features/content/ContentTypeRetainedTrashPanel.tsx` *(Modify)*
  - `cms/admin/src/features/content/ContentTypeDeleteModal.tsx` *(Modify)*
  - `cms/admin/src/features/content/EditorLayoutConfigurator.tsx` *(Modify)*
  - `cms/admin/src/features/taxonomy/TaxonomyEditorPanel.tsx` *(Create)*
  - `cms/admin/src/features/taxonomy/TaxonomyDefinitionsPage.tsx` *(Modify)*
  - `cms/admin/src/features/taxonomy/TaxonomySettingsPanel.tsx` *(Modify)*
  - `cms/admin/src/features/taxonomy/taxonomyDefinitionsHelpers.ts` *(Modify)*
  - `cms/admin/src/features/options-pages/OptionsPagesListPage.tsx` *(Modify)*
- **Acceptance Criteria:**
  - Cả 4 màn hình `Content Models` dùng đồng nhất `<AdminPageHeader eyebrow={__("Content Models / ...")} />`, `<AdminEmptyState>`, `<AdminSubPanel>` / `<AdminSubPanel as="fieldset">`, và `<ModalDialog>` + `<ModalDialogHeader>`, đạt `0` lỗi strict Style A (`RAW_BUTTON_RE`, `DOUBLE_SHADOW_CARD_RE`, `FIELDSET_RE`).
  - `ContentTypeSchemaSettings.tsx` `< 600` LOC; tab Overview có `settingsNotice` khi lưu thành công, `Discard changes`, và `Reload` hỏi xác nhận khi dirty; các pill chọn CPT (`L966`) dùng `<AdminButton>` giữ nguyên `{label} ({key})`; `ContentTypeForm` & `ContentTypeGeneralPanel` dùng numeric text state cho `archive_per_page`/`menu_position` và dùng `<IconPickerControl>`, không còn hậu tố dev `(list_columns)`/`(draft_publish)`/`(immediate)`/`(public)`/`(has_archive)`/`(hierarchical)`/`(editor)`/`(featured_image)`/`(builder)`/`(excerpt)`/`(menu_order)`; `ContentTypeRetainedTrashPanel` dùng `formatSiteDateTime`, bảng `min-w-[640px]`, và `<AdminEmptyState>` giữ chuỗi `"No retained Trash entries"`.
  - `EditorLayoutConfigurator` hiển thị nhãn vùng qua `enumLabel`, `EditorLayoutSchematic` 2 cột, badge loại panel + link `Edit field group`, map `newSubgroupTitles` riêng theo panel, đổi tên/thứ tự subgroup + thông báo khi chuyển field từ subgroup khác, banner recovery `412`/`409` + `Reload latest layout` + `Ctrl/Cmd+S`.
  - `TaxonomyDefinitionsPage` loại bỏ tab 2 trùng lặp `Content type eligibility` và tỉa sạch dead eligibility state/effect/handler/helper (~200 LOC), thêm tìm kiếm/lọc, nút `Discard changes` + `Close`, đổi `"Term"` thành `"Manage terms"`; `ContentTypeTaxonomiesPanel` và `TaxonomySettingsPanel` cùng loại trừ nhất quán `pattern` và `section` (giữ checkbox label `{label} ({key})`); `TaxonomySettingsPanel` dùng `<AdminSubPanel as="fieldset">`.
  - `OptionsPagesListPage` thêm tìm kiếm + lọc parent menu + dịch nhãn enum + giữ `aria-labelledby="delete-options-page-title"` trên modal xóa.
  - Sau khi tạo mới CPT, Taxonomy, hoặc Options Page đều hiển thị nút/liên kết `"Attach field group"` điều hướng thẳng sang `#/content-structure/field-groups/new?param=...&value=...` (được `FieldGroupEditorPage` đọc qua `parseFieldGroupPrefillFromHash` sau khi `mayLeave()` thông qua).
- **Rollback:** `git revert` commit Slice S04.

### Slice S05: Localization Sync, Unit/Component Tests, `loc-baseline.json` Cleanup & Playwright E2E

- **Dependencies:** Slice S01, Slice S02, Slice S03, Slice S04.
- **File Ownership:**
  - `cms/scripts/loc-baseline.json` *(Modify)*
  - `cms/scripts/check-i18n-inventory.json` *(Modify)*
  - `cms/l10n/opendash.pot` *(Modify)*
  - `cms/l10n/vi.po` *(Modify)*
  - `cms/admin/scripts/test-field-engine.mjs` *(Modify)*
  - `cms/admin/src/features/field-groups/fieldGroupControls.test.mjs` *(Modify)*
  - `cms/scripts/acf_content_structure_e2e.py` *(Modify)*
  - `cms/scripts/field_controls_and_models_ux_e2e.py` *(Create)*
- **Acceptance Criteria:**
  - `ContentTypeSchemaSettings.tsx` được gỡ khỏi `cms/scripts/loc-baseline.json` sau khi xuống `< 600` LOC.
  - `node cms/scripts/check-i18n.mjs --strict` đạt `0` chuỗi thiếu dịch và `0` consumer sai dòng trong `check-i18n-inventory.json`.
  - `test-field-engine.mjs` và `fieldGroupControls.test.mjs` bổ sung test SSR/unit cho variant `'admin'` vs `'studio'`, `.od-field-control`, fix `fieldPathPrefix` cho `GroupControl`/`RepeaterControl`, `useAdminSaveShortcut`, `fieldGroupValidation`, `Duplicate` tại `idx + 1`, `EntryRefControl` `enumLabel`, `EditorLayoutSubgroups`, và `ContentTypeRetainedTrashPanel` `formatSiteDateTime`.
  - `acf_content_structure_e2e.py` cập nhật nhãn sạch không hậu tố dev (`L73-75`), sửa selector `options_page` dòng 257 sang `loc.get_by_label("Rule value").select_option("custom:brand_config")` khớp `<LocationChoicePicker>`, cập nhật `card2` tự mở sau `+ Add field` (`L264`), và giữ nguyên kiểm tra CPT pills (`L88, 99`), `TaxonomySettingsPanel` label (`L156`), `LocationRulesBuilder` domain buttons (`L168, 256`), `save-field-group-btn` (`L121, 174, 271`), và `dialog[aria-labelledby="delete-options-page-title"]` (`L309`); `entry_lifecycle_trash_e2e.py` tiếp tục khớp `"No retained Trash entries"` (`L302`); `field_controls_and_models_ux_e2e.py` kiểm chứng toàn bộ CUJ 1–4 trên Chrome Playwright ở cả `1440×900` và `390×844` (`scrollWidth <= innerWidth`).
- **Rollback:** `git revert` commit Slice S05.

---

### Verification Plan

#### 1. Tầng 0 (Giữa các Slice trung gian `S01`–`S04`)
```powershell
python cms/scripts/run-tests.py --check
npm --prefix cms/admin run typecheck
```

#### 2. Tầng 1 (Sau khi hoàn tất `S05` và sync `origin/main` 1 lần cuối Bước 5)
```powershell
python cms/scripts/check-tier1-fast.py
python cms/scripts/check_admin_style_a.py
python cms/scripts/check_admin_style_a.py --self-test
node cms/scripts/check-i18n.mjs --strict
npm --prefix cms/admin run typecheck
npm --prefix cms/admin run build
npm --prefix cms/admin run test:fields
npm --prefix cms/admin run test:nav
npm --prefix cms/admin run test:studio-components
npm --prefix cms/admin run test:studio-ux
node --test cms/admin/src/features/field-groups/fieldGroupControls.test.mjs
git diff --check
```

#### 3. Chrome Playwright E2E (Thực thi sau `cargo build --manifest-path cms/Cargo.toml --bin opendash`)
```powershell
python cms/scripts/acf_content_structure_e2e.py --binary cms/target/debug/opendash
python cms/scripts/studio_template_regions_e2e.py --binary cms/target/debug/opendash
python cms/scripts/entry_lifecycle_trash_e2e.py --binary cms/target/debug/opendash
python cms/scripts/field_controls_and_models_ux_e2e.py --binary cms/target/debug/opendash
```
*(Bao gồm kiểm tra responsive `1440×900` và `390×844` zero horizontal overflow, đối soát hành vi Style A trên Admin forms vs Studio sidebar, và `0` lỗi console/network).*

#### 4. Kiểm chứng Tầng 2 (`--release`)
- Vì đặc tả này có `0` thay đổi Rust (`cms/crates/`), giữ lịch chạy `--group all --release` theo đợt gom 3–5 tính năng của `AGENTS.md` (không thêm vào PR lẻ).
