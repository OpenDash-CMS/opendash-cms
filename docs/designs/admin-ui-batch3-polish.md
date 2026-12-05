# OpenDash Admin UI/UX & Design-System Polish — Batch 3 (`admin-ui-batch3-polish`)

**Status:** Implemented
**Date:** 2026-12-05
**Author:** Nova / Elephant
**Approved By:** Owner (chat directive 2026-12-05)
**Approval Evidence:** Owner instructed "mình muốn fix nhiều đợt rồi mới tạo pr cuối cùng rồi merge. bạn hãy triển khai tiếp đợt 3 mà chỉ commit chứ chưa vội merge pr" on 2026-12-05.
**Goldfish Review:** Skipped (isolated Admin UI/UX polish with 0 Rust changes and 0 SQL migrations, approved directly by Owner per AGENTS.md 7-step EGM)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này chuẩn hóa toàn bộ giao diện, hành vi tương tác và mức độ tuân thủ **Admin Design System Style A** (`AdminPrimitives.tsx`, `@theme` tokens `--color-od-*` trong `styles.css`, nút/input `h-8`/`h-9`, loại bỏ card lồng & `<legend>` cắt ngang đường viền) cho **Đợt 3 — 3 màn hình còn lại trong nhóm `Content Models`**:
1. **Taxonomies Definitions (`#/content-structure/taxonomies`)** (`TaxonomyDefinitionsPage`, `TaxonomySettingsPanel`, `taxonomyDefinitionsHelpers`)
2. **Field Groups (`#/content-structure/field-groups`, `#/content-structure/field-groups/new`, `#/content-structure/field-groups/<id>`)** (`FieldGroupsWorkspace`, `FieldGroupsListPage`, `FieldGroupEditorPage`, `FieldSpecEditorCard`, `FieldAdvancedSettings`, `FieldChoicesEditor`, `FieldConditionalLogicEditor`, `LocationRulesBuilder`, `LocationValuePicker`)
3. **Options Pages (`#/content-structure/options-pages`, `#/options/<key>`) + shared `IconPickerControl`** (`OptionsPagesListPage`, `OptionsPageFormCard`, `CustomOptionsPageView`, `VisualControls`)

Phạm vi hoàn toàn ở tầng Admin frontend (`cms/admin/src/`) và tài liệu EGM (`docs/designs/`). Không thay đổi Rust, không thêm SQL migration, không thêm npm dependency, không phát sinh thay đổi `.pot`/`.po`.

---

## The Problem

Qua kiểm tra trực tiếp trên bản build worktree tại `1440×900` và `390×844` kết hợp đối chiếu mã nguồn và Visual QA:
1. **Taxonomies Definitions (`B3-01`, `B3-02`):**
   - Header dùng `text-sky-700`, `text-slate-600`, và nút `Reload` bằng `<button className={buttonClass}>` thô thay vì `AdminButton`.
   - Khi chưa chọn taxonomy để sửa vẫn chia sẵn grid 2 cột bỏ trống ~70% vùng phải; thẻ danh sách trên Mobile `390px` bóp chữ khi nút `Configuration`/`Term` đứng ngang hàng. `Edit ...` lồng card trắng trong `.od-admin-card`, còn tab `Content type eligibility` bọc thêm khung `max-w-2xl rounded-xl border bg-white`.
   - `<fieldset>` `Editor & picker behavior` và `Attach to content types` trong `TaxonomySettingsPanel` có `<legend>` cắt ngang đường viền; 7 checkbox dùng `accent-sky-600`; checkbox eligibility để trần kích thước mặc định trình duyệt; `AdminTabs` thiếu `wrap`.
2. **Field Groups (`B3-03`, `B3-04`, `B3-05`):**
   - Trang danh sách render sẵn `<table className="min-w-[700px]">` ngay cả khi danh sách rỗng hoặc đang tải (lòi 4 tiêu đề cột trên trạng thái tải mobile); nút lọc dùng `h-8` thấp hơn `+ Add field group` (`h-9`).
   - `LocationRulesBuilder` dùng nền đen `bg-zinc-900 text-white` cho nút target đang chọn, lồng card trắng 3 lớp cùng `<fieldset>/<legend>` cắt viền; đặt `Search rule targets` xếp chồng lên dropdown làm hàng rule bị cao và lệch với `+ AND`.
   - `FieldGroupEditorPage` & `FieldSpecEditorCard` dùng `<fieldset>/<legend>` cắt viền ở `Group presentation settings`, lồng 3 tầng card trắng, các nút `↑`/`↓`/`Duplicate`/`Delete`/tab dùng `h-7` thấp hơn chuẩn `h-8`, badge `bg-sky-50 text-sky-800`, checkbox không class, `FieldAdvancedSettings` để trống cột 3 ở cặp `Prefix`/`Suffix`, và các nút thêm/xóa thô không `AdminButton` / `rounded-md`.
3. **Options Pages & `IconPickerControl` (`B3-06`, `B3-07`, `B3-08`):**
   - Trong `OptionsPageFormCard`, cột 3 thành phần (`sm:grid-cols-3`) ép `Menu icon` còn `179.11px` trên Desktop (`1440×900`), làm nút `Clear` tràn `+16.13px` qua mép phải khung viền; khi mở `Choose icon`, tên `"settings"` bị cắt còn `"s."` và bảng 48 icon bị bóp hẹp theo chiều ngang 1/3 card.
   - `OptionsPagesListPage` giữ grid 2 cột bỏ trống bên phải khi chưa mở form; highlight card dùng `border-sky-500 bg-sky-50/40`; eyebrow dùng `text-sky-700`; `CustomOptionsPageView` dùng `max-w-4xl` lệch chuẩn toàn rộng của các trang trong `.od-admin-card` và lồng card trắng.
   - `VisualControls.tsx` (`IconPickerControl`) dùng `outline-sky-600`, `bg-sky-600` và thiếu `flex-wrap`.

---

## Goals

- Giữ nguyên 100% `data-testid`, nhãn tiếng Anh/i18n gốc, ràng buộc `<= 600` LOC trên mọi file Admin sửa đổi và hợp đồng Playwright E2E / Unit test (`fieldGroupControls.test.mjs`, `acf_content_structure_e2e.py`).
- **Taxonomies Definitions:** Eyebrow `text-od-accent`, `Reload` + `Save` dùng `AdminButton` có `loading`, `AdminTabs wrap`, card danh sách xếp dọc gọn, ẩn cột phải khi chưa chọn, phẳng hóa card lồng ở Form & Eligibility, thay `<legend>` cắt viền bằng `sr-only` + tiêu đề Style A, chuẩn hóa checkbox `accent-od-accent`.
- **Field Groups:** Chỉ render bảng khi có bản ghi; đồng bộ filter `h-9` + focus ring; thay `bg-zinc-900` bằng `bg-od-accent`; phẳng hóa card 3 lớp; thay `<legend>` cắt viền ở `LocationRulesBuilder` & `Group presentation settings` bằng `sr-only` (giữ nguyên `<fieldset disabled>` ở `FieldChoicesEditor` theo test); nâng controls/tabs `FieldSpecEditorCard` lên `h-8 rounded-md` + `accent-od-accent`; xếp `Search rule targets` + `Rule value` gọn 2 cột trên Desktop.
- **Options Pages & `IconPickerControl`:** Đưa `IconPickerControl` thành hàng full-width riêng dưới `Minimum edit role` / `Menu position` (chấm dứt tràn `+16.13px` và cắt chữ `"s."`); đồng bộ `od-accent` trên eyebrow, active card, `VisualControls`; phẳng hóa card lồng & chỉ chia 2 cột khi mở form; chuẩn hóa `CustomOptionsPageView`.

## Non-Goals

- Không sửa mã Rust (`cms/crates/`), SQLite schema/migrations, hoặc HTTP API contracts.
- Không thêm npm package mới hoặc sinh thêm chuỗi `.pot`/`.po`.
- Không đẩy nhánh lên remote hay gộp PR trong lượt này (tích lũy commit trên nhánh `feat/admin-ui-batch2-polish` theo yêu cầu Owner).

---

## Detailed Implementation Plan

### Slice S01: Taxonomies Definitions (`B3-01`, `B3-02`)

- **Dependencies:** Commit `de58cb63` trên nhánh `feat/admin-ui-batch2-polish`.
- **File Ownership:**
  - `cms/admin/src/features/taxonomy/TaxonomyDefinitionsPage.tsx`
  - `cms/admin/src/features/taxonomy/TaxonomySettingsPanel.tsx`
  - `cms/admin/src/features/taxonomy/taxonomyDefinitionsHelpers.ts`
- **Acceptance Criteria:**
  - `0` tràn ngang ở `1440×900` & `390×844`, eyebrow `text-od-accent`, `Reload` & `Save` dùng `AdminButton`, `AdminTabs` bật `wrap`, thẻ danh sách xếp dọc đều, không còn `<legend>` cắt viền hay `accent-sky-600`, toàn bộ checkbox dùng `accent-od-accent`, giữ `<= 600` LOC.
- **Rollback:** `git revert` commit Slice S01.

### Slice S02: Field Groups, Field Builder & Location Rules (`B3-03`, `B3-04`, `B3-05`)

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/features/field-groups/FieldGroupsWorkspace.tsx`
  - `cms/admin/src/features/field-groups/FieldGroupsListPage.tsx`
  - `cms/admin/src/features/field-groups/FieldGroupEditorPage.tsx`
  - `cms/admin/src/features/field-groups/FieldSpecEditorCard.tsx`
  - `cms/admin/src/features/field-groups/FieldAdvancedSettings.tsx`
  - `cms/admin/src/features/field-groups/FieldChoicesEditor.tsx`
  - `cms/admin/src/features/field-groups/FieldConditionalLogicEditor.tsx`
  - `cms/admin/src/features/field-groups/LocationRulesBuilder.tsx`
  - `cms/admin/src/features/field-groups/LocationValuePicker.tsx`
- **Acceptance Criteria:**
  - `0` `bg-zinc-900`, `0` `<legend>` cắt viền ở `LocationRulesBuilder` & `FieldGroupEditorPage` (giữ `FieldChoicesEditor` pass `fieldGroupControls.test.mjs`), bảng danh sách không render khi rỗng/đang tải, filter `h-9`, nút/tab card `h-8 rounded-md`, toàn bộ checkbox dùng `accent-od-accent`, mọi file `<= 600` LOC.
- **Rollback:** `git revert` commit Slice S02.

### Slice S03: Options Pages, Custom Options View & IconPickerControl (`B3-06`, `B3-07`, `B3-08`)

- **Dependencies:** Slice S02.
- **File Ownership:**
  - `cms/admin/src/features/options-pages/OptionsPagesListPage.tsx`
  - `cms/admin/src/features/options-pages/OptionsPageFormCard.tsx`
  - `cms/admin/src/features/options-pages/CustomOptionsPageView.tsx`
  - `cms/admin/src/fields/controls/VisualControls.tsx`
- **Acceptance Criteria:**
  - `Menu icon` nằm hàng full-width riêng, nút `Clear` nằm gọn trong viền (`<= 0px` overflow) và `"settings"` không bị cắt chữ trên Desktop `1440×900`; grid 48 icon thoáng (6 cột mobile / 8 cột desktop), dùng `od-accent`; không chia cột phải rỗng khi đóng form; không còn `text-sky-700`/`border-sky-500`/`bg-sky-600`.
- **Rollback:** `git revert` commit Slice S03.

### Verification Plan

- **Tier 0 (giữa các Slice):** `npm --prefix cms/admin run typecheck`.
- **Tier 1 (sau S03 trong worktree):** `check-standards.py` (+ `--self-test`), `check-plans.py` (+ `--self-test`), `check-agent-artifacts.py`, `cargo fmt --all --check`, Admin `typecheck`/`build`, `check-i18n.mjs --strict`, `fieldGroupControls.test.mjs`, `test:nav`, `test-media-selection.mjs`, `test:media-preview`, `test:studio-ux`, `run-tests.py --changed`, `git diff --check`, và rebuild `opendash.exe` trong worktree.
- **Live Browser & Visual QA (`1440×900` & `390×844`):** kiểm tra trực tiếp cả 3 màn hình trên bản build mới (`0` lỗi console, `0` HTTP `>= 400`, `0` overflow, đo đạc `Menu icon` hết tràn & `<legend>` hết cắt viền, kèm Visual QA ảnh chụp).
