# Official Updates · Kiểm chứng trước v0.7.0

[Thiết kế](../../designs/release-readiness.md) · [Quy trình staging](../../operations/updates-feed-publishing.md#5-kiểm-tra-và-gia-hạn-trước-khi-ký) · 23/12/2026 · macOS x86_64 · baseline 6e0e28da · mã kiểm tra 1846772b.

## Kiểm chứng

- S01–03 chạy `python3 cms/scripts/run-tests.py --check` đạt từng checkpoint. Dùng dist của cùng mã Admin từ lượt Tier 2. Sau đồng bộ main, `python3 cms/scripts/check-tier1-fast.py` đạt 17/17. `python3 cms/scripts/run-tests.py --changed` không chọn target Rust. Không chạy lại Tier 2 hoặc build Admin trong PR công cụ này.
- `python3 cms/scripts/build-updates-feed.py --self-test` đạt. Bộ `python3 cms/scripts/test_updates_readiness.py` đạt 7/7. Có kiểm chữ ký sai, gói thay đổi, lịch sử xung đột, ngăn ghi đè, hạ cấp, mốc 0/72 giờ và thiếu artifact.
- Trên bản sao feed chính thức sequence 1, chữ ký hợp lệ, hết hạn 21/12/2026 18:55:35 UTC, health trả mã 1 với expired và core_mismatch (0.2.1 so với GitHub 0.6.0). Dùng --check với base HTTPS của Hub đạt 14/14 gói mà không sửa index nguồn.
- Hai lần chuẩn bị độc lập tại thư mục tạm. Lần đầu giữ danh mục gốc, lần sau dùng delta từ theme tích hợp opendash-starter 3.0.0 với min_cms_version 0.6.0 chỉ để thử. Ứng viên chưa ký, Core 0.6.0, sequence 2, đủ 14 gói, 13 ZIP không đổi byte và giữ digest cũ của cả 14. Đây là hai phương án thử cho cùng sequence. Không công bố hoặc tái sử dụng chúng.
- `smoke_updates_candidate.py` dùng bản sao với URL tương đối và khóa loopback tạm, site mới và site có dữ liệu đều báo fresh và inventory ready. `official_update_center_e2e.py` dùng fixture riêng trên Chrome 1440×900 và 390×844, đạt kiểm tra danh mục đã cài, cập nhật, rollback và xử lý chỉnh sửa cục bộ. Binary release cùng mã CMS với baseline, SHA-256 `f882cad69b3c6a7cae18c9158e982be0c0d370b97192c76edc83f399c4a4e2d9`.
- Chưa thực thi lịch GitHub trên nhánh mặc định. Không ký bằng khóa thật, thay feed, tạo tag, thay version hay phát hành. Cần đối chiếu nguồn và phê duyệt riêng trước khi ký. Lịch kiểm tra chỉ cảnh báo và không gia hạn tự động.

## Goldfish và drift

Goldfish gọn một vòng. Đã xử lý ba Major về phạm vi URL và manifest, xác minh chữ ký nguồn và tách ứng viên, bảo toàn ZIP và lịch sử digest. Đã xử lý một Minor về mốc thời gian và mã thoát. Đối chiếu S01–S04 với thay đổi trên nhánh.

No drift detected.
