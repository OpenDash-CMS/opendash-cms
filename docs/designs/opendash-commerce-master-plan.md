# OpenDash Commerce Master Plan

**Status:** Implemented · 2026-12-12 · Codex / Elephant

**Baseline:** v0.4.0 · `a7b19b2a` · [Kiểm chứng bản phát hành](../verification/2026-12-12-v0-4-0-release-verified.md)

**Phạm vi:** Lộ trình sản phẩm cho nhiều tính năng. Chưa phê duyệt schema, migration, API mới hoặc thay đổi hành vi giao dịch.

## 1. Mục tiêu và quyết định sản phẩm

Một cửa hàng vừa hoặc nhỏ cài OpenDash, bật Commerce, chọn theme, nhập hàng và nhận đơn COD hoặc chuyển khoản. Người dựng theme dùng thư viện block có sẵn trong CMS để thay đổi bố cục từ trang chủ đến xác nhận đơn. Chủ shop có thể đổi theme mà vẫn giữ sản phẩm, đơn, tồn kho, tài khoản và chính sách bán hàng.

**Mốc đầu tiên** là hai bố cục khác nhau chạy trên cùng bộ dữ liệu, dùng toàn bộ block mua hàng từ Core, không cài plugin, không viết JavaScript nghiệp vụ trong theme. Một bố cục dựng bằng Builder, một bố cục dựng từ xa bằng API/MCP. Cả hai phải hoàn thành đơn thử và hiển thị đúng trong Admin.

**Giả định để ưu tiên** là shop một kho, một đồng tiền mỗi cửa hàng, ưu tiên di động và tiếng Việt, bán hàng vật lý hoặc hàng số. Duy trì tương thích đa ngôn ngữ. Chưa đặt mục tiêu thay thế ERP, POS hay hệ thống đa kho.

| Thành phần | Trách nhiệm |
| --- | --- |
| CMS Core | Cung cấp tất cả block trong lộ trình, field set, dữ liệu, tương tác, giao diện mặc định, kiểm tra quyền và quy tắc giao dịch. Cài mới có thể dùng ngay khi bật Commerce. |
| Theme | Chọn template, pattern, bố cục, token, kiểu hiển thị và nội dung. Không tự tính tiền, giữ tồn, gọi cổng thanh toán hoặc lưu dữ liệu khách. |
| Plugin | Kết nối dịch vụ ngoài qua hợp đồng có phiên bản. Nhà cung cấp mới xuất hiện trong block chuẩn của Core. Theme không phụ thuộc ID plugin. |
| Admin | Cấu hình, nhập liệu, xử lý ngoại lệ và đối chiếu giao dịch. Người bán không cần sửa template khi đổi giá hoặc hãng giao hàng. |
| REST, MCP và skill | Khám phá khả năng site, lắp ráp theme, nạp dữ liệu được phép, kiểm tra và báo thiếu sót. Dùng chung quy tắc nghiệp vụ với Admin. |

**Thước đo hoàn thành P0** gồm 100% dòng P0 ở mục 3 có thể dựng bằng Builder và từ xa, 0 block mua hàng bắt buộc do theme hoặc plugin cung cấp, 0 sai lệch tiền/tồn trong bộ thử và 0 lỗi chặn mua ở bốn kích thước màn hình. Đây là mục tiêu nghiệm thu.

## 2. Điểm xuất phát đã đối chiếu

| Bằng chứng | Đã có | Khoảng trống cần xử lý |
| --- | --- | --- |
| [Block gốc](../../cms/crates/opendash-server/src/builtin_blocks/) và [Storefront UI](commerce-core-storefront-ui.md) | 9 block Commerce chuyên biệt. `product-grid` là alias cũ. Có các block bố cục, tab, popup, countdown và nội dung dùng chung. | Cần cho phép thay đổi cấu trúc thẻ sản phẩm và tách các phần của buy box. |
| [Truy vấn catalog](../../cms/crates/opendash-engine/src/storage/commerce/storefront_filters.rs) | Danh mục, tag, từ khóa, giá, tồn, giảm giá, sắp xếp, phân trang, danh sách chỉ định. | Bộ lọc thuộc tính kết hợp phải khớp đúng biến thể có thể mua. |
| [Commerce Core](opendash-commerce-core.md), [Phase 2](opendash-commerce-phase2.md), [Phase 3](opendash-commerce-phase3.md) | Sản phẩm đơn, biến thể, hàng số, CSV, giữ tồn, COD, VietQR, mã giảm giá, thuế cơ bản, vận chuyển, tài khoản, đánh giá, hoàn tiền, sổ kho và báo cáo. | Giữ các luồng đang chạy. Phân biệt ghi nhận hoàn tiền với giao dịch hoàn tiền từ nhà cung cấp. |
| [Storefront](../../cms/crates/opendash-server/src/routes/commerce/public_storefront.rs) và [Admin/Public](../../cms/crates/opendash-server/src/routes/commerce/mod.rs) | Đã có trang và API giỏ hàng, checkout, tra đơn, tài khoản. | Có route chưa đồng nghĩa có block độc lập. Cần template thay thế được, có đường lui về giao diện mặc định. |
| [REST v1](../../cms/crates/opendash-server/src/routes/api_v1/commerce.rs), [MCP](../../cms/crates/opendash-server/src/mcp/tools.rs), [Discovery](ai-theme-remote-discovery.md) | Có công cụ tổng quan, ghi sản phẩm, liệt kê đơn, chỉnh tồn, kiểm duyệt đánh giá. Có cơ chế khám phá schema của CMS. | Thiếu quy trình thống nhất để kiểm tra khả năng Commerce, cấu hình cửa hàng thử và kiểm tra theme từ xa. |
| [VietQR webhook mẫu](../../cms/examples/plugins/vietqr-webhook-plugin/README.md) | Có ví dụ tích hợp và kiểm thử. | Chưa dùng ví dụ làm bằng chứng đã đối soát tiền thật. |

## 3. Danh mục block và template đích

Mọi ID dưới đây có tiền tố `core/`. Cột đầu ghi block đang có, cột giữa là đề xuất. ID mới chốt trong đặc tả từng tính năng sau khi đối chiếu registry. Mỗi thành phần cần kéo thả độc lập sẽ có block. Biến thể trình bày dùng trường cấu hình. Tổ hợp thường gặp đóng gói thành pattern của Core.

| Trang và phần dùng lại | Block mới hoặc phần mở rộng | Điều kiện nghiệm thu |
| --- | --- | --- |
| P0 · Header, Home — `product-search`, `product-categories`, `cart-badge`, `mini-cart` | Mở rộng tìm kiếm gợi ý, trạng thái giỏ rỗng và xem nhanh giỏ. | Thêm hàng ở bất kỳ vùng nào cập nhật đúng số lượng và tổng tiền. Có thể đóng bằng bàn phím. |
| P0 · Danh mục, tìm kiếm — `product-list`, `related-products` | `product-filters`, `product-sort`, `product-active-filters`. Mở rộng danh sách để dùng phân trang và thẻ tùy chỉnh. | Lọc desktop và ngăn kéo mobile dùng cùng truy vấn. URL chia sẻ được, nút Back và xóa lọc hoạt động. |
| P0 · Thẻ sản phẩm — dùng lại `entry-title`, `entry-featured-image`, `badge` khi có ngữ cảnh | `product-card`, `product-price`, `product-rating`, `product-stock`. Dùng chung trong lưới, slider, liên quan. | Từng thẻ lấy đúng sản phẩm. Có giá biến thể, giá sale, trạng thái hết hàng và trường hợp thiếu ảnh. |
| P0 · Chi tiết — `product-gallery`, `product-buy-box`, `product-reviews` | `product-variants`, `product-quantity`, `product-add-to-cart`, `product-attributes`. Hành động mua ngay dùng chế độ của nút mua. | Chọn biến thể cập nhật ảnh, SKU, giá, tồn và nút mua. Buy box cũ vẫn dùng được. Mua ngay bảo toàn giỏ cũ. |
| P0 · Giỏ hàng — dùng lại bố cục Core | `cart-items`, `cart-coupon`, `cart-summary`. | Đổi số lượng, bỏ hàng, áp mã đúng/sai, hàng hết giữa phiên và giỏ rỗng đều có cách xử lý. |
| P0 · Checkout — dựa trên luồng đặt hàng hiện hành | `checkout-form` chứa `checkout-contact`, `checkout-address`, `shipping-methods`, `payment-methods`, `checkout-summary`, `checkout-submit`. | Đổi thứ tự trong giới hạn hợp lệ, mua không đăng nhập, không yêu cầu giao hàng cho giỏ thuần số. Gửi lại không nhân đôi đơn. |
| P0 · Sau mua | `order-confirmation`, `order-tracking`. | COD hiển thị hướng dẫn phù hợp. VietQR cập nhật theo trạng thái xác minh. Tra cứu hợp lệ mới hiện thông tin đơn. |
| P0 · Tài khoản và hàng số | `customer-account`, `customer-orders`, `customer-addresses`, `customer-downloads`. Dùng lại luồng xác thực của CMS. | Khách chỉ xem đơn, địa chỉ và tài nguyên được cấp cho mình. Quyền tải hết hạn có thông báo rõ. |
| P1 · Khám phá | `product-brands`, `product-quick-view`, `recently-viewed-products`, `wishlist-button`, `wishlist`, `product-comparison`. | So sánh đúng đơn vị, sản phẩm ngừng bán được xử lý, dữ liệu từng khách tách biệt. |
| P1 · Khuyến mãi và mua thêm | `flash-sale`, `product-bundle`, `free-shipping-progress`, `cart-cross-sell`. Mở rộng danh sách cho gợi ý sản phẩm. | Chính sách trên máy chủ quyết định giá và thời hạn. Đồng hồ về 0 phải lấy lại ưu đãi. |
| P1 · Sau bán | `return-request`, mở rộng lịch sử đơn với mua lại và theo dõi đổi trả. | Tính lại giá và tồn khi mua lại. Trả đúng mặt hàng, đúng số lượng còn đủ điều kiện. |
| P2 · Chăm sóc khách | `product-qa`, `loyalty-points` khi có dữ liệu hỗ trợ. | Kiểm duyệt nội dung, ẩn thông tin cá nhân và không hiển thị điểm giả. |

**Pattern đi kèm Core** gồm trang chủ cửa hàng, danh mục có sidebar hoặc drawer, hai kiểu thẻ, chi tiết hai cột, thanh mua cố định trên di động, giỏ hàng, checkout một hoặc hai cột, xác nhận đơn và tài khoản. Dùng `tabs`, `spec-list`, `popup`, `social-share` và `countdown` cho thông số, bảng kích thước, chia sẻ và đếm ngược khi đáp ứng được. Không tạo ID riêng cho từng kiểu giao diện.

## 4. Quy tắc chung cho mọi block

1. **Ngữ cảnh sản phẩm.** Mỗi instance có sản phẩm, biến thể, số lượng và trạng thái khả dụng riêng. Gallery và nút mua cùng phạm vi cập nhật đồng bộ. Hai thẻ cùng SKU hoặc hai danh sách trên một trang không ghi đè lựa chọn của nhau. Giá và tồn khi đặt đơn luôn lấy lại từ máy chủ.
2. **Dữ liệu và bộ lọc.** Thuộc tính toàn shop có mã ổn định, nhãn dịch, giá trị, thứ tự, đơn vị và mẫu màu/ảnh nếu cần. Phân biệt thuộc tính mô tả, lọc và tạo biến thể. OR trong cùng thuộc tính, AND giữa thuộc tính. Nếu chỉ còn đỏ/S và xanh/XL thì tìm đỏ/XL không trả sản phẩm còn hàng. Đếm theo sản phẩm, loại trùng biến thể.
3. **Giỏ và checkout.** Máy chủ quyết định thuế, mã giảm, phí giao, tiền và giữ tồn. Dữ liệu cũ phải được báo trước khi khách xác nhận lại. Không lưu địa chỉ, token, đơn hoặc bí mật vào AST, cache chung, bản xuất theme hay ví dụ MCP. Không gửi giao dịch thật ở chế độ xem trước.
4. **Builder.** Dùng [Unified Field Schema](../contracts/UNIFIED_FIELD_SCHEMA.md), field set và token hiện có. Tách nhóm nội dung, nguồn dữ liệu, bố cục, kiểu dáng, hành vi và trạng thái rỗng. Field set mới chỉ khi có nhiều nơi dùng. Kiểm tra quan hệ cha/con, một nút gửi hợp lệ và đủ vùng bắt buộc khi xuất bản. Bản nháp thiếu block vẫn sửa được.
5. **Khả năng phục hồi.** Theme cũ dùng template hiện tại khi thiếu template mới. Khi tắt Commerce, giữ dữ liệu và cấu hình, không lộ giá hoặc giỏ đã cache. Khi thiếu plugin, chỉ hiện lựa chọn hợp lệ. Nếu hết phương thức thanh toán, chặn gửi và hướng dẫn chủ shop cấu hình.
6. **Chất lượng.** Render nội dung chính trên server, tải tương tác cần dùng, tránh truy vấn riêng cho từng thẻ. Một nguồn JSON-LD cho mỗi sản phẩm chính, có giá, tồn và biến thể phù hợp. Kiểm tra bàn phím, focus, nhãn lỗi, trình đọc màn hình, ảnh thiếu và chuỗi tiếng Việt dài.

## 5. API, MCP và skill dựng theme

Mỗi tính năng đi kèm schema, ví dụ, quyền truy cập, lỗi có hướng xử lý và kiểm thử từ xa ngay trong đợt triển khai của nó. Phân biệt REST quản trị từ xa với API phiên mua hàng của khách. Không yêu cầu AI dùng cookie Admin hay đọc SQLite.

| Bước | Năng lực cần cung cấp | Giới hạn |
| --- | --- | --- |
| Khám phá | Đọc phiên bản, trạng thái Commerce, locale, tiền tệ, loại sản phẩm, phương thức khả dụng, block, field set, context, template và quyền hiện hành. | Chỉ đọc. Phân biệt tính năng thiếu, bị tắt và thiếu quyền. Không trả secret. |
| Chuẩn bị | Tạo/cập nhật dữ liệu mẫu qua Blueprint hoặc API. Ánh xạ khóa logic sang ID site, gồm taxonomy, thuộc tính, SKU, media, giá, tồn và chương trình mẫu. | Xem trước thay đổi, chạy lại không sinh bản sao. Không xóa hàng thật hoặc đặt lại tồn hiện có khi cập nhật giao diện. |
| Lắp ráp | Đọc schema trực tiếp, tạo template và pattern, lưu nháp, xem trước, đọc lại AST, kiểm tra liên kết và trường bắt buộc. | Không ghi đè sửa đổi đồng thời. Tách quyền lưu nháp và xuất bản theo hợp đồng CMS. |
| Vận hành | Bổ sung API quản trị cho cấu hình công khai của shop, vùng giao, ưu đãi và xử lý đơn theo từng tính năng. | Quyền dựng theme không bao gồm đọc khách, đánh dấu đã thu tiền, hoàn tiền, chỉnh tồn hay bật nhà cung cấp. |
| Kiểm tra | Kiểm tra thiếu template, nguồn dữ liệu, capability, phương thức giao và thanh toán. Chạy hành trình mua thử trên site thử được chỉ định. | Mặc định chỉ đọc. Chỉ tạo đơn thử khi site và quyền cho phép. Không gửi mail, webhook hay lệnh thu tiền ra dịch vụ thật khi thử. |
| Bàn giao | Xuất theme sạch và manifest phụ thuộc. Tách gói dữ liệu mẫu tùy chọn. Kiểm tra cài trên site sạch. | Không đưa ID cứng theo site, dữ liệu giao dịch, nguồn tham khảo nội bộ hoặc thông tin đăng nhập vào gói. |

Cập nhật [skill dựng theme](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-authoring/SKILL.md) và [skill QA](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-qa/SKILL.md) bằng ví dụ cửa hàng giả lập. Agent phải tự phát hiện khả năng của site đang kết nối, báo rõ điều bị chặn và dùng phương án tương thích khi có. Tên tool và endpoint mới được quyết định trong đặc tả kỹ thuật sau khi rà hợp đồng đang có.

## Detailed Implementation Plan

Các slice dưới đây là mốc lập kế hoạch. Mỗi tính năng có đặc tả EGM riêng trước khi triển khai. Chốt schema, số migration, kế hoạch tương thích và quyền ở đặc tả sở hữu thay đổi. Không đặt trước migration cho toàn bộ lộ trình.

| Slice | Ưu tiên | Phụ thuộc | Kết quả cần bàn giao |
| --- | --- | --- | --- |
| S01 | P0 | v0.4.0 | Kiểm kê tự động, dữ liệu thử, mẫu tham chiếu và báo cáo khả năng site |
| S02 | P0 | S01 | Product Context, thẻ và chi tiết sản phẩm có thể lắp ghép |
| S03 | P0 | S01 | Thuộc tính, thương hiệu, bộ sưu tập, truy vấn và lọc nhiều điều kiện |
| [S04](commerce-context.md) | P0 | S02 | Giỏ, checkout, xác nhận và tra đơn bằng block chuẩn |
| [S05](commerce-context.md) | P0 | S04 | Tài khoản, địa chỉ, tải hàng số và kiểm chứng toàn bộ P0 từ xa |
| S06 | P1 | S03, S04 | Vận hành shop Việt Nam, giao hàng, thanh toán, đổi trả |
| S07 | P1 | S03, S04 | Quy tắc ưu đãi, combo và block khuyến mãi |
| S08 | P1 | S05, S07 | Khám phá sản phẩm, giữ chân khách, SEO và đo lường |
| S09 | P2 | Nhu cầu đã xác nhận | Thành viên, bán sỉ và tích hợp nâng cao |

### Slice S01 — Đo khả năng hiện tại trước khi mở rộng

- Tạo bộ dữ liệu giả gồm hàng đơn, biến thể thiếu tổ hợp, hàng hết, hàng giảm giá, hàng số, sản phẩm thiếu ảnh và danh mục rỗng. Bổ sung nhóm đủ dài để kiểm tra phân trang.
- Dựng trang chủ, danh mục và chi tiết bằng 9 block sẵn có. Dùng trang mặc định để hoàn thành một đơn COD. Ghi lại từng chỗ phải sửa bằng code riêng và thời gian tải ban đầu.
- Xuất ma trận cho từng block gồm ID, context, trường, preview, render, API/MCP, skill, ca thử, trạng thái và liên kết bằng chứng. Kiểm tra ID từ registry để phát hiện chênh lệch giữa tài liệu và bản cài.
- **Đạt khi** một agent chỉ dùng giao diện từ xa báo đúng những phần có thể dựng, những phần thiếu và quyền cần thiết, không sửa cấu hình shop.

### Slice S02 — Thẻ sản phẩm và trang chi tiết

- Ưu tiên tái sử dụng dữ liệu từ buy box, gallery và truy vấn hiện tại. Tách lựa chọn biến thể khỏi trình bày. Cung cấp pattern mặc định và ví dụ tùy chỉnh bằng Builder.
- **Đạt khi** hai bố cục dùng cùng SKU hoạt động ở danh sách, trang chi tiết và thanh mua di động. Đổi biến thể cập nhật đúng giá, ảnh, tồn. Đổi theme không làm mất lựa chọn trong giỏ.

### Slice S03 — Catalog có cấu trúc

- Kiểm tra khả năng dùng taxonomy cho thương hiệu và bộ sưu tập trước khi thêm bảng. Cho phép quản lý thuộc tính qua Admin, CSV và API. Ánh xạ dữ liệu cũ phải có bản xem trước và xử lý trùng mã.
- Hỗ trợ mẫu màu/ảnh, sắp xếp, bộ lọc theo biến thể, giá, tồn, thương hiệu, đánh giá và gợi ý tìm kiếm. Đo truy vấn có phân trang trên bộ dữ liệu lớn hơn bộ demo.
- **Đạt khi** lọc đúng trường hợp đỏ/XL ở mục 4, sửa tên không làm hỏng liên kết, nhập lại CSV không nhân đôi SKU và chuyển trang không mất bộ lọc.

### Slice S04 — Đặt hàng hoàn toàn bằng block Core

- Dùng chung dịch vụ giỏ và đặt hàng hiện hành. Có template mặc định và kiểm tra cấu trúc checkout trước xuất bản. Giữ luồng COD, chuyển khoản và tải hàng số không cần plugin.
- **Đạt khi** cả hai bố cục hoàn thành đơn khách vãng lai, xử lý mã sai, thay đổi phí, hết hàng và bấm gửi hai lần. Chỉ tạo một đơn hợp lệ, số tiền và biến động tồn khớp Admin.

### Slice S05 — Hoàn tất P0 và bàn giao theme

- Bổ sung template tài khoản, đơn, địa chỉ, tải hàng số, trạng thái khách chưa đăng nhập. Kiểm tra quyền giữa hai khách và dữ liệu sau khi chuyển theme.
- Chạy lại toàn bộ hành trình bằng skill từ xa, không truy cập repo hoặc shell của máy chủ đích. Xuất gói cài lại, kiểm tra khi Commerce tắt rồi bật lại.
- **Đạt khi** vượt toàn bộ bảng P0 và kế hoạch kiểm chứng dưới đây. Cho phép bắt đầu sản xuất nhiều theme sau khi ghi nhận bằng chứng.

### Slice S06 — Vận hành shop nhỏ tại Việt Nam

- Core ưu tiên đơn nháp, tạo đơn thay khách, sửa đơn trước giao có tính lại tiền và tồn, địa chỉ có cấu trúc, phí theo khu vực, in phiếu, theo dõi giao, yêu cầu đổi trả từng dòng và đối soát COD. Bảo toàn địa chỉ lịch sử khi cập nhật danh mục hành chính.
- Tách hợp đồng nhà vận chuyển khỏi plugin cụ thể. Ưu tiên một hãng vận chuyển và một nhà cung cấp đối soát QR. Thử bằng môi trường mô phỏng trước khi thử dịch vụ thật có phê duyệt. Giao từng phần triển khai sau khi theo dõi được từng dòng hàng.
- **Đạt khi** tạo đơn từ điện thoại, báo phí, giao, nhận callback trùng hoặc sai thứ tự, trả một phần và đối chiếu sổ kho, khoản thu và khoản hoàn. Phân biệt yêu cầu hoàn, đang xử lý, thành công và thất bại.

### Slice S07 — Khuyến mãi có thể vận hành từ Admin

- Mở rộng ba loại coupon hiện có. Bổ sung phạm vi sản phẩm/danh mục, giới hạn theo khách, lịch, ưu đãi tự động, mua X tặng Y, mua nhiều, combo và flash sale. Chốt quy tắc cộng dồn, làm tròn, múi giờ và phân bổ khi trả hàng.
- **Đạt khi** cùng chính sách cho thẻ, giỏ và checkout. Tranh lượt cuối không vượt hạn mức, hết giờ giữa phiên phải xác nhận lại giá. Không cho đánh dấu bán hết giả.

### Slice S08 — Chuyển đổi và mua lại

- Bổ sung các block khám phá P1, mua lại, nhắc checkout bỏ dở theo lựa chọn liên hệ và dừng sau khi đặt thành công. Đo xem sản phẩm, thêm giỏ, bắt đầu checkout, mua và hoàn tiền. Báo cáo giá trị đơn trung bình, tỷ lệ chuyển đổi và hiệu quả coupon có định nghĩa mẫu số.
- Core phát sự kiện, plugin chuyển đến dịch vụ phân tích hoặc quảng cáo. Kiểm tra dữ liệu cấu trúc biến thể và đồng bộ feed qua tích hợp tùy chọn.
- **Đạt khi** tải lại trang cảm ơn không đếm trùng, khách từ chối theo dõi vẫn mua được và đơn đã hoàn tất không nhận nhắc mua.

### Slice S09 — Mở rộng theo nhu cầu

- Đánh giá điểm thành viên, hỏi đáp, phân nhóm khách, giá sỉ và tích hợp kế toán theo nhu cầu đã kiểm chứng. Mỗi tính năng có block Core tương ứng nếu cần giao diện khách hàng.
- Đa kho, POS, thuê bao, đồng bộ sàn và ERP cần quyết định sản phẩm riêng. Không đưa vào điều kiện phát hành theme P0.

### Verification Plan

| Phép thử | Điều kiện đạt | Bằng chứng |
| --- | --- | --- |
| Trình dựng và API/MCP | Thêm, di chuyển, lưu, mở lại, xuất và nhập. Không mất trường, không cho xuất bản checkout thiếu phần bắt buộc. | AST trước/sau và báo cáo schema đã loại dữ liệu riêng |
| Mua hàng | COD, QR, đơn thuần số, giỏ hỗn hợp, địa chỉ lưu và khách vãng lai. | Đối chiếu giá dòng, giảm, thuế, phí, tổng, tồn và quyền tải |
| Đồng thời và lỗi | Hai khách mua đơn vị cuối, gửi lại, giữ tồn hết hạn, mạng gián đoạn, mã hết hạn. | Một lần ghi cho một giao dịch, không âm tồn hoặc cấp quyền trùng |
| Phân quyền | Hai tài khoản, khách ẩn danh, token chỉ dựng theme, plugin bị tắt. | Không đọc chéo đơn hoặc file, không thay đổi quyền, tiền hoặc tồn ngoài phạm vi |
| Hiển thị | 1440×900, 768×1024, 390×844, 320×640 trên mỗi template. Thử chuột, bàn phím và cảm ứng. | Ảnh và nhật ký thao tác. Không tràn ngang, che nút, mất focus hoặc chặn mua |
| Hiệu năng | So cùng dữ liệu và máy với S01. Kiểm tra số truy vấn khi tăng số thẻ, kích thước JS và thời gian render. | Không truy vấn lặp theo từng thẻ. Chốt ngân sách từ S01 và giải trình mọi vượt mức |
| Tương thích | Theme cũ, hai theme mới, đổi qua lại, tắt/bật Commerce, backup/restore và cài gói trên site sạch. | Không mất dữ liệu, không phụ thuộc ID site nguồn, không kèm khách hoặc bí mật |

Chạy kiểm tra theo tầng của repo cho từng tính năng. Ghi SHA, case, kết quả, phần chưa chạy và liên kết bằng chứng. Tách kiểm thử trình duyệt, kiểm thử Rust và xác nhận nhà cung cấp thật. Chỉ ghi Verified khi có báo cáo tương ứng.

## 6. Cách dùng khi dựng theme thử

1. Bắt đầu ngay bằng block có sẵn trên một site thử nội bộ. Duyệt trang chủ trên desktop và mobile trước khi mở rộng trang còn lại.
2. Khi gặp hạn chế, ghi template, block, thao tác tối thiểu, mong đợi, thực tế và tác động. Nếu chỉ là kiểu dáng, xử lý trong theme. Nếu cần logic bán hàng dùng lại, tạo ca tái hiện bằng dữ liệu giả và chuyển về đặc tả Core. Nếu liên quan nhà cung cấp, kiểm tra hợp đồng plugin.
3. Ưu tiên lỗi làm sai tiền, tồn, quyền hoặc chặn mua. Sau đó xử lý điểm buộc theme phải viết lại nghiệp vụ. Mỗi sửa đổi quay lại đúng ca tái hiện trên bản CMS đã tích hợp.
4. Giữ nguồn tham khảo, thứ tự triển khai, ảnh đối chiếu và dữ liệu thử ở môi trường riêng. Tài liệu CMS và gói công khai chỉ dùng ví dụ tổng hợp. Tách quyết định duyệt giao diện, phát hành theme và triển khai site.

**Quyết định đầu tiên cần chốt** là triển khai S01 và dùng kết quả đó để xác định phạm vi chi tiết của S02. Có thể xử lý S03 độc lập sau S01. Các yêu cầu P1 chỉ được đẩy lên P0 khi có ca thử cho thấy shop không thể hoàn tất hành trình mua cơ bản.
