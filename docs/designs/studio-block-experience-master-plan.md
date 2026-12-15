# OpenDash Studio Block Experience Master Plan

**Status:** Draft
**Date:** 2026-12-15
**Author:** Codex
**Baseline:** `535cb710` · BX01–BX12 · BuilderDocument V1 · 0 migration · 0 dependency mới

## Mục tiêu và ranh giới

Người biên tập có thể chọn Row 7/5, đổi khoảng cách trên điện thoại và xem đúng kết quả sau khi lưu. Khi thêm block, họ tìm được thành phần phù hợp với vị trí đang sửa mà không phải duyệt toàn bộ catalog. Theme mới cần giữ được hành vi này cả với block do khách hàng chèn sau khi bàn giao.

| Đợt | Ưu tiên | Kết quả cần bàn giao |
| --- | --- | --- |
| BX01–BX04 | P0 | Sửa lỗi bố cục, xử lý các lựa chọn xung đột và thu gọn Spacing. |
| BX05–BX09 | P1 | Chuẩn hóa sáu block Layout, điều hướng Add block, chọn mẫu Row, icon, tìm kiếm và lịch sử. |
| BX10–BX12 | P1 / P2 | Kiểm kê toàn bộ Core, sửa các vấn đề thuộc phạm vi, cập nhật hướng dẫn theme và tự động hóa nghiệm thu. |

Thực hiện đủ ba đợt. Mã BX tương ứng một đối một với Slice S trong kế hoạch. Thứ tự ưu tiên dùng để xử lý rủi ro. Mỗi slice bổ sung ca kiểm thử liên quan, BX12 tổng hợp và chạy nghiệm thu cuối. Bản nháp cần qua Goldfish và Owner trước khi sửa mã.

- Tôn trọng [Core Foundation](../contracts/CORE_FOUNDATION.md), [Unified Field Schema](../contracts/UNIFIED_FIELD_SCHEMA.md), [Admin Style A](../contracts/ADMIN_UI_STYLE_A.md), [Field Controls](field-controls-master-plan.md) và [container theo token](section-container-tokens.md).
- Giữ ID, key, kiểu dữ liệu, đơn vị, giá trị mặc định, preset key, category lưu trong schema, hợp đồng REST/MCP, Blueprint, quyền sửa, giới hạn và dữ liệu cũ. Không tự ghi lại tài liệu khi mở, đổi thiết bị, lọc, ẩn field hay đóng nhóm. Không thêm Theme Options, tab Content/Style hoặc trình Commerce layouts.
- Dùng chung renderer cho Preview và Frontend. Giữ cấu trúc marker, node scope, CSS theo node, CSP và Tailwind đã biên dịch. Không chỉnh tay CSS sinh tự động. Không mở rộng quy tắc cha/con, ngữ cảnh hay quyền bằng giao diện.
- CMS giữ mã, fixture tổng hợp và kết quả đã loại dữ liệu riêng. Skills giữ hướng dẫn tái sử dụng. Theme Studio giữ mã theme, bằng chứng, dữ liệu và lịch sử dự án nội bộ. Không đổi DB, phiên bản, tag, bản phát hành hay triển khai Panel.

## Dữ kiện và cách tái hiện

Mốc trên có 99 block Core. 17 có cả Padding và Margin, 12 chỉ Padding, 17 chỉ Margin và 53 không có hai field này. Hai control mở sẵn của Tabs chiếm khoảng 340 px. Trong mẫu 7 tài liệu tùy chỉnh có 201 node, 19 node đặt Gap và không node nào đặt trực tiếp Padding hoặc Margin. Đây là mẫu quan sát, không phải lý do xóa field khỏi schema.

Ở gốc một template sản phẩm, danh sách hiển thị 90 thẻ và 20 nút mẫu, gồm 39 thẻ Interactive. Vùng cuộn cao 9.482 px trong khung 728 px. Đây là số đo tham chiếu, số thẻ thực tế phụ thuộc context và registry. Đo lại trên cùng fixture và cùng viewport trước/sau.

Các lỗi bên dưới đã được tái hiện bằng Preview ở 1440, 820, 390 px, cao 900 px. Đo riêng khi có và khi tắt stylesheet theme trong trình duyệt. Thí nghiệm tắt CSS dùng để khoanh vùng nguyên nhân. Tiêu chí cuối yêu cầu bật CSS bình thường, lưu và mở lại trên fixture độc lập. Dùng sai số 1 CSS px cho kích thước do làm tròn, kiểm cả tọa độ và computed style.

## Detailed Implementation Plan

### Slice S01 — BX01 · Row và Column giữ đúng lưới

- **Dependencies:** Baseline và đặc tả được duyệt.
- **File Ownership:** `cms/crates/opendash-engine/src/page/{blocks_layout,blocks_layout_grid}.rs`, `page/tests/m6_s05_tests/`, CSS công khai của Admin nếu cần.
- **Acceptance Criteria:** Trong lưới 12 phần rộng 1440 px, gap 24 px, cột 8/4 rộng 952/464 px. Đổi margin-top cột đầu từ 16 sang 13 px vẫn giữ 952 px thay vì 98 px. Giữ span, row span, order, sticky, z-index và marker trên đúng grid item dù dùng preset hay px tùy chỉnh. Kiểm tra cả margin âm, hai cạnh ngang và lồng Row.
- **Rollback:** Hoàn nguyên thay đổi renderer và CSS liên quan. Không đổi AST hay thêm lớp bọc phụ thuộc giá trị.

Với `stack_below=none`, giữ grid và bỏ tác dụng của `reverse_mobile` khi không xếp dọc. Hai cột bằng nhau vẫn là hai cột. Desktop 3, tablet bỏ trống, mobile 1 cho 3/3/1. Span desktop 8/4, mobile 12/12 cho 8/4 ở cả desktop và tablet. Giữ quy tắc cũ của md/lg với giá trị mobile/tablet tường minh, trường hợp bỏ trống và dữ liệu cũ suy ra layout_mode. Thử cả scalar và object.

### Slice S02 — BX02 · Gap và khoảng cách responsive

- **Dependencies:** BX01.
- **File Ownership:** `cms/crates/opendash-engine/src/page/{blocks_layout,blocks_layout_grid,blocks_section,blocks_layout_surface,scoped_css}.rs`, manifest Stack và CSS công khai nếu cần.
- **Acceptance Criteria:** Stack nhận đúng 28/16/8 và 32/28/8 px, giữ 32/16/8 px, 0 px và kế thừa. Tận dụng cơ chế biến CSS theo breakpoint của Row khi không có class tương ứng. Section mức Medium giữ 64/64/48 px khi chưa đặt padding. Chỉ đặt top mobile 20 px cho top 64/64/20 và bottom 64/64/48. Đặt riêng padding ngang 16 px giữ nhịp dọc. Zero tường minh chỉ ghi đè cạnh nhận giá trị. Kiểm tra cả preset, px lẻ và token gutter.
- **Rollback:** Đảo phần phát CSS và mapping biến CSS cùng nhau. Không chuyển đổi giá trị đã lưu.

Quy tắc theo từng cạnh, từ desktop xuống tablet rồi mobile. Ưu tiên giá trị tường minh ở thiết bị hiện tại, tiếp theo là giá trị kế thừa đã đặt cho cạnh đó, cuối cùng là mặc định của Section tại breakpoint đó. Không để cấu hình màn hình nhỏ thay đổi màn hình lớn. Không suy đoán số 0 cũ là chưa đặt.

### Slice S03 — BX03 · Field hợp lệ theo ngữ cảnh

- **Dependencies:** BX01–BX02.
- **File Ownership:** `cms/admin/src/builder/BuilderInspector.tsx`, `builder/document/`, `studio/studioTemplatePolicy.ts`, `blocks_section.rs` và test tương ứng.
- **Acceptance Criteria:** Chỉ hiện Column Span khi Row cha thực sự dùng grid 12, kể cả trường hợp mode suy ra từ dữ liệu cũ. Chỉ hiện Columns trong mode chia đều. Khi Never, ẩn Reverse Order và giữ giá trị cũ. Chỉ hiện Sticky Offset nếu Sticky. Lọc tag theo policy, chỉ cho Header/Footer tại part gốc tương ứng. Giải thích giới hạn cho người dùng bàn phím. Đổi qua lại vẫn giữ giá trị, undo/redo và validation chính xác.
- **Rollback:** Hoàn nguyên điều kiện Inspector và cách giải quyết chiều cao cùng nhau.

Section có một bộ chọn chiều cao Auto / Minimum / Full screen ánh xạ về `full_screen` và `min_height`. Khi cả hai đã đặt, Full screen ưu tiên, giữ tối thiểu một màn hình và cho phép nội dung cao hơn. Với viewport 900 px và min 208 px phải cao ít nhất 900 px. Khi chọn Minimum trở lại, phục hồi trường responsive. Chỉ xóa min khi chủ động chọn Auto, gói thay đổi vào một thao tác Undo. Không sửa document cũ khi tải. Ghi rõ thay đổi hiển thị có thể xảy ra với dữ liệu xung đột.

### Slice S04 — BX04 · Spacing gọn theo mặc định

- **Dependencies:** BX02–BX03.
- **File Ownership:** `cms/admin/src/fields/{UnifiedFieldForm.tsx,controls/SpacingControl.tsx,widgets/spacing.tsx,widgets/shared.tsx}`, Inspector và test field.
- **Acceptance Criteria:** Studio gom Padding và Margin hiện có vào một dòng Spacing thu gọn, tối đa 44 px ở sidebar 320 px khi mặc định. Tabs chỉ hiện một dòng sau ARIA Label. Section không lồng hai nhóm hoặc gọi nhóm này là Gap. Block có một field chỉ hiện field đó, block không có thì không hiện nhóm. Gap của Row và Stack vẫn riêng. Tóm tắt giá trị, trạng thái kế thừa và dấu hiệu cấu hình thiết bị khác. Mở nhóm có lỗi và đưa focus tới lỗi.
- **Rollback:** Khôi phục cách trình bày cũ và giữ nguyên cấu trúc spacing.

Khi mở, mỗi field có giá trị, nút liên kết cạnh, preset hoặc nhập px, chỉnh ngang/dọc và bốn cạnh khi cần. Chỉ ghi cạnh thực sự thay đổi. Nếu các cạnh khác nhau, hiển thị trạng thái hỗn hợp. Bấm liên kết chưa được tự san bằng giá trị. Cho đặt lại cạnh hoặc thiết bị, giữ các breakpoint khác. Tôn trọng giới hạn và margin âm. Nút có nhãn truy cập, dùng được bằng phím, không tràn ở 280/320/375 px. Chỉ thay UX trong Inspector. Kiểm chứng Admin khác vẫn hoạt động với widget dùng chung.

### Slice S05 — BX05 · Sáu block Layout

- **Dependencies:** BX03–BX04.
- **File Ownership:** `cms/admin/src/builder/`, `cms/admin/src/fields/`, `cms/crates/opendash-server/src/builtin_blocks/{section,row,column,stack,divider,spacer}/block.json` nếu thật sự cần metadata.
- **Acceptance Criteria:** Mỗi block có một luồng cuộn, header sticky, tên tiếng Anh và custom label. Đưa trường thường dùng lên đầu theo bảng. Kiểm tra thao tác trên cả template và nội dung, giữ trạng thái focus sau cập nhật. Không làm mất field đã đặt hay phá điều kiện của theme/plugin.
- **Rollback:** Gỡ mapping trình bày, quay lại thứ tự schema. Không đổi key.

| Block | Hiện trực tiếp | Phần bổ sung |
| --- | --- | --- |
| Section | Width, Height | Background, nhịp dọc và Spacing, Border, hiệu ứng, tag hợp lệ. Giữ khác biệt Full Width và Full Bleed, bảo toàn gutter. |
| Row | Mode, Columns nếu chia đều, Gap, Stack below | Căn dọc, đảo khi xếp, chiều cao hàng. Chỉ đề nghị căn ngang khi có khoảng trống hữu dụng. |
| Column | Span hợp lệ, căn nội dung | Row Span, Order, nền, sticky, lớp hiển thị và Spacing. |
| Stack | Direction, Gap, Align, Justify, Wrap | Max width, căn giữa, nền, lớp hiển thị và Spacing. |
| Divider | Kiểu nét, dày, rộng, căn, màu | Margin khi cần. Giữ nét đứt 3 px và rộng 50/75/100%. |
| Spacer | Height | Một control responsive, giữ 64/40/16 px. |

### Slice S06 — BX06 · Danh mục theo mục đích

- **Dependencies:** BX05.
- **File Ownership:** `cms/admin/src/studio/StudioBlockCatalog.tsx`, module ánh xạ và test cạnh component, i18n.
- **Acceptance Criteria:** Ánh xạ sau bước lọc theo context. Các nhóm giao diện gồm Layout, Basic Content, Media, Navigation, Dynamic Content, Interactive, Marketing, Products, Cart & Checkout, Customer Account, Template, Theme Blocks và Plugin Blocks. Mỗi block phù hợp có một nhóm chính, không bỏ sót block mới. Dựa vào nguồn khai báo và ID, có fallback theo category với nguồn chưa biết. Bỏ nhóm rỗng, số lượng khớp số thẻ hiển thị. Không tính preset là block.
- **Rollback:** Dùng lại bảy category cũ ở UI. Giữ nguyên registry và API.

Ví dụ Product Gallery, Buy Box, Related Products vào Products. Menu và Breadcrumbs vào Navigation. Ưu tiên đúng ngữ cảnh khi thêm vào template, loop item, Row, Tabs hoặc vùng bài viết. Giữ quy tắc loại trừ, giải thích trạng thái disabled, khóa tổ tiên, policy, giới hạn và cơ chế tự bọc block hợp lệ của `insertVisualBlock`.

### Slice S07 — BX07 · Giao diện Add block

- **Dependencies:** BX06.
- **File Ownership:** `cms/admin/src/studio/{StudioBlockCatalog,StudioBlockWireframe}.tsx`, `cms/admin/src/builder/BuilderEditorCore.tsx`, test component.
- **Acceptance Criteria:** Tìm kiếm sticky, nhóm gập với số lượng, chỉ mở nhóm liên quan ban đầu. Thẻ gọn gồm icon và tên, ID kỹ thuật ở tooltip hoặc chi tiết. Giữ lối vào Patterns và Media. Không vẽ toàn bộ wireframe và nút mẫu trong danh sách. Không tràn ngang, không che thanh lưu. Khi đóng tìm kiếm hoặc quay lại từ preset, khôi phục vị trí và focus. Hỗ trợ Tab, Enter/Space, Escape và trình đọc màn hình.
- **Rollback:** Khôi phục component cũ với cùng hàm chèn.

Đo trên cùng fixture, sidebar 320 px. Mục tiêu giảm ít nhất 60% chiều dài cuộn ban đầu so với phiên bản trước với cùng catalog. Chỉ tính sau khi tải xong, không có từ khóa và chưa có lịch sử. Không chạy mô phỏng chèn hai lần cho cùng ứng viên trong một lần render. Luôn kiểm tra lại quyền và cấu trúc trên tài liệu mới nhất khi thực sự chèn.

### Slice S08 — BX08 · Bộ chọn mẫu Row

- **Dependencies:** BX07.
- **File Ownership:** `cms/admin/src/studio/`, `cms/admin/src/builder/document/{visual_insertion,clipboard_and_insert}.ts` và test cấu trúc.
- **Acceptance Criteria:** Chọn Row mở bảng con với sơ đồ theo tỉ lệ và chú thích. Giữ đường chèn Row mặc định. Lấy mẫu từ schema gồm 1, 2, 3 cột bằng nhau và 8/4, 4/8, 7/5, 5/7, 6/6. Phân biệt chế độ hai cột bằng nhau và lưới 6/6. Hỗ trợ preset mới qua fallback nhãn. Các block khác có preset vẫn chọn được. Hủy không tạo node, chọn sinh đúng props, ID duy nhất và children, một Undo khôi phục toàn bộ. Đánh giá giới hạn cho từng mẫu.
- **Rollback:** Trả lựa chọn preset về danh sách cũ, không thay đổi dữ liệu mẫu.

### Slice S09 — BX09 · Icon, tìm kiếm và gần đây

- **Dependencies:** BX06–BX08.
- **File Ownership:** `cms/admin/src/studio/`, client icon registry hiện có, i18n và test Admin.
- **Acceptance Criteria:** Sáu block Layout có icon phân biệt, lấy từ registry tin cậy với fallback an toàn. Không chèn SVG tùy ý. Tìm tên tiếng Anh, ID, tên preset và bí danh tiếng Việt có hoặc không dấu, gồm đ/d. Thử “hàng”, “cot”, “khoảng cách”, “sản phẩm”, “7 / 5”. Kết quả theo ngữ cảnh và không trùng. Gần đây tối đa 6 ID sau chèn thành công, loại trùng, lọc lại theo quyền, site, người dùng, theme và vị trí. Chuyển site/tài khoản không lộ lịch sử. Không lưu props, nội dung hay token. Nếu bộ nhớ không dùng được, chèn vẫn hoạt động.
- **Rollback:** Tắt lịch sử, bí danh và mapping icon riêng, giữ đường tìm kiếm chuẩn.

### Slice S10 — BX10 · Kiểm kê 99 Core Block

- **Dependencies:** BX01–BX09.
- **File Ownership:** `cms/scripts/`, fixture tổng hợp, `docs/verification/studio-block-experience.md` và các module trình bày bị ảnh hưởng.
- **Acceptance Criteria:** Sinh bảng từ catalog đã mở rộng field set, đối chiếu đủ ID Core theo SHA. Ghi riêng thay đổi số lượng so với 99. Mỗi dòng có ID, nhóm, context, trường chính/phụ, điều kiện, responsive, spacing, nơi tiêu thụ khi render, vấn đề, hành động và mức kiểm chứng. Tách marker accordion và field nhập, kiểm tra nested field, key trùng, thiếu consumer, default không hợp lệ, điều kiện mồ côi, control bị ẩn sai. Phân biệt tự động, kiểm tra thủ công và chưa thử. Xử lý lỗi thuộc BX01–BX09, ghi riêng phát hiện cần đổi hợp đồng. Không xóa field chỉ vì ít dùng.
- **Rollback:** Hoàn nguyên mapping và báo cáo phát sinh tương ứng. Không di trú dữ liệu.

### Slice S11 — BX11 · Theme và Skills

- **Dependencies:** BX05, BX08, BX10.
- **File Ownership:** Repo Skills, tài liệu Core-first, authoring và QA. Repo Studio nội bộ, stylesheet của theme thử nghiệm và nhật ký. Trong CMS chỉ dùng fixture tổng hợp.
- **Acceptance Criteria:** Thay selector áp đặt layout cho mọi Row/Section bằng selector của vùng cần thiết. Giữ giao diện cũ, không ghi đè bố cục block thêm sau. Thử chèn Row 3 cột và 7/5 trên trang nội dung và sản phẩm, kiểm tra Gap, Padding, Stack, mobile và Undo. Cập nhật quy chuẩn không dùng selector rộng triệt tiêu field Core trong thiết kế, dựng theme và nghiệm thu. Tài liệu công khai dùng ví dụ tổng hợp. Đồng bộ catalog theo quy trình Skills nếu dữ liệu xuất thay đổi.
- **Rollback:** Khôi phục riêng các đoạn CSS đã đổi từ bản sao trước sửa. Hoàn nguyên commit Skills riêng, bảo toàn thay đổi có sẵn và dữ liệu site.

Giữ site Studio dùng chung và binary debug main. Trước merge, kiểm tra độc lập trên fixture CMS và xác minh những gì bản main hiện có hỗ trợ. Sau khi được duyệt merge và cập nhật binary chung, đối chiếu trang thật. Không dùng binary nhánh tính năng cho site Studio.

### Slice S12 — BX12 · Nghiệm thu và chống tái phát

- **Dependencies:** BX01–BX11.
- **File Ownership:** `cms/scripts/e2e/studio/`, tests Engine, Admin, `docs/verification/studio-block-experience.md` và [SITEMAP](SITEMAP.md).
- **Acceptance Criteria:** Tự động hóa các ca lỗi đã tái hiện, chèn/sửa/lưu/mở lại, Preview so với Frontend, thao tác bàn phím và chèn sau bàn giao. Có kiểm thử phủ cả trường hợp bị từ chối. Ghi kết quả riêng cho từng BX, SHA, lệnh, ảnh hoặc số đo, giới hạn và bước cần làm sau merge. Chỉ ghi Verified cho phần đã có bằng chứng.
- **Rollback:** Hoàn nguyên harness hoặc fixture lỗi độc lập. Không dùng việc bỏ test để coi lỗi chưa sửa là đạt.

### Verification Plan

| Nhóm | Cách kiểm tra | Điều kiện đạt |
| --- | --- | --- |
| Engine | Unit test và DOM thực với CSS đã build. Thử 390, 767, 768, 820, 1023, 1024, 1440 px. | Các số đo BX01–BX05 đúng, không tràn ngang, không sinh wrapper làm đổi vị trí grid. |
| Studio | Template, entry và pattern. Sidebar 280/320/375 px, bàn phím, chuột, reset, đổi breakpoint, tìm kiếm, hủy, undo/redo. | Không mất dữ liệu, lỗi và focus có thể tiếp cận. Tám mẫu Row và preset khác chèn đúng, khóa/giới hạn vẫn hiệu lực. |
| Dữ liệu | Mở fixture cũ dạng scalar, object một phần, zero và margin âm. Lưu/mở lại trên site E2E tạm. | Không ghi ngoài ý muốn, không đổi field ẩn. Không phá Blueprint, REST/MCP, bản nháp, phục hồi 401/412 hoặc validation. |
| Theme | Fixture bình thường và fixture mô phỏng selector rộng, kiểm tra khi có CSS theme. | Bộ kiểm tra phát hiện fixture lỗi, fixture đúng vượt qua. Đo lại sản phẩm, nội dung và smoke các trang còn lại ở Studio bằng Preview không lưu. |
| Bàn giao | So sánh catalog Core và Skills, chạy kiểm tra mỗi repo, rà soát dữ liệu riêng. | Báo cáo tách CMS, Skills, Studio và phần chưa chạy. Không đưa tên, đường dẫn, ảnh, URL hoặc dữ liệu nội bộ vào PR công khai. |

Giữa các slice dùng Tầng 0 theo [AGENTS](../../AGENTS.md). Sau đồng bộ main cuối chạy Tầng 1, Admin build, `test:fields`, `test:studio-ux`, `test:studio-components`, E2E mới và các suite liên quan trong [hướng dẫn E2E](../../cms/scripts/e2e/README.md). Rà soát drift trước PR. Hoàn tác theo thứ tự phụ thuộc ngược, không rollback DB. Không ghi nhận kết quả nghiệm thu của bản mới từ binary cũ.
