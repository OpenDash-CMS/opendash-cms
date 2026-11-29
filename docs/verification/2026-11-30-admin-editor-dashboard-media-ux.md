# Admin UX Gói 2 — kiểm chứng Feature PR (2026-11-30)

- Spec: [Admin Editor, Dashboard & Media UX](../designs/admin-editor-dashboard-media-ux.md).
- Branch: `feat/admin-editor-dashboard-media-ux`; baseline `origin/main@3156b972f33a58176823dd969ca2336b55b5d775` (đối chiếu lại remote ngày 2026-11-30, không có thay đổi).
- Checkpoints: S01 `a18a7286`, S02 `9caab4fb`, S03 `b3ff787c`, S04 `3350bbc1`, S05 `a71b0c82`; các sửa cuối được gom trong commit chứa biên bản này.
- Môi trường: macOS 15.8.2, Rust 1.99.1, Node 24.22.3. Các gate Python dùng `/Users/thientran/.local/bin/python3.13`; E2E dùng venv Playwright riêng.
- Trạng thái cuối: **Verified**, Owner đã chốt; Feature PR [#640](https://github.com/thientran2359/opendash-cms/pull/640) đã merge (`9c59a103`). Các phần kiểm chứng bên dưới giữ lịch sử trước merge.

## Phạm vi hoàn tất

Inline RichText với ảnh nội bộ, pin/ACL/preview; sticky Save và Cmd/Ctrl+S; SEO MediaPicker/canonical/SERP; Shell/site context và Dashboard phân quyền; bộ lọc taxonomy kết hợp, Duplicate, Empty Trash và Quick Edit modal; Media search/sort, metadata CAS, bulk-delete và mobile drawer. Migration `0067` thêm ba cột, không thêm schema object. Tái sử dụng plugin widget host và các writer/lifecycle hiện hữu.

Sửa cuối sau S05: bộ lọc đọc trạng thái mới nhất sau async confirmation; MediaPicker dùng cùng effect có cleanup khi refresh/upload; Used in đọc SEO refs theo bảng có chỉ mục; test nâng cấp migration kỳ vọng `67`.

## Kiểm chứng thực chạy khi tiếp tục phiên

| Lệnh | Kết quả |
| --- | --- |
| `python3.13 cms/scripts/check-standards.py` và `--self-test` | PASS; 124 handlers resolved, các regression kiến trúc/CSRF đạt |
| `python3.13 cms/scripts/check-plans.py` và `--self-test` | PASS; 13 fixtures |
| `python3.13 .agents/scripts/check-agent-artifacts.py` | PASS |
| `cargo fmt --manifest-path cms/Cargo.toml --all --check` | PASS |
| `node cms/scripts/check-i18n.mjs --strict` | PASS |
| `npm --prefix cms/admin run build` | PASS |
| Admin `test:nav`, `test:fields`, `test:media-preview` | PASS: 6 + 13 + 4 tests |
| `node cms/admin/scripts/test-studio-ux.mjs` | PASS: 14 tests |
| `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server` | PASS |
| `python3 cms/scripts/run-tests.py --changed` | Lượt đầu FAIL; đã gỡ bằng rerun theo domain bên dưới (không tuyên bố lượt đầu pass) |
| `git diff --check` | PASS |

## Chrome E2E

`/private/tmp/aster-admin-ux-venv/bin/python cms/scripts/editor_dashboard_media_ux_e2e.py --binary cms/target/debug/opendash --artifact-dir /private/tmp/package2-resume-e2e`: PASS, 14/14 hành trình trên binary vừa build; schema fixture 177/256 objects.

- Metadata CAS và tìm kiếm/sắp xếp toàn thư viện.
- Site context của Editor, Dashboard ẩn thống kê Admin.
- Bộ lọc kết hợp và cập nhật nhiều taxonomy nguyên tử.
- Ảnh draft được pin, chặn public; Duplicate giữ nội dung và tạo draft mới.
- MediaPicker/chèn ảnh, Undo/Redo, Inline Editor và phím tắt lưu.
- Quick Edit modal; `412`, phân cấp và discard giữ đúng bản nháp.
- Metadata UI giữ bản đang nhập sau `412`.
- Media search/mobile drawer; Dashboard/View site.
- Publish/revoke ACL, Empty Trash và bulk-delete giữ ảnh đang dùng.

Đã xem ảnh mobile drawer thực chạy; không có lỗi page JavaScript theo assertions E2E. E2E dùng website tạm và tự dừng server, không thao tác dữ liệu runtime của Owner.

## Drift và giới hạn

Đối chiếu có phạm vi với spec đã duyệt và implementation reconciliation: [drift report](../../.agents/research/2026-11-30-admin-editor-dashboard-media-ux-drift-report.md). Không phát hiện drift mới trong các sửa cuối. Đây là kiểm tra của agent tiếp tục phiên, không tự nhận là một vòng Goldfish độc lập mới.

`node cms/scripts/codegraph-index-docs.mjs` đã chạy nhưng không thể cập nhật chỉ mục: thiếu CodeGraph engine `@astudioplus/codegraph-mcp`; không cài thêm hoặc tạo index thay Owner.

Không chạy Tầng 2 release trong lượt này. Vite cảnh báo chunk lớn; Rust có compiler warnings và dependency future-incompatibility warning. Các cảnh báo không làm build thất bại. Log và ảnh thô ở `/private/tmp/package2-resume-*` là artifact cục bộ tạm; kết quả được ghi bền trong biên bản này.

## Lịch sử blocker khi kiểm chứng Rust cuối

Lượt `run-tests.py --changed` kết thúc exit 101: core 180, SDK 6, server unit 335, builder 24, content 54, i18n 19, ops 34 đạt; plugin 27 đạt / 1 lỗi ở `render_hooks_cache.rs:570` (thiếu footer theme hook). Các integration targets sau plugin chưa chạy trong lượt này. Không dùng kết quả lịch sử 796 passed để thay kết quả thất bại mới.

Chạy điều tra `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test plugin -- --test-threads=1`: render hook test nói trên đạt, toàn nhóm 16 đạt / 12 lỗi server không healthy. Lệnh điều tra trực tiếp này đã bỏ qua canonical TMPDIR của `run-tests.py`; trên macOS runner chuẩn hóa `/var` thành `/private/var` nhằm tránh runtime từ chối symlink. Vì vậy lượt điều tra không tương đương môi trường runner, chưa chứng minh nguyên nhân lỗi footer. Ngân sách render hook hiện hữu là 1000ms/call và 1500ms/phase; giả thuyết phụ thuộc tải chưa được xác nhận. Không sửa runtime, không nới timeout.

Tại checkpoint `e0cd0e33`, đã dừng kiểm chứng sau hai lượt lỗi liên tiếp theo AGENTS.md. Draft PR dùng để bảo toàn phần việc và bằng chứng; chưa đạt toàn bộ Tầng 1, chưa sẵn sàng merge. Bước điều tra đề xuất: chạy nhóm plugin tuần tự qua runner/canonical TMPDIR, thu server stderr/render hook timeout để xác định nguyên nhân, sau đó chạy các targets chưa hoàn tất.

## Gỡ blocker plugin (2026-11-30)

Owner yêu cầu tiếp tục gỡ blocker. Đối chiếu dispatcher thực tế: tất cả head → slot → footer dùng chung phase budget 1500ms, tối đa 1000ms/call. Fixture cũ cài plugin vòng lặp vô hạn tại `timeout_slot` trước khi yêu cầu footer cuối pha luôn hiện. Hai kỳ vọng mâu thuẫn khi phần timeout tiêu hết ngân sách: dispatcher được phép bỏ qua footer theo hợp đồng fail-open. Lượt điều tra trực tiếp trước đó còn thiếu canonical TMPDIR; đây là sai khác môi trường của lệnh điều tra, không phải bằng chứng lỗi runtime.

Sửa riêng test: chuyển cài plugin timeout và hai request kiểm tra fail-open sang `tests/plugin/render_hooks_timeout.rs`, gọi sau các assertions HTML/trust/SEO/cache thành công và trước Safe Mode. Giữ nguyên mọi assertion footer/SEO/cache và runtime timeout. Pha timeout kiểm tra HTTP 200, không rò nonce, giữ SVG lõi; không yêu cầu các subscriber chạy sau khi ngân sách hết. Không thay code production hay dependency.

Lượt chuyển helper đầu tiên gặp compile error `HeaderValue: TryFrom<&&str>`; đã sửa truyền `&str` trực tiếp. Bằng chứng hoàn tất chỉ dùng các lượt sau khi sửa.

- `RUST_TEST_THREADS=1 python3 cms/scripts/run-tests.py --group plugin`: PASS (80.2s); core 180, SDK 6, server unit chọn 64, plugin 28, plugin egress SSRF 1. Runner chuẩn hóa TMPDIR.
- `TMPDIR=/private/tmp RUST_TEST_THREADS=4 cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test plugin`: PASS 28/28 (20.02s).
- `python3 cms/scripts/run-tests.py --group theme,site-media-seo`: PASS; core 180, server unit chọn 203, media/SEO 22, theme 93 / 1 ignored.
- Standards, plans, artifacts và `git diff --check`: PASS sau thay đổi test.

Log cục bộ: `/private/tmp/package2-plugin-fixed.log`, `/private/tmp/package2-plugin-parallel-fixed.log`, `/private/tmp/package2-remaining-domains.log`. Kết quả lỗi cũ ở trên được giữ làm lịch sử điều tra; không tuyên bố lượt workspace ban đầu đã pass.

Kết luận sau sửa test: blocker đã gỡ; các targets của lượt workspace ban đầu đã được hoàn tất bằng kết quả theo domain (796 unique Rust tests đạt, 1 ignored, cộng các lượt kiểm tra lặp lại có phạm vi). Không chạy lại toàn bộ workspace sau sửa chỉ ở test fixture. Admin/E2E 14/14 từ lượt trước vẫn là bằng chứng của cùng code production; không chạy lại E2E cho thay đổi test-only. Chờ Owner chốt merge và required CI/governance của repository.

## Owner chốt và merge

Owner chốt trong chat ngày 2026-11-30 (“chốt”). PR #640 merge vào main tại `9c59a1036774ee5afff28d29cf6f6b9583e0367c`. Head cuối `65f5e12a` chỉ xóa một dòng trắng EOF sau head kiểm chứng `54e45f43`; Admin typecheck và diff --check toàn feature PASS. Main không tiến lên trước merge; không có xung đột. Main `protected=false`, rules branch trả mảng rỗng và không có check-runs; không bypass gate. Catalog/spec được đóng Verified.
