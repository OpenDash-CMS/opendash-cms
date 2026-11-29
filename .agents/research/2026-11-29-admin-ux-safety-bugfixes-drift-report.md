# Admin UX Gói 1 — Drift Report, 2026-11-29

## admin-ux-safety-and-bugfixes.md

- **Major D-01 — Chưa đạt S03/S04 Verification Plan:** `revisions_autosave_e2e.py` còn timeout chờ `Empty section` ở Studio sau khi CUJ-1 qua. Cần đồng bộ selector với UI thêm block hiện hành và chạy trọn suite; không được bỏ CUJ.
- **Major D-02 — Chưa đạt CUJ-4 / 7 E2E xanh:** `manual_redirects_404_e2e.py` tìm role `button` cho mục `Clear all 404 logs`; `NotFoundLogPanel.tsx` khai báo role `menuitem`. Phần CRUD và CSV đã qua, nhưng phần xóa 404 và các CUJ sau chưa được xác nhận ở lượt cuối.
- **Major D-03 — Tầng 1 Rust chưa xanh:** `run-tests.py --changed` tự leo thang toàn workspace và kết thúc exit 101: 784 passed / 1 failed / 1 ignored. `site_menus_ssr::site_menus_ssr_slug_update_draft_hide_and_theme_switch_restart` timeout chờ server healthy (`tests/theme/site_menus_ssr.rs:62`). Chưa xác định timing hay regression; không được xem là PASS.
- **Mapping đã được ghi lại trong spec:** dialog host dùng `AdminConfirmProvider.tsx` / `useAdminConfirm()` trên nền `useConfirmDialog`; native Redirect/CSV dùng `ModalDialog.tsx`. Đây là thay đổi vị trí helper, không phải mở rộng phạm vi hay thay đổi API.
- **Baseline đã được ghi lại trong spec:** triển khai trên `dd718d18` có sẵn migrations `0065` / `0066`; Gói 1 không có migration. Không giữ các con số schema từ baseline thiết kế cũ làm bằng chứng runtime.

**Gate:** chưa đủ điều kiện hoàn tất S04; 3 Major về kiểm chứng còn mở. Dừng sau hai lượt E2E lỗi liên tiếp theo AGENTS.md. Không nâng trạng thái catalog lên Implemented/Verified, không merge.

Bằng chứng: [biên bản checkpoint](../../docs/verification/2026-11-29-admin-ux-safety-bugfixes-aster-checkpoint.md).
