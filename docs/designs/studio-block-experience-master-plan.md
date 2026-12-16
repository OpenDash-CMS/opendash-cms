# OpenDash Studio Block Experience Master Plan

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** 2026-12-16 — Owner duyệt áp dụng cả Q01–Q08, chuyển đặc tả sang Approved và giao Antigravity triển khai trọn BX01–BX12 từ bước 5. Merge và phát hành vẫn cần quyết định riêng.
**Goldfish Review:** 2026-12-16 · một vòng trên `cbe80931`, L1–152 · design_critic theo Feature Spec và implementation_readiness theo Implementation Readiness. 2 Blocker, 8 Major, 1 Nit, gộp thành 8 quyết định đã duyệt. Chưa nghiệm thu mã.
**Date:** 2026-12-15
**Author:** Codex
**Baseline:** `535cb710` · BX01–BX12 · BuilderDocument V1 · 0 migration · 0 dependency mới

## Q01 · Mục tiêu và lựa chọn kỹ thuật

Khách hàng mở một trang đã bàn giao, thêm Row 7/5 bằng sơ đồ, đổi duy nhất khoảng đệm phía trên ở mobile, kiểm tra desktop, lưu và mở lại mà không cần viết CSS. Phần mới phải đúng tỷ lệ, phần đang có và các cạnh chưa sửa vẫn giữ nguyên. Lặp lại trên trang nội dung và sản phẩm, bật CSS theme, bằng chuột và bàn phím. Chỉ đo việc lưu trên fixture biệt lập. Site thật chỉ Preview không lưu, giữ nguyên bản nháp. Không dùng CSS riêng của theme để che lỗi Core hoặc thêm Theme Options. Không coi sidebar ngắn hơn là đủ nếu người dùng không tìm được block.

| Lựa chọn | Phương án đã cân nhắc | Đánh đổi và cách kiểm soát |
|---|---|---|
| Sửa renderer dùng chung | Chuẩn hóa lại AST khi lưu sẽ làm thay đổi dữ liệu cũ và bỏ sót tài liệu chưa mở. | Quy tắc mới có thể đổi giao diện cũ. Đo lại fixture có props xung đột, so sánh Preview và Frontend. |
| Phân nhóm tại Admin | Đổi category trong schema kéo theo đồng bộ plugin, API, MCP và tài liệu cũ. | Kiểm tra độ phủ ID khi registry thay đổi, có nhóm dự phòng, không vượt quyền. |
| Nhóm gập kèm tìm kiếm | Chỉ tìm kiếm đòi hỏi biết trước tên block. Mở hết khiến mẫu Row đẩy các block khác ra xa. | Mở nhóm theo vị trí, duy trì thao tác bàn phím, đo số lần mô phỏng trên tài liệu lớn. |

## Phạm vi triển khai

Người biên tập có thể chọn Row 7/5, đổi khoảng cách trên điện thoại và xem đúng kết quả sau khi lưu. Khi thêm block, họ tìm được thành phần phù hợp với vị trí đang sửa mà không phải duyệt toàn bộ catalog. Theme mới cần giữ được hành vi này cả với block do khách hàng chèn sau khi bàn giao.

| Đợt | Ưu tiên | Kết quả cần bàn giao |
| --- | --- | --- |
| BX01–BX04 | P0 | Sửa lỗi bố cục, xử lý các lựa chọn xung đột và thu gọn Spacing. |
| BX05–BX09 | P1 | Chuẩn hóa sáu block Layout, điều hướng Add block, chọn mẫu Row, icon, tìm kiếm và lịch sử. |
| BX10–BX12 | P1 / P2 | Kiểm kê toàn bộ Core, sửa các vấn đề thuộc phạm vi, cập nhật hướng dẫn theme và tự động hóa nghiệm thu. |

Thực hiện đủ ba đợt. Mã BX tương ứng một đối một với Slice S trong kế hoạch. Thứ tự ưu tiên dùng để xử lý rủi ro. Mỗi slice bổ sung ca kiểm thử liên quan, BX12 tổng hợp và chạy nghiệm thu cuối. Đã hoàn thành bước 1–4. Bắt đầu BX01 trên checkout đã bàn giao. Giữ một PR CMS cho cả 12 slice.

- Tôn trọng [Core Foundation](../contracts/CORE_FOUNDATION.md), [Unified Field Schema](../contracts/UNIFIED_FIELD_SCHEMA.md), [Admin Style A](../contracts/ADMIN_UI_STYLE_A.md), [Field Controls](field-controls-master-plan.md) và [container theo token](section-container-tokens.md).
- Giữ ID, key, kiểu dữ liệu, đơn vị, giá trị mặc định, preset key, category lưu trong schema, hợp đồng REST/MCP, Blueprint, quyền sửa, giới hạn và dữ liệu cũ. Không tự ghi lại tài liệu khi mở, đổi thiết bị, lọc, ẩn field hay đóng nhóm. Không thêm Theme Options, tab Content/Style hoặc trình Commerce layouts.
- Dùng chung renderer cho Preview và Frontend. Giữ cấu trúc marker, node scope, CSS theo node, CSP và Tailwind đã biên dịch. Không chỉnh tay CSS sinh tự động. Không mở rộng quy tắc cha/con, ngữ cảnh hay quyền bằng giao diện.
- CMS giữ mã, fixture tổng hợp và kết quả đã loại dữ liệu riêng. Skills giữ hướng dẫn tái sử dụng. Theme Studio giữ mã theme, bằng chứng, dữ liệu và lịch sử dự án nội bộ. Không đổi DB, phiên bản, tag, bản phát hành hay triển khai Panel.

## Dữ kiện và cách tái hiện

Mốc trên có 99 block Core. 17 có cả Padding và Margin, 12 chỉ Padding, 17 chỉ Margin và 53 không có hai field này. Hai control mở sẵn của Tabs chiếm khoảng 340 px. Trong mẫu 7 tài liệu tùy chỉnh có 201 node, 19 node đặt Gap và không node nào đặt trực tiếp Padding hoặc Margin. Đây là mẫu quan sát, không phải lý do xóa field khỏi schema.

Ở gốc một template sản phẩm, danh sách hiển thị 90 thẻ và 20 nút mẫu, gồm 39 thẻ Interactive. Vùng cuộn cao 9.482 px trong khung 728 px. Đây là số đo tham chiếu, số thẻ thực tế phụ thuộc context và registry. Đo lại trên cùng fixture và cùng viewport trước/sau.

Các lỗi bên dưới đã được tái hiện bằng Preview ở 1440, 820, 390 px, cao 900 px. Đo riêng khi có và khi tắt stylesheet theme trong trình duyệt. Thí nghiệm tắt CSS dùng để khoanh vùng nguyên nhân. Tiêu chí cuối yêu cầu bật CSS bình thường, lưu và mở lại trên fixture độc lập. Dùng sai số 1 CSS px cho kích thước do làm tròn, kiểm cả tọa độ và computed style.

## Detailed Implementation Plan

#### Q07 · Phạm vi tệp và trách nhiệm

Bảng File Ownership trong từng slice ghi đường dẫn tương đối từ gốc CMS. Tệp sửa giữ nguyên phần ngoài phạm vi. Chỉ thêm đường dẫn khi đã ghi rõ lý do phụ thuộc trong kế hoạch. Bộ test có thể được bổ sung từ slice đầu, chạy theo Verification Plan ở cuối. Bảng BX11 chỉ ghi giao diện tích hợp công khai, đường dẫn vận hành riêng nằm trong phụ lục bàn giao.

### Slice S01 — BX01 · Row và Column giữ đúng lưới

- **Dependencies:** Baseline và đặc tả được duyệt.
- **File Ownership:** Q07 · BX01

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Sửa | `cms/crates/opendash-engine/src/page/blocks_layout_grid.rs`, `cms/crates/opendash-engine/src/page/blocks_layout.rs`, `cms/crates/opendash-engine/src/page/scoped_css.rs` | Lưới, phần tử trực tiếp, định vị fallback ở đúng scope |
| Sửa | `cms/admin/src/tailwind-public.css`, `cms/admin/src/tailwind-public-safelist.txt` | Tiện ích responsive và CSS công khai khi cần |
| Sửa | `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/row_grid12_responsive_test.rs`, `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/mod.rs` | Test tỷ lệ, breakpoint, đảo thứ tự và đăng ký test lồng |
| Tạo | `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/layout_spacing_test.rs` | Test margin và padding đồng thời, node con độc lập |

- **Acceptance Criteria:** Trong lưới 12 phần rộng 1440 px, gap 24 px, cột 8/4 rộng 952/464 px. Đổi margin-top cột đầu từ 16 sang 13 px vẫn giữ 952 px thay vì 98 px. Giữ span, row span, order, sticky, z-index và marker trên đúng grid item dù dùng preset hay px tùy chỉnh. Kiểm tra cả margin âm, hai cạnh ngang và lồng Row.
- **Rollback:** Hoàn nguyên thay đổi renderer và CSS liên quan. Không đổi AST hay thêm lớp bọc phụ thuộc giá trị.

Với `stack_below=none`, giữ grid và bỏ tác dụng của `reverse_mobile` khi không xếp dọc. Hai cột bằng nhau vẫn là hai cột. Desktop 3, tablet bỏ trống, mobile 1 cho 3/3/1. Span desktop 8/4, mobile 12/12 cho 8/4 ở cả desktop và tablet. Giữ quy tắc cũ của md/lg với giá trị mobile/tablet tường minh, trường hợp bỏ trống và dữ liệu cũ suy ra layout_mode. Thử cả scalar và object.

#### Q02 · Giữ đúng cột và cô lập CSS

Giữ chính Column làm grid item. Với hai giá trị tùy chỉnh trên cùng phần tử, phát hai tập longhand theo đúng node scope và trường, không ghi đè marker bằng giá trị thứ hai. Với lớp trong, chỉ gắn quy tắc vào đích trực tiếp có chủ sở hữu đúng node. Không dùng selector hậu duệ chung xuyên node. Giữ tương thích marker đơn hiện có. Thử Row 8/4 có vùng grid rộng 1440 px, gap 24, margin-top 13 và padding-left 17 trên cột đầu. Lồng node có margin-top 7 và padding-left 11. Kiểm tra 952/464, vị trí, sticky/order, bốn giá trị độc lập cả sau lưu và khi xóa giá trị cha.

### Slice S02 — BX02 · Gap và khoảng cách responsive

- **Dependencies:** BX01.
- **File Ownership:** Q07 · BX02

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Sửa | `cms/crates/opendash-engine/src/page/blocks_layout.rs`, `cms/crates/opendash-engine/src/page/blocks_layout_grid.rs`, `cms/crates/opendash-engine/src/page/blocks_section.rs`, `cms/crates/opendash-engine/src/page/blocks_layout_surface.rs`, `cms/crates/opendash-engine/src/page/scoped_css.rs`, `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/layout_spacing_test.rs` | Biến Gap của Stack, nhịp dọc theo cạnh, phát CSS và test |
| Sửa | `cms/crates/opendash-template-sec/src/template_sec/policy/block_render.rs` | Đọc kế thừa nếu cần ở hàm extract_spacing_breakpoint_values, kiểm tra tác động tới các consumer khác |

- **Acceptance Criteria:** Stack nhận đúng 28/16/8 và 32/28/8 px, giữ 32/16/8 px, 0 px và kế thừa. Tận dụng cơ chế biến CSS theo breakpoint của Row khi không có class tương ứng. Section mức Medium giữ 64/64/48 px khi chưa đặt padding. Chỉ đặt top mobile 20 px cho top 64/64/20 và bottom 64/64/48. Đặt riêng padding ngang 16 px giữ nhịp dọc. Zero tường minh chỉ ghi đè cạnh nhận giá trị. Kiểm tra cả preset, px lẻ và token gutter.
- **Rollback:** Đảo phần phát CSS và mapping biến CSS cùng nhau. Không chuyển đổi giá trị đã lưu.

Quy tắc theo từng cạnh, từ desktop xuống tablet rồi mobile. Ưu tiên giá trị tường minh ở thiết bị hiện tại, tiếp theo là giá trị kế thừa đã đặt cho cạnh đó, cuối cùng là mặc định của Section tại breakpoint đó. Không để cấu hình màn hình nhỏ thay đổi màn hình lớn. Không suy đoán số 0 cũ là chưa đặt.

### Slice S03 — BX03 · Field hợp lệ theo ngữ cảnh

- **Dependencies:** BX01–BX02.
- **File Ownership:** Q07 · BX03

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Sửa | `cms/crates/opendash-engine/src/page/blocks_section.rs`, `cms/crates/opendash-engine/src/page/tests/m6_s05_tests/layout_spacing_test.rs` | Chiều cao Section và test renderer |
| Sửa | `cms/admin/src/builder/BuilderInspector.tsx`, `cms/admin/src/studio/studioTemplatePolicy.ts`, `cms/admin/scripts/test-studio-components.mjs` | Áp dụng điều kiện theo parent và policy, test chuyển mode |
| Tạo | `cms/admin/src/builder/layoutFieldPolicy.ts` | Suy mode và cập nhật props thuần, không ghi khi đọc |
| Sửa | `cms/l10n/opendash.pot`, `cms/l10n/vi.po`, `cms/scripts/check-i18n-inventory.json` | Nhãn cho BX03–BX09 và danh mục dịch theo công cụ i18n |

- **Acceptance Criteria:** Chỉ hiện Column Span khi Row cha thực sự dùng grid 12, kể cả trường hợp mode suy ra từ dữ liệu cũ. Chỉ hiện Columns trong mode chia đều. Khi Never, ẩn Reverse Order và giữ giá trị cũ. Chỉ hiện Sticky Offset nếu Sticky. Lọc tag theo policy, chỉ cho Header/Footer tại part gốc tương ứng. Giải thích giới hạn cho người dùng bàn phím. Đổi qua lại vẫn giữ giá trị, undo/redo và validation chính xác.
- **Rollback:** Hoàn nguyên điều kiện Inspector và cách giải quyết chiều cao cùng nhau.

Section dùng một bộ chọn Auto / Minimum / Full screen ánh xạ về `full_screen` và `min_height`. Với viewport 900 px và min 208 px, Full screen phải cao ít nhất 900 px. Khi chuyển sang Minimum, tắt Full screen và phục hồi giá trị dương đã lưu. Nếu chưa có giá trị, hủy nhập hoặc rời ô trống trả lại mode cũ. Đổi viewport không đổi mode hay ghi dữ liệu. Kiểm tra Undo trong phiên và mode suy ra khi mở lại.

#### Q03 · Chế độ chiều cao và căn ngang

Ưu tiên full_screen=true, giữ min_height gốc để quay lại. Nếu không bật, chỉ cần một breakpoint có min_height dương thì Minimum, kể cả chỉ mobile. Thiếu hoặc toàn 0 suy ra Auto. Chọn Minimum khi trống chỉ mở ô nhập tạm, chưa ghi AST. Ghi mode Minimum khi xác nhận số dương. Reset/xóa mức dương cuối hoặc xác nhận toàn 0 về Auto. Chọn Auto chủ động bỏ chiều cao tùy chỉnh và tắt Full screen, một Undo phục hồi nguyên bản. Full screen giữ tối thiểu một viewport, không cắt nội dung. Với Row dùng track 1fr lấp đầy vùng ngang, ẩn h_align khi mặc định, giữ giá trị cũ có tóm tắt và đường reset nếu đã lưu khác mặc định. Không đổi căn nội dung Column hay Stack.

### Slice S04 — BX04 · Spacing gọn theo mặc định

- **Dependencies:** BX02–BX03.
- **File Ownership:** Q07 · BX04

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Sửa | `cms/admin/src/fields/UnifiedFieldForm.tsx`, `cms/admin/src/fields/helpers.ts`, `cms/admin/src/fields/controls/SpacingControl.tsx`, `cms/admin/src/fields/widgets/spacing.tsx`, `cms/admin/src/fields/widgets/shared.tsx`, `cms/admin/src/builder/BuilderInspector.tsx` | Tách giá trị thô, nguồn kế thừa, nhóm Spacing, reset, keyboard |
| Tạo | `cms/admin/src/fields/spacingEdges.ts` | Đọc và cập nhật cạnh theo viewport |
| Sửa | `cms/admin/scripts/test-field-engine.mjs`, `cms/admin/scripts/field-control-harness.jsx`, `cms/admin/scripts/field-control-matrix.mjs` | Test field và harness trực quan |

- **Acceptance Criteria:** Studio gom Padding và Margin hiện có vào một dòng Spacing thu gọn, tối đa 44 px ở sidebar 320 px khi mặc định. Tabs chỉ hiện một dòng sau ARIA Label. Section không lồng hai nhóm hoặc gọi nhóm này là Gap. Block có một field chỉ hiện field đó, block không có thì không hiện nhóm. Gap của Row và Stack vẫn riêng. Tóm tắt giá trị, trạng thái kế thừa và dấu hiệu cấu hình thiết bị khác. Mở nhóm có lỗi và đưa focus tới lỗi.
- **Rollback:** Khôi phục cách trình bày cũ và giữ nguyên cấu trúc spacing.

Khi mở, mỗi field có giá trị, nút liên kết cạnh, preset hoặc nhập px, chỉnh ngang/dọc và bốn cạnh khi cần. Chỉ ghi cạnh thực sự thay đổi. Nếu các cạnh khác nhau, hiển thị trạng thái hỗn hợp. Bấm liên kết chưa được tự san bằng giá trị. Cho đặt lại cạnh hoặc thiết bị, giữ các breakpoint khác. Tôn trọng giới hạn và margin âm. Nút có nhãn truy cập, dùng được bằng phím, không tràn ở 280/320/375 px. Chỉ thay UX trong Inspector. Kiểm chứng Admin khác vẫn hoạt động với widget dùng chung.

#### Q04 · Sửa một cạnh chỉ ảnh hưởng cạnh đó

Giữ riêng giá trị thô và giá trị hiển thị kế thừa kèm nguồn. Khi sửa một cạnh, chỉ thay khóa đó trong thiết bị hiện tại. Khi reset một cạnh, xóa khóa, dọn object thiết bị rỗng và chỉ bỏ prop nếu đã hết giá trị. Giữ số 0 tường minh. Giữ dạng cũ nếu không sửa, chỉ chuyển object phẳng thành desktop khi cần thêm breakpoint. Thử trái desktop 16, phải tablet 8, trên mobile 0. Sửa trên mobile thành 20 rồi reset. So sánh chính xác JSON, CSS từng cạnh và Undo trong phiên, sau đó lưu/mở lại để đối chiếu giá trị. Kiểm tra preset và px tùy chỉnh, không làm đổi hành vi host Admin khác.

### Slice S05 — BX05 · Sáu block Layout

- **Dependencies:** BX03–BX04.
- **File Ownership:** Q07 · BX05

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Sửa | `cms/admin/src/builder/BuilderInspector.tsx`, `cms/admin/src/builder/layoutFieldPolicy.ts`, `cms/admin/src/fields/UnifiedFieldForm.tsx` | Thứ tự, nhóm và trạng thái theo loại block trong Inspector |
| Sửa | `cms/admin/scripts/test-studio-components.mjs`, `cms/admin/scripts/test-field-engine.mjs` | Test sáu loại, trạng thái ẩn/hiện và focus |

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
- **File Ownership:** Q07 · BX06

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Tạo | `cms/admin/src/studio/blockCatalogGroups.ts` | Mapping và hàm chọn nhóm đầu tiên |
| Sửa | `cms/admin/src/studio/StudioBlockCatalog.tsx`, `cms/admin/scripts/test-studio-components.mjs` | Lọc theo nguồn, ngữ cảnh, policy và test độ phủ |

- **Acceptance Criteria:** Ánh xạ sau bước lọc theo context. Các nhóm giao diện gồm Layout, Basic Content, Media, Navigation, Dynamic Content, Interactive, Marketing, Products, Cart & Checkout, Customer Account, Template, Theme Blocks và Plugin Blocks. Mỗi block phù hợp có một nhóm chính, không bỏ sót block mới. Dựa vào nguồn khai báo và ID, có fallback theo category với nguồn chưa biết. Bỏ nhóm rỗng, số lượng khớp số thẻ hiển thị. Không tính preset là block.
- **Rollback:** Dùng lại bảy category cũ ở UI. Giữ nguyên registry và API.

Ví dụ Product Gallery, Buy Box, Related Products vào Products. Menu và Breadcrumbs vào Navigation. Ưu tiên đúng ngữ cảnh khi thêm vào template, loop item, Row, Tabs hoặc vùng bài viết. Giữ quy tắc loại trừ, giải thích trạng thái disabled, khóa tổ tiên, policy, giới hạn và cơ chế tự bọc block hợp lệ của `insertVisualBlock`.

#### Q05 · Tìm và chèn đúng block

Lọc theo policy, cha/con và ngữ cảnh trước. Ưu tiên nhóm có lựa chọn hợp lệ ở vị trí chèn hẹp nhất. Row mở Layout và ưu tiên Column, Tabs mở Interactive và ưu tiên Tab Panel, loop item ưu tiên Template nếu hợp lệ, gốc sản phẩm mở Products, entry mở Basic Content, gốc template khác mở Layout. Nếu nhóm đích rỗng, dùng nhóm đầu còn lựa chọn hợp lệ. Tìm kiếm mở nhóm có kết quả, xóa từ khóa khôi phục trạng thái cũ. Row luôn có đường chọn mẫu nếu bất kỳ mẫu nào hợp lệ. Ví dụ ở 510/512 node, Row một cột thêm hai node có thể hợp lệ, mặc định hai cột thêm ba phải bị chặn. Thử với parent hợp lệ, không phát sinh wrapper khác. Nếu tất cả bị chặn, nêu lý do. Một Undo cho mỗi lần chèn.

Bảng ánh xạ theo thứ tự, bỏ tiền tố core/. Đã kiểm tra phủ duy nhất 99 ID trong schema đo ban đầu. Theme và plugin vào nhóm riêng theo nguồn. ID Core mới dùng category cũ để fallback, đồng thời yêu cầu cập nhật kiểm kê.

| Nhóm | SL | ID |
|---|---:|---|
| Layout | 6 | column, divider, row, section, spacer, stack |
| Basic Content | 8 | badge, button, card, heading, html, icon, spec-list, text |
| Media | 5 | banner, embed, gallery, image, video |
| Navigation | 6 | breadcrumbs, language-switcher, menu, search-form, site-brand, toc |
| Dynamic Content | 4 | list, loop-item, search-results, term-list |
| Interactive | 8 | accordion, accordion-item, contact-form, popup, slide, slider, tab-panel, tabs |
| Marketing | 8 | countdown, feature-list, logo-strip, pricing-card, social-follow, social-share, stats, testimonial |
| Products | 19 | product-active-filters, product-add-to-cart, product-attributes, product-buy-box, product-card, product-categories, product-field, product-filters, product-gallery, product-list, product-price, product-quantity, product-rating, product-reviews, product-search, product-sort, product-stock, product-variants, related-products |
| Cart & Checkout | 15 | cart-badge, cart-coupon, cart-items, cart-summary, checkout-address, checkout-contact, checkout-form, checkout-submit, checkout-summary, commerce-condition, mini-cart, order-confirmation, order-tracking, payment-methods, shipping-methods |
| Customer Account | 4 | customer-account, customer-addresses, customer-downloads, customer-orders |
| Template | 16 | archive-description, archive-featured-image, archive-loop, archive-pagination, archive-title, entry-content, entry-excerpt, entry-featured-image, entry-field, entry-meta, entry-nav, entry-related, entry-terms, entry-title, pattern-ref, template-part |

### Slice S07 — BX07 · Giao diện Add block

- **Dependencies:** BX06.
- **File Ownership:** Q07 · BX07

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Sửa | `cms/admin/src/studio/StudioBlockCatalog.tsx`, `cms/admin/src/studio/StudioBlockWireframe.tsx`, `cms/admin/src/builder/BuilderEditorCore.tsx`, `cms/admin/scripts/test-studio-ux.mjs`, `cms/admin/scripts/test-studio-components.mjs` | Danh sách, tìm kiếm sticky, bỏ hình lặp, focus và đo mô phỏng |
| Tạo | `cms/admin/src/studio/blockInsertionChoices.ts` | Mô phỏng có cache giới hạn trong một render |

- **Acceptance Criteria:** Tìm kiếm sticky, nhóm gập với số lượng, chỉ mở nhóm liên quan ban đầu. Thẻ gọn gồm icon và tên, ID kỹ thuật ở tooltip hoặc chi tiết. Giữ lối vào Patterns và Media. Không vẽ toàn bộ wireframe và nút mẫu trong danh sách. Không tràn ngang, không che thanh lưu. Khi đóng tìm kiếm hoặc quay lại từ preset, khôi phục vị trí và focus. Hỗ trợ Tab, Enter/Space, Escape và trình đọc màn hình.
- **Rollback:** Khôi phục component cũ với cùng hàm chèn.

Đo trên cùng fixture, sidebar 320 px. Mục tiêu giảm ít nhất 60% chiều dài cuộn ban đầu so với phiên bản trước với cùng catalog. Chỉ tính sau khi tải xong, không có từ khóa và chưa có lịch sử. Không chạy mô phỏng chèn hai lần cho cùng ứng viên trong một lần render. Luôn kiểm tra lại quyền và cấu trúc trên tài liệu mới nhất khi thực sự chèn.

### Slice S08 — BX08 · Bộ chọn mẫu Row

- **Dependencies:** BX07.
- **File Ownership:** Q07 · BX08

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Tạo | `cms/admin/src/studio/StudioBlockPresets.tsx` | Bảng chọn và sơ đồ theo preset |
| Sửa | `cms/admin/src/studio/StudioBlockCatalog.tsx`, `cms/admin/src/studio/blockInsertionChoices.ts`, `cms/admin/src/builder/document/visual_insertion.ts`, `cms/admin/src/builder/document/clipboard_and_insert.ts`, `cms/admin/scripts/test-studio-ux.mjs`, `cms/admin/scripts/test-studio-components.mjs` | Chọn mặc định hoặc mẫu, kiểm tra giới hạn và một Undo |

- **Acceptance Criteria:** Chọn Row mở bảng con với sơ đồ theo tỉ lệ và chú thích. Giữ đường chèn Row mặc định. Lấy mẫu từ schema gồm 1, 2, 3 cột bằng nhau và 8/4, 4/8, 7/5, 5/7, 6/6. Phân biệt chế độ hai cột bằng nhau và lưới 6/6. Hỗ trợ preset mới qua fallback nhãn. Các block khác có preset vẫn chọn được. Hủy không tạo node, chọn sinh đúng props, ID duy nhất và children, một Undo khôi phục toàn bộ. Đánh giá giới hạn cho từng mẫu.
- **Rollback:** Trả lựa chọn preset về danh sách cũ, không thay đổi dữ liệu mẫu.

### Slice S09 — BX09 · Icon, tìm kiếm và gần đây

- **Dependencies:** BX06–BX08.
- **File Ownership:** Q07 · BX09

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Tạo | `cms/admin/src/studio/blockCatalogSearch.ts`, `cms/admin/src/studio/recentBlocks.ts` | Chuẩn hóa từ khóa, icon fallback và giới hạn lịch sử |
| Sửa | `cms/admin/src/builder/BuilderEditorCore.tsx`, `cms/admin/src/studio/StudioWorkspace.tsx`, `cms/admin/src/studio/StudioCustomizerNav.tsx`, `cms/admin/src/studio/StudioBlockCatalog.tsx`, `cms/admin/scripts/test-studio-components.mjs`, `cms/admin/scripts/test-studio-ux.mjs` | Ghi kết quả đã chèn, quản lý phạm vi phiên và test |

- **Acceptance Criteria:** Sáu block Layout có icon phân biệt, lấy từ registry tin cậy với fallback an toàn. Không chèn SVG tùy ý. Tìm tên tiếng Anh, ID, tên preset và bí danh tiếng Việt có hoặc không dấu, gồm đ/d. Thử “hàng”, “cot”, “khoảng cách”, “sản phẩm”, “7 / 5”. Kết quả theo ngữ cảnh và không trùng. Gần đây tối đa 6 ID sau chèn thành công, loại trùng, lọc lại theo quyền, site, người dùng, theme và vị trí. Chuyển site/tài khoản không lộ lịch sử. Không lưu props, nội dung hay token. Nếu bộ nhớ không dùng được, chèn vẫn hoạt động.
- **Rollback:** Tắt lịch sử, bí danh và mapping icon riêng, giữ đường tìm kiếm chuẩn.

#### Q06 · Gần đây chỉ ghi thao tác thành công

Tại BuilderEditorCore ghi ID block được chọn sau finishInsert trả true, không ghi wrapper, thao tác hủy, lỗi, đổi policy, dán hay di chuyển. Dùng bộ nhớ tạm theo phiên Studio, tối đa sáu ID, mới nhất lên đầu, không lưu props hay token. Xóa khi đổi tài khoản, site, theme, đăng xuất hoặc tải lại. Khi chưa xác định được phạm vi phiên, bỏ qua lịch sử. Kiểm tra lại quyền mỗi lần hiển thị và chèn, không cho kết quả cũ vượt quyền.

### Slice S10 — BX10 · Kiểm kê 99 Core Block

- **Dependencies:** BX01–BX09.
- **File Ownership:** Q07 · BX10

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Tạo | `cms/scripts/check-studio-blocks.py`, `cms/scripts/fixtures/studio-block-consumers.json`, `docs/verification/studio-block-experience.md` | Kiểm kê schema, mapping consumer và báo cáo từng ID |
| Sửa | `cms/admin/scripts/test-studio-components.mjs` | Test thiếu, trùng, fallback và schema không hợp lệ |

- **Acceptance Criteria:** Sinh bảng từ catalog đã mở rộng field set, đối chiếu đủ ID Core theo SHA. Ghi riêng thay đổi số lượng so với 99. Mỗi dòng có ID, nhóm, context, trường chính/phụ, điều kiện, responsive, spacing, nơi tiêu thụ khi render, vấn đề, hành động và mức kiểm chứng. Tách marker accordion và field nhập, kiểm tra nested field, key trùng, thiếu consumer, default không hợp lệ, điều kiện mồ côi, control bị ẩn sai. Phân biệt tự động, kiểm tra thủ công và chưa thử. Xử lý lỗi thuộc BX01–BX09, ghi riêng phát hiện cần đổi hợp đồng. Không xóa field chỉ vì ít dùng.
- **Rollback:** Hoàn nguyên mapping và báo cáo phát sinh tương ứng. Không di trú dữ liệu.

### Slice S11 — BX11 · Theme và Skills

- **Dependencies:** BX05, BX08, BX10.
- **File Ownership:** Q07 · BX11

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Tạo | `cms/scripts/fixtures/studio-block-theme.css` | Ca CSS tổng hợp đúng và sai, chỉ dữ liệu giả |
| Sửa | `docs/verification/studio-block-experience.md` | Ghi kết quả tổng hợp không định danh. Skills và Studio theo phụ lục BX11 |

- **Acceptance Criteria:** Thay selector áp đặt layout cho mọi Row/Section bằng selector của vùng cần thiết. Giữ giao diện cũ, không ghi đè bố cục block thêm sau. Thử chèn Row 3 cột và 7/5 trên trang nội dung và sản phẩm, kiểm tra Gap, Padding, Stack, mobile và Undo. Cập nhật quy chuẩn không dùng selector rộng triệt tiêu field Core trong thiết kế, dựng theme và nghiệm thu. Tài liệu công khai dùng ví dụ tổng hợp. Đồng bộ catalog theo quy trình Skills nếu dữ liệu xuất thay đổi.
- **Rollback:** Khôi phục riêng các đoạn CSS đã đổi từ bản sao trước sửa. Hoàn nguyên commit Skills riêng, bảo toàn thay đổi có sẵn và dữ liệu site.

Giữ site Studio dùng chung và binary debug main. Trước merge, kiểm tra độc lập trên fixture CMS và xác minh những gì bản main hiện có hỗ trợ. Sau khi được duyệt merge và cập nhật binary chung, đối chiếu trang thật. Không dùng binary nhánh tính năng cho site Studio.

### Slice S12 — BX12 · Nghiệm thu và chống tái phát

- **Dependencies:** BX01–BX11.
- **File Ownership:** Q07 · BX12

| Hành động | Đường dẫn | Trách nhiệm |
|---|---|---|
| Tạo | `cms/scripts/e2e/studio/studio_block_experience_e2e.py` | Kịch bản trình duyệt dùng fixture biệt lập |
| Sửa | `docs/verification/studio-block-experience.md`, `docs/designs/SITEMAP.md`, `cms/scripts/e2e/README.md` | Bằng chứng, cách chạy và trạng thái từng BX |

- **Acceptance Criteria:** Tự động hóa các ca lỗi đã tái hiện, chèn/sửa/lưu/mở lại, Preview so với Frontend, thao tác bàn phím và chèn sau bàn giao. Có kiểm thử phủ cả trường hợp bị từ chối. Ghi kết quả riêng cho từng BX, SHA, lệnh, ảnh hoặc số đo, giới hạn và bước cần làm sau merge. Chỉ ghi Verified cho phần đã có bằng chứng.
- **Rollback:** Hoàn nguyên harness hoặc fixture lỗi độc lập. Không dùng việc bỏ test để coi lỗi chưa sửa là đạt.

### Verification Plan

#### Q08 · Tiêu chí đạt và bằng chứng bàn giao

Dùng `cms/contracts/core-catalog.json` từ exporter `theme_catalog`, đối chiếu `blocks[id].schema` đã mở rộng với schema theo ID từ `GET /api/admin/builder/blocks` trên site thử có quyền. So sánh key, loại, mặc định, điều kiện và responsive sau khi bỏ metadata dịch và trạng thái runtime. Tách ID ngoài Core. Fixture consumer ánh xạ ID và đường dẫn field tới file, symbol đọc giá trị, hoặc lý do chỉ dùng ở Studio. Xác minh bằng mã thật và ca render có thay đổi đầu ra. Báo cáo theo cột BX10, ghi SHA và PASS/FAIL/NOT RUN. Thiếu ID, trùng nhóm, consumer chưa giải thích, rò quyền, mất dữ liệu hay lỗi hồi quy thuộc BX đều chặn nghiệm thu. Đánh dấu chưa chạy nếu thiếu bằng chứng, không đổi thành PASS.

Đo gốc template sản phẩm trên fixture tổng hợp có cùng 99 Core, cùng quyền Admin, locale vi, cùng document, theme, font, zoom 100%, viewport 1440 × 900 và vùng cuộn 320 × 728 px. Bắt đầu với lịch sử trống, xóa truy vấn, đợi catalog và font tải xong. Đo trên cùng phần tử cuộn trước/sau bằng `D = max(0, scrollHeight - clientHeight)`. Cần D cũ > 0 và D mới ≤ 0,4 × D cũ, nhóm Products mở sẵn và dùng phím tìm được Row. Trong đợt test cuối, dùng cùng harness để đo bản gốc và bản mới, lưu cả hai số đo. Không lấy số đo của site riêng làm mẫu số. Đếm tối đa một lần mô phỏng cho mỗi cặp (blockId, presetKey) trong một lượt render, kể cả lọc, Media, thẻ và mẫu. Không giữ cache qua render. Khi click, xác minh lại với document và policy mới nhất.

#### Lệnh chạy trong đợt kiểm chứng cuối

Từ gốc CMS feature, đặt BX_BINARY trỏ đến binary vừa build của nhánh. E2E dùng site tạm và cổng riêng. Các tệp mới và suite bên dưới là đầu ra cần triển khai, chưa có ở bản đặc tả.

```bash
python3 cms/scripts/check-tier1-fast.py
npm --prefix cms/admin run build
npm --prefix cms/admin run test:fields
npm --prefix cms/admin run test:studio-ux
npm --prefix cms/admin run test:studio-components
cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --check
python3 cms/scripts/check-studio-blocks.py --check
python3 cms/scripts/run-tests.py --changed
python3 cms/scripts/run-e2e.py --check-imports
python3 cms/scripts/run-e2e.py --suite studio_block_experience --binary "${BX_BINARY:?}"
git diff --check
```

Trong repo Skills, chạy `python3 packages/opendash-theme-kit/check_contract.py --check` và `python3 -m unittest discover -s tests`, kèm kiểm tra README theo phạm vi. Trong Studio chạy `.venv/bin/python studio.py site status`, `.venv/bin/python studio.py resume` và QA theo phụ lục BX11. Báo cáo trước PR tách nhánh thử và phiên bản main đang chạy. Chỉ xác nhận bản mới trên Studio sau khi Owner duyệt merge và cập nhật binary main.

#### Ma trận kiểm thử

| Nhóm | Cách kiểm tra | Điều kiện đạt |
| --- | --- | --- |
| Engine | Unit test và DOM thực với CSS đã build. Thử 390, 767, 768, 820, 1023, 1024, 1440 px. | Các số đo BX01–BX05 đúng, không tràn ngang, không sinh wrapper làm đổi vị trí grid. |
| Studio | Template, entry và pattern. Sidebar 280/320/375 px, bàn phím, chuột, reset, đổi breakpoint, tìm kiếm, hủy, undo/redo. | Không mất dữ liệu, lỗi và focus có thể tiếp cận. Tám mẫu Row và preset khác chèn đúng, khóa/giới hạn vẫn hiệu lực. |
| Dữ liệu | Mở fixture cũ dạng scalar, object một phần, zero và margin âm. Lưu/mở lại trên site E2E tạm. | Không ghi ngoài ý muốn, không đổi field ẩn. Không phá Blueprint, REST/MCP, bản nháp, phục hồi 401/412 hoặc validation. |
| Theme | Fixture bình thường và fixture mô phỏng selector rộng, kiểm tra khi có CSS theme. | Bộ kiểm tra phát hiện fixture lỗi, fixture đúng vượt qua. Đo lại sản phẩm, nội dung và smoke các trang còn lại ở Studio bằng Preview không lưu. |
| Bàn giao | So sánh catalog Core và Skills, chạy kiểm tra mỗi repo, rà soát dữ liệu riêng. | Báo cáo tách CMS, Skills, Studio và phần chưa chạy. Không đưa tên, đường dẫn, ảnh, URL hoặc dữ liệu nội bộ vào PR công khai. |

Giữa các slice dùng Tầng 0 theo [AGENTS](../../AGENTS.md). Sau đồng bộ main cuối chạy Tầng 1, Admin build, `test:fields`, `test:studio-ux`, `test:studio-components`, E2E mới và các suite liên quan trong [hướng dẫn E2E](../../cms/scripts/e2e/README.md). Rà soát drift trước PR. Hoàn tác theo thứ tự phụ thuộc ngược, không rollback DB. Không ghi nhận kết quả nghiệm thu của bản mới từ binary cũ.
