# Đặc tả Cải tiến Admin UI & Sửa Lỗi Preview Pattern (`admin-ui-fixes`)

- **Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
- **Date:** 2026-12-13
- **Author:** Orion / Elephant (Antigravity)
- **Baseline:** `main` @ `f517e36d`
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval `"Duyệt, chọn phương án A"` (2026-12-13)
- **Goldfish Review:** Concise single-round codebase/design audit across UI-01..UI-11 with Phương án A locked for `Template library`
- **Migrations:** `0` SQL migrations · **Dependencies:** `0` new Cargo crates or npm packages
- **Feature Branch:** `feat/admin-ui-fixes`
- **Target Repo Path:** `docs/designs/admin-ui-fixes.md` (đã đăng ký trong [SITEMAP.md](SITEMAP.md))

---

## Overview

Đặc tả này tổng hợp đầy đủ 10 điểm góp ý UI thực chiến của Owner trên server kiểm thử cục bộ (từ baseline `main` @ `f517e36d`), phân tích nguyên nhân gốc rễ lỗi hiển thị layout/style ở Studio Mode 2 Pattern Preview (`#/studio/entry/pattern/2`), và chốt **Phương án A** cho trang `Template library` (`#/appearance/library`):

1. **UI-01 (`#/appearance/themes/install`):** Đổi cơ chế upload ZIP từ bấm chọn file là tải lên ngay (`Choose theme ZIP`) sang form rõ ràng gồm **1 ô chọn file `.zip` chuẩn Style A (`UploadFileButton` `appearance="field"`)** + checkbox `Activate after installation` + **nút submit riêng `Upload theme` (`themes-upload-submit`)**.
2. **UI-02 (Phân trang toàn Admin):** Thêm **ô nhập số trang (Page jump — `AdminPageJump`)** ngay cạnh tổng trang `Page [input] / Y` trong thanh phân trang trên Danh sách nội dung (`#/pages`, `#/posts`, CPT), Thư viện media (`#/media`), và Commerce (`#/commerce/{customers,orders,products,reviews}`) để nhảy nhanh đến trang bất kỳ bằng `Enter` hoặc `blur`.
3. **UI-03 (`#/pages/1/edit` — Single Edit):** Loại bỏ thanh `SingleEditHeaderBar` phía trên vùng soạn thảo vì trùng lặp Back / Title / Trạng thái / `View live` / `Update` với topbar breadcrumb và hộp `Publish`, đồng thời giữ/chuyển nút `Discard changes` (`single-edit-discard-btn`) cùng badge `Unsaved changes` / `Conflict (412)` vào `PublishBoxPanel`.
4. **UI-04 (Thông báo lưu & nhãn editor):** Bỏ hậu tố phiên bản revision nội bộ `(v2)` / `(v{{version}})` / `(v{{value1}})` khỏi thông báo lưu thành công và các thanh trạng thái trong Editor / Studio / Home SEO / Pattern Sidebar / Options Pages / Taxonomy / Editor Layout.
5. **UI-05 & UI-06 (Di chuyển nút `Sign out` xuống chân Sidebar):** Gỡ khối `#user-panel` (`AdminTopbarAccountMenu`) ở topbar phải; thêm nút `Sign out` gọn (`#auth-logout`, `data-testid="sidebar-auth-logout"`) ngay cạnh thẻ `a[data-testid="sidebar-profile-link"]` ở đáy sidebar (hiển thị đồng nhất cả desktop lẫn drawer mobile).
6. **UI-07 (Hiển thị phiên bản CMS cạnh tên site ở Sidebar):** Bổ sung `cms_version` từ Cargo (`env!("CARGO_PKG_VERSION")`) vào API đã xác thực `GET /api/admin/site-context` và gắn badge gọn (`v0.4`, `data-testid="sidebar-cms-version"`) cạnh `{siteTitle}` ở đầu sidebar.
7. **UI-08 (`#/settings/*` — Gỡ các link chip `Related settings`):** Loại bỏ dải link điều hướng ngang `Related settings` ở 4 màn Settings (`General`, `Reading`, `Permalinks`, `Homepage SEO`) và xóa `ADMIN_RELATED_LINK_CLASS` khỏi `AdminPrimitives.tsx`.
8. **UI-09 (`#/studio/entry/pattern/2` — Lỗi style & layout trong màn Preview Pattern):** **Không phải lỗi từ Cloud pattern**, mà là lỗi ở backend preview trong `entry_builder_snapshot.rs` trả về mảnh HTML thô thiếu `<head>`, thiếu token theme `--od-*` và thiếu asset Tailwind. Bọc preview của `pattern` qua `finalize_preview_html_document` (không bọc header/footer website) khôi phục 100% layout & CSS cho toàn bộ pattern.
9. **UI-10 (`#/tools/backup` & Utilities):** Loại bỏ thanh tab ngang `utilities-subnav-tabs` trên các màn `#/tools/*` để thống nhất cơ chế điều hướng qua Sidebar giống nhóm Settings.
10. **UI-11 (`#/appearance/library` — Đã chốt Phương án A):** Ẩn mục `Template library` khỏi menu Sidebar `Appearance`; gộp bảng xem & reset ghi đè mẫu thành tab con thứ 4 `"Template overrides"` ([ThemeTemplateOverridesTab.tsx](../../cms/admin/src/features/themes/ThemeTemplateOverridesTab.tsx)) trong `Themes`; xóa `TemplateLibraryPage.tsx` và chuyển hướng legacy `#/appearance/library` → `#/appearance/themes?tab=overrides` (giữ `?tab=patterns` → `#/patterns`).

---

## The Problem (Bằng chứng nguồn & Tác động)

| Mã | Màn hình | Bằng chứng mã nguồn (`f517e36d`) | Vấn đề thực tế |
| :--- | :--- | :--- | :--- |
| **UI-01** | `#/appearance/themes/install` | `ThemesPanel.tsx`, `UploadFileButton.tsx` | Nút `Choose theme ZIP` gọi `upload()` ngay sự kiện `onChange`, không cho xem tên file hay đổi ý chọn lại file khác trước khi upload. |
| **UI-02** | `#/pages`, `#/media`, Commerce | `EntryListPage.tsx`, `MediaLibraryPage.tsx`, `Commerce*Page.tsx` | Phân trang chỉ có nút `Previous`/`Next` và text tĩnh, không nhập số trang trực tiếp được. |
| **UI-03** | `#/pages/1/edit` | `PanelRegionRenderer.tsx`, `SingleEditHeaderBar.tsx`, `SingleEditWorkspace.tsx` | `single-edit-header-bar` lặp lại thông tin/hành động đã có ở topbar và hộp `Publish`, trừ `Discard changes`. |
| **UI-04** | Editor, Studio, SEO, Settings | `SingleEditWorkspace.tsx`, `useStudioMode2Actions.ts`, `StudioWorkspace.tsx`, `HomeSeoPanel.tsx`, `PatternEditorSidebar.tsx`, `EditorLayoutConfigurator.tsx`, `CustomOptionsPageView.tsx`, `OptionsPagesListPage.tsx`, `TaxonomyDefinitionsPage.tsx`, `TermEditPage.tsx` | Hiển thị số revision nội bộ `(v2)` / `(v{{version}})` trong thông báo lưu thành công gây rối mắt và dễ nhầm với phiên bản CMS. |
| **UI-05** | Topbar phải (`#user-panel`) | `AdminShell.tsx`, `AuthPanel.tsx`, `AdminTopbarAccountMenu.tsx` | Lặp lại link tới trang cá nhân và `Sign out` ở topbar trong khi đáy sidebar đã có thẻ `sidebar-profile-link`. |
| **UI-06** | Chân Sidebar | `AdminShell.tsx` | Chưa có nút nhỏ `Sign out` cạnh `sidebar-profile-link` khi gỡ `#user-panel`. |
| **UI-07** | Đầu Sidebar | `AdminShell.tsx`, `dashboard.rs`, `api/dashboard.ts` | Header thương hiệu ở đầu sidebar chưa hiển thị badge phiên bản CMS (`v0.4`). |
| **UI-08** | `#/settings/*` | `GeneralSettingsPanel.tsx`, `ReadingSettingsPanel.tsx`, `PermalinkSettingsPage.tsx`, `HomeSeoPanel.tsx`, `ApiAuditLogPanel.tsx`, `AdminPrimitives.tsx` | Thanh chip `Related settings` ở đầu 4 màn Settings tạo cảm giác lặp lại với Sidebar và Command Palette (`Cmd/Ctrl+K`). |
| **UI-09** | `#/studio/entry/pattern/2` | `entry_builder_snapshot.rs`, `preview_finalize.rs` | Kiểm chứng trực tiếp trên DB (`entry_id=2`, slug `academy-cta-deadline`) và `POST /api/admin/entries/pattern/2/builder/preview`: document AST của Cloud pattern hoàn toàn hợp lệ, nhưng nhánh `type_key == "pattern"` trả thẳng fragment HTML thiếu `<!doctype html><head>`, `<style id="od-theme-tokens">`, theme CSS và `/assets/opendash-tailwind.css` / runtime JS. |
| **UI-10** | `#/tools/*` | `AdminToolsOutlet.tsx` | Thanh 6 tab ngang `utilities-subnav-tabs` lặp lại 6 mục con đã nằm sẵn dưới Sidebar `Tools → Utilities`. |
| **UI-11** | `#/appearance/library` | `AdminShellMenu.tsx`, `router.ts`, `ThemeTemplateOverridesTab.tsx` | Chồng chéo với `Customize Studio → Templates` (`#/studio/templates`) và dễ nhầm với `Patterns → Cloud library`. |

---

## Goals & Non-Goals

- **Goals:**
  - **G1:** Giao diện Admin gọn, không trùng lặp thanh điều hướng/action (`SingleEditHeaderBar`, `#user-panel`, `utilities-subnav-tabs`, `Related settings` chips, `Template library`), thống nhất `Sign out` ở chân Sidebar và hiển thị `v0.4` cạnh tên site.
  - **G2:** Upload theme ZIP theo quy trình 2 bước (ô chọn file + `Upload theme`) và hỗ trợ nhập số trang (`AdminPageJump`) trên các màn danh sách phân trang.
  - **G3:** Sửa triệt để lỗi mất CSS/layout của `pattern` trong Studio Mode 2 preview (`#/studio/entry/pattern/*`) mà không bọc header/footer website hay phá dữ liệu pattern.
  - **G4:** Xóa hậu tố `(vN)` khỏi thông báo lưu thành công và nhãn biên tập.
- **Non-Goals:**
  - Không đổi cơ chế CAS concurrency (`version` / `If-Match` / `412 Conflict`) ở backend và không ẩn cảnh báo xung đột `412` ở nơi cần đối chiếu phiên bản.
  - Không sửa nội dung các Cloud patterns.
  - Không thêm SQL migration mới (`0` migration) và giữ nguyên phiên bản dependency trong `Cargo.toml` / `package.json`.

---

## Technical Design

### 1. Backend Rust (`0` SQL migration)

1. **Sửa Studio Mode 2 Pattern Preview (`cms/crates/opendash-engine/src/storage/builder/read_and_preview/entry_builder_snapshot.rs` & `cms/crates/opendash-engine/src/storage/overrides/candidates/preview_finalize.rs`):**
   - Trong `preview_entry_builder_with_cache`: đọc `(_, bcp47_tag, dir)` qua `get_locale_bcp47_and_dir_in_conn(&mut *tx, Some(&current.locale))`.
   - Mở `pub(in crate::storage) fn finalize_preview_html_document` (trong `preview_finalize.rs` & re-export ở `overrides/candidates/mod.rs`).
   - Tại nhánh `type_key == "pattern"`: tạo `SeoView::for_noindex_page_with_dir`, thu thập `preview_enqueued_styles(..., EnqueueCondition::All, ...)` và bọc qua `finalize_preview_html_document` để trả về tài liệu `<!doctype html>` đầy đủ `<head>`, `#od-theme-tokens` và Tailwind assets mà **không bọc site header/footer**.
2. **Bổ sung `cms_version` vào `GET /api/admin/site-context` (`cms/crates/opendash-server/src/routes/dashboard.rs`):**
   - Trả `"cms_version": env!("CARGO_PKG_VERSION")` trong endpoint đã xác thực `site_context_get` (giữ nguyên `/api/health` không lộ version).

### 2. Admin Shell, Sidebar, Template Overrides & Utilities / Settings Navigation

1. **Sidebar Brand Version & Footer Sign Out (`AdminShell.tsx`, `AuthPanel.tsx`, `AuthSecurityForms.tsx`, `api/dashboard.ts`):**
   - `api/dashboard.ts`: thêm `cms_version?: string | null` vào `SiteContextSnapshot` cùng hàm `formatCmsVersionTag` (`"0.4.0"` → `"v0.4"`).
   - `AdminShell.tsx`: gắn `data-testid="sidebar-cms-version"` cạnh `{siteTitle}`, đặt nút `Sign out` (`id="auth-logout"`, `data-testid="sidebar-auth-logout"`) cạnh `a[data-testid="sidebar-profile-link"]` ở chân sidebar.
   - `AuthPanel.tsx`: gỡ `<AdminTopbarAccountMenu>` (`#user-panel`), giữ `<ToastBanner id="status" />`; xóa `AdminTopbarAccountMenu.tsx`.
2. **Gỡ tab ngang Utilities (`AdminToolsOutlet.tsx`):** Xóa `UTILITY_TAB_IDS`, `utilityTabs` và `<AdminTabs testId="utilities-subnav-tabs" />`.
3. **Gỡ chip `Related settings` (`GeneralSettingsPanel.tsx`, `ReadingSettingsPanel.tsx`, `PermalinkSettingsPage.tsx`, `HomeSeoPanel.tsx`, `ApiAuditLogPanel.tsx`, `AdminPrimitives.tsx`):** Xóa 4 `<nav aria-label={__('Related settings')}>` và xóa `ADMIN_RELATED_LINK_CLASS` sau khi chuyển `Full activity history` sang link chuẩn.
4. **Template Library — Phương án A (`AdminShellMenu.tsx`, `router.ts`, `ThemesPanel.tsx`, `ThemeTemplateOverridesTab.tsx`, `App.tsx`):**
   - Gỡ `Template library` khỏi menu `Appearance` trong `AdminShellMenu.tsx`.
   - `router.ts`: redirect `#/appearance/library` → `#/appearance/themes?tab=overrides` (giữ `?tab=patterns` → `#/patterns`), hỗ trợ `tab: 'overrides'` trong route `themes`.
   - Tách tab thứ 4 `"Template overrides"` ([ThemeTemplateOverridesTab.tsx](../../cms/admin/src/features/themes/ThemeTemplateOverridesTab.tsx)) gắn vào `ThemesPanel.tsx` và xóa `TemplateLibraryPage.tsx`.

### 3. Editor, Pagination & Theme Install ZIP UX

1. **Bỏ `SingleEditHeaderBar` & giữ `Discard changes` (`SingleEditWorkspace.tsx`, `PanelRegionRenderer.tsx`, `PublishBoxPanel.tsx`, `SingleEditHeaderBar.tsx`):**
   - Ngừng render `SingleEditHeaderBar` ở vùng `core:header_bar`; chuyển `single-edit-dirty-badge`, `single-edit-conflict-badge` và `Discard changes` (`single-edit-discard-btn`) vào `PublishBoxPanel.tsx`; giữ `SingleEditTrashedGuard` & `SingleEditTemplateSelector`.
2. **Bỏ `(vN)` khỏi save notice & nhãn UI:** Làm sạch ở `SingleEditWorkspace.tsx`, `useStudioMode2Actions.ts`, `StudioWorkspace.tsx`, `HomeSeoPanel.tsx`, `PatternEditorSidebar.tsx`, `EditorLayoutConfigurator.tsx`, `CustomOptionsPageView.tsx`, `OptionsPagesListPage.tsx`, `TaxonomyDefinitionsPage.tsx`, `TermEditPage.tsx`.
3. **Ô nhập số trang trong phân trang (`AdminPageJump.tsx`):**
   - Tạo component Style A `AdminPageJump` + `parsePageJumpTarget` (`<= 120` LOC) và áp dụng cho `EntryListPage.tsx`, `MediaLibraryPage.tsx`, `CommerceCustomersPage.tsx`, `CommerceOrdersPage.tsx`, `CommerceProductsPage.tsx`, `CommerceReviewsPage.tsx`.
4. **Form upload Theme ZIP (`UploadFileButton.tsx`, `ThemesPanel.tsx`):**
   - Mở rộng `UploadFileButton` với `appearance="field"` (giữ rule Style A không dùng `<input type="file">` thô ngoài danh sách cho phép) để hiển thị 1 ô chọn file `.zip` (`selectedFile` + tên file), checkbox `Activate after installation` và nút submit `Upload theme` (`data-testid="themes-upload-submit"`).

---

## Detailed Implementation Plan

### Target Files Create / Modify

| File | Action | Purpose & Symbols |
| :--- | :--- | :--- |
| `cms/crates/opendash-engine/src/storage/overrides/candidates/{mod.rs,preview_finalize.rs}` | Modify | Mở visibility & re-export `finalize_preview_html_document`. |
| `cms/crates/opendash-engine/src/storage/builder/read_and_preview/entry_builder_snapshot.rs` | Modify | Bọc nhánh `type_key == "pattern"` qua `preview_enqueued_styles` + `finalize_preview_html_document`. |
| `cms/crates/opendash-server/src/routes/dashboard.rs` | Modify | Trả thêm `"cms_version": env!("CARGO_PKG_VERSION")` trong `site_context_get`. |
| `cms/crates/opendash-server/tests/builder/studio_preview_api.rs` | Modify | Kiểm tra `POST /api/admin/entries/pattern/{id}/builder/preview` & `cms_version`. |
| `cms/admin/src/api/dashboard.ts` | Modify | Thêm `cms_version` vào `SiteContextSnapshot` và `formatCmsVersionTag`. |
| `cms/admin/src/shell/{AdminShell.tsx,AuthPanel.tsx,AdminShellMenu.tsx,router.ts,AdminTopbarAccountMenu.tsx}` | Modify / Remove | Sidebar badge `v0.4`, nút `Sign out`, gỡ `#user-panel`, redirect `#/appearance/library` → `#/appearance/themes?tab=overrides`. |
| `cms/admin/src/features/themes/{ThemesPanel.tsx,ThemeTemplateOverridesTab.tsx}` & `library/TemplateLibraryPage.tsx` | Modify / Create / Remove | Form ZIP 2 bước (`UploadFileButton appearance="field"` + `Upload theme`) & tab `"Template overrides"`. |
| `cms/admin/src/features/operations/AdminToolsOutlet.tsx` | Modify | Gỡ `utilities-subnav-tabs`. |
| `cms/admin/src/components/{AdminPrimitives.tsx,AdminPageJump.tsx,UploadFileButton.tsx}` | Modify / Create | Gỡ `ADMIN_RELATED_LINK_CLASS`, thêm `AdminPageJump` (`parsePageJumpTarget`) và `UploadFileButton` (`appearance="field"`). |
| `cms/admin/src/features/{system/GeneralSettingsPanel.tsx,settings/{ReadingSettingsPanel,PermalinkSettingsPage,ApiAuditLogPanel}.tsx,seo/HomeSeoPanel.tsx}` | Modify | Gỡ `Related settings` & `(vN)` save notice. |
| `cms/admin/src/features/{content/EntryListPage.tsx,media/MediaLibraryPage.tsx,commerce/Commerce*Page.tsx}` | Modify | Gắn `AdminPageJump`. |
| `cms/admin/src/features/editor/{PanelRegionRenderer.tsx,PublishBoxPanel.tsx,SingleEditHeaderBar.tsx,SingleEditWorkspace.tsx}` | Modify | Bỏ `SingleEditHeaderBar`, chuyển `Discard changes` & badges sang `PublishBoxPanel`, bỏ `(vN)`. |
| `cms/admin/src/features/{content/EditorLayoutConfigurator.tsx,options-pages/{CustomOptionsPageView,OptionsPagesListPage}.tsx,revisions/useStudioMode2Actions.ts,patterns/PatternEditorSidebar.tsx,taxonomy/{TaxonomyDefinitionsPage,TermEditPage}.tsx}`, `cms/admin/src/studio/StudioWorkspace.tsx` | Modify | Bỏ hậu tố revision `(vN)` khỏi thông báo lưu & nhãn UI. |
| `cms/l10n/{opendash.pot,vi.po}`, `cms/admin/scripts/{test-admin-navigation.mjs,test-settings-seo-style-a-sweep.mjs}`, `cms/scripts/*_e2e.py`, `cms/admin/src/*/README.md` | Modify | Đồng bộ i18n, docs, unit tests và E2E selectors. |

### Slice S01: Rust Backend — Sửa Studio Pattern Preview Full Document & `cms_version` Site Context
- **Dependencies:** Owner chốt spec (`Status: Approved`).
- **File Ownership:** `preview_finalize.rs`, `overrides/candidates/mod.rs`, `entry_builder_snapshot.rs`, `dashboard.rs`, `studio_preview_api.rs`.
- **Acceptance Criteria:** Pattern preview trả về `<!doctype html>`, `/assets/opendash-tailwind.css`, `#od-theme-tokens`, không chứa `<footer`; `GET /api/admin/site-context` trả `cms_version`.
- **Rollback:** Revert commit Slice S01 (`36b4b442`).

### Slice S02: Admin Shell, Sidebar Brand Version & Sign Out, Template Overrides, Gỡ Utilities Tabs & Related Chips
- **Dependencies:** Slice S01.
- **File Ownership:** `api/dashboard.ts`, `shell/*`, `AdminToolsOutlet.tsx`, `AdminPrimitives.tsx`, 4 màn Settings + `ApiAuditLogPanel.tsx`, `ThemeTemplateOverridesTab.tsx`, `ThemesPanel.tsx`, `App.tsx`, `AuthSecurityForms.tsx`.
- **Acceptance Criteria:** Sidebar có badge `v0.4` & nút `Sign out`, không còn `#user-panel`, `utilities-subnav-tabs`, `Related settings`, và `#/appearance/library` chuyển hướng sạch sang `#/appearance/themes?tab=overrides`.
- **Rollback:** Revert commit Slice S02 (`44bf31d5`).

### Slice S03: Editor Header Cleanup, Bỏ `(vN)` Notice, Page Jump Input & Theme ZIP Upload Form
- **Dependencies:** Slice S02.
- **File Ownership:** `AdminPageJump.tsx`, `UploadFileButton.tsx`, `ThemesPanel.tsx`, `EntryListPage.tsx`, `MediaLibraryPage.tsx`, `Commerce*Page.tsx`, `editor/*`, `useStudioMode2Actions.ts`, `StudioWorkspace.tsx`, `PatternEditorSidebar.tsx`, `HomeSeoPanel.tsx`, `EditorLayoutConfigurator.tsx`, `CustomOptionsPageView.tsx`, `OptionsPagesListPage.tsx`, `TaxonomyDefinitionsPage.tsx`, `TermEditPage.tsx`.
- **Acceptance Criteria:** Không render `single-edit-header-bar`, `Discard changes` & dirty/conflict badges nằm trong `PublishBoxPanel`, bỏ toàn bộ thông báo lưu `(vN)`, `AdminPageJump` hoạt động trên Content/Media/Commerce, `Themes` install dùng form 2 bước với `Upload theme`.
- **Rollback:** Revert commit Slice S03 (`d62cc741`).

### Slice S04: Docs, i18n Sync, Unit Tests, E2E Alignment & Kiểm chứng Tầng 1 + Browser E2E
- **Dependencies:** Slices S01–S03.
- **File Ownership:** `cms/admin/src/{shell,features,components}/README.md`, `cms/l10n/{opendash.pot,vi.po}`, `cms/admin/scripts/{test-admin-navigation.mjs,test-settings-seo-style-a-sweep.mjs}`, 10 file `cms/scripts/*_e2e.py`, `docs/designs/{admin-ui-fixes.md,SITEMAP.md}`.
- **Acceptance Criteria:** `check-i18n.mjs --strict` 0 lỗi, unit tests & Tầng 1 PASS, toàn bộ bộ Playwright Chrome E2E liên quan PASS, server review `18769` cập nhật binary mới và mở 1 Feature PR duy nhất.
- **Rollback:** Revert commit Slice S04.

### Verification Plan

1. **Tầng 0 (`S01`–`S03`):** `run-tests.py --check`, `npm --prefix cms/admin run typecheck`, `python3 cms/scripts/check_admin_style_a.py`.
2. **Tầng 1 (cuối `S04` sau khi sync `origin/main` 1 lần):** `check-tier1-fast.py`, `check_admin_style_a.py --self-test`, `typecheck`, `npm --prefix cms/admin run build`, `test:nav`, `test-settings-seo-style-a-sweep.mjs`, `check-i18n.mjs --strict`, `run-tests.py --changed`, `git diff --check`.
3. **Browser Playwright Chrome E2E:** `single_edit_and_terms_flow_e2e.py`, `shell_dashboard_media_contact_e2e.py`, `themes_plugins_safety_and_utilities_e2e.py`, `settings_seo_style_a_sweep_e2e.py`, `admin_sidebar_ia_e2e.py`, `auth_security_reset_2fa_sessions_e2e.py`, `core_blocks_v3_and_studio_route_e2e.py`, `studio_tailwind_and_blueprint_import_e2e.py`, `studio_ux_polish_e2e.py`, `patterns_inline_editor_e2e.py`, `cms_i18n_completeness_e2e.py`.
4. **Kiểm chứng trực tiếp UI cho Owner:** Rebuild binary debug mới nhất, khởi động lại server cô lập port `18769` trên `/private/tmp/opendash-admin-ui-review`.
