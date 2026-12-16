# OpenDash Field Controls UI/UX Master Plan

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** 2026-12-15 — Owner duyệt A, B, D, E, F và triển khai FC01–FC04 cùng phần Choose entry của FC07. Owner tiếp tục yêu cầu FC05–FC06, sửa focus của Choose entry, chỉnh nút mở Editor và chuyển thông báo bỏ autosave thành toast. Sau nghiệm thu #788, Owner yêu cầu sửa lỗi 500 khi bỏ bản tự lưu và triển khai phần còn lại của FC07 cùng FC08. Sau nghiệm thu #789, Owner yêu cầu hiện lỗi 500 bị ẩn trong Studio và tiếp tục FC09. Trong lúc review #790, Owner yêu cầu dùng icon cho bốn thao tác Repeater, chỉ mở danh sách taxonomy khi chọn ô và xếp Gallery ba cột có kéo thả. Sau nghiệm thu #790, Owner yêu cầu triển khai FC10 và FC11.
**Goldfish Review:** Một vòng design_critic và implementation_readiness tại 161668b5. Gộp 10 nhận xét thành 6 quyết định. Giữ HTML thay cho C theo yêu cầu Owner sau review.

**Date:** 2026-12-15

**Author:** Codex

**Baseline:** `26efa5a4` · React Admin · 0 migration · 0 dependency mới

**Phạm vi:** FC01–FC11. Một bộ điều khiển cho năm ngữ cảnh FieldSpec. Không gắn kế hoạch với lịch phát hành.

## Overview

Người biên tập cần thấy mình đang sửa gì, thay đổi áp dụng ở đâu và cách quay lại giá trị cũ. Khi thu hẹp cửa sổ, đổi thiết bị hoặc mở trường lồng nhau, các thao tác quan trọng vẫn phải hiện và dùng được bằng bàn phím.

**Ưu tiên triển khai FC01–FC04 trước.** Sửa Gallery bị cắt nút, giữ đúng vị trí khi đổi thiết bị, tách các nút Spacing và làm rõ phạm vi đặt lại. Dùng cùng mẫu này để duyệt chiều cao, khoảng cách, lỗi và bàn phím trước khi thay các nhóm còn lại.

### Quyết định về Studio sau vòng rà soát ngày 15/12

| Thành phần | Hành vi cần đạt |
| --- | --- |
| Richtext | Hiển thị và cho sửa mã HTML trực tiếp theo quyền. Giữ nút mở trình soạn thảo hiện có. Bỏ đề xuất thay ô mã bằng bản đọc trực quan. |
| Cấu hình block | Một luồng cuộn theo thứ tự khai báo. Đặt các trường chính ở đầu, dùng nhóm gập cho tùy chọn ít dùng. Bỏ thanh tab Content / Style. |
| Chọn entry | Khi đóng chỉ hiện tên mục hoặc số lượng đã chọn. Bấm **Choose entry** để mở dropdown tìm kiếm ngay dưới ô chọn. |
| Cây block | Hiện tên loại tiếng Anh và nhãn tùy chỉnh, ví dụ `Section - Home hero`. Thiếu nhãn thì chỉ hiện `Section`. |
| Chỉnh block | Ghim hàng quay lại và tên block ở đầu vùng cuộn ngay dưới tiêu đề tài liệu. Các trường cuộn bên dưới. |

Phần entry_ref của FC07 được ưu tiên ngay sau FC04, độc lập với FC06. FC08 chỉ kiểm tra hồi quy. Các quan sát bên dưới mô tả UI trước thay đổi.

Kế thừa [Unified Field Engine](unified-field-engine.md), [Field Controls trong Studio](studio-tree-and-field-controls-ux.md) và [phân tách kiểu hiển thị Admin/Studio](field-controls-and-models-ux.md). Ràng buộc theo [Style A](../contracts/ADMIN_UI_STYLE_A.md), [FieldSpec](../contracts/UNIFIED_FIELD_SCHEMA.md), [sản phẩm](../product/PRODUCT_REQUIREMENTS.md) và [nền tảng](../contracts/CORE_FOUNDATION.md). Các thay đổi hành vi UI dưới đây là đề xuất để duyệt.

## The Problem

Đã đối chiếu danh mục field của site qua MCP, schema thực tế, mã React và một bản nháp có dữ liệu. Đã mở 4 thẻ, 5 nhóm thu gọn, cả 32 trường dữ liệu cấp đầu và các trường con. 27 loại gồm 24 loại lưu giá trị và 3 loại tổ chức giao diện. 37 biến thể được phân biệt theo loại, chọn nhiều, nguồn lựa chọn và responsive. Đây là kiểm kê và thử luồng đại diện, chưa chứng minh mọi tổ hợp lưu, khôi phục hay mọi trình duyệt. Không đưa dữ liệu site thử vào kho CMS.

| Bằng chứng quan sát | Tác động và nguyên nhân cần xử lý |
| --- | --- |
| Chrome ở 1440, 1024 và 768 px đều cho Gallery rộng 307 px. Với ba ảnh, trên cả ba ô, mép phải nút xuống vượt vùng cắt 8 px, nút xóa vượt 38 px. | [GalleryControl](../../cms/admin/src/fields/controls/GalleryControl.tsx#L75) chia cột theo cửa sổ, chứa ba nút 28 px trong ô hẹp có `overflow-hidden`. Tăng chiều rộng màn hình không giải quyết được lỗi. |
| Đổi Desktop sang Mobile khi đang ở thẻ Bố cục đưa người dùng về thẻ đầu. Mở Accordion của thẻ khác cũng làm mất trạng thái nhóm trước. | [BuilderInspector](../../cms/admin/src/builder/BuilderInspector.tsx#L224) gắn viewport vào React key. [UnifiedFieldForm](../../cms/admin/src/fields/UnifiedFieldForm.tsx#L510) tạo lại bản đồ nhóm khi chỉ cho mở một mục. Đây là hai lỗi trạng thái khác nhau. |
| Tại 281 px, chấm responsive đè lên lựa chọn Spacing. Chấm 14×14 px, nút chế độ cao 16 px. | Nút đang kiêm báo trạng thái và đặt lại. [Reset trên Desktop](../../cms/admin/src/fields/UnifiedFieldForm.tsx#L239) có thể bỏ cả hai giá trị nhỏ hơn. Cần tách việc xem và xóa. Chưa thao tác xóa dữ liệu thật. |
| Escape từ Icon và trình soạn thảo mở rộng trả focus đúng. Với Gallery, focus về body. Với bộ chọn bài viết đang mở, Escape vẫn để danh sách mở trong lần thử. | Thống nhất hành vi của lớp được mở cuối cùng và điểm quay lại, giữ hành vi tốt hiện có. |
| Trong cùng phiên, chiều rộng hữu dụng lần lượt là 251 px trong Group, 281 px trong Accordion, 307 px trong Studio, 333 px ở ảnh đại diện, 433 px ở FAQ danh mục và 723 px ở nội dung sản phẩm. | Đo vùng chứa của từng field. Không dùng loại trang hoặc chiều rộng cửa sổ để suy ra không gian còn lại. |

Đã thử đổi tiêu đề tiếng Việt và quan sát Preview, đổi lựa chọn, dùng phím mũi tên chuyển thẻ, mở và đóng bộ chọn, di chuyển, nhân đôi và xóa dòng Repeater trong bộ nhớ. Đọc lại bản nháp không thay đổi. Các màn hình khác được kiểm tra theo mã và mẫu đại diện, chưa thử đầy đủ Options và Owner Settings trên trình duyệt.

## Goals

- Cùng một kiểu trường có cùng tên, cách nhập, xóa, trạng thái lỗi và bàn phím ở mọi nơi được phép sử dụng. Dùng bố cục gọn cho Studio và tiêu chuẩn cho Admin.
- Đọc được ngữ cảnh thiết bị, nguồn kế thừa, đơn vị, quyền sửa, trạng thái lưu và phạm vi đặt lại. Không mất dữ liệu khi điều khiển rời màn hình.
- Mọi thao tác chính dùng được ở chiều rộng 240 px. Kiểm tra cả chữ dài, zoom 200%, nhiều cấp lồng và danh sách rỗng.

## Non-Goals

Không thêm FieldType, schema, REST/MCP, SQL, ABI, thay đổi bộ lọc hay cách render website. Không đưa field thử vào sản phẩm. Không đổi rich text của toàn bộ trình soạn thảo bài viết, quy tắc sanitize, quy trình xuất bản hoặc tái thiết kế toàn bộ Admin Shell. Form viết tay ngoài FieldSpec được kiểm kê và dùng primitive chung khi phù hợp, không ép chuyển dữ liệu sang FieldSpec.

## Hệ quy chuẩn giao diện đề xuất

| Thành phần | Quy tắc có thể kiểm tra |
| --- | --- |
| Cấu trúc | Nhãn hiển thị → bắt buộc, đơn vị hoặc nguồn → phần nhập → hướng dẫn → lỗi. Nhãn liên kết với input, nhóm dùng legend hoặc aria-labelledby. Liên kết hướng dẫn và lỗi qua ID ổn định. Không dùng placeholder thay nhãn. |
| Mật độ | Bám Style A. Input chính 36 px ở Admin, 32 px ở Studio. Nhãn 14/12 px tương ứng, trợ giúp từ 12 px. Khoảng trong nhóm 6–8 px, giữa trường 12–16 px, giữa phần 20–24 px. Một đường phân cách giữa các phần, tránh viền lồng. |
| Khả năng bấm | Đích bấm độc lập tối thiểu 28×28 px, ưu tiên 40–44 px khi dùng cảm ứng. Icon nhỏ nằm trong nút lớn hơn. Checkbox tính cả nhãn có thể bấm. Chỉ báo focus rõ, không chỉ dùng màu. Tách nút xóa khỏi nút di chuyển. |
| Chiều rộng | Dưới 320 px: nhãn trên, thao tác phức tạp thành hàng riêng, Gallery ba cột. 320–559 px: chỉ ghép hàng khi vừa cả hai cột. Từ 560 px: cho phép nhãn trái và lưới theo schema. Luôn kiểm tra chiều rộng ô con sau chia cột. Nội dung dài có thể buộc xuống hàng sớm hơn. |
| Trạng thái | Phân biệt rỗng, mặc định, kế thừa, sửa riêng, lỗi, đang tải, hết lựa chọn, mất tham chiếu, chỉ đọc và vô hiệu. Không tự chọn mục đầu khi tải lỗi. Giá trị chưa lưu ở cấp form, không thêm nút lưu riêng từng trường. |
| Bàn phím | Tab theo thứ tự đọc. Phím mũi tên trong tab/radio. Enter hoặc Space kích hoạt đúng nút. Escape đóng lớp trên cùng, trả focus cho nút mở. Không chặn phím của trình soạn thảo hay bộ gõ. Vùng cuộn dừng trước thanh lưu cố định. |

### Kiểm kê 27 loại và đích thiết kế

Mỗi dòng là một tiêu chí nghiệm thu. Cột hiện trạng mô tả UI quan sát được hoặc hành vi đọc từ mã, kể cả phần đang hoạt động tốt. Ký hiệu FC trỏ tới đợt thực hiện.

| # | Kiểu | Hiện trạng | Đề xuất và phép thử chính | Đợt |
| --- | --- | --- | --- | --- |
| 01 | `text` | Ô đơn 32 px, Preview phản hồi chữ Việt. | Giữ nhãn khi có giá trị, hiện giới hạn khi cần. Gõ IME, dán Unicode, undo không nhảy con trỏ. | FC05 |
| 02 | `textarea` | Ô mẫu cao 78 px, dễ phải cuộn trong cuộn. | Tăng chiều cao đến ngưỡng rồi cho mở rộng. Xuống dòng và khoảng trắng còn nguyên khi mở lại. | FC05 |
| 03 | `richtext` | Studio hiện HTML trong textarea trước nút mở editor. Admin có editor nội tuyến. | Studio giữ textarea HTML mặc định và nút **Edit with Editor**. Giữ editor nội tuyến ở Admin. Hủy trong editor trả đúng chuỗi trước khi mở. | FC08 |
| 04 | `email` | Input email dùng chung vỏ Text. | Giữ ngữ nghĩa email, báo lỗi tại chỗ sau blur hoặc gửi form. Không sửa chuỗi đang gõ. | FC05 |
| 05 | `url` | Input URL hẹp khi đường dẫn dài. | Phân biệt URL với Link. Gợi ý dạng đường dẫn hợp lệ theo hợp đồng, không cắt dữ liệu. Thử đường dẫn nội bộ và giao thức bị từ chối. | FC05 |
| 06 | `link` | Nhãn, URL, chọn bài và hai công tắc chiếm 218 px. | Tóm tắt đích và chữ hiển thị, mở tùy chọn tab mới và nofollow khi cần. Thay đích vẫn giữ nhãn tự đặt, hủy không thay payload. | FC07 |
| 07 | `date` | Ô ngày theo trình duyệt. | Nhãn rõ và xóa nhất quán. Ngày chỉ có lịch không trôi khi đổi múi giờ. | FC05 |
| 08 | `time` | Có giây, ô lồng rộng 281 px. | Giữ độ chính xác hiện hành. Thử 00:00, 23:59:59 và xóa, không tự thêm ngày. | FC05 |
| 09 | `datetime` | Nhãn múi giờ site, ô thời gian và Clear cạnh nhau. | Luôn thấy múi giờ site. Chuyển đổi UTC đúng một lần khi lưu. Kiểm tra khác ngày, giờ không tồn tại hoặc trùng giờ theo chính sách hiện hành. | FC05 |
| 10 | `number` | Ô số 96 px chuyển chuỗi sang số ngay khi nhập. | Cho phép chuỗi tạm khi nhập số âm, thập phân. Phân biệt rỗng và 0. Kiểm tra min, max, step trước khi chấp nhận. | FC05 |
| 11 | `range` | Ô số 44×22 px đi cùng thanh kéo. | Hai cách nhập cùng giá trị, có đơn vị. Kiểm tra kéo, phím, giá trị lớn, âm, bước lẻ và biến thể 12 cột. | FC05 |
| 12 | `boolean` | Switch có tên và trạng thái, phần vẽ 36×20 px. | Giữ switch và nhãn bấm được, tăng vùng chạm. Space thay đúng một lần. Giữ false khi lưu. | FC06 |
| 13 | `select` | Chọn ít mục tĩnh có thể giống radio. Có chọn nhiều và nguồn động. | Mặc định dùng danh sách thả xuống cho chọn đơn. Tôn trọng khai báo buttons khi vừa. Chọn nhiều hiển thị mục đã chọn kèm gỡ. Thử 5 biến thể và nguồn lỗi. | FC06 |
| 14 | `radio_buttons` | Nhóm nút cao 21 px, dùng trạng thái pressed. | Radio một lựa chọn với tên nhóm và phím mũi tên. Nhãn dài xếp dọc. Giữ layout khai báo, không tự chuyển thành chọn nhiều. | FC06 |
| 15 | `checkbox` | Các nhãn liền nhau trên một hàng. | Mỗi nhãn có vùng bấm riêng, ngắt hàng theo cụm. Thử giới hạn chọn, rỗng và thứ tự giá trị. | FC06 |
| 16 | `media` | Ảnh thu nhỏ, đổi hoặc xóa bằng nút cao 19 px. | Xem trước, tên tệp và hai thao tác rõ ràng. Hủy thay ảnh, thử media thiếu, loại tệp, điểm lấy nét. Gỡ liên kết không xóa tệp. | FC03 |
| 17 | `gallery` | Nút xuống và gỡ bị cắt trên cả ba ảnh. | Ba ảnh mỗi hàng, kéo để đổi thứ tự và có nút gỡ riêng. Kiểm tra đầu, giữa, cuối bằng click thật và bàn phím, focus sau xóa và thứ tự sau lưu. | FC03 |
| 18 | `icon` | Mở danh sách ngay trong vùng field, Escape trả focus. | Hàng tóm tắt có hình, tên và nguồn. Giữ tìm kiếm, lọc, phân trang và icon theme/plugin bị thiếu. Hủy giữ lựa chọn. | FC07 |
| 19 | `entry_ref` | Tên, trạng thái, loại, ngôn ngữ và nút thao tác tranh chỗ. | Một ô gọn. Chọn đơn hiện tên, chọn nhiều hiện số lượng. Dropdown tìm kiếm sát dưới ô. Xem, đổi thứ tự và gỡ mục trong vùng mở có giới hạn chiều cao. | FC07 |
| 20 | `term_ref` | Danh sách radio hoặc checkbox kèm lọc. | Giữ phân cấp và taxonomy, phân biệt tên trùng bằng đường dẫn cha. Bấm vào ô mới mở dropdown tìm kiếm. Chọn đơn đóng ngay, chọn nhiều giữ mở. Escape hoặc bấm ngoài để đóng. Lọc không bỏ chọn mục bị ẩn, không tự thay term thiếu. | FC07 |
| 21 | `color` | Nguồn token, xóa, bảng màu và ô hex, nút chữ cao 17 px. | Hiện mẫu màu, giá trị, nguồn và trạng thái trong suốt. Thử token, hex, alpha khi hỗ trợ, rỗng, nhập sai và bàn phím. | FC04 |
| 22 | `spacing` | Nhãn, chấm và hai nhóm chế độ chen một hàng. | Tách nhãn và nguồn, chế độ liên kết cạnh, đơn vị, sau cùng là ô giá trị. Đổi cách xem không tự ghi đè các cạnh khác nhau. | FC04 |
| 23 | `group` | Biên lồng làm chiều rộng ô con giảm còn 251 px. | Nhãn nhóm và phân cách nhẹ. Giữ điều kiện, quyền và đường dẫn con. Hai nhóm trùng khóa con hiển thị lỗi đúng nơi. | FC09 |
| 24 | `repeater` | Tiêu đề dòng và bốn thao tác cùng hàng, nhãn bị rút ngắn. | Tóm tắt có số dòng, bốn icon một hàng trong menu khi hẹp. Giữ tên truy cập và chú thích khi trỏ chuột. Sau nhân đôi, đổi chỗ, xóa, focus và lỗi theo đúng dòng. Giữ min/max từng ngữ cảnh. | FC09 |
| 25 | `tab` | Mũi tên hoạt động ở tab trên, 319 px nội dung trong 307 px. Đổi thiết bị làm mất thẻ. | Trong block, đọc schema cũ và hiển thị các trường liên tiếp, không dựng thanh tab. Ngoài block, giữ tab trái/trên, điều kiện, lỗi và bàn phím. | FC02 |
| 26 | `accordion` | Mở nhóm ở thẻ khác có thể đóng nhóm đang nhớ. | Chỉ đóng các nhóm cùng cụm nếu không cho mở nhiều. Mở được đường dẫn đến lỗi. Giữ trạng thái qua đổi thiết bị. | FC02 |
| 27 | `message` | Ghi chú trong form và thông báo trạng thái chiếm nhiều hàng. | Thông tin ngắn đọc được, cảnh báo có cấp độ bằng chữ, không lặp thông báo cho trình đọc màn hình. Ba kiểu UI không thêm khóa vào values. | FC02 |


## Critical User Journeys (CUJs)

| Given | When | Then |
| --- | --- | --- |
| Studio có 3 ảnh và vùng nhập 307 px | Đưa ảnh cuối lên trước, gỡ ảnh giữa, hủy hoặc lưu nháp | Từng nút bấm được, thứ tự đúng sau mở lại, không xóa tệp trong thư viện. |
| Nhóm Bố cục mở, Tablet và Mobile có giá trị riêng | Chuyển thiết bị, xem nguồn, đặt lại Mobile | Vẫn thấy cùng nhóm và vị trí cuộn, Mobile kế thừa Tablet, hai giá trị còn lại nguyên vẹn. |
| Một câu FAQ ở dòng thứ ba có lỗi | Đổi thứ tự, đóng nhóm, lưu rồi chọn thông báo lỗi | Mở đúng nhóm, đúng dòng theo định danh tạm, focus đúng input. Không dán lỗi vào dòng thế chỗ. |
| Studio có Richtext, media và liên kết | Sửa HTML, mở editor rồi Hủy, sau đó mở lại và áp dụng | Thấy mã ngay khi chọn block. Hủy giữ chính xác chuỗi vừa gõ. Áp dụng cập nhật ô HTML và bản nháp. |
| Product List cũ có Content và Style | Mở Manual Selection, cuộn xuống điều khiển giao diện | Tất cả trường hợp lệ xuất hiện đúng một lần trong một cột, không phải chuyển tab. Header quay lại luôn thấy được. |
| Selected Products có 12 mục | Bấm Choose entry, tìm, thêm, đổi thứ tự, đóng và mở lại | Ô đóng chiếm một hàng. Ô tìm kiếm ở ngay dưới nút, không nằm sau 12 mục. ID và thứ tự khớp với bản nháp. |
| Một trường chọn đơn có giá trị | Tìm mục khác, Escape, mở lại và chọn | Escape giữ nguyên giá trị. Chọn xong thay ID, tự đóng và hiện tên mới. |
| Section có Custom label là Home hero | Đổi ngôn ngữ Admin, đổi nhãn, xóa nhãn rồi undo | Cây và header cùng hiện `Section - Home hero` khi có nhãn. Xóa nhãn còn `Section`. Undo khôi phục nhãn cũ. |
| Người dùng đang chọn tham chiếu thì đổi truy vấn hoặc locale | Phản hồi cũ đến sau phản hồi mới | Chỉ kết quả hiện hành xuất hiện. Giữ đúng thứ tự chọn, tôn trọng quyền và thông báo mục không khả dụng. |
| Đang nhập dở thì có lỗi mạng, 401 hoặc 412 | Xác thực lại hoặc giải quyết xung đột theo luồng của màn hình | Giữ nội dung được phép giữ và lỗi có thể khắc phục. Không ghi đè phiên bản mới, tự gửi lại hoặc xuất bản. |

## Technical Plan (Architecture)

### Phạm vi toàn CMS

[FieldContext](../../cms/crates/opendash-core/src/field_schema/spec/types.rs#L13) quy định khả năng khai báo. Ưu tiên schema trả về từ host và các giới hạn cụ thể của bề mặt. Kiểm kê loại được phép độc lập với việc một form có đang dùng loại đó hay không.

| Ngữ cảnh | Điểm tích hợp hiện tại | Điều cần giữ |
| --- | --- | --- |
| `studio_block` | [BuilderInspector](../../cms/admin/src/builder/BuilderInspector.tsx#L224) trong entry, template, part và pattern | Đọc đủ 27 loại theo schema. `tab` chỉ là mốc tương thích trong block. Hỗ trợ kế thừa thiết bị khi schema cho phép. Phân biệt chỉnh cấu trúc, khóa nội dung và chỉ đọc. |
| `content` | [PanelFieldSliceForm](../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx#L133) trong bài, trang, sản phẩm và CPT | 26 loại, không có spacing. Giữ vị trí panel, nhãn trái/trên, TinyMCE và chính sách xuất bản của loại nội dung. |
| `term` | [TermMetaFieldGroups](../../cms/admin/src/features/taxonomy/TermMetaFieldGroups.tsx#L80) | 26 loại, không có spacing. Kiểm tra cả tạo và sửa, FAQ lặp, điều kiện và ngôn ngữ. |
| `options` | [CustomOptionsPageView](../../cms/admin/src/features/options-pages/CustomOptionsPageView.tsx#L498), [StudioOptionsPanel](../../cms/admin/src/studio/StudioOptionsPanel.tsx#L138), [StudioIdentityAndContactPanel](../../cms/admin/src/studio/StudioIdentityAndContactPanel.tsx#L54), [OwnerOptionsForm](../../cms/admin/src/features/shared/OwnerOptionsForm.tsx#L149) khi ownerKind là theme | 27 loại theo capability chung. Tôn trọng giới hạn từng form, giá trị kế thừa và cài đặt có sẵn. Không thêm Theme Options. |
| `owner_settings` | OwnerOptionsForm cho plugin và ThemeFunctionsSection (theme_functions) | Chỉ text, textarea, number, range, boolean, select, radio_buttons, checkbox, email, url, media, group, secret và 3 loại UI. Secret nằm ngoài 27 loại của block. Giữ ghi một chiều, không lộ bí mật đã lưu trong DOM, log, bản nháp hoặc ảnh kiểm thử. |
| Công cụ khai báo và form viết tay | Field Group Editor, các màn hình Settings, Commerce và plugin dùng thành phần riêng | Rà nhãn, lỗi, kích thước, màu, picker và phím tắt. Áp dụng primitive chung cho các tương tác tương đương. Ghi rõ ngoại lệ nghiệp vụ trong bảng kiểm, không thay trình sửa schema bằng form nhập giá trị. |

### Thiết kế dùng chung

1. **Một bộ điều phối.** Giữ [UnifiedFieldForm](../../cms/admin/src/fields/UnifiedFieldForm.tsx#L134) cho điều kiện, phân quyền, đệ quy và chuyển đổi giá trị. Dùng tiếp [fieldControlTheme](../../cms/admin/src/fields/fieldControlTheme.ts) với hai biến thể `admin` và `studio`. Bổ sung vỏ chung cho nhãn, thao tác, lỗi và hướng dẫn. Bố cục căn theo container của từng ô bằng CSS, với một cột làm dự phòng.
2. **Tách trạng thái giao diện khỏi dữ liệu.** Khóa phiên theo loại tài liệu, ID, locale và node. Lưu thẻ ở form có tab, nhóm, dòng mở, vị trí cuộn và điểm focus bên trong phiên chỉnh sửa. Khi đổi thiết bị chỉ đổi phép chiếu giá trị. Khi đổi đối tượng hoặc schema, đối soát khóa còn tồn tại, không rò trạng thái sang đối tượng khác. Trạng thái chỉ ở bộ nhớ và không tạo lịch sử undo cho dữ liệu.
3. **Chính sách responsive.** Giữ [thứ tự kế thừa và ghi](../../cms/admin/src/fields/helpers.ts#L179). Ghi rõ “Dùng từ máy tính”, “Dùng từ máy tính bảng” hoặc “Đã chỉnh riêng”. Các trường number, range, select tĩnh đơn, radio và spacing phải có cùng vị trí hiển thị nguồn. Tách thao tác bỏ chỉnh riêng trên thiết bị hiện hành khỏi thao tác xóa đồng thời Tablet và Mobile. Ở Desktop ghi rõ tác động và cho phép hủy trước khi thay cả hai. Không ghi dữ liệu chỉ vì chuyển thiết bị hay chế độ hiển thị.
4. **Dữ liệu nhập dở.** Chỉ giữ bộ đệm nhỏ cho nhập số, màu và IME. Khi xác nhận hoặc blur, chuyển về kiểu chuẩn theo schema. Nếu chuỗi không hợp lệ, hiển thị lỗi và ngăn lưu hoặc đổi ngữ cảnh làm mất chuỗi. Đồng bộ lại khi undo, redo hoặc nạp bản khác. Không sửa giá trị ẩn do điều kiện, không tự thay null, false, 0, danh sách rỗng và giá trị chưa đặt cho nhau.
5. **Lỗi có đường dẫn.** Ưu tiên full path của trường. Chỉ dùng khóa ngắn nếu duy nhất trong toàn bộ phạm vi có thể nhận lỗi. Ánh xạ lỗi máy chủ theo phiên bản các dòng đã gửi. Nếu dòng đã di chuyển thì tìm lại bằng UID trong phiên, nếu đã mất thì báo ở nhóm. Thông báo số lỗi trên nhóm hoặc thẻ hiện có, mở tổ tiên khi chọn lỗi. Không tự mở lại trường bị ẩn bởi điều kiện hoặc quyền. Không hiển thị giá trị bị hạn chế.
6. **Picker và hộp thoại.** Mỗi nơi chọn dữ liệu giữ API hiện tại. Thống nhất nút mở, trạng thái tải, trống, lỗi và thử lại. Popover nội tuyến có Escape, modal quản lý focus, hủy không ghi. Bỏ qua phản hồi cũ theo loại, truy vấn, quyền và locale. Dùng [API client](../../cms/admin/src/api/client.ts) và quy tắc draft của từng host.
7. **Gỡ phụ thuộc ngược theo đợt.** Sáu module trong `fields/controls` còn nhập widget từ [StudioFieldControls](../../cms/admin/src/builder/StudioFieldControls/index.tsx). Chuyển lần lượt widget dùng chung về `fields`, export lại ở đường dẫn cũ trong giai đoạn chuyển. Không nhân bản theme, không cần viết bộ form thứ hai. Giữ adapter cho cửa sổ soạn Richtext của Studio.

### Điều hướng khi chỉnh block · FC02

- Áp dụng theo ngữ cảnh `studio_block` kể cả trong nhóm và dòng lặp. Không dùng field `tab` cho block mới. Với schema cũ của Core, theme hoặc plugin, [UnifiedFieldForm](../../cms/admin/src/fields/UnifiedFieldForm.tsx#L174-L201) dùng mốc tab để kết thúc cụm Accordion trước đó. Hiển thị lần lượt các đoạn bằng cùng bộ dựng field, không tạo tab, tiêu đề Content / Style hay Accordion thay thế tự động. Giữ thứ tự gốc, kể cả khi tab có điều kiện ẩn. Không loại bỏ các trường đi sau chỉ vì ẩn mốc. Vẫn xét điều kiện, quyền và lỗi của từng trường. Không sửa JSON, không đổi các tab ở form ngoài block hay phím Tab.
- [Cây Studio](../../cms/admin/src/studio/StudioBlockTree.tsx#L337) và [header chỉnh sửa](../../cms/admin/src/builder/BuilderEditorCore.tsx#L450-L473) dùng chung nhãn. Lấy tiêu đề tiếng Anh gốc của Core trước khi áp dụng bản dịch giao diện. Đọc [Custom label](../../cms/admin/src/builder/BuilderInspector.tsx#L252-L262) từ `node.meta.name`, cắt khoảng trắng hai đầu và chỉ thêm ` - ` khi có nhãn khác tên loại. Không lấy nội dung bài, HTML ID hoặc trường đầu tiên làm tên. Giữ khóa nhận diện template part. Với block ngoài Core thiếu tên tiếng Anh, dùng tiêu đề gốc của tác giả, sau đó mới dùng block ID nếu thiếu schema. Giữ bản dịch của nhãn field, nút, thông báo và nội dung do người dùng đặt.
- Tách cách trình bày nhãn khỏi [hàm lấy tên hiện tại](../../cms/admin/src/builder/document/types_and_tree.ts#L254-L280). Không ghi chuỗi ghép vào Custom label. Tên dài được rút gọn trên màn hình, tên đầy đủ vẫn truy cập được bằng bàn phím và trình đọc màn hình. Giữ dấu khóa, trạng thái ẩn, kéo thả và thao tác đổi tên.
- Khi chỉnh thuộc tính, ghim đúng hàng có nút quay lại và tên block trong vùng cuộn sidebar. Nền kín, không ghim đường dẫn, Editing policy hoặc các trường. Khi đi tới lỗi, chừa khoảng trống phía trên cho header và phía dưới cho thanh lưu. Quay lại cây đưa focus về dòng vừa sửa. Không di chuyển vùng Preview.

### Dropdown chọn entry · FC07

- [EntryRefControl](../../cms/admin/src/fields/controls/EntryRefControl.tsx#L164-L202) dùng một ô chọn toàn chiều rộng. Khi trống hiển thị **Choose entry**. Khi có một mục hiển thị tên rút gọn và nút gỡ riêng. Khi có nhiều mục hiển thị số lượng, ví dụ **Đã chọn 12 sản phẩm**. Mở lại bằng cùng ô. Không đặt danh sách thẻ đã chọn thường trực trước ô tìm kiếm.
- Mở dropdown ngay dưới ô và đưa focus vào tìm kiếm. Nếu thiếu khoảng trống, cuộn sidebar vừa đủ để giữ ô và ô tìm kiếm trong tầm nhìn. Giới hạn chiều cao theo phần còn lại trước thanh lưu. Chỉ danh sách bên trong cuộn. Kết quả ngắn gọn, không dấu đầu dòng, có dấu đã chọn. Thêm loại, ngôn ngữ hoặc ID nếu cần phân biệt tên trùng. Giữ bộ lọc loại nội dung khi nguồn có nhiều loại.
- Chọn đơn thay ID và đóng. Chọn nhiều giữ dropdown mở, đánh dấu ngay và giữ thứ tự thêm. Nút **Đã chọn (n)** trong dropdown chuyển sang danh sách có thể đổi thứ tự và gỡ từng mục. Giữ giới hạn `max_items`, chặn trùng và giữ ID thiếu tham chiếu đến khi người dùng chủ động gỡ. Tìm kiếm không thay đổi lựa chọn. Trở về kết quả giữ truy vấn.
- Mũi tên duyệt kết quả, Enter chọn. Escape đóng và trả focus về ô. Click ngoài đóng. Đóng giữ các thao tác chọn đã thực hiện trong bản nháp, không tự lưu lên máy chủ. Không để phím tắt của cây bắt sự kiện đang dùng cho dropdown. Thông báo trạng thái tải, trống, lỗi, đã chọn và hết hạn mức bằng chữ.

### Bố cục mẫu cần duyệt

| Tình huống | Sidebar hẹp | Form rộng |
| --- | --- | --- |
| Gallery | Ba ảnh mỗi hàng, ảnh thứ tư tự xuống dòng. Kéo trực tiếp ảnh bằng chuột hoặc cảm ứng, dùng phím mũi tên khi focus. Mỗi ảnh có số thứ tự và nút gỡ. | Cùng lưới ba cột. Chỉ ghi một thay đổi khi thả, không đổi dữ liệu khi hủy. |
| Spacing | Nhãn và nguồn ở hàng đầu. Dòng liên kết các cạnh. Dòng đơn vị hoặc preset. Ô X/Y hoặc bốn cạnh bên dưới. | Có thể ghép hai nhóm chế độ khi cả hai đều vừa. Luôn giữ thứ tự bàn phím. |
| Chọn entry | Ô tóm tắt một hàng. Mở tìm kiếm ngay dưới ô. Chỉ xem toàn bộ danh sách đã chọn khi yêu cầu. | Cùng hành vi, đủ chỗ mới thêm thông tin phụ vào dòng kết quả. |

## Alternatives Considered

- **Chỉ tăng chiều rộng sidebar:** vẫn lỗi với field lồng hoặc cột bên Admin, thu hẹp vùng xem trước.
- **Một mật độ cố định cho mọi nơi:** tăng chiều cao của Studio hoặc làm nút Admin quá nhỏ. Chọn một hành vi và hai mật độ.
- **Tạo renderer mới hoặc thay thư viện UI:** phải duy trì thêm logic quyền, điều kiện, dịch và lưu dữ liệu. Mở rộng bộ sẵn có giúp chuyển từng nhóm và kiểm chứng riêng.
- **Đổi toàn bộ danh sách thành segmented:** dễ nhập nhằng với radio, đặc biệt khi dịch nhãn. Giữ khai báo rõ của tác giả. Với schema cũ không chỉ định giao diện, chuyển select mặc định sang dropdown trong FC06.

## Non-Functional Requirements

- Giữ nguyên FieldSpec, JSON đã lưu, kiểu và thứ tự tham chiếu, giới hạn lồng, marker và bộ lọc HTML. Giữ điều kiện, metadata dịch, quyền, khóa và khả năng khôi phục khi plugin hoặc nguồn không khả dụng. Không đổi hợp đồng của website, CMS Core, DB, API hay MCP.
- Thử chuỗi dài tiếng Việt và tiếng Anh, không hardcode chữ của hệ thống. Hỗ trợ bàn phím, tên truy cập, focus nhìn thấy, tương phản theo token Style A và thông báo lỗi đọc được. Không có thao tác chỉ xuất hiện khi rê chuột.
- Chỉ tải dữ liệu khi cần, tránh gọi lại picker khi chuyển tab hoặc gõ trường khác. Đo trên cùng máy, cùng dữ liệu và bản build. Mục tiêu p95 phản hồi nhập tại chỗ dưới 100 ms trên 30 lần nhập sau khởi động, không tính mạng và iframe. Ghi riêng độ trễ Preview và số request trước/sau. Không tăng số request cùng truy vấn do đổi bố cục.
- Chủ sở hữu việc lưu vẫn là màn hình đang chỉnh. Giữ Save draft, Publish và các đường lưu có hiệu lực ngay riêng biệt. Không ghi tự động khi mở, đổi tab, đổi thiết bị hoặc đóng hộp thoại. Thử thay đổi có lưu trên site kiểm thử tách biệt.

## Quyết định triển khai

Dùng dropdown cho select không khai báo giao diện và yêu cầu xác nhận khi bỏ đồng thời các giá trị theo thiết bị. Không cần đổi model dữ liệu cho các lựa chọn này.


### A. Chặn lưu giá trị cũ


Mỗi màn hình giữ một sổ đăng ký bộ đệm trong bộ nhớ, theo phiên người dùng, tài liệu, locale, node, đường dẫn có UID và thiết bị lúc nhập. Khóa tab độc lập với thiết bị. Mỗi control đăng ký trạng thái đang nhập, đang ghép ký tự, hàm đọc và kiểm tra, cùng cách đưa focus về ô. Tháo control khỏi giao diện không tự xóa chuỗi chưa xác nhận.

Nút lưu, phím tắt, xuất bản và lưu tức thì dùng chung bước `prepare(intent)` trước khi tạo payload. Nếu đang ghép ký tự, đợi kết thúc rồi kiểm tra lại đúng phiên. Nếu có lỗi, giữ chuỗi, chỉ ra ô đầu tiên có quyền sửa và không gửi yêu cầu ghi. Nếu hợp lệ, lấy ngay snapshot đã gộp mọi giá trị mới cho lần gửi này, không đọc lại state React cũ. Khi đổi node, thiết bị hoặc tài liệu, kiểm tra tương tự nhưng chỉ cập nhật bản nháp cục bộ. Cho phép hủy có chủ đích. Autosave hoãn gửi khi còn dữ liệu dở, giữ bản nháp và thử lại sau khi hợp lệ.

Khi gặp 401 hoặc 412, giữ riêng dữ liệu chưa lưu được phép khôi phục, không tự gửi lại. Kiểm tra phiên, chủ sở hữu, quyền và phiên bản trước khi cho tiếp tục. Không đưa secret vào bộ đệm phục hồi. Thử nhập `-` vào ô cho phép số âm, lưu bằng phím tắt khi còn focus, đổi thiết bị rồi sửa thành `-1`. Không có lần ghi giá trị cũ, lần lưu hợp lệ gửi đúng `-1`. Thử thêm IME, xung đột phiên bản và đăng nhập lại bằng tài khoản khác.

**Điểm tích hợp phải ghi vào bảng tệp** gồm [UnifiedFieldForm](../../cms/admin/src/fields/UnifiedFieldForm.tsx#L134-L157), [Inspector](../../cms/admin/src/builder/BuilderInspector.tsx#L224-L236), [StudioWorkspace](../../cms/admin/src/studio/StudioWorkspace.tsx#L908), [lưu entry Studio](../../cms/admin/src/studio/studioHeaderActions.ts#L193), [Studio Options](../../cms/admin/src/studio/useStudioOptionsState.ts#L336), [Editor](../../cms/admin/src/features/editor/SingleEditWorkspace.tsx#L650), [Term](../../cms/admin/src/features/taxonomy/TermEditPage.tsx#L390), [Custom Options](../../cms/admin/src/features/options-pages/CustomOptionsPageView.tsx#L290) và [OwnerOptionsForm](../../cms/admin/src/features/shared/OwnerOptionsForm.tsx#L188). Giữ chính sách lưu theo [PRD](../../docs/product/PRODUCT_REQUIREMENTS.md#L18-L34).

### B. Phân biệt ba nguồn cấu hình


Theme Options thuộc `options`. Theme Functions (`theme.json → functions.settings_schema`) và plugin (`plugin.json → settings_schema`) cùng thuộc `owner_settings`. Giữ danh mục hợp lệ theo từng nguồn. Chỉ hai nguồn sau hỗ trợ `secret`. Thử riêng cả ba nguồn, với bí mật giả cho hai nguồn được phép. Kiểm tra giữ nguyên, thay mới, xóa và quyền hạn chế. Giá trị bí mật đã lưu không được trả về giao diện. Chỉ cho nhập giá trị thay thế trong ô mật khẩu, không sao chép vào bản nháp phục hồi, log hoặc ảnh kiểm thử.

[Hợp đồng](../../docs/contracts/UNIFIED_FIELD_SCHEMA.md#L15-L20) và [quy tắc secret](../../docs/contracts/UNIFIED_FIELD_SCHEMA.md#L46) khớp với [ThemeFunctionsSection](../../cms/admin/src/features/themes/ThemeFunctionsSection.tsx#L130-L140) và [adapter](../../cms/admin/src/features/shared/OwnerOptionsForm.tsx#L149-L156). Không có bằng chứng rò rỉ trong lần rà soát này.

### D. Ghép lỗi đúng dòng Repeater


Giữ ID dòng trong phiên, ngoài JSON. Tạo ID mới khi thêm hoặc nhân đôi, giữ nguyên khi di chuyển và phục hồi cùng lịch sử khi undo/redo. Mỗi lần gửi có mã yêu cầu, phiên bản giá trị và bảng đường dẫn theo chỉ số → chuỗi ID các dòng lồng. Ưu tiên đường dẫn đầy đủ. Chỉ dùng khóa ngắn nếu duy nhất trong toàn bộ phạm vi dữ liệu mà phản hồi có thể đề cập. Lỗi mơ hồ lên nhóm hoặc form. Bỏ phản hồi đã bị thay thế hoặc lỗi thuộc giá trị đã đổi. Nếu chỉ đổi thứ tự, tìm dòng bằng ID. Nếu dòng đã mất, báo ở nhóm còn tồn tại. Giữ các quy tắc hiện có về focus, điều kiện và quyền.

Thử hai dòng giống nhau cùng có `title`, gửi rồi di chuyển, nhân đôi, xóa, hoàn tác và nhận lỗi trễ. Thử cả lỗi chỉ có khóa ngắn. Không gắn một lỗi vào nhiều dòng.

Đối chiếu [tra lỗi](../../cms/admin/src/fields/UnifiedFieldForm.tsx#L217-L221), [UID cục bộ](../../cms/admin/src/components/useRowUids.ts#L4-L17) và [thao tác dòng](../../cms/admin/src/fields/controls/StructureControls.tsx#L108-L141).

### E. Tái tạo đủ 37 biến thể


Trước khi đổi UI, lập bảng mẫu tổng hợp từ baseline đã đối chiếu. Mỗi biến thể có ID ổn định, đường dẫn mẫu và cấp lồng, type, multiple, options_source, responsive, giá trị đầu, thao tác và JSON mong đợi sau lưu và mở lại. Ba loại tổ chức giao diện không tạo giá trị. Liệt kê riêng năm biến thể select. Kiểm tra cả tập ID và tổ hợp thuộc tính, báo thiếu, thừa hoặc trùng dù tổng số vẫn bằng 37. Tách mẫu sai schema thành ca âm. Không đưa dữ liệu riêng của demo vào kho.

Đối chiếu [giới hạn của schema](../../docs/contracts/UNIFIED_FIELD_SCHEMA.md#L120-L134). Bảng 37 dòng là đầu ra cần lập và kiểm chứng, chưa được chứng nhận trong vòng review này.

### F. Hiển thị nguồn giá trị và đặt lại theo thiết bị


Một phép phân giải trả về giá trị hiển thị, nguồn, khả năng đặt lại và các khóa bị ảnh hưởng. Giữ thứ tự Mobile → Tablet → Desktop → mặc định → chưa đặt. Bắt đầu từ thiết bị đang xem. Không tự ghi khi đọc. Mỗi ca kiểm thử phải so JSON trước/sau và giữ nguyên mọi khóa ngoài phạm vi.

| Dữ liệu | Hiển thị và thao tác |
| --- | --- |
| Thiếu khóa hoặc `null` ở thiết bị | Tìm nguồn hợp lệ tiếp theo. Ghi rõ mặc định hoặc chưa đặt khi hết nguồn. Không bật xóa riêng vì khóa null. |
| Giá trị cũ không chia thiết bị | Dùng chung, không bật xóa riêng. Giữ định dạng cũ cho tới khi sửa. |
| Giá trị riêng bằng 0 hoặc bằng giá trị cha | Vẫn là giá trị riêng. Ở Tablet/Mobile chỉ xóa khóa hiện tại. |
| Desktop chỉ có dữ liệu Tablet hoặc Mobile | Hiện mặc định hoặc chưa đặt. Chỉ cho bỏ hàng loạt khi có giá trị riêng hợp lệ, xác nhận trước và giữ nguyên Desktop nếu có. |
| Map rỗng hoặc xóa khóa cuối | Phân biệt object hợp lệ của field với map thiết bị. Kiểm tra kết quả theo schema và round-trip, không tự gán 0 hoặc tạo khóa Desktop giả. Nếu chưa xác định biểu diễn hợp lệ, chặn reset đó và ghi nhận ngoại lệ trước khi tích hợp. |

Đối chiếu [đọc và ghi responsive](../../cms/admin/src/fields/helpers.ts#L173-L221) và [điều kiện bật nút reset](../../cms/admin/src/fields/UnifiedFieldForm.tsx#L225-L249).

Áp dụng A từ FC04 cho ô nhập tạm của màu và khoảng cách, FC05 cho các loại số khác. B thuộc FC10, D thuộc FC09, E thuộc FC01 và F thuộc FC04. Tệp kiểm thử trong cms/admin/scripts. Khi bỏ override cuối, bỏ khóa trường nếu không còn giá trị và giữ các khóa không liên quan.

### Bổ sung khi nghiệm thu FC01–FC04

- Khi gỡ mục trong dropdown, đưa focus đến nút gỡ ở cùng vị trí, lùi về dòng trước nếu hết danh sách hoặc về nút quay lại kết quả nếu không còn dòng. Escape phải đóng dropdown và trả focus về ô chọn.
- Studio giữ mã HTML và đặt nút mở Editor có biểu tượng bút cạnh nhãn field. Không thay đổi giao diện biên tập nội tuyến của Admin.
- Chỉ sau khi máy chủ xác nhận đã bỏ bản tự lưu, Editor và Studio hiện một toast ở góc dưới, đóng thủ công hoặc tự ẩn sau 3,5 giây. Giữ nguyên lỗi và cảnh báo xung đột. Khi máy chủ trả 500 hoặc mất kết nối, giữ bản tự lưu và nút thử lại, không báo thành công và không tiếp tục tải lại hoặc thoát nếu thao tác đó cần bỏ bản tự lưu. Giữ cách xử lý 404 khi bản tự lưu đã mất.

## Detailed Implementation Plan

### Target Files to Create/Modify

Đường dẫn dưới đây tính từ [cms/admin/src](../../cms/admin/src/), trừ đường dẫn bắt đầu bằng `cms/` hoặc `docs/`. Đây là phạm vi dự kiến sau khi duyệt. Mỗi slice có một commit có thể hoàn tác, chung một worktree và một Feature PR khi triển khai.

| Tệp hoặc nhóm tệp | Trách nhiệm dự kiến |
| --- | --- |
| `fields/{fieldControlTheme.ts,UnifiedFieldForm.tsx,types.ts}`, `fields/controls/FieldShell.tsx` mới, `styles.css` | `FieldShell({path,label,controlId,hint,error,actions,children})` cấp ID, nhãn và liên kết truy cập cho một control hoặc nhóm. `FieldVariantContext` giữ hai mật độ. Đặt CSS trong phạm vi field. |
| `fields/fieldUiState.ts` mới, `fields/controls/LayoutPrimitives.tsx`, `builder/BuilderInspector.tsx`, `components/AdminPrimitives.tsx` | `fieldUiKey(document,locale,node,scope,uid)`, trạng thái tab ngoài block, nhóm và focus. Chỉ sửa primitive chung nếu có kiểm tra các form tiêu thụ khác. |
| `builder/{BuilderEditorCore.tsx,document/types_and_tree.ts}`, `studio/StudioBlockTree.tsx` | Nhãn dùng chung cho cây và header, ghim hàng quay lại trong sidebar. |
| `fields/controls/{GalleryControl,MediaControl}.tsx`, `features/media/MediaPicker.tsx`, `builder/StudioFieldControls/color_media.tsx` | Hàng ảnh, lưới thích ứng, chọn hoặc hủy và trả focus. |
| `fields/controls/{SpacingControl,VisualControls,BasicControls,DateTimeControls,ChoiceControls}.tsx`, `fields/helpers.ts`, `builder/StudioFieldControls/{basic,spacing,shared,index}.tsx` | Tách `ResponsiveActions({source,viewport,onReset})`, trạng thái ghi đè, soạn giá trị tạm, chuyển các widget dùng chung vào `fields/controls/`. Giữ chữ ký xuất cũ. |
| `fields/controls/{LinkControl,EntryRefControl,TermRefControl,RelationalControls,StructureControls,SecretControl}.tsx`, `fields/optionsSource.ts` | Vòng đời picker, khóa ổn định của dòng, kiểm tra chỉ ghi. Không mở rộng quyền. |
| `features/{editor/PanelFieldSliceForm,taxonomy/TermMetaFieldGroups,options-pages/CustomOptionsPageView,shared/OwnerOptionsForm,field-groups/FieldSpecEditorCard}.tsx`, `studio/{StudioOptionsPanel,StudioIdentityAndContactPanel}.tsx` | Truyền thông tin tài liệu, cấp độ hiển thị và lỗi theo scope. Giữ callback lưu và điều hướng hiện tại. |
| `cms/admin/scripts/{test-field-engine,test-studio-ux,test-studio-components}.mjs`, `cms/scripts/field_controls_and_models_ux_e2e.py`, `cms/scripts/field_controls_matrix_e2e.py` mới | Bộ mẫu tổng hợp, kiểm tra tương tác, đo hình học, chuỗi dài, điều kiện, khôi phục và bảo toàn dữ liệu. |
| `cms/l10n/{opendash.pot,vi.po}`, `docs/contracts/ADMIN_UI_STYLE_A.md`, `docs/verification/field-controls-master-plan.md` dự kiến | Thuật ngữ, quy tắc đã duyệt, ghi bằng chứng theo SHA sau khi triển khai. Không ghi kết quả dự kiến thành kết quả đã đạt. |
| `docs/contracts/UNIFIED_FIELD_SCHEMA.md` | Khi triển khai, đồng bộ mô tả cách hiển thị tab trong block. Giữ khả năng đọc schema cũ. |

### Slice S01: FC01 · P0 · Khung nhập liệu và bộ mẫu
- **Dependencies:** Owner duyệt thiết kế. Điểm xuất phát là 27 loại và 37 biến thể.
- **File Ownership:** FieldShell, fieldControlTheme, UnifiedFieldForm, styles và bộ mẫu kiểm thử.
- **Acceptance Criteria:** Fixture tổng hợp không chứa dữ liệu site. So sánh danh mục host, tạo 32 trường cấp đầu bằng cách nhóm biến thể phù hợp, không vượt 48 lá. Hiển thị 2 mật độ, 3 dải chiều rộng, nhãn dài, hướng dẫn, lỗi và quyền. Thử trước với Text và Gallery. Đối chiếu tập biến thể theo E.
- **Rollback:** Hoàn tác tích hợp vỏ, tiếp tục dùng control và dữ liệu cũ.

### Slice S02: FC02 · P0 · Trạng thái và điều hướng
- **Dependencies:** FC01.
- **File Ownership:** fieldUiState, LayoutPrimitives, UnifiedFieldForm, BuilderInspector, BuilderEditorCore, types_and_tree, StudioBlockTree, AdminTabs và mô tả tab trong hợp đồng field.
- **Acceptance Criteria:** Block có một luồng cuộn, nhãn cây và header đúng theo mục Điều hướng khi chỉnh block. Đổi Desktop → Mobile → Tablet giữ nhóm, vị trí và đường dẫn đang sửa. Chuyển node không rò trạng thái. Kiểm tra điều kiện, nhóm đóng, focus lỗi, tab trái và tab trên ở form ngoài block.
- **Rollback:** Trả trạng thái UI về phạm vi cũ, không ghi trạng thái vào document.

### Slice S03: FC03 · P0 · Media và Gallery
- **Dependencies:** FC01–FC02.
- **File Ownership:** MediaControl, GalleryControl, MediaPicker, color_media.
- **Acceptance Criteria:** Gallery luôn ba cột. Kéo ảnh qua hàng, thử Escape, thả ngoài và phím mũi tên. Nút gỡ không bị cắt ở 240, 251, 281 và 307 px. Hit-test thật ở đầu, giữa và cuối. Escape và Cancel trả focus. Xác minh thứ tự, giới hạn, chọn lại, tệp bị thiếu và video nếu được phép.
- **Rollback:** Trả renderer media cũ và giữ mảng ID nguyên dạng.

### Slice S04: FC04 · P0 · Thiết bị, khoảng cách và màu
- **Dependencies:** FC01–FC02. Nghiệm thu chung với FC03.
- **File Ownership:** SpacingControl, VisualControls phần màu, helpers, basic, spacing và nhóm ResponsiveActions.
- **Acceptance Criteria:** Không chồng ở 281 px. Phân biệt 0 với kế thừa. Chuyển preset, X/Y và bốn cạnh không ghi mất giá trị. Hủy reset Desktop giữ hai override. Giữ đúng alpha và token. Kiểm tra chặn lưu theo A và mọi trường hợp nguồn theo F. Chốt ảnh mẫu P0 trước khi nhân rộng.
- **Rollback:** Khôi phục phần hiển thị nguồn và điều khiển cũ. Không chuyển đổi bản ghi đã lưu.

### Slice S05: FC05 · P1 · Chữ, số và lịch
- **Dependencies:** FC01, FC04.
- **File Ownership:** BasicControls, DateTimeControls, helpers, RangeNumberControl.
- **Acceptance Criteria:** Đạt các dòng 01, 02, 04, 05 và 07–11. Thử IME, giá trị tạm, nhập ngoài miền, rỗng, paste, timezone, undo và trợ giúp lỗi. Form không được im lặng lưu giá trị cũ khi người dùng đang thấy chuỗi lỗi.
- **Rollback:** Hoàn tác bộ đệm và bố cục nguyên tử sau khi người dùng thoát phiên chỉnh sửa.

### Slice S06: FC06 · P1 · Chọn một và chọn nhiều
- **Dependencies:** FC01, FC04.
- **File Ownership:** ChoiceControls, optionsSource, widget lựa chọn trong basic.
- **Acceptance Criteria:** Đạt dòng 12–15. Kiểm thử 1, 2, 4, 5 và nhiều lựa chọn, nhãn dài, giá trị đã ngừng cung cấp, nguồn động, 5 biến thể select và điều hướng bàn phím. Giữ radio có khai báo bố cục.
- **Rollback:** Khôi phục cách chọn renderer cũ, giữ giá trị string, boolean hoặc mảng.

### Slice S07: FC07 · P1 · Link, Icon và tham chiếu
- **Dependencies:** FC02, FC03 và FC04 cho entry_ref. Link, Icon và term_ref chờ FC06.
- **File Ownership:** LinkControl, VisualControls phần icon, EntryRefControl, TermRefControl, RelationalControls và optionsSource.
- **Acceptance Criteria:** Đạt dòng 06, 18–20. Thử hủy, retry, tìm liên tiếp, mất quyền và nguồn theme hoặc plugin không còn. Phản hồi chậm không thay đổi lựa chọn mới. Đạt cả hai luồng chọn entry trong mục Dropdown chọn entry, kể cả khi field ở sát cuối sidebar.
- **Rollback:** Trả từng picker về phiên bản trước, giữ các ID và đối tượng link.

### Slice S08: FC08 · P1 · Kiểm tra hồi quy Richtext
- **Dependencies:** FC02, FC03, FC07.
- **File Ownership:** Bộ kiểm thử Studio và Admin cho RichTextControl, InlineRichTextEditor và StudioRichTextLightbox.
- **Acceptance Criteria:** Giữ [ô mã HTML trong Studio](../../cms/admin/src/fields/controls/RichTextControl.tsx#L21-L28) theo quyền hiện hành. Không thêm bản đọc, không ẩn mã sau chế độ nâng cao. Không diễn giải chuỗi HTML trong ô mã. Kiểm tra mở rồi Hủy, Áp dụng, dán, liên kết, ảnh, undo, marker và trả focus. Giữ nguyên editor nội tuyến ở Admin và cơ chế lọc khi lưu.
- **Rollback:** Nếu hồi quy, hoàn tác thay đổi control chung gây lỗi. Giữ nguyên HTML lưu trữ.

### Slice S09: FC09 · P1 · Nhóm và danh sách lặp

Theo yêu cầu Owner, thay hộp xanh trong sidebar Studio (kể cả “Editing …”) bằng toast góc dưới, đóng thủ công hoặc tự ẩn sau 3,5 giây. Không đẩy cây block xuống, không chồng lên toast bỏ bản tự lưu. Giữ lỗi và cảnh báo xung đột tại chỗ.

Sửa lỗi hồi quy khi bỏ bản tự lưu trước khi chỉnh các nhóm. Trong Studio, lỗi 500 hoặc mất kết nối xuất hiện cạnh thao tác khôi phục của đúng bản tự lưu, kể cả bản từ Editor. Khi thử lại thành công hoặc chuyển bản, xóa lỗi cũ. Giữ xử lý 401, 404 và xung đột. Kiểm tra thông báo thực sự nhìn thấy được trên màn hình cùng trạng thái sau khi thử lại.

- **Dependencies:** FC02, FC05–FC08.
- **File Ownership:** StructureControls, UnifiedFieldForm, FieldShell, rowIdentity, fieldErrors, useFieldValidation, bản sao tài liệu Studio và các form Editor, Term, Options nhận lỗi.
- **Acceptance Criteria:** Dùng UID dòng trong phiên, không dùng vị trí làm danh tính. Thử các layout hợp lệ, lỗi lồng, thêm, nhân đôi, đổi chỗ, xóa và undo. Không tạo UID trong JSON. Thử dữ liệu FAQ ở taxonomy và nội dung dưới Group. Chạy field_controls_matrix_e2e.py để kiểm tra ba layout, bản sao JSON, giới hạn, lỗi trả chậm và bàn phím, cùng autosave_discard_e2e.py để kiểm tra lỗi và thử lại.
- **Rollback:** Trả logic trình bày dòng cũ, giữ nguyên thứ tự đã lưu.

### Slice S10: FC10 · P2 · Tích hợp toàn CMS
- **Dependencies:** FC01–FC09.
- **File Ownership:** Các điểm tích hợp trong bảng trên, FieldSpecEditorCard và các adapter Studio.
- **Acceptance Criteria:** Đối chiếu năm ngữ cảnh, các form dùng chung và form viết tay liên quan trong Settings, Commerce, plugin. Ghi danh mục từng ngoại lệ, chủ sở hữu và lý do. Duy trì quyền, dịch, nhãn trái, grid, lưu riêng từng host, quy tắc secret và dữ liệu cũ. Luồng đã dùng chung phải có smoke test từ FC01.
- **Rollback:** Hoàn tác theo điểm tích hợp, tránh áp dụng CSS toàn cục. Giữ export tương thích đến khi không còn consumer.

### Slice S11: FC11 · P2 · Kiểm chứng và chuẩn hóa
- **Dependencies:** FC10.
- **File Ownership:** Kiểm thử, bản dịch, Style A và báo cáo xác minh.
- **Acceptance Criteria:** Không còn lỗi cắt, chồng, mất focus, mất dữ liệu hoặc vi phạm quyền trong ma trận bắt buộc. Tất cả kết quả có SHA, nguồn bằng chứng và trường hợp chưa chạy. Chỉ cập nhật trạng thái sau kiểm chứng.
- **Rollback:** Chặn tích hợp khi có lỗi nghiêm trọng. Hoàn tác ngược các slice phụ thuộc hoặc toàn bộ PR, không cần khôi phục DB.

### Verification Plan

**Ma trận sau khi triển khai.** Xem [phạm vi đã chạy và các giới hạn](../verification/field-controls.md).

| Nhóm | Điều kiện đạt |
| --- | --- |
| Danh mục | So tập ID và tổ hợp 27/27 loại và 37/37 biến thể theo E. So khớp capability thực tế. Khi catalog thay đổi, báo chênh lệch. Với từng loại lưu dữ liệu, thử nhập, lưu, mở lại và so sánh theo chuẩn hóa của CMS. Với ba kiểu UI, kiểm tra không phát sinh giá trị. | Đếm `tab` trong schema tương thích, xác minh không có thanh tab của field trong block và vẫn có ở form Admin khai báo tab.
| Hình học | Đo vùng field 240, 251, 281, 307, 319, 320, 333, 433, 559, 560 và 723 px. Thử cửa sổ 1440×900, 1024×768, 768×900, 390×844 và 320×568 theo màn hình được hỗ trợ. Phân biệt thiết bị Preview với chiều rộng thật của bảng chỉnh sửa. Kiểm tra tràn, giao nhau và `elementFromPoint` tại nút, không dùng forced click. |
| Tương tác | Mỗi thẻ và nhóm dùng được bằng bàn phím, con trỏ và cảm ứng. Thử Escape, Tab/Shift+Tab, mũi tên, IME, focus sau lỗi, phóng to 200% và đọc tên, mô tả, giá trị bằng công cụ trợ năng. Ảnh chụp không thay thế thử chức năng. | Cuộn đến cuối block, thử quay lại bằng header và focus trường lỗi. Mở dropdown với 0, 1, 12 và tối đa số mục cho phép ở 240 và 307 px. Kiểm tra trạng thái đóng vẫn gọn, kết quả không bị header hoặc thanh lưu che.
| Nội dung và quyền | Fixture tiếng Việt/Anh, giá trị trống và dài, trường ẩn, disabled, chỉ đọc, khóa cấu trúc, điều kiện, quyền hạn chế, thiếu plugin, bản nháp và lưu tức thì. Thử 401, 412, lỗi mạng, phản hồi cũ và không phát tán secret theo B. Thử lỗi trả trễ theo D. |
| Hồi quy | Giữ điều hướng Admin, menu, picker, TinyMCE, icon, metadata, Gallery, thiết lập site, block editor, template và taxonomy. Đo hiệu năng trước/sau, kiểm tra không mất dữ liệu khi không chỉnh giá trị. Không chạy bài ghi lên demo dùng chung. |

**Tầng 0** giữa các slice theo quy trình dự án, chưa build binary hay chạy test giữa chừng.

```bash
python3 cms/scripts/run-tests.py --check
npm --prefix cms/admin run typecheck
```

**Tầng 1** trên feature worktree sau khi hoàn tất, đồng bộ main một lần trước đợt kiểm chứng. Biến `BINARY` và `ARTIFACTS` chỉ tới binary kiểm thử và thư mục bằng chứng riêng. Khi chỉ sửa Admin có thể dùng debug main cùng phiên bản backend, nạp index và asset của nhánh qua Playwright trên site tạm. Mỗi kịch bản dùng binary tạo site tạm. Ma trận đối chiếu danh sách loại field từ API thật trước khi thử giao diện với dữ liệu mô phỏng trên cổng Vite riêng. Dùng bài kiểm thử vùng template cho Studio vì `studio_ux_polish_e2e.py` còn yêu cầu `selection.revision_id` của API theme cũ. Bài vùng template không kiểm tra cài đặt theme đời cũ.

```bash
python3 cms/scripts/check-tier1-fast.py
npm --prefix cms/admin run build
npm --prefix cms/admin run test:fields
npm --prefix cms/admin run test:studio-ux
npm --prefix cms/admin run test:studio-components
npm --prefix cms/admin run test:media-preview
npm --prefix cms/admin run test:nav
python3 cms/scripts/run-tests.py --changed
python3 cms/scripts/field_controls_and_models_ux_e2e.py --binary "$BINARY" --artifact-dir "$ARTIFACTS/models"
python3 cms/scripts/studio_template_regions_e2e.py --binary "$BINARY" --artifacts "$ARTIFACTS/studio"
python3 cms/scripts/field_controls_matrix_e2e.py --binary "$BINARY" --artifact-dir "$ARTIFACTS/fields"
python3 cms/scripts/autosave_discard_e2e.py --binary "$BINARY"
python3 cms/scripts/tinymce_editor_e2e.py --binary "$BINARY" --artifacts "$ARTIFACTS/richtext"
git diff --check
```

**Tầng 2** theo lịch gom tính năng hoặc yêu cầu riêng, `python3 cms/scripts/run-tests.py --group all --release` chỉ bao phủ Rust. Ghi riêng kết quả Admin, trình duyệt và những mục chưa chạy. Không đóng gói hoặc phát hành trong kế hoạch này.

## FC10 · Bảng tích hợp và ngoại lệ

Tất cả đường dẫn giao diện bên dưới tính từ `cms/admin/src/`. Danh mục khả dụng do `FieldContext::supports_type` và schema hiệu lực trên máy chủ quyết định. Mỗi nơi giữ cách tải, quyền và thao tác lưu của chính nó. Không chuyển cấu hình thành Theme Options mới.

| Ngữ cảnh | Chủ sở hữu và điểm lưu | Phần dùng chung và lý do giữ ngoại lệ |
| --- | --- | --- |
| Block | `builder/BuilderInspector`, `studio/StudioWorkspace`, `studio/studioHeaderActions` và `features/revisions/useStudioMode2Actions` | 27 loại. Block dùng một luồng cuộn, không vẽ tab. Khóa theo node và locale. Các giá trị responsive thuộc block. Entry theo quy trình nháp và xuất bản, template và part theo cơ chế lưu trực tiếp. |
| Nội dung | `features/editor/PanelFieldSliceForm`, `SingleEditWorkspace`, `features/revisions/useEntryAutosave` | 26 loại. Giữ TinyMCE và trường body có marker, quyền theo trường hiệu lực, thao tác xóa giá trị, thứ tự panel và lưu nháp theo loại bài. |
| Danh mục | `features/taxonomy/TermMetaFieldGroups`, `TermEditPage` | 26 loại. Giữ ngôn ngữ, nhóm thu gọn, điều kiện và token phiên bản schema khi tạo hoặc sửa. |
| Tùy chọn | `features/options-pages/CustomOptionsPageView`, `studio/StudioOptionsPanel`, `StudioIdentityAndContactPanel`, `useStudioOptionsState`, `features/shared/OwnerOptionsForm` cho theme | 27 loại theo capability. Giữ bản dịch, giá trị kế thừa và khóa trường chung. Admin dùng grid theo chiều rộng nhóm, căn nhãn theo từng ô. Sidebar Studio dùng HTML, form Admin dùng editor nội tuyến. Các tab ngoài block vẫn hoạt động. |
| Cấu hình chủ sở hữu | `features/plugins/PluginSettingsTab`, `PluginsPanel`, `features/themes/ThemeFunctionsSection` và `features/shared/OwnerOptionsForm` | 16 loại gồm 3 loại UI và secret chỉ ở cấp đầu. Chỉ nhập thay thế trong ô mật khẩu. Giữ, thay thế và xóa là ba nhánh payload riêng. Không đưa secret vào khôi phục. Tải nhật ký không tải lại bản nháp. |
| Khai báo schema | `features/field-groups/FieldSpecEditorCard` | Giữ tab thiết kế, outline, thao tác sắp xếp và kiểm tra định nghĩa. Nút và vùng nhập theo Admin, tên dài xuống hàng. Đây là công cụ khai báo. |
| Settings | `features/settings/ReadingSettingsPanel`, `MultilingualSettingsPage`, `PermalinkSettingsPage`, `ApiTokensPanel`, `OAuthAppsPanel` | Giữ các form Admin riêng cho lựa chọn trang, locale, đường dẫn và cấp quyền có bước xác nhận. Token chỉ hiển thị khi cấp, không áp dụng lưu nháp FieldSpec. |
| Commerce | `features/commerce/ProductGallerySidebarCard`, `CommerceMoneyInput`, `VariantMatrixEditor`, `CommerceShippingZonesSection`, `CommerceToggleCard` | Thư viện ảnh dùng chung GalleryGrid, giữ MediaPicker và thứ tự ID trên sản phẩm. Tiền, biến thể, vận chuyển và bật tắt module có quy tắc tính, xác nhận và API riêng. |
| Quản lý plugin | `features/plugins/PluginsPanel` | Cài đặt, bật tắt, thực thi và nhật ký là thao tác quản trị. Chỉ cấu hình theo schema dùng form chủ sở hữu. |

Các control nhập liệu dùng widget tại `fields/widgets/` và bảng màu qua context. Giữ export tương thích tại `builder/StudioFieldControls/` cùng adapter soạn HTML mở rộng. Kiểm tra riêng quyền và lưu của host trước khi chuyển thêm form viết tay.
