# Đặc tả Thiết kế: Tái cấu trúc Customize Studio 4 Nhóm (WordPress Style), Live Design Tokens Editor & Preview Switcher

- **Slug:** `studio-customizer-ia-and-design-tokens`
- **Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
- **Date:** 2026-12-14
- **Author:** Orion / Elephant (Antigravity)
- **Baseline:** `main` @ `8169506f` (PR #781)
- **Worktree & Branch:** [orion-admin-ui-fixes](../../) (`feat/admin-ui-fixes`)
- **Migrations:** `0` SQL migrations · **Dependencies:** `0` new Cargo crates or npm packages
- **Approved By:** Owner
- **Approval Evidence:** Owner approved the 4-group Studio IA, WordPress-style flat sub-menus, DB-backed theme-scoped design tokens override with live preview, Preview Page Switcher, CPT overflow collapse, and scoped reset in chat on 2026-12-14; then confirmed consolidating `Store styles` into unified `Colors & styles` and retiring `Cart, Checkout & Account` JSON layout authoring per PR #781 while keeping `ECOMMERCE → Product & catalog`.
- **Goldfish Review:** Verified against live codebase contracts ([ADMIN_UI_STYLE_A.md](../contracts/ADMIN_UI_STYLE_A.md), [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md), [Studio README](../../cms/admin/src/studio/README.md)) prior to execution; 0 Blocker / 0 Major.

---

## 1. Bối cảnh & Mục tiêu

- Tái cấu trúc cây điều hướng Customize Studio thành 4 nhóm rõ ngữ nghĩa (`GENERAL`, `DESIGN & NAVIGATION`, `LAYOUT & TEMPLATES`, `ECOMMERCE`) với danh sách hàng phẳng tràn mép kiểu WordPress Customizer nhất quán chuẩn Style A v1.1. Nhóm `ECOMMERCE` giữ mục `Product & catalog`, loại bỏ mục sửa layout JSON `Cart, Checkout & Account` và mục `Store styles` riêng sau khi gộp PR #781 (`Commerce Simplification`).
- Hợp nhất toàn bộ chỉnh sửa màu sắc, typography và bo góc (bao gồm `primary-text`, `button`, `card`) vào `DESIGN & NAVIGATION → Colors & styles` với live preview trên canvas và lưu trữ `_design_tokens_override` cô lập theo từng `theme_id` (`_design_tokens_theme:<theme_id>`) để không ghi đè file `theme.json` và không xung đột màu khi chuyển đổi qua lại giữa các theme.
- Chuẩn hóa nguồn sự thật màu trên `opendash-starter` (chỉ in inline `:root` khi legacy option màu khác giá trị mặc định), đưa `Site logo` vào `Site identity` (bỏ `Timezone`), chuẩn hóa nhãn tiếng Anh gốc cho Global Site Options, thêm thanh `Previewing` trên `StudioPreviewPane`, và dọn các mục trùng lặp ngoài Admin Sidebar & tab `Themes`.

---

## Detailed Implementation Plan

### Slice S01: Spec, Theme-Scoped Design Tokens Storage, Studio Transient Preview & Starter Color Unblocking

- **Dependencies:** Owner approval (`2026-12-14`).
- **File Ownership:** `docs/designs/SITEMAP.md`, `cms/crates/opendash-core/src/field_schema/spec/global_site_options.rs`, `cms/crates/opendash-engine/src/storage/settings/theme_options/{mod,storage,design_tokens_storage}.rs`, `cms/crates/opendash-engine/src/storage/theme/read/activate_revision.rs`, `cms/crates/opendash-engine/src/storage/blueprint/mod.rs`, `cms/crates/opendash-engine/src/storage/overrides/{studio_preview,preview_context}.rs`, `cms/crates/opendash-server/src/{app.rs,routes/mod.rs,routes/design_tokens_admin.rs,tests/ops/writer_barrier.rs}`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/*.html`, `docs/contracts/M8_WRITER_INVENTORY.md`.
- **Acceptance Criteria:** `get_admin_design_tokens_snapshot` & `PUT /api/admin/settings/design-tokens` (kèm `AdmittedMutation` + CAS `If-Match`) lưu và hoán đổi token override riêng theo từng `theme_id`; `TransientStudioOverrides.design_tokens` phản ánh trực tiếp trên `/api/admin/studio/preview`; `run-tests.py --check` và `check-plans.py` PASS.
- **Rollback:** Revert commit Slice S01.

### Slice S02: Studio 4-Group WordPress-Style UI, Unified Colors & Styles Editor, Preview Switcher & Sidebar Deduplication

- **Dependencies:** Slice S01.
- **File Ownership:** `cms/admin/src/api/{designTokens,studio}.ts`, `cms/admin/src/shell/{studioRouter,router,AdminShellMenu}.tsx`, `cms/admin/src/features/themes/ThemeOptionsAndFunctionsTab.tsx`, `cms/admin/src/studio/*`, `cms/admin/src/App.tsx`.
- **Acceptance Criteria:** Studio root hiển thị 4 nhóm phẳng kiểu WordPress (`GENERAL`, `DESIGN & NAVIGATION`, `LAYOUT & TEMPLATES`, `ECOMMERCE → Product & catalog`); bỏ hoàn toàn `Store styles` ở cả `Themes` lẫn `Studio` và bỏ sửa layout JSON `Cart, Checkout & Account`; `Colors & styles` mở rộng chỉnh đầy đủ `primary-text`, `button`, `card` với live-preview trực tiếp, cảnh báo tương phản WCAG, reset theo phạm vi và `Apply to theme.json` khi theme folder ghi được; `Previewing` switcher đổi trang xem thử mượt; `Theme options` tự ẩn khi theme không khai báo; toàn bộ route Studio cũ tương thích ngược; `npm --prefix cms/admin run typecheck` và `check_admin_style_a.py` PASS; giữ trần `loc-baseline.json`.
- **Rollback:** Revert commit Slice S02.

### Slice S03: Gettext Localization, Unit/E2E Updates, Verification & Isolated Preview Restart

- **Dependencies:** Slice S02.
- **File Ownership:** `cms/l10n/{opendash.pot,vi.po}`, `cms/admin/scripts/{test-admin-navigation,test-studio-ux}.mjs`, `cms/scripts/admin_sidebar_ia_e2e.py`.
- **Acceptance Criteria:** `check-i18n.mjs --strict`, `check-standards.py`, `check-plans.py`, `npm --prefix cms/admin run build`, Node Studio/Nav unit tests, targeted Cargo tests (`design_tokens`, `global_site_options`, `writer_barrier`), và Playwright Chrome `admin_sidebar_ia_e2e.py` PASS; preview server cổng `18769` chạy binary mới với mã `200 OK`.
- **Rollback:** Revert commit Slice S03.

### Verification Plan

- **Tier 0 (giữa các Slice):** `python3 cms/scripts/run-tests.py --check`, `python3 cms/scripts/check-plans.py`, `npm --prefix cms/admin run typecheck`.
- **Tier 1 (trọn gói cuối tính năng):**
  - `python3 cms/scripts/check-standards.py`, `python3 cms/scripts/check-plans.py`, `node cms/scripts/check-i18n.mjs --strict`
  - `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`
  - Admin JS suites (`test-admin-navigation.mjs`, `test-studio-ux.mjs`, `test-studio-lifecycle.mjs`, `test-studio-commerce.mjs`, `test-studio-commerce-styles.mjs`)
  - Targeted Cargo tests (`opendash-core` `design_tokens` & `global_site_options`, `opendash-engine` `design_tokens`, `opendash-server --test ops writer_barrier`)
  - Chrome Playwright E2E (`admin_sidebar_ia_e2e.py` trên site tạm cô lập) & xác minh live preview cổng `18769`.
