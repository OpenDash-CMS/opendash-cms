# OpenDash Admin UI/UX & Design-System Polish — Batch 7 (`admin-ui-batch7-polish`)

**Status:** Implemented
**Date:** 2026-12-05
**Author:** Nova / Elephant
**Approved By:** Owner (chat approval 2026-12-05)
**Approval Evidence:** Owner reviewed Batch 7 live & Visual QA audit (Search Index, Media Reconciliation, System Health) and approved "sửa đợt 7" in chat on 2026-12-05 (commit locally on `feat/admin-ui-batch2-polish` without pushing/merging PR #693).
**Goldfish Review:** Skipped (isolated Admin UI/UX polish with 0 Rust changes and 0 SQL migrations, approved directly by Owner per AGENTS.md 7-step EGM)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này chuẩn hóa toàn bộ giao diện, hành vi đáp ứng (responsive) và mức độ tuân thủ **Admin Design System Style A** (`AdminPrimitives.tsx`, `@theme` tokens `--color-od-*`, Unified Page Header `Utilities` + `text-2xl`, phẳng hóa card trắng lồng bên trong `.od-admin-card`, làm sạch `<details>/<summary>`, và trạng thái `loading` đồng nhất) cho **Đợt 7 — 3 màn hình cuối của nhóm Utilities**:
1. **Search Index (`#/tools/search`)** (`SearchIndexToolsPanel`)
2. **Media Reconciliation (`#/tools/media-reconcile`)** (`ReconcilePanel`, `MediaVariantsRegenerateCard`)
3. **System Health (`#/tools/health`)** (`SystemStatus`)

Phạm vi hoàn toàn ở tầng Admin frontend (`cms/admin/src/`) và tài liệu EGM (`docs/designs/`). Không thay đổi Rust, không thêm SQL migration, không thêm npm dependency, không phát sinh thay đổi `.pot`/`.po`.

---

## The Problem

Qua kiểm tra trực tiếp trên bản build sạch tại `1440×900` và `390×844` kết hợp đối chiếu mã nguồn và Visual QA 8 ảnh chụp:
1. **Thiếu Unified Page Header chung nhóm Utilities:** Cả 3 màn hình đều thiếu eyebrow `Utilities` (`text-od-accent`), `<h2>` chỉ dùng `text-base` (`24px`) thay vì `text-2xl font-bold tracking-tight text-zinc-950`, và cả 3 đều thiếu thuộc tính `loading` trên các nút hành động async.
2. **Search Index (`B7-01`):**
   - `SearchIndexToolsPanel` lồng 2 card trắng `PANEL_CARD_CLASS` (`bg-white border shadow-2xs`) bên trong `.od-admin-card`, cộng thêm 3 ô KPI có viền tạo thành 3 lớp khung viền chồng nhau trên Mobile `390×844`.
   - Ô `Status` trong lưới `<dl>` lệch chiều cao so với 2 ô số (`76px` vs `82px`), `<code>{status.last_job.id}</code>` thiếu `break-all`, và `<div role="status">` / `<div role="alert">` bọc trùng `role` bên ngoài `AdminAlert`.
3. **Media Reconciliation (`B7-02`, `B7-03`):**
   - `ReconcilePanel` đặt `Scan & plan` (nút khả dụng duy nhất khi chưa quét) làm `secondary` trong khi `Apply quarantine` là `primary` ở trạng thái disabled màu xám đậm hơn, làm sai phân cấp CTA; bảng `missing_canonical_files` và `orphan_candidates` thiếu `min-w-[560px]` / `whitespace-nowrap`, cột `Type` tự vẽ `<span>` tròn thay cho `AdminBadge`.
   - `MediaVariantsRegenerateCard` dùng card trắng lồng `.od-admin-card`, `<summary>` để trần tam giác trình duyệt không style focus ring, và khi mở rộng lại hiển thị **trùng đôi tiêu đề `<h3>Responsive image variants</h3>`** ngay bên dưới `<summary>`.
4. **System Health (`B7-04`):**
   - `SystemStatus` đẩy nút `Refresh` (`system-status-retry`) xuống nằm lẻ loi sát lề trái bên dưới mô tả thay vì đặt căn phải chung hàng tiêu đề; tách rời `Application version` với hộp `Operational` phía dưới; lồng `system-diagnostics` trong card trắng `bg-white border` thừa; `dev_theme`/`dev_plugins` thiếu `break-all`.

---

## Goals

- Giữ nguyên 100% `data-testid` (`search-index-tools-panel`, `search-index-refresh-btn`, `search-index-rebuild-btn`, `search-indexed-count`, `search-eligible-count`, `search-sync-badge`, `search-last-job`, `reconcile-missing-files`, `system-status-retry`, `system-app-version`, `system-diagnostics`, `system-cache-clear`, `#system-status-heading`), ràng buộc `<= 600` LOC, và không phát sinh chuỗi i18n mới (`0` `.pot`/`.po`).
- Thống nhất cả 3 màn hình theo **Unified Page Header** (`Utilities` + `text-2xl` + nút hành động căn phải kèm `loading`), bỏ các card trắng lồng thừa sang sub-panel `bg-zinc-50/50`, bỏ lặp tiêu đề trong `MediaVariantsRegenerateCard`, và cân chỉnh phân cấp CTA `Scan & plan` → `Apply quarantine`.

## Non-Goals

- Không sửa mã Rust (`cms/crates/`), SQLite schema/migrations, hoặc HTTP API contracts.
- Không thêm npm package mới hoặc thay đổi file dịch `.pot`/`.po`.
- Không sửa màn hình Đợt 8+ (`Users`, `Plugins`, `Settings`).
- Không push nhánh hay gộp PR trong lượt này (tiếp tục tích lũy commit trên `feat/admin-ui-batch2-polish` theo yêu cầu Owner).

---

## Detailed Implementation Plan

### Slice S01: EGM Spec + `Search Index` & `System Health` (`B7-01`, `B7-04`)

- **Dependencies:** Commit `3eecb754` trên nhánh `feat/admin-ui-batch2-polish`.
- **File Ownership:**
  - `docs/designs/admin-ui-batch7-polish.md`
  - `docs/designs/SITEMAP.md`
  - `cms/admin/src/features/operations/SearchIndexToolsPanel.tsx`
  - `cms/admin/src/features/system/SystemStatus.tsx`
- **Acceptance Criteria:**
  - `SearchIndexToolsPanel` dùng trực tiếp khung `.od-admin-card` bên ngoài (không còn `PANEL_CARD_CLASS`), header `Utilities` + `text-2xl`, nút `Refresh`/`Rebuild search index` có `loading`, 3 ô KPI đồng đều chiều cao, `Last reindex job` phẳng `bg-zinc-50/50` kèm `break-all`.
  - `SystemStatus` đưa nút `Refresh` (`system-status-retry`) lên hàng tiêu đề căn phải kèm `loading`, gộp khối `Application version` + `Operational` gọn gàng, phẳng hóa `system-diagnostics` sang `bg-zinc-50/50`, thêm `loading` cho `Clear caches` và `break-all` cho `dev_theme`/`dev_plugins`.
  - Mọi file `.tsx` sửa đều `<= 600` LOC.
- **Rollback:** `git revert` commit Slice S01.

### Slice S02: `Media Reconciliation` & `MediaVariantsRegenerateCard` (`B7-02`, `B7-03`)

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/features/operations/ReconcilePanel.tsx`
  - `cms/admin/src/features/media/MediaVariantsRegenerateCard.tsx`
- **Acceptance Criteria:**
  - `ReconcilePanel` có header `Utilities` + `text-2xl`, đặt `Scan & plan` là `primary` khi chưa có orphan cần apply (chuyển `primary` sang `Apply quarantine` khi có kết quả cần xử lý), tách `loading` theo từng nút (`plan`/`apply`/`purge`), thay pill cột `Type` bằng `AdminBadge`, và thêm `min-w-[560px]` + `whitespace-nowrap` cho 2 bảng kết quả.
  - `MediaVariantsRegenerateCard` phẳng hóa từ `bg-white` sang `bg-zinc-50/50`, style `<summary>` chuẩn Style A, gỡ tiêu đề `<h3>` lặp đôi bên trong `<details>`, thêm `loading` theo nút và `break-all` cho `failedIds`.
- **Rollback:** `git revert` commit Slice S02.

### Verification Plan

- **Tier 0 (giữa các Slice):** `npm --prefix cms/admin run typecheck`.
- **Tier 1 (sau S02 trong worktree):** `check-standards.py` (+ `--self-test`), `check-plans.py` (+ `--self-test`), `check-agent-artifacts.py`, `cargo fmt --all --check`, Admin `typecheck`/`build`, `check-i18n.mjs --strict`, `fieldGroupControls.test.mjs`, `test:nav`, `test-media-selection.mjs`, `test:media-preview`, `test:studio-ux`, `test-admin-ops-ux.mjs`, `run-tests.py --changed`, `git diff --check`.
- **Live Browser & Visual QA (`1440×900` & `390×844`):** kiểm tra trực tiếp 3 màn hình Đợt 7 trên bản build mới (`0` lỗi console, `0` HTTP `>= 400`, `0` tràn ngang Mobile, Unified Page Header đồng nhất, không còn card trắng lồng đôi hay `<summary>` lặp tiêu đề, không có nút `Refresh` rơi lẻ trên System Health, kèm Visual QA ảnh chụp).
