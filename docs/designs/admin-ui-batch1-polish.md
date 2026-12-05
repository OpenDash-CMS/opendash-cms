# OpenDash Admin UI/UX & Design-System Polish — Batch 1 (`admin-ui-batch1-polish`)

**Status:** Approved
**Date:** 2026-12-05
**Author:** Nova / Elephant
**Approved By:** Owner (chat approval 2026-12-05)
**Approval Evidence:** Owner reviewed Batch 1 live & design-system audit (Dashboard + Shell, Posts/Pages Entry List & Quick Edit, Media Library) and approved "sửa đợt 1" in chat on 2026-12-05.
**Goldfish Review:** Skipped (isolated Admin UI/UX polish with 0 Rust changes and 0 SQL migrations, approved directly by Owner per AGENTS.md 7-step EGM)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này chuẩn hóa toàn bộ giao diện, hành vi tương tác và mức độ tuân thủ **Admin Design System Style A** (`AdminPrimitives.tsx`, `FormPrimitives.tsx`, `@theme` tokens trong `styles.css`, và Tailwind CSS v4 `@layer components`) cho **Đợt 1 (3 màn đầu tiên)** của OpenDash React Admin:
1. **Dashboard (`#/dashboard`) + Admin Shell** (`ActivityBellButton`, `AdminShell`, `AuthPanel`, `AdminPrimitives`)
2. **Posts / Pages / CPT Entry List & Quick Edit Modal** (`EntryListPage`, `QuickEditForm`)
3. **Media Library (`#/media`) & Details Drawer** (`MediaLibraryPage`, `MediaLibraryToolbar`, `MediaDetailsDrawer`, `MediaDetailsPanel`, `media-library.css`)

Phạm vi hoàn toàn ở tầng Admin frontend (`cms/admin/src/`), localization (`cms/l10n/`, `cms/scripts/check-i18n-inventory.json`) và tài liệu EGM (`docs/designs/`). Không thay đổi Rust, không thêm SQL migration, không thêm npm dependency.

---

## The Problem

Qua kiểm tra trực tiếp trên bản build sạch (`1440×900` và `390×844`) kết hợp đối chiếu mã nguồn:
1. **Shell & Dashboard (`B1-01`, `B1-02`, `B1-06`):**
   - `ActivityBellButton` dùng `absolute right-0 w-80` nên popover tràn khỏi mép trái ở mobile `390×844` (`x = -38.7px`).
   - `DashboardWidgets` luôn render `<div className="grid gap-3 sm:grid-cols-2">` kể cả khi `cpt_counts` rỗng (tạo khoảng trắng thừa) và thiếu nền/viền/nhãn chuẩn khi có CPT; `DashboardPage` chưa truyền `csrfToken` xuống `DashboardWidgetsSection`; nút Quick Actions tự viết `rounded-lg py-2` (`38px`) lệch chuẩn `AdminButton` (`h-9 rounded-md` `36px`); bộ lọc `DashboardActivityCard` dùng pill đen `bg-zinc-900 rounded-full` lệch Style A và thiếu keyboard navigation; `AdminShell`/`AuthPanel`/`ActivityBellButton` còn rải rác `bg-blue-50` và nút 403 `bg-zinc-900` thô.
2. **Entry List & Quick Edit (`B1-03`, `B1-07`):**
   - `QuickEditForm` đặt `Parent ID` và `Menu order` (không gắn CSS, cao `26px`, focus ring cam) đứng trước `Title` và `Slug` trong grid 4 cột gây cắt chữ; bọc viền lồng nhau bên trong `ModalDialog`; và render nút `Add taxonomy change` / `Remove` không styling (`20px` text trơn). `EntryListPage` còn render ghost `<tr data-testid="quick-edit-row-...">` trống sau modal.
   - `EntryListPage` dùng cùng primary `AdminButton` xanh cho tab lọc trạng thái và `+ Add new`, ghi tiêu đề cột `"Images"` thay vì `"Image"`, ghi `"Total: 1 items"` chưa chia số ít/nhiều, nút `Apply taxonomy` cao `32px` lệch `<select>` `36px`, nút `danger` bị disable vẫn giữ nền hồng nổi bật, và thanh bulk action bọc 3 hàng trên mobile khi `0 selected`.
3. **Media Library & Details Drawer (`B1-04`, `B1-05`, `B1-08`):**
   - 4 file Media tự viết nút/alert/badge/input rời rạc trong `media-library.css` với 48 dòng cuối nằm ngoài `@layer components`; `More actions` (`32px`) lệch chiều cao với `+ Upload files` (`36px`); các nút lọc `All`/`Images`/`Video` (`32px`) lệch `4px` với Search/Sort (`36px`); dropdown `More actions` lồng nút có viền trong khung có viền.
   - Khi có `0` tệp, thanh selection và phân trang vẫn hiển thị; `MediaDetailsDrawer` lỗi căn nút `Close` do `display: block` unlayered đè `display: flex`, lặp tiêu đề `"File details"` và `"Responsive variants"`, chèn notice vào giữa 2 nút `Save metadata` và `Copy URL`, và dùng 2 primary CTA (`Save metadata` + `Replace file`) trong khi nút xóa lại dùng secondary.

---

## Goals

- Sửa lỗi tràn popover `ActivityBellButton` trên mobile, bỏ CPT grid rỗng, nối `csrfToken` cho Plugin Widgets, đồng bộ Quick Actions/stat cards/filter tabs của Dashboard về chuẩn `AdminPrimitives` & `od-accent`.
- Chuyển tab trạng thái `EntryListPage` sang `AdminTabs`, giữ nguyên `data-testid` & hợp đồng E2E, thu gọn bulk bar trên mobile khi `0 selected`, gỡ ghost `<tr>`, và chuẩn hóa toàn bộ form/grid/buttons của `QuickEditForm` trong `ModalDialog`.
- Chuẩn hóa toàn bộ Media Library & Details Drawer về `AdminButton`, `AdminBadge`, `AdminAlert`, `AdminTabs`, đưa toàn bộ rule trong `media-library.css` vào `@layer components`, và đồng bộ `cms/l10n/{opendash.pot,vi.po}` + `cms/scripts/check-i18n-inventory.json`.

## Non-Goals

- Không sửa mã Rust (`cms/crates/`), SQLite schema/migrations, hoặc HTTP API contracts.
- Không thêm npm package mới vào `cms/admin/package.json`.
- Không chỉnh sửa các màn hình thuộc Đợt 2–7 hay Post/Page Single Editor (đã chốt ở PR #684).

---

## Detailed Implementation Plan

### Slice S01: Design Primitives, Admin Shell & Dashboard

- **Dependencies:** None (trực tiếp từ `origin/main`).
- **File Ownership:**
  - `cms/admin/src/components/AdminPrimitives.tsx`
  - `cms/admin/src/shell/ActivityBellButton.tsx`
  - `cms/admin/src/shell/AdminShell.tsx`
  - `cms/admin/src/shell/AuthPanel.tsx`
  - `cms/admin/src/App.tsx`
  - `cms/admin/src/features/dashboard/DashboardPage.tsx`
  - `cms/admin/src/features/dashboard/DashboardWidgets.tsx`
  - `cms/admin/src/features/dashboard/DashboardActivityCard.tsx`
- **Acceptance Criteria:**
  - `AdminButton variant="danger"` khi `disabled` hiển thị tông trung tính `zinc` thay vì nền hồng.
  - Popover của `ActivityBellButton` trên viewport `390×844` nằm gọn trong màn hình (`left >= 0`), nút chuông `rounded-md border-zinc-300`, dùng `bg-od-accent-soft` nhất quán trong Shell/Auth/Bell.
  - `AdminShell.tsx` giữ `<= 600` LOC, dùng `AdminButton` cho nút `Back to dashboard` trên màn 403, `App.tsx` truyền `csrfToken` tới `DashboardPage` -> `DashboardWidgetsSection`.
  - `DashboardWidgets` không render `.grid` trống khi `cpt_counts` rỗng, nút Quick Actions chuẩn `h-9 rounded-md`, `DashboardActivityCard` dùng `AdminTabs` với điều hướng bàn phím.
  - `npm --prefix cms/admin run typecheck` đạt.
- **Rollback:** `git revert` commit của Slice S01.

### Slice S02: Entry List & Quick Edit Modal

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/features/content/EntryListPage.tsx`
  - `cms/admin/src/features/content/QuickEditForm.tsx`
- **Acceptance Criteria:**
  - `EntryListPage.tsx` giữ `<= 1757` LOC và `QuickEditForm.tsx` giữ `<= 876` LOC theo `loc-baseline.json`.
  - `EntryListPage` dùng `AdminTabs` với `testId="entry-status-tab"` giữ nhãn đếm `(N)`, giữ cột `"Image"`, dùng `_n("Total: {{count}} item", "Total: {{count}} items", ...)`, nút `bulk-taxonomy-apply-btn` dùng `size="md"`, bulk bar gọn trên `<640px` khi `0 selected` nhưng luôn hiện trên desktop `>=640px`, và gỡ ghost `<tr data-testid="quick-edit-row-...">`.
  - `QuickEditForm` bỏ viền/nền lồng nhau trong `ModalDialog`, xếp lưới 2 cột (`Title`/`Slug` -> `Status`/`Date` -> `Parent ID`/`Menu order`), chuẩn hóa input `Parent ID`/`Menu order` bằng `inputClass` + focus `od-accent`, và thay nút taxonomy thô bằng `AdminButton`.
  - `npm --prefix cms/admin run typecheck` đạt.
- **Rollback:** `git revert` commit của Slice S02.

### Slice S03: Media Library, Details Drawer & i18n Sync

- **Dependencies:** Slice S02.
- **File Ownership:**
  - `cms/admin/src/features/media/media-library.css`
  - `cms/admin/src/features/media/MediaLibraryToolbar.tsx`
  - `cms/admin/src/features/media/MediaLibraryPage.tsx`
  - `cms/admin/src/features/media/MediaDetailsDrawer.tsx`
  - `cms/admin/src/features/media/MediaDetailsPanel.tsx`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
  - `cms/scripts/check-i18n-inventory.json`
- **Acceptance Criteria:**
  - Mọi rule trong `media-library.css` nằm gọn trong `@layer components`; loại bỏ các class nút/badge/alert trùng lặp với `AdminPrimitives`.
  - `MediaLibraryToolbar` gộp `AdminTabs` (`All`/`Images`/`Video`) cùng hàng với `More actions ▾` (`h-9`) và `+ Upload files` (`AdminButton` `h-9`), menu `More actions` hiển thị item phẳng không lồng viền, Search/Sort cùng `h-9`, ẩn thanh selection và phân trang khi `total === 0`, và dùng định dạng `Showing {{value1}}–{{value2}} / {{value3}}`.
  - `MediaDetailsDrawer` & `MediaDetailsPanel` có header 1 hàng (`File details` + `Close` bên phải), input `Title`/`Alt text` chuẩn Style A, `Save metadata` (`primary`) + `Copy URL` (`secondary`) trên cùng hàng với notice `AdminAlert` phía dưới, `Replace file` (`secondary`), `Delete media` (`danger`), và không lặp tiêu đề `"Responsive variants"`.
  - `node cms/scripts/check-i18n.mjs --strict` và `npm --prefix cms/admin run build` đạt `0` lỗi.
- **Rollback:** `git revert` commit của Slice S03.

### Verification Plan

- **Tier 0 (giữa các Slice):**
  ```powershell
  npm --prefix cms/admin run typecheck
  ```
- **Tier 1 (sau khi hoàn tất S03 trong worktree):**
  ```powershell
  python cms/scripts/check-standards.py
  python cms/scripts/check-standards.py --self-test
  python cms/scripts/check-plans.py
  python cms/scripts/check-plans.py --self-test
  python .agents/scripts/check-agent-artifacts.py
  cargo fmt --manifest-path cms/Cargo.toml --all --check
  npm --prefix cms/admin run typecheck
  npm --prefix cms/admin run build
  node cms/scripts/check-i18n.mjs --strict
  npm --prefix cms/admin run test:nav
  node --test cms/admin/scripts/test-media-selection.mjs
  npm --prefix cms/admin run test:fields
  npm --prefix cms/admin run test:media-preview
  npm --prefix cms/admin run test:studio-ux
  cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server --bin opendash
  python cms/scripts/run-tests.py --changed
  git diff --check
  ```
- **Live Browser Verification (`1440×900` & `390×844`):**
  - Chạy `opendash.exe` từ worktree trên cổng riêng với bản sao site trắng tạm, kiểm tra trực tiếp `#/dashboard` (kèm Mobile Bell popover), `#/posts` + `#/pages` + Quick Edit modal, và `#/media` (cả trạng thái trống lẫn sau khi tải 1 ảnh tạm để kiểm chứng populated grid + `MediaDetailsDrawer`), xác nhận `0` console errors, `0` lỗi API sau đăng nhập và `document.querySelectorAll('main').length === 1`.
