# OpenDash Admin UI/UX & Design-System Polish — Batch 5 (`admin-ui-batch5-polish`)

**Status:** Implemented
**Date:** 2026-12-05
**Author:** Nova / Elephant
**Approved By:** Owner (chat approval 2026-12-05)
**Approval Evidence:** Owner reviewed Batch 5 live & Visual QA audit (Patterns, Template Library, SEO) and approved "sửa đợt 5" in chat on 2026-12-05 (commit locally on `feat/admin-ui-batch2-polish` without pushing/merging PR #693).
**Goldfish Review:** Skipped (isolated Admin UI/UX polish with 0 Rust changes and 0 SQL migrations, approved directly by Owner per AGENTS.md 7-step EGM)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này chuẩn hóa toàn bộ giao diện, hành vi tương tác và mức độ tuân thủ **Admin Design System Style A** (`AdminPrimitives.tsx`, `@theme` tokens `--color-od-*`, bỏ `.od-legacy-scope`, bỏ nút/tab thô và viền đen `#000`, đồng bộ bảng đáp ứng và `accent-od-accent`) cho **Đợt 5 — 3 màn hình (`Patterns`, `Template Library`, `SEO`)**:
1. **Patterns (`#/patterns`, `#/patterns/new`, `#/patterns/<id>/edit`)** (`PatternsPage`, gỡ `.od-legacy-scope` trong `AdminShell`)
2. **Template Library (`#/appearance/library`)** (`TemplateLibraryPage`, gỡ `.od-legacy-scope` trong `AdminShell`)
3. **SEO (`#/settings/seo`)** (`SeoPanel`, `HomeSeoPanel`, `HomeSearchPreview`, `MetadataDefaults`, `SitemapSettings`)

Phạm vi hoàn toàn ở tầng Admin frontend (`cms/admin/src/`) và tài liệu EGM (`docs/designs/`). Không thay đổi Rust, không thêm SQL migration, không thêm npm dependency, không phát sinh thay đổi `.pot`/`.po`.

---

## The Problem

Qua kiểm tra trực tiếp trên bản build sạch tại `1440×900` và `390×844` kết hợp đối chiếu mã nguồn và Visual QA 14 ảnh chụp:
1. **Patterns (`B5-01`):**
   - `AdminShell` vẫn bọc `patternsContent` trong `.od-legacy-scope`, khiến form dùng input thô (`className="w-full"`), `.btn-secondary`/`.btn-danger`, nút `Create & open in Studio` & `View pattern` không gắn `AdminButton`, thiếu eyebrow `text-od-accent` và `<h2>` chỉ `text-xl`.
   - Khi `items.length === 0`, trang vẫn vẽ dải header bảng rỗng (`ID | Title | Slug | In use | Actions`), đồng thời trên Mobile `390px` 5 cột bị ép sát vào `326px` vì thiếu `min-w-[600px]`.
2. **Template Library (`B5-02`):**
   - `AdminShell` vẫn bọc `libraryContent` trong `.od-legacy-scope`; `TemplateLibraryPage` dùng `.btn-secondary` cho 29 nút (`Reload library`, `Open pattern`, `Customize in Studio`, `Reset override`), `<button>` thô cho `Create pattern`, `border` đen ở ô tìm kiếm, `border-slate-200`, và thiếu eyebrow + `<h2>` `text-2xl`.
   - `<AdminTabs>` thiếu prop `wrap`, khiến trên Mobile `390×844` tab tràn `492.7px` trong khung `328px`, cắt ngang `Theme templates 28` và giấu mất `Site overrides 0`.
3. **SEO (`B5-03`, `B5-04`, `B5-05`, `B5-06`):**
   - `SeoPanel` dùng 3 `<button>` trần làm tab trên đường `border-b` đen mặc định thay cho `<AdminTabs wrap />` + `<AdminTabPanel>`, thiếu tiêu đề Style A.
   - `HomeSeoPanel` & `HomeSearchPreview`: `<form>` hẹp `max-w-2xl` lệch với preview toàn rộng; checkbox `noindex` để trần `13×13` (`RobotsFields` dùng `16×16`); link phụ & `Redirects & 404` thiếu Style A/focus ring; `Save homepage SEO`/`Reload` thiếu `loading`.
   - `MetadataDefaults` & `SitemapSettings`: viền `<fieldset>`/`<details>`/`<input>`/`<select>` bị `#000` (Tailwind v4 `border` không kèm `border-zinc-*`), toàn bộ 8 nút hành động (`Save defaults`, `Use inherited defaults`, `Reload`, `Preview`, `Rebuild sitemap index`, `Filter`, `Refresh`, `First page`/`Next`) là `<button>` văn bản trần `21px` không khung/padding; bảng `Sitemap diagnostics` không `min-w-[640px]` và không `px-3 py-2.5` khiến URL `/home-page` bị bẻ gãy giữa từ thành `/hom / e-pag / e` trên Mobile `390×844`.

---

## Goals

- Giữ nguyên 100% `data-testid`, nhãn ngữ nghĩa (`role="tabpanel"`, `role="status"`, `disabled` của `<fieldset>`), ràng buộc `<= 600` LOC (`AdminShell.tsx <= 591`), không phát sinh chuỗi i18n mới (`0` `.pot`/`.po`), và bảo toàn E2E contracts (`seo_editor_mcp_e2e.py`, `admin_sidebar_ia_e2e.py`, `studio_ux_polish_e2e.py`).
- **Patterns & Template Library:** Gỡ `.od-legacy-scope`, nâng Header lên Style A (`text-od-accent` eyebrow + `text-2xl`), chỉ render bảng `Patterns` khi có bản ghi (`min-w-[600px]`), bật `AdminTabs wrap` ở `TemplateLibraryPage` (hết cắt tab trên Mobile `390px`), di trú 100% nút sang `AdminButton` & input `h-9` `border-zinc-300`.
- **SEO Settings:** Chuyển `SeoPanel` sang `<AdminTabs wrap />` + `<AdminTabPanel>`, mở rộng form `Homepage` & `MetadataDefaults` hết viền đen (`border-0` trên `<fieldset disabled>`), gắn `accent-od-accent` cho `noindex`, chuyển toàn bộ nút `MetadataDefaults` & `SitemapSettings` sang `AdminButton`, và chuẩn hóa bảng `Sitemap diagnostics` (`min-w-[640px]`, `px-3 py-2.5`, `AdminBadge`).

## Non-Goals

- Không sửa mã Rust (`cms/crates/`), SQLite schema/migrations, hoặc HTTP API contracts.
- Không thêm npm package mới hoặc thay đổi file dịch `.pot`/`.po`.
- Không sửa màn hình Đợt 6+ (`Site Tools`, `Users`, `Settings`).
- Không push nhánh hay gộp PR trong lượt này (tiếp tục tích lũy commit trên `feat/admin-ui-batch2-polish` theo yêu cầu Owner).

---

## Detailed Implementation Plan

### Slice S01: Patterns & Template Library (`B5-01`, `B5-02`)

- **Dependencies:** Commit `67f95a83` trên nhánh `feat/admin-ui-batch2-polish`.
- **File Ownership:**
  - `cms/admin/src/shell/AdminShell.tsx`
  - `cms/admin/src/features/patterns/PatternsPage.tsx`
  - `cms/admin/src/features/library/TemplateLibraryPage.tsx`
- **Acceptance Criteria:**
  - `odLegacyScopeCount === 0` ở cả `#/patterns` và `#/appearance/library`; không còn `.btn-secondary`/`.btn-danger`; không còn bảng rỗng ở `#/patterns`; `<AdminTabs wrap />` ở `TemplateLibraryPage` hiển thị đủ 3 tab trên Mobile `390×844` không thanh cuộn ngang; `AdminShell.tsx <= 600` LOC.
- **Rollback:** `git revert` commit Slice S01.

### Slice S02: SEO Tabs, Homepage, Metadata Defaults & Sitemaps (`B5-03`, `B5-04`, `B5-05`, `B5-06`)

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/features/seo/SeoPanel.tsx`
  - `cms/admin/src/features/seo/HomeSeoPanel.tsx`
  - `cms/admin/src/features/seo/HomeSearchPreview.tsx`
  - `cms/admin/src/features/seo/MetadataDefaults.tsx`
  - `cms/admin/src/features/seo/SitemapSettings.tsx`
- **Acceptance Criteria:**
  - Tab SEO dùng `<AdminTabs wrap />` (`od-accent` underline); `0` nút `<button>` văn bản trần trên cả 3 tab; `0` viền `#000`; `noindex` dùng `h-4 w-4 accent-od-accent`; giữ nguyên `<fieldset disabled={busy}>` cho E2E; bảng `Sitemap diagnostics` dùng `min-w-[640px]` + `px-3 py-2.5` + `AdminBadge` không gãy chữ `/hom / e-pag / e` trên Mobile `390×844`.
- **Rollback:** `git revert` commit Slice S02.

### Verification Plan

- **Tier 0 (giữa các Slice):** `npm --prefix cms/admin run typecheck`.
- **Tier 1 (sau S02 trong worktree):** `check-standards.py` (+ `--self-test`), `check-plans.py` (+ `--self-test`), `check-agent-artifacts.py`, `cargo fmt --all --check`, Admin `typecheck`/`build`, `check-i18n.mjs --strict`, `fieldGroupControls.test.mjs`, `test:nav`, `test-media-selection.mjs`, `test:media-preview`, `test:studio-ux`, `run-tests.py --changed`, `git diff --check`, và rebuild `opendash.exe` trong worktree.
- **Live Browser & Visual QA (`1440×900` & `390×844`):** kiểm tra trực tiếp 3 màn hình Đợt 5 trên bản build mới (`0` lỗi console, `0` HTTP `>= 400`, `0` overflow, `0` `.od-legacy-scope`, tab `Template Library` không cắt, nút & bảng `SEO` chuẩn Style A không gãy `/home-page`, kèm Visual QA ảnh chụp).
