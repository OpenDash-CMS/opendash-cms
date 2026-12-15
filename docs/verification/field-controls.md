# Kiểm chứng Field Controls FC10 và FC11

Ngày 15/12/2026 · [Đặc tả và danh mục ngoại lệ](../designs/field-controls-master-plan.md#fc10--bảng-tích-hợp-và-ngoại-lệ)

Bản nền `55a05e6d`, giao diện `7dc5ec18`, kiểm thử `57464d05`. Không đổi Rust, hợp đồng dữ liệu hay migration. Bài trình duyệt dùng Chrome trên macOS, tiến trình debug của bản nền và site tạm tách riêng. Để kiểm tra giao diện mới trước khi nhúng vào binary, Playwright phục vụ bundle Admin của nhánh tại cùng origin, giữ API của tiến trình thật. Ma trận component dùng Vite. Không ghi lên website demo.

## Kết quả

| Phạm vi | Bằng chứng | Kết quả |
| --- | --- | --- |
| Tĩnh | `run-tests.py --check`, TypeScript, build Admin, `check-tier1-fast.py`, `git diff --check` | Đạt. 15/15 cổng tĩnh, gồm Style A và kiểm tra dịch. Có cảnh báo Rust và kích thước bundle. |
| Admin | `test:fields`, `test:studio-ux`, `test:studio-components`, `test:media-preview`, `test:nav` | 22 + 21 + 7 + 5 + 14 = 69 ca đạt. |
| Khám phá | [Ma trận](../../cms/scripts/e2e/content/field_controls_matrix_e2e.py) | REST và MCP khớp danh mục trên host thật. Block và Options có 27 loại, Content và Term có 26, Owner Settings có 16. |
| Lưu và đọc | [Builder](../../cms/scripts/e2e/content/field_controls_persistence.py) và [mẫu](../../cms/admin/scripts/field-control-matrix.mjs) | Cài theme tạm với block thử, nạp ảnh, bài và term thật. Ghi các giá trị mẫu vào trang nháp qua API rồi đọc lại đúng JSON. 37 biến thể gồm 3 loại UI không ghi giá trị. Đọc ẩn danh trả 401. Lần ghi dùng phiên bản cũ trả 412 và không đổi tài liệu. |
| Form | [Kiểm tra từng màn hình](../../cms/scripts/e2e/content/field_controls_host_checks.py) | Hai form Content và Term ở 12 chiều rộng từ 240 đến 1024 px. Kiểm tra chia cột, nhãn trái, trường chỉ đọc và trường con. Thử năm kích thước cửa sổ và CSS zoom 200%. Thử sửa HTML ở sidebar, kéo ảnh sản phẩm qua hàng, phím Home và gỡ ảnh. |
| Cấu hình | [Fixture Admin](../../cms/admin/scripts/field-host-harness.jsx) | Ba nguồn cấu hình tách biệt. Kiểm tra khóa khi thiếu CSRF, lưu độc lập, tải lại nhật ký không xóa nội dung đang nhập. Dùng dữ liệu giả để thử giữ, đổi, hủy và xóa secret cho plugin và Theme Functions. Không chụp ô mật khẩu. |
| Hồi quy | `field_controls_and_models_ux_e2e.py`, `autosave_discard_e2e.py` | Đạt trên site tạm. Kiểm tra cả trường lỗi trong nhóm, 500 khi bỏ bản tự lưu, thử lại và toast. Một lượt bổ sung đổi thứ tự bảy ảnh, chọn một và nhiều term, lưu rồi tải lại đã đạt sau khi tăng thời gian chờ giao diện. |

## Trình soạn thảo và Studio

`tinymce_editor_e2e.py` đạt cả ba lần lưu và mở lại. Lượt đầu nạp JavaScript mới dưới tên cũ nên không khởi tạo được editor. Lượt kiểm tra lại nạp cả index và các tệp cùng bản build của nhánh. Trong các lượt chuyển trang, Playwright có ghi nhận một số request tài nguyên frontend không hoàn tất. Các phép thử này không chứng nhận mọi request của trang.

`studio_template_regions_e2e.py` đạt sau khi nạp đồng bộ index và tăng thời gian chờ trạng thái nút lưu từ 5 lên 30 giây. Đã chỉnh sửa, preview, lưu, mở lại, đặt lại và kiểm tra trang công khai của header, footer, single, index và archive. Đã kiểm tra đổi qua lại giữa hai theme, xung đột phiên bản và bảo toàn nội dung.

## Phản hồi nhập liệu

Đo trên cùng máy và cùng fixture `?inputs` trong Chrome với Vite. Đợi một khung hình, gửi sự kiện nhập ở ô tiêu đề và kiểm tra giá trị trong JSON của React ở khung hình kế tiếp. Bỏ 5 lần làm nóng, lấy mẫu thứ 29 của 30 số đo đã sắp tăng dần. Lượt đầu khi nhiều tiến trình chạy song song có p95 17,7 ms trên bản nền và 107,2 ms trên nhánh, vượt mục tiêu 100 ms. Ba lượt đo lại ở mỗi bản cho p95 lần lượt 81,6 / 17,8 / 17,2 ms trên bản nền và 17,6 / 17,5 / 17,7 ms trên nhánh. Không có request khi nhập. Kết quả phụ thuộc tải máy và không dùng để kết luận tăng tốc.

## Giới hạn

Bài kiểm thử lưu Builder kiểm tra dữ liệu qua API, thao tác UI được kiểm tra riêng theo nhóm. Các phản hồi giả lập không chứng nhận lưu secret ở máy chủ. Chưa thử trực tiếp trình đọc màn hình, thiết bị cảm ứng vật lý, trình duyệt khác, chuyển tài khoản khi khôi phục bản nháp hoặc đầy đủ tổ hợp quyền và plugin vắng mặt. CSS zoom không thay thế kiểm tra zoom của trình duyệt. Chưa đo độ trễ iframe. `run-tests.py --changed` không chọn test Rust cho phạm vi này. Chưa chạy Tầng 2, chưa kiểm chứng binary sau merge và chưa phát hành.
