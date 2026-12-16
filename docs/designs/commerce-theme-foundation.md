# Commerce Theme Foundation — S01 đến S03

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))

**Approved By:** Owner

**Approval Evidence:** Owner duyệt triển khai S02 và S03 sau khi chấp nhận 8 sửa đổi Goldfish ngày 2026-12-12. S01 theo yêu cầu triển khai ban đầu.

**Goldfish Review:** design_critic và implementation_readiness đã hoàn tất trên bản đầu L1–38. Owner đồng ý áp dụng 8 sửa đổi. Các hợp đồng dưới đây là thiết kế đề xuất, chưa phải API đang chạy.

**Date:** 2026-12-12

**Baseline:** v0.4.0, a7b19b2a. [Master Plan](opendash-commerce-master-plan.md). S01 là kiểm kê và thử nghiệm. S02 và S03 là hai tính năng riêng, duyệt và tích hợp tuần tự. Đặt trước 0085_commerce_attributes.sql cho S03. S01 và S02 không migration.

## Mục tiêu và phạm vi

Chủ shop nhỏ cần thay bố cục trang sản phẩm mà không mất hành vi mua. Người mua cần tìm đúng hàng theo thuộc tính thực của một biến thể. Người dựng theme phải phát hiện hỗ trợ từ xa trước khi dùng. Giữ nguyên checkout, không thêm plugin, thư viện runtime, kho hoặc cơ chế thanh toán. Không thay URL cũ hay giới hạn ba trục biến thể hiện có.

## Detailed Implementation Plan

### Slice S01 — Kiểm kê và tái hiện

- **Dependencies:** v0.4.0 source
- **File Ownership:** cms/scripts/commerce_theme_baseline.py
- **Acceptance Criteria:** 9 schema khớp và đơn COD khớp Admin
- **Rollback:** Xóa fixture tạm

1. Chạy Commerce E2E với debug main trên dữ liệu CMS tạm. Đo thời gian phản hồi trang chủ, shop, chi tiết. Dùng storefront mặc định và chèn mini-cart vào mẫu thử nếu thiếu. Kiểm tra đơn COD và số tiền phía Admin. Không truy cập dữ liệu cửa hàng đang vận hành.
2. Bộ mẫu tổng hợp có hàng đơn, hàng số, biến thể đỏ/S và xanh/XL thiếu đỏ/XL, hàng hết, giá sale, thiếu ảnh, danh mục rỗng và hơn một trang hàng. Chạy lại từ đầu trên thư mục tạm. Xóa sau kiểm tra.
3. Đối chiếu registry, schema từ xa, preview, SSR, skill và test từng ID. Agent dùng token chỉ đọc và MCP/REST để báo ID, context, trường, quyền thiếu, trạng thái không xác định khi bị từ chối. Không lấy token qua báo cáo. Ghi baseline dưới docs/verification, phân biệt kiểm tra tĩnh và chạy thực tế.

### Slice S02 — Context, thẻ và chi tiết

- **Dependencies:** S01
- **File Ownership:** cms/crates/opendash-engine/src/page/blocks_commerce, cms/admin, cms/crates/opendash-server/src/builtin_blocks
- **Acceptance Criteria:** Hai thẻ độc lập, form có và không JS
- **Rollback:** Trở về mẫu cũ

1. Trong opendash-core định nghĩa metadata ngữ cảnh và quan hệ cha/con của block. Dùng BuilderDocument V1 và field set hiện hành. Đăng ký core/product-card (mẫu item duy nhất của product-list và related-products, hoặc gốc chi tiết) và các block con product-price, product-rating, product-stock, product-variants, product-quantity, product-add-to-cart, product-attributes. Tên, ảnh và badge dùng block có sẵn với entry hiện hành. Không lưu giá hoặc HTML giao dịch vào AST.
2. Trong engine/page/blocks_commerce và storage/commerce hydrate theo lô các sản phẩm công khai cùng locale. Dùng chung renderer cho thẻ mặc định và thẻ tùy chỉnh. Không có mẫu con thì giữ nguyên markup cũ. Giữ alias product-grid và buy-box. Giới hạn một cấp thẻ, không lồng truy vấn trong thẻ. Trường hợp thiếu context trả placeholder trong Builder, rỗng ở public. Khi chưa có S03, attributes hiển thị các option hiện hữu.
3. Khởi tạo mỗi instance bằng root DOM riêng và dữ liệu công khai theo variant ID. Gallery, SKU, giá, tồn và hành động trong cùng root cập nhật từ lựa chọn hợp lệ. Tổ hợp thiếu hoặc hết hàng khóa nút và thông báo aria-live. Không tự thay biến thể khách chọn. Giữ form gốc khi thiếu JS. Dùng API cart hiện hành để kiểm tra lại giá và tồn. Chế độ mua ngay chỉ khả dụng khi bảo toàn giỏ cũ, nếu thiếu hợp đồng thì ẩn lựa chọn và ghi hạn chế S04.
4. Bổ sung pattern hai cột và thẻ tùy chỉnh, nhãn vi/en, preview không mua thật, schema discovery REST/MCP cùng ví dụ skill. Kiểm tra cấu trúc khi lưu, giữ đọc được AST cũ. Tắt Commerce trả về hành vi cũ.

### Slice S03 — Catalog và lọc

- **Dependencies:** S01, tích hợp sau S02
- **File Ownership:** cms/migrations/0085_commerce_attributes.sql, storage/commerce, Admin, REST và MCP
- **Acceptance Criteria:** Lọc theo đúng SKU, CSV nguyên tử
- **Rollback:** Khôi phục backup trước nâng cấp và binary tương ứng

1. Migration 0085 thêm định nghĩa thuộc tính theo shop (mã bất biến duy nhất, nhãn theo locale, đơn vị, thứ tự, cờ lọc/mô tả/biến thể), giá trị theo thuộc tính (mã, nhãn, màu hoặc ảnh media), liên kết giá trị cấp sản phẩm và cấp biến thể. Khóa ngoại và unique theo chủ thể, chỉ mục hai chiều. Một giá trị mỗi trục mỗi biến thể, nhiều giá trị mô tả cấp sản phẩm. Giữ nguyên option1..3, không tự suy diễn mã từ tên. Thương hiệu và bộ sưu tập dùng taxonomy riêng của product. Không tự gán dữ liệu cũ.
2. Admin quản lý từ điển và ánh xạ theo SKU, CSV có cột tùy chọn theo mã, dry-run báo dòng trùng hoặc thiếu liên kết. Dùng chung validation và transaction ở storage với REST v1, MCP. Đọc công khai chỉ trả thuộc tính đã bật của hàng đã xuất bản. Ghi yêu cầu content:write và quyền sửa sản phẩm, kiểm tra version, từ chối xóa giá trị đang dùng. Theo hợp đồng writer và media pin hiện hành. Duy trì CSV cũ.
3. Mở rộng ProductCatalogQuery với attr.<code>=value1,value2, brand và collection theo slug. Tối đa 10 nhóm, 20 giá trị mỗi nhóm, mã ASCII thường 1–64 ký tự gồm chữ, số, gạch ngang. Trả 400 khi sai cú pháp, mã hợp lệ không tồn tại cho tập rỗng. Giữ query cũ khi không có tham số mới. OR trong nhóm, AND giữa nhóm. Một EXISTS trên cùng variant cho thuộc tính biến thể, giá và tồn theo quy tắc sẵn có. Tính count DISTINCT sản phẩm theo từng lựa chọn sau khi bỏ riêng điều kiện nhóm đó. Dùng bind và whitelist sort, phân trang sau lọc với ID phân định khi bằng điểm.
4. Cung cấp core/product-filters, product-sort, product-active-filters dùng chung URL và danh sách đích. GET hoạt động khi thiếu JS, giữ locale, query và sort, về trang 1 khi đổi lọc, Back phục hồi. Thêm lọc sao, dùng lại tìm kiếm gợi ý giới hạn 8 sản phẩm công khai cùng locale, không trả bản nháp. Hỗ trợ drawer mobile và bàn phím. Cập nhật schema, docs, skill, fixture và ví dụ từ xa.

### Verification Plan

- S01 ghi từng case PASS/FAIL/NOT RUN, SHA, binary, số lượt và môi trường. Không dùng kết quả cũ để xác nhận bản mới.
- S02 thử hai bố cục, hai thẻ cùng SKU độc lập, hai danh sách, thay biến thể, tồn thay đổi trước gửi, không JS, preview, lưu/mở lại, token thiếu quyền, tắt/bật Commerce và theme cũ. So truy vấn 4 và 24 thẻ để phát hiện N+1.
- S03 thử nâng cấp từ 0084, kiểm tra ngân sách schema, backup/restore, CSV cũ và nhập lại hai lần, ghi xung đột, lọc đỏ/XL bằng 0, đếm không trùng, đổi nhãn không đổi URL, xóa chip, Back, kết quả rỗng. So truy vấn và thời gian trên 1000 sản phẩm có biến thể với baseline chưa lọc.
- Mỗi tính năng có test Rust, kiểm tra Admin, MCP/REST parity và Chrome 1440/768/390/320. Chạy các tầng theo AGENTS. Không tích hợp khi sai giá, tồn, quyền hoặc mất dữ liệu. S02 quay về template cũ sau khi gỡ block mới. S03 sao lưu trước nâng cấp, phục hồi bản sao phù hợp phiên bản nếu cần rollback.

## Quyết định sau Goldfish vòng 1



### 1. Phương án thay thế

Buy box cố định ít node, ít kiểm tra và giữ giao diện hiện có nhưng không đặt giá bên trên gallery và nút mua bên dưới mô tả được. Giữ buy box cho theme cũ và cho phép bố trí block con ở theme mới. Lưu thuộc tính dưới JSON trong từng sản phẩm tiết kiệm migration nhưng khó ràng buộc tên, đếm và lập chỉ mục. Chọn bảng quan hệ, chấp nhận thêm join và chi phí cập nhật liên kết khi sửa biến thể. Không nhân đôi SKU, tồn hay giá.

### 2. Ngữ nghĩa bộ lọc

Khi có lọc thuộc tính, lấy giá bán hiện hành của cùng một dòng commerce_variants, bao gồm dòng mặc định của hàng đơn. Giá min/max bao gồm biên. Có hàng khi không theo dõi tồn hoặc stock_qty dương, checkout vẫn kiểm tra giữ chỗ. Khi yêu cầu hết hàng thì không có dòng thỏa các tiêu chí còn lại đang có hàng và phải có ít nhất một dòng khớp. Không kết hợp giá rẻ của màu xanh với tồn của màu đỏ. Thử đỏ/S hết, xanh/XL còn, lọc đỏ và còn phải trả rỗng. Không thay nghĩa truy vấn cũ không truyền thuộc tính.

### 3. Ngân sách truy vấn

Tối đa 10 nhóm hiển thị mỗi yêu cầu, mỗi nhóm 50 giá trị đầu theo thứ tự và mã, tải tiếp bằng cursor riêng, giữ chip đã chọn. Một truy vấn gộp cho mỗi nhóm, không theo từng giá trị. Đo bằng bộ đếm câu lệnh ở test storage trong phạm vi request, cô lập app khác. Với 4 và 24 thẻ số truy vấn hydrate không tăng, phần facet tăng tối đa 10 truy vấn. Trên cùng máy, cùng profile và 1000 hàng, bỏ 5 lượt làm nóng, đo p95 của 30 lần. Với ba nhóm lọc mục tiêu p95 không vượt 2 lần shop chưa lọc. Trang không dùng thành phần mới không tải JS mới. Tách số đo Chrome khỏi thời gian SQL.

### 4. Cache

Không cache chung HTML có context sản phẩm động, giỏ, giá hay tồn mới, đặt private, no-store và bỏ qua cache trước khi đọc. Các route cũ giữ chính sách hiện có. Tách locale trong mọi khóa dữ liệu, loại bỏ dữ liệu cũ khi đổi theme hoặc bật/tắt Commerce. Làm nóng trước khi đổi giá, tồn, locale và tắt Commerce, kiểm tra cả khách mới và khách đã có cookie.

### 5. Kiểm chứng S01

Chạy từ gốc repo với Python có Playwright và Chromium. Dùng đường dẫn tuyệt đối tới binary debug main qua biến OPENDASH_MAIN_BINARY. Fixture sinh trong bộ nhớ, site tạm tự dọn, không đọc site demo.

```sh
python3 cms/scripts/commerce_core_e2e.py --binary "$OPENDASH_MAIN_BINARY"
python3 cms/scripts/commerce_theme_baseline.py --binary "$OPENDASH_MAIN_BINARY"
```

Ghi vào docs/verification/2026-12-12-commerce-theme-baseline.md. Đo responseStart trên Chromium cùng browser context, bỏ lượt đầu, lấy trung vị 5 lượt tiếp theo. Tổng encodedBodySize của resource script ngoài ở lượt cuối. SQL không đo được nếu binary phát hành không có instrumentation, ghi NOT RUN và bổ sung bộ đếm test tại S02 trước khi đổi hydrate.

### 6. Context và AST S02

Metadata discovery đề xuất trên descriptor gồm provides_context, requires_context (mảng chuỗi, mặc định rỗng) và allowed_parents (mảng ID hoặc vắng). Thẻ cung cấp product, các block con tiêu thụ product. Với buy box và gallery cũ, source_mode specific/current vẫn hợp lệ khi không có thẻ. Ví dụ trong template chi tiết dùng schema_version 1.

```json
{"schema_version":1,"blocks":[{"id":"detail","block_id":"core/product-card","props":{"source_mode":"current"},"children":[{"id":"photos","block_id":"core/product-gallery","props":{}},{"id":"options","block_id":"core/product-variants","props":{}},{"id":"price","block_id":"core/product-price","props":{}},{"id":"quantity","block_id":"core/product-quantity","props":{}},{"id":"buy","block_id":"core/product-add-to-cart","props":{}}]}]}
```

Trong danh sách, mỗi lượt lặp tạo root và form ID riêng từ đường dẫn node và mã sản phẩm. Gallery nghe thay đổi trong root gần nhất. Layout được xen giữa, không cho lồng thẻ. Tối đa một bộ lựa chọn và số lượng trong mỗi root. Thanh mua mobile dùng chung form qua thuộc tính form, không nhân đôi state. Trả lỗi kèm đường dẫn node khi thiếu scope hoặc trùng điều khiển. Không JS dùng select variant_id chỉ gồm tổ hợp bán được, số lượng và POST form cùng origin qua adapter dùng chung service giỏ với JSON, kiểm tra CSRF theo chuẩn public, chuyển 303 sang giỏ khi thành công. Không tự thêm SKU đầu tiên nếu thiếu lựa chọn. Kiểm tra đổi theme giữ nguyên SKU, số lượng và giá được tính lại.

### 7. DDL dự kiến cho 0085

Đặt các bảng sau trong cms/migrations/0085_commerce_attributes.sql. Định nghĩa và giá trị có mã cố định. Lưu nhãn theo locale dưới dạng object JSON. Mã và bản dịch được kiểm tra trước khi ghi. Mỗi hàng thuộc tính có một kiểu áp dụng, cờ hiển thị độc lập. Mỗi giá trị mô tả được gắn tối đa một lần cho cùng sản phẩm.

```sql
CREATE TABLE commerce_attributes (
 id INTEGER PRIMARY KEY, code TEXT NOT NULL UNIQUE, labels TEXT NOT NULL CHECK(json_valid(labels)),
 unit TEXT, position INTEGER NOT NULL DEFAULT 0, filterable INTEGER NOT NULL CHECK(filterable IN (0,1)),
 kind TEXT NOT NULL CHECK(kind IN ('product','variant')), version INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE commerce_attribute_values (
 id INTEGER PRIMARY KEY, attr_id INTEGER NOT NULL REFERENCES commerce_attributes(id),
 code TEXT NOT NULL, labels TEXT NOT NULL CHECK(json_valid(labels)), position INTEGER NOT NULL DEFAULT 0,
 color TEXT, image_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL,
 UNIQUE(attr_id,code), UNIQUE(attr_id,id)
);
CREATE TABLE commerce_product_attributes (
 entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
 attr_id INTEGER NOT NULL, value_id INTEGER NOT NULL,
 FOREIGN KEY(attr_id,value_id) REFERENCES commerce_attribute_values(attr_id,id),
 PRIMARY KEY(entry_id,attr_id,value_id)
);
CREATE TABLE commerce_attribute_axes (
 entry_id INTEGER NOT NULL REFERENCES content_entries(id) ON DELETE CASCADE,
 axis INTEGER NOT NULL CHECK(axis BETWEEN 1 AND 3), attr_id INTEGER NOT NULL REFERENCES commerce_attributes(id),
 PRIMARY KEY(entry_id,axis), UNIQUE(entry_id,attr_id)
);
CREATE TABLE commerce_variant_attributes (
 variant_id INTEGER NOT NULL REFERENCES commerce_variants(id) ON DELETE CASCADE,
 attr_id INTEGER NOT NULL, value_id INTEGER NOT NULL,
 FOREIGN KEY(attr_id,value_id) REFERENCES commerce_attribute_values(attr_id,id),
 PRIMARY KEY(variant_id,attr_id)
);
CREATE INDEX idx_cpa_value ON commerce_product_attributes(attr_id,value_id,entry_id);
CREATE INDEX idx_cva_value ON commerce_variant_attributes(attr_id,value_id,variant_id);
```

Trong storage/commerce/products.rs, upsert_product_commerce_in_tx lưu ánh xạ theo entry_id và axis 1–3 tương ứng option1..3, position 0–2. Không dựa vào ID của commerce_product_options vì các dòng này được tạo lại khi lưu. Đối chiếu loại, trục và chủ sở hữu variant trong cùng transaction. ID biến thể giữ nguyên thì giữ liên kết. Xóa biến thể xóa liên kết phụ. Khi thay ID hoặc đổi trục đã gắn yêu cầu ánh xạ mới rõ ràng, nếu thiếu rollback. Tạo taxonomy product_brand và product_collection khi provision lần đầu, từ chối xung đột kiểu, ẩn khi tắt, bật lại dùng đúng ID. Kiểm thử hai lần lưu và tắt/bật. Thêm writer inventory, backup, purge, media pins và test ngân sách schema.

### 8. REST, MCP và CSV S03

- GET /api/v1/commerce/attributes tương ứng commerce_list_attributes với content:read. PUT /api/v1/commerce/attributes/{code} tương ứng commerce_upsert_attribute với content:write và quyền quản lý danh mục. Ví dụ tạo mới `{"code":"color","labels":{"vi":"Màu"},"kind":"variant","filterable":true,"values":[{"code":"red","labels":{"vi":"Đỏ"}}],"expected_version":0}`. Cập nhật yêu cầu version hiện hành. Một thay đổi giá trị tăng version cha. Không xóa ngầm khi thiếu trường.
- Mở rộng commerce_upsert_product và hợp đồng sản phẩm v1. Ví dụ phần thêm `{"attributes":{"material":["cotton"]},"axes":{"1":"color"},"variant_attributes":{"SKU-1":{"color":"red"}}}`. Giữ expected_commerce_version và kiểm tra content:publish khi xuất bản. Không gửi trường mới thì giữ nguyên, gửi rỗng là yêu cầu xóa có kiểm tra tham chiếu. MCP dùng cùng handler và quyền cộng mcp:access.
- CSV bổ sung attr.material, axis.1, variant.color, expected_commerce_version. Mã mô tả phân cách bằng |. Khóa cập nhật là SKU thuộc đúng sản phẩm, từ chối SKU thiếu hoặc lặp trong chế độ ánh xạ. Validate toàn lô trước khi ghi, kiểm lại version trong transaction. 400 dữ liệu sai kèm dòng, 403 thiếu quyền, 409 xung đột SKU/tham chiếu, 412 version cũ. Bất kỳ lỗi nào rollback cả lô. Import hai lần với version mới nhất một sản phẩm hai SKU và một chất liệu cho đúng một liên kết sản phẩm và hai liên kết biến thể. Lỗi dòng cuối không làm đổi dòng đầu.
