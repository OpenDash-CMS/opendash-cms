# OpenDash Admin UI/UX & Design-System Polish — Batch 4 (`admin-ui-batch4-polish`)

**Status:** Implemented
**Date:** 2026-12-05
**Author:** Nova / Elephant
**Approved By:** Owner (chat approval 2026-12-05)
**Approval Evidence:** Owner reviewed Batch 4 live & Visual QA audit (Installed Themes, Install Theme, Theme Code Editor) and approved "sửa đợt 4" in chat on 2026-12-05 (commit locally on `feat/admin-ui-batch2-polish` without pushing/merging PR #693).
**Goldfish Review:** Skipped (isolated Admin UI/UX polish with 0 Rust changes and 0 SQL migrations, approved directly by Owner per AGENTS.md 7-step EGM)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này chuẩn hóa toàn bộ giao diện, hành vi tương tác và mức độ tuân thủ **Admin Design System Style A** (`AdminPrimitives.tsx`, `@theme` tokens `--color-od-*`, chuẩn nút/input `h-8`/`h-9`, loại bỏ card lồng & control chưa style) cho **Đợt 4 — 3 màn hình nhóm `Themes`**:
1. **Installed Themes (`#/appearance/themes`)** (`ThemesPanel`, `ThemeRevisionActions`, `ThemeImportDryRunPreview`)
2. **Install Theme (`#/appearance/themes/install`)** (`ThemesPanel`, `UploadFileButton`)
3. **Theme Code Editor (`#/appearance/themes/editor`)** (`ThemeCodeEditorPage`, `ThemeFileTree`, `CodeEditorPane`)

Phạm vi hoàn toàn ở tầng Admin frontend (`cms/admin/src/`) và tài liệu EGM (`docs/designs/`). Không thay đổi Rust, không thêm SQL migration, không thêm npm dependency, không phát sinh thay đổi `.pot`/`.po`.

---

## The Problem

Qua kiểm tra trực tiếp trên bản build sạch tại `1440×900` và `390×844` kết hợp đối chiếu mã nguồn và Visual QA 11 ảnh chụp:
1. **Installed Themes (`B4-01`, `B4-02`):**
   - Lặp tiêu đề `"Themes"` 2 lần liền nhau (`<h3>Themes</h3>` ngay trên `<h4>Themes</h4>`); `<h2>` dùng `text-xl` thấp hơn chuẩn `text-2xl`.
   - Ảnh preview theme chỉ đặt `object-cover` khiến phần đầu trang bị cắt dọc trên Mobile `390×844`.
   - Card active dùng viền xanh lá `border-emerald-200 bg-emerald-50/30`; `Edit theme templates` & `Theme Functions` lồng card trắng trong `.od-admin-card`; `Delete` trong `ThemeRevisionActions` dùng `variant="secondary"`; các nút `<a>` (`Install theme`, `Edit Code`, `Open visual builder`) thiếu focus ring `od-accent`; radio/checkbox để trần mặc định trình duyệt; bảng `ThemeImportDryRunPreview` thiếu style header Style A.
2. **Install Theme (`B4-03`):**
   - Nút CTA chính (`Choose theme ZIP`) bị chìm với `variant="secondary" size="sm"` trong khi link `Installed themes` góc trên lại nổi bật hơn.
   - Khung upload nét đứt bị co hẹp `max-w-2xl` (~55% chiều rộng Desktop); checkbox `Activate after installation` chưa gắn styling; link `Installed themes` thiếu focus ring; `<h2>` dùng `text-xl`.
3. **Theme Code Editor (`B4-04`, `B4-05`, `B4-06`):**
   - Thiếu hoàn toàn eyebrow `Appearance / Themes`, tiêu đề `<h2>Theme code editor</h2>` chỉ `text-base` lọt vào thanh công cụ, badge `Active` dùng `<span>` thô thay vì `AdminBadge`, và theme `<select>` cao `34px` thiếu focus ring.
   - `<ul className="space-y-0.5">` trong `ThemeFileTree` và `CodeEditorPane` diagnostics thiếu `list-none pl-0` làm xuất hiện chấm tròn `•` trước mọi tệp/lỗi; `ThemeFileTree` (`620px`) lệch chiều cao với `CodeEditorPane` (`479px`) trên Desktop và cao >`400px` trên Mobile; modal `Create theme file` dùng input/select `34px` và preview mặc định `page-custom.html` không khớp placeholder `'landing'`.
   - `<textarea>` trong `CodeEditorPane` cho phép xuống dòng mềm làm **lệch số dòng** giữa gutter và mã thực khi gặp dòng dài trên Desktop/Mobile; status bar thiếu ký tự `·` phân cách rõ; khung editor thiếu `focus-within:border-od-accent`.

---

## Goals

- Giữ nguyên 100% `data-testid`, nhãn ngữ nghĩa i18n (`0` chuỗi mới), ràng buộc `<= 600` LOC (`ThemesPanel.tsx` giữ `<= 600` LOC) và hợp đồng E2E (`live_editable_themes_e2e.py`, `cms_i18n_theme_editor_checks.py`).
- **Installed Themes & Install Theme:** `<h2>` `text-2xl`, bỏ lặp `<h4>Themes</h4>`, ảnh preview `object-top`, card active dùng viền `od-accent/40`, phẳng hóa banner & `Theme Functions`, `Delete` dùng `variant="danger"`, gắn `accent-od-accent` cho radio/checkbox, mở rộng khung `Install theme from ZIP` và nâng `Choose theme ZIP` lên `variant="primary" size="md"` qua prop tùy chọn trên `UploadFileButton`.
- **Theme Code Editor:** Bổ sung eyebrow `Appearance / Themes` + `h2` `text-2xl`, `AdminBadge`, `<select>`/`<input>` chuẩn `h-9` (`Filter files…` `h-8`), thêm `list-none pl-0` bỏ chấm `•`, cân bằng chiều cao 2 cột Desktop (`lg:h-[34rem]`), thêm `wrap="off"` + `whitespace-pre overflow-x-auto` đồng bộ 1:1 số dòng trên `CodeEditorPane`, đồng bộ preview `landing`.

## Non-Goals

- Không sửa mã Rust (`cms/crates/`), SQLite schema/migrations, hoặc HTTP API contracts.
- Không thêm npm package mới hoặc sinh thêm chuỗi `.pot`/`.po`.
- Không chỉnh sửa `AdminShell` toast positioning hoặc màn hình ngoài nhóm `Themes`.
- Không push nhánh hay gộp PR trong lượt này (tiếp tục tích lũy commit trên `feat/admin-ui-batch2-polish` theo yêu cầu Owner).

---

## Detailed Implementation Plan

### Slice S01: Installed Themes, Install Theme & UploadFileButton (`B4-01`, `B4-02`, `B4-03`)

- **Dependencies:** Commit `4b84c123` trên nhánh `feat/admin-ui-batch2-polish`.
- **File Ownership:**
  - `cms/admin/src/components/UploadFileButton.tsx`
  - `cms/admin/src/features/themes/ThemesPanel.tsx`
  - `cms/admin/src/features/themes/ThemeRevisionActions.tsx`
  - `cms/admin/src/features/themes/ThemeImportDryRunPreview.tsx`
- **Acceptance Criteria:**
  - `ThemesPanel.tsx` giữ `<= 600` LOC; `<h2>` chuẩn `text-2xl`; không lặp `<h4>Themes</h4>`; ảnh preview có `object-top`; radio & checkboxes dùng `accent-od-accent`; `Choose theme ZIP` dùng `variant="primary" size="md"`; `Delete` dùng `variant="danger"`; link `<a>` có `focus-visible:outline-od-accent`.
- **Rollback:** `git revert` commit Slice S01.

### Slice S02: Theme Code Editor, File Tree & Code Editor Pane (`B4-04`, `B4-05`, `B4-06`)

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/features/theme-editor/ThemeCodeEditorPage.tsx`
  - `cms/admin/src/features/theme-editor/ThemeFileTree.tsx`
  - `cms/admin/src/features/theme-editor/CodeEditorPane.tsx`
- **Acceptance Criteria:**
  - Header có eyebrow `Appearance / Themes` + `h2` `text-2xl`; `Active` dùng `AdminBadge`; `ThemeFileTree` & diagnostics `<ul>` có `list-none pl-0` (`0` chấm đen); `<textarea>` có `wrap="off"` + `whitespace-pre` đồng bộ 100% số dòng trên Mobile `390×844` và Desktop; hai cột cân chiều cao trên Desktop; modal `New file` khớp placeholder `landing`.
- **Rollback:** `git revert` commit Slice S02.

### Verification Plan

- **Tier 0 (giữa các Slice):** `npm --prefix cms/admin run typecheck`.
- **Tier 1 (sau S02 trong worktree):** `check-standards.py` (+ `--self-test`), `check-plans.py` (+ `--self-test`), `check-agent-artifacts.py`, `cargo fmt --all --check`, Admin `typecheck`/`build`, `check-i18n.mjs --strict`, `fieldGroupControls.test.mjs`, `test:nav`, `test-media-selection.mjs`, `test:media-preview`, `test:studio-ux`, `run-tests.py --changed`, `git diff --check`, và rebuild `opendash.exe` trong worktree.
- **Live Browser & Visual QA (`1440×900` & `390×844`):** kiểm tra trực tiếp 3 màn hình nhóm `Themes` trên bản build mới (`0` lỗi console, `0` HTTP `>= 400`, `0` overflow, `0` chấm tròn `ThemeFileTree`, đồng bộ số dòng `CodeEditorPane`, `Choose theme ZIP` `primary md`, kèm Visual QA ảnh chụp).
