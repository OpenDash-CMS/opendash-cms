# Commerce theme S01 — số đo ngày 12/12/2026

Nguồn kiểm kê CMS a7b19b2a (v0.4.0). Binary debug dùng chung của main tự báo opendash 0.3.0, chưa xác nhận SHA binary. Kết quả chạy chỉ áp dụng cho binary này. Chromium cục bộ, site tạm tự dọn, Storefront cài sẵn, dữ liệu giả. Không dựa vào site đang hoạt động.

Xem [cách chạy](../designs/commerce-theme-foundation.md) và [fixture S01](../../cms/scripts/e2e/commerce/commerce_theme_baseline.py). Tạo 26 sản phẩm gồm đỏ/S và xanh/XL, hàng đơn, hàng không giao vật lý, hết hàng, sale, thiếu ảnh và danh mục trống. [Commerce E2E](../../cms/scripts/e2e/commerce/commerce_core_e2e.py) đạt 15/15 riêng, có upload và tải hàng số. Đơn COD của fixture khớp mã, phương thức và tổng 50.000 VND trong Admin. Kiểm tra giới hạn JSON 10 dòng (endpoint gợi ý chỉ lấy trang đầu, cần kiểm tra phân trang qua /shop), lọc còn hàng trả 25 và danh mục trống trả 0.

| ID core | Nguồn hoặc trường chính | REST = MCP | Preview và SSR | Skill authoring |
|---|---|---|---|---|
| cart-badge | giỏ phiên, label | đạt | od-cart-badge | có |
| mini-cart | giỏ phiên, heading | đạt | od-mini-cart | có |
| product-buy-box | sản phẩm, product_id | đạt | od-buy-box | có |
| product-categories | phân loại | đạt | od-product-categories | có |
| product-gallery | sản phẩm, product_id | đạt | od-product-gallery | có |
| product-list | truy vấn sản phẩm | đạt | od-product-list | có |
| product-reviews | sản phẩm, product_id | đạt | od-product-reviews | có |
| product-search | catalog | đạt | od-product-search | có |
| related-products | sản phẩm, product_id | đạt | tiêu đề riêng Related probe | có |

Token site:read và mcp:access kiểm tra GET /api/v1/blocks và get_block_schema. Khởi tạo và giao dịch bằng context riêng. Mốc render kiểm tra chuỗi HTML của trang tổng hợp, không xác nhận tương tác từng block. Chưa có metadata context tách riêng, không suy ra quyền ghi từ quyền xem schema. Cần thêm scope ghi cho lắp ráp. S02 cần thẻ tùy chỉnh và state độc lập, S03 thiếu lọc thuộc tính kết hợp. Tìm kiếm tức thời, mua ngay và phản hồi đánh giá đã có trong luồng E2E.

| URL | Trung vị responseStart (ms) | Tổng encodedBodySize script ngoài (byte) |
|---|---:|---:|
| / | 161,1 | 492761 |
| /shop | 118,9 | 492761 |
| /products/sample-0 | 148,5 | 492761 |

Mỗi trang bỏ lượt đầu và lấy năm lượt tiếp. Kích thước tài nguyên không phải lượng truyền mới mỗi lần. SQL query count NOT RUN vì binary hiện có không xuất bộ đếm. Chưa kiểm chứng hiệu năng S02/S03.
