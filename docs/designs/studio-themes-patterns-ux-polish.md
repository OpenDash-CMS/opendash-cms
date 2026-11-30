# Đánh bóng OpenDash Studio, Trình quản lý Theme & Patterns (Gói 3)

* **Status:** Verified
* **Approved By:** Owner
* **Approval Evidence:** Owner approved all 4 Admin UX specs in chat on 2026-11-28 ("đồng ý triển khai toàn bộ")
* **Author:** Orion / Elephant
* **Date:** 2026-11-28
* **Baseline:** `main@4bd2427` (Triển khai tuần tự **sau Gói 1 & Gói 2**: Gói 1 → Gói 2 → **Gói 3** → Gói 4)
* **Migrations:** Không có (0 SQL migration; giữ nguyên `sqlite_schema`)
* **Worktree / Branch:** `feat/studio-themes-patterns-ux-polish`
* **Goldfish Review:** 3-agent Goldfish (egm-design, egm-codebase-details, egm-implementation-readiness) · 2026-11-28 · main@4bd2427 · all Blockers/Majors resolved

---

## Overview

Đặc tả này là **Gói 3** (merge tuần tự sau Gói 1 & Gói 2) trong lộ trình 4 gói nâng cấp UX quản trị viên OpenDash CMS, biến **OpenDash Studio (Mode 1 & Mode 2)**, **Patterns / Template Library** và **Themes** thành công cụ dựng giao diện trực quan: loại bỏ chớp tắt iframe khi cập nhật preview, thêm kéo-thả cho Menu dùng chung 1 nút Lưu, hiển thị ảnh đại diện & mô tả Theme, xóa revision cũ an toàn, và ẩn các thuật ngữ kỹ thuật (`AST`, `C-SEC`, `TW`, `SHA`).

---

## The Problem

1. **Khung xem trước Studio nhấp nháy & rào cản sandbox/CSP:**
   - `BuilderPreviewFrame.tsx#L558-L559` gắn `preparedSeq` vào `key` của `<iframe>` nên mỗi 250ms gõ đều hủy/tạo lại iframe gây chớp trắng và mất vị trí cuộn.
   - `BuilderPreviewFrame.tsx` đang ở `590/600` LOC, còn `BRIDGE_SCRIPT` bị khóa bởi hash `BRIDGE_SCRIPT_SHA256` (`#L190`) và quy tắc cấm `innerHTML`/`insertAdjacentHTML` trong `cms/admin/scripts/test-studio-ux.mjs#L126-L132`; đồng thời chế độ static dùng `sandbox=""` tắt script.
   - `BRIDGE_SCRIPT` đã phát `od-studio-hover` nhưng `StudioPreviewPane.tsx` chưa truyền `onHoverNode`; Tablet (`834px`) / Mobile (`390px`) thiếu `zoom-to-fit`; preview chặn link clicks không có chế độ duyệt link.
2. **Sidebar, Cây Block, Inspector & Bộ chọn:**
   - `StudioWorkspace.tsx#L1058` khóa sidebar `md:w-[320px]`; thiếu phím tắt `Cmd/Ctrl+S`, `Delete/Backspace`, `Cmd/Ctrl+D`; `Revert to default cards` (`BuilderInspector.tsx#L155-L166`) xóa không xác nhận; `SpacingBoxControl`/`TailwindGapControl`/`ColorSwatchControl` dùng thuật ngữ Tailwind (`TW`, `gap-*`, `px-*`), thiếu swatch đọc từ cấu hình Theme.
   - `LinkControl` (`link_richtext.tsx#L34-L96`) chỉ tải 25 pages + 25 posts không tìm kiếm và bỏ qua CPT; `StudioSamplePickerBar.tsx` chỉ tải 50 entries / 100 terms. Lưu ý `GET /api/admin/fields/entries-resolve` chỉ nhận `ids=...` (không có tìm kiếm `q`) nên tính năng tìm kiếm phải dùng `GET /api/admin/content-types/{type_key}/entry-table`.
3. **Menu trong Studio & Pattern Library:**
   - `StudioMenuManager.tsx` (`1014/1014` LOC) thiếu kéo-thả, có 2 nút Lưu chồng với `StudioSidebarFooter.tsx`, và selector bài viết giới hạn 50 mục.
   - `StudioBlockCatalog.tsx` thiếu thumbnail wireframe; `PatternLibraryModal.tsx` tách Theme Patterns khỏi Synced Patterns (`core/pattern-ref`); `PatternsPage.tsx` bắt tạo 2 bước và gõ slug tay; `TemplateLibraryPage.tsx` lộ thuật ngữ `AST`/`C-SEC`/`revision_digest`.
4. **Màn hình Themes & Metadata (`ThemeManifest`):**
   - `ThemeManifest` (`theme/declarations.rs`) và `ThemeManifest::validate()` (`theme/enqueue.rs#L47-L127`) chưa có `description` / `screenshot`; `builtin_themes/mod.rs` nhúng tài sản `opendash-starter` qua `include_bytes!`; `GET /api/admin/themes` (`ThemeRevisionSummary`) thiếu tên, mô tả, screenshot, thời gian; thiếu nút `Cài & Kích hoạt ngay`, thiếu `DELETE` revision cũ không dùng, và dry-run Sample Import không hiện danh sách `importPlan.items`.

---

## Goals

- Chấm dứt nhấp nháy remount iframe bằng cơ chế cập nhật DOM an toàn (`DOMParser` + `replaceChildren` trong chế độ interactive tuân thủ `BRIDGE_SCRIPT_SHA256`, cập nhật `srcDoc` không đổi `key` ở chế độ static), giữ nguyên vị trí cuộn, thêm hover label, `zoom-to-fit` và `Browse links`.
- Nới rộng sidebar (`320–480px`), thêm phím tắt, đổi preset Spacing/Color sang nhãn thân thiện + swatch lấy từ Theme Options, tìm kiếm CPT qua `entry-table` cho `LinkControl` & `StudioSamplePickerBar`.
- Thêm kéo-thả cho `StudioMenuManager` (tái sử dụng `StudioMenuMoveHelpers.ts` từ Gói 1) và gộp lưu menu vào `StudioSidebarFooter` thông qua hook tách `useStudioMenuSave.ts`; gộp Theme Patterns + Synced Patterns có wireframe thumbnail.
- Bổ sung `description`/`screenshot` trên `ThemeManifest`, endpoint `DELETE /api/admin/themes/{theme_id}/revisions/{revision_id}` an toàn CAS/FK/ref-count, `Cài & Kích hoạt`, và bảng chi tiết `importPlan.items`.

---

## Non-Goals

- Không làm lộ `manifest_json`, đường dẫn đĩa hay `file_digests` trên `ThemeRevisionSummary` (`storage/theme/types.rs#L89`).
- Không cho phép xóa revision đang active, `opendash-starter`, hoặc revision của theme đang chạy `--dev-theme`.
- Không thay đổi ranh giới quyền Admin của `PatternsPage` và Studio Mode 1.

---

## Critical User Journeys (CUJs)

1. **CUJ-1 (Dựng giao diện Studio mượt không nhấp nháy):**
   - *Given* quản trị viên mở Studio Mode 1 hoặc Mode 2. *When* chỉnh nội dung, hover lên block, chuyển Tablet/Mobile (`zoom-to-fit`), bật `Browse links`, kéo rộng sidebar, hoặc nhấn `Cmd+S / Del / Cmd+D`. *Then* iframe giữ scroll không chớp trắng, hiện tên block khi hover, link chuyển đúng target trong Studio via `postMessage`.
2. **CUJ-2 (Menu Drag-and-Drop & Lưu thống nhất 1 nút):**
   - *Given* quản trị viên mở `Customize Studio → Menus`. *When* kéo-thả mục cha mang theo cả cây con, tìm trang/CPT qua `entry-table` và bấm nút Lưu duy nhất tại `StudioSidebarFooter`. *Then* cả slot và cấu trúc menu được lưu đồng bộ.
3. **CUJ-3 (Block/Pattern Wireframe & Patterns 1 bước):**
   - *Given* quản trị viên mở Catalog hoặc Pattern Library, hoặc tạo mới tại `#/patterns/new`. *When* duyệt 2 tab Theme Patterns / Synced Patterns có thumbnail wireframe hoặc bấm `Tạo & Mở trong Studio`. *Then* chèn/tạo mẫu nhanh không gặp thuật ngữ kỹ thuật.
4. **CUJ-4 (Quản lý Theme trực quan & Xóa phiên bản cũ an toàn):**
   - *Given* Admin mở Themes. *When* xem card Theme có ảnh screenshot, mô tả, ngày tạo, bấm `Cài & Kích hoạt ngay`, xem danh sách từng item khi dry-run Sample Import, hoặc xóa 1 phiên bản theme cũ không còn dùng. *Then* các thao tác kiểm tra CAS/active chuẩn xác và an toàn.

---

## Technical Plan (Architecture)

1. **Backend Theme Metadata & Xóa Revision An toàn:**
   - `cms/crates/opendash-core/src/theme/declarations.rs`: thêm `description: Option<String>` (`<= 320` ký tự) và `screenshot: Option<String>` vào `ThemeManifest`.
   - `cms/crates/opendash-core/src/theme/enqueue.rs#L47-L127`: trong `ThemeManifest::validate()`, nếu có `screenshot` thì bắt buộc qua `valid_theme_asset_path` (chữ thường), có mặt trong `manifest.assets`, và kết thúc bằng `.png`, `.jpg`, `.jpeg`, `.webp`.
   - `cms/crates/opendash-server/src/builtin_themes/{opendash-starter/theme.json,opendash-starter/assets/screenshot.png,mod.rs}`: thêm `description` + `assets/screenshot.png` và khai báo nhúng qua `include_bytes!` trong `builtin_themes/mod.rs` để `validate_theme_files` lúc khởi động khớp 100%.
   - `cms/crates/opendash-server/src/storage/theme/{types.rs,read/list.rs}`: trích xuất an toàn từ `manifest_json` để trả thêm `name`, `description`, `screenshot_url` (`/theme/{revision_digest}/{screenshot}` hoặc `/theme/dev-...`), và `created_at` trên `ThemeRevisionSummary` mà **không** serialize `manifest_json`, path hay `file_digests`.
   - Thêm endpoint `DELETE /api/admin/themes/{theme_id}/revisions/{revision_id}` (`routes/themes/packages_and_overrides/mod.rs`, `storage/theme/write.rs`, `app.rs` & `M8_WRITER_INVENTORY.md`):
     - Yêu cầu `require_admin_with_csrf` + `AdmittedMutation` + `If-Match` CAS khớp `theme_active_selection.version` (`412` nếu lệch).
     - Kiểm tra `(theme_id, revision_id)` tồn tại đúng cặp (`404` nếu không khớp); từ chối `409` nếu đang active trong `theme_active_selection`, nếu `theme_id == "opendash-starter"`, hoặc đang là `--dev-theme`.
     - Trong `BEGIN IMMEDIATE`: xóa `theme_revisions` trước, nếu không còn revision nào của `theme_id` mới xóa `theme_packages` (tuân thủ `ON DELETE RESTRICT` của `0063#L32`), tăng `theme_active_selection.version` hoặc giữ nguyên selection tùy hợp đồng ETag (trả `200 OK` + `ThemeList` mới nhất).
     - Sau commit (dưới khóa kiểm tra số tham chiếu còn lại trong `theme_revisions` cùng `revision_digest`): nếu `COUNT(*) == 0` mới xóa thư mục `themes/revisions/<digest>` trên đĩa; gọi `SiteCacheEpoch::global().bump()`. *(Ghi chú: nếu `open-theme-engine-and-p0-dx.md` đã merge trước đó, tái sử dụng hoặc hợp nhất chung 1 handler `DELETE` tránh xung đột route.)*
2. **Preview Iframe Không Nhấp Nháy & Canvas Ergonomics (`BuilderPreviewFrame.tsx` + `previewFrameHelpers.ts`):**
   - Tách logic `ResizeObserver`, tính scale `zoom-to-fit`, và chuẩn hóa HTML vào `cms/admin/src/builder/previewFrameHelpers.ts` (`<= 240` LOC) để giữ `BuilderPreviewFrame.tsx` (`590/600`) dưới 600 LOC.
   - Cơ chế cập nhật không chớp tắt:
     - Giữ `key={interactive ? 'interactive' : 'static'}` (loại bỏ `preparedSeq` khỏi `key`).
     - Khi `interactive === true`: giữ nguyên phần `<head>`/CSP/`BRIDGE_SCRIPT` và gửi thông điệp `postMessage({ type: 'od-studio-swap', html })`; bên trong `BRIDGE_SCRIPT` dùng `new DOMParser().parseFromString(html, 'text/html')` (loại bỏ mọi `<script>` và thuộc tính `on*` ở client, **tuyệt đối không dùng `innerHTML`/`insertAdjacentHTML`** để vượt qua `test-studio-ux.mjs`), ghi lại `window.scrollY`, gọi `document.body.replaceChildren(...parsedNodes)`, khôi phục `scrollY` và gọi `window.__odBlocksInit?.()` để re-bind tabs/slider/popup/gallery.
     - Khi `interactive === false` (`sandbox=""`): cập nhật `srcDoc` trực tiếp trên cùng `<iframe>` element (chỉ tạo mới khi đổi chế độ `interactive`).
     - Cập nhật `BRIDGE_SCRIPT_SHA256` trong `BuilderPreviewFrame.tsx` và `cms/admin/scripts/test-studio-ux.mjs`.
   - Khi bật `Browse links`, `BRIDGE_SCRIPT` bắt sự kiện click thẻ `<a>`, gửi `postMessage({ type: 'od-studio-navigate-href', href })` lên Studio để ánh xạ sang template/entry tương ứng (không bao giờ điều hướng iframe ra ngoài).
3. **Studio Sidebar, Shortcuts, Swatches & CPT Search (`StudioWorkspace.tsx`, `BuilderInspector.tsx`, `StudioFieldControls/*`):**
   - Kéo rộng sidebar `320px–480px` lưu `localStorage`; bổ sung phím tắt `Cmd/Ctrl+S`, `Delete/Backspace`, `Cmd/Ctrl+D`.
   - `LinkControl` & `StudioSamplePickerBar`: tìm kiếm trang/bài/CPT server-side bằng `GET /api/admin/content-types/{type_key}/entry-table` (`queryContentEntryTable`).
   - `ColorSwatchControl`: lấy bảng màu swatch động từ `ThemeOptionsSnapshot` hiện hành (các field kiểu `color` và giá trị mặc định của chúng) kết hợp bộ fallback tĩnh + validation mã hex.
   - `SpacingBoxControl` / `TailwindGapControl`: dùng preset `None / XS / S / M / L / XL + Custom px`, lưới `2×2` dễ nhìn; xác nhận `Revert to default cards` bằng `ConfirmDialog`.
4. **Menu Drag-Drop, Lưu Thống Nhất & Patterns / Themes UI:**
   - Tách hook `cms/admin/src/studio/useStudioMenuSave.ts` (`<= 140` LOC) và `cms/admin/src/studio/StudioMenuDragDrop.tsx` (`<= 220` LOC, dùng `moveSubtree` từ `StudioMenuMoveHelpers.ts` của Gói 1) để không vượt trần `StudioMenuManager.tsx` (`1014/1014`) và `StudioWorkspace.tsx` (`1405`), hợp nhất lưu menu + slot qua nút Lưu tại `StudioSidebarFooter.tsx`.
   - `ThemesPanel.tsx`: hiển thị thẻ Theme có screenshot, mô tả, ngày cài, nút `Cài & Kích hoạt ngay` (gọi tuần tự `POST /api/admin/themes` → lấy `selection.version` mới nhất → `PUT /api/admin/themes/active`; nếu cài thành công `201` mà kích hoạt gặp `409`/`412` thì hiển thị thông báo rõ cho phép bấm Kích hoạt lại ngay trên card), nút xóa revision (`ConfirmDialog`), và `ThemeImportDryRunPreview.tsx` hiển thị bảng `importPlan.items`.

---

## Alternatives Considered

- **Giữ `iframe.srcdoc` cho cả chế độ interactive:** Bị bác bỏ vì gán lại `srcdoc` vẫn tải lại toàn bộ document và phá trạng thái scroll/focus bên trong iframe; dùng `DOMParser` + `replaceChildren` trên `interactive` giữ nguyên trang mà vẫn tuyệt đối an toàn CSP (không dùng `innerHTML`).
- **Tự mở rộng endpoint `entries-resolve` để tìm kiếm:** Bị bác bỏ vì `entry-table` đã có sẵn bộ tìm kiếm `q` đầy đủ phân quyền cho mọi CPT.

---

## Non-Functional Requirements

- **Bảo mật & CSP:** `BRIDGE_SCRIPT` phải khớp `BRIDGE_SCRIPT_SHA256`, không dùng `innerHTML`/`insertAdjacentHTML`; `screenshot` của Theme chỉ qua `valid_theme_asset_path` + `manifest.assets`.
- **Giới hạn LOC:** Bảo toàn nghiêm ngặt `StudioMenuManager.tsx` (`<= 1014`), `StudioWorkspace.tsx` (`<= 1405`), `BuilderInspector.tsx` (`<= 820`), `BuilderPreviewFrame.tsx` (`<= 600` qua `previewFrameHelpers.ts`), và `ThemesPanel.tsx` (`<= 600` qua `ThemeImportDryRunPreview.tsx`).

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | LOC / Cap | Summary |
| --- | --- | --- | --- |
| `cms/crates/opendash-core/src/theme/{declarations.rs,enqueue.rs}` | Modify | `<= 430` / `<= 420` | Thêm `description`, `screenshot` vào `ThemeManifest` và validate tại `enqueue.rs`. |
| `cms/crates/opendash-server/src/builtin_themes/{mod.rs,opendash-starter/theme.json,opendash-starter/assets/screenshot.png}` | Modify / Create | `<= 300` | Nhúng `assets/screenshot.png` và thêm mô tả cho `opendash-starter`. |
| `cms/crates/opendash-server/src/storage/theme/{types.rs,read/list.rs,write.rs}` & `routes/themes/{packages_and_overrides/mod.rs,mod.rs}` | Modify | `<= 550` each | Trả `name`, `description`, `screenshot_url`, `created_at` an toàn; endpoint `DELETE .../revisions/{revision_id}`. |
| `cms/crates/opendash-server/src/app.rs` & `docs/contracts/M8_WRITER_INVENTORY.md` | Modify | `<= 883` | Đăng ký route xóa revision theme và cập nhật Writer Inventory. |
| `cms/admin/src/api/themes.ts` | Modify | `<= 340 / 600` | Type mở rộng cho `ThemeRevisionSummary` và `deleteThemeRevision`. |
| `cms/admin/src/builder/{previewFrameHelpers.ts,BuilderPreviewFrame.tsx,BuilderInspector.tsx,PatternLibraryModal.tsx}` & `StudioFieldControls/*` & `cms/admin/scripts/test-studio-ux.mjs` | Create / Modify | `<= 240` / Under caps | Cập nhật `DOMParser` không chớp, `BRIDGE_SCRIPT_SHA256`, `test-studio-ux.mjs`, `zoom-to-fit`, `Browse links`, preset spacing, theme swatches, hex validation, `ConfirmDialog`, searchable `LinkControl` qua `entry-table`, Pattern modal 2 tab có wireframe thumbnails. |
| `cms/admin/src/studio/{StudioWorkspace.tsx,StudioPreviewPane.tsx,StudioSidebarFooter.tsx,StudioBlockCatalog.tsx,StudioBlockTree.tsx,StudioSamplePickerBar.tsx,StudioMenuManager.tsx,StudioMenuDragDrop.tsx,useStudioMenuSave.ts,StudioBlockWireframe.tsx}` | Modify / Create | Under caps | Resizable sidebar, `onHoverNode` pill, phím tắt `Cmd+S/Del/Cmd+D`, kéo-thả menu + 1 nút Lưu chung tại `StudioSidebarFooter`, wireframe catalog, sample picker tìm kiếm. |
| `cms/admin/src/features/patterns/PatternsPage.tsx` & `features/library/TemplateLibraryPage.tsx` | Modify | `<= 360` each | Auto-slug + 1-step `Tạo & Mở trong Studio` (Admin-only), plain-language Template Library + search + link Studio. |
| `cms/admin/src/features/themes/{ThemesPanel.tsx,ThemeImportDryRunPreview.tsx,ThemeOptionsForm.tsx}` | Modify / Create | `<= 580` / `<= 160` / `<= 320` | Card theme có screenshot/mô tả/thời gian, `Cài & Kích hoạt`, `Xóa revision`, bảng chi tiết dry-run items, ẩn JSON thô. |
| `cms/scripts/studio_ux_polish_e2e.py` & `cms/l10n/{opendash.pot,vi.po}` | Create / Modify | — | Playwright E2E Studio/Themes/Patterns và cập nhật gettext. |

---

### Slice S01: Backend Theme Metadata & Xóa Revision Không Dùng

- **Dependencies:** Gói 1 & Gói 2 đã merge vào `main`.
- **File Ownership:** `opendash-core/src/theme/{declarations.rs,enqueue.rs}`, `opendash-server/src/{app.rs,storage/theme/*,routes/themes/*,builtin_themes/mod.rs,builtin_themes/opendash-starter/*}`, `docs/contracts/M8_WRITER_INVENTORY.md`.
- **Acceptance Criteria:**
  - [ ] `ThemeManifest` hỗ trợ `description` và `screenshot` được validate tại `enqueue.rs`; `builtin_themes/mod.rs` nhúng `assets/screenshot.png` và `opendash-starter` vượt qua `--check-theme`.
  - [ ] `GET /api/admin/themes` trả `name`, `description`, `screenshot_url`, `created_at` không lộ raw manifest hay path.
  - [ ] `DELETE /api/admin/themes/{theme_id}/revisions/{revision_id}` kiểm `If-Match` CAS, ownership `(theme_id, revision_id)`, chặn `409` nếu active/`opendash-starter`/dev-theme, tuân thủ thứ tự FK xóa `theme_revisions` trước `theme_packages`, chỉ xóa đĩa khi hết ref digest, và bump cache.
- **Rollback:** `git revert` commit `S01` trên `feat/studio-themes-patterns-ux-polish`.

### Slice S02: Studio Preview Không Nhấp Nháy, Hover, Resizable Sidebar & Inspector Polish

- **Dependencies:** `S01` (hoặc thực hiện frontend độc lập trước khi ghép `S04`).
- **File Ownership:** `builder/{previewFrameHelpers.ts,BuilderPreviewFrame.tsx,BuilderInspector.tsx,StudioFieldControls/{basic,color_media,link_richtext,spacing}.tsx}`, `studio/{StudioPreviewPane.tsx,StudioBlockTree.tsx,StudioSamplePickerBar.tsx}`, `cms/admin/scripts/test-studio-ux.mjs`.
- **Acceptance Criteria:**
  - [ ] Interactive preview swap dùng `DOMParser` + `replaceChildren` qua `postMessage` giữ nguyên vị trí cuộn, không dùng `innerHTML` và khớp `BRIDGE_SCRIPT_SHA256` trong `test-studio-ux.mjs`; static preview đổi `srcDoc` không đổi `key`.
  - [ ] Hover canvas hiển thị nhãn block; Tablet/Mobile có `zoom-to-fit`; `Browse links` gửi `postMessage` chuyển target an toàn; phím tắt `Cmd+S/Del/Cmd+D` hoạt động.
  - [ ] Preset Spacing/Color thân thiện + theme swatches từ `ThemeOptionsSnapshot`; `LinkControl` & `StudioSamplePickerBar` tìm kiếm CPT qua `entry-table`.
- **Rollback:** `git revert` commit `S02` trên `feat/studio-themes-patterns-ux-polish`.

### Slice S03: Menu Drag-and-Drop + Lưu Thống Nhất & Patterns / Library Hợp Nhất

- **Dependencies:** `S02`.
- **File Ownership:** `studio/{StudioWorkspace.tsx,StudioSidebarFooter.tsx,StudioMenuManager.tsx,StudioMenuDragDrop.tsx,useStudioMenuSave.ts,StudioBlockCatalog.tsx,StudioBlockWireframe.tsx}`, `builder/PatternLibraryModal.tsx`, `features/patterns/PatternsPage.tsx`, `features/library/TemplateLibraryPage.tsx`.
- **Acceptance Criteria:**
  - [ ] `StudioWorkspace` hỗ trợ kéo rộng sidebar `320–480px`; `StudioMenuManager` hỗ trợ kéo-thả giữ nguyên cây con (dùng `StudioMenuMoveHelpers.ts` từ Gói 1) và lưu thống nhất qua nút Lưu tại `StudioSidebarFooter` thông qua `useStudioMenuSave.ts`.
  - [ ] Block Catalog & Pattern Library hiển thị wireframe thumbnail, gộp 2 tab Theme Patterns + Synced Patterns, giữ nút mở Pattern Library mọi lúc.
  - [ ] `PatternsPage` tạo pattern 1 bước kèm auto-slug (Admin-only); `TemplateLibraryPage` có tìm kiếm và ẩn thuật ngữ kỹ thuật.
- **Rollback:** `git revert` commit `S03` trên `feat/studio-themes-patterns-ux-polish`.

### Slice S04: Giao diện Card Theme, Dry-Run Chi Tiết, L10n, Kiểm chứng Tầng 1 & Drift Audit

- **Dependencies:** `S01`, `S03`.
- **File Ownership:** `api/themes.ts`, `features/themes/{ThemesPanel.tsx,ThemeImportDryRunPreview.tsx,ThemeOptionsForm.tsx}`, `cms/scripts/studio_ux_polish_e2e.py`, `cms/l10n/{opendash.pot,vi.po}`, `docs/designs/SITEMAP.md`.
- **Acceptance Criteria:**
  - [ ] `ThemesPanel` hiển thị ảnh screenshot, tên, mô tả, ngày tạo, nút `Cài & Kích hoạt` tuần tự có xử lý lỗi phần kích hoạt, nút xóa revision có `ConfirmDialog` + `If-Match`, và bảng liệt kê chi tiết `importPlan.items` trong `ThemeImportDryRunPreview.tsx`.
  - [ ] Tầng 1 (`check-standards`, `check-plans`, `cargo fmt`, `npm run build`, `check-i18n`, `test:nav`, `test:fields`, `test-studio-ux`, `run-tests.py --changed`), `studio_ux_polish_e2e.py` và Drift Audit PASS.
- **Rollback:** `git revert` commit `S04` trên `feat/studio-themes-patterns-ux-polish`.

---

### Verification Plan

- **Tầng 0 (giữa `S01`–`S03`):** `python3 cms/scripts/run-tests.py --check && npm --prefix cms/admin run typecheck`
- **Tầng 1 (một đợt sau `S04`):**
  ```bash
  python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
  python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
  python3 .agents/scripts/check-agent-artifacts.py
  cargo fmt --manifest-path cms/Cargo.toml --all --check
  npm --prefix cms/admin run build
  node cms/scripts/check-i18n.mjs
  npm --prefix cms/admin run test:nav && npm --prefix cms/admin run test:fields
  node cms/admin/scripts/test-studio-ux.mjs
  python3 cms/scripts/run-tests.py --changed
  git diff --check
  ```
- **Playwright E2E:** Chạy `python3 cms/scripts/studio_ux_polish_e2e.py` trên Chrome thực tế (kiểm iframe không chớp/mất scroll, hover label, kéo-thả menu + lưu 1 bước, Pattern Library 2 tab, Theme card + xóa revision + dry-run item list) và thực hiện `/egm-drift-report`.

## Implementation reconciliation (2026-11-30)

- Baseline thực thi `origin/main@642f71f5` sau Gói 2. Các trường metadata đã tồn tại trên manifest; mở rộng validation và projection, không tạo kiểu trùng.
- Tái sử dụng handler/storage xóa revision hiện hữu (trước đây chưa đăng ký route), gắn route có cả theme/revision và kiểm ownership trong writer. Xóa revision giữ options/secrets/content của website.
- Theo chỉ thị repo, viết regression tests cùng slice nhưng chỉ chạy test/build khi hoàn tất S04; giữa S01–S03 chỉ Tầng 0. Spec giữ Approved đến Owner chốt merge.

- Preview bridge được tách vào `previewFrameBridge.ts` để giữ component dưới trần LOC; hash vẫn kiểm chứng bằng test Studio. `__odBlocksInit` trước đây là boolean, nay là hàm rebind có AbortController dọn listener/timer cũ; preview chỉ nạp đúng public blocks runtime đã tin cậy để block mới chèn hoạt động mà không reload iframe.

- Một nút Lưu chung gọi menu writer trước, rồi slot writer hiện hữu; không biến hai endpoint thành một transaction mới. Nếu menu gặp 401/412, giữ menu và slot drafts, không tiếp tục ghi các phần khác.
- Bật Browse links trên Mode 1 tĩnh chuyển iframe sang opaque script-enabled bridge; mặc định static vẫn sandbox không script. Modal Pattern giữ tab đang chọn khi catalog theme refresh.

## Merge closure (2026-11-30)

Owner authorized “merge dọn gói 3 và triển khai tiếp gói 4”. [Feature PR #641](https://github.com/thientran2359/opendash-cms/pull/641) merged at `602de24cbe2bd950d986679e80dce0f031d5a00f`, verified feature head `370b9d8e`. [Verification evidence](../verification/2026-11-30-studio-themes-patterns-ux-polish-checkpoint.md): 462 unique Rust tests passed, 1 ignored; Chrome E2E 15/15; Tier-1 gates passed, no open drift blocker. Tier-2 release was not run.
