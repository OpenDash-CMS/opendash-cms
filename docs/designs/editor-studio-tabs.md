# Editor và Studio dùng chung nội dung trang

**Author:** Codex
**Date:** 2026-12-13
**Status:** Approved
**Approved By:** Owner
**Approval Evidence:** 2026-12-13, “Ok, mình duyệt thiết kế, chấp nhận cả 3 góp ý. Bạn triển khai và kiểm thử chuyển qua lại giữa Editor và Studio để đảm bảo không mất dữ liệu nhé.”
**Goldfish Review:** design_critic, 1 vòng, 0 Blocker, 2 Major và 1 Nit đã chấp nhận và tích hợp.
**Baseline:** 26fff326

## Overview

Trên Trang và Bài viết hỗ trợ Builder, luôn đặt **HTML | Preview | Edit with Studio ↗** ngay trên Nội dung chính, kể cả khi trống. Editor có hai tab và Studio là chế độ toàn màn hình. Mục thứ ba cùng hàng là nút mở Studio. Giữ Xem trực tiếp riêng để xem trang có theme.

## The Problem

[PanelRegionRenderer](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L262) đổi component khi gặp marker mở. [MixedBodyEditor](../../cms/admin/src/features/editor/MixedBodyEditor.tsx) chỉ cho chọn HTML từng vùng và tạo khung lồng nhau. Trang Liên hệ #29 có 26 block trong ba cụm. Người viết cần thấy chữ theo thứ tự đọc và biết sửa ở đâu.

## Goals

- Thứ tự và vị trí cố định. Mặc định Preview. Nhãn tiếng Việt là HTML, Xem trước, Sửa với Studio.
- HTML cho sửa toàn bộ body bằng chữ đơn cách, xuống dòng mềm, thấy cả JSON, comment mở, tự đóng và đóng. Không tự căn lại mã.
- Preview cho định dạng HTML tự do với TinyMCE. Mỗi block ngoài cùng kể cả Text đứng riêng có một hộp chỉ đọc nền xám nhẹ, chữ xuống dòng như pre-wrap. Chọn và sao chép chữ được. “Xem HTML” chọn nguồn cả cụm. Không hiện khung con hay ô nét đứt.
- Nếu chỉ có block, hiện “Sửa bố cục trong Studio hoặc mở HTML để sửa mã.” Cho đặt con trỏ trước, giữa, sau các hộp để thêm chữ, chỉ hiện dấu chèn khi focus.

### Ví dụ nghiệm thu

```html
<h2>Giới thiệu Gốm Làng Mộc</h2>
<!-- od:core/stack {"id":"cover-inner","props":{}} -->
<!-- od:core/text {"id":"crumb"} -->
<p><a href="/">Trang chủ</a> / Liên hệ</p>
<!-- /od:core/text -->
<!-- od:core/heading {"id":"cover-title","props":{"text":"Liên hệ"}} /-->
<!-- /od:core/stack -->
<p>Chúng tôi chuyên cung cấp các sản phẩm gốm thủ công.</p>
```

```text
 HTML   [Preview]   Edit with Studio ↗
 B  I  U   Liên kết   …
 Giới thiệu Gốm Làng Mộc                 (H2)
 ┌ Studio · Xếp chồng ─────────── Xem HTML ┐
 │ Trang chủ / Liên hệ                     │
 │ Liên hệ                                 │
 └─────────────────────────────────────────┘
 Chúng tôi chuyên cung cấp các sản phẩm gốm thủ công.
```

## Non-Goals

Không thêm nguồn lưu, migration, API, chuyển đổi phá bố cục hoặc sửa frontend public. Giữ Pattern, richtext phụ và loại không hỗ trợ Studio. Đánh đổi là mất sửa inline trong core/text có comment.

## Critical User Journeys (CUJs)

1. **Given** bài trống hoặc HTML thuần **When** nhập trong Preview rồi qua HTML và quay lại **Then** có đủ ba mục, không tự tạo block, lưu chính thức hay xuất bản.
2. **Given** ví dụ trên **When** sửa H2 rồi chọn Xem HTML **Then** chọn đúng cả stack theo offset mới. Sửa props.text hợp lệ rồi về Preview thấy tiêu đề mới. Chỉ sửa đoạn cuối và lưu phải giữ chuỗi stack nguyên vẹn.
3. **Given** hai block ngang hàng và một banner nhiều tầng **When** mở Preview **Then** thấy ba hộp. Nếu banner chứa hai block kia thì chỉ một hộp. Không chạy liên kết hay form trong hộp.
4. **Given** thay đổi chưa lưu **When** mở Studio **Then** giữ Lưu và mở, Bỏ thay đổi và mở, Hủy. Với trang mới phải lưu tạo ID trước. Báo tác động cập nhật trang đã xuất bản. Hủy hoặc lỗi giữ tab và nội dung. Đóng Studio theo cơ chế hiện có và đọc phiên bản mới vào Preview.
5. **Given** comment thiếu đóng, JSON lỗi, ID trùng hoặc đóng lẻ **When** chuyển Preview, lưu, xuất bản hoặc vào Studio **Then** giữ nguồn trong HTML, chỉ rõ vùng lỗi, chặn ghi nguồn lỗi. Cho hủy thay đổi có xác nhận.

## Technical Plan (Architecture)

`content_entries.values_json.body ↔ bản nháp Editor ↔ HTML hoặc Preview`. Giữ content_mode, version, revisions, quyền và chính sách xuất bản. [Studio](../../cms/admin/src/studio/StudioWorkspace.tsx#L570) tiếp tục dùng prepareBodyForStudio và [lưu block](../../cms/crates/opendash-engine/src/storage/builder/read_and_preview/mutate_entry_builder.rs#L209). HTML tự do có thể thành core/text trong bộ nhớ khi mở Studio. Sau khi lưu Studio các comment mới quyết định hộp hiển thị.

- Một component ổn định, không đổi khi gõ marker. HTML cập nhật chuỗi nháp. Dùng parseMixedBody, xử lý diagnostic, opaque và exception giới hạn. Lỗi khi mở đưa về HTML. Không tự bỏ marker. Nếu xóa cả cặp comment làm mất ID cũ, xác nhận danh sách ID bị mất trước khi ghi hoặc rời HTML. Không cho autosave, phím tắt hoặc lưu tổng bỏ qua kiểm tra. Giữ nguồn đang gõ và thay đổi Preview chưa ghép được trong nháp phục hồi của EditorDraftStore theo người dùng, trang, phiên và phiên bản gốc. Không gửi dữ liệu lỗi lên server. Cách ly khi 401, chỉ cho phục hồi sau khi xác minh lại danh tính và quyền. Với 412 giữ cả nháp và phiên bản mới để người dùng xử lý. Không thực thi DOM đã lưu.
- Preview dùng spans gốc. Duyệt con theo thứ tự, lấy plaintext từ HTML đã lọc, core/text.inner, heading.text, nhãn CTA và trường richtext đã biết. Không in JSON, URL ảnh, ID nội bộ hay giá trị binding. Ảnh dùng alt, form dùng nhãn, block động hoặc thiếu schema dùng tên loại. Giữ chữ trùng từ node khác nhau. Chỉ hiển thị chuỗi escape.
- Hộp không sửa trong TinyMCE với token tạm. Khi flush xác minh số lượng, thứ tự, token, ranh giới. Ngăn cắt, kéo, dán, xóa xuyên hộp và undo làm sai cấu trúc. Nếu sai giữ bản phục hồi, không ghi DOM lỗi. Chỉ vá vùng HTML thay đổi trên nguồn gốc, giữ whitespace và comment chưa sửa. Không serialize hộp. Nếu thẻ bao qua biên block không thể chia an toàn thì giữ nguồn và yêu cầu sửa trong HTML. Sau flush tính lại offset trước khi chọn mã.
- Giữ draft khi 401/412, không ghi đè bản mới. Kiểm tra dữ liệu phục hồi từng slot cũ trước khi thay adapter. Nếu không ghép được cho sao chép bản cũ và giữ nguồn chính. Tôn trọng field ACL và HTML policy. Quyền chỉ đọc vẫn xem hai tab, vô hiệu hóa thao tác sửa nếu thiếu quyền.

## Alternatives Considered

Cây lồng nhau khó đọc. Render theme gây nhầm với Xem trực tiếp. Hai nguồn lưu cần đồng bộ phiên bản. Dùng một TinyMCE để giữ chung thanh công cụ, con trỏ và lịch sử hoàn tác. Đổi lại phải kiểm tra ranh giới hộp khi dán, kéo và hoàn tác.

## Non-Functional Requirements

Duyệt cây một lần khi mở Preview. Không đưa nguồn thô vào DOM thực thi. Lọc qua chính sách TinyMCE hiện có. Mũi tên đổi tab, Tab tới nút Studio và Xem HTML, Enter kích hoạt. Focus rõ, lỗi đọc được bằng trình đọc màn hình. Không tràn ngang ở 360px. Rollback bằng hoàn nguyên giao diện.

## Detailed Implementation Plan

### Target Files to Create/Modify

Đường dẫn Admin dưới [cms/admin/src](../../cms/admin/src/). File mới tối đa 600 dòng.

- S01 thêm features/editor/bodyPreview.ts với buildBodyPreview(source, catalog) và collectBlockText(span, source, catalog), mở rộng mixedBodyCodec.ts trả mã lỗi, offset marker và vị trí thẻ mở liên quan. Editor dịch lỗi và chọn dòng cần sửa trong HTML. Giữ phần nguồn chưa phân tích. Kiểm thử JSON sai ở block con có đoạn hợp lệ phía sau. Thêm bodyPreview.test.ts kiểm tra dữ liệu mẫu.
- S02 sửa features/editor/PanelRegionRenderer.tsx, MixedBodyEditor.tsx, mixedBodyProjection.ts và fields/controls/TinyMceEditor.tsx cho ba mục, token, vị trí chèn, chọn nguồn. Cập nhật cms/l10n/opendash.pot và vi.po.
- S03 sửa features/editor/SingleEditWorkspace.tsx, SingleEditBuilderPromptDialog.tsx và EditorDraftStore.ts để nối flush, lưu, khôi phục và mở Studio. Thêm cms/scripts/editor_studio_tabs_e2e.py và docs/verification/editor-studio-tabs.md để ghi bằng chứng.

### Slice S01: Phân tích và tóm tắt

**Dependencies:** Codec hiện có.
**File Ownership:** S01 ở danh mục trên.
**Acceptance Criteria:** CUJ 2–3 với dữ liệu tĩnh, xử lý lỗi CUJ 5.
**Rollback:** Gỡ helper và test.

### Slice S02: Hai tab và thao tác Studio

**Dependencies:** S01.
**File Ownership:** S02 ở danh mục trên.
**Acceptance Criteria:** CUJ 1–3, hộp an toàn và thao tác bàn phím.
**Rollback:** Phục hồi component và bản dịch cũ.

### Slice S03: Lưu và khôi phục

**Dependencies:** S02.
**File Ownership:** S03 ở danh mục trên.
**Acceptance Criteria:** 401 khi gõ JSON và khi Preview không thể ghép thay đổi, CUJ 1–5 qua lưu thực, tải lại và Studio.
**Rollback:** Hoàn nguyên S03 đến S01 theo thứ tự ngược.

### Verification Plan

- Giữa các slice chỉ chạy `python3 cms/scripts/run-tests.py --check` và `npm --prefix cms/admin run typecheck`. Cuối tính năng đồng bộ origin/main rồi chạy `python3 cms/scripts/check-tier1-fast.py`, `npm --prefix cms/admin run build`, `python3 cms/scripts/run-tests.py --changed`, `git diff --check`, unit test helper và E2E mới trên site tách biệt.
- So sánh byte trước và sau 10 vòng đổi tab không sửa, sửa HTML quanh block, đổi thứ tự có chủ ý trong HTML, lưu Studio rồi tải lại. Dùng fixture tương đương #29, không ghi demo. Kiểm chứng giới hạn 8 MiB, 512 node, độ sâu 8 và vượt từng ngưỡng, script, clipboard, undo, token giả, lỗi 401 giữa lúc gõ JSON hoặc Preview không thể ghép thay đổi, 412, phục hồi, hủy, nháp và công khai. Chạy vi/en trên desktop và 360px, bàn phím và kiểm tra drift trước PR.
