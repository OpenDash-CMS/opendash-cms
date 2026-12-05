# OpenDash Admin UI/UX & Design-System Polish — Batch 8 (`admin-ui-batch8-polish`)

**Status:** Implemented
**Date:** 2026-12-05
**Author:** Nova / Elephant
**Approved By:** Owner (chat approval 2026-12-05)
**Approval Evidence:** Owner reviewed Batch 8 live & Visual QA audit (Users, My profile, Plugins) and approved "sửa đợt 8" in chat on 2026-12-05 (commit locally on `feat/admin-ui-batch2-polish` without pushing/merging PR #693).
**Goldfish Review:** Skipped (isolated Admin UI/UX polish with 0 Rust changes and 0 SQL migrations, approved directly by Owner per AGENTS.md 7-step EGM)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này chuẩn hóa toàn bộ giao diện, hành vi đáp ứng (responsive) và mức độ tuân thủ **Admin Design System Style A** (`AdminPrimitives.tsx`, `@theme` tokens `--color-od-*`, Unified Page Header `System` + `text-2xl`, `AdminTabs wrap` chống cắt tab trên Mobile, `UploadFileButton` cho upload ZIP plugin, empty state nét đứt không vẽ `<thead>` rỗng, và `accent-od-accent` cho checkbox) cho **Đợt 8 — 3 màn hình nhóm System (`Users & Plugins`)**:
1. **Users (`#/users`, `#/users/new`)** (`UsersPanel`, `UserAccountModals`, `UserPasswordFields`, `ApiTokensPanel`, `OAuthAppsPanel`, `ApiAuditLogPanel`)
2. **My profile (`#/users/profile`)** (`UserProfilePanel`)
3. **Plugins (`#/plugins`, `#/plugins/install`)** (`PluginsPanel`, `InstalledPluginCard`, `PluginDeveloperConsole`, `PluginLogsTab`, cùng nâng cấp `ZipUploadField` trong `FormPrimitives` và `min-w-0` ở `AdminShell`)

Phạm vi hoàn toàn ở tầng Admin frontend (`cms/admin/src/`) và tài liệu EGM (`docs/designs/`). Không thay đổi Rust, không thêm SQL migration, không thêm npm dependency, không phát sinh thay đổi `.pot`/`.po`.

---

## The Problem

Qua kiểm tra trực tiếp trên bản build sạch tại `1440×900` và `390×844` kết hợp đối chiếu mã nguồn và Visual QA 13 ảnh chụp:
1. **Thiếu Unified Page Header chung nhóm System:** `Users`, `My profile` và `Plugins` đều thiếu eyebrow `System` (`text-od-accent`), `<h2>` chỉ ở `text-base` (`24px`), riêng `#/users/new` không có `<h2>` lẫn nút quay lại `#/users`.
2. **Users (`B8-01`, `B8-02`):**
   - `#/users` thiếu nút `+ Add user` (`#/users/new`) ở header; ô `Search accounts` kéo quá dài; `UsersPanel` mobile card bọc trắng lồng `.od-admin-card`.
   - `#/users/new` bọc `Add account` trong card trắng lồng thừa và đặt `<UserPasswordFields>` (3 ô dọc) vào cột giữa của lưới `sm:grid-cols-3`, gây mất cân đối nặng trên Desktop.
   - `Show passwords` dùng checkbox `13×13` không style; `UserAccountModals` mở rộng `48rem` cho form ngắn và thiếu nút đóng `×` + `loading`.
   - `ApiTokensPanel`, `OAuthAppsPanel`, `ApiAuditLogPanel` vẫn vẽ đầy đủ `<thead>` (`min-w-[520px]`) khi `0` bản ghi → cuộn ngang thừa trên Mobile `390×844`; nút `Create token` cỡ `sm` (`32px`) lệch `4px` với 3 input `h-9` (`36px`); `ApiTokensPanel` dùng `ghost` cho nút `Revoke`.
3. **My profile (`B8-03`):**
   - Toàn khối `<section>` bị giới hạn `max-w-xl` (`576px`) nên đường kẻ đáy của `AdminTabs` và huy hiệu role dừng lửng giữa `.od-admin-card` (`1148px`); metadata `Version` và `Created` tách 2 dòng rời; thiếu `AdminTabs wrap` và `loading`.
4. **Plugins (`B8-04`, `B8-05`):**
   - **[Blocker Mobile]** Thanh 5 tab `AdminTabs` trong `PluginsPanel` thiếu `wrap` (và `.od-admin-card` của `plugins` trong `AdminShell` thiếu `min-w-0`), làm cắt ngang chữ tab `Workspace` và hiện thanh cuộn ngang dưới tab bar trên `390×844`.
   - `#/plugins/install` dùng `ZipUploadField` với `<input type="file">` native thô (`Choose File | No file chosen`), lặp đôi tiêu đề `Install plugin` (`<h2>` + `<h3>`) và bó hẹp `max-w-2xl`.
   - Form tạo plugin, tab `Settings`/`Workspace`/`Developer Console`/`Logs` dùng select/input/textarea thiếu `h-9` / `bg-white` / `focus:border-od-accent`; `InstalledPluginCard` dùng `secondary` cho nút `Delete`; checkbox `purge_data` không có `accent-od-accent`.

---

## Goals

- Giữ nguyên 100% `data-testid` (`user-edit-dialog`, `user-reset-dialog`, `user-profile-panel`, `profile-tabs`, `plugins-tabs`, `new-plugin-btn`, `create-plugin-form`, `plugin-zip`, `plugin-settings-form`, `plugin-logs-tab`, `confirm-delete-plugin`, `plugin-delete-purge-data`), labels/placeholders E2E (`API Tokens`, `cursor-agent`, `Create token`, `Connected OAuth Apps`, `Cancel`, `Restore`), giữ `PluginsPanel.tsx <= 600` LOC & `AdminShell.tsx <= 591` LOC, và `0` thay đổi `.pot`/`.po`.
- Thống nhất `System` eyebrow + `text-2xl` header trên cả 3 màn, làm phẳng các card trắng lồng, loại bỏ mọi `<thead>` rỗng bằng empty state nét đứt, cân đối lưới `#/users/new`, mở rộng `AdminTabs` toàn khung trên `My profile`, bật `AdminTabs wrap` trên `Plugins` (hết cắt tab Mobile), và nâng cấp `ZipUploadField` sang `UploadFileButton`.

## Non-Goals

- Không sửa mã Rust (`cms/crates/`), SQLite schema/migrations, hoặc HTTP API contracts.
- Không thêm npm package mới hoặc thay đổi file dịch `.pot`/`.po`.
- Không sửa các màn hình Settings của Đợt 9 (`General`, `Reading`, `Permalinks`, `Multilingual`, `SMTP`) hoặc `PluginCodeEditor`.
- Không push nhánh hay gộp PR trong lượt này (tiếp tục tích lũy commit trên `feat/admin-ui-batch2-polish` theo yêu cầu Owner).

---

## Detailed Implementation Plan

### Slice S01: EGM Spec + `Users`, `Tokens`/`OAuth`, Modals & `My profile` (`B8-01`, `B8-02`, `B8-03`)

- **Dependencies:** Commit `3ca6a734` trên nhánh `feat/admin-ui-batch2-polish`.
- **File Ownership:**
  - `docs/designs/admin-ui-batch8-polish.md`
  - `docs/designs/SITEMAP.md`
  - `cms/admin/src/features/users/UserPasswordFields.tsx`
  - `cms/admin/src/features/users/UserAccountModals.tsx`
  - `cms/admin/src/features/users/UsersPanel.tsx`
  - `cms/admin/src/features/users/ApiTokensPanel.tsx`
  - `cms/admin/src/features/users/OAuthAppsPanel.tsx`
  - `cms/admin/src/features/users/ApiAuditLogPanel.tsx`
  - `cms/admin/src/features/users/UserProfilePanel.tsx`
- **Acceptance Criteria:**
  - `#/users` và `#/users/new` dùng `System` + `text-2xl` + điều hướng qua lại `Add user` / `All users`; form `#/users/new` phẳng `bg-zinc-50/50` với lưới 2 hàng cân đối; mọi checkbox `Show passwords` dùng `h-4 w-4 accent-od-accent`; modal thu gọn `32rem` kèm nút đóng `×` + `loading`.
  - `ApiTokensPanel`, `OAuthAppsPanel`, `ApiAuditLogPanel` ẩn `<thead>` khi `0` bản ghi bằng empty-state card nét đứt; nút `Create token` cao `h-9` (`size="md"`) bằng 3 ô nhập; nút `Revoke` thống nhất `danger`.
  - `UserProfilePanel` mở rộng Header & `<AdminTabs wrap />` toàn khung `.od-admin-card` trong khi giữ `max-w-xl` cho nội dung tab.
- **Rollback:** `git revert` commit Slice S01.

### Slice S02: `Plugins`, `ZipUploadField`, `Console` & `Logs` (`B8-04`, `B8-05`)

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/shell/AdminShell.tsx`
  - `cms/admin/src/components/FormPrimitives.tsx`
  - `cms/admin/src/features/plugins/PluginsPanel.tsx`
  - `cms/admin/src/features/plugins/InstalledPluginCard.tsx`
  - `cms/admin/src/features/plugins/PluginDeveloperConsole.tsx`
  - `cms/admin/src/features/plugins/PluginLogsTab.tsx`
- **Acceptance Criteria:**
  - `AdminShell` thêm `min-w-0` cho vùng `pluginsContent` (`<= 591` LOC); `PluginsPanel` (`<= 600` LOC) thêm Header `System` + `text-2xl`, bật `wrap` trên `<AdminTabs testId="plugins-tabs">` (hết cắt tab & thanh cuộn ngang Mobile `390×844`), bỏ tiêu đề `<h3>` lặp đôi và mở rộng khung `#/plugins/install`.
  - `ZipUploadField` dùng `UploadFileButton` (`Choose file`, `primary md`, giữ `id="plugin-zip"`); `InstalledPluginCard` đổi `Delete` sang `danger`; toàn bộ form/select/textarea/checkbox tab phụ chuẩn Style A + `loading`.
- **Rollback:** `git revert` commit Slice S02.

### Verification Plan

- **Tier 0 (giữa các Slice):** `npm --prefix cms/admin run typecheck` và `node cms/scripts/check-i18n.mjs --strict`.
- **Tier 1 (sau S02 trong worktree):** `check-standards.py` (+ `--self-test`), `check-plans.py` (+ `--self-test`), `check-agent-artifacts.py`, `cargo fmt --all --check`, Admin `typecheck`/`build`, `check-i18n.mjs --strict`, `fieldGroupControls.test.mjs`, `test:nav`, `test-media-selection.mjs`, `test:media-preview`, `test:studio-ux`, `test-admin-ops-ux.mjs`, `pluginWidgets.test.mjs`, `run-tests.py --changed`, `git diff --check`.
- **Live Browser & Visual QA (`1440×900` & `390×844`):** kiểm tra trực tiếp 3 màn hình Đợt 8 trên bản build mới (`0` lỗi console, `0` HTTP `>= 400`, `0` tràn ngang Mobile, hết `<thead>` rỗng ở Users, thanh tab Plugins không bị cắt/cuộn ngang trên Mobile `390×844`, `ZipUploadField` dùng `UploadFileButton`, không còn form `#/users/new` lệch cột, kèm Visual QA ảnh chụp).
