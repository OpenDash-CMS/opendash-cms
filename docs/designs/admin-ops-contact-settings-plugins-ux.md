# Hoàn thiện Hộp thư Liên hệ, Cài đặt Website, Vận hành & Quản lý Plugins (Gói 4)

* **Status:** Verified
* **Approved By:** Owner
* **Approval Evidence:** Owner approved all 4 Admin UX specs in chat on 2026-11-28 ("đồng ý triển khai toàn bộ")
* **Author:** Orion / Elephant
* **Date:** 2026-11-28
* **Baseline:** `main@4bd2427` (Triển khai tuần tự **sau Gói 1, 2 & 3**: Gói 1 → Gói 2 → Gói 3 → **Gói 4**)
* **Migrations:** Đặt trước số `0068_contact_submission_triage.sql` (`ALTER TABLE contact_submissions ADD COLUMN ...`, **+0** `sqlite_schema` objects, giữ tổng schema `<= 247 / 256`)
* **Worktree / Branch:** `feat/admin-ops-contact-settings-plugins-ux`
* **Goldfish Review:** 3-agent Goldfish (egm-design, egm-codebase-details, egm-implementation-readiness) · 2026-11-28 · main@4bd2427 · all Blockers/Majors resolved

---

## Overview

Đặc tả này là **Gói 4** (cuối cùng trong lộ trình tuần tự 4 gói) nâng cấp UX quản trị viên OpenDash CMS, hoàn thiện các màn hình vận hành website chạy thực tế hằng ngày: **Hộp thư Liên hệ & SMTP**, **Cài đặt Website**, **Cấu trúc Nội dung**, **Công cụ Vận hành (Restore trực tiếp từ bản sao lưu máy chủ, Reconcile liệt kê tệp thiếu, Xuất CSV 404 an toàn, System Status có phiên bản & Retry)**, **Người dùng** và **Plugins (tách Workspace vs Developer JSON + Gỡ cài đặt an toàn bảo toàn 100% dữ liệu người dùng)**.

---

## The Problem

1. **Hộp thư Liên hệ & SMTP thiếu công cụ xử lý thực tế:**
   - `GET /api/admin/contact/submissions` (`routes/contact.rs#L43-L144`) thiếu tìm kiếm `q`, thiếu phân trang có tổng số (`X-Total-Count`), thiếu trạng thái phân loại (`unread|read|spam`), thiếu xuất CSV an toàn và nút trả lời `mailto:`.
   - `SmtpSettingsPanel.tsx` luôn test cấu hình DB cũ không nhắc khi form đang sửa, thiếu email nhận thử tùy chọn và không gợi ý cổng `587/465`.
2. **Màn hình Cài đặt & Cấu trúc Nội dung còn trùng lặp & nặng kỹ thuật:**
   - Thiếu liên kết chéo giữa `General/Reading` với `Studio`; thiếu cảnh báo khi bật `indexing_enabled` nhưng Homepage đang `noindex`.
   - `PermalinkSettingsPage` thiếu URL preview live, cảnh báo SEO, radio phân biệt `Inherit`/`System`/`Custom`, và còn flash `Loading...` sau khi Lưu.
   - `MultilingualSettingsPage` & `LanguagePacksPanel` bắt gõ tay mã BCP47 & `core:opendash`, thiếu nút Khôi phục ở dữ liệu mồ côi, quên `refreshBootstrap()`.
   - `FieldSpecEditorCard` (`566/600` LOC) thiếu UI cho `rows`, `media_kind`, `min_items`/`max_items`, `min_date`/`max_date`, `layout`, `button_label`, `prepend`/`append`, bắt gõ `value|Label|icon`; `LocationRulesBuilder` bắt gõ `category:1`/ID; `ContentTypeColumnsEditor` bắt gõ `field_key` tay; `ContentTypeForm` không tự gợi ý key từ tên hiển thị; `ContentTypeDeleteModal` không hiển thị số lượng bài viết đang chặn xóa; `OptionsPagesListPage` (`600/600` LOC) không dùng `IconPickerControl`; `TaxonomyDefinitionsPage` (`580/600`) lặp gắn `pattern` và thiếu auto-key; `TaxonomyPage` thiếu `Xem archive` và xóa hàng loạt; `TermSeoFields` lộ raw SHA-256.
3. **Vận hành, Người dùng & Plugins chưa thân thiện sản xuất:**
   - `RestorePanel` buộc tải file `.odbackup.age` về máy rồi tải ngược lên dù bản backup đang nằm trên server; kết quả restore in thô `READY.json`/`summary_json`.
   - `ReconcilePanel` đếm `X tệp bị thiếu` nhưng không liệt kê danh sách tệp thiếu; `NotFoundLogPanel` thiếu xuất CSV toàn danh sách an toàn; `SystemStatus` thiếu phiên bản ứng dụng (`app_version`), `safe_mode` và nút Thử lại.
   - `UsersPanel` & `storage/auth.rs` (`598/600` LOC) thiếu tìm kiếm/lọc vai trò, thiếu `created_at`, form Sửa/Đổi mật khẩu bị đẩy xuống cuối bảng thay vì `<dialog>`.
   - `PluginsPanel` không có chức năng Gỡ cài đặt an toàn, trộn console JSON developer vào tab chính với `DeclarativePluginUi` (nơi `declarativeSchema.ts` và renderer chưa hỗ trợ hoàn chỉnh `table`/`list`/`tabs`/`number`), cảnh báo sai khi cài plugin mới.

---

## Goals

- Hoàn thiện Contact Inbox (phân trang qua `X-Total-Count`, tìm kiếm `q`, triage `unread|read|spam`, xóa/đánh dấu hàng loạt, xuất CSV an toàn chống formula injection, `mailto:`) và SMTP `Lưu & gửi thử` + `test_recipient`.
- Nâng cấp toàn diện Settings, Permalinks (live URL preview), Multilingual (chọn ngôn ngữ chuẩn, 1-click Khôi phục, `refreshBootstrap()`), Field Groups, CPT, Options Pages và Taxonomy theo đúng ngôn ngữ quản trị viên.
- Cho phép **Restore trực tiếp từ `artifact_id` trên server với `DownloadLeaseGuard`**, liệt kê chi tiết tệp thiếu trong Media Reconcile, nâng cấp Users với search/filter & modal `<dialog>`, hiển thị `app_version` trong System Health (đã xác thực Admin), và tách `Plugin Workspace` khỏi `Developer Console (JSON)` + thêm `DELETE /api/admin/plugins/{id}` bảo toàn 100% dữ liệu người dùng.

---

## Non-Goals

- Không thay đổi định dạng file sao lưu `.odbackup.age` hoặc cơ chế Safe Mode phục hồi độc lập của `backup_worker`.
- Không cho phép gỡ plugin khi đang `enabled` hoặc đang chạy `--dev-plugin`.
- Không tự xóa nội dung/CPT/fields/taxonomy/options của người dùng khi gỡ cài đặt plugin — tuân thủ tuyệt đối [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md) §1 & §5.

---

## Critical User Journeys (CUJs)

1. **CUJ-1 (Quản lý Hộp thư Liên hệ & SMTP Test an toàn):**
   - *Given* website nhận hơn 50 tin nhắn. *When* Admin tìm kiếm, lọc theo form/`Chưa đọc`, mở xem tin (client gửi `PATCH` tự đánh dấu `Đã đọc`), bấm trả lời `mailto:`, xử lý hàng loạt, hoặc xuất CSV. *Then* bảng phân trang chính xác và tệp CSV an toàn trước formula injection; trên tab SMTP có thể `Lưu & gửi thử` tới email tùy chọn.
2. **CUJ-2 (Cấu hình Permalink, Đa ngôn ngữ & Cấu trúc Nội dung trực quan):**
   - *Given* Admin đổi Permalink, khôi phục ngôn ngữ phụ, hoặc thiết kế Field Group. *When* chỉnh URL, thêm trường options dạng bảng dòng, chọn Location Rule bằng tìm kiếm, cấu hình `ContentTypeForm` tự gợi ý key hoặc xem đếm bài chặn xóa ở `ContentTypeDeleteModal`. *Then* thấy rõ preview & cảnh báo trước khi Lưu, không phải nhớ cú pháp nội bộ.
3. **CUJ-3 (Phục hồi từ Server Artifact & Kiểm tra Tệp Thiếu):**
   - *Given* máy chủ có sẵn bản backup `.odbackup.age`. *When* Admin mở `Phục hồi`, chọn bản backup trực tiếp từ danh sách server, nhập passphrase và xác nhận. *Then* tác vụ giữ `DownloadLeaseGuard` an toàn suốt tiến trình worker để không bị xóa giữa chừng, không xóa file backup gốc và báo cáo tiến độ rõ ràng.
4. **CUJ-4 (Quản lý Users & Gỡ cài đặt Plugin bảo toàn dữ liệu):**
   - *Given* Admin tắt một plugin và bấm `Gỡ cài đặt` (`ConfirmDialog` kèm `If-Match`). *When* xác nhận. *Then* xóa KV/projections/logs/secrets và các revision không còn được dùng của plugin; thư mục mã nguồn folder chỉ bị xóa khi chọn rõ `delete_files=true` (gỡ thông thường giữ thư mục nguồn), đồng thời chuyển các khai báo owner-neutral sang trạng thái `'provider_inactive'`/`'inactive'` hợp lệ theo SQLite `CHECK`, giữ nguyên 100% bài viết và dữ liệu người dùng.

---

## Technical Plan (Architecture)

1. **Migration `0068_contact_submission_triage.sql` (`+0` `sqlite_schema` objects):**
   ```sql
   ALTER TABLE contact_submissions
     ADD COLUMN triage_status TEXT NOT NULL DEFAULT 'unread'
     CHECK (triage_status IN ('unread', 'read', 'spam'));
   ```
   - Tách logic truy vấn mở rộng sang `cms/crates/opendash-server/src/storage/contact_triage.rs` (`<= 250` LOC) giữ `storage/contact.rs` dưới 600 LOC.
   - `GET /api/admin/contact/submissions`: hỗ trợ `q`, `triage_status`, trả `form_name`, `reply_to_email`, `preview_text`, `triage_status` và header `X-Total-Count` (đọc qua `requestJsonWithHeaders` từ Gói 2).
   - Các endpoint Contact mới (đăng ký kèm `DefaultBodyLimit::max(...)` trong `app.rs`):
     - `PATCH /api/admin/contact/submissions/{id}` (`DefaultBodyLimit::max(1024)`, `require_admin_with_csrf`, `AdmittedMutation`): body `#[serde(deny_unknown_fields)] { triage_status: 'unread'|'read'|'spam' }`, trả `200 OK` `{ id, triage_status }`. Khi UI mở chi tiết một tin `unread`, frontend chủ động gọi `PATCH` đánh dấu `'read'`.
     - `POST /api/admin/contact/submissions/bulk` (`DefaultBodyLimit::max(8192)`, `require_admin_with_csrf`, `AdmittedMutation`): body `#[serde(deny_unknown_fields)] { ids: Vec<i64> (1..=100), action: 'read'|'unread'|'spam'|'delete' }`, trả `200 OK` `{ updated_count, deleted_count }`.
     - `GET /api/admin/contact/submissions/export.csv` (`require_admin`): giới hạn tối đa `10_000` dòng, header `Content-Type: text/csv; charset=utf-8`, `Content-Disposition: attachment; filename="contact-submissions.csv"`, `Cache-Control: private, no-store`, dùng `opendash_core::redirects::escape_csv_formula_cell` cho mọi ô văn bản.
   - Cập nhật `storage/dashboard.rs` (đã mở rộng ở Gói 2) đếm `recent_contact_count` chỉ tính các dòng `triage_status = 'unread'`.
2. **404 CSV Export, SMTP Test, Users Query & App Version (`routes/{redirects,smtp,users,operations}/`):**
   - `GET /api/admin/redirects/404-log/export.csv` (`require_admin`, tối đa `10_000` dòng, `Cache-Control: private, no-store`, dùng `escape_csv_formula_cell`) thay cho xuất client bị cắt 50 dòng ở `NotFoundLogPanel.tsx`.
   - `POST /api/admin/settings/smtp/test` (`routes/smtp.rs`, thêm `DefaultBodyLimit::max(4096)` trong `app.rs`): đọc raw `Bytes`; nếu `bytes.is_empty()` dùng `None`, ngược lại parse `#[serde(deny_unknown_fields)] { test_recipient?: String }` (kiểm chuẩn email, giữ `415`-free cho mọi client); giữ rate-limit/semaphore và ẩn secrets trong mọi lỗi trả về; UI nút `Lưu & gửi thử` thực hiện tuần tự `PUT` rồi `POST .../test`.
   - Tách truy vấn lọc User sang `cms/crates/opendash-server/src/storage/auth_users_query.rs` (`<= 200` LOC, giữ `storage/auth.rs` dưới `598/600`): `GET /api/admin/users` hỗ trợ `q` (`<= 100` ký tự, thoát wildcard `%`, `_`, `\`), `role` (validate theo `Role`, trả `400` nếu sai) và trả `created_at` trong `UserSummary`.
   - Thêm `app_version: &'static str` (`env!("CARGO_PKG_VERSION")`) vào `RecoveryStatusResponse` (`GET /api/admin/operations/recovery/status`, chỉ Admin) cho `SystemStatus.tsx`.
3. **Restore từ Server `artifact_id` An toàn Lease & TOCTOU (`routes/operations/{backup.rs,types.rs}`):**
   - Trong `CreateRestoreRequest` và `RestoreSummaryMetadata` (`types.rs#L214-L231`): chuyển `upload_id` và `artifact_id` thành cặp tùy chọn loại trừ lẫn nhau (`Option<String>`, bắt buộc đúng 1 trường có mặt và đúng `64-hex`).
   - Khi có `artifact_id`: kiểm tra `job.kind == Backup && job.state == Succeeded && !meta.deleted`, phân giải path qua `crate::backup::artifact_path_for_job(paths, &artifact_id)` + `ensure_no_reparse_or_symlink` + kiểm tra `canonicalize` nằm trong `backups/artifacts/`.
   - **Quản lý Lease chuẩn xác:** Giữ `state.backup_registry.acquire_download_lease(&artifact_id)` chuyển thẳng vào `tokio::spawn` worker suốt thời gian giải mã/restore để `delete_backup_artifact` phải chờ và không thể xóa tệp giữa chừng. Không chuyển `MutationLease` (`300s`) vào worker để tránh làm kẹt `begin_maintenance()` (`MAX_MAINTENANCE_DRAIN = 30s`); thay vào đó dùng `coordinator.admit_mutation()` ngắn hạn quanh các thao tác ghi DB (`create_job`, `transition_job_cas`). Bảo vệ `fs::remove_file(&input_path)` chỉ chạy khi nguồn là `upload_id` (tuyệt đối không xóa `artifact_id` gốc).
4. **Gỡ cài đặt Plugin An toàn Chuẩn `CHECK` SQLite (`DELETE /api/admin/plugins/{id}`):**
   - Tạo mới `cms/crates/opendash-server/src/storage/plugin/uninstall.rs` (`<= 240` LOC, giữ `storage/plugin/write.rs` dưới `550/600`).
   - Route `DELETE /api/admin/plugins/{id}` (`routes/plugin/packages_and_lifecycle.rs`, `app.rs`): bắt buộc `require_admin_with_csrf`, `AdmittedMutation`, `If-Match` khớp `plugins.cas_version` (`412` nếu lệch); từ chối `409` nếu plugin đang `enabled` hoặc nằm trong `--dev-plugin`.
   - Trong `BEGIN IMMEDIATE`:
     - Xóa dữ liệu runtime của plugin: `DELETE FROM plugin_kv WHERE owner_kind = 'plugin' AND plugin_id = ?`, `DELETE FROM plugin_entry_projections WHERE owner_kind = 'plugin' AND plugin_id = ?`, `DELETE FROM plugin_logs WHERE owner_kind = 'plugin' AND plugin_id = ?`, rồi `DELETE FROM plugin_revisions WHERE plugin_id = ?` và `DELETE FROM plugins WHERE id = ?`. *(Lưu ý: không truy vấn các bảng không tồn tại `plugin_permissions`, `plugin_hooks`, `taxonomy_term_field_groups`.)*
     - Chuyển toàn bộ khai báo owner-neutral về trạng thái `provider_inactive`/`inactive` **hợp lệ theo ràng buộc SQLite `CHECK`**:
       - `content_types`, `taxonomy_definitions`, `content_type_taxonomy_eligibility`, `provider_rewrite_defaults`, `custom_options_pages`, `builder_block_definitions`: `SET provider_status = 'provider_inactive' WHERE owner_kind = 'plugin' AND owner_id = ?`.
       - `content_field_groups` (bao gồm cả `domain = 'term'`): `SET status = 'provider_inactive' WHERE owner_kind = 'plugin' AND owner_id = ?`.
       - `admin_extensions`: `SET provider_status = 'inactive' WHERE owner_kind = 'plugin' AND owner_id = ?`.
       - Giữ nguyên 100% `content_entries`, `entry_terms`, `theme_option_{values,versions,media_refs}`, `media_assets`, `media_refs`.
     - Đồng bộ giống `set_plugin_enabled(..., false)`: gọi `resync_plugin_block_acls_in_tx`, `sync_builder_entries_in_conn`, `permalinks::sync_claims_in_tx`, và cập nhật search index.
   - Sau commit DB: xóa `database/secrets/plugins/<id>/`, xóa `plugins/archives/` của plugin (nếu có), và kiểm tra `plugins/revisions/<digest>/` — chỉ xóa thư mục nếu không còn plugin revision nào dùng chung digest; vô hiệu hóa cache `PluginManager`, nạp lại `content_registry` & `CatalogRegistry`, bump `SiteCacheEpoch`, trả `204 No Content`. *(Ghi chú: nếu `open-theme-engine-and-p0-dx.md` đã merge trước đó, tái sử dụng hoặc hợp nhất chung 1 handler `DELETE` tránh xung đột.)*
5. **Tách Sub-components Frontend Tuân Thủ LOC & Hoàn Thiện Schema UI:**
   - Tách `ContactInboxPanel.tsx` (`<= 350` LOC), `FieldChoicesEditor.tsx` (`<= 180` LOC) + `FieldAdvancedSettings.tsx` (`<= 240` LOC cho `FieldSpecEditorCard.tsx`), `UserAccountModals.tsx` (`<= 240` LOC), và tái sử dụng `OptionsPageFormCard.tsx` (từ Gói 1).
   - Cập nhật `declarativeSchema.ts` (mở rộng `InMemoryDraftStore` hỗ trợ số và `UiNode` hỗ trợ `rows`/`data_action` tùy chọn cho `table`/`list`) để `DeclarativePluginUi.tsx` render hoàn chỉnh `table`, `list`, `tabs`, `number`.
   - `ContentTypeForm.tsx` tự gợi ý `CPT key` từ `Display name` (chuyển `đ/Đ → d`); `ContentTypeDeleteModal.tsx` hiển thị số lượng bài viết đang chặn xóa + link nhảy sang danh sách bài viết để dọn.

---

## Alternatives Considered

- **Giữ `MutationLease` xuyên suốt `tokio::spawn` 300s của `create_restore`:** Bị bác bỏ vì `begin_maintenance()` (`MAX_MAINTENANCE_DRAIN = 30s`) sẽ timeout và từ chối mọi thao tác bảo trì trong lúc restore chạy; dùng `admit_mutation` ngắn quanh các write DB + giữ `DownloadLeaseGuard` suốt lúc đọc archive giải quyết đúng cả hai phía.
- **Sửa SQLite `CHECK` trên 7 bảng để thêm giá trị `'missing'`:** Bị bác bỏ vì không cần thiết (`'provider_inactive'` / `'inactive'` đã được toàn bộ code/UI dùng nhất quán để bảo toàn dữ liệu khi plugin vắng mặt) và gây phức tạp rebuild bảng.

---

## Non-Functional Requirements

- **An toàn CSV Export:** Toàn bộ ô text trong Contact CSV & 404 CSV đi qua `escape_csv_formula_cell`, giới hạn `10_000` dòng, `Cache-Control: private, no-store`, bắt buộc `Role::Admin`.
- **SQLite Budget & Writer Inventory:** Migration `0068` bổ sung `+0` `sqlite_schema` objects (`<= 247 / 256`); cập nhật đầy đủ [`M8_WRITER_INVENTORY.md`](../contracts/M8_WRITER_INVENTORY.md).
- **Giới hạn LOC:** Bảo toàn `storage/auth.rs` (`598/600`), `storage/contact.rs` (`557/600`), `storage/plugin/write.rs` (`550/600`), `OptionsPagesListPage.tsx` (`600/600`), `FieldSpecEditorCard.tsx` (`566/600`), `TaxonomyDefinitionsPage.tsx` (`580/600`), `ContactPanel.tsx` (`551/600`), `PluginsPanel.tsx` (`524/600`).

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Action | LOC / Cap | Summary |
| --- | --- | --- | --- |
| `cms/migrations/0068_contact_submission_triage.sql` | Create | `<= 20` | Thêm `triage_status` kèm `CHECK` vào `contact_submissions` (`+0` `sqlite_schema` objects). |
| `cms/crates/opendash-server/src/storage/{contact_triage.rs,auth_users_query.rs,plugin/uninstall.rs}` | Create | `<= 250` each | Tách logic truy vấn Contact triage/CSV, Users q/role/created_at, và Plugin uninstall khỏi các file sát ngưỡng 600 LOC. |
| `cms/crates/opendash-server/src/routes/{contact.rs,smtp.rs,users.rs,redirects/*,operations/{backup.rs,types.rs},plugin/packages_and_lifecycle.rs}` & `storage/{dashboard.rs,restore.rs}` & `plugin/manager/lifecycle.rs` | Modify | Under caps | Contact triage/bulk/CSV; 404 CSV export; SMTP raw `Bytes` `test_recipient`; Users filter; Restore `artifact_id` + `DownloadLeaseGuard`; `app_version` trên recovery status; `DELETE /api/admin/plugins/{id}`. |
| `cms/crates/opendash-server/src/app.rs` & `docs/contracts/M8_WRITER_INVENTORY.md` | Modify | `<= 883` | Đăng ký route mới kèm `DefaultBodyLimit` và cập nhật Writer Inventory. |
| `cms/admin/src/api/{contact,smtp,users,operations,plugins,taxonomy,locales,content}.ts` | Modify | `<= 360` each | Client wrappers cho các API mới và kiểm tra lại `operations.ts` (`320/600`). |
| `cms/admin/src/features/contact/{ContactPanel.tsx,ContactInboxPanel.tsx,SmtpSettingsPanel.tsx}` | Modify / Create | `<= 580` / `<= 350` / `<= 320` | Inbox phân trang `X-Total-Count`, lọc/triage/bulk/CSV/`mailto:`, Form Builder auto-key/reorder/Reply-To, SMTP `Lưu & gửi thử` + auto-port. |
| `cms/admin/src/features/{system/{GeneralSettingsPanel,SystemStatus}.tsx,settings/{PermalinkSettingsPage,ReadingSettingsPanel,MultilingualSettingsPage,LanguagePacksPanel}.tsx,seo/SeoPanel.tsx}` | Modify | `<= 580` each | Permalink preview live + cảnh báo SEO + 3-way base; Multilingual chọn ngôn ngữ chuẩn + Khôi phục + `refreshBootstrap()`; Reading search; SEO SERP & liên kết chéo; System Health `app_version` & Retry. |
| `cms/admin/src/features/{field-groups/{FieldSpecEditorCard.tsx,FieldChoicesEditor.tsx,FieldAdvancedSettings.tsx,LocationRulesBuilder.tsx,FieldGroupEditorPage.tsx},content/{ContentTypeColumnsEditor.tsx,ContentTypeForm.tsx,ContentTypeDeleteModal.tsx},options-pages/{OptionsPagesListPage.tsx,OptionsPageFormCard.tsx},taxonomy/{TaxonomyDefinitionsPage.tsx,TaxonomyPage.tsx,TermSeoFields.tsx}}` | Modify / Create | `<= 580` each | Option rows, Location rule search pickers, đủ FieldSpec controls qua `FieldAdvancedSettings`, CPT columns dropdown, auto-key `ContentTypeForm` + entry count trong `ContentTypeDeleteModal`, `IconPickerControl`, bỏ `pattern` thừa, `View archive` & bulk delete term. |
| `cms/admin/src/features/operations/{BackupsPanel,RestorePanel,ReconcilePanel,SearchIndexToolsPanel,ManualRedirectsPanel,NotFoundLogPanel}.tsx` | Modify | `<= 560` each | Restore từ server artifact, Reconcile bảng tệp thiếu, 404 CSV server export, loading/debounced search/formatted dates. |
| `cms/admin/src/features/users/{UsersPanel.tsx,UserProfilePanel.tsx,UserAccountModals.tsx}` | Modify / Create | `<= 420` each | Search/role filter, hiện `created_at`, `<dialog className="od-modal-dialog">` Sửa/Reset password, confirm password & show/hide. |
| `cms/admin/src/features/plugins/{PluginsPanel.tsx,DeclarativePluginUi.tsx,declarativeSchema.ts}` | Modify | `<= 550` each | Tách Workspace vs Developer JSON, Settings switcher, `Gỡ cài đặt` an toàn, hoàn thiện `table`/`list`/`tabs`/`number`. |
| `cms/scripts/admin_ops_ux_e2e.py` & `cms/l10n/{opendash.pot,vi.po}` | Create / Modify | — | E2E Chrome kiểm chứng Gói 4 và cập nhật gettext. |

---

### Slice S01: Backend Migration `0068`, Contact Triage/CSV, 404 CSV, Users Filter & SMTP Test

- **Dependencies:** Gói 1, Gói 2 & Gói 3 đã merge vào `main`.
- **File Ownership:** `cms/migrations/0068_contact_submission_triage.sql`, `cms/crates/opendash-server/src/{app.rs,routes/{contact.rs,smtp.rs,users.rs,redirects/*},storage/{contact_triage.rs,dashboard.rs,auth_users_query.rs}}`, `docs/contracts/M8_WRITER_INVENTORY.md`.
- **Acceptance Criteria:**
  - [x] Migration `0068` chạy sạch (`+0` `sqlite_schema` objects, giữ `CHECK` hợp lệ).
  - [x] Contact Inbox API hỗ trợ `q`, `triage_status`, `X-Total-Count`, `PATCH`, `bulk`, và `export.csv` chống formula injection; `storage/dashboard.rs` chỉ đếm `unread`.
  - [x] 404 `export.csv` chạy phía server an toàn; `GET /api/admin/users` hỗ trợ `q`, `role`, `created_at`; SMTP test đọc `Bytes` tương thích cả body rỗng lẫn `test_recipient`.
- **Rollback:** `git revert` commit `S01` trên `feat/admin-ops-contact-settings-plugins-ux`.

### Slice S02: Backend Restore từ Server Artifact (`DownloadLeaseGuard`) & Gỡ Cài đặt Plugin Bảo toàn Dữ liệu

- **Dependencies:** `S01`.
- **File Ownership:** `cms/crates/opendash-server/src/{app.rs,routes/operations/{backup.rs,types.rs},routes/plugin/packages_and_lifecycle.rs,storage/{restore.rs,plugin/uninstall.rs},plugin/manager/lifecycle.rs}`, `docs/contracts/M8_WRITER_INVENTORY.md`.
- **Acceptance Criteria:**
  - [x] `POST /api/admin/operations/restores` hỗ trợ `upload_id` XOR `artifact_id`, giữ `DownloadLeaseGuard` trong worker (không giữ `MutationLease` 300s) và bảo toàn file backup gốc; `RecoveryStatusResponse` trả `app_version`.
  - [x] `DELETE /api/admin/plugins/{id}` chỉ cho gỡ khi đã tắt và ngoài `--dev-plugin`, kiểm tra `If-Match`, xóa bảng plugin (`owner_kind = 'plugin'`), chuyển toàn bộ bảng owner-neutral về `'provider_inactive'`/`'inactive'` đúng `CHECK`, đồng bộ ACL/builder/search/cache, dọn dữ liệu runtime/revision không còn được dùng; chỉ xóa thư mục nguồn folder khi `delete_files=true`, và bảo toàn 100% nội dung người dùng.
- **Rollback:** `git revert` commit `S02` trên `feat/admin-ops-contact-settings-plugins-ux`.

### Slice S03: Giao diện Hộp thư Liên hệ, Form Builder & SMTP

- **Dependencies:** `S01`.
- **File Ownership:** `cms/admin/src/api/{contact,smtp}.ts`, `cms/admin/src/features/contact/{ContactPanel.tsx,ContactInboxPanel.tsx,SmtpSettingsPanel.tsx}`.
- **Acceptance Criteria:**
  - [x] Contact Inbox phân trang qua `X-Total-Count`, tìm kiếm, lọc trạng thái/form, client `PATCH` tự đánh dấu đã đọc khi mở, thao tác hàng loạt, `mailto:` và xuất CSV.
  - [x] SMTP cho phép `Lưu & gửi thử`, `test_recipient`, gợi ý port `587/465`, nút Retry khi lỗi tải.
- **Rollback:** `git revert` commit `S03` trên `feat/admin-ops-contact-settings-plugins-ux`.

### Slice S04: Cài đặt Website, Permalinks, Đa ngôn ngữ & Cấu trúc Nội dung

- **Dependencies:** `S01`.
- **File Ownership:** `api/{taxonomy,locales,content}.ts`, `features/{system/GeneralSettingsPanel.tsx,settings/{PermalinkSettingsPage,ReadingSettingsPanel,MultilingualSettingsPage,LanguagePacksPanel}.tsx,seo/SeoPanel.tsx,field-groups/{FieldSpecEditorCard,FieldChoicesEditor,FieldAdvancedSettings,LocationRulesBuilder,FieldGroupEditorPage}.tsx,content/{ContentTypeColumnsEditor,ContentTypeForm,ContentTypeDeleteModal}.tsx,options-pages/{OptionsPagesListPage,OptionsPageFormCard}.tsx,taxonomy/{TaxonomyDefinitionsPage,TaxonomyPage,TermSeoFields}.tsx}`.
- **Acceptance Criteria:**
  - [x] Permalink có URL preview live, cảnh báo SEO, 3-way base, khóa control khi `saving`; Multilingual chọn ngôn ngữ chuẩn, 1-click Khôi phục mồ côi, `refreshBootstrap()`.
  - [x] Field Groups bảng option rows, LocationRule search pickers, đủ FieldSpec controls qua `FieldAdvancedSettings`; `ContentTypeColumnsEditor` dùng dropdown trường thực; `ContentTypeForm` auto-key; `ContentTypeDeleteModal` hiện số lượng bài; `TaxonomyPage` có `View archive` & bulk delete.
- **Rollback:** `git revert` commit `S04` trên `feat/admin-ops-contact-settings-plugins-ux`.

### Slice S05: Vận hành, Người dùng, Gỡ Plugin, L10n, Kiểm chứng Tầng 1 & Drift Audit

- **Dependencies:** `S02`, `S03`, `S04`.
- **File Ownership:** `api/{users,operations,plugins}.ts`, `features/operations/{BackupsPanel,RestorePanel,ReconcilePanel,SearchIndexToolsPanel,ManualRedirectsPanel,NotFoundLogPanel}.tsx`, `features/system/SystemStatus.tsx`, `features/users/{UsersPanel,UserProfilePanel,UserAccountModals}.tsx`, `features/plugins/{PluginsPanel,DeclarativePluginUi,declarativeSchema}.ts*`, `cms/scripts/admin_ops_ux_e2e.py`, `cms/l10n/{opendash.pot,vi.po}`, `docs/designs/SITEMAP.md`.
- **Acceptance Criteria:**
  - [x] Restore chọn backup trên server; Reconcile liệt kê tệp thiếu; 404 Log xuất CSV phía server; System Health hiện `app_version` & Retry; Users search/filter & modal `<dialog>`; Plugins tách Workspace vs Developer JSON, hoàn thiện `DeclarativePluginUi` (`table/list/tabs/number`) và gỡ cài đặt an toàn.
  - [x] Toàn bộ kiểm chứng Tầng 1, `admin_ops_ux_e2e.py` và Drift Audit PASS.
- **Rollback:** `git revert` commit `S05` trên `feat/admin-ops-contact-settings-plugins-ux`.

---

### Verification Plan

Áp dụng quy tắc [chạy lại có phạm vi và nghiệm thu Tầng 2](../../AGENTS.md): giữ Tầng 0 giữa các Slice, chỉ kiểm chứng lại phần bị ảnh hưởng sau sửa lỗi/sync `main`. `Verified` ở đây là nghiệm thu Tầng 1/tính năng, không xác nhận đã chạy Tầng 2, gửi SMTP ra ngoài hay luồng plugin tự sinh schema nâng cao. E2E SMTP dùng phản hồi kiểm soát; renderer plugin dùng schema kiểm soát, action chạy bằng native worker; xem [biên bản](../verification/2026-11-30-admin-ops-contact-settings-plugins-ux.md).

- **Tầng 0 (giữa `S01`–`S04`):** `python3 cms/scripts/run-tests.py --check && npm --prefix cms/admin run typecheck`
- **Tầng 1 (một đợt sau `S05`):**
  ```bash
  python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test
  python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test
  python3 .agents/scripts/check-agent-artifacts.py
  cargo fmt --manifest-path cms/Cargo.toml --all --check
  npm --prefix cms/admin run build
  node cms/scripts/check-i18n.mjs --strict
  npm --prefix cms/admin run test:nav && npm --prefix cms/admin run test:fields && npm --prefix cms/admin run test:media-preview
  python3 cms/scripts/run-tests.py --changed
  git diff --check
  ```
- **Playwright E2E:** Chạy `python3 cms/scripts/admin_ops_ux_e2e.py` trên Chrome thực tế (kiểm Contact Inbox lọc/triage/CSV, Permalinks live preview, Restore từ `artifact_id`, Reconcile missing files list, Users filter & modal, Plugin uninstall bảo toàn dữ liệu CPT/entry) và thực hiện `/egm-drift-report`.

## Baseline reconciliation sau Gói 1 (2026-11-29)

- Đổi số migration dự phòng theo chỉ thị Owner vì main đã dùng `0065` và `0066` cho Phase 2/3.
- `deletePlugin` trong `api/plugins.ts`, `PluginsPanel.tsx`, route DELETE và `storage/plugin/uninstall.rs` đã tồn tại. Các mục tạo mới uninstall trong kế hoạch được hiểu là rà soát/sửa module hiện hữu để đạt đầy đủ acceptance, không tạo API hay implementation song song.
- Đo lại các con số schema/LOC baseline trước khi triển khai; các số liệu baseline cũ không phải bằng chứng runtime của main mới. Chưa triển khai Gói này trong PR #639.

## Implementation reconciliation (2026-11-30)

S01–S05 are implemented on `feat/admin-ops-contact-settings-plugins-ux` after Gói3 PR#641. [Verification checkpoint](../verification/2026-11-30-admin-ops-contact-settings-plugins-ux.md) and [scoped drift report](../../.agents/research/2026-11-30-admin-ops-contact-settings-plugins-ux-drift-report.md) retain actual receipts and remaining limits; Tier1 PASS (808 Rust passed /1 ignored, final affected Ops rerun34/34, Node41 tests, Chrome19/19); implementation checkpoint946c33cb. Owner chốt ngày2026-11-30; merged PR#642 at `cf952dc403032f4d951947d88ad6a63d04b172be`. Verified with the linked Tier1/feature receipts; Tier2 remains separate.

Restore creation was extracted to `routes/operations/restore_create.rs` to keep feature modules bounded, retaining the public route API. Contact CSV uses `storage/contact_export.rs` plus a thin HTTP stream adapter instead of loading all10,000 messages into the inbox projection. Plugin filesystem lifecycle serialization covers ZIP publication, folder activation and uninstall cleanup. User-entered options and references survive uninstall; runtime secrets are removed as specified. Folder source removal remains explicitly opt-in through the existing `delete_files` API. Current plugin installation does not persist ZIP archives in `plugins/archives/`.

Taxonomy list `public_url` comes from canonical server paths; optional Admin-only CPT `entry_count` uses the same all-entry predicate as deletion, including Trash/orphan locales. Declared provider resources become inactive through the existing base APIs; previously withdrawn declarations stay withdrawn. Inherited Theme/Plugin preview prefixes that cannot be known from the DTO are identified as unresolved; custom BCP47 tags remain accepted alongside suggested language choices.

Final runtime reconciliation: SMTP conflict recovery recognizes existing409 plus412 responses; Reconcile accepts the actual64hex `.json` secret format alongside legacy formats, preserving referenced-secret and grace-period checks. System diagnostics reads the shared AppState recovery status because DX routes are mounted after the legacy Extension layer. These fixes retain API/security contracts.

## Follow-up hai điểm UX còn lại (2026-11-30)

- **Approved By:** Owner
- **Approval Evidence:** Owner yêu cầu trong chat ngày 2026-11-30: “xử lý nốt hai điểm UX còn lại của gói 4”, giữ nguyên chủ trương tiết kiệm build/test.
- **Goldfish Review:** Một lượt review độc lập có phạm vi (`package4_followups_review`, 2026-11-30); đã sửa selector E2E, không còn finding triển khai bắt buộc.
- **Phạm vi:** Preview CPT kế thừa đúng mặc định Theme/Plugin; ẩn Uninstall khi plugin chưa có bản ghi cài đặt (`cas_version` thiếu/không nguyên dương). Không đổi DB schema, Plugin ABI, quyền gỡ hoặc định tuyến công khai.
- **Nguyên nhân và hướng sửa:** DTO CPT hiện chỉ có site `rewrite_base`. Bổ sung trường chỉ đọc `provider_rewrite_base` (mặc định đang active/declared, `null` khi dùng system), độc lập với site override, trong cùng lượt đọc metadata hiện hữu. Preview ưu tiên Custom → System (null tường minh) → Inherit từ trường mới; DTO cũ thiếu trường vẫn dùng thông báo chưa xác định. Nút Uninstall chỉ xuất hiện khi có CAS nguyên dương; giữ guard trước DELETE.

### Slice S06: Đóng hai Minor UX

- **Dependencies:** Gói 4 đã merge tại PR #642; tài liệu đã đồng bộ tại PR #643.
- **File Ownership:** `cms/crates/opendash-server/src/storage/content/{builtins/contenttypeapiitem.rs,tests/eligibility_provider_cas_tests.rs}`, `cms/admin/src/{api/content.ts,features/settings/{permalinkDraftPreviewModel.ts,PermalinkDraftPreview.tsx},features/plugins/InstalledPluginCard.tsx}`, `cms/admin/scripts/test-package4-ux-followups.mjs`, `cms/scripts/package4_ux_followups_e2e.py`, spec/SITEMAP/drift/verification liên quan.
- **Acceptance Criteria:**
  - [x] API phân biệt provider default và site override, không dùng default đã inactive/withdrawn.
  - [x] Inherit/Custom/System preview đúng, kể cả chuyển khỏi override đã lưu; chưa lưu không đổi URL công khai.
  - [x] Folder chưa cài không có nút Uninstall; sau Enable rồi Disable, nút xuất hiện và luồng gỡ hợp lệ vẫn hoạt động.
- **Rollback:** Revert Feature PR follow-up; không có migration hay chuyển đổi dữ liệu.

### Verification Plan — S06

Viết regression trước phần sửa; gom thực chạy ở cuối S06 theo chỉ đạo Owner. Chạy một đợt standards + self-test, plans + self-test, agent artifacts, Rust format, Admin build/i18n strict, Node regression, `run-tests.py --changed --base fc4ac133` và Chrome E2E riêng cho hai lỗi. Chỉ build native binary một lần để chạy E2E; chỉ chạy lại phần bị ảnh hưởng khi có lỗi. Đối chiếu drift với hai Minor cũ; cập nhật CodeGraph khi chốt tài liệu. Không chạy Tầng 2.

S06 implemented tại `9d669e9f`; [biên bản kiểm chứng](../verification/2026-11-30-package4-ux-followups.md): 279 Rust tests đạt qua các lượt có phạm vi, Node 5/5, Chrome 7/7. Hai Minor cũ đã được xử lý; Owner chốt và merge [PR #644](https://github.com/thientran2359/opendash-cms/pull/644) tại `9a6e2d9f`, S06 **Verified**. Không chạy Tầng 2.
