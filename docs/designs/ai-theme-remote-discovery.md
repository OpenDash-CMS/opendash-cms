# AI Theme Authoring & Remote Discovery

* **Status:** Verified (Tier-2 `--release` [2026-12-12](../verification/2026-12-12-v0-4-0-release-verified.md))
* **Approved By:** Owner
* **Approval Evidence:** Owner chat “duyệt” 2026-12-12, including the five proposed changes
* **Goldfish Review:** design_critic + implementation_readiness, 2026-12-12, 86d82fe6, 4 Major and 1 Nit incorporated
* **Date:** 2026-12-12
* **Author:** Codex / Elephant
* **Feature Branch:** `feat/ai-theme-remote-discovery`
* **Baseline:** `711efef8`
* **Migration:** None. Không thêm dependency runtime hoặc thay đổi định dạng lưu.

## Problem Statement

Agent chỉ có skill và thông tin kết nối có thể xem block đang hoạt động, nhưng khó chọn đúng trường cho một block mới. [Schema hiện hành](../../cms/crates/opendash-core/src/schemas.rs) chấp nhận object chung tại block.fields, khai báo nhóm trường theme và children của node con. [Hướng dẫn từ xa](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md) còn ghi 54 block trong khi danh mục nguồn có 69. Kiểm tra tên hiện tại bỏ sót câu này.

## Goals & Non-Goals

Agent dùng REST v1 hoặc MCP HTTP độc lập để tra cứu, dựng, sửa lỗi và xem trước theme chưa kích hoạt mà không đọc repo. Giữ nhất quán với CLI và schema MCP stdio. Áp dụng [PRD](../product/PRODUCT_REQUIREMENTS.md), [Core](../contracts/CORE_FOUNDATION.md) và [FieldSpec](../contracts/UNIFIED_FIELD_SCHEMA.md). Không thêm block, đổi UI, nới quyền, sửa validator, đổi ABI hay tự kích hoạt theme trên site thật. Không cung cấp API đọc registry riêng của theme chưa kích hoạt. Agent đọc manifest bằng quyền hiện có.

## Proposed Architecture

### P1. Tra cứu chỉ đọc

Sinh DTO thuần Rust từ FieldType, quy tắc ngữ cảnh và [core_field_set_registry](../../cms/crates/opendash-core/src/block_schema/field_sets/mod.rs). Dùng chung cho REST và MCP HTTP. Không đọc giá trị người dùng. REST GET dưới /api/v1, MCP tools tương ứng như sau.

| REST | MCP | Dữ liệu thành công |
| --- | --- | --- |
| /field-types | list_field_types | items gồm id, contexts |
| /field-types/{type} | get_field_type_schema với type | id, contexts (tên context), variants gồm when, constraints, input_schema, value_schema và example (declaration/input/stored). Tách select tĩnh, động, đơn, đa và responsive. Secret chỉ OwnerSettings, default null, không example hay giá trị lưu |
| /field-sets | list_field_sets | items gồm id dạng core/name, title, field_keys |
| /field-sets/core/{key} | get_field_set_schema với id dạng core/name | id, title, fields theo thứ tự gốc gồm mặc định, lựa chọn và điều kiện khi có |
| /schemas/{kind} | resources/read opendash://schemas/{kind} | JSON Schema độc lập cho theme, block, builder, field và field-set |

Danh sách sắp theo id, chi tiết từng mục, không trả mọi schema trong danh sách. Dùng site:read và giữ nguyên guard transport hiện có. Không mở rộng quyền trên tài nguyên cũ. REST 401/403 theo guard, 400 sai đối số, 404 id hợp lệ không có. MCP trả lỗi theo quy ước tools hoặc resources hiện hành. Không echo token hay dữ liệu riêng tư. Chỉ mô tả secret là write-only, không cấp ví dụ giá trị thật. OpenAPI và tools/list mô tả tham số, quyền, output và lỗi. Không làm đổi /blocks hoặc get_block_schema.


### P2. Schema có thể dùng trực tiếp

Dùng Draft 2020-12 với $defs và $ref nội bộ trong từng tài liệu từ schema_json_for_kind. Phân biệt khai báo FieldSpec và giá trị đã lưu. Mô tả key, label, type, defaults, options, validation, conditions, responsive, CSS vars, group và repeater theo kiểu và context. Schema field-set mô tả định nghĩa nhóm và directive dùng nhóm bằng các nhánh riêng. Block.fields phân biệt trường thường và use_field_set. Theme.options, field_groups và block_field_sets dùng đúng kiểu bao ngoài của Rust. Builder.children tham chiếu đệ quy node, props theo block lấy từ /blocks hoặc get_block_schema. Với block chưa active dùng chính block.json và validate_theme. Công bố field và field-set qua CLI và hai danh mục resources MCP.

Validator Rust vẫn quyết định các ràng buộc liên trường, chu trình, tên tham chiếu, context và ngân sách mở rộng. Giữ giới hạn 64 nhóm/theme, sâu 4 và 48 trường mở rộng/nhóm. Không loại gói V1 hợp lệ chỉ vì schema mô tả thiếu. Agent phải validate trước preview.

P2 giữ nguyên toàn bộ kind cũ, thêm fixture hồi quy plugin qua CLI và MCP HTTP/stdio.

### P3. Skill và ví dụ

Cập nhật AI docs, CLI help, Theme Authoring, Theme QA và bộ theme kit phát hành. Thêm hai ví dụ chạy được cho site dịch vụ và cửa hàng, mỗi ví dụ có payload REST và MCP, kết quả mong đợi, scope, cách sửa lỗi, giới hạn upload, cách đọc override và cách dừng trước activate. Bao phủ CPT, menu, media, form, header/footer, theme options, block tùy chỉnh dùng nhóm core, repeater và pattern. Khi host cũ thiếu discovery, dùng catalog hiện có, báo rõ phần không suy ra được và validate. Bỏ số đếm viết tay trong văn xuôi, sinh danh mục từ nguồn và thêm negative fixture bắt trường hợp 54/69 ngoài vùng đánh dấu.

### P4. Nghiệm thu độc lập từ xa

Harness tạo site tạm mới mỗi lần, port riêng và token ngắn hạn. Client chỉ nhận URL, token qua biến môi trường và bản skill đóng gói. Chạy từ thư mục trống, không đọc source, DB, file site hay gọi CLI. Tách harness quản trị khỏi client. Chạy hai ví dụ qua hai transport riêng biệt, binary mẫu nhỏ dưới giới hạn MCP. Dùng quyền ghi hiện hành cho setup, test token chỉ đọc riêng. Kiểm tra discovery → create/fork → batch → lỗi có chủ ý → sửa → validate → seed Blueprint không activate → preview HTML và assets. So sánh theme active trước/sau. Chỉ harness trên site dùng một lần được activate để kiểm tra Studio, sửa một trường, lưu, tải lại và đối chiếu trang công khai. Xóa site tạm kể cả khi lỗi, che token trong log. Ghi kết quả riêng cho client chạy kịch bản và thử nghiệm agent thực sự tự soạn block mới từ brief.

P4 thêm bước harness dùng phiên Admin trên site tạm để đặt và đọc lại Commerce trước khi cấp token. Xác nhận bật cho cửa hàng, tắt cho dịch vụ trước seed. Dừng ca test nếu sai. Client MCP đọc tài nguyên qua read_theme_file và preview_theme_route. Browser QA qua REST chạy riêng và không tính vào bằng chứng MCP độc lập.

## Alternatives Considered

Chỉ bổ sung Markdown dễ triển khai nhưng dễ lệch phiên bản host. Trả toàn bộ registry trong mỗi list_blocks làm tăng payload cho client cũ. Suy ngược từ block đã mở rộng làm mất trường bị pick/omit. Chọn truy vấn chi tiết theo id để hạn chế payload, đổi lại cần thêm lượt gọi.

## Risks & Mitigations

Schema đệ quy có thể tạo vòng khi client tự inline. Dùng $ref và ví dụ có độ sâu hữu hạn. Fixture đối chiếu validator phát hiện schema quá chặt. Chỉ xuất metadata core tĩnh và dùng đúng scope. Preview có thể bị override che, kiểm tra cảnh báo trước khi sửa và không tự reset. Rollback bằng revert feature và dùng skill tương thích host cũ, không cần phục hồi DB.

## Detailed Implementation Plan


### Slice S01 — Core discovery
- **Dependencies:** None
- **File Ownership:** `cms/crates/opendash-core/src/{lib,field_discovery}.rs gồm test nội bộ`
- **Acceptance Criteria:** Đủ kiểu và nhóm theo registry, không trả ví dụ secret.
- **Rollback:** Hoàn tác các slice phụ thuộc trước, sau đó revert checkpoint S01.

Tách module dưới opendash-core cho mô tả type và set. Thêm fixture đối chiếu đủ 28 kiểu và 20 nhóm tại baseline, từng context và thứ tự field.

### Slice S02 — Schema
- **Dependencies:** S01
- **File Ownership:** `cms/crates/opendash-core/src/{schemas.rs,schemas/fields.rs}, cms/crates/opendash-server/src/{cli,cli_dev,mcp/resources,mcp/tools,routes/mcp_http/dispatch,routes/mcp_http/tool_catalog}.rs, cms/scripts/{check-theme-schemas.py,fixtures/theme-schemas/expectations.json}`
- **Acceptance Criteria:** Fixture phân biệt lỗi cú pháp và chu trình, plugin giữ nguyên.
- **Rollback:** Hoàn tác các slice phụ thuộc trước, sau đó revert checkpoint S02.

Tách schema con khỏi schemas.rs, giữ API hàm, cập nhật CLI help, resources HTTP và stdio. Thêm fixture hợp lệ và lỗi cho từng nhánh.

### Slice S03 — REST và MCP HTTP
- **Dependencies:** S02
- **File Ownership:** `cms/crates/opendash-server/src/routes/{api_v1/{mod,field_discovery,openapi},mcp_http/{mod,tool_catalog,dispatch}}.rs và tests/ops/mcp_stdio.rs`
- **Acceptance Criteria:** REST và MCP trả cùng dữ liệu, từ chối thiếu quyền.
- **Rollback:** Hoàn tác các slice phụ thuộc trước, sau đó revert checkpoint S03.

Nối routes/api_v1, OpenAPI, routes/mcp_http/tool_catalog, dispatch và guard. Viết test parity, thiếu quyền, id lạ, payload và tương thích catalog cũ.

### Slice S04 — Skill
- **Dependencies:** S03
- **File Ownership:** `.agents/skills/opendash-theme-authoring/{SKILL.md,references,examples,scripts/sync_contract_check.py}, .agents/skills/opendash-theme-qa/SKILL.md và cms/packages/opendash-theme-kit/pack-plugin.py`
- **Acceptance Criteria:** Kit có cả hai recipe và standalone client, test phát hiện số đếm cũ.
- **Rollback:** Hoàn tác các slice phụ thuộc trước, sau đó revert checkpoint S04.

Cập nhật tài liệu và ví dụ P3, mở rộng sync_contract_check.py, đóng gói và kiểm tra theme kit.

### Slice S05 — E2E
- **Dependencies:** S04
- **File Ownership:** `cms/scripts/remote_theme_e2e.py cùng client thuộc kit ở S04`
- **Acceptance Criteria:** Bốn ca REST/MCP trên hai loại site, kiểm tra scope và Studio theo P4.
- **Rollback:** Hoàn tác các slice phụ thuộc trước, sau đó revert checkpoint S05.

Tái dùng luồng [OAuth E2E](../../cms/scripts/e2e/ecosystem/mcp_theme_oauth_e2e.py) và visual_qa_runner.py, thêm runner REST và client MCP độc lập theo P4. Ghi bằng chứng theo SHA và transport.

### Verification Plan

- Giữa S01–S04 chỉ chạy python3 cms/scripts/run-tests.py --check rồi checkpoint. Cuối S05 sync origin/main một lần, chạy check-tier1-fast.py, run-tests.py --changed, git diff --check và drift report. Bổ sung test mục tiêu nếu --changed bỏ sót.
S02 dùng Python jsonschema==4.23.0 trong venv kiểm thử riêng, chạy Draft202012Validator.check_schema và validate từng fixture offline. Fixture chuẩn phải qua cả Rust và schema, lỗi cấu trúc phải trượt cả hai, chu trình nhóm hợp cú pháp qua schema và bị Rust từ chối. Ghi hai kết quả mong đợi cho mỗi fixture. Python mặc định trên máy hiện thiếu jsonschema.

- So sánh JSON sau khi bóc envelope REST/MCP và CLI/resources cho các schema chung. Kiểm tra $ref nội bộ phân giải được, trường sai kiểu, directive thiếu id, node con thiếu block_id, group/repeater, override mặc định, chu trình, quyền thiếu và secret. Chạy validator Rust trên ví dụ chuẩn và hai theme tích hợp.
- Đạt khi cả 4 tổ hợp P4 có nội dung seed đúng, không đổi active khi preview, không mất markup sau vòng Studio. QA ở 1440/1024/390/320, không tràn, lỗi JS/CSP, ảnh hỏng hoặc tải ngoài dự kiến. Kiểm tra Commerce bật cho cửa hàng và tắt cho dịch vụ. Báo riêng bằng chứng agent độc lập, không suy từ script. Ghi NOT RUN nếu thiếu điều kiện. Một PR sau duyệt, không tự merge.
