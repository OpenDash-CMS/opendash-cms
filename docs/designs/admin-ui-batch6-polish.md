# OpenDash Admin UI/UX & Design-System Polish — Batch 6 (`admin-ui-batch6-polish`)

**Status:** Implemented
**Date:** 2026-12-05
**Author:** Nova / Elephant
**Approved By:** Owner (chat approval 2026-12-05)
**Approval Evidence:** Owner reviewed Batch 6 live & Visual QA audit (Redirects & 404, Activity History, Backup & Restore) and approved "sửa đợt 6" in chat on 2026-12-05 (commit locally on `feat/admin-ui-batch2-polish` without pushing/merging PR #693).
**Goldfish Review:** Skipped (isolated Admin UI/UX polish with 0 Rust changes and 0 SQL migrations, approved directly by Owner per AGENTS.md 7-step EGM)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này chuẩn hóa toàn bộ giao diện, hành vi đáp ứng (responsive) và mức độ tuân thủ **Admin Design System Style A** (`AdminPrimitives.tsx`, `@theme` tokens `--color-od-*`, bảng màu `zinc-*`, bỏ lồng card/modal đôi, bỏ viền `<fieldset>` mặc định của trình duyệt và sửa tràn ngang Mobile) cho **Đợt 6 — 3 màn hình nhóm Utilities**:
1. **Redirects & 404 (`#/tools/redirects`, `#/tools/404-log`)** (`RedirectsToolsPanel`, `ManualRedirectsPanel`, `RedirectFormModal`, `CsvImportModal`, `NotFoundLogPanel`, cùng mở rộng `ModalDialog` hỗ trợ `maxWidthClass`)
2. **Activity History (`#/tools/activity`)** (`ActivityHistoryPage`)
3. **Backup & Restore (`#/tools/backup`)** (`BackupToolsPanel`, `BackupsPanel`, `RestorePanel`)

Phạm vi hoàn toàn ở tầng Admin frontend (`cms/admin/src/`) và tài liệu EGM (`docs/designs/`). Không thay đổi Rust, không thêm SQL migration, không thêm npm dependency, không phát sinh thay đổi `.pot`/`.po`.

---

## The Problem

Qua kiểm tra trực tiếp trên bản build sạch tại `1440×900` và `390×844` kết hợp đối chiếu mã nguồn và Visual QA 12 ảnh chụp:
1. **Redirects & 404 (`B6-01`, `B6-02`, `B6-03`):**
   - `RedirectFormModal` và `CsvImportModal` tự bọc thêm một khung card trắng có viền/padding/đổ bóng bên trong `ModalDialog` (vốn đã là `<dialog>` trắng viền `rounded-xl p-5 shadow-xl` rộng `48rem`), tạo viền đôi và khiến modal **Add Manual Redirect** (`max-w-lg`) lệch trái, bỏ trống ~`256px` bên phải; đồng thời lặp 2 nút `Cancel` ở cả header và footer.
   - `CsvImportModal` dùng `<input type="file">` thô (`30px`) thay vì `UploadFileButton`, lệch chiều cao với `<select>` cạnh bên.
   - `RedirectsToolsPanel` thiếu eyebrow `Utilities` (`text-od-accent`), `<h2>` dùng `text-lg` thay vì `text-2xl`, `AdminTabs` thiếu `wrap`.
   - `ManualRedirectsPanel` và `NotFoundLogPanel` dùng input/select `34px` thiếu focus ring `od-accent`, ô tìm kiếm `w-64` trên Mobile, checkbox chọn 404 để trần `13×13`, và vẫn vẽ đầy đủ `<thead>` 7 cột khi `0` dòng khiến tiêu đề cột bẻ 2–3 dòng và cuộn ngang trên Mobile `390×844`.
2. **Activity History (`B6-04`):**
   - Thiếu eyebrow `Utilities` (`text-od-accent`), `<h2>` chỉ `text-base` (`24px`), bộ lọc dùng `rounded-lg border-zinc-200 focus:border-zinc-900` và `w-64` cố định trên Mobile, vẫn vẽ `<thead>` khi rỗng, link `Target` hover bằng `zinc-900`.
3. **Backup & Restore (`B6-05`, `B6-06`):**
   - **[Blocker Mobile]** Trên tab `Restore & safe mode` ở `390×844`, đường dẫn `Site root:` không có `break-all` nên đâm xuyên khỏi hộp trạng thái `Normal operation` và `.od-admin-card`, gây thanh cuộn ngang toàn trang.
   - `<fieldset>` nhóm nguồn `Server backup` / `Upload file` hiển thị khung viền đen mặc định của trình duyệt (do `@layer base` không dùng Preflight reset `<fieldset>`), kết hợp 2 `<input type="radio">` không style `13×13`.
   - `BackupToolsPanel` thiếu Page Header chung (`Utilities` + `<h2>` `Backup & restore`) và `AdminTabs wrap`; `BackupsPanel` dùng `<h2>` trong khi `RestorePanel` dùng `<h3>`; `RestorePanel` lồng card trắng thừa bên trong `.od-admin-card` và đặt `Decryption passphrase` vào lưới `sm:grid-cols-2` ngay cả khi ẩn ô Upload (`Server backup`).

---

## Goals

- Giữ nguyên 100% `data-testid` (`redirects-tools-panel`, `redirect-form-modal`, `csv-import-modal`, `csv-file-input`, `not-found-export-csv`, `backup-tools-panel`, `restore-server-artifact`, `confirm-delete-backup-dialog`, `restore-job-result`, `#activity-history-heading`), nhãn form (`Decryption passphrase`, `Restore backup`, `Restore & safe mode`), ràng buộc `<= 600` LOC, và không phát sinh chuỗi i18n mới (`0` `.pot`/`.po`).
- Dọn sạch modal lồng khung đôi (`ModalDialog` hỗ trợ `maxWidthClass`), chuyển CSV upload sang `UploadFileButton`, chuẩn hóa toàn bộ bảng rỗng sang empty-state card và thêm `min-w-[640px]`/`[760px]` cho bảng có dữ liệu.
- Chấm dứt hoàn toàn tràn ngang Mobile trên `Restore & safe mode`, bỏ viền đen `<fieldset>` bằng `border-0 p-0 m-0` + thẻ radio `accent-od-accent`, thống nhất cấu trúc `Utilities` eyebrow + `<h2>` `text-2xl` -> `<h3>` `text-base` và làm phẳng card lồng thừa.

## Non-Goals

- Không sửa mã Rust (`cms/crates/`), SQLite schema/migrations, hoặc HTTP API contracts.
- Không thêm npm package mới hoặc thay đổi file dịch `.pot`/`.po`.
- Không sửa các màn hình Utilities còn lại của Đợt 7 (`Search Index`, `Media Reconciliation`, `System Health`), `Users`, hoặc `Settings`.
- Không push nhánh hay gộp PR trong lượt này (tiếp tục tích lũy commit trên `feat/admin-ui-batch2-polish` theo yêu cầu Owner).

---

## Detailed Implementation Plan

### Slice S01: EGM Spec + `ModalDialog` + `Redirects & 404` (`B6-01`, `B6-02`, `B6-03`)

- **Dependencies:** Commit `9f11113e` trên nhánh `feat/admin-ui-batch2-polish`.
- **File Ownership:**
  - `docs/designs/admin-ui-batch6-polish.md`
  - `docs/designs/SITEMAP.md`
  - `cms/admin/src/components/ModalDialog.tsx`
  - `cms/admin/src/features/operations/RedirectFormModal.tsx`
  - `cms/admin/src/features/operations/CsvImportModal.tsx`
  - `cms/admin/src/features/operations/RedirectsToolsPanel.tsx`
  - `cms/admin/src/features/operations/ManualRedirectsPanel.tsx`
  - `cms/admin/src/features/operations/NotFoundLogPanel.tsx`
- **Acceptance Criteria:**
  - `ModalDialog` nhận `maxWidthClass` mặc định `w-[min(48rem,calc(100vw-2rem))]`; `RedirectFormModal` dùng `w-[min(32rem,calc(100vw-2rem))]` và bỏ khung trắng lồng đôi + nút `Cancel` lặp ở header.
  - `CsvImportModal` bỏ khung trắng lồng đôi, dùng `UploadFileButton` (`h=36px`) thẳng hàng với `<select id="csv-conflict-policy">` (`h-9`).
  - `RedirectsToolsPanel` có `Utilities` eyebrow + `<h2>` `text-2xl` + `<AdminTabs wrap />`; bảng `ManualRedirectsPanel` và `NotFoundLogPanel` ẩn `<thead>` khi `0` dòng và dùng `min-w-[760px]` khi có dữ liệu; checkbox 404 & modal dùng `accent-od-accent`.
  - Mọi file `.tsx` sửa đều `<= 600` LOC.
- **Rollback:** `git revert` commit Slice S01.

### Slice S02: `Activity History` + `Backup & Restore` (`B6-04`, `B6-05`, `B6-06`)

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/features/operations/ActivityHistoryPage.tsx`
  - `cms/admin/src/features/operations/BackupToolsPanel.tsx`
  - `cms/admin/src/features/operations/BackupsPanel.tsx`
  - `cms/admin/src/features/operations/RestorePanel.tsx`
- **Acceptance Criteria:**
  - `ActivityHistoryPage` có `Utilities` eyebrow + `#activity-history-heading` `text-2xl`, filter `h-9 rounded-md border-zinc-300 focus:border-od-accent` (`w-full sm:w-64`), empty state khi `0` dòng và link hover `od-accent`.
  - `BackupToolsPanel` có header chung `Utilities` + `<h2>` `Backup & restore` và `<AdminTabs wrap />`; `BackupsPanel` đổi tiêu đề phụ sang `<h3>` kèm `loading` prop và bảng `min-w-[640px]`.
  - `RestorePanel` thêm `break-all` cho `Site root` (`0` tràn ngang Mobile `390×844`), gỡ viền đen `<fieldset>` (`border-0 p-0 m-0`), dựng radio card `accent-od-accent`, phẳng hóa card form (`bg-zinc-50/50`), giữ passphrase full-width ở chế độ `Server backup`, và nâng `UploadFileButton` lên `size="md"`.
- **Rollback:** `git revert` commit Slice S02.

### Verification Plan

- **Tier 0 (giữa các Slice):** `npm --prefix cms/admin run typecheck`.
- **Tier 1 (sau S02 trong worktree):** `check-standards.py` (+ `--self-test`), `check-plans.py` (+ `--self-test`), `check-agent-artifacts.py`, `cargo fmt --all --check`, Admin `typecheck`/`build`, `check-i18n.mjs --strict`, `fieldGroupControls.test.mjs`, `test:nav`, `test-media-selection.mjs`, `test:media-preview`, `test:studio-ux`, `run-tests.py --changed`, `git diff --check`.
- **Live Browser & Visual QA (`1440×900` & `390×844`):** kiểm tra trực tiếp 3 màn hình Đợt 6 trên bản build mới (`0` lỗi console, `0` HTTP `>= 400`, `0` tràn ngang Mobile kể cả `Site root` Windows dài ở `Restore & safe mode`, modal đơn không lồng đôi, không viền đen `<fieldset>`, kiểm chứng `UploadFileButton` ở cả CSV Import và Restore Upload, kèm Visual QA ảnh chụp).
