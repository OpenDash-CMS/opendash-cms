# OpenDash Admin UI/UX & Design-System Polish — Batch 9 (`admin-ui-batch9-polish`)

**Status:** Implemented
**Date:** 2026-12-05
**Author:** Nova / Elephant
**Approved By:** Owner (chat approval 2026-12-05)
**Approval Evidence:** Owner reviewed Batch 9 live & Visual QA audit (General, Homepage & reading, Permalinks) and approved "sửa đợt 9" in chat on 2026-12-05 (commit locally on `feat/admin-ui-batch2-polish` without pushing/merging PR #693).
**Goldfish Review:** Skipped (isolated Admin UI/UX polish with 0 Rust changes and 0 SQL migrations, approved directly by Owner per AGENTS.md 7-step EGM)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này chuẩn hóa toàn bộ giao diện, hành vi đáp ứng (responsive) và mức độ tuân thủ **Admin Design System Style A** (`AdminPrimitives.tsx`, `@theme` tokens `--color-od-*`, Unified Page Header `Settings` + `text-2xl`, `AdminTabs wrap` chống cắt tab trên Mobile, loại bỏ `text-slate-*`, xóa viền hộp đen `<fieldset>` + radio thô trong Permalinks, và đồng bộ hộp Preview) cho **Đợt 9 — 3 màn hình đầu nhóm Settings**:
1. **General (`#/settings/general`)** (`GeneralSettingsPanel`, `GeneralDateTimeFields`, `GeneralSecurityPolicyFields`)
2. **Homepage & reading (`#/settings/reading`)** (`ReadingSettingsPanel`)
3. **Permalinks (`#/settings/permalinks`)** (`PermalinkSettingsPage`, `PermalinkBaseChoice`, `PermalinkDraftPreview`)

Phạm vi hoàn toàn ở tầng Admin frontend (`cms/admin/src/`) và tài liệu EGM (`docs/designs/`). Không thay đổi Rust, không thêm SQL migration, không thêm npm dependency, không phát sinh thay đổi `.pot`/`.po`.

---

## The Problem

Qua kiểm tra trực tiếp trên bản build sạch tại `1440×900` và `390×844` kết hợp đối chiếu mã nguồn và Visual QA 9 ảnh chụp:
1. **Thiếu Unified Page Header chung nhóm Settings & nút Save thiếu `loading`:** Cả 3 màn đều thiếu eyebrow `Settings` (`text-od-accent`), `<h2>` chỉ ở `text-base` (`24px`), và các nút Save / Refresh thiếu `loading` spinner.
2. **General & Reading (`B9-01`, `B9-02`):**
   - `PublicSiteSettingsSection` còn sót `text-slate-900` / `text-slate-600`, checkbox `od-indexing-enabled` thiếu `accent-od-accent`, đường kẻ chia mục `GeneralSecurityPolicyFields` dài `100%` trong khi toàn bộ ô nhập rộng `max-w-xl`.
   - Thanh liên kết nhanh `Related settings` ở cả `General` và `Reading` dùng link gạch chân trần, dễ dính sát nhau khi xuống dòng trên Mobile; ô tìm `Search published pages` ở `ReadingSettingsPanel` thiếu `bg-white text-sm text-zinc-900 focus:border-od-accent`.
3. **Permalinks (`B9-03`, `B9-04`):**
   - **[Blocker Mobile]** Thanh `AdminTabs` trong `PermalinkSettingsPage` chưa bật `wrap`, khiến tab `Taxonomies 2` bị cắt thành `"Taxonc"` kèm thanh cuộn ngang trên Mobile `390×844`.
   - **[Blocker `<fieldset>`]** `PermalinkBaseChoice` không reset `border-0 p-0 m-0` trên `<fieldset>`, làm trình duyệt vẽ khung viền chữ nhật tối màu bao quanh 3 radio `Inherit / System / Custom` kích thước thô `13×13px`.
   - Các input/select Permalinks thiếu `focus:border-od-accent`; `PermalinkDraftPreview` dùng nền trắng + `<h3>` thường, lệch tông hoàn toàn với `Current server URLs` (`bg-zinc-50` + tiêu đề uppercase `text-xs text-zinc-500`).

---

## Goals

- Giữ nguyên 100% `data-testid` (`general-settings`, `general-settings-tabs`, `cms-locale-select`, `timezone-preview`, `public-csp-mode-select`, `unfiltered-html-policy-select`, `public-settings`, `reading-settings`, `reading-page-search`, `permalink-settings`, `permalink-tabs`, `permalink-live-preview`, `permalink-server-preview`), giữ `id` (`#general-settings-heading`, `#permalink-post-preset`, `#permalink-post-custom`, `#od-content-language`), giữ `input[name="cpt-mode-..."]`, ràng buộc `<= 600` LOC và `0` thay đổi `.pot`/`.po`.
- Thống nhất `Settings` eyebrow + `text-2xl` header trên cả 3 màn, sạch `slate-*`, hoàn thiện Style A cho radio pills `PermalinkBaseChoice` + `AdminTabs wrap` (hết cắt tab Mobile), và đồng bộ bề mặt `bg-zinc-50` giữa 2 hộp Preview của `Permalinks`.

## Non-Goals

- Không sửa mã Rust (`cms/crates/`), SQLite schema/migrations, hoặc HTTP API contracts.
- Không thêm npm package mới hoặc thay đổi file dịch `.pot`/`.po`.
- Không sửa các màn hình Đợt 10 (`Multilingual`, `Email notifications`, `Plugin Code Editor`).
- Không push nhánh hay gộp PR trong lượt này (tiếp tục tích lũy commit trên `feat/admin-ui-batch2-polish` theo yêu cầu Owner).

---

## Detailed Implementation Plan

### Slice S01: EGM Spec + `General` & `Reading` Settings (`B9-01`, `B9-02`)

- **Dependencies:** Commit `f37ffb83` trên nhánh `feat/admin-ui-batch2-polish`.
- **File Ownership:**
  - `docs/designs/admin-ui-batch9-polish.md`
  - `docs/designs/SITEMAP.md`
  - `cms/admin/src/features/system/GeneralSettingsPanel.tsx`
  - `cms/admin/src/features/system/GeneralDateTimeFields.tsx`
  - `cms/admin/src/features/system/GeneralSecurityPolicyFields.tsx`
  - `cms/admin/src/features/settings/ReadingSettingsPanel.tsx`
- **Acceptance Criteria:**
  - `GeneralSettingsPanel` dùng Header `Settings` + `#general-settings-heading` `text-2xl`, pill links `Related settings`, `<AdminTabs wrap />`, bỏ hoàn toàn `slate-*`, gắn `accent-od-accent` cho `od-indexing-enabled`, giới hạn đường kẻ `GeneralSecurityPolicyFields` ở `max-w-xl`, thống nhất `focus:border-od-accent` và gắn `loading`.
  - `ReadingSettingsPanel` dùng Header `Settings` + `#reading-heading` `text-2xl`, pill links `Related settings`, ô `Search published pages` + `<select>` picker chuẩn Style A và gắn `loading`.
  - Mọi file `.tsx` sửa đều `<= 600` LOC.
- **Rollback:** `git revert` commit Slice S01.

### Slice S02: `Permalinks`, `PermalinkBaseChoice` & `PermalinkDraftPreview` (`B9-03`, `B9-04`)

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/features/settings/PermalinkBaseChoice.tsx`
  - `cms/admin/src/features/settings/PermalinkDraftPreview.tsx`
  - `cms/admin/src/features/settings/PermalinkSettingsPage.tsx`
- **Acceptance Criteria:**
  - `PermalinkSettingsPage` dùng Header `Settings` + `#permalink-heading` `text-2xl`, bật `wrap` cho `<AdminTabs testId="permalink-tabs">` (hiển thị đủ `Post URLs` / `Custom post types` / `Taxonomies` trên Mobile `390×844` không cắt chữ/không thanh cuộn), chuẩn hóa `focus:border-od-accent` cho toàn bộ input/select và `loading={saving}` cho `Save permalinks`.
  - `PermalinkBaseChoice` reset `<fieldset>` (`m-0 border-0 p-0`) và style 3 nút radio `Inherit` / `System` / `Custom` dạng pill với `h-4 w-4 accent-od-accent`.
  - `PermalinkDraftPreview` đồng bộ nền `bg-zinc-50` + tiêu đề uppercase `text-xs text-zinc-500` với `Current server URLs`.
- **Rollback:** `git revert` commit Slice S02.

### Verification Plan

- **Tier 0 (giữa các Slice):** `npm --prefix cms/admin run typecheck` và `node cms/scripts/check-i18n.mjs --strict`.
- **Tier 1 (sau S02 trong worktree):** `check-standards.py` (+ `--self-test`), `check-plans.py` (+ `--self-test`), `check-agent-artifacts.py`, `cargo fmt --all --check`, Admin `typecheck`/`build`, `check-i18n.mjs --strict`, `fieldGroupControls.test.mjs`, `test:nav`, `test-media-selection.mjs`, `test:media-preview`, `test:studio-ux`, `test-admin-ops-ux.mjs`, `pluginWidgets.test.mjs`, `run-tests.py --changed`, `git diff --check`.
- **Live Browser & Visual QA (`1440×900` & `390×844`):** kiểm tra trực tiếp 3 màn hình Đợt 9 trên bản build mới (`0` lỗi console, `0` HTTP `>= 400`, `0` `slate-*`, `0` viền đen `<fieldset>` trên `Permalinks`, thanh tab Permalinks không bị cắt `"Taxonc"`/không cuộn ngang trên Mobile `390×844`, `2` hộp preview Permalinks đồng nhất, kèm Visual QA ảnh chụp).
