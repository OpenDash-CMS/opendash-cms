# Release readiness v0.7.0 — kiểm chứng Official Updates

- **Status:** Implemented
- **Approved By:** Owner (Thiên Trần)
- **Approval Evidence:** “Mình duyệt phương án xử lý R01 và R02 nhé. Bạn tách feature riêng, triển khai trọn gói cả 4 slice, chạy test và mở PR cho mình nhé. Chưa thay feed công khai, tạo tag hay publish vội.”
- **Goldfish Review:** Một vòng độc lập. Tiếp nhận 3 Major và 1 Minor về URL, chữ ký, lịch sử digest và biên thời gian.
- **Document ID:** release-readiness
- **Author:** Aster · 22/12/2026 · 6e0e28da

Feed công khai hết hạn ngày 21/12/2026 và vẫn trỏ core 0.2.1. Hub dùng URL tuyệt đối mà trình kiểm tra offline hiểu thành đường dẫn file. Mục tiêu là kiểm tra và tạo ứng viên riêng, xác minh chữ ký nguồn kể cả khi gia hạn nguồn hết hạn, tạo ứng viên chưa ký, kiểm soát thứ tự và quyền công bố của Owner. Không sửa runtime, DB, Admin hoặc tự ký, tự phát hành.

## Detailed Implementation Plan

- S01. Chấp nhận URL Hub với base URL tin cậy do người vận hành chỉ định, giữ URL tương đối, giới hạn file trong thư mục gói và kiểm manifest.
- S02. Tạo ứng viên ở thư mục mới từ index và các gói đã kiểm chứng, ghim phiên bản Core đã phát hành, bảo toàn danh mục và lịch sử digest, tăng sequence. Hỗ trợ thay gói có chủ đích và ngăn hạ phiên bản. Giữ byte ZIP, chặn xung đột và lịch sử quá 32 digest.
- S03. Kiểm tra thời hạn và phiên bản với mã thoát cho tự động hóa, cảnh báo trước 72 giờ, kiểm tra hằng ngày chỉ đọc, quy trình gia hạn định kỳ có duyệt.
- S04. Kiểm chứng staging, tài liệu vận hành và checklist phát hành. Chỉ dùng khóa thử tạm thời trên loopback cho E2E.

### Verification Plan

Tier 0 giữa slice, Tier 1 cuối. Kiểm thử URL và đường dẫn ngoài phạm vi, digest, sequence, phiên bản, mốc thời gian và gia hạn. Dùng bản sao 14 gói, thử feed hợp lệ trên site mới và site đã có dữ liệu, kiểm tra feed cũ bị từ chối. Đối chiếu drift và ghi các giới hạn trước PR.
