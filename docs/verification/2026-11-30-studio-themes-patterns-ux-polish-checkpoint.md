# Gói 3 Studio/Themes/Patterns — checkpoint trước PR (2026-11-30)

- Spec: [Studio Themes Patterns UX Polish](../designs/studio-themes-patterns-ux-polish.md). Blocker đã gỡ; chờ bước merge đã được Owner ủy quyền.
- Branch: `feat/studio-themes-patterns-ux-polish`; baseline `origin/main@642f71f5` sau Gói 2.
- S01 `d40e488c`: theme presentation, screenshot allowlist, ownership/CAS revision deletion, giữ options/secrets, khóa publication/cleanup file.
- S02 `95d5495c`: stable opaque iframe swap, core runtime rebind/cleanup, tìm kiếm CPT, màu/spacing, shortcuts.
- S03 `3bdad6b4`: menu drag/shared save, sidebar resize, patterns hai nguồn/one-step create, library search.
- S04 được lưu trong commit chứa biên bản này: Theme cards, install/activate partial result, nested revision API, dry-run item table, gettext, tests và sửa review.
- Owner đã ủy quyền hoàn tất/merge/dọn Gói 3 rồi triển khai Gói 4; xác nhận tiếp tục kiểm chứng ngày 2026-11-30. Kết quả chốt cuối ở phần dưới.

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
| Rust theo domain sau remediation | PASS: 462 unique tests / 1 ignored, gồm rerun toàn theme 93/93 |
| Chrome feature E2E | PASS 15/15; lượt sạch không instrumentation, chi tiết ở dưới |
| `git diff --check` | PASS |

Môi trường macOS, Rust 1.99.1, Node 24.22.3; Python 3.13 cho gate markdown/standards, Python venv Playwright cho Chrome. Không chạy Tầng 2 release.

## Review và lỗi đã sửa

Một reviewer fresh-context (`package3_review`) đã đọc spec/contracts và diff, không chạy test hoặc sửa file. Hai Important được sửa và reviewer xác nhận lại: thông báo partial activation phải được đặt sau refresh; Browse links bật opaque bridge trên Mode 1 static. Không tự nhận review này là GitHub approval.

Public blocks VM test cần có AbortController và cleanup theo AbortSignal; đã thêm vào test environment, có regression rebind. Runtime có cleanup listener/timer khi thay DOM. Không nới CSP hoặc timeout.

## Lịch sử blocker E2E và điểm tiếp tục

Lượt `/private/tmp/package3-e2e-reviewed` đạt 10 hành trình: metadata bounded, CAS/ownership/active/default/RBAC deletion, Theme cards, dry-run item table, partial activation error, one-step pattern creation, hai nguồn Pattern Library, stable iframe nonce/window/scroll và script/handler stripping, runtime rebind. Lượt này dừng do `Frame.wait_for_function` dùng biểu thức chuỗi vi phạm CSP `unsafe-eval`; đã đổi bước chờ sang locator assertion, giữ CSP.

Lượt kế tiếp `/private/tmp/package3-e2e-final` vẫn tái hiện lỗi modal: bấm tab Synced Patterns nhưng `aria-selected` trở lại `false` và tab Theme vẫn được chọn. API vẫn chứa mẫu vừa tạo. Tái hiện riêng trên website tạm với một pattern cho thấy API và tab hoạt động; lỗi còn phụ thuộc luồng đầy đủ (cài theme/partial activation → tạo pattern → mở modal). Đã bỏ React key `themeRevision` khỏi modal, thay bằng tải lại catalog trong effect, nhưng chưa đủ để loại lỗi.

Đã dừng sau các lượt lỗi liên tiếp theo cổng AGENTS.md. Chưa kết luận nguyên nhân; không đánh dấu E2E PASS, không merge, không dọn worktree chứa feature. Cần kiểm tra lifecycle/remount/reset của modal và các request appearance/mode2 đang chờ trong luồng đầy đủ. Giữ các assertion mới thay vì bỏ kiểm tra tab.

Các hành trình chạy sau modal (live edit/save shortcut, resize/viewport, menu drag/shared save và Mode 1 Browse) chưa được xác nhận trọn bộ. Script: `cms/scripts/studio_ux_polish_e2e.py`; artifact cục bộ `/private/tmp/package3-e2e-final/{failure.png,failure.txt,partial-summary.json}`, cùng log `/private/tmp/package3-e2e-*.log`. Log/artifact thô là tệp tạm, biên bản này giữ kết luận bền.

[Drift report](../../.agents/research/2026-11-30-studio-themes-patterns-ux-polish-drift-report.md) ghi rõ blocker CUJ-3.

## Lịch sử kết quả Rust trước remediation

`run-tests.py --changed`: core 181/181, server unit theo domain 164/164, builder integration 24/24 đạt. Theme integration 92 đạt / 1 lỗi / 1 ignored. Lỗi `revision_discovery::native_v3_revision_projection_and_activation_guards_survive_restart` tại `tests/theme/revision_discovery.rs`: allowlist trường kỳ vọng cũ chỉ có bảy trường, projection thực có thêm bốn trường đã duyệt `name`, `description`, `screenshot_url`, `created_at`. Assertion không phát hiện `manifest_json`, path hoặc provenance bị lộ; cần cập nhật contract expectation theo spec mới nhưng giữ kiểm tra không lộ trường nhạy cảm. Chưa sửa/chạy lại sau cổng dừng. Tổng 461 tests đạt, không tuyên bố toàn bộ Tầng 1 đạt.

## Chốt kiểm chứng sau khi Owner yêu cầu tiếp tục (2026-11-30)

- Contract test `revision_discovery` cập nhật exact allowlist cho `name`, `description`, `screenshot_url`, `created_at`; giữ nguyên exact-key assertion chống lộ manifest/path/provenance, thêm kiểm tra kiểu và URL ảnh nội bộ.
- `TMPDIR=/private/tmp RUST_TEST_THREADS=4 cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test theme`: PASS 93/93, 1 pre-existing ignored (21.82s). Kết hợp core181/server164/builder24 của lượt trước: 462 unique tests đạt / 1 ignored. Không tuyên bố lượt `--changed` cũ từng đạt.
- Modal giữ state tab và reload catalog theo themeRevision thay vì remount. Tái hiện luồng đầy đủ có instrumentation xác nhận click đến đúng tab, cùng modal được giữ, API chứa mẫu và tab Synced được chọn. Sau đó bỏ toàn bộ instrumentation, chạy trọn E2E sạch đạt 15/15.
- Sửa fixture E2E dùng `HTML anchor ID` thay cho `Custom label`: nhãn chỉ là metadata trong editor, không đổi HTML nên không thể dùng để chứng minh DOM swap. Giữ kiểm tra nội dung render trở lại, cùng iframe/window identity và phím tắt lưu.
- `/private/tmp/aster-admin-ux-venv/bin/python cms/scripts/studio_ux_polish_e2e.py --binary cms/target/debug/opendash --artifact-dir /private/tmp/package3-resume-e2e-clean`: PASS 15/15; 0 JavaScript page errors. Bao gồm late partial activation errors, hai nguồn patterns, giữ nonce/window/scroll, script/handler stripping, runtime rebind, live edit/Ctrl+S, sidebar persistence/fit, menu subtree drag/structure+slot single save, Mode1 Browse links ở trong Studio.
- Đã xem ảnh Chrome thực chạy. Hai nhãn kỹ thuật C-SEC còn sót được đổi sang ngôn ngữ người dùng và thêm bản dịch; Admin build/i18n strict/standards/format/diff-check PASS sau chỉnh copy. Không đổi logic runtime trong lượt tiếp tục.
- Reviewer fresh-context đọc lại các sửa contract/modal/E2E: không có Important mới. Không tự nhận là GitHub approval.

Artifact tạm: `/private/tmp/package3-theme-contract-fixed.log`, `/private/tmp/package3-resume-e2e-anchor/summary.json`, `/private/tmp/package3-resume-e2e-clean/summary.json`, các log `/private/tmp/package3-resume-*`. Không có blocker còn mở. Vẫn chưa chạy Tầng 2 release; giới hạn tool index docs CodeGraph thiếu engine như baseline.

## Verified merge closure

[PR #641](https://github.com/thientran2359/opendash-cms/pull/641) merged on 2026-11-30 at `602de24cbe2bd950d986679e80dce0f031d5a00f`, with head precondition `370b9d8e9f802aabe48c2abb97e6d8b96d197ccc`, following Owner’s explicit authorization. Status: **Verified**. Historical failures above are resolved by the final verification section; no open verification blocker remains. Docs indexing still requires the unavailable CodeGraph engine; no dependency was installed.

## CodeGraph indexing retry (2026-11-30)

Owner requested another attempt after closure. The retry confirmed a tooling mismatch: the scripts default to the legacy npm engine path and select a Linux binary on macOS, while this machine has the separate CodeGraph 1.6.2 CLI. The installed CLI does not expose the legacy `codegraph_index_markdown` tool.

Downloaded the pinned `@astudioplus/codegraph-mcp@0.21.0` package into a temporary directory and used its official engine fetcher, which verified the macOS x64 binary checksum. Kept the existing CLI installation unchanged. The compatible engine is cached locally at `~/.cache/opendash-codegraph/0.21.0/codegraph-server-darwin-x64`; SHA-256 `f6a0af8cdf8d8d5ee30a60a728b32659ccd1e4619bc7c9b14963698cdf519e16`.

Running `codegraph-index-docs.mjs` with an explicit `CODEGRAPH_ENGINE_PATH` succeeded (exit 0): **66/66 canonical documents, 1,798 chunks, 0 failures**. All listed sources exist. Raw local log: `/private/tmp/opendash-codegraph-retry/index-docs.log`. This resolves the indexing limitation recorded above for this run; the script still needs the explicit engine override on this machine. No CMS code, dependencies, or previously verified test results changed.

Post-index readback: `codegraph-query.mjs docs "studio-themes-patterns-ux-polish Verified"` with the cached engine exited 0 and returned the indexed Gói 3 source among its results. Parsed JSON assertions passed. Query artifacts: `/private/tmp/opendash-codegraph-retry/query-docs.{json,stderr}`.
