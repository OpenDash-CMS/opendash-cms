# Gói 1 Admin UX — Aster checkpoint, 2026-11-29

**Status:** VERIFIED trên main — PR #639 đã merge tại `9606d7d9`; Tầng 1 và 7/7 Chrome E2E PASS.

Owner đã cho phép tiếp tục sau Circuit Breaker trong chat ngày 2026-11-29 ("tiếp tục đi").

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
| `run-tests.py --changed` | PASS tích hợp cuối: 787 passed / 0 failed / 1 ignored, 13 suites; toàn workspace |
| `git diff --check` | PASS |

## Chrome E2E — kết quả mới nhất theo từng suite: 7/7 PASS

| Script | Kết quả | Bằng chứng / lỗi còn mở |
| --- | --- | --- |
| `admin_sidebar_ia_e2e.py` | PASS | 8 checks, gồm setup health, nhãn auth, hiện/ẩn mật khẩu, sidebar/RBAC/mobile, không có page error |
| `revisions_autosave_e2e.py` | PASS | 7 checks: diff/restore Editor & Studio, pattern/ACL, 401 draft recovery, missing media, trashed guard, VI/mobile; selector thêm Section dùng `data-block-id="core/section"` |
| `manual_redirects_404_e2e.py` | PASS | 7 checks: CRUD, CSV, 404 delete/clear, 412 rebase, 401 recovery, VI/mobile và Editor RBAC; dùng đúng role `menuitem` |
| `entry_lifecycle_bulk_actions_e2e.py` | PASS | 7 checks: publication gate, taxonomy isolation, RBAC, 412 retry, network-drop reconciliation, VI/mobile |
| `entry_lifecycle_quick_edit_e2e.py` | PASS | 6 checks: publication/date/taxonomy, 412, 401 isolation, Trash và VI/mobile |
| `entry_lifecycle_trash_e2e.py` | PASS | 8 checks: Trash/Restore, Studio blocked state, dormant CPT purge, plugin confirmation, RBAC/mobile |
| `acf_content_structure_e2e.py` | PASS | Migration budget, CPT/field group/term/options-page/multilingual/RBAC |

Lượt đầu có 2/7 PASS. Các lỗi đã xử lý giữa hai lượt: CSV modal giữ lại selector cũ; reload App sau API login; cập nhật fixture CPT/field-group và Builder AST recursive `blocks` theo baseline mới. Lượt hai vẫn có 2 lỗi nên dừng theo [AGENTS.md](../../AGENTS.md) §2. Sau khi Owner cho phép tiếp tục, chỉ chạy lại hai suite lỗi; cả hai PASS. Năm suite trước đó PASS trên cùng production source, không bị các thay đổi fixture tác động.

Raw logs/receipts ban đầu ở `/tmp/aster-admin-ux-e2e/`; hai suite chạy lại ở `/tmp/aster-resume-e2e/`. Rust đầy đủ sau tiếp tục: `/tmp/aster-resume-rust-full.log`. Không commit dữ liệu site runtime, DB hay credentials.

## Review, drift và giới hạn

- Fresh implementation review đã phát hiện và sửa các vấn đề timestamp merge khi save đang chạy, Publish → Draft CTA, conditional required validation, SyntheticEvent sau await, Contact raw options/dirty state, image replacement và Create Menu dirty state.
- Lượt Rust ban đầu: `site_menus_ssr::site_menus_ssr_slug_update_draft_hide_and_theme_switch_restart` timeout chờ healthy. Fixture hiện canonicalize thư mục tạm macOS, đọc stderr nếu process thoát sớm, giới hạn từng HTTP request 1s, chờ readiness tối đa 10s và kill/wait child khi timeout. Không đổi kiểm tra đường dẫn an toàn của runtime.
- Lượt Cargo chẩn đoán trực tiếp đã bộc lộ `/var` symlink và làm nhiều fixture khác lỗi do không qua canonical TMPDIR của runner; không dùng lượt đó làm bằng chứng Tầng 1. Lượt chuẩn cuối dùng `run-tests.py --changed`, canonical TMPDIR và 4 test threads, PASS toàn workspace. Không khẳng định symlink là nguyên nhân duy nhất của timeout lịch sử.
- Một test ignored vẫn yêu cầu binary legacy `OPENDASH_STARTER_V100_BIN`; không bỏ qua thêm test nào để đạt PASS.
- [Drift report](../../.agents/research/2026-11-29-admin-ux-safety-bugfixes-drift-report.md): 0 Blocker / 0 Major còn mở sau tiếp tục.
- Bước 7 đã được Owner chốt; catalog chuyển Implemented → drift checkpoint → Verified sau khi merge. Dọn feature worktree/target sau khi đẩy closure metadata.
- Gói 2–4 chưa triển khai. Sau khi Gói 1 merge, Gói 2 / Gói 4 cần dùng migration `0067` / `0068` và đối chiếu Dashboard widgets / plugin uninstall đã có trên main.

## Bàn giao tiếp theo

Gói 1 đã merge. Gói 2/Gói 4 đã chỉnh số migration dự phòng 0067/0068 và ghi baseline Dashboard widgets/plugin uninstall hiện hữu; chưa viết code cho Gói 2–4.

## Bước 7 — Owner chốt và kiểm chứng tích hợp cuối

- Owner chốt trong chat ngày 2026-11-29: "duyệt merge".
- Sync một lần từ `origin/main@ed6bc275` (Phase 4); merge không conflict, source tích hợp `1614d01f`.
- Chạy lại đầy đủ Tầng 1 trên source tích hợp: standards/self-test, plans/self-test, agent artifacts, rustfmt, Admin build, nav/fields/media/Studio tests, i18n/gettext và diff check đều PASS.
- `run-tests.py --changed`: **787 passed / 0 failed / 1 ignored**, 13 suites, 460.6s.
- Chạy mới toàn bộ **7/7 Chrome E2E PASS** trên binary tích hợp Phase 4. Receipts/logs ở `/tmp/aster-final-merge-e2e/`; Rust log `/tmp/aster-final-merge-rust.log`.
- GitHub tại thời điểm chốt: main `protected=false`, active branch rules `[]`, không có required status checks; ba workflow ở trạng thái `disabled_manually`. Không đổi ruleset, không bật/tắt workflow, không dùng admin bypass. Bằng chứng kiểm chứng local được ghi công khai trên PR.
- Commit bằng chứng sau `1614d01f` chỉ đổi tài liệu, không đổi source `cms/` đã kiểm chứng.

## Merge receipt

PR #639: merge `9606d7d965a2e7e52658f766bde45e642897c8c8`, reviewed head `72b4ce8088e4f34c483029d524f89cff8fb9bebe`. Main source `cms/` khớp snapshot đã kiểm chứng; chỉ bổ sung closure metadata sau merge. Không bypass rule/CI.

## CodeGraph docs index

`node cms/scripts/codegraph-index-docs.mjs` PASS sau cập nhật catalog: 66/66 nguồn canonical đã nạp. Dùng engine macOS x64 `@astudioplus/codegraph-mcp@0.21.0` qua `CODEGRAPH_ENGINE_PATH` trong thư mục công cụ tạm; không thêm dependency dự án hoặc đổi cài đặt CodeGraph global. Log: `/tmp/aster-closure-doc-index.log`.

## Cleanup receipt và giới hạn host

- Đã xóa `cms/target` của feature; không xóa target của checkout gốc.
- Đã xóa branch `feat/admin-ux-safety-bugfixes` trên local và origin sau khi xác minh remote vẫn đúng reviewed head.
- App từ chối archive worktree với lỗi `The task's primary checkout cannot be removed.`; chuyển chat sang checkout gốc qua `attach_worktree` cũng bị từ chối (`Choose a registered linked Git worktree.`). Công cụ handoff không cho chat tự di chuyển chính nó.
- Giữ thư mục worktree ở detached HEAD của main để bảo toàn checkout đang được host bảo vệ. Cần chuyển chat khỏi checkout này trước khi xóa nốt thư mục worktree. Không ghi nhận worktree là đã được xóa.
