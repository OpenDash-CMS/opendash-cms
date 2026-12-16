# Cải tổ IA, An toàn Dữ liệu & Hoàn thiện UX cho Các Màn Hình Cài Đặt (`settings-ia-and-ux-polish`)

- **Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
- **Date:** 2026-12-13
- **Author:** Orion / Elephant (Antigravity)
- **Baseline:** `main` @ `fe9b0748`
- **Approved By:** Owner
- **Approval Evidence:** Owner approved artifact `settings-ia-and-ux-polish.md` (2026-12-13)
- **Goldfish Review:** Round 1 (`egm-codebase-details` + `egm-implementation-readiness` · 2026-12-13 · baseline `fe9b0748` — 3 Blockers & 6 Majors resolved)
- **Migrations:** `0` SQL migrations · **Dependencies:** `0` new Cargo crates or npm packages
- **Feature Branch:** `feat/settings-ia-and-ux-polish`
- **Target Repo Path:** `docs/designs/settings-ia-and-ux-polish.md` (đăng ký vào [`SITEMAP.md`](SITEMAP.md))

---

## Overview

Đặc tả này triển khai **Phương án B** sau đợt rà soát thực chiến toàn bộ 8 màn hình **Settings** (`#/settings/{general,reading,permalinks,multilingual,smtp,api,commerce,seo}` và `#/commerce/settings`) trên `main` (`fe9b0748`), gồm cả 4 cải tổ Kiến trúc Thông tin (IA) và toàn bộ sửa lỗi P1/P2/P3 về an toàn dữ liệu, giao diện Style A và bản địa hóa (`en` / `vi`), không cần SQL migration và không phá hợp đồng API công khai:

1. **Cải tổ IA-1 — Tách tab `Security` (`Bảo mật`) khỏi `General settings`:** Tổ chức `#/settings/general` thành 3 tab rõ ràng (`General` · `Public & indexing` · `Security`), hỗ trợ deep-link `?tab=general|public|security` và alias `#/settings/security` → `#/settings/general?tab=security`. Đưa `GeneralSecurityPolicyFields` (CSP công khai, Unfiltered HTML) và `AuthSecurityPolicyCard` (chính sách 2FA) sang tab `Security` dùng chung khung rộng `max-w-3xl` theo phạm vi toàn trang (global), tách rõ `dirty` và payload giữa Tab 1 và Tab 3, đồng thời bổ sung `Reload` thật + xử lý `412` (`preserveDraft`) cho `AuthSecurityPolicyCard`.
2. **Cải tổ IA-2 — Thống nhất tên gọi `Reading` & liên kết Studio:** Đồng bộ `Homepage & reading` (`vi`: `Trang chủ & Đọc`) trên sidebar, breadcrumb/tiêu đề (`getAdminSubLabel`, `ReadingSettingsPanel`) và các chip `Related settings`; trỏ chip Studio trên `ReadingSettingsPanel` thẳng tới `#/studio/reading` và bổ sung highlight sidebar cho `route.studioPanel === 'reading'`.
3. **Cải tổ IA-3 — Khử trùng lặp điểm vào & đồng bộ nhãn Commerce Settings:** Khi Commerce tắt (`commerceEnabled === false`), hiển thị ở `System → Settings → Commerce` (`#/settings/commerce`). Khi Commerce bật (`commerceEnabled === true`), ẩn mục con trùng ở `Settings` (giữ `Content → Commerce → Store settings` tại `#/commerce/settings`), vẫn giữ `#/settings/commerce` hoạt động tại chỗ không remount nhưng highlight đúng menu cha `commerce` (truyền `commerceEnabled = false` mặc định trong `resolveSelectedNavHash`), và đồng bộ `eyebrow` + tiêu đề ngữ cảnh (`Store settings`).
4. **Cải tổ IA-4 — Chống màn hình trắng ở `#/settings/<không-tồn-tại>`:** Kiểm tra whitelist sub-route hợp lệ trong `router.ts` (`sub: 'invalid'` cho route lạ). Editor vẫn bị chặn `403`, còn Admin nhận tiêu đề `"Settings page not found"` trên topbar/breadcrumb + giao diện `<AdminEmptyState>` kèm nút quay về `#/settings/general`.
5. **Nhóm sửa lỗi P1 & UX/i18n (Commerce, General, Permalinks, Reading, Multilingual, API & MCP):**
   - **Commerce (`CommerceSettingsPage` & `CommerceAttributes`):** Định nghĩa `ShippingZoneDraft` có `countriesInput: string` cho UI và strip sạch trước khi gửi API (`#[serde(deny_unknown_fields)]`), tính `dirty` từ danh sách đã parse ngay cả khi chưa blur; nối `dirty` guard cho cả `#/settings/commerce` và `#/commerce/settings`; tách `loadError` + nút `Retry` (hết kẹt loading vĩnh viễn); thêm `Discard`, `Reload`, xử lý xung đột `412`, `useAdminSaveShortcut`, khóa Save khi clean, cập nhật `savedSnapshot` trực tiếp từ response (không gọi `load()` làm mất thông báo vừa lưu), báo lỗi từng phần rõ nếu shipping zones fail sau khi settings chính lưu xong; hoàn thiện UI/locale và thông báo lưu cho `CommerceAttributes` + `ProductAttributes` (truyền `localeState` / `preferredLocale` từ `App.tsx` & `SingleEditWorkspace.tsx`, lọc entry rỗng trước khi save).
   - **Site Context & Pre-login `401` (`useSiteTimezone` + `AdminShell`):** Chuyển `useSiteTimezone` từ `/api/admin/settings/general` sang `/api/admin/site-context` (`require_session`), chặn chạy khi chưa đăng nhập (`authenticated === false` từ `AdminShellContext`), xử lý race bằng `cacheEpoch` + dọn cache ngay trong `clearSignedInIdentity()`, và thêm pub/sub làm mới cache để đổi `site_title` / `timezone` trong General (default locale) cập nhật ngay thương hiệu góc trái sidebar + trình soạn thảo không cần F5.
   - **Permalinks & Reading & Language Packs & API/MCP:** `PermalinkSettingsPage` tự tải lại `Current server URLs` (có serial guard) sau khi lưu thành công và sửa lời nhắc confirm sai khi check `412` / discard; `ReadingSettingsPanel` thêm nút `"Check latest version (keep draft)"` đang bật ngay trong banner `412` khi `saved.version === baseVersion`; `LanguagePacksPanel` tái sử dụng `enumLabel(dom.scope)` + map `embedded_core` / `package_bundled` / `site_override` / `dev_overlay` sang nhãn đã dịch; đồng bộ badge `Revoked` + cảnh báo scope `admin` giữa `ApiTokensPanel` và `OAuthAppsPanel`; dùng chung `ADMIN_RELATED_LINK_CLASS` từ `AdminPrimitives.tsx`.

---

## The Problem

Các vấn đề đã xác minh trực tiếp trên mã nguồn (`main` @ `fe9b0748`) và tái hiện trên Chrome thật (`1440×900` & `390×844`, `en` & `vi`):

| Nhóm | Bằng chứng nguồn (`fe9b0748`) | Tác động thực tế |
| :--- | :--- | :--- |
| **IA-1: Tab General quá tải, lệch rộng & 2FA reload giả** | `GeneralSettingsPanel.tsx:219-366`, `GeneralSecurityPolicyFields.tsx:6-8,25-88`, `AuthSecurityPolicyCard.tsx:60-68,78-115` | Tab `General` chứa 5 nhóm rời nhau; `GeneralSecurityPolicyFields` bị co `max-w-xl` (`576px`) trong khi các ô khác & thẻ 2FA là `max-w-3xl` (`768px`); chuyển `LocaleTabs` sang ngôn ngữ phụ làm khóa CSP/HTML trong khi 2FA ở dưới vẫn mở; `Reload from server` tăng `authResetSignal` chỉ reset state cũ chứ không gọi `load()`; `AuthSecurityPolicyCard` thiếu nút `Reload` và luồng riêng cho `412`; text dùng `...` ASCII (`L114`). |
| **IA-2: Lệch tên màn Reading & thiếu highlight Studio** | `AdminShellMenu.tsx:264,357,407,518-528`, `ReadingSettingsPanel.tsx:379,383`, `GeneralSettingsPanel.tsx:216`, `PermalinkSettingsPage.tsx:358`, `HomeSeoPanel.tsx:226` | 4 biến thể tên gọi (`Homepage & reading`, `Homepage & posts`, `Homepage and posts page`, `Homepage and reading` + `Trang chủ và đọc` vs `Trang chủ & Đọc`); link Studio trỏ `#/studio` thay vì `#/studio/reading`; `resolveSelectedNavHash` thiếu case `studioPanel === 'reading'`. |
| **IA-3: Trùng 2 điểm vào Commerce Settings** | `AdminShellMenu.tsx:188,362,448-454,481-537`, `AdminSettingsOutlet.tsx:123-130`, `CommerceOutlet.tsx:87-95`, `CommerceSettingsPage.tsx:130-134` | Khi Commerce bật, sidebar có 2 mục mở cùng component (`#/commerce/settings` và `#/settings/commerce`) gây trùng trong Command Palette; `#/commerce/settings` vẫn gắn `eyebrow="Settings"` và tiêu đề `"Commerce Settings"` thay vì `"Store settings"`. |
| **IA-4: Route Settings không tồn tại ra card trắng** | `router.ts:434-468`, `AdminSettingsOutlet.tsx:132`, `AdminBreadcrumbs.tsx:81-87` | `#/settings/nonexistent` parse `view: 'settings', sub: 'nonexistent'` và render `null`, hiện khung `.od-admin-card` rỗng `0` ký tự trên Chrome. |
| **P1-1: Commerce `Country codes` nuốt dấu phẩy** | `CommerceSettingsPage.tsx:398-405`, `shipping.rs:62-73` | Input bind `z.countries.join(', ')`, xóa rỗng tự biến thành `"*"`, gõ `"VN"` + `", US"` bị thành `"VNUS"`; backend `ShippingZoneInput` có `#[serde(deny_unknown_fields)]` nên cần tách draft UI và strip trước khi gửi. |
| **P1-2: Commerce thiếu dirty guard, Retry, Discard & `412`** | `useAdminDirtyNavigation.ts:6-26,123-126`, `AdminSettingsOutlet.tsx:123-130`, `CommerceOutlet.tsx:87-95`, `CommerceSettingsPage.tsx:87-118,517-525` | Chuyển trang khi đang sửa Commerce không hỏi xác nhận (`unsaved-leave-dialog` không hiện); `loading \|\| !settings` kẹt màn hình loading mãi nếu API lỗi; Save bật sẵn kể cả lúc chưa sửa; chưa xử lý `412` hay báo trạng thái lưu một phần nếu `putCommerceShippingZones` thất bại sau `putCommerceSettings`; toggle Commerce gọi `load()` dễ mất nháp chưa lưu. |
| **P1-3: `CommerceAttributes` hardcode `'vi'` & UI thô** | `CommerceAttributes.tsx:15-110`, `ProductCommerceCard.tsx:18-27,265`, `SingleEditWorkspace.tsx:1133-1141`, `attributes.rs:43-49,84-88` | Mặc định `locale = 'vi'` (kể cả trên site EN) và `ProductAttributes` đọc cứng `labels.vi`; label thô không chuẩn Style A; không có nút xóa dòng giá trị mới thêm; không báo đã lưu; nút `Save` disabled âm thầm; backend từ chối entry `""` trong `labels` và trả `404` khi Commerce đang tắt. |
| **P1-4: Permalinks mất `Current server URLs` sau khi lưu & prompt sai** | `PermalinkSettingsPage.tsx:164-191,288,381,552` | Lưu thành công gọi `setExamples([])` không tải lại → mất danh sách ví dụ URL hiện có; `Check latest version` (`L381`) và `Discard changes` (`L552`) hỏi sai `"Discard unsaved changes and reload?"`. |
| **P1-5: Reading `412` banner vô hiệu hóa chính nút khôi phục** | `ReadingSettingsPanel.tsx:285-288,403-418` | Sau `412` từ save, `saved.version === baseVersion`, khiến nút `"Use this draft with the latest server version"` bị disabled mà banner không có nút fetch bản mới. |
| **P1-6: `401` pre-login & stale sidebar brand title** | `useSiteTimezone.ts:1-48`, `AdminShell.tsx:124-131,147,323-324`, `App.tsx:347-350,413-425`, `dashboard.rs:51-67` | Editor ẩn trong DOM gọi `getGeneralSettings()` (`/api/admin/settings/general`) ngay khi chưa đăng nhập gây `401` (và `403` với Editor), đồng thời cache `cachedSiteTimezone` vĩnh viễn; lưu `site_title` ở General không cập nhật tiêu đề góc trên-trái sidebar cho tới khi F5. |
| **P2/P3: Language Packs raw enum, API/MCP badge lệch, chip lặp** | `LanguagePacksPanel.tsx:158,210,218,245`, `ApiTokensPanel.tsx:26,189-191`, `OAuthAppsPanel.tsx:92,99-103`, `HomeSeoPanel.tsx:224-228` | Bảng Language Packs in thô `embedded_core`, `package_bundled`, `core`; `OAuthAppsPanel` dùng `danger` cho `Revoked` và thiếu `warning` cho scope `admin`; các màn lặp class chip `Related settings` khác màu chữ. |

---

## Goals

- **G1 — IA sạch & trực quan hơn:** Tách tab `Security` (`General / Public & indexing / Security` với deep-link `?tab=...` + `#/settings/security`), đồng nhất tên gọi `Homepage & reading` (`Trang chủ & Đọc`) + liên kết `#/studio/reading`, loại bỏ trùng lặp mục `Commerce` trong sidebar khi Commerce bật + đặt tiêu đề đúng ngữ cảnh, và hiển thị màn `Settings page not found` thân thiện thay cho card trắng.
- **G2 — An toàn dữ liệu & chống mất công:** Khắc phục triệt để bug gõ mã quốc gia ở Commerce, nối `dirty` navigation guard + `Ctrl/Cmd+S` + `Discard` + `Reload` + `Retry` + xử lý `412` đầy đủ cho Commerce và `AuthSecurityPolicyCard`; giữ/tải lại `Current server URLs` ở Permalinks; sửa banner `412` ở Reading; chuẩn hóa `CommerceAttributes`.
- **G3 — Không còn `401`/`403` thừa & đồng bộ site context live:** `useSiteTimezone` dùng `/api/admin/site-context`, chỉ chạy sau khi đăng nhập hợp lệ, xóa cache ngay khi `401`/đăng xuất/đổi tài khoản, và tự làm mới cùng sidebar `siteTitle` ngay khi Admin lưu General settings (default locale).
- **G4 — Nhất quán Style A & bản địa hóa chuẩn:** Sạch `snake_case` enum ở `LanguagePacksPanel`, đồng bộ badge ở `API & MCP`, đồng bộ `ADMIN_RELATED_LINK_CLASS`, toàn bộ file mới/sửa giữ `<= 600` LOC (`App.tsx <= 868`, `SingleEditWorkspace.tsx <= 1342`), đạt `check-tier1-fast.py` và `check-i18n.mjs --strict`.

---

## Non-Goals

- **Không thêm SQLite migration mới (`0` SQL changes)** và không thay đổi JSON contract bắt buộc của Backend (`settings.rs`, `admin_settings.rs`, `admin_orders.rs`, `l10n.rs`). Lưu nháp `General` / `SMTP` / `SEO` vào RAM vượt qua `401` hoặc chuyển đổi toàn bộ câu lỗi tiếng Việt hardcode trong Rust Backend (`settings.rs`, `admin_settings.rs`) sang `i18n` catalog để ở một đợt riêng (giảm rủi ro phạm vi PR).
- **Không đổi `CommerceSettingsPage` backend sang gộp 1 endpoint cho settings + shipping zones:** Vẫn dùng `putCommerceSettings` (có `If-Match`) + `putCommerceShippingZones` như hiện tại, nhưng Frontend xử lý đúng `412`, bẩn/sạch, và thông báo lỗi từng phần rõ ràng nếu bước 2 thất bại.

---

## Critical User Journeys (CUJs)

### CUJ-01: Quản trị chung, Bảo mật & Cập nhật thương hiệu tức thì (`#/settings/general`)
- **Given** Admin mở `#/settings/general` (hoặc đi theo `#/settings/security` / `#/settings/general?tab=security`),
- **When** Admin chuyển giữa 3 tab `General`, `Public & indexing`, `Security`, sửa `Website title` ở `General` rồi lưu, hoặc chuyển sang tab `Security` để chỉnh `Public Content Security Policy`, `Unfiltered HTML policy`, hoặc `Two-factor authentication policy (2FA)`,
- **Then** tên website góc trên-trái sidebar và múi giờ trong các editor cập nhật ngay không cần F5; toàn bộ trường nhập ở cả 3 tab thẳng hàng `max-w-3xl`; tab `Security` hiển thị các chính sách toàn site mà không bị khóa khi tab `General` đang mở ngôn ngữ nội dung phụ; Tab 1 không giữ nháp/gửi trường bảo mật (và ngược lại Tab 3 không làm bẩn hay ghi đè Tab 1); bấm `Reload from server` ở `General` hoặc `Reload` trên `AuthSecurityPolicyCard` gọi lại API mới nhất và xử lý `412` (`preserveDraft`) kèm nút khôi phục; chấm báo `dirty` trên từng tab chỉ báo đúng tab có thay đổi.

### CUJ-02: Commerce Store Settings — Gõ khu vực giao hàng, Bảo vệ dữ liệu & Điểm vào duy nhất
- **Given** Admin mở `#/settings/commerce` khi Commerce đang tắt, bấm bật Commerce rồi chỉnh `Currency`, `Tax`, `Shipping Zones` (`VN, US`), hoặc truy cập qua `Content → Commerce → Store settings` (`#/commerce/settings`),
- **When** Admin gõ xóa trắng rồi nhập `"VN, US"`, sửa trường chưa lưu rồi bấm chuyển menu sang `#/settings/general`, hoặc tải trang khi mất mạng tạm thời,
- **Then** ô `Country codes` giữ nguyên văn bản đang gõ và chuẩn hóa `formatCountryCodes(parseCountryCodes(...))` lúc `onBlur` / `submit` (lưu `['VN', 'US']`), đồng thời tính `dirty` ngay cả trước khi blur; rời trang khi chưa lưu hiện dialog xác nhận `"Unsaved changes"`; lỗi tải ban đầu hiện `AdminAlert tone="error"` + nút `Retry` thay vì kẹt loading; sidebar không nhân đôi 2 mục Commerce Settings khi module đang bật (Command Palette không trùng); và tiêu đề/eyebrow phản ánh đúng ngữ cảnh `Settings` vs `Commerce`.

### CUJ-03: Reading, Permalinks & Unknown Settings Route
- **Given** Admin truy cập `#/settings/reading`, `#/settings/permalinks`, hoặc gõ nhầm `#/settings/does-not-exist`,
- **When** Admin chuyển đổi cấu trúc URL post ở Permalinks và bấm lưu, gặp `412` ở Reading/Permalinks, hoặc click vào `#/studio/reading` từ Reading Settings,
- **Then** `#/settings/reading` hiển thị đồng nhất `"Homepage & reading"` (`"Trang chủ & Đọc"`), mở thẳng panel Reading trong Studio khi bấm chip Studio và highlight đúng nhánh con ở sidebar; Permalinks tự tải lại `Current server URLs` mới ngay sau khi PUT thành công (không hiện rỗng); Reading `412` cung cấp nút `"Check latest version (keep draft)"` đang bật trước rồi mới kích hoạt `"Use this draft with the latest server version"`; `#/settings/does-not-exist` hiện tiêu đề `"Settings page not found"` + `<AdminEmptyState>` rõ ràng kèm nút `"Back to General settings"` (còn Editor vẫn nhận `403`).

### CUJ-04: Multilingual Language Packs, API & MCP & Zero Pre-login `401`
- **Given** Người dùng chưa đăng nhập mở `/admin/`, Editor làm việc trên `#/posts`, và Admin mở `#/settings/multilingual` (tab `Language packs`) hoặc `#/settings/api`,
- **Then** trang đăng nhập không còn bắn `401 GET /api/admin/settings/general`; Editor không bị `403` từ `useSiteTimezone`; bảng `Language packs` hiển thị nhãn đã dịch (`Embedded core` / `Tích hợp sẵn`, `Bundled with package`, `Core`...) thay vì `embedded_core`/`package_bundled`; `ApiTokensPanel` và `OAuthAppsPanel` dùng đồng bộ badge `Revoked` (`neutral`) và cảnh báo scope `admin` (`warning`).

---

## Technical Plan (Architecture)

### 1. IA-1: Tái cấu trúc `#/settings/general` thành 3 tab & Đồng bộ Site Context

1. **Router & Shell (`router.ts`, `AdminBreadcrumbs.tsx`, `AdminSettingsOutlet.tsx`):**
   - Trong `router.ts`:
     - Whitelist sub-routes của `settings`: `'general' | 'reading' | 'permalinks' | 'multilingual' | 'smtp' | 'api' | 'commerce' | 'seo'` (cộng các alias hiện hữu `contact`, `mcp`, `api-mcp`, `content-types`, siết `segs.length === 2` cho `mcp` / `api-mcp` / `security`).
     - Với `#/settings/general?tab=...`: chấp nhận `general | public | security` vào `route.tab` (`...(tab ? { tab } : {})` chỉ khi có tab hợp lệ để không làm gãy `assert.deepEqual` trên các route khác trong `test-admin-navigation.mjs`; `rawHash: tab ? \`#/settings/general?tab=\${tab}\` : '#/settings/general'`).
     - Với `#/settings/security` (`segs.length === 2`): trả về `{ view: 'settings', sub: 'general', tab: 'security', rawHash: '#/settings/security', redirectHash: '#/settings/general?tab=security' }`.
   - `AdminSettingsOutlet.tsx` truyền `initialTab={route.tab}`, `commerceEnabled`, `onCommerceDirty`, `onNavigateHash`.

2. **Tách tab trong `GeneralSettingsPanel.tsx` & trích xuất `PublicSiteSettingsSection` + `GeneralSecurityTab` (`<= 550` LOC/file):**
   - Vì [GeneralSettingsPanel.tsx](../../cms/admin/src/features/system/GeneralSettingsPanel.tsx) hiện đã `568` LOC (sát trần `600` LOC của `check-standards.py`), tách `PublicSiteSettingsSection` ra `cms/admin/src/features/system/PublicSiteSettingsSection.tsx` và tạo `cms/admin/src/features/system/GeneralSecurityTab.tsx` (chứa form `GeneralSecurityPolicyFields` + `<AuthSecurityPolicyCard>`).
   - **Tách payload & đồng bộ CAS `If-Match` giữa Tab 1 (`general`) và Tab 3 (`security`):**
     - Theo [general.rs:70-86,187-238,436-444](../../cms/crates/opendash-engine/src/storage/settings/general.rs#L70-L86), `GeneralSettingsInput` nhận `public_csp_mode` & `unfiltered_html_policy` là `Option<...>` (khi là `None` backend giữ nguyên policy hiện hành), còn `site_settings_locales` quản lý `version` độc lập theo từng locale.
     - **Tab 1 (`GeneralSettingsPanel`)** loại bỏ `public_csp_mode` và `unfiltered_html_policy` khỏi `draft`, `dirty` và payload `saveGeneralSettings`. Tab 1 chỉ hiển thị `LocaleTabs`, Identity, Date/Time và CMS Language; bấm `Reload from server` ở Tab 1 chỉ kiểm tra `dirty` của Tab 1 và reload Tab 1.
     - **Tab 3 (`GeneralSecurityTab`)** luôn tải/lưu bản ghi mặc định toàn site `getGeneralSettings(signal, undefined)` / `saveGeneralSettings(..., undefined)` — gửi kèm `site_title`, `tagline`, `timezone`, `cms_locale`, `date_format`, `time_format` từ snapshot `saved` của chính mình cộng 2 trường `public_csp_mode` / `unfiltered_html_policy` đang sửa. Khi Tab 1 (ở `!isSecondaryLocale`) lưu thành công, Tab 1 truyền `globalSyncSnapshot` xuống để Tab 3 rebase `saved` (giữ nháp policy chưa lưu nếu policy server không đổi, hoặc chuyển sang `stale` nếu policy server đã đổi); ngược lại khi Tab 3 lưu thành công, `onGlobalGeneralSaved(updated)` chỉ cập nhật `saved` + `version` của Tab 1 khi `!isSecondaryLocale && !stale` (giữ nháp Tab 1 đang sửa dở).
     - `GeneralSecurityPolicyFields` đổi cả `FIELD_CLASS` lẫn `AdminAlert` (`L39`) và container từ `max-w-xl` sang `max-w-3xl` + `ADMIN_CONTROL_CLASS` (`isSecondaryLocale` trở thành optional hoặc gỡ hẳn vì Tab 3 luôn global).
     - Nút lưu form Content Security Policy ở Tab 3 giữ nhãn `__("Save settings")` và alert `"Website settings saved."`, gắn `useAdminSaveShortcut` chỉ khi `active` (không gắn lên `AuthSecurityPolicyCard` để tránh double submit); đồng bộ `?tab=` khi click tab qua `onNavigateHash` (và reset `activeTab` về `'general'` khi `initialTab` quay lại `undefined`); giữ cả 3 `<AdminTabPanel>` mounted không nhắc confirm khi chuyển tab nội bộ.

3. **`AuthSecurityPolicyCard.tsx` (`<= 210` LOC):**
   - Tách `load(signal?: AbortSignal, opts?: { preserveDraft?: boolean })`, theo dõi `loaded`, `loadError`, `stale`.
   - Khi `resetSignal` tăng (`if (resetSignal === 0) return;`), gọi thật `load(controller.signal, { preserveDraft: false })` kèm `AbortController` cleanup.
   - Bổ sung nút `"Reload"` (dùng `useAdminConfirm` hỏi bỏ nháp nếu `dirty`, gọi `load(..., { preserveDraft: false })`), và nút `"Retry"` khi `!loaded`.
   - Khi PUT trả `412`: giữ `draftPolicy`, đặt `stale = true`, hiện `<AdminAlert tone="warning">` kèm 2 nút rõ nghĩa: `"Refresh version (keep draft)"` (`load(..., { preserveDraft: true })` → chỉ cập nhật `savedPolicy` + `version`, mở lại nút Save) và `"Discard & reload"`. Sửa `"Loading security policy..."` → `"Loading security policy…"`.

4. **Shared Site Context Cache & Sửa Pre-login `401` (`api/dashboard.ts`, `api/index.ts`, `fields/useSiteTimezone.ts`, `shell/AdminShellContext.tsx`, `shell/AdminShell.tsx`, `App.tsx`):**
   - Trong `AdminShellContext.tsx`: thêm `authenticated?: boolean` trên `AdminShellCptContext` (giữ mặc định `undefined` ngoài `AdminShellProvider` để fixture độc lập không bị chặn; bên trong `AdminShellProvider` nhận `authenticated={Boolean(user && !totpSetupRequired)}`) và export `useShellAuthenticated()`.
   - Trong `cms/admin/src/api/dashboard.ts` (re-export `clearSiteContextCache` qua `api/index.ts`): thêm `SiteContextSnapshot`, `cacheEpoch`, `getCachedSiteContext()`, `subscribeSiteContext()`, `publishSiteContextSnapshot()`, `clearSiteContextCache()`. Mọi response resolve với `epoch !== cacheEpoch` đều bị bỏ qua để chống race khi đăng xuất/`401`.
   - `useSiteTimezone.ts`: dùng `useShellAuthenticated()`, skip fetch và reset `'UTC'` khi `authenticated === false`, lắng nghe `subscribeSiteContext` và fetch qua `getCachedSiteContext()` (`/api/admin/site-context`).
   - `AdminShell.tsx`: subscribe `siteContext` khi `Boolean(user && !totpSetupRequired)` và reset `siteTitle` về `'OpenDash'` khi đăng xuất/`totpSetupRequired`; `App.tsx` gọi `api.clearSiteContextCache()` ngay trong `clearSignedInIdentity()` và khi đổi user/site trong `activateAuthenticatedSession`. `GeneralSettingsPanel.tsx` gọi `publishSiteContextSnapshot(...)` **chỉ khi `!isSecondaryLocale`** (vì `/api/admin/site-context` luôn trả default locale).

### 2. IA-2, IA-3 & IA-4: Navigation, Reading, Commerce & Unknown Settings Route

1. **IA-2 — Đồng nhất `Homepage & reading` (`AdminShellMenu.tsx`, `ReadingSettingsPanel.tsx`, `GeneralSettingsPanel.tsx`, `PermalinkSettingsPage.tsx`, `HomeSeoPanel.tsx`, `cms/l10n/`):**
   - `AdminShellMenu.tsx:407`: `reading: __("Homepage & reading")`.
   - `ReadingSettingsPanel.tsx:379`: `title={<span id="reading-heading">{__("Homepage & reading")}</span>}`, và chip Studio đổi từ `href="#/studio"` → `href="#/studio/reading"` với nhãn `__("Homepage & reading in Studio")`.
   - Các chip cross-link trong `GeneralSettingsPanel.tsx:216`, `PermalinkSettingsPage.tsx:358`, `HomeSeoPanel.tsx:226` đổi đồng loạt sang `__("Homepage & reading")`.
   - `AdminShellMenu.tsx:518-528`: thêm `if (route.studioPanel === 'reading') return '#/studio/reading';` trong `resolveSelectedNavHash`.
   - Trong `cms/l10n/{opendash.pot,vi.po}`: chuẩn hóa `msgid "Homepage & reading"` thành `"Trang chủ & Đọc"`.

2. **IA-3 — Khử trùng lặp menu Commerce Settings (`AdminShellMenu.tsx`, `AdminSettingsOutlet.tsx`, `CommerceOutlet.tsx`, `CommerceSettingsPage.tsx`):**
   - `AdminShellMenu.tsx:362`: chỉ đưa `{ label: __("Commerce"), hash: '#/settings/commerce', adminOnly: true }` vào nhóm `settings.children` khi `!commerceEnabled`.
   - `AdminShellMenu.tsx:448-454,481-532`: trong `resolveActiveParentId`, thêm `route.view === 'settings' && route.sub === 'commerce'` vào nhánh trả về `'commerce'` khi `commerceEnabled === true`; trong `resolveSelectedNavHash`, thêm tham số tùy chọn `commerceEnabled = false` và trả `'#/commerce/settings'` khi `commerceEnabled && route.view === 'settings' && route.sub === 'commerce'`. Như vậy `#/settings/commerce` vẫn render tại chỗ (giữ nguyên các E2E toggle Commerce) nhưng menu, breadcrumb và `<h1>` khớp `Content → Commerce → Store settings`.
   - `CommerceSettingsPage.tsx` nhận `context?: 'settings' | 'commerce'` (`CommerceOutlet` truyền `'commerce'`, `AdminSettingsOutlet` truyền `commerceEnabled ? 'commerce' : 'settings'`):
     - `eyebrow={context === 'commerce' ? __('Commerce') : __('Settings')}`
     - `title={__('Store settings')}`.

3. **IA-4 — Whitelist Settings sub-routes & Fallback UI (`router.ts`, `AdminBreadcrumbs.tsx`, `AdminSettingsOutlet.tsx`):**
   - Trong `router.ts`, sau các alias `contact`, `mcp`, `api-mcp`, `content-types`, `security` (`segs.length === 2`), kiểm tra `VALID_SETTINGS_SUBS = new Set(['general', 'reading', 'permalinks', 'multilingual', 'smtp', 'api', 'commerce', 'seo'])`. Nếu `!VALID_SETTINGS_SUBS.has(sub) || segs.length > 2`, trả `{ view: 'settings', sub: 'invalid', rawHash: hash }`.
   - `AdminBreadcrumbs.tsx:resolveShellHeaderMeta`: khi `route.view === 'settings' && route.sub === 'invalid'`, đặt `pageTitle = __("Settings page not found")`.
   - `isRouteAllowed` giữ nguyên chặn Editor (`role !== 'admin'` trả `false`). Với Admin, `AdminSettingsOutlet.tsx` thay `return null` bằng `<AdminPageHeader eyebrow={__('Settings')} title={__('Settings page not found')} />` + `<AdminEmptyState action={<AdminButton variant="primary" onClick={() => onNavigateHash('#/settings/general')}>{__('Back to General settings')}</AdminButton>}>{__('This settings section does not exist or has moved.')}</AdminEmptyState>`.

### 3. Sửa lỗi P1/P2/P3 theo từng màn Settings

1. **Commerce Settings & Shipping Zones & Attributes (`CommerceSettingsPage.tsx` + `CommerceShippingZonesSection.tsx` + `commerceCountryCodes.ts` + `CommerceToggleCard.tsx` + `CommerceAttributes.tsx` + `ProductCommerceCard.tsx` + `SingleEditWorkspace.tsx` + `useAdminDirtyNavigation.ts` + `App.tsx`):**
   - Trong `commerceCountryCodes.ts` + `CommerceShippingZonesSection.tsx`:
     - Định nghĩa `ShippingZoneDraft extends ShippingZoneInput { countriesInput: string }`; khởi tạo `countriesInput` từ `z.countries.join(', ')` (zone mới mặc định `'VN'`).
     - `onChange` chỉ sửa `countriesInput` (không nuốt `,` hay tự nhảy `*` khi gõ); `onBlur` mới chuẩn hóa `countriesInput = formatCountryCodes(parseCountryCodes(z.countriesInput))`; `toShippingZonePayload(zones)` chuyển sang `ShippingZoneInput[]` thuần (strip bỏ `countriesInput` để thỏa `#[serde(deny_unknown_fields)]` trên Rust backend).
   - An toàn dữ liệu trong `CommerceSettingsPage.tsx`:
     - Tách `loadError: string | null`; nếu tải lỗi (`!loading && !settings`), giữ `<AdminPageHeader>` và hiện `<AdminAlert tone="error">` + nút `Retry` (hết kẹt loading).
     - Lưu `savedSnapshot` (`settings`, `taxRatePct`, `zonesPayload`) và tính `dirty` bằng `toShippingZonePayload(zones)` (gõ trong `Country codes` bật `dirty = true` ngay trước khi blur).
     - Nối `onDirtyChange` vào `AdminDirtyKey` `'commerce'` trong `useAdminDirtyNavigation.ts` (cả `#/settings/commerce` và `#/commerce/settings`), khóa Save khi `!dirty || stale || saving || !csrfToken`, thêm `Discard changes`, `Reload`, `useAdminSaveShortcut`, và `412` stale warning banner kèm `Reload`.
     - Khi lưu: cập nhật `version`, `settings` và `savedSnapshot.{settings, taxRatePct}` ngay sau `putCommerceSettings`, rồi mới gọi `putCommerceShippingZones`; nếu bước 2 thành công thì cập nhật `savedSnapshot.zonesPayload` trực tiếp từ response (không gọi lại `load()` gây mất `notice`), còn nếu bước 2 lỗi thì giữ `savedSnapshot.zonesPayload` cũ để `dirty === true` và báo lỗi rõ ràng.
     - Khi bật/tắt module từ `CommerceToggleCard`, cập nhật `enabled` cục bộ qua callback thay vì gọi `load()` để không làm mất chỉnh sửa form chưa lưu.
   - `CommerceAttributes.tsx` & `ProductAttributes` (`ProductCommerceCard.tsx`, `SingleEditWorkspace.tsx`):
     - Export `resolveAttributeLabel(labels, preferredLocale, fallbackCode)`.
     - `CommerceAttributes` nhận `localeState?: AdminLocaleState` + `commerceEnabled?: boolean`; mặc định `locale` từ `localeState?.defaultLocale?.code || uiLocale || 'en'`; ẩn/khóa form kèm hướng dẫn khi `!commerceEnabled`; lọc các entry có chuỗi rỗng `""` khỏi `labels` trước khi gọi `saveAttribute` (thỏa validation backend); ràng `savedCount` theo `draft.version > 0`; thêm nút `Remove` cho value mới thêm; hiện `<AdminAlert tone="success">` khi lưu xong và giải thích khi `draft.values.length === 0`.
     - `ProductAttributes` & `ProductCommerceCard` nhận `preferredLocale?: string` truyền xuống từ `SingleEditWorkspace.tsx` (`<= 1342` LOC).

2. **Permalinks (`PermalinkSettingsPage.tsx`):**
   - Trích `refreshExamples(catalogTypes, signal)` có `examplesSerialRef` + `mounted.current` guard; gọi trong `load()` và sau khi `savePermalinkSettings(...)` thành công (không gọi `setExamples([])` xóa rỗng ví dụ hiện có).
   - Ở nút `Check latest version` (`L381`), gọi thẳng `void load()` không hiện confirm `"Discard unsaved changes and reload?"`.
   - Ở nút `Discard changes` (`L552`), sửa prompt confirm thành `__('Discard unsaved permalink changes?')`.

3. **Reading (`ReadingSettingsPanel.tsx`):**
   - Trong banner `412` (`L403-418`), khi `saved.version === baseVersion`, hiển thị nút enabled `<AdminButton variant="secondary" size="sm" loading={loading} disabled={saving} onClick={() => void load()}>{__('Check latest version (keep draft)')}</AdminButton>` để tải `version` mới trước khi kích hoạt `"Use this draft with the latest server version ({{version}})"`.

4. **Multilingual Packs (`LanguagePacksPanel.tsx` + `languagePackLabels.ts`), API & MCP (`ApiTokensPanel.tsx`, `OAuthAppsPanel.tsx`, `ApiAuditLogPanel.tsx`) & Related Chips (`AdminPrimitives.tsx`):**
   - `LanguagePacksPanel.tsx`: tái sử dụng `enumLabel(dom.scope)` từ `i18n/enumLabels.ts` cho `core`/`theme`/`plugin`, tạo `languagePackLabels.ts::packSourceLabel` (`embedded_core` → `Embedded core`, `package_bundled` → `Bundled with package`, `site_override` → `Custom upload`, `dev_overlay` → `Developer overlay`), sửa chuỗi option `<select>` sang `__("{{name}} ({{scope}}: {{domain}})", ...)` và sửa `"Loading language packs…"` ellipsis.
   - `ApiTokensPanel.tsx` & `OAuthAppsPanel.tsx`: dùng chung elevated scopes (`theme_code:write`, `plugin_code:write`, `admin`) làm `warning`, đồng bộ badge `Revoked` `tone="neutral"`, và dùng `ADMIN_RELATED_LINK_CLASS` từ `AdminPrimitives.tsx` cho toàn bộ thanh chip `Related settings`.

---

## Alternatives Considered

1. **Giữ nguyên Tab `General` gộp 5 nhóm, chỉ căn lại `max-w-3xl`:** Bị bác bỏ vì tab `General` đã quá dài, trộn cài đặt nội dung theo locale (`site_title`/`tagline`) với cấu hình bảo mật toàn trang (`CSP`, `Unfiltered HTML`, `2FA Policy`), gây khóa/mở không đồng nhất khi chuyển `LocaleTabs`.
2. **Xóa hẳn route `#/settings/commerce` khi Commerce bật:** Bị bác bỏ vì các test hiện có (`commerce_core_e2e.py`, `remote_theme_e2e.py`) và bookmark cũ đi thẳng tới `#/settings/commerce` để bật/tắt Commerce tại chỗ; ẩn mục trùng trên sidebar + highlight parent `'commerce'` đạt được IA gọn sạch mà không làm gãy luồng bật/tắt tại chỗ.
3. **Sửa toàn bộ thông báo lỗi tiếng Việt hardcode trong Rust Backend (`settings.rs`, `admin_settings.rs`):** Để ngoài phạm vi để PR tập trung gọn vào Frontend IA/UX/data-safety và tránh mở rộng diff Rust không cần thiết.

---

## Non-Functional Requirements

- **LOC & Style A:** Mọi file `.ts`/`.tsx` mới hoặc sửa trong `cms/admin/src/features/` tuyệt đối `<= 600` LOC (trích `PublicSiteSettingsSection.tsx`, `GeneralSecurityTab.tsx`, `CommerceShippingZonesSection.tsx`); `App.tsx <= 868` LOC; `SingleEditWorkspace.tsx <= 1342` LOC; `check_admin_style_a.py` + `--self-test` đạt 100% không ngoại lệ (`BASELINE_FEATURE_DIRS = frozenset()`).
- **Responsive (`1440×900` & `390×844`):** `documentElement.scrollWidth <= window.innerWidth` trên toàn bộ 8 màn Settings + `#/settings/general?tab=security` + `#/commerce/settings` + `#/settings/invalid` ở cả `en` và `vi`.
- **Zero Regression:** Rà soát và cập nhật đồng bộ `test-admin-navigation.mjs`, `test-settings-seo-style-a-sweep.mjs`, `check-i18n-inventory.json`, và các bộ Chrome E2E liên quan.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | Purpose & Planned Symbols |
| :--- | :--- | :--- |
| `cms/admin/src/components/AdminPrimitives.tsx` | Modify | Export `ADMIN_RELATED_LINK_CLASS` dùng chung cho thanh chip `Related settings`. |
| `cms/admin/src/api/{dashboard.ts,index.ts}` | Modify | Bổ sung `SiteContextSnapshot`, `getCachedSiteContext`, `subscribeSiteContext`, `publishSiteContextSnapshot`, `clearSiteContextCache` với `cacheEpoch`. |
| `cms/admin/src/fields/useSiteTimezone.ts` | Modify | Đọc `useShellAuthenticated()` và `getCachedSiteContext` / `subscribeSiteContext` thay vì gọi `getGeneralSettings` khi chưa login. |
| `cms/admin/src/shell/AdminShellContext.tsx` | Modify | Thêm `authenticated?: boolean` (mặc định `undefined`) và `useShellAuthenticated()`. |
| `cms/admin/src/shell/router.ts` | Modify | Whitelist valid `settings` sub-routes (`sub: 'invalid'`), parse `?tab=general\|public\|security` trên `#/settings/general`, thêm alias `#/settings/security` → `#/settings/general?tab=security`. |
| `cms/admin/src/shell/{AdminShellMenu.tsx,AdminBreadcrumbs.tsx}` | Modify | Sửa `getAdminSubLabel('reading')` → `Homepage & reading`, `resolveSelectedNavHash` cho `studioPanel === 'reading'` & `commerceEnabled = false`, ẩn `Settings → Commerce` khi `commerceEnabled === true`, đặt title `Settings page not found` cho `sub === 'invalid'`. |
| `cms/admin/src/shell/AdminShell.tsx` | Modify | Truyền `authenticated` vào `AdminShellProvider`, `commerceEnabled` vào `resolveSelectedNavHash`; subscribe `siteContext` cập nhật `siteTitle` góc trên-trái sidebar. |
| `cms/admin/src/shell/useAdminDirtyNavigation.ts` | Modify | Thêm `AdminDirtyKey` `'commerce'`, guard chuyển tab nội bộ `?tab=`, check leave guard cho `#/settings/commerce` và `#/commerce/settings`. |
| `cms/admin/src/shell/{AdminSettingsOutlet.tsx,CommerceOutlet.tsx}` | Modify | Truyền `initialTab`, `commerceEnabled`/`context`, `localeState`, `onCommerceDirty`/`onSettingsDirty`, `onNavigateHash`, và `<AdminEmptyState>` cho `sub === 'invalid'`. |
| `cms/admin/src/App.tsx` | Modify | Wire `setters.commerce`, `route.tab`, `commerceEnabled`, `localeState` và `api.clearSiteContextCache()` (`<= 868` LOC). |
| `cms/admin/src/features/system/PublicSiteSettingsSection.tsx` | Create | Tách từ `GeneralSettingsPanel.tsx` giữ `< 450` LOC/file. |
| `cms/admin/src/features/system/GeneralSecurityTab.tsx` | Create | Tab `Security` gom `GeneralSecurityPolicyFields` (load/save global default locale, rebase/stale với Tab 1) + `AuthSecurityPolicyCard` (`max-w-3xl`). |
| `cms/admin/src/features/system/GeneralSecurityPolicyFields.tsx` | Modify | Đổi `FIELD_CLASS` & `AdminAlert` sang `max-w-3xl` + `ADMIN_CONTROL_CLASS` (`isSecondaryLocale` optional). |
| `cms/admin/src/features/users/AuthSecurityPolicyCard.tsx` | Modify | `load({ preserveDraft })`, gọi `load()` thật khi `resetSignal` tăng + nút `Reload` / `Retry`, xử lý `412` giữ draft + cảnh báo `AdminAlert`, sửa `...` → `…` (`<= 210` LOC). |
| `cms/admin/src/features/system/GeneralSettingsPanel.tsx` | Modify | 3 tab `general \| public \| security`, đồng bộ `initialTab` + URL, bỏ policy fields khỏi Tab 1 payload/dirty, gọi `publishSiteContextSnapshot` khi `!isSecondaryLocale`, dùng `ADMIN_RELATED_LINK_CLASS` (`<= 480` LOC). |
| `cms/admin/src/features/settings/ReadingSettingsPanel.tsx` | Modify | Chuẩn hóa tiêu đề & chip `Homepage & reading` + link `#/studio/reading`; cải thiện `412` banner có nút `Check latest version (keep draft)` khi `saved.version === baseVersion`. |
| `cms/admin/src/features/settings/PermalinkSettingsPage.tsx` | Modify | `refreshExamples` có serial guard sau lưu thành công; sửa prompt confirm sai trên `Check latest version` & `Discard changes` (`<= 580` LOC). |
| `cms/admin/src/features/settings/{languagePackLabels.ts,LanguagePacksPanel.tsx}` | Create / Modify | Dùng `enumLabel(dom.scope)` + `packSourceLabel(pack.source)`, dịch chuỗi option, sửa `...` → `…`. |
| `cms/admin/src/features/settings/{ApiTokensPanel.tsx,OAuthAppsPanel.tsx,ApiAuditLogPanel.tsx}` | Modify | Đồng bộ badge `Revoked` (`neutral`) + highlight scope `admin` (`warning`), dùng `ADMIN_RELATED_LINK_CLASS`. |
| `cms/admin/src/features/seo/HomeSeoPanel.tsx` | Modify | Dùng `ADMIN_RELATED_LINK_CLASS` và cập nhật chip `Homepage & reading`. |
| `cms/admin/src/features/commerce/{commerceCountryCodes.ts,CommerceShippingZonesSection.tsx}` | Create | Helper `parseCountryCodes` / `formatCountryCodes` / `toShippingZonePayload` và UI Shipping Zones giữ nguyên chuỗi đang gõ trong `countriesInput` (`<= 250` LOC). |
| `cms/admin/src/features/commerce/{CommerceSettingsPage.tsx,CommerceToggleCard.tsx,CommerceAttributes.tsx,ProductCommerceCard.tsx}` | Modify | Sửa Commerce `loadError`/`Retry`, `dirty`, `Discard`, `Reload`, `412`, `Ctrl/Cmd+S`, partial-save error, `context`; hoàn thiện `CommerceAttributes` & `ProductAttributes` (`<= 450` LOC/file). |
| `cms/admin/src/features/editor/SingleEditWorkspace.tsx` | Modify | Truyền `preferredLocale={entryLocale \|\| localeState.defaultLocale?.code}` xuống `ProductCommerceCard` (`<= 1342` LOC). |
| `cms/admin/scripts/{test-admin-navigation.mjs,test-settings-seo-style-a-sweep.mjs}` | Modify | Thêm test router, sidebar Commerce dedupe, `#/studio/reading`, `sub: 'invalid'`, `ADMIN_RELATED_LINK_CLASS` stub, `parseCountryCodes`, `packSourceLabel`, `resolveAttributeLabel`. |
| `cms/scripts/{open_theme_freedom_e2e.py,auth_security_reset_2fa_sessions_e2e.py,shell_dashboard_media_contact_e2e.py,cloud_template_library_e2e.py,settings_seo_style_a_sweep_e2e.py}` | Modify | Cập nhật luồng tab `Security`, siết allowlist `401`/`403` pre-login `/api/admin/settings/general`, bổ sung E2E Chrome cho các sửa đổi mới. |
| `cms/l10n/{opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json`, `docs/designs/SITEMAP.md` | Modify | Đồng bộ chuỗi dịch, cập nhật hash inventory (`97d6f12d982187769339488e`, `ee6be3411fd97a8477c3a3fc`; thay `901d55494e3929fe9a1a8018`, bỏ `4e77f4ee060f71926441259b`), đăng ký đặc tả. |

### Slice S01: Shell Routing, Site Context Cache, Dirty Navigation & Unknown Settings Fallback
- **Dependencies:** Owner chốt spec (`Status: Approved`); mở feature worktree `feat/settings-ia-and-ux-polish` từ `origin/main`.
- **File Ownership:**
  - `cms/admin/src/components/AdminPrimitives.tsx`
  - `cms/admin/src/api/{dashboard.ts,index.ts}`
  - `cms/admin/src/fields/useSiteTimezone.ts`
  - `cms/admin/src/shell/{AdminShellContext.tsx,router.ts,AdminShellMenu.tsx,AdminBreadcrumbs.tsx,AdminShell.tsx,useAdminDirtyNavigation.ts,AdminSettingsOutlet.tsx,CommerceOutlet.tsx}`
  - `cms/admin/src/App.tsx` *(giữ `<= 868` LOC)*
- **Acceptance Criteria:**
  - Mở `/admin/` ở trạng thái chưa đăng nhập không bắn `401 GET /api/admin/settings/general`; Editor dùng `useSiteTimezone` đọc `/api/admin/site-context` không bị `403`.
  - `#/settings/general?tab=security` và `#/settings/security` parse đúng `tab: 'security'`; `#/settings/<unknown>` parse `sub: 'invalid'` và render `Settings page not found` + `<AdminEmptyState>` có nút `"Back to General settings"` cho Admin (Editor vẫn `403`).
  - Khi `commerceEnabled === true`, sidebar & Command Palette chỉ còn 1 điểm vào `Store settings` (`#/commerce/settings`), trong khi `#/settings/commerce` vẫn route hợp lệ và highlight parent `'commerce'`; `resolveSelectedNavHash` cho `#/studio/reading` khớp `#/studio/reading`.
  - `useAdminDirtyNavigation` nhận diện dirty từ cả `'commerce'` lẫn `'settings'`, bỏ qua dialog khi đổi `?tab=` cùng mục, và `clearSiteContextCache()` chạy khi `401` / đăng xuất / đổi tài khoản.
- **Rollback:** Revert commit Slice S01.

### Slice S02: General Settings 3-Tab (`Security`), `AuthSecurityPolicyCard` & Reading / Permalinks Polish
- **Dependencies:** Slice S01 (`npm --prefix cms/admin run typecheck` & `run-tests.py --check` PASS).
- **File Ownership:**
  - `cms/admin/src/features/system/{GeneralSettingsPanel.tsx,PublicSiteSettingsSection.tsx,GeneralSecurityTab.tsx,GeneralSecurityPolicyFields.tsx}`
  - `cms/admin/src/features/users/AuthSecurityPolicyCard.tsx`
  - `cms/admin/src/features/settings/{ReadingSettingsPanel.tsx,PermalinkSettingsPage.tsx}`
  - `cms/admin/src/features/seo/HomeSeoPanel.tsx`
- **Acceptance Criteria:**
  - `#/settings/general` có 3 tab `General`, `Public & indexing`, `Security` với `dirty` dot độc lập; tất cả form controls thẳng hàng `max-w-3xl`; Tab 1 không mang/gửi trường bảo mật và Tab 3 luôn thao tác global, rebase/stale chuẩn xác; lưu `site_title` / `timezone` trên default locale cập nhật ngay tiêu đề sidebar & `useSiteTimezone`.
  - `AuthSecurityPolicyCard` tải lại từ server khi bấm `Reload` / `Reload from server` và giữ bản nháp (`preserveDraft`) khi gặp `412`.
  - `ReadingSettingsPanel` hiển thị thống nhất `"Homepage & reading"`, chip Studio trỏ `#/studio/reading`, banner `412` bật nút `"Check latest version (keep draft)"` khi `saved.version === baseVersion`.
  - `PermalinkSettingsPage` tự tải lại `Current server URLs` (chống race bằng serial guard) sau khi PUT thành công và dùng đúng prompt confirm cho `Check latest version` và `Discard changes`.
- **Rollback:** Revert commit Slice S02.

### Slice S03: Commerce Settings Data Safety, Attributes & Multilingual/API Polish
- **Dependencies:** Slice S02 (`npm --prefix cms/admin run typecheck` & `run-tests.py --check` PASS).
- **File Ownership:**
  - `cms/admin/src/features/commerce/{commerceCountryCodes.ts,CommerceShippingZonesSection.tsx,CommerceSettingsPage.tsx,CommerceToggleCard.tsx,CommerceAttributes.tsx,ProductCommerceCard.tsx}`
  - `cms/admin/src/features/editor/SingleEditWorkspace.tsx` *(giữ `<= 1342` LOC)*
  - `cms/admin/src/features/settings/{languagePackLabels.ts,LanguagePacksPanel.tsx,ApiTokensPanel.tsx,OAuthAppsPanel.tsx,ApiAuditLogPanel.tsx}`
- **Acceptance Criteria:**
  - Ô `Country codes` trong Commerce cho phép xóa trắng tạm thời và gõ `"VN, US"` mượt mà, chuẩn hóa lúc `onBlur` / `submit`, và strip `countriesInput` trước khi gọi API; Commerce Settings nối đầy đủ `onDirtyChange`, `loadError` + `Retry`, `Discard`, `Reload`, `412` warning, `useAdminSaveShortcut`, khóa Save khi clean, cập nhật `savedSnapshot` không qua `load()` làm mất `notice`, giữ `dirty === true` nếu shipping zones fail sau khi settings lưu xong, và hiển thị tiêu đề/eyebrow theo `context`.
  - `CommerceAttributes` & `ProductAttributes` dùng locale của site (không hardcode `'vi'`), lọc `labels` rỗng trước khi save, có nút `Remove` cho giá trị mới, hiện notice sau khi lưu và gợi ý khi chưa có giá trị hoặc Commerce đang tắt.
  - `LanguagePacksPanel` dùng `enumLabel` + `packSourceLabel`; `ApiTokensPanel` & `OAuthAppsPanel` đồng bộ badge `Revoked` (`neutral`) và cảnh báo scope `admin`.
  - Toàn bộ file trong `features/` đạt `<= 600` LOC (`SingleEditWorkspace.tsx <= 1342`) và pass `check_admin_style_a.py`.
- **Rollback:** Revert commit Slice S03.

### Slice S04: i18n Catalog Sync, Docs Registration, Unit Tests & E2E Updates
- **Dependencies:** Slices S01–S03.
- **File Ownership:**
  - `cms/l10n/{opendash.pot,vi.po}`, `cms/scripts/check-i18n-inventory.json`
  - `cms/admin/scripts/{test-admin-navigation.mjs,test-settings-seo-style-a-sweep.mjs}`
  - `cms/scripts/{open_theme_freedom_e2e.py,auth_security_reset_2fa_sessions_e2e.py,shell_dashboard_media_contact_e2e.py,cloud_template_library_e2e.py,settings_seo_style_a_sweep_e2e.py}`
  - `docs/designs/{settings-ia-and-ux-polish.md,SITEMAP.md}`
- **Acceptance Criteria:**
  - `node cms/scripts/check-i18n.mjs --strict` = `0` lỗi; `check-plans.py` = `0` lỗi; `Trang chủ & Đọc` nhất quán trên Settings & Studio.
  - Unit tests (`test:nav`, `test-settings-seo-style-a-sweep.mjs`) và các bộ Chrome Playwright E2E cập nhật chạy xanh hoàn toàn ở cả `1440×900` và `390×844` (`en` & `vi`), không lỗi `401` pre-login hay tràn ngang.
- **Rollback:** Revert commit Slice S04.

### Verification Plan

> **Chế độ kiểm chứng 3 Tầng (`AGENTS.md`):** Giữa `S01`–`S03` chỉ chạy Tầng 0; sau `S04` kéo `origin/main` 1 lần và chạy trọn bộ Tầng 1 + Browser E2E trước khi mở 1 Feature PR duy nhất.

1. **Tầng 0 (giữa `S01`–`S03`):**
   - `python3 cms/scripts/run-tests.py --check`
   - `npm --prefix cms/admin run typecheck`
2. **Tầng 1 (cuối Bước 5 sau khi code xong `S04` & sync `origin/main`):**
   - `python3 cms/scripts/check-tier1-fast.py`
   - `python3 cms/scripts/check_admin_style_a.py --self-test`
   - `npm --prefix cms/admin run typecheck`
   - `npm --prefix cms/admin run build`
   - `npm --prefix cms/admin run test:nav`
   - `node --test cms/admin/scripts/test-settings-seo-style-a-sweep.mjs`
   - `python3 cms/scripts/run-tests.py --changed`
3. **Browser Acceptance (Playwright Chrome với binary debug mới build trên worktree & site tạm `/private/tmp/...`):**
   - `python3 cms/scripts/settings_seo_style_a_sweep_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>`
   - `python3 cms/scripts/admin_sidebar_ia_e2e.py --binary <built-opendash> --artifact-dir <temp-dir>`
   - `python3 cms/scripts/admin_i18n_multilingual_e2e.py --binary <built-opendash>`
   - `python3 cms/scripts/open_theme_freedom_e2e.py --binary <built-opendash>`
   - `python3 cms/scripts/auth_security_reset_2fa_sessions_e2e.py --binary <built-opendash>`
   - `python3 cms/scripts/commerce_core_e2e.py --binary <built-opendash>`
   - `python3 cms/scripts/mcp_theme_oauth_e2e.py --binary <built-opendash>`
   - `python3 cms/scripts/shell_dashboard_media_contact_e2e.py --binary <built-opendash>`
4. **Tầng 2 (`--release`):** Để theo đợt gom release (không chạy bắt buộc trên từng Feature PR).
