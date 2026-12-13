# Editor và Studio dùng chung nội dung trang

**Ngày:** 2026-12-13
**Mã nguồn kiểm tra:** `2944292f`, nhánh `feat/editor-studio-tabs` với `origin/main` tại `8e37e990`.
**Thiết kế:** [Editor và Studio](../designs/editor-studio-tabs.md)

## Kiểm thử tương tác

Môi trường macOS 15.8.2 Intel, Rust 1.99.1, Node 24.22.3, Chrome headless qua Playwright. Dùng binary dev và Admin build từ worktree, site tạm riêng, cổng động. Không chạy trên database demo.

| Tình huống | Kết quả |
| --- | --- |
| Giao diện tiếng Việt, trang nháp dạng HTML, thêm stack chứa Text và Heading tự đóng | Một hộp có hai dòng. Sửa H2 bằng bàn phím, chọn đúng stack trong HTML, hủy mở Studio rồi lưu nháp. Toàn bộ body khớp chuỗi kỳ vọng kể cả xuống dòng và trạng thái vẫn là draft. |
| Đổi HTML và Preview 10 lần | Nội dung nguồn khớp sau từng vòng. JSON hỏng chặn Preview và mở Studio. Xóa cấu trúc yêu cầu xác nhận. |
| Ba vòng sửa và lưu qua Editor và Studio trên trang đã xuất bản | Kiểm tra ID, thứ tự, cha con, loại, metadata, thuộc tính responsive, tham chiếu ảnh và Pattern, chữ thay đổi và ID duy nhất. Lưu không sửa trên Editor giữ nguyên body. |
| Tạo trang mới và mở lại trang nháp có HTML thuần | Kiểm tra có nút Studio khi tạo mới. Trên trang nháp, Lưu và mở giữ thay đổi, Bỏ thay đổi và mở giữ bản đã lưu. Thoát Studio về Editor vẫn là nháp. |
| Bảo vệ nội dung | Từ chối lưu khi mất hộp. Sau 412 hoặc 401, nháp còn lại. Kiểm tra riêng 401 giữa lúc gõ JSON và lúc Preview không ghép được dữ liệu. Phần chưa ghép được cho sao chép, không ghi đè bản hợp lệ. |
| Chrome desktop và màn hình hẹp | Kiểm tra 1440, 390 và 360 px, không tràn ngang, không có lỗi runtime trong lượt đạt. |

Chạy lại bằng `python3 cms/scripts/tinymce_editor_e2e.py --binary cms/target/debug/opendash --artifacts <thư-mục-tạm>` sau khi build Admin và binary. Kiểm thử mới dùng chung quy trình tạo và dọn site trong script này.

Đối chiếu cục bộ bổ sung bằng bản sao chỉ đọc của nội dung Liên hệ phiên bản 5. 26 block cho 3 hộp ngoài cùng, 10 lượt dựng và đọc lại khớp nguồn. Trên site tạm, chuyển tab bằng bàn phím, đổi thứ tự cụm trong HTML và kiểm tra vùng chọn, xác nhận script không chạy và token giả bị chặn. Không lưu thay đổi vào trang gốc.

## Giới hạn

Bài viết mặc định không bật Builder theo [cấu hình lõi](../../cms/crates/opendash-core/src/content/editor_projection/types.rs#L235). Giao diện này giữ hai tab HTML và Preview khi thiếu hỗ trợ như đặc tả đã duyệt. Bản nháp phục hồi nằm trong bộ nhớ của phiên Admin. Đóng tab hoặc tải lại toàn bộ ứng dụng có thể làm mất phần chưa lưu. Studio có thể bọc HTML tự do thành Text khi lưu. Kiểm tra cấu trúc và nội dung theo ngữ nghĩa qua lần lưu Studio, không cam kết HTML sau khi Studio chuẩn hóa có cùng từng byte. Chưa kiểm thử Windows, Linux, Tầng 2 hay bản phát hành đóng gói độc lập.

## Đối chiếu thiết kế

Tách BodyTabs và bodyCanvas cho Trang và Bài viết hỗ trợ Studio để giữ nguyên adapter của các loại khác. Kiểm thử đơn vị mở rộng script có sẵn của Editor. Không thay đổi schema, API hay định dạng lưu.

## Kết quả kiểm tra

- Tầng 0 qua hai checkpoint. Admin typecheck và build đạt. Vite có cảnh báo chunk lớn.
- 15 kiểm tra tĩnh Tầng 1 đạt qua các lượt. Python hệ thống 3.9 thiếu tomllib. Chạy lại standards và self-test bằng Python 3.12 sau khi sửa giới hạn dòng và nút Style A. Chạy lại i18n strict, standards và diff check sau thay đổi Admin cuối.
- `node --test cms/admin/scripts/test-mixed-body-editor.mjs` đạt 9/9.
- `python3 cms/scripts/run-tests.py --changed` đạt 462/462 được chọn gồm core 282, engine 87, server 11 và tích hợp i18n/ops 82. Các chỉnh sửa tiếp theo trong lúc chạy chỉ liên quan Admin và kịch bản Chrome, không thay đổi mã Rust hoặc catalog.
- Chrome E2E đạt trên mã nguồn nêu trên, gồm thử chia văn bản Unicode vượt 4 MiB thành hai phần và đối chiếu nội dung. Không dùng lại ngưỡng cũ 32 KiB trong test. Một lượt trước gặp timeout khi chờ trường Studio, các lượt cuối chờ điều khiển sẵn sàng và hoàn tất.
