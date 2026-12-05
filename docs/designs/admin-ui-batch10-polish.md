# OpenDash Admin UI/UX & Design-System Polish — Batch 10 (`admin-ui-batch10-polish`)

**Status:** Implemented
**Date:** 2026-12-05
**Author:** Nova / Elephant
**Approved By:** Owner (chat approval 2026-12-05)
**Approval Evidence:** Owner reviewed Batch 10 live & Visual QA audit (Multilingual, Email notifications, Plugin Code Editor) and approved "sửa đợt 10" in chat on 2026-12-05 (commit locally on `feat/admin-ui-batch2-polish` without pushing/merging PR #693).
**Goldfish Review:** Skipped (isolated Admin UI/UX polish with 0 Rust changes and 0 SQL migrations, approved directly by Owner per AGENTS.md 7-step EGM)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này chuẩn hóa toàn bộ giao diện, hành vi đáp ứng (responsive) và mức độ tuân thủ **Admin Design System Style A** (`AdminPrimitives.tsx`, `@theme` tokens `--color-od-*`, Unified Page Header `Settings` / `System` + `text-2xl` > `text-base` `h3`, `AdminTabs wrap` chống cắt tab trên Mobile, loại bỏ class `.od-input` và viền hộp đen `<fieldset>` trong Email notifications, cân chỉnh hàng upload Language packs, sửa breadcrumb/trạng thái 404/file tree của Plugin Code Editor) cho **Đợt 10 — 3 màn hình cuối nhóm Settings & Plugins**:
1. **Multilingual (`#/settings/multilingual`)** (`MultilingualSettingsPage`, `LanguagePacksPanel`, `LanguageSelector`)
2. **Email notifications (`#/settings/smtp`)** (`SmtpSettingsPanel`, `EmailProviderFields`)
3. **Plugin Code Editor (`#/plugins/<id>/code`)** (`PluginCodeEditor`, `AdminShell`)

Phạm vi hoàn toàn ở tầng Admin frontend (`cms/admin/src/`) và tài liệu EGM (`docs/designs/`). Không thay đổi Rust, không thêm SQL migration, không thêm npm dependency, không phát sinh thay đổi `.pot`/`.po`.

---

## The Problem

Qua kiểm tra trực tiếp trên bản build sạch tại `1440×900` và `390×844` kết hợp đối chiếu mã nguồn và Visual QA 10 ảnh chụp:
1. **Multilingual (`B10-01`, `B10-02`, `B10-03`):**
   - Thiếu eyebrow `Settings`; `<h2>` (`Multilingual settings`) dùng `text-base` (`24px`), nhỏ hơn các `<h3>` mục con (`text-lg`, `28px`); checkbox `multilingual-enabled-checkbox` còn là ô native `13×13px`; `FIELD` và `LanguageSelector` thiếu `focus:border-od-accent`.
   - `<AdminTabs testId="multilingual-tabs">` thiếu prop `wrap`, gây cắt chữ tab và hiện thanh cuộn ngang native trên Mobile `390×844`.
   - Hai bảng ngôn ngữ thiếu `min-w` + `whitespace-nowrap` trên `<th>`; trạng thái `"No orphaned languages."` là text trơn thay vì khung dashed empty-state; nút `Add language` / `Save` / `Reload` thiếu style CTA hoặc `loading`.
   - Tab **Language packs**: form upload `sm:items-end` khiến ô `BCP47 code` lệch cao hơn `36px` so với `Package`, `UploadFileButton` (`size="sm"` `32px`), và `Upload pack` (`36px`); header từng gói ngôn ngữ thiếu `flex-wrap gap-2` làm chữ `opendash` đụng sát `9300 reference strings` trên Mobile `390×844`.
2. **Email notifications (`B10-04`, `B10-05`):**
   - **[Blocker/Major `<fieldset>` & triple-nested card]** `<fieldset className="space-y-4">` thiếu `m-0 border-0 p-0` khiến trình duyệt vẽ viền tối bao quanh form, lồng trong hộp trắng `max-w-2xl` bên trong `.od-admin-card` gây trống ~45% bên phải Desktop và ép hẹp trường nhập trên Mobile.
   - Thiếu eyebrow `Settings` + `<h2>` `text-2xl`; `smtp-contact-link` thiếu focus ring; checkbox `Enable email notifications` còn là ô native `13×13px`; `Test recipient (optional)` còn sót class legacy `.od-input`; toàn bộ `<input>`/`<select>` ở `SmtpSettingsPanel` & `EmailProviderFields` thiếu `focus:border-od-accent`, và nút Save/Send test chưa tách `loading` riêng.
3. **Plugin Code Editor (`B10-06`, `B10-07`):**
   - `AdminShell.tsx` khớp `activeChild` của `#/plugins` nên topbar & breadcrumb vẫn hiển thị `Installed plugins` thay vì `Plugin code editor` tại `#/plugins/<id>/code`.
   - Thiếu eyebrow `System` + `<h2>` `text-2xl`; khi gặp `404` (`Plugin not found.`), giao diện vẫn hiện badge `Disabled`, nút `Validate` vẫn sáng, và vẫn vẽ khung 2 cột rỗng.
   - Cây file `Plugin files` dùng `<ul>` thiếu `m-0 list-none pl-0`, mục active dùng nền đen cũ `bg-zinc-900 text-white` + `*` `text-amber-300` thay vì Style A `bg-od-accent/10 text-od-accent`, ô chọn plugin & thêm file mới chưa chuẩn `h-9`/`h-8` + focus Style A.

---

## Goals

- Giữ nguyên 100% `data-testid` (`multilingual-tabs`, `multilingual-enabled-checkbox`, `add-locale-btn`, `add-locale-form`, `new-locale-*`, `locale-row-*`, `l10n-pack-*`, `smtp-settings-panel`, `smtp-contact-link`, `plugin-code-editor-page`, `plugin-editor-*`, `plugin-file-*`), giữ `AdminShell.tsx` ở `<= 591` LOC, mọi file `.tsx` khác `<= 600` LOC, và `0` thay đổi `.pot`/`.po`.
- Hoàn thiện 3 màn hình cuối nhóm Settings & Plugins theo đúng Style A (eyebrow + `text-2xl`, `AdminTabs wrap`, checkbox `16×16` `accent-od-accent`, `FIELD` `h-9` + `focus:border-od-accent`, bỏ viền `<fieldset>` & `.od-input`, đồng bộ `PluginCodeEditor` với `ThemeCodeEditorPage`).

## Non-Goals

- Không sửa mã Rust (`cms/crates/`), SQLite schema/migrations, hoặc HTTP API contracts.
- Không thêm npm package mới hoặc thay đổi file dịch `.pot`/`.po`.
- Không push nhánh hay gộp PR trong lượt này (tiếp tục tích lũy commit trên `feat/admin-ui-batch2-polish` theo yêu cầu Owner).

---

## Detailed Implementation Plan

### Slice S01: EGM Spec + Multilingual & Language Packs (`B10-01`, `B10-02`, `B10-03`)

- **Dependencies:** Commit `93ea888f` trên nhánh `feat/admin-ui-batch2-polish`.
- **File Ownership:**
  - `docs/designs/admin-ui-batch10-polish.md`
  - `docs/designs/SITEMAP.md`
  - `cms/admin/src/features/settings/LanguageSelector.tsx`
  - `cms/admin/src/features/settings/MultilingualSettingsPage.tsx`
  - `cms/admin/src/features/settings/LanguagePacksPanel.tsx`
- **Acceptance Criteria:**
  - `MultilingualSettingsPage` dùng Header `Settings` + `<h2>` `text-2xl` > `<h3>` `text-base`, bật `wrap` trên `<AdminTabs testId="multilingual-tabs">`, chuẩn hóa checkbox `16×16` `accent-od-accent`, bảng `min-w` + `whitespace-nowrap` trên `<th>`, empty state dashed cho Orphaned data, CTA `primary` + `loading`, và `FIELD` + `LanguageSelector` có `focus:border-od-accent`.
  - `LanguagePacksPanel` dùng `sm:items-start sm:grid-cols-2 lg:grid-cols-4`, `UploadFileButton size="md"`, căn thẳng trục 4 control + `loading={busy}` trên `Upload pack`, và bọc header card bằng `flex-wrap gap-2` chống đụng chữ trên Mobile `390×844`.
- **Rollback:** `git revert` commit Slice S01.

### Slice S02: Email Notifications & Plugin Code Editor (`B10-04`, `B10-05`, `B10-06`, `B10-07`)

- **Dependencies:** Slice S01.
- **File Ownership:**
  - `cms/admin/src/features/contact/EmailProviderFields.tsx`
  - `cms/admin/src/features/contact/SmtpSettingsPanel.tsx`
  - `cms/admin/src/shell/AdminShell.tsx`
  - `cms/admin/src/features/plugins/PluginCodeEditor.tsx`
- **Acceptance Criteria:**
  - `SmtpSettingsPanel` & `EmailProviderFields` dùng Header `Settings` + `<h2>` `text-2xl`, bỏ hộp trắng lồng thừa & reset `<fieldset className="m-0 space-y-5 border-0 p-0">`, nâng checkbox `16×16` `accent-od-accent`, thay `.od-input` ở `Test recipient (optional)` bằng `FIELD` có divider ngăn trên, thêm focus ring cho `smtp-contact-link` và mọi input/select, và tách spinner `loading` riêng cho `Save` vs `Save & send test`.
  - `AdminShell.tsx` giữ nguyên `<= 591` LOC và hiển thị đúng `Plugin code editor` cho route `#/plugins/<id>/code`.
  - `PluginCodeEditor` dùng Header `System` + `<h2>` `text-2xl`, chỉ hiện badge `Enabled`/`Disabled`, bật `Validate`, và render khung 2 cột khi `pluginLoaded` là true; file tree bỏ dot list (`m-0 list-none pl-0`) và dùng `bg-od-accent/10 text-od-accent` giống `ThemeFileTree.tsx`.
- **Rollback:** `git revert` commit Slice S02.

### Verification Plan

- **Tier 0 (giữa các Slice):** `npm --prefix cms/admin run typecheck`.
- **Tier 1 (sau S02 trong worktree):** `check-standards.py` (+ `--self-test`), `check-plans.py` (+ `--self-test`), `check-agent-artifacts.py`, Admin `typecheck`/`build`, `check-i18n.mjs --strict`, `fieldGroupControls.test.mjs`, `test:nav`, `test-media-selection.mjs`, `test:media-preview`, `test:studio-ux`, `test-admin-ops-ux.mjs`, `pluginWidgets.test.mjs`, `git diff --check`, và build binary `opendash.exe`.
- **Live Browser & Visual QA (`1440×900` & `390×844`):** kiểm tra trực tiếp 3 màn hình Đợt 10 trên bundle build mới (`0` lỗi console, `0` lỗi HTTP ngoài `404` dự kiến ở `#/plugins/demo/code`, tab `Multilingual` wrap sạch không scrollbar trên Mobile, form `Language packs` thẳng hàng trên Desktop & không đụng chữ Mobile, `<fieldset>` SMTP không còn viền tối + không còn `.od-input`, `#/plugins/demo/code` đúng title/breadcrumb `Plugin code editor` + không hiện `Disabled`/khung rỗng khi `404`, kèm Visual QA ảnh chụp).
