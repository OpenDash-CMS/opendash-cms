# Nâng cấp An toàn Dữ liệu, Phản hồi Trạng thái & Vá lỗi UX Toàn diện Admin CMS (Gói 1)

* **Status:** Verified
* **Approved By:** Owner
* **Approval Evidence:** Owner approved all 4 Admin UX specs in chat on 2026-11-28 ("đồng ý triển khai toàn bộ")
* **Author:** Orion / Elephant
* **Date:** 2026-11-28
* **Baseline:** `main@4bd2427` (approved design); implementation rebased onto `origin/main@dd718d18` on 2026-11-29.
* **Migrations:** Không có (0 SQL migration; giữ nguyên schema của baseline triển khai, bao gồm migrations `0065` và `0066` đã có trên `main`).
* **Worktree / Branch:** `feat/admin-ux-safety-bugfixes` (Lộ trình tuần tự: **Gói 1** → Gói 2 → Gói 3 → Gói 4)
* **Goldfish Review:** 3-agent Goldfish (egm-design, egm-codebase-details, egm-implementation-readiness) · 2026-11-28 · main@4bd2427 · all Blockers/Majors resolved

---

## Overview

Đặc tả này là **Gói 1** (được merge trước Gói 2–4) trong lộ trình 4 gói nâng cấp UX quản trị viên cho OpenDash CMS. Gói 1 tập trung xử lý toàn bộ các lỗi đang gây **mất dữ liệu âm thầm**, **phản hồi thành công bị ẩn**, **lỗi logic nhập liệu/trạng thái thực tế** và **sự thiếu nhất quán của Design System & hộp thoại xác nhận** trên toàn bộ Admin UI, với phạm vi tối thiểu ở backend (chỉ bổ sung `setup_required: bool` vào `GET /api/health`) và **0 SQL migration**.

---

## The Problem

Qua rà soát toàn bộ mã nguồn `cms/admin/src/` và `cms/crates/opendash-server/src/` trên `main@4bd2427`, xác nhận các lỗi thực tế sau:

1. **Rủi ro mất dữ liệu âm thầm:**
   - Bài viết chứa Builder blocks (`<!-- od:... -->`) vẫn mở được nút `Open Text Editor` tại `PanelRegionRenderer.tsx#L241-L273`; khi gõ, `serializeCleanRichHtml` trong `StudioRichTextLightbox.tsx#L75-L80` bỏ qua `Node.COMMENT_NODE` và xóa sạch toàn bộ Builder blocks.
   - Đóng/quay lại trong Studio Mode 1 Templates (`StudioWorkspace.tsx#L364-L395`) gọi `hydrateTemplateTarget(null)` làm trắng `templateDoc`; `StudioMenuManager.tsx#L316,L479-L485` không nối `menuDirty` vào `mode1Dirty` và `moveItem` làm tách/mồ côi mục con; `ThemeOptionsForm.tsx#L96-L128` ghi đè `draft` khi đổi tab ngôn ngữ.
   - `App.tsx:mayLeave` (`#L246-L302`) và `handleLogout` (`#L545`) bỏ sót dirty guard cho `FieldGroupsWorkspace` / `FieldGroupEditorPage`, `OptionsPagesListPage`, `CustomOptionsPageView`, `TaxonomyDefinitionsPage`, form tạo term nhúng ở `TaxonomyPage` (`taxonomyMode === 'list'`), `EntryListPage` Quick Edit, `MultilingualSettingsPage`, `LanguagePacksPanel`, `SmtpSettingsPanel`, `ContactPanel`, `UsersPanel`, `UserProfilePanel`, và `PluginsPanel`, đồng thời không dọn `schemaDirty` khi người dùng xác nhận rời.
   - Nút `Reload` / `Discard` tại `GeneralSettingsPanel`, `SeoPanel`, `PermalinkSettingsPage`, `ContentTypeSchemaSettings` xóa sạch thay đổi không hỏi xác nhận.
2. **Phản hồi thành công bị ẩn:**
   - `styles.css#L401-L402` đặt `.od-topbar #status:not(.error) { display: none; }` khiến mọi thông báo thành công qua `AuthPanel.tsx#L138-L180` (`#status`, ví dụ `useAdminPlugins.ts` hoặc Sync Dev Manifest) biến mất hoàn toàn.
   - `StudioWorkspace.tsx#L1152-L1160` chỉ render banner khi có lỗi/xung đột, bỏ qua mọi `setStatus(msg, false)` (lưu, chèn pattern/media, reset template).
3. **Lỗi nhập liệu, trạng thái và accessibility:**
   - `ContactPanel.tsx#L381-L390` vừa `join(', ')` vừa `split(',')` ngay lúc gõ khiến trường `select` bị nuốt dấu phẩy.
   - `SingleEditWorkspace.tsx#L71-L80` và `fieldBuilderHelpers.ts#L48-L57` không đổi `đ/Đ → d`, và tiêu đề bắt đầu bằng chữ số biến thành `item-xxxx` đổi liên tục theo từng phím.
   - `PublishBoxPanel.tsx#L266-L286` sau khi chuyển `Published → Draft` và bấm `OK` vẫn giữ nút chính `Publish post` gọi `onSave('published')`; `customCreatedAt`/`customUpdatedAt` không nằm trong `EditorDraftStore` nên bị lệch dirty và dùng múi giờ trình duyệt thay vì `siteTimezone`.
   - `useSingleEditRevisions.ts#L245` / `useStudioMode2Revisions.ts#L218` / `useEntryAutosave.ts#L150` để `bannerPendingDecision = true` khóa vĩnh viễn Autosave nếu người dùng gõ tiếp mà bỏ qua banner.
   - `FieldGroupEditorPage.tsx#L301`, `FieldSpecEditorCard.tsx#L404`, `StructureControls.tsx#L102-L212`, `ContentTypeColumnsEditor.tsx#L86` dùng `key={idx}` làm lệch state khi đổi thứ tự/xóa dòng; `FieldSpecEditorCard` còn lỗi `keyManuallyEdited` từ field thứ 2, trùng key khi nhân bản sub-field, mất field settings chung khi đổi kiểu, và hiện checkbox `Responsive` ngoài ngữ cảnh `studio_block`.
   - Các lỗi cụ thể khác: `TermPickerGroupBody.tsx#L82` ẩn chip khi `hierarchical + select + multiple`; `TermEditPage.tsx#L364` chặn nhập số âm cho `sortOrderText` và cho Editor bấm Save khi không có trường sửa được; `RedirectFormModal.tsx#L243` khóa nút Save sau khi chọn `Keep draft` và dùng chung `redirectsDraftStore` giữa 2 tab; `BackupsPanel.tsx` dùng `tone="info"` cho lỗi validation, nuốt lỗi job nền trong `data.jobs`, đóng `ConfirmDialog` trước khi xóa xong; `UserProfilePanel` & `EditorLayoutConfigurator` kẹt loading vô hạn khi tải lỗi; `EntryListColumns.tsx#L44` không validate `term_id`; `CustomOptionsPageView.tsx#L376` có ternary chết cho `label_placement === 'left'` và thiếu client validation; `OptionsPagesListPage.tsx#L148` không reset `menuPosText`; `UnifiedFieldForm.tsx#L142` dùng chung `activeTabKey` cho tab lồng nhau; `LocationRulesBuilder.tsx#L147-L164` thiếu `<datalist>`; `StudioSidebarHeader.tsx#L99` hiện sai phụ đề ở Mode 2; `TailwindGapControl` (`basic.tsx#L205`) xuất `aria-label="undefined (Tailwind)"`; `MediaPicker.tsx` thiếu `.trim()`, thiếu `<select>` trong Tab-trap, bỏ qua `validateImageUpload` & `formatMediaBytes`, và im lặng khi đạt `maxItems`.
4. **Thiếu nhất quán UI & hộp thoại xác nhận:**
   - `FormPrimitives.tsx` phụ thuộc `.od-legacy-scope`, khiến `#/plugins/install` và `DeclarativePluginUi` (`AdminShell.tsx#L554`) mất viền/padding input.
   - 3 kiểu tab (`AdminTabs`, `LocaleTabs`, `DeclarativePluginUi`) khác nhau về style và điều hướng phím mũi tên; `ContactPanel` và `AdminContributionRenderer` dùng bảng màu `slate/sky`; `AdminButton` thiếu `loading`; `ConfirmDialog` thiếu class `od-modal-dialog` và `testId-cancel`.
   - `AuthPanel` luôn hiện `Set up admin (first time)` ngay cả khi đã có admin, thiếu `<label>`, thiếu hiện/ẩn mật khẩu.
   - 50 lời gọi `window.confirm` rải rác trên **25 file** trong `cms/admin/src/` (cùng local dialog riêng ở `MultilingualSettingsPage.tsx#L37` và 2 modal không phải `<dialog>`: `RedirectFormModal`, `CsvImportModal`).

---

## Goals

- Chấm dứt các lỗi mất dữ liệu trên RichText/Builder, Studio Template/Menu, Theme Options, Autosave và toàn bộ điều hướng `mayLeave` / `beforeunload`.
- Hiển thị đầy đủ phản hồi thành công (Toast / inline banner) tại `AdminShell`/`AuthPanel` và `StudioWorkspace` mà không phá selector `#status` hiện có.
- Vá trọn vẹn toàn bộ lỗi nhập liệu, trạng thái, key React, validation và accessibility đã xác minh trong mã nguồn.
- Thống nhất toàn bộ 50 lời gọi `window.confirm` trên 25 file (và `MultilingualSettingsPage.tsx#L37`) sang `<ConfirmDialog>`, đồng bộ bộ kiểm thử Playwright E2E, và giữ mọi file tuân thủ nghiêm ngặt giới hạn LOC (`loc-baseline.json` / `<= 600`).

---

## Non-Goals

- Không làm lộ phiên bản binary CMS (`version`) trên route công khai chưa đăng nhập `GET /api/health` (chỉ hiển thị trong khu vực Admin ở Gói 4).
- Không bổ sung tính năng lớn mới (Inline RichText đầy đủ, Dashboard mở rộng, Search server-side Media/Contact/Users, Menu drag-drop, Theme screenshots) — các hạng mục này nằm ở Gói 2–4.
- Không thêm SQL migration và không thêm dependency npm/Cargo mới.

---

## Critical User Journeys (CUJs)

1. **CUJ-1 (Bảo vệ Builder & Lưu bản nháp an toàn):**
   - *Given* bài viết chứa Builder blocks (`<!-- od:... -->`). *When* mở Single Edit. *Then* nút `Open Text Editor` của `body` bị khóa kèm cảnh báo rõ và CTA `Edit with Builder`, không thể vô tình xóa blocks bằng RichText.
2. **CUJ-2 (Thông báo thành công & Async Dirty Navigation Guard):**
   - *Given* Admin đang sửa dở ở bất kỳ màn hình nào (Field Groups, Options Pages, Quick Edit, Taxonomy, Settings, Contact, Users, Plugins, Studio Menu/Template, Theme Options). *When* bấm link điều hướng trên sidebar, nút Back/Forward trình duyệt hoặc nút Reload/Discard. *Then* URL/history giữ nguyên vị trí hiện tại và mở `<ConfirmDialog>` xác nhận bất đồng bộ; khi đồng ý mới chuyển trang và dọn sạch dirty flags. Mọi thao tác thành công hiển thị toast rõ ràng.
3. **CUJ-3 (Nhập liệu chính xác trên Form, Slug, Field Group, Taxonomy & Redirect):**
   - *Given* biên tập viên gõ `"Đánh giá 2026"` hoặc `"2026 Roadmap"`, nhập nhiều lựa chọn dấu phẩy ở Contact Form Select, đổi thứ tự trường Field Group/Repeater, chọn nhiều term phân cấp dạng select, nhập thứ tự âm ở Term, hoặc chọn `Keep draft` khi xung đột `412` Redirect. *When* nhập và lưu. *Then* không nuốt dấu phẩy, giữ đúng `đ → d` và chữ số đầu slug, không lẫn state giữa các dòng, và vẫn lưu tiếp được sau `Keep draft`.
4. **CUJ-4 (`ConfirmDialog` thống nhất & E2E xanh):**
   - *Given* mọi hành động xóa/hủy/bỏ thay đổi nội trang. *When* người dùng kích hoạt. *Then* mở `<dialog>` chuẩn (`ConfirmDialog`) với `Escape`, click backdrop, loading state `busy` khi xử lý bất đồng bộ; 7 bộ Playwright E2E vượt qua đầy đủ.

---

## Technical Plan (Architecture)

1. **Backend bổ sung nhỏ ở `GET /api/health` (bảo mật, không lộ `version` công khai):**
   - Tạo module mới `cms/crates/opendash-server/src/storage/auth_bootstrap.rs` (`<= 60` LOC, không chạm `storage/auth.rs` đang ở `598/600` LOC) cung cấp `pub async fn is_setup_required(db: &SqlitePool) -> bool` truy vấn `bootstrap.initialized`.
   - `cms/crates/opendash-server/src/routes/health.rs`: chỉ thêm `setup_required: bool` vào `Health` (giữ nguyên toàn bộ trường hiện có, không thêm `version` ra endpoint chưa xác thực).
2. **Toast Feedback & Async Dirty-Navigation State Machine (`AdminShell`, `AuthPanel`, `App`):**
   - Tạo `cms/admin/src/components/ToastBanner.tsx` (`<= 120` LOC): hiển thị thông báo thành công/thông tin/lỗi rõ ràng (nút đóng `×`, tự ẩn sau 5s nếu không phải lỗi). Trong `AuthPanel.tsx`, giữ `#status` cho cả lỗi đăng nhập khi chưa login lẫn thông báo sau khi login, bỏ CSS `.od-topbar #status:not(.error) { display: none; }` trong `styles.css`.
   - Trong `StudioWorkspace.tsx`: render `notice` thành công (`tone="success"`) trên vùng thông báo Studio (không chỉ render khi `error || conflict || blocked`).
   - Tạo `cms/admin/src/shell/useAdminDirtyNavigation.ts` (`<= 220` LOC, giữ `App.tsx <= 879` LOC): quản lý bản đồ dirty đa màn hình và **máy trạng thái điều hướng bất đồng bộ** thay thế `window.confirm` đồng bộ trong `mayLeave` & `handleLogout`:
     - Khi `navigateHash` hoặc `hashchange`/`popstate` (`synchronize`) phát hiện có dirty flag: lập tức giữ/khôi phục hash & history index hiện tại qua `undoingHistoryRef` (như logic delta hiện có), lưu `pendingNavigation: { destination | kind: 'logout', message, onApproved }` vào state để mở `<ConfirmDialog testId="unsaved-leave-dialog">`.
     - Khi người dùng bấm xác nhận trên `<ConfirmDialog>`: chạy hook dọn draft tương ứng (Studio/Permalinks/Reading/Redirects/reset `schemaDirty`/`termDirty`/`settingsDirty`) rồi thực thi `applyAcceptedRoute(destination)` + `pushState`/`replaceState` hoặc logout.
3. **Thống nhất `ConfirmDialog` & Đồng bộ Playwright E2E:**
   - Mở rộng `ConfirmDialog.tsx`: thêm class `od-modal-dialog`, giữ `testId` tùy chỉnh mặc định là `'confirm-dialog'`, thêm `data-testid={`${testId}-cancel`}` cho nút Hủy, giữ `data-testid={`${testId}-confirm`}` (hoặc prop tương thích cho các dialog hiện có như `BackupsPanel`, `MediaDetailsPanel`, `ContactPanel`, `LanguagePacksPanel`, `FieldGroupsListPage`) và hỗ trợ `busy`.
   - Tạo `cms/admin/src/components/useConfirmDialog.ts` (`<= 100` LOC) và `cms/admin/src/features/content/useEntryListConfirms.ts` (`<= 140` LOC, giữ `EntryListPage.tsx <= 1757` LOC) để thay thế toàn bộ 50 lời gọi `window.confirm` trên 25 file + dialog nội bộ tại `MultilingualSettingsPage.tsx#L37` mà không vượt trần `loc-baseline.json`.
   - Bổ sung `confirm_dialog(page, test_id=...)` / `cancel_dialog(page, test_id=...)` trong `cms/scripts/e2e_helpers.py` và cập nhật các script E2E dùng `page.on("dialog")` cho hành động nội trang (`admin_sidebar_ia_e2e.py`, `revisions_autosave_e2e.py`, `manual_redirects_404_e2e.py`, `entry_lifecycle_bulk_actions_e2e.py`, `entry_lifecycle_quick_edit_e2e.py`, `entry_lifecycle_trash_e2e.py`, `acf_content_structure_e2e.py` — riêng `beforeunload` giữ nguyên cơ chế dialog trình duyệt).
4. **Tách Helper Giữ Vững Trần `loc-baseline.json` (Zero Ratchet Breakage):**
   - `cms/admin/src/features/options-pages/OptionsPageFormCard.tsx` (`<= 240` LOC): tách form sửa/tạo khỏi `OptionsPagesListPage.tsx` (`600/600`).
   - `cms/admin/src/features/editor/singleEditHelpers.ts` (`<= 180` LOC): tách `slugFromTitle` (hỗ trợ `đ/Đ → d`, tiêu đề bắt đầu bằng số), timezone helpers & validation khỏi `SingleEditWorkspace.tsx` (`1354/1354`).
   - `cms/admin/src/studio/StudioMenuMoveHelpers.ts` (`<= 120` LOC): tách `moveSubtree` (kéo cả cây con khi đổi vị trí mục cha) khỏi `StudioMenuManager.tsx` (`1014/1014`).
   - Toàn bộ thay đổi trong `QuickEditForm.tsx` (`873/876`) và `EntryListPage.tsx` (`1746/1757`) rút gọn qua helper ngoài.

---

## Alternatives Considered

- **Giữ `window.confirm` cho `App.tsx:mayLeave` và chỉ đổi ở các panel con:** Bị bác bỏ vì điều hướng rời trang và đăng xuất cũng thuộc trải nghiệm quản trị; xử lý bằng máy trạng thái `pendingNavigation` + `undoingHistoryRef` giải quyết triệt để và nhất quán 100%.
- **Thêm trường `is_setup_required` vào `storage/auth.rs`:** Bị bác bỏ vì `storage/auth.rs` đang ở `598/600` LOC (còn đúng 2 dòng trống trước ngưỡng lỗi `check-standards.py`); tách `storage/auth_bootstrap.rs` tuân thủ chuẩn module nhỏ.

---

## Non-Functional Requirements

- **An toàn dữ liệu & Bảo mật:** Không rò rỉ phiên bản CMS ở `/api/health`; khóa Visual RichText triệt để khi có `<!-- od:... -->`; bảo toàn draft khi gặp `401`/`412` hoặc rời trang.
- **Accessibility:** 100% dialog dùng `<dialog className="od-modal-dialog">` (`Escape`, backdrop click, focus); `AuthPanel` đủ `<label>`; `LocaleTabs` và `DeclarativePluginUi` hỗ trợ Arrow/Home/End với roving `tabIndex`.
- **Giới hạn LOC & DB:** `0` SQL migration; tuân thủ `loc-baseline.json` và trần `600` LOC ở mọi file mới.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | LOC / Cap | Summary |
| --- | --- | --- | --- |
| `cms/crates/opendash-server/src/storage/auth_bootstrap.rs` & `storage/mod.rs` | Create / Modify | `<= 60` / `<= 250` | Hàm `is_setup_required(db)` truy vấn bảng `bootstrap`. |
| `cms/crates/opendash-server/src/routes/health.rs` | Modify | `<= 80 / 600` | Thêm `setup_required: bool` vào `Health` (không lộ `version`). |
| `cms/admin/src/api/client.ts` | Modify | `<= 330 / 600` | Thêm `setup_required?: boolean` vào `HealthResponse`. |
| `cms/admin/src/components/{ConfirmDialog.tsx,useConfirmDialog.ts,ToastBanner.tsx,AdminPrimitives.tsx,FormPrimitives.tsx,LocaleTabs.tsx}` | Modify / Create | `<= 280` each | Chuẩn `ConfirmDialog` (`od-modal-dialog`, `testId-cancel`, `busy`), `useConfirmDialog`, `ToastBanner`, `AdminButton.loading`, `FormPrimitives` Tailwind, `LocaleTabs` roving `tabIndex`. |
| `cms/admin/src/styles.css` | Modify | `<= 520 / 600` | Xóa ẩn `#status:not(.error)` và bổ sung style toast rõ ràng. |
| `cms/admin/src/shell/{useAdminDirtyNavigation.ts,AdminShell.tsx,AuthPanel.tsx}` & `cms/admin/src/App.tsx` | Create / Modify | `<= 220` / `<= 595` / `<= 240` / `<= 879` | Async navigation state machine cho `mayLeave`/`handleLogout`, wire `onDirtyChange` đủ màn hình, `ToastBanner`, `AuthPanel` (`!setup_required`, `<label>`, toggle mật khẩu), `min-w-0` card Plugins. |
| `cms/admin/src/studio/{StudioWorkspace.tsx,StudioSidebarHeader.tsx,StudioMenuManager.tsx,StudioMenuMoveHelpers.ts}` | Modify / Create | `<= 1405` / `<= 160` / `<= 1014` / `<= 120` | Hiện notice thành công; giữ draft Template khi Back; nối `menuDirty` & `moveSubtree`; sửa subtitle Mode 2. |
| `cms/admin/src/builder/{BuilderEditorCore.tsx,StudioRichTextLightbox.tsx,StudioFieldControls/basic.tsx}` | Modify | `<= 550` / `<= 360` / `<= 320` | Fix `aria-label` ở `TailwindGapControl`; thay `window.confirm` bằng `ConfirmDialog`. |
| `cms/admin/src/features/editor/{singleEditHelpers.ts,SingleEditWorkspace.tsx,PanelRegionRenderer.tsx,PublishBoxPanel.tsx,EditorDraftStore.ts}` | Create / Modify | `<= 180` / `<= 1354` / `<= 781` / `<= 350` / `<= 280` | Khóa Visual RichText khi có `<!-- od:... -->`; fix `slugFromTitle` (`đ/Đ`, số đầu); fix Publish CTA về Draft; timestamp trong `EditorDraftStore` theo `siteTimezone`. |
| `cms/admin/src/features/revisions/{useSingleEditRevisions.ts,useStudioMode2Revisions.ts,useEntryAutosave.ts,useStudioMode2Actions.ts}` | Modify | `<= 360` each | Không để banner autosave bị bỏ qua làm tắt autosave; thay `window.confirm` sang `ConfirmDialog`. |
| `cms/admin/src/features/field-groups/{FieldGroupsWorkspace.tsx,FieldGroupEditorPage.tsx,FieldSpecEditorCard.tsx,LocationRulesBuilder.tsx,fieldBuilderHelpers.ts}` | Modify | `<= 580` each | Nối `onDirtyChange`, `uid` ổn định, fix `keyManuallyEdited`, duplicate key, bảo toàn props khi đổi type, `đ/Đ`, ẩn `Responsive` ngoài studio, render `<datalist>`. |
| `cms/admin/src/fields/{UnifiedFieldForm.tsx,controls/StructureControls.tsx}` | Modify | `<= 580` / `<= 420` | Scope `activeTabKey` theo path; cấp `uid` ổn định cho Repeater rows. |
| `cms/admin/src/features/content/{useEntryListConfirms.ts,EntryListPage.tsx,EntryListColumns.tsx,QuickEditForm.tsx,ContentTypeSchemaSettings.tsx,ContentTypeColumnsEditor.tsx,EditorLayoutConfigurator.tsx}` | Create / Modify | Under caps | Nối Quick Edit `onDirtyChange`, fix `term_id` NaN, stable `uid` cho columns, error/Retry Layout, thay 16 `window.confirm`. |
| `cms/admin/src/features/taxonomy/{TaxonomyDefinitionsPage.tsx,TaxonomyPage.tsx,TermEditPage.tsx,TermPickerGroupBody.tsx}` | Modify | `<= 585` each | Fix `TermPickerGroupBody` chips, `sortOrderText` âm, Editor save button, nối `onDirtyChange` cả mode `list` nhúng và `TaxonomyDefinitionsPage`, `ConfirmDialog`. |
| `cms/admin/src/features/options-pages/{OptionsPageFormCard.tsx,OptionsPagesListPage.tsx,CustomOptionsPageView.tsx}` | Create / Modify | `<= 240` / `<= 600` / `<= 550` | Tách `OptionsPageFormCard` giữ trần 600 LOC; fix `label_placement === 'left'`, client validation, reset `menuPosText`, `ConfirmDialog`, `onDirtyChange`. |
| `cms/admin/src/features/media/{MediaPicker.tsx,MediaVariantsRegenerateCard.tsx}` | Modify | `<= 420` / `<= 280` | Reuse `validateImageUpload` & `formatMediaBytes`, `.trim()`, `<select>` Tab-trap, feedback `maxItems`, `ConfirmDialog`. |
| `cms/admin/src/features/contact/{ContactPanel.tsx,SmtpSettingsPanel.tsx}` & `features/extensions/AdminContributionRenderer.tsx` | Modify | `<= 580` / `<= 290` / `<= 120` | Buffer raw string cho Select options (fix nuốt dấu phẩy), nối `onDirtyChange`, chuẩn hóa palette `zinc/od-accent`, `ConfirmDialog`. |
| `cms/admin/src/features/operations/{ManualRedirectsPanel.tsx,NotFoundLogPanel.tsx,RedirectFormModal.tsx,CsvImportModal.tsx,BackupsPanel.tsx,ReconcilePanel.tsx,redirectsDraftStore.ts}` | Modify | `<= 560` each | Unblock 412 `Keep draft`, namespace `redirectsDraftStore`, chuyển modal sang `<dialog className="od-modal-dialog">`, fix alert/jobs/delete `BackupsPanel`, `ConfirmDialog`. |
| `cms/admin/src/features/plugins/{PluginsPanel.tsx,DeclarativePluginUi.tsx,useAdminPlugins.ts}` | Modify | `<= 550` each | Inline success alert, dùng `AdminTabs` trong `DeclarativePluginUi`, nối `onDirtyChange`, `ConfirmDialog`. |
| `cms/admin/src/features/{system/GeneralSettingsPanel.tsx,settings/{ReadingSettingsPanel,PermalinkSettingsPage,MultilingualSettingsPage,LanguagePacksPanel}.tsx,seo/SeoPanel.tsx,themes/ThemeOptionsForm.tsx,users/{UsersPanel,UserProfilePanel}.tsx,patterns/PatternsPage.tsx,library/TemplateLibraryPage.tsx}` | Modify | `<= 580` each | Nối `onDirtyChange` đủ màn hình, guard Reload/Discard & locale switch, fix `UserProfilePanel` error/Retry, thay mọi `window.confirm` & local dialog ở `MultilingualSettingsPage` sang `ConfirmDialog`. |
| `cms/scripts/{e2e_helpers.py,admin_sidebar_ia_e2e.py,revisions_autosave_e2e.py,manual_redirects_404_e2e.py,entry_lifecycle_bulk_actions_e2e.py,entry_lifecycle_quick_edit_e2e.py,entry_lifecycle_trash_e2e.py,acf_content_structure_e2e.py}` | Modify | — | Thêm helper `ConfirmDialog` và cập nhật toàn bộ assertion `page.on("dialog")` nội trang. |
| `cms/l10n/{opendash.pot,vi.po}` | Modify | — | Cập nhật khóa gettext mới/sửa. |

---

### Slice S01: Hạ tầng `ConfirmDialog`, Phản hồi Toast & Dirty-Leave Guards Toàn Admin

- **Dependencies:** Baseline `main@4bd2427`.
- **File Ownership:** `ConfirmDialog.tsx`, `useConfirmDialog.ts`, `ToastBanner.tsx`, `AdminPrimitives.tsx`, `styles.css`, `useAdminDirtyNavigation.ts`, `AdminShell.tsx`, `AuthPanel.tsx`, `App.tsx`, `StudioWorkspace.tsx`, `StudioMenuManager.tsx`, `StudioMenuMoveHelpers.ts`, `PanelRegionRenderer.tsx`, `SingleEditWorkspace.tsx`, `singleEditHelpers.ts`, `FieldGroupsWorkspace.tsx`, `FieldGroupEditorPage.tsx`, `OptionsPagesListPage.tsx`, `OptionsPageFormCard.tsx`, `CustomOptionsPageView.tsx`, `TaxonomyDefinitionsPage.tsx`, `TaxonomyPage.tsx`, `EntryListPage.tsx`, `QuickEditForm.tsx`, `MultilingualSettingsPage.tsx`, `LanguagePacksPanel.tsx`, `SmtpSettingsPanel.tsx`, `ContactPanel.tsx`, `UsersPanel.tsx`, `UserProfilePanel.tsx`, `PluginsPanel.tsx`, `useAdminPlugins.ts`, `ThemeOptionsForm.tsx`, `GeneralSettingsPanel.tsx`, `SeoPanel.tsx`, `PermalinkSettingsPage.tsx`, `ContentTypeSchemaSettings.tsx`.
- **Acceptance Criteria:**
  - [x] Trường `body` chứa `<!-- od:... -->` khóa nút `Open Text Editor` và hiển thị CTA `Edit with Builder`.
  - [x] Cả `AdminShell`/`AuthPanel` và `StudioWorkspace` đều hiển thị thông báo thành công (`ToastBanner` / inline alert); xóa quy tắc CSS ẩn `#status:not(.error)`.
  - [x] Mọi màn hình được nối `onDirtyChange` từ `App.tsx` đồng bộ cả ở component con (`npm --prefix cms/admin run typecheck` PASS ngay cuối `S01`); `useAdminDirtyNavigation` điều phối an toàn `navigateHash`, `popstate` và `handleLogout`, dọn sạch dirty flags khi rời có xác nhận.
  - [x] `ConfirmDialog` có `od-modal-dialog`, `testId-cancel`, `busy`; `AdminButton` có `loading`; Studio Template giữ hoặc hỏi trước khi trắng doc; `StudioMenuManager` nối `menuDirty` và dùng `moveSubtree`; `ThemeOptionsForm` & Reload/Discard có xác nhận khi dirty.
- **Rollback:** `git revert` commit `S01` trên `feat/admin-ux-safety-bugfixes`.

### Slice S02: Vá Lỗi Nhập liệu, Trạng thái, React Key & Logic Nghiệp vụ

- **Dependencies:** `S01`.
- **File Ownership:** `ContactPanel.tsx`, `singleEditHelpers.ts`, `SingleEditWorkspace.tsx`, `PublishBoxPanel.tsx`, `EditorDraftStore.ts`, `useSingleEditRevisions.ts`, `useStudioMode2Revisions.ts`, `useEntryAutosave.ts`, `FieldGroupEditorPage.tsx`, `FieldSpecEditorCard.tsx`, `LocationRulesBuilder.tsx`, `fieldBuilderHelpers.ts`, `UnifiedFieldForm.tsx`, `StructureControls.tsx`, `ContentTypeColumnsEditor.tsx`, `EditorLayoutConfigurator.tsx`, `EntryListColumns.tsx`, `TermPickerGroupBody.tsx`, `TermEditPage.tsx`, `CustomOptionsPageView.tsx`, `OptionsPageFormCard.tsx`, `RedirectFormModal.tsx`, `ManualRedirectsPanel.tsx`, `NotFoundLogPanel.tsx`, `redirectsDraftStore.ts`, `BackupsPanel.tsx`, `UserProfilePanel.tsx`, `StudioSidebarHeader.tsx`, `StudioFieldControls/basic.tsx`, `MediaPicker.tsx`.
- **Acceptance Criteria:**
  - [x] Contact Form `select` không nuốt dấu phẩy; `slugFromTitle` và `snakeKeyFromLabel` chuyển `đ/Đ → d` và xử lý sạch tiêu đề bắt đầu bằng số.
  - [x] `PublishBoxPanel` giữ đúng hành vi Draft sau khi đổi từ `Published → Draft`; `customCreatedAt`/`customUpdatedAt` nằm trong `EditorDraftStore` theo `siteTimezone`.
  - [x] Bỏ qua banner Autosave Recovery không làm ngưng autosave ở phiên tiếp theo.
  - [x] Field Group Editor, Repeater và ContentTypeColumns dùng `uid` keys ổn định; sửa đủ các lỗi `FieldSpecEditorCard`, `LocationRulesBuilder` `<datalist>`, `UnifiedFieldForm` tab scope, `TermPickerGroupBody` chips, `TermEditPage` số âm & Editor save button, `RedirectFormModal` 412 `Keep draft`, `BackupsPanel` job error/tone/`busy` delete, `UserProfilePanel`/`EditorLayoutConfigurator` error + Retry, `CustomOptionsPageView` `label_placement === 'left'`, `MediaPicker` validation/trim/Tab-trap/max-items feedback.
- **Rollback:** `git revert` commit `S02` trên `feat/admin-ux-safety-bugfixes`.

### Slice S03: Backend `/api/health`, Chuẩn hóa Design System & Di trú 100% `ConfirmDialog` (+ E2E Sync)

- **Dependencies:** `S01`, `S02`.
- **File Ownership:** `storage/auth_bootstrap.rs`, `storage/mod.rs`, `routes/health.rs`, `api/client.ts`, `FormPrimitives.tsx`, `LocaleTabs.tsx`, `AdminContributionRenderer.tsx`, `DeclarativePluginUi.tsx`, `AuthPanel.tsx`, `RedirectFormModal.tsx`, `CsvImportModal.tsx`, `useEntryListConfirms.ts`, và toàn bộ 25 file gọi `window.confirm` (`App.tsx`, `BuilderEditorCore.tsx`, `ContentTypeSchemaSettings.tsx`, `EntryListPage.tsx`, `QuickEditForm.tsx`, `SingleEditWorkspace.tsx`, `TemplateLibraryPage.tsx`, `MediaVariantsRegenerateCard.tsx`, `ManualRedirectsPanel.tsx`, `NotFoundLogPanel.tsx`, `ReconcilePanel.tsx`, `CustomOptionsPageView.tsx`, `OptionsPagesListPage.tsx`, `PatternsPage.tsx`, `PluginsPanel.tsx`, `useStudioMode2Actions.ts`, `SeoPanel.tsx`, `ReadingSettingsPanel.tsx`, `GeneralSettingsPanel.tsx`, `TaxonomyDefinitionsPage.tsx`, `TaxonomyPage.tsx`, `TermEditPage.tsx`, `UsersPanel.tsx`, `StudioMenuManager.tsx`, `StudioWorkspace.tsx`) + `MultilingualSettingsPage.tsx`, cùng `cms/scripts/{e2e_helpers,admin_sidebar_ia_e2e,revisions_autosave_e2e,manual_redirects_404_e2e,entry_lifecycle_bulk_actions_e2e,entry_lifecycle_quick_edit_e2e,entry_lifecycle_trash_e2e,acf_content_structure_e2e}.py`.
- **Acceptance Criteria:**
  - [x] `GET /api/health` trả thêm `setup_required` (không trả `version`); `AuthPanel` ẩn nút setup lần đầu khi `!setup_required`, có `<label>` và toggle mật khẩu.
  - [x] `FormPrimitives` hiển thị chuẩn kể cả ngoài `.od-legacy-scope`; `LocaleTabs` và `DeclarativePluginUi` đạt arrow-key `tablist`; `ContactPanel` và `AdminContributionRenderer` thống nhất màu `zinc/od-accent`.
  - [x] `0` lệnh `window.confirm` còn lại trong `cms/admin/src/` (trừ `beforeunload`); `RedirectFormModal` & `CsvImportModal` dùng `<dialog className="od-modal-dialog">` với `max-h-[90vh] overflow-y-auto`; toàn bộ 7 script Playwright E2E cập nhật và PASS.
- **Rollback:** `git revert` commit `S03` trên `feat/admin-ux-safety-bugfixes`.

### Slice S04: Cập nhật Gettext, Kiểm chứng Tầng 1 & Drift Audit

- **Dependencies:** `S03`.
- **File Ownership:** `cms/l10n/opendash.pot`, `cms/l10n/vi.po`, `docs/designs/SITEMAP.md`.
- **Acceptance Criteria:**
  - [x] `node cms/scripts/check-i18n.mjs` và `--l10n-compile` đạt `0` khóa thiếu.
  - [x] Toàn bộ kiểm chứng Tầng 1 và Drift Audit đạt `0 Blocker / 0 Major`.
- **Rollback:** `git revert` commit `S04` trên `feat/admin-ux-safety-bugfixes`.

---

### Verification Plan

- **Tầng 0 (giữa các Slice `S01`–`S03`):**
  ```bash
  python3 cms/scripts/run-tests.py --check && npm --prefix cms/admin run typecheck
  ```
- **Tầng 1 (1 lần duy nhất sau `S04`):**
  ```bash
  python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
  python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
  python3 .agents/scripts/check-agent-artifacts.py
  cargo fmt --manifest-path cms/Cargo.toml --all --check
  npm --prefix cms/admin run build
  node cms/scripts/check-i18n.mjs
  cargo run --manifest-path cms/Cargo.toml --bin opendash -- --l10n-compile cms/l10n/vi.po --out /tmp/opendash-vi.mo --pot cms/l10n/opendash.pot
  npm --prefix cms/admin run test:nav && npm --prefix cms/admin run test:fields && npm --prefix cms/admin run test:media-preview
  node cms/admin/scripts/test-studio-ux.mjs
  python3 cms/scripts/run-tests.py --changed
  git diff --check
  ```
- **Playwright E2E:** Chạy đầy đủ 7 bộ E2E (`admin_sidebar_ia_e2e.py`, `revisions_autosave_e2e.py`, `manual_redirects_404_e2e.py`, `entry_lifecycle_bulk_actions_e2e.py`, `entry_lifecycle_quick_edit_e2e.py`, `entry_lifecycle_trash_e2e.py`, `acf_content_structure_e2e.py`) trên Chrome thực tế và thực hiện `/egm-drift-report`.

## Implementation Mapping (2026-11-29)

- `AdminConfirmProvider.tsx` là host bền vững cho dialog dùng chung; các panel và Entry List gọi `useAdminConfirm()` bất đồng bộ, trên nền `useConfirmDialog`. Vai trò dự kiến của `useEntryListConfirms.ts` được gom vào host này; không cần helper riêng theo màn hình.
- `useRowUids.ts` giữ định danh React ở bộ nhớ UI; không ghi `uid` vào schema hay nội dung được lưu.
- `ModalDialog.tsx` dùng native `<dialog className="od-modal-dialog">` cho Redirect/CSV, quản lý focus, Escape và backdrop; `ConfirmDialog` dùng chung cho Multilingual và giữ phần nhập mã xác nhận purge.
- Khi tiếp nhận `dd718d18`, kiểm tra chuẩn phát hiện SQL trong route plugin và bốn file Rust vượt LOC. PR chỉ chuyển truy vấn provenance sang `storage/plugin/folder_provenance.rs` và bỏ dòng trống dư; không đổi hành vi plugin.
- Giữ trạng thái catalog `Approved` đến cổng Owner chốt merge (Bước 7). Gói 2 và Gói 4 triển khai sau khi Gói 1 merge phải đặt migration `0067` / `0068`, đồng thời đối chiếu Dashboard widgets và plugin uninstall đã có trên `main`.

## Closure Evidence

Owner chốt merge trong chat ngày 2026-11-29 ("duyệt merge"). PR #639 đã merge tại `9606d7d965a2e7e52658f766bde45e642897c8c8`. [Biên bản kiểm chứng](../verification/2026-11-29-admin-ux-safety-bugfixes-aster-checkpoint.md) ghi Tầng 1 đầy đủ (787 Rust passed, 1 legacy ignored), 7/7 Chrome E2E và drift sau Implemented: 0 Blocker / 0 Major.
