# Theme Studio Commerce — T06, T07, T08

**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))

**Approved By:** Owner

**Approval Evidence:** 2026-12-13, “Duyệt cả 7 đề xuất và triển khai”.

**Goldfish Review:** design_critic và implementation_readiness, vòng 1 trên 459099e5, xử lý 1 Blocker và 6 Major dưới đây.

**Date:** 2026-12-13

## Mục tiêu và ranh giới

Theo [Master Plan](theme-development-master-plan.md) L29–31, 43–49, cung cấp công cụ nội bộ cho một site Studio và tài liệu authoring trung lập. Giữ một binary main, không khởi chạy site thứ hai trong Studio, không ghi site đang làm, không public catalog hay ảnh QA. Không sửa Core, DB, quyền, JS runtime hoặc API khi hợp đồng có sẵn đủ dùng. Giữ nguyên thay đổi chưa commit và các lệnh QA cũ. Tách CLI bổ sung để không phụ thuộc tệp chưa commit.

## Detailed Implementation Plan

### Slice S01 — T06, ba bộ dữ liệu

- **Dependencies:** Studio local_site.py L18–58, CMS routes/api_v1/blueprint.rs L26–119 và storage/blueprint/{commerce,preflight}.rs. Commerce bật sẵn. Không tự bật hoặc chạm cấu hình Admin.
- **File Ownership:** Studio commerce_lab.py, commerce_fixtures.py, tests/test_commerce_lab.py, docs/commerce-lab.md (nội bộ, không push).
- **Acceptance Criteria:** Ba profile fashion, electronics, furniture sinh Blueprint V1 xác định với slug và SKU tách biệt, tên dài, thiếu ảnh, hết hàng, nhiều SKU, giá giảm, danh mục rỗng và có hàng. Không lấy dữ liệu mẫu từ website thật. Mặc định chỉ sinh dữ liệu hoặc REST dry_run. Ghi qua /api/v1/blueprint/apply chỉ khi chọn apply rõ ràng trên đúng ID đang hoạt động, sau dry run thành công, chỉ create_only. Không upsert vì không có chứng cứ sở hữu và phiên bản. Chỉ dùng apply sau khi chủ động xác nhận site thử, đối chiếu marker, PID, lệnh serve và đường dẫn site trước mỗi POST. Dừng khi đổi site hoặc trùng slug dù SKU khác. Dùng Blueprint để giữ preflight và phân quyền thay vì seed trực tiếp. Token qua biến môi trường, kiểm tra 127.0.0.1:9101, cấm redirect, không lưu bí mật. Không dùng SQL hay API Admin cookie trong CLI.
- **Rollback:** Gỡ module độc lập. Không tự xóa sản phẩm hoặc reset site. Nếu đã apply sử dụng quy trình snapshot/restore Studio.

### Slice S02 — T07, hợp đồng từ xa

- **Dependencies:** S01, REST openapi.rs, mcp_http/tool_catalog.rs và tools_theme.rs, skill theme-authoring.
- **File Ownership:** CMS .agents/skills/opendash-theme-authoring/{SKILL.md,references/commerce-remote.md}, docs/designs/{SITEMAP.md,theme-development-master-plan.md}, Studio commerce_lab.py và commerce_contract.py, tests/test_commerce_contract.py.
- **Acceptance Criteria:** Ma trận REST/HTTP MCP/stdio cho schema, icon, pattern, binding, validate, preview, export và Blueprint, quyền và ví dụ. Đọc tools/list và catalog thật, không suy ra hỗ trợ từ tên. Nêu rõ thao tác chưa có, không tạo tool trùng. Lint AST V1 cục bộ trả đường dẫn blocks[i].children[j], ID và lỗi schema cơ bản, bảo toàn đường dẫn lỗi server, không tuyên bố thay thế validate CMS. Lint phản hồi path, code, id cho thiếu/trùng ID, node lạ và children sai kiểu, ví dụ blocks[0].children[1].id. Giữ details.field_errors trong bộ nhớ. Exit 0 đạt, 1 lỗi hoặc thiếu, 2 sai tham số hoặc môi trường. Lint cho phản hồi sớm trước khi validate trên server. Chỉ đề xuất API mới khi có bằng chứng thiếu.
- **Rollback:** Gỡ tài liệu và CLI mới, không thay hợp đồng cũ.

### Slice S03 — T08, QA 36 trường hợp

- **Dependencies:** S01–S02, Studio local_site.py, routes.json bảy trang, CMS skill theme-qa. Dùng Chromium Playwright, context khách mới, không đọc cookie Admin.
- **File Ownership:** Studio commerce_matrix.py, commerce_lab.py, docs/commerce-lab.md, tests/test_commerce_matrix.py. Không ghi đè commerce_qa.py hoặc thay đổi chưa commit của người khác.
- **Acceptance Criteria:** Home, danh mục, search, sản phẩm, cart, checkout, xác nhận, tài khoản và 404 tại 1440, 1280, 768, 390 px. Dùng URL thật, không theo liên kết ngoài. Đo status, overflow, ảnh lỗi, pageerror/console, Tab và focus thấy được. Chỉ đọc mặc định, opt-in giỏ tạm thêm/đổi/xóa, không đặt đơn. Không có đơn thì ghi rõ chỉ xác minh trạng thái không đơn, luồng thành công NOT RUN. Mỗi ô có kết quả và ảnh hoặc lý do thiếu. Báo cáo riêng tư ngoài Git, không ghi token/PII, thiếu kết quả không được PASS. Không thay quy trình duyệt Home và Panel.
- **Rollback:** Gỡ CLI, bảo toàn bằng chứng riêng tư.

### Quy tắc nghiệm thu QA

CLI riêng giữ nguyên commerce_qa.py và vòng duyệt bảy trang. Lấy ba route đầu theo thứ tự Home, danh mục, sản phẩm. Bổ sung tìm kiếm, cart, checkout, order-received, account và URL không tồn tại. Kiểm URL cuối và dấu hiệu DOM riêng, HTTP 200 trừ 404 phải trả 404. Kiểm checkout rỗng riêng, redirect không tính đạt. Giỏ khách phải khớp tên sản phẩm và tổng trước khi xóa. Chặn mọi ghi ngoài thêm, đổi, xóa giỏ. Tab phải tới phần tử nhìn thấy trong viewport và có chỉ báo focus. Bỏ ảnh nhạy cảm. NOT RUN không tính đạt. Mỗi ô tối đa 60 giây, lưu từng kết quả và thay tiến trình treo trước ô tiếp theo.

### Verification Plan

- Studio chạy unittest discover trên fixture tạm, kiểm tra deterministic, collision, dry run, lỗi và đường dẫn, ngăn ghi/redirect, đủ 36 ô, lỗi keyboard/ảnh/JS/overflow, không đặt hàng. Với site Studio chỉ chạy đọc, không sửa theme, không reset, không restart.
- CMS dùng binary debug main cho E2E trên fixture CMS tạm ngoài Studio, đối chiếu cả ba Blueprint với REST, MCP, lặp lại và trường hợp lỗi. Chạy check-tier1-fast.py, run-tests.py --changed, git diff --check, kiểm tra drift và ghi phần chưa chạy. Một PR CMS cho tài liệu dùng chung, mã riêng tư chỉ để local trong Studio.
