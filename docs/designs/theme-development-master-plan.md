# OpenDash Theme Development Master Plan

* **Status:** Implemented
* **Date:** 2026-12-12
* **Baseline:** `a7b19b2a` và hai nhánh Commerce [#756](https://github.com/OpenDash-CMS/opendash-cms/pull/756), [#757](https://github.com/OpenDash-CMS/opendash-cms/pull/757) đang chờ tích hợp.

## Mục tiêu

Một tác giả có thể dùng Builder hoặc REST/MCP để tạo, xem thử, đóng gói và cài lại theme cho shop nhỏ. Kiểm chứng bằng ba kiểu cửa hàng có nhu cầu khác nhau. Mỗi tính năng có đặc tả và kiểm chứng riêng. Kế hoạch này không cấp quyền thay đổi schema, ABI hay phát hành.

## Hiện trạng và khoảng trống

- [Design API](../../cms/crates/opendash-server/src/routes/api_v1/design.rs) đã có GET/PUT design-tokens và theme-options. Dùng lại quyền, phiên bản, giá trị mặc định và cấu trúc đang lưu.
- [Row](../../cms/crates/opendash-server/src/builtin_blocks/row/block.json) đã có ví dụ desktop/mobile. Renderer thẻ sản phẩm trong #756 vẫn đặt cứng hai cột từ md. Cần kiểm tra field nào thực sự tác động HTML ở cả hai ngữ cảnh.
- [Khám phá từ xa](ai-theme-remote-discovery.md) là điểm xuất phát. Kiểm tra schema thực tế trước khi đề xuất endpoint hoặc tool mới. Chỉ tính 20 block Commerce khi chạy bản có cả #756 và #757.
- [Thư viện icon](icon-library.md) đã có 50 tên Core và SVG theme. Ưu tiên đồng bộ cách chọn icon giữa Builder và renderer trước khi tăng số lượng.

## Detailed Implementation Plan

| Mã | Ưu tiên | Phạm vi và đầu ra kiểm chứng được |
| --- | --- | --- |
| [T01](theme-layout-foundation.md) | P0 | Lập ma trận block × field × context. Dùng field set chung cho grid/flex, kích thước, khoảng cách, typography, bề mặt, vị trí, hover và tỷ lệ ảnh. Row và stack trong product-card dùng cùng quy tắc với ngoài thẻ. Kiểm tra hai layout không cần CSS riêng. |
| [T02](theme-layout-foundation.md) | P0 | Đối chiếu token và theme options với giá trị render. Thử palette, font, spacing, radius, button, form và card. Đổi màu toàn site, giữ override cục bộ, reset và chuyển theme không mất cấu hình. |
| [T03](theme-layout-foundation.md) | P0 | Thống nhất breakpoint và giá trị kế thừa với các field đang có. Đọc lại layout cũ, kiểm chứng grid 5/3/2 cột và sidebar trên desktop/tablet/mobile, không sinh tràn ngang. |
| [T13](icon-library.md) | P0 | Mở rộng icon ngay đợt đầu. Một danh mục, tìm kiếm hai ngôn ngữ, icon theme, preview và khám phá từ xa. Có thể làm độc lập T01–T03. |
| [T04](commerce-context.md) | P0 | Binding có kiểu theo context cho text, ảnh, URL, giá, tồn và thuộc tính. Kiểm tra context và fallback khi thiếu dữ liệu. Không cho chạy biểu thức tùy ý hoặc đọc trường riêng tư. |
| [T09](commerce-context.md) | P1 | Dùng binding T04 cho trạng thái giảm giá, có hàng, đăng nhập. Kiểm tra phân quyền ở server và cách ly cache. |
| T05 | P0 | Bắt đầu với 2 card, 1 gallery, 1 bộ lọc và 1 trang chi tiết. Tái dùng pattern hiện có, mở rộng dần tới 53 mẫu trung lập theo nhu cầu đã gặp. |
| [T06](theme-studio-commerce.md) | P0 | Studio gọi Blueprint/API tạo dữ liệu giả lập có thể lặp lại cho thời trang, điện máy và nội thất. Bao gồm tên dài, ảnh thiếu, hết hàng, nhiều SKU, danh mục rỗng. |
| [T07](theme-studio-commerce.md) | P0 | Kiểm kê tool REST/MCP cho schema, icon, pattern, binding, validate, preview, export. Bổ sung ví dụ, lỗi có đường dẫn node và chỉ thêm tool khi thao tác hiện tại không đủ. |
| [T08](theme-studio-commerce.md) | P0 | QA trên 9 trang × 4 viewport. Đo overflow, ảnh lỗi, lỗi JS, keyboard, giỏ hàng và checkout. Lưu ảnh và báo cáo trong Studio nội bộ. |
| T10 | P1 | Drawer, menu, tabs, carousel, quick view dùng hành vi chung. Kiểm tra focus, Escape, giảm chuyển động và fallback không JS. |
| T11 | P1 | Xuất gói theo danh sách file theme được phép. Cài lại trên site sạch, kiểm tra license, assets và loại bỏ bí mật, đơn hàng, ảnh tham khảo, dữ liệu thử. |
| T12 | P1 | Kiểm tra phiên bản CMS, block, icon, binding và plugin trước khi cài. Nâng cấp rồi rollback vẫn giữ nội dung, tùy chọn và override. |

## Thứ tự và ranh giới

1. T01–T03 và T13. Làm bản tối thiểu T06–T08 ngay trước theme đầu tiên. T13 giữ mã riêng để không đổi số các hạng mục đã thống nhất.
2. Thử lần lượt thời trang (swatch, ảnh 3:4), điện máy (lọc SKU, so giá), nội thất (ảnh lớn, tỷ lệ cột). Trong mỗi lượt ghi thao tác tái hiện, kết quả mong đợi và nơi sửa. Sửa khả năng dùng chung trong CMS, hướng dẫn sai trong skill, tự động hóa trong Studio, thiết kế riêng trong theme.
3. T04/T09 cùng Commerce S04–S05 cho giỏ, checkout, tài khoản. Hoàn thiện T05–T08 theo lỗi thực tế. Chạy một lượt bàn giao hoàn toàn qua REST/MCP, không cần shell máy đích.
4. T10–T12 trước khi sản xuất hàng loạt. Chỉ đưa phiên bản theme được duyệt vào repo public.

Studio giữ một site trong repo nội bộ, dùng duy nhất binary debug main. Không thay binary để thử nhánh. Chỉ dùng fixture tạm cho test CMS. Sau khi chuyển site lên panel và đối chiếu bản bàn giao mới reset site chung. Không công bố danh sách website chờ triển khai.

### Verification Plan

- Dùng cùng fixture đối chiếu Builder, REST, MCP, preview và HTML công khai. Đọc lại AST V1 sau lưu. Thử dữ liệu cũ, theme không JS, Commerce tắt/bật và chuyển theme.
- Kiểm tra trang chủ, danh mục, tìm kiếm, sản phẩm, giỏ, checkout, xác nhận, tài khoản và 404 tại 1440, 1280, 768, 390 px. Ghi rõ trang chưa hỗ trợ. Không suy ra tương tác đạt chỉ từ screenshot.
- Theo dõi thời gian dựng, số lượt gọi API, block hoặc CSS phải viết riêng, lỗi lặp lại giữa theme, kích thước bundle và p95. Dùng theme đầu làm mốc. Chỉ đánh dấu Verified khi có bằng chứng theo SHA.
