# Commerce context và block giao dịch — T04, T09, S04, S05

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))

**Approved By:** Owner

**Approval Evidence:** 2026-12-13, “Duyệt, áp dụng cả 7 đề xuất vào đặc tả rồi triển khai T04, T09, Commerce S04, S05 đi.”

**Goldfish Review:** design_critic và implementation_readiness, một vòng trên 7e21426b. Chấp nhận đủ 7 đề xuất sau gộp.

**Date:** 2026-12-13

## Mục tiêu và phạm vi

Theo [Theme Plan](theme-development-master-plan.md) L26–27 và [Commerce Plan](opendash-commerce-master-plan.md) L44–51,117–126,151–160. Người dựng theme có thể gắn dữ liệu sản phẩm và bố trí các bước mua hàng trong Studio, REST, MCP. Một feature, một PR. Không đưa dữ liệu thật vào gói. Giữ Studio AST V1, dịch vụ thanh toán, phiên khách, quy tắc tồn, quyền tải và dữ liệu hiện có. Không migration, plugin mới, cổng thanh toán mới hoặc thay đổi chính sách giá.

Hiện public_storefront.rs L257–325 chọn HTML theme hoặc HTML nhúng rồi bọc page/index. storefront_context.rs L19–73,501–580 đã phân tuyến và tải dữ liệu theo phiên. Chọn AST theo route và các fragment Core dùng chung thay vì cho theme sao chép logic form hoặc tạo API giao dịch thứ hai. Chi phí là phải duy trì cả đường HTML cũ lẫn AST. Giữ tương thích bằng test so sánh và fallback nguyên trang trước khi gửi HTML. Không cho theme cung cấp HTML tùy ý cho phần giao dịch trong AST.

## Detailed Implementation Plan

### Slice S01 — T04 dữ liệu theo kiểu

- **Dependencies:** opendash-core/src/builder/document.rs L108–134, opendash-engine/src/page/blocks_commerce/product_context.rs và schema registry. Giữ BlockNode hiện tại.
- **File Ownership:** Core registry và validator, Engine page/blocks_commerce, Admin Studio inspector, schema và tài liệu authoring.
- **Acceptance Criteria:** core/product-field dùng props source dạng enum title, image, url, price, stock, attribute và key cho thuộc tính công khai. Đích tương ứng văn bản, ảnh đã kiểm media, liên kết qua URL policy, giá theo tiền tệ, nhãn tồn và văn bản. Chỉ nhận fallback văn bản được escape hoặc ẩn khi thiếu. Không truy cập path tự do, SQL, HTML, dữ liệu riêng hay biểu thức. Lấy sản phẩm gần nhất trong card/list hoặc chi tiết theo context S01 kế thừa Commerce Foundation đã nạp, không query từng thẻ. Báo lỗi theo path và node ID khi sai context, key hoặc kiểu. Giá và tồn theo biến thể dùng cùng nguồn cập nhật với buy box. REST và MCP công bố cùng schema, Studio lưu và mở lại không mất props.
- **Rollback:** Gỡ node mới khỏi bản sao layout trước khi hạ phiên bản. Giữ bản gốc và dữ liệu Commerce.

### Slice S02 — T09 điều kiện

- **Dependencies:** S01, phiên khách đã xác thực và cache trang hiện hành.
- **File Ownership:** Core validator, Engine render, Server public/commerce và preview, Admin inspector.
- **Acceptance Criteria:** core/commerce-condition có predicate on_sale, in_stock hoặc logged_in và negate boolean. Hai điều kiện đầu dùng biến thể hiện hành, điều kiện cuối chỉ dùng khách Commerce đã xác thực. Context không xác định luôn ẩn kể cả negate. Không gửi nhánh ẩn chứa dữ liệu khách. Điều kiện hiển thị không cấp quyền. Từ chối chứa form hay block giao dịch bắt buộc. Trang có phụ thuộc phiên và các route giao dịch phải bỏ qua đọc/ghi cache dùng chung trước render, private, no-store, không tái sử dụng ETag, kể cả trong layout lồng. Preview dùng khách giả lập không PII. Kiểm thử xen kẽ hai khách và anonymous cùng URL, cả cache nóng.
- **Rollback:** Bỏ điều kiện bằng bản layout trước, không thay session hay quyền.

### Slice S03 — Commerce S04 giỏ và đặt hàng

- **Dependencies:** S01–02, dịch vụ giỏ, checkout, tra đơn, JS Commerce và templates tích hợp.
- **File Ownership:** Core schema, Engine validation và render, Server routes/commerce, builtin_themes/commerce, theme loader, Admin Studio và API/MCP dùng chung validator.
- **Acceptance Criteria:** templates/commerce/{slug}.json là BuilderDocument V1. Ưu tiên override Studio hợp lệ theo theme/locale, JSON, HTML cũ, mặc định Core. Giữ page/index shell. Chọn theo route server. Cart gồm cart-items, cart-coupon, cart-summary. Checkout có đúng một checkout-form chứa mỗi phần đúng một lần gồm checkout-contact, checkout-address, shipping-methods, payment-methods, checkout-summary, checkout-submit. Cho phép row/column/stack tĩnh, cấm lồng form, ẩn, điều kiện hoặc trùng phần bắt buộc. Giỏ thuần số bỏ yêu cầu giao hàng khi render. order-received dùng order-confirmation, order-lookup dùng order-tracking. Mọi ID có prefix core/. Giới hạn độ sâu và tổng node như Builder. Lỗi có path, từ chối lưu công khai, activate, reload và import sai, giữ bản tốt trước. Dữ liệu cũ hỏng khi đọc dùng mặc định an toàn và diagnostic.
- Tách fragment từ HTML nhúng, giữ hook DOM, CSRF, token idempotency, form semantics, nhãn đa ngôn ngữ và JS hiện hành. Server kiểm lại số tiền, quyền, tồn và trạng thái thanh toán. Không tin tham số URL để hiện receipt. Thử COD, QR, thay phí, coupon sai/hết hạn, mất mạng, submit đôi, tranh đơn vị cuối, đối chiếu một đơn và tồn đúng.
- **Rollback:** Khôi phục template và override trước đó, không phát lại giao dịch.

### Slice S04 — Commerce S05 tài khoản và bàn giao

- **Dependencies:** S03 và các dịch vụ tài khoản, địa chỉ, đơn, quyền tải đang có.
- **File Ownership:** cùng lớp S03, tests, cms/scripts, skill theme-authoring và theme-qa, docs/verification.
- **Acceptance Criteria:** account có customer-account và customer-addresses, account-orders có customer-orders và customer-downloads, download-claim dùng customer-downloads theo ngữ cảnh claim. Dùng danh tính server và quyền cấp riêng cho từng tài nguyên. Khách chưa đăng nhập thấy luồng xác thực hoặc claim hợp lệ theo chính sách đang có. Không cho chọn customer ID bằng props. Kiểm tra hết hạn, thu hồi, đổi theme, không đọc chéo tài khoản hoặc lộ link tải trong preview, log, cache hay gói.
- **Rollback:** Phục hồi theme cũ và override đã sao lưu. Giữ dữ liệu khách và giao dịch nguyên vẹn.

### Ràng buộc sau Goldfish

- S01 sở hữu context. SKU mặc định hoặc SKU đầu, giữ lựa chọn kể cả hết hàng. Chỉ dùng thuộc tính công khai S03. Fallback chuỗi rỗng mặc định. S02 cấm picker trong condition. Cập nhật từng card độc lập khi đổi SKU, chỉ cho phép nhánh sản phẩm công khai thay đổi ở client. logged_in chỉ server quyết định.
- Mỗi phần được liệt kê trong S03 và S04 xuất hiện đúng một lần trên route tương ứng, theo thứ tự cấu hình. Chỉ checkout-form chứa các con checkout. Container tĩnh không được ẩn các phần. Loại shop khỏi AST giao dịch. Dependency phiên phải xét cả layout lồng trước cache lookup, bỏ cache khi không rõ. Kiểm thử thay override lúc cache nóng.
- Khóa override theo theme, locale và slug. Dùng Studio và API/MCP file theme để đọc, ghi và xuất BuilderDocument đã hợp nhất cho locale đích. Thiếu thì theo thứ tự S03. Sai hoặc render lỗi trả tài liệu Core an toàn. Giữ riêng HTML cũ, không bọc lại nguyên trang. Kiểm tra QR và không lặp giao dịch.
- Shell AST chỉ nhận context công khai và placeholder một lần. Dữ liệu riêng ở fragment Core đúng quyền. Kiểm tra HTML cuối đủ phần, đúng một checkout và không lồng form, nếu bị bỏ, nhân đôi hoặc lồng thì trả tài liệu Core độc lập. Preview dùng fixture cố định bỏ cookie, token URL. Thử shell đọc dữ liệu riêng và quét HTML/JSON.
- Ownership tương đối từ cms/crates. S01–02 sửa opendash-core/src/builder/validation/product_context.rs, opendash-engine/src/page/blocks_commerce/product_context.rs, opendash-engine/src/storage/commerce/storefront_hydration.rs, opendash-server/src/builtin_themes/opendash-commerce.js và builtin_blocks/{product-field,commerce-condition}/block.json. S03–04 thêm opendash-core/src/builder/commerce_layout.rs, sửa opendash-engine/src/theme/auto_discover.rs, opendash-server/src/routes/commerce/{public_storefront,storefront_context}.rs, builtin_themes/commerce/*.html và builtin_blocks/<slug>/block.json. Tất cả slice dùng opendash-embedded-assets/src/builtin_blocks.rs, test trong module và cms/scripts/commerce_context_e2e.py.
- Đo trên cùng máy và dữ liệu theo [S01](../verification/2026-12-12-commerce-theme-baseline.md), giải trình mọi vượt ngân sách.

### Verification Plan

- Tier 0 giữa các slice. Cuối feature chạy Tier 1, changed tests, Admin typecheck/build, test schema, AST round-trip, lint đường dẫn, fallback và cache. So số truy vấn, kích thước JS và render với S01 Commerce. Không tăng truy vấn tuyến tính theo số card.
- E2E site tạm cô lập, hai layout khác nhau và theme legacy, 1440×900, 768×1024, 390×844, 320×640. Chuột, Tab, cảm ứng, overflow, JS, focus. Đối chiếu bảng P0 và toàn bộ Verification Plan của Commerce Master Plan, gồm giỏ hỗn hợp, hàng số, địa chỉ lưu, hết hạn giữ tồn, backup/restore và plugin tắt.
- Từ client REST/HTTP MCP chỉ dùng quyền tương ứng, không shell/repo đích, dựng hai theme, thêm/di chuyển/lưu/mở lại, validate, preview, xuất nguồn, cài site sạch, đổi A/B/A và tắt/bật Commerce bằng quyền Admin tách biệt. Kiểm tra token dựng theme không đọc đơn hay can thiệp tiền. Không dùng site Studio thật. Lưu bằng chứng đã lọc. Bất kỳ mục P0 chưa chạy phải ghi NOT RUN và chưa công nhận S05 Verified.
