# Theme Layout Foundation — T01, T02, T03

* **Status:** Draft
* **Date:** 2026-12-13
* **Branch:** `feat/theme-layout-foundation`
* **Baseline:** `17dea538`, nhánh [#756](https://github.com/OpenDash-CMS/opendash-cms/pull/756) đã đồng bộ main sau T13. Không phụ thuộc S03 Commerce.

## Mục tiêu

Tác giả dựng thẻ dọc cho thời trang, thẻ ngang cho điện máy và khu vực có sidebar bằng Builder hoặc REST/MCP. Cùng AST và cùng theme phải cho cùng bố cục trong preview và trang công khai. Theo [Master Plan](theme-development-master-plan.md), làm lần lượt T01, T02, T03 trong một PR. Giữ nguyên Rust thuần trong Core, AST V1 và single binary. Không thêm migration, plugin, dịch vụ, quyền ghi, CSS tự do hoặc field type mới.

## Hiện trạng và lựa chọn

- [Product context](../../cms/crates/opendash-engine/src/page/blocks_commerce/product_context.rs) L27–56 duyệt phẳng và đặt cứng row hai cột, stack dọc. [Native layout](../../cms/crates/opendash-engine/src/page/blocks_layout.rs) L133–410 có sẵn row, column và stack. Dùng chung hàm dựng wrapper để tránh hai hệ layout. Không render lại toàn bộ cây qua renderer trang vì có nguy cơ mất SKU, sinh form lồng, truy vấn lại và bỏ qua giới hạn cây.
- [Design tokens](../../cms/crates/opendash-core/src/theme/design_tokens.rs) đã có colors, fonts, radii, spacing, shadows. [Design API](../../cms/crates/opendash-server/src/routes/api_v1/design.rs) đã có GET/PUT. Tái sử dụng thay vì lưu một bảng cấu hình mới. Override hiện có phạm vi site, không tự chuyển sang per-theme.
- [Commerce grid](../../cms/crates/opendash-engine/src/page/blocks_commerce/mod.rs) L89–107 giải ba giá trị columns nhưng chỉ lấy gap desktop. CSS hiện có hai ngưỡng 768/1024. Không đổi breakpoint toàn CMS.

## Detailed Implementation Plan

### Slice S01 — T01, bố cục và field dùng chung

- **Dependencies:** #756, catalog đã resolve field set, product context và validation hiện có.
- **File Ownership:** cms/crates/opendash-engine/src/page/{blocks_layout.rs,blocks_layout_grid.rs,blocks_commerce/product_context.rs,blocks_commerce/product_list.rs,blocks_commerce/mod.rs}, cms/crates/opendash-core/src/builder/validation/product_context.rs, cms/crates/opendash-server/src/builtin_blocks/, .agents/skills/opendash-theme-authoring/references/.
- **Acceptance Criteria:** Cùng props row, column, stack cho cùng bố cục trong và ngoài thẻ. Hai thẻ của cùng sản phẩm cập nhật SKU và số lượng độc lập, hoạt động khi tắt JS. Không phát sinh SQL theo node.
- **Rollback:** Revert renderer và schema cùng nhau. Giữ nguyên document, dữ liệu Commerce, tên block và field.

1. Xuất ma trận block × field × context trong tài liệu authoring cho row, column, stack, card, product-card, product-list, related-products, gallery, price, add-to-cart. Ghi rõ trường có thể điều khiển grid/flex, width, spacing, typography, surface, position, hover, ratio và trường chưa hỗ trợ. Chỉ công bố field có renderer. Tận dụng field set hiện có, giữ tên và kiểu cũ.
2. Thay flatten bằng traversal có kiểm tra giới hạn AST hiện hành. Truyền product, parent, danh sách con hợp lệ và schema đã có trong render context. Dùng chung wrapper, truyền đúng span cha và thứ tự. Không dùng HTML do người dùng nhập làm marker. Không thay đổi whitelist, form ngoài, escaping, disabled preview, nonce, cache, validation và cơ chế chọn sản phẩm.
3. Giữ fallback hai cột từ md và stack gap 3 cho wrapper product cũ không có props layout. Khi có cấu hình rõ ràng, dùng quy tắc native. Thẻ mặc định không có cây tùy chỉnh giữ output cũ. Kiểm thử độc lập, danh sách và related; kiểm tra tương thích với icon T13.

### Slice S02 — T02, design tokens và theme settings

- **Dependencies:** S01, ThemeDesignTokens và theme-options hiện hành.
- **File Ownership:** cms/crates/opendash-core/src/theme/design_tokens.rs, cms/crates/opendash-server/src/builtin_themes/opendash-commerce.css, cms/crates/opendash-engine/src/page/blocks_commerce/, cms/crates/opendash-server/src/routes/api_v1/design.rs (đối chiếu và test), tài liệu theme.
- **Acceptance Criteria:** Một thay đổi màu thương hiệu tác động đồng bộ CTA và trạng thái focus. Thay font, spacing, radius và shadow trên card, form và nút. Reset trả về giá trị theme, override cục bộ còn nguyên. Không thay đổi theme chưa khai báo token liên quan.
- **Rollback:** Gỡ các điểm tiêu thụ CSS mới, không xóa override hoặc theme options.

1. Ghi ma trận token → biến CSS → phần tử. Dùng các nhóm hiện có với khóa primary, surface, text, body, heading, card, button, input và card-gap phù hợp schema. Chỉ dùng var(--od-…) với fallback tương ứng giá trị cũ. Giữ class và hook. Ưu tiên field cục bộ tường minh > token site > token theme > fallback. Phân biệt field do tác giả ghi kể cả 0 và giá trị mặc định do schema cấp. Không dùng !important và không chèn giá trị token thô vào HTML.
2. GET đọc version hiện hành, PUT design-tokens giữ DesignWrite, If-Match và writer hiện tại. Chỉ sửa khóa đích trong bản đầy đủ, bảo toàn khóa khác. Kiểm thử từ chối token sai, thiếu quyền, version cũ, reset, chuyển A → B → A. Theme options theo locale giữ nguyên. Tài liệu chỉ hướng dẫn tool đã xác minh và nêu rõ phạm vi override toàn site.

### Slice S03 — T03, responsive

- **Dependencies:** S01–S02, responsive_i64_cascade_flags và CSS hiện có.
- **File Ownership:** cms/crates/opendash-engine/src/page/{blocks_layout_grid.rs,blocks_commerce/mod.rs,blocks_commerce/product_list.rs,blocks_commerce/categories_search.rs}, cms/crates/opendash-server/src/builtin_themes/opendash-commerce.css, cms/admin/src/fields/ nếu cần, cms/scripts/theme_layout_e2e.py.
- **Acceptance Criteria:** Grid 5/3/2 cột với gap 24/16/12 px, sidebar xuống dòng đúng ngưỡng, không tràn ngang và không mất giá trị sau lưu. Hàng ngang và slider vẫn cuộn bên trong.
- **Rollback:** Trở lại biến gap cũ. Không đổi dữ liệu đã lưu.

1. Dùng object desktop/tablet/mobile hiện hành. Gap scalar giữ cả ba mức, thiếu tablet kế thừa desktop, thiếu mobile kế thừa tablet, giữ 0, giới hạn 0–64. Giữ quy tắc columns cũ để không đổi site hiện có (scalar d/min(d,2)/1, object thiếu tablet dùng desktop, thiếu mobile dùng 1, giới hạn 1–6). Không làm phẳng object khi ghi qua API.
2. Product list, related và categories giữ --od-grid-gap cho theme cũ, thêm biến theo mức có fallback. Grid, row và slider dùng cùng ngưỡng mobile <768, tablet 768–1023, desktop ≥1024. Kiểm tra công thức chiều rộng slide theo gap thực. Sidebar dùng row/column sẵn có, drawer tương tác thuộc T10.

### Verification Plan

- Tầng 0 sau S01, S02 chạy run-tests.py --check, typecheck khi sửa Admin. Một lượt sync trước Tầng 1. Chạy check-tier1-fast.py, run-tests.py --changed, Admin build nếu sửa, git diff --check, drift và E2E với site tạm và cổng riêng, không thay binary Studio.
- Unit test so wrapper native và product, AST lỗi, scalar, object thiếu mức, zero, off-scale, fallback. Integration kiểm tra schema REST/MCP, preview, public, cache sau đổi token, quyền và stale write. Đối chiếu số query 4/24 thẻ và không thêm query cho layout.
- Chrome đo computed style ở 390/767/768/1023/1024/1280/1440 px. Đo cột, gap, tỷ lệ, sidebar và overflow tối đa 1px. Chạy script baseline Commerce --context cho hai SKU, JS tắt/bật và COD. Ghi SHA, lỗi và mục chưa chạy. Chỉ dùng fixture trung lập.
