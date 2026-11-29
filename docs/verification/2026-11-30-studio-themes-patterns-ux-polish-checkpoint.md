# Gói 3 Studio/Themes/Patterns — checkpoint trước PR (2026-11-30)

- Spec: [Studio Themes Patterns UX Polish](../designs/studio-themes-patterns-ux-polish.md), giữ **Approved**.
- Branch: `feat/studio-themes-patterns-ux-polish`; baseline `origin/main@642f71f5` sau Gói 2.
- S01 `d40e488c`: theme presentation, screenshot allowlist, ownership/CAS revision deletion, giữ options/secrets, khóa publication/cleanup file.
- S02 `95d5495c`: stable opaque iframe swap, core runtime rebind/cleanup, tìm kiếm CPT, màu/spacing, shortcuts.
- S03 `3bdad6b4`: menu drag/shared save, sidebar resize, patterns hai nguồn/one-step create, library search.
- S04 được lưu trong commit chứa biên bản này: Theme cards, install/activate partial result, nested revision API, dry-run item table, gettext, tests và sửa review.
- Owner đã ủy quyền hoàn tất/merge/dọn Gói 3 rồi triển khai Gói 4. Chưa merge vì chưa đủ gate; chưa bắt đầu code Gói 4.

## Kết quả thực chạy

| Phạm vi | Kết quả |
| --- | --- |
| Tầng 0 S01–S03 `run-tests.py --check`, Admin typecheck | PASS (log `/private/tmp/package3-s0*`) |
| Standards + self-test | PASS; 125 registered handlers resolved |
| Plans + self-test | PASS; 13 fixtures |
| Agent artifacts | PASS |
| Rust format | PASS sau `cargo fmt` |
| Admin build / i18n strict | PASS |
| Public blocks JS build | PASS; dưới 12 KiB |
| Admin nav / fields / media-preview / Studio | PASS: 6 / 13 / 4 / 16 tests |
| Public blocks runtime | PASS: 5 suites, gồm rebind không tích lũy global listeners |
| Native binary build | PASS; binary debug, không phải release |
| Rust `run-tests.py --changed` | FAIL: 461 passed / 1 failed / 1 ignored; test contract projection theme chưa cập nhật |
| Chrome feature E2E | FAIL; xem blocker bên dưới |
| `git diff --check` | PASS |

Môi trường macOS, Rust 1.99.1, Node 24.22.3; Python 3.13 cho gate markdown/standards, Python venv Playwright cho Chrome. Không chạy Tầng 2 release.

## Review và lỗi đã sửa

Một reviewer fresh-context (`package3_review`) đã đọc spec/contracts và diff, không chạy test hoặc sửa file. Hai Important được sửa và reviewer xác nhận lại: thông báo partial activation phải được đặt sau refresh; Browse links bật opaque bridge trên Mode 1 static. Không tự nhận review này là GitHub approval.

Public blocks VM test cần có AbortController và cleanup theo AbortSignal; đã thêm vào test environment, có regression rebind. Runtime có cleanup listener/timer khi thay DOM. Không nới CSP hoặc timeout.

## Blocker E2E và điểm tiếp tục

Lượt `/private/tmp/package3-e2e-reviewed` đạt 10 hành trình: metadata bounded, CAS/ownership/active/default/RBAC deletion, Theme cards, dry-run item table, partial activation error, one-step pattern creation, hai nguồn Pattern Library, stable iframe nonce/window/scroll và script/handler stripping, runtime rebind. Lượt này dừng do `Frame.wait_for_function` dùng biểu thức chuỗi vi phạm CSP `unsafe-eval`; đã đổi bước chờ sang locator assertion, giữ CSP.

Lượt kế tiếp `/private/tmp/package3-e2e-final` vẫn tái hiện lỗi modal: bấm tab Synced Patterns nhưng `aria-selected` trở lại `false` và tab Theme vẫn được chọn. API vẫn chứa mẫu vừa tạo. Tái hiện riêng trên website tạm với một pattern cho thấy API và tab hoạt động; lỗi còn phụ thuộc luồng đầy đủ (cài theme/partial activation → tạo pattern → mở modal). Đã bỏ React key `themeRevision` khỏi modal, thay bằng tải lại catalog trong effect, nhưng chưa đủ để loại lỗi.

Đã dừng sau các lượt lỗi liên tiếp theo cổng AGENTS.md. Chưa kết luận nguyên nhân; không đánh dấu E2E PASS, không merge, không dọn worktree chứa feature. Cần kiểm tra lifecycle/remount/reset của modal và các request appearance/mode2 đang chờ trong luồng đầy đủ. Giữ các assertion mới thay vì bỏ kiểm tra tab.

Các hành trình chạy sau modal (live edit/save shortcut, resize/viewport, menu drag/shared save và Mode 1 Browse) chưa được xác nhận trọn bộ. Script: `cms/scripts/studio_ux_polish_e2e.py`; artifact cục bộ `/private/tmp/package3-e2e-final/{failure.png,failure.txt,partial-summary.json}`, cùng log `/private/tmp/package3-e2e-*.log`. Log/artifact thô là tệp tạm, biên bản này giữ kết luận bền.

[Drift report](../../.agents/research/2026-11-30-studio-themes-patterns-ux-polish-drift-report.md) ghi rõ blocker CUJ-3.

## Kết quả Rust cuối

`run-tests.py --changed`: core 181/181, server unit theo domain 164/164, builder integration 24/24 đạt. Theme integration 92 đạt / 1 lỗi / 1 ignored. Lỗi `revision_discovery::native_v3_revision_projection_and_activation_guards_survive_restart` tại `tests/theme/revision_discovery.rs`: allowlist trường kỳ vọng cũ chỉ có bảy trường, projection thực có thêm bốn trường đã duyệt `name`, `description`, `screenshot_url`, `created_at`. Assertion không phát hiện `manifest_json`, path hoặc provenance bị lộ; cần cập nhật contract expectation theo spec mới nhưng giữ kiểm tra không lộ trường nhạy cảm. Chưa sửa/chạy lại sau cổng dừng. Tổng 461 tests đạt, không tuyên bố toàn bộ Tầng 1 đạt.
