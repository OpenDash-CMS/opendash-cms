# Gói 1 Admin UX — Aster checkpoint, 2026-11-29

**Status:** INCOMPLETE — Circuit Breaker sau 2 lượt E2E thất bại; không đủ điều kiện merge.

## Source và môi trường

- Spec: [Admin UX safety and bugfixes](../designs/admin-ux-safety-and-bugfixes.md).
- Worktree: `feat/admin-ux-safety-bugfixes`, macOS 15.8.2 Intel; baseline `origin/main@dd718d18`.
- Handoff Orion `5ee2b7a0` / `63923853` được rebase thành `5ecb8cab` / `9c1337c1`; checkpoint triển khai Aster `3a842f40`.
- Rust/Cargo 1.99.1, Node 24.22.3, Python 3.13.18; Chrome 158.0.8127.37, Playwright Python 1.65.2 trong venv riêng.
- Native dev binary SHA-256: `327a32927c0fcd3bbbceb2a5f90b8433ead0bcb11534e6648a7ff79436afe310`.
- JS bundle `index-BXDxHNdF.js`: `c4d72375b99f389f959379bdbffb0d23ef0b76d271dda2f57fb2b3530842001f`.
- Receipts dùng `source_sha=3a842f40` và bao gồm các thay đổi S04 chưa commit tại thời điểm chạy; commit checkpoint kế tiếp lưu đúng working tree đã kiểm tra. Binary dev đọc Admin assets từ worktree; ghi riêng hash bundle để đối chiếu.

## Kiểm chứng thực chạy

| Kiểm tra | Kết quả |
| --- | --- |
| Tầng 0 `run-tests.py --check`, Admin `typecheck` | PASS |
| `check-standards.py` + `--self-test` | PASS |
| `check-plans.py` + `--self-test` | PASS |
| `.agents/scripts/check-agent-artifacts.py` | PASS |
| `cargo fmt --manifest-path cms/Cargo.toml --all --check` | PASS |
| `npm --prefix cms/admin run build` | PASS, 234 modules; cảnh báo kích thước bundle lớn còn tồn tại |
| `check-i18n.mjs --strict` | PASS |
| Native `--l10n-extract` và đối chiếu `.pot`/`vi.po` | 2.631 khóa source; 0 khóa thiếu ở cả hai catalog |
| Native `--l10n-compile` | PASS, 5.573 entries |
| `test:nav` | 6/6 PASS |
| `test:fields` | 13/13 PASS, gồm slug Việt/leading digit, menu subtree và timestamp dirty/unique key regressions |
| `test:media-preview` | 4/4 PASS |
| `test-studio-ux.mjs` | 14/14 PASS |
| `run-tests.py --changed` | FAIL, exit 101: 784 passed / 1 failed / 1 ignored, 11 suites; automatically escalated to full workspace |
| `git diff --check` | PASS |

## Chrome E2E — lượt cuối: 5/7 PASS

| Script | Kết quả | Bằng chứng / lỗi còn mở |
| --- | --- | --- |
| `admin_sidebar_ia_e2e.py` | PASS | 8 checks, gồm setup health, nhãn auth, hiện/ẩn mật khẩu, sidebar/RBAC/mobile, không có page error |
| `revisions_autosave_e2e.py` | FAIL | CUJ-1 Single Edit diff/snapshot/restore qua; sau đó timeout chờ nút `Empty section` khi thêm block trong Studio |
| `manual_redirects_404_e2e.py` | FAIL | CRUD và CSV dry-run/commit/BOM export qua; timeout vì script tìm role `button` cho `Clear all 404 logs`, trong source hiện tại phần tử có role `menuitem` |
| `entry_lifecycle_bulk_actions_e2e.py` | PASS | 7 checks: publication gate, taxonomy isolation, RBAC, 412 retry, network-drop reconciliation, VI/mobile |
| `entry_lifecycle_quick_edit_e2e.py` | PASS | 6 checks: publication/date/taxonomy, 412, 401 isolation, Trash và VI/mobile |
| `entry_lifecycle_trash_e2e.py` | PASS | 8 checks: Trash/Restore, Studio blocked state, dormant CPT purge, plugin confirmation, RBAC/mobile |
| `acf_content_structure_e2e.py` | PASS | Migration budget, CPT/field group/term/options-page/multilingual/RBAC |

Lượt đầu có 2/7 PASS. Các lỗi đã xử lý giữa hai lượt: CSV modal giữ lại selector cũ; reload App sau API login; cập nhật fixture CPT/field-group và Builder AST recursive `blocks` theo baseline mới. Lượt hai vẫn có 2 lỗi nên dừng theo [AGENTS.md](../../AGENTS.md) §2. Không chạy lượt thứ ba.

Raw logs, receipts và screenshots ở `/tmp/aster-admin-ux-e2e/`; Rust log ở `/tmp/aster-rust-tests.log`. Không commit dữ liệu site runtime, DB hay credentials.

## Review, drift và giới hạn

- Fresh implementation review đã phát hiện và sửa các vấn đề timestamp merge khi save đang chạy, Publish → Draft CTA, conditional required validation, SyntheticEvent sau await, Contact raw options/dirty state, image replacement và Create Menu dirty state.
- Rust failure: `site_menus_ssr::site_menus_ssr_slug_update_draft_hide_and_theme_switch_restart`, `cms/crates/opendash-server/tests/theme/site_menus_ssr.rs:62`: server did not become healthy. Chưa chạy lại và chưa kết luận đây là lỗi timing hay regression; cần điều tra độc lập sau khi Owner cho phép tiếp tục. Test ignored yêu cầu binary legacy `OPENDASH_STARTER_V100_BIN`.
- [Drift report](../../.agents/research/2026-11-29-admin-ux-safety-bugfixes-drift-report.md): ba Major về cổng kiểm chứng (hai E2E và một Rust) còn mở. Không công bố `Verified` và không merge.
- `SITEMAP.md` giữ `Approved`; chưa làm Bước 7, chưa xóa branch/worktree/target.
- Gói 2–4 chưa triển khai. Sau khi Gói 1 merge, Gói 2 / Gói 4 cần dùng migration `0067` / `0068` và đối chiếu Dashboard widgets / plugin uninstall đã có trên main.

## Bàn giao tiếp theo

Owner cần cho phép tiếp tục sau Circuit Breaker. Phạm vi tiếp tục: cập nhật selector thêm block Studio và role `menuitem` của menu xóa 404, kiểm chứng hành vi thay vì bỏ assertion, chạy lại hai suite E2E lỗi và điều tra/chạy lại Rust `site_menus_ssr`, rồi hoàn tất drift gate và chuyển Feature PR ra khỏi Draft. Không yêu cầu Owner duyệt merge khi các kiểm chứng này chưa xanh.
