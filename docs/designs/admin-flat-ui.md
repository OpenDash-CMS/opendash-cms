# Đặc tả Thiết kế: Chuẩn hóa Giao diện Admin Phẳng (Bỏ Kiểu Box Lồng Toàn Admin — Style A v1.1)

- **Slug:** `admin-flat-ui`
- **Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
- **Date:** 2026-12-13
- **Author:** Orion / Elephant (Antigravity)
- **Baseline:** `main` @ `a0adabe0`
- **Worktree & Branch:** Giữ nguyên worktree `orion-admin-ui-fixes` và nhánh `feat/admin-ui-fixes` (theo chỉ thị Owner ngày 2026-12-13 để tận dụng cache build Rust `.cargo-target-orion`)
- **Migrations:** `0` SQL migrations · **Dependencies:** `0` new Cargo crates or npm packages
- **Approved By:** Owner
- **Approval Evidence:** Owner approved artifact `admin-flat-ui.md` on 2026-12-14
- **Goldfish Review:** Round 1 hoàn tất bởi `egm-codebase-details` (`c4568d1c`); 1 Blocker + 3 Major + 3 Minor + 1 Nit đã được xử lý trước khi triển khai `S01`–`S05`.

---

## 1. Bối cảnh & Kiểm kê Thực tế (Baseline Audit)

Khi kiểm tra màn hình **Settings → Homepage & reading** (`#/settings/reading`), Owner chỉ ra hiện tượng bọc từng nhóm field (`Homepage`, `Posts page`) bên trong các hộp xám có viền (`rounded-xl border border-zinc-200 bg-zinc-50/50 p-4`), tạo cảm giác **"box lồng trong box"** nặng nề vì bản thân trang Settings đã nằm sẵn trong khung trắng `.od-admin-card` của [AdminShell.tsx](../../cms/admin/src/shell/AdminShell.tsx).

Kiểm kê toàn bộ `cms/admin/src/**/*.tsx` tại nền `main` @ `a0adabe0`:

- **Component `<AdminSubPanel>`** ([AdminPrimitives.tsx](../../cms/admin/src/components/AdminPrimitives.tsx)): **63 file / 90 box** đang render cứng `rounded-xl border border-zinc-200 bg-zinc-50/60 p-4` (cùng **41 caller** truyền override `border`, `bg-white`, `p-3`/`p-4`/`p-5`).
- **Box `rounded-xl border border-zinc-200` viết tay** trong các route đã có `.od-admin-card`: trải trên **Settings**, **Taxonomy**, **Options Pages**, **Tools/Media Reconcile**, **Hub Publisher**, **Users**, **Plugins**, **Themes**, **Updates**, **System Status**, **SEO** và **Commerce**.
- **2 nhãn version nội bộ còn sót:** [ReadingSettingsPanel.tsx](../../cms/admin/src/features/settings/ReadingSettingsPanel.tsx) (`Version {{version}}`) và [PermalinkSettingsPage.tsx](../../cms/admin/src/features/settings/PermalinkSettingsPage.tsx) (`Version {{version}} · Unsaved` / `Synced`).

---

## 2. Hợp đồng Mới: Style A v1.1 — Flat-First Inside `.od-admin-card`

1. **Nguyên tắc mặc định ([ADMIN_UI_STYLE_A.md](../contracts/ADMIN_UI_STYLE_A.md)):**
   - Trong các route đã bọc `.od-admin-card` (`contact`, `taxonomy`, `themes`, `commerce`, `plugins`, `users`, `profile`, `tools`, `content-structure`, `options-page`, `plugin-page`, `settings`), không bọc box quanh form, `<select>`, field, nhóm cài đặt hay danh sách con.
   - Tách phân đoạn bằng khoảng trắng `space-y-6` + đường kẻ ngang mảnh `border-t border-zinc-200 pt-5`.
   - Danh sách dọc (`ThemeTemplateOverridesTab`, `InstalledPluginCard`, `PackageUpdatesList`, `TaxonomyDefinitionsPage`, `TaxonomyTermCard`, `OptionsPagesListPage`, `CommerceReviewsPage`) chuyển sang danh sách phẳng `divide-y divide-zinc-200 border-t border-zinc-200`; dòng đang chọn dùng token `bg-od-accent-soft/20` (bỏ `bg-blue-50/50`).
   - Dải chỉ số KPI (`CommerceOverviewPage`, `ReconcilePanel`, `SearchIndexToolsPanel`, `HubPublisherPage`) dùng dải thống kê phẳng `border-y border-zinc-200 divide-y lg:divide-y-0 lg:divide-x divide-zinc-200`.
2. **Nâng cấp `<AdminSubPanel>` (`AdminPrimitives.tsx`):**
   - Thêm prop `divider?: boolean` (mặc định `true`):
     - `divider = true`: `m-0 min-w-0 border-0 border-t border-zinc-200 bg-transparent px-0 pb-0 pt-5`
     - `divider = false`: `m-0 min-w-0 border-0 bg-transparent p-0`
   - Truyền `divider={false}` ở các grid nhiều cột, bên trong modal (`RedirectFormModal`) hoặc phân đoạn đầu tab/section ngay dưới heading/tabs; tách card theme có screenshot thumbnail (`InstalledThemesTab.tsx`) ra khỏi `<AdminSubPanel>` ngay ở `S01`.
3. **Settings Polish (`ReadingSettingsPanel`, `PermalinkSettingsPage`, `PermalinkDraftPreview`, `MultilingualSettingsPage`, `LanguagePacksPanel`):**
   - Tại `#/settings/reading`, bỏ 2 hộp xám quanh `Homepage` & `Posts page`; đặt `<select>` và ô tìm kiếm `reading-page-search` / `reading-posts-page-search` (luôn hiển thị inline) trên 1 hàng gọn (`sm:grid-cols-[minmax(0,1fr)_13rem]`), ngăn cách hai mục bằng `border-t border-zinc-200 pt-5`, và gỡ bỏ `Version {{version}}`.
   - Tại `#/settings/permalinks`, làm phẳng thẻ CPT/taxonomy base, vùng `permalink-live-preview` / `permalink-server-preview` và đổi nhãn trạng thái sang `Unsaved changes` / `Synced` (không còn `Version {{version}}`).
4. **File-Level Allowlist & Linter ([check_admin_style_a.py](../../cms/scripts/check_admin_style_a.py)):**
   - Giữ khung hợp lệ theo Allowlist exact-path cho các route trên nền canvas `#fafafa` (`dashboard/`, `media/` trừ `MediaVariantsRegenerateCard.tsx`, `patterns/`, `editor/`, `cloud-library/`, `EntryListPage.tsx`, `EntryListMobileCards.tsx`, `ProductCommerceCard.tsx`, `TermPicker.tsx` chế độ `cards`), trang standalone (`OAuthAuthorizePage.tsx`, `AuthSecurityForms.tsx`), khung cuộn `<table>` (`overflow-x-auto` + `<table>`), sticky save bar (`FieldGroupEditorPage.tsx`), thẻ Theme có screenshot (`InstalledThemesTab.tsx`), SERP mockup (`HomeSearchPreview.tsx`), và khung IDE code/diff (`theme-editor/`, `PluginCodeEditor.tsx`, `revisions/`).
   - Quét mọi thẻ JSX mở (`div`, `section`, `article`, `form`, `fieldset`, `aside`, `details`, `li`, `ul`, `p`) trong `cms/admin/src/features/**` ngoài Allowlist để chặn `rounded-xl` + `border-zinc-200`/`border-od-accent` ở mức strict **0 ngoại lệ**.

---

## Detailed Implementation Plan

### Slice S01: Primitive Flat-First, Hợp đồng Style A v1.1, Linter Guard & Tách Theme Card

- **Dependencies:** Owner chốt đặc tả (`Status: Approved`).
- **File Ownership:** `docs/contracts/ADMIN_UI_STYLE_A.md`, `cms/admin/src/components/{AdminPrimitives.tsx,README.md}`, `cms/admin/src/features/themes/InstalledThemesTab.tsx`, `cms/scripts/check_admin_style_a.py`.
- **Acceptance Criteria:** `<AdminSubPanel divider?: boolean>` phẳng mặc định, `InstalledThemesTab` giữ khung thẻ theme thumbnail, Style A v1.1 & `--self-test` pass.
- **Rollback:** Revert commit Slice S01 (`fbc5342d`).

### Slice S02: Settings, System, SEO & Email Flat Redesign + Gỡ `Version`

- **Dependencies:** Slice S01.
- **File Ownership:** `cms/admin/src/features/settings/{ReadingSettingsPanel,PermalinkSettingsPage,PermalinkDraftPreview,MultilingualSettingsPage,LanguagePacksPanel,ApiMcpSettingsPage,ApiTokensPanel}.tsx`, `cms/admin/src/features/system/SystemStatus.tsx`, `cms/admin/src/features/seo/{HomeSeoPanel,RobotsFields,SitemapSettings,MetadataDefaults}.tsx`, `cms/admin/src/features/contact/EmailProviderFields.tsx`, `cms/scripts/check_admin_style_a.py`.
- **Acceptance Criteria:** Toàn bộ màn hình Settings/SEO/SystemStatus dùng bố cục phẳng, giữ nguyên `reading-page-search`/`reading-posts-page-search` hiển thị inline, bỏ nhãn `Version {{version}}`, `check-i18n.mjs --strict` và `check_admin_style_a.py` pass.
- **Rollback:** Revert commit Slice S02 (`fd0b317d`).

### Slice S03: Users, Tools/Operations, Media Reconcile, Themes, Plugins & Updates

- **Dependencies:** Slice S01.
- **File Ownership:** `cms/admin/src/features/users/{AuthSecurityPolicyCard,UsersPanel,ProfileTwoFactorTab}.tsx`, `cms/admin/src/features/operations/{BackupsPanel,ReconcilePanel,RedirectFormModal,RestoreJobResult,RestorePanel,SearchIndexToolsPanel}.tsx`, `cms/admin/src/features/media/MediaVariantsRegenerateCard.tsx`, `cms/admin/src/features/themes/{ThemesPanel,ThemeBlueprintImportSection,ThemeFunctionsSection,ThemeOptionsForm,ThemeTemplateOverridesTab}.tsx`, `cms/admin/src/features/plugins/{DeclarativePluginUi,InstalledPluginCard,PluginInstalledTab,PluginLogsTab,PluginsPanel}.tsx`, `cms/admin/src/features/updates/{CoreUpdateNoticeCard,PackageUpdatesList}.tsx`, `cms/scripts/check_admin_style_a.py`.
- **Acceptance Criteria:** Bỏ box ZIP trên `ThemesPanel`, `divide-y` cho Overrides/Plugins/Updates, dải KPI phẳng cho `ReconcilePanel`/`SearchIndexToolsPanel`, `<AdminAlert>` cho Safe mode trong `RestorePanel`, `MediaVariantsRegenerateCard` phẳng.
- **Rollback:** Revert commit Slice S03 (`7a05da98`).

### Slice S04: Content Structure, Field Groups, Options, Taxonomy, Contact, Hub & Commerce + Strict Lock

- **Dependencies:** Slice S01.
- **File Ownership:** `cms/admin/src/features/content/{ContentTypeForm,ContentTypeGeneralPanel,ContentTypeRetainedTrashPanel,ContentTypeSchemaSettings,EditorLayoutConfigurator,EditorLayoutSubgroups,QuickEditTaxonomyChecklist}.tsx`, `cms/admin/src/features/field-groups/FieldGroupEditorPage.tsx`, `cms/admin/src/features/options-pages/{CustomOptionsPageView,OptionsPageFormCard,OptionsPagesListPage}.tsx`, `cms/admin/src/features/shared/OwnerOptionsForm.tsx`, `cms/admin/src/features/taxonomy/{TaxonomyDefinitionsPage,TaxonomyEditorPanel,TaxonomyPage,TaxonomySettingsPanel,TaxonomyTermCard,TermEditPage,TermPicker,TermSeoFields}.tsx`, `cms/admin/src/features/contact/ContactMessageDrawer.tsx`, `cms/admin/src/features/hub/HubPublisherPage.tsx`, `cms/admin/src/features/commerce/{CommerceCustomersPage,CommerceInventoryPage,CommerceOrderDetailPage,CommerceOrdersPage,CommerceOverviewPage,CommerceProductsPage,CommerceReviewsPage,CommerceToggleCard}.tsx`, `cms/scripts/check_admin_style_a.py`.
- **Acceptance Criteria:** Làm phẳng toàn bộ phần còn lại, `ContentTypeRetainedTrashPanel` giữ `<AdminSubPanel as="section">`, `TermPicker` dùng `<AdminAlert tone="warning">` cho unknown IDs, `CommerceOverviewPage` & `HubPublisherPage` dùng dải KPI phẳng, `FROZEN_NESTED_BOX_FILES` rỗng (**0 ngoại lệ**), 600 LOC / `loc-baseline.json` pass.
- **Rollback:** Revert commit Slice S04 (`d913ba51`).

### Slice S05: Spec Docs, Full Tier 1, Chrome Playwright E2E & Live Review Refresh

- **Dependencies:** Slices S02, S03, S04.
- **File Ownership:** `docs/designs/{admin-flat-ui.md,SITEMAP.md}`, `cms/admin/src/features/README.md`, `cms/scripts/*_e2e.py` (nếu có assertion cần chỉnh).
- **Acceptance Criteria:** Đăng ký spec vào `SITEMAP.md`, `check-tier1-fast.py` + `npm run build` + `run-tests.py --changed` + Chrome Playwright E2E pass trên Desktop `1440×900` & Mobile `390×844` với `scrollWidth <= innerWidth`, làm mới server review `18769` và mở 1 Feature PR.
- **Rollback:** Revert commit Slice S05.

---

### Verification Plan

1. **Tầng 0 (`S01`–`S04`):** `npm --prefix cms/admin run typecheck`, `python3 cms/scripts/check_admin_style_a.py --self-test`, `python3 cms/scripts/check_admin_style_a.py`, `python3 cms/scripts/check-standards.py`.
2. **Tầng 1 (cuối `S05`):** `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`, `npm --prefix cms/admin run test:nav`, `node --test cms/admin/scripts/test-settings-seo-style-a-sweep.mjs`, `python3 cms/scripts/check-tier1-fast.py`, `cargo build --manifest-path cms/Cargo.toml --bin opendash`, `python3 cms/scripts/run-tests.py --changed`.
3. **Browser Playwright Chrome E2E:** `settings_seo_style_a_sweep_e2e.py`, `themes_plugins_safety_and_utilities_e2e.py`, `shell_dashboard_media_contact_e2e.py`, `single_edit_and_terms_flow_e2e.py`, `admin_sidebar_ia_e2e.py`, `auth_security_reset_2fa_sessions_e2e.py`, `commerce_core_e2e.py`, `acf_content_structure_e2e.py`, `admin_ops_ux_e2e.py`, `admin_i18n_multilingual_e2e.py`, `official_update_center_e2e.py`.
4. **Kiểm chứng trực tiếp UI cho Owner:** Làm mới server review cô lập `OPENDASH_SITE_ROOT=/private/tmp/opendash-admin-ui-review` trên port `18769`.

---

## 3. Owner Review Polish (`FB-01` – `FB-19`)

Sau khi Owner kiểm tra trực tiếp Admin UI trên nhánh `feat/admin-ui-fixes`, toàn bộ 19 góp ý tinh chỉnh giao diện & kiến trúc thông tin (IA) được bổ sung vào cùng PR để hợp nhất một lần vào `main`:

- **SEO & Redirects (`FB-01`, `FB-02`):** Thay tab `Homepage` trong SEO bằng tab `General` mới chứa công tắc `Allow search engines to index the website`, trạng thái `robots.txt` và banner cảnh báo homepage `noindex` có nút gỡ nhanh; đổi route chuẩn sang `#/seo`, `#/redirects`, `#/redirects/404-log` (giữ soft redirect từ `#/settings/seo`, `#/tools/redirects`, `#/tools/404-log`).
- **General Settings & Reading (`FB-03`, `FB-04`):** Gộp `Public origin` và `Content Language` vào `#/settings/general` chia 3 `<AdminSubPanel>` gọn (`Site identity & domain`, `Language`, `Date & time`); bỏ `Homepage & reading` khỏi menu Settings (soft redirect `#/settings/reading` → `#/studio/reading`).
- **Themes, Plugins & Layout Toàn trang (`FB-05`–`FB-08`, `FB-10`, `FB-19`):** Card Themes bố cục 3 cột trên desktop với menu `⋯` gom các thao tác phụ (`Theme Code`, `Reload from Disk`, `Update`, `Delete`); bỏ giới hạn `max-width: 1440px` trên `.od-page-container` (giữ `max-w-3xl` trên form); bỏ `eyebrow` & `description` ở `AdminPageHeader`; đổi nhãn `Install new theme` / `Install new plugin`; bỏ viền trái ở submenu sidebar đang mở.
- **Topbar & Header Đồng nhất (`FB-09`):** Gỡ breadcrumb và `<h1>` khỏi topbar trên cùng, căn `View site ↗` gọn về góc trái và dùng `<AdminPageHeader>` trực tiếp trên trang nội dung (kể cả `EntryListPage`).
- **Commerce IA & Trình soạn Sản phẩm (`FB-11`–`FB-16`):**
  - `Settings → Commerce` (`#/settings/commerce`) luôn hiển thị trong Settings làm công tắc Bật/Tắt module (`CommerceModuleSettingsPage`) kèm nút chuyển nhanh sang Store settings.
  - Đưa `Attributes` thành submenu `Commerce → Attributes` (`#/commerce/attributes`); tách Store settings (`#/commerce/settings`) thành 4 tab (`General`, `Products`, `Payments`, `Shipping`) với chỉ báo dirty theo tab và 4 trường VietQR mở có điều kiện.
  - Bỏ card bọc ngoài danh sách Sản phẩm (`#/commerce/products`) để thống nhất bố cục với các màn hình CPT; tách `Product gallery` sang sidebar dưới ảnh đại diện (`ProductGallerySidebarCard`); tổ chức lại `ProductCommerceCard` thành hộp `Product data` dạng tab (`Pricing`, `Inventory`, `Variants`, `Shipping & Digital`, `Attributes`).
- **Taxonomy & Media Toolbar (`FB-17`, `FB-18`):** Đảo cột form Taxonomy sang trái (`taxonomy-form-column`) và danh sách sang phải (`taxonomy-list-column`); đưa nút thao tác Media lên `<AdminPageHeader>` và gộp bộ lọc loại media (`media-kind-filter`) cùng hàng với ô tìm kiếm & sắp xếp.
