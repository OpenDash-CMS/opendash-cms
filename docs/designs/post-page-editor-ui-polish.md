# OpenDash Post & Page Content Editor — UI/UX Polish & Consistency (`post-page-editor-ui-polish`)

**Status:** Draft
**Date:** 2026-12-04
**Author:** Nova / Elephant
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này nâng cấp toàn diện giao diện và trải nghiệm biên tập trên màn hình **Post / Page / CPT Content Editor** (`#/posts/new`, `#/posts/:id/edit`, `#/pages/new`, `#/pages/:id/edit`, `#/cpt/:type/...`) dựa trên kết quả kiểm tra thực tế trên site trắng tại trình duyệt sạch ở các kích thước **Desktop (`1440×900`)**, **Tablet (`1024×768`)** và **Mobile (`390×844`)**.

Phạm vi gồm 4 Slice tuần tự (`S01`–`S04`) hoàn toàn trong tầng Admin & Localization (`cms/admin/src/` + `cms/l10n/`; **`0` thay đổi Rust, `0` SQL migration, `0` dependency mới**):
1. Sửa lỗi thanh `EntrySaveBar` dính đè lên `.od-topbar`, thống nhất hành động `Save draft` vs `Publish`/`Update`, loại bỏ tình trạng hiển thị `"Saved"` khi tạo bài mới và gỡ `.od-legacy-scope` khỏi các màn hình editor.
2. Chuẩn hóa toàn diện giao diện vùng SEO (`EntrySeoPanel`, `SeoProposalInbox`, `RobotsFields`, `seoLabels.ts`) theo thiết kế Tailwind đồng nhất, có active tab rõ ràng, sửa lỗi bullet thô, viền đen sắc và rule key thô `"internal_link"` / thông điệp cảnh báo gắn nhầm trạng thái `Pass`.
3. Gộp gọn thanh tiêu đề card `Body` với nút chuyển đổi `Visual | HTML`, textarea HTML monospace đồng nhất, loại bỏ nút `Edit with Builder` bị nhân đôi và căn chỉnh `MixedBodyEditor`.
4. Hoàn thiện các khoảng trống i18n còn sót sau [PR #676](cms-i18n-completeness.md) (`Enter post title...` / `Enter page title...` cho placeholder tiêu đề qua `metadataLabel`, bỏ hậu tố kỹ thuật `(custom_path)`, cập nhật `opendash.pot` / `vi.po`), tinh chỉnh responsive tại `1024×768` / `390×844` và đồng nhất token màu `od-accent` / `zinc-*`.

Không thay đổi mã Rust (`opendash-core` / `opendash-server`), không thay đổi hợp đồng API lưu nháp/xuất bản, không thêm migration SQL, không thêm dependency mới, không làm yếu cơ chế giữ bản nháp `401`/`412` (`EditorDraftStore`) hay vệ sinh HTML C-SEC/CSP trên TinyMCE & `MixedBodyEditor`.

---

## The Problem

Qua đánh giá thực tế trên site trắng (`1440×900`, `1024×768`, `390×844`) và đối chiếu mã nguồn trên `origin/main` trong [`cms/admin/src/features/editor/`](../../cms/admin/src/features/editor/SingleEditWorkspace.tsx), các lỗi UI/UX sau đang tồn tại:

### P0 — Lỗi bố cục, va chạm lớp và sai lệch trạng thái

1. **Thanh `EntrySaveBar` đè lên `.od-topbar` khi cuộn trang:**
   - [`.od-topbar`](../../cms/admin/src/styles.css) cố định ở `sticky top-0 z-20` (chiều cao đo được `63px` tại `1440×900`), trong khi [`EntrySaveBar.tsx`](../../cms/admin/src/features/editor/EntrySaveBar.tsx) cũng dùng `sticky top-0 z-30` (`63px`).
   - Khi cuộn xuống `350px` ở `1440×900`, cả hai cùng ghim tại `y = 0` (`63px`): `EntrySaveBar` che đè lên breadcrumb, tiêu đề trang, nút `View site ↗`, chuông Activity và nút `Sign out`, để lộ chữ/badge mờ bên dưới.
2. **Hiển thị `"Saved"` trên bài mới chưa lưu, lặp 3 chỉ báo `Unsaved` và cạnh tranh `Save` vs `Publish`:**
   - Trên `#/posts/new` và `#/pages/new`, trước khi người dùng lưu lần nào, [`EntrySaveBar.tsx`](../../cms/admin/src/features/editor/EntrySaveBar.tsx) hiển thị `"Saved · ⌘/Ctrl+S"` kèm nút xanh `Save`.
   - Khi người dùng sửa nội dung, chỉ báo chưa lưu xuất hiện đồng thời ở **3 nơi**: pill `● Unsaved changes` trên `.od-topbar`, dòng `Unsaved changes · ⌘/Ctrl+S` trong `EntrySaveBar`, và `● Unsaved` chèn vào dòng `Visibility` của [`PublishBoxPanel.tsx`](../../cms/admin/src/features/editor/PublishBoxPanel.tsx).
   - Có 2 nút CTA chính màu xanh dương cạnh tranh (`Save` trên `EntrySaveBar` vs `Publish`/`Update` trong `PublishBoxPanel`), gây mơ hồ giữa hành động lưu nháp (`draft`) và xuất bản công khai (`published`) theo bất biến của [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md).
3. **Khu vực SEO (`EntrySeoPanel`, `SeoProposalInbox`, `RobotsFields`) mang giao diện thô & lỗi checklist:**
   - Nhiều class Tailwind v4 dùng `border` / `border-b` không chỉ định màu (như `border-zinc-200`), rơi về `currentColor` tạo viền đen sắc và đường kẻ đậm tách rời.
   - Ba tab `Search appearance`, `SEO checklist`, `Agent proposals` trong [`EntrySeoPanel.tsx`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx) chỉ gắn `aria-selected` mà không có style phân biệt tab đang chọn với tab không chọn.
   - Các nút `Clear value` ([`PanelFieldSliceForm.tsx`](../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx)), `Edit field` ([`EntrySeoPanel.tsx#L48`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx#L48)) và `Use default` ([`RobotsFields.tsx`](../../cms/admin/src/features/seo/RobotsFields.tsx)) có class `underline` đặt trong phạm vi `.od-legacy-scope button`, tạo giao diện lỗi chữ gạch chân nằm trong khung nút có viền.
   - Hai mục đóng/mở `<details><summary>` (`Advanced SEO`, `Sitemap decision`) hiển thị như thanh xám phẳng thiếu padding/chevron chuẩn và mang viền focus mặc định màu cam của trình duyệt.
   - Tab `SEO checklist` có dấu đầu dòng `•` thô bên ngoài hộp thẻ, thiếu pill màu cho `Pass` / `Review` / `Unknown`, làm lộ mã rule thô `"internal_link"` (do [`analysis.rs`](../../cms/crates/opendash-core/src/seo/analysis.rs) phát `"internal_link"` trong khi [`seoLabels.ts#L13`](../../cms/admin/src/features/seo/seoLabels.ts#L13) khai báo key `"internal_links"`), và [`EntrySeoPanel.tsx#L48`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx#L48) luôn in chuỗi `seoFindingMessage(f.rule_id, f.message_key)` vốn là thông điệp khắc phục tiêu cực ngay cả khi `f.status === 'pass'`.
   - Khung xem trước kết quả tìm kiếm (`Search result preview`) trên bài nháp đã lưu (`#/posts/1/edit`) vẫn in `"URL available after saving"` thay vì phân biệt bản mới chưa lưu với bản nháp chưa xuất bản.
   - [`SeoProposalInbox.tsx`](../../cms/admin/src/features/editor/SeoProposalInbox.tsx) hiển thị trực tiếp `JSON.stringify(...)` trong bảng so sánh Before/Proposed.

### P1 — Kiến trúc thông tin, CSS scope và khoảng trống đa ngôn ngữ còn sót

4. **Các khoảng trống i18n & chuỗi kỹ thuật còn sót trên Editor sau [PR #676](cms-i18n-completeness.md):**
   - [PR #676 (`cms-i18n-completeness.md`)](cms-i18n-completeness.md) đã khắc phục phần lõi metadata trong `opendash-core` (`editor_panels.rs`, `effective_schema.rs`, `core_descriptor_label`) và gắn `metadataLabel(...)` tại `PanelFieldSliceForm.tsx` / [`PanelRegionRenderer.tsx`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx).
   - Tuy nhiên, trên Editor vẫn còn **4 điểm sót** nằm hoàn toàn ở tầng Admin (`0` thay đổi Rust):
     - Placeholder ô tiêu đề tại [`PanelRegionRenderer.tsx#L188`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L188) dùng `__("Enter {{value1}} title...", { value1: config.label.toLowerCase() })`: bỏ qua `metadataLabel(...)` và lấy nhãn số nhiều (`"Posts"`/`"Pages"`) tạo ra `"Enter posts title..."` / `"Enter pages title..."` thay vì số ít tự nhiên `"Enter post title..."` / `"Enter page title..."`.
     - Ô Custom path tại [`PanelRegionRenderer.tsx#L232-L233`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L232-L233) hiển thị nhãn kỹ thuật `"Custom path (custom_path)"`.
     - [`seoLabels.ts#L13`](../../cms/admin/src/features/seo/seoLabels.ts#L13) dùng key `"internal_links"` không khớp với rule `"internal_link"` từ SEO analysis.
     - [`EntrySeoPanel.tsx#L48`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx#L48) chưa có nhánh `seoRulePassLabel` cho `f.status === 'pass'`.
5. **`.od-legacy-scope` bao trùm toàn bộ các tuyến edit:**
   - [`AdminShell.tsx`](../../cms/admin/src/shell/AdminShell.tsx) gắn `.od-legacy-scope` cho `posts`, `pages`, `cpt` ở mọi sub-route khác `list`. Selector rộng `.od-legacy-scope button/input/select/textarea` ([`styles.css`](../../cms/admin/src/styles.css)) ép các nút trong `EntrySeoPanel`, `HTML source`, và `Clear value` thành khung hộp vuông cao `33px` với viền cam khi focus.
   - *(Xác minh thực tế trên ảnh chụp trình duyệt: các nút toolbar `.tox-tbtn` của TinyMCE Oxide không bị rò CSS và [`MediaPicker.tsx`](../../cms/admin/src/features/media/MediaPicker.tsx) đã dùng Tailwind thuần.)*
6. **Vùng nhập Body xếp dọc rườm rà và lặp nút `Edit with Builder`:**
   - Phía trên TinyMCE xếp nhiều hàng riêng lẻ (`Edit with Builder` trên Page, `Clear value`, `HTML source`, và `<label>` lặp tên trường nội dung ngay sát mép trên TinyMCE).
   - Nút `Edit with Builder` xuất hiện **2 lần** trên `#/pages/new`: vừa ở đầu card Body ([`PanelRegionRenderer.tsx#L250-L253`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L250-L253)) vừa bên trong [`PublishBoxPanel.tsx`](../../cms/admin/src/features/editor/PublishBoxPanel.tsx).
   - Chế độ `HTML source` trong [`InlineRichTextEditor.tsx`](../../cms/admin/src/fields/controls/InlineRichTextEditor.tsx) và vùng controls của [`MixedBodyEditor.tsx`](../../cms/admin/src/features/editor/MixedBodyEditor.tsx) dùng nút/textarea thiếu đồng bộ; dòng bộ đếm byte và `"Toolbar: Standard formatting"` ([`RichTextControl.tsx`](../../cms/admin/src/fields/controls/RichTextControl.tsx)) gây nhiễu thị giác khi bình thường.
7. **Chèn ép cột ở Tablet (`1024×768`) và đẩy sâu hộp Xuất bản ở Mobile (`390×844`):**
   - Tại `1024×768`, lưới `lg:grid-cols-12` ([`PanelRegionRenderer.tsx`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx)) cộng sidebar Admin 244px ép cột chính còn `438.66px` (toolbar TinyMCE gập phần lớn nút vào `...`) và ép ngày giờ trong `PublishBoxPanel` xuống 2 dòng.
   - Tại `390×844`, khối `SEO` (`cao 737px`) nằm trước khối `Publish & Status` (tới `y = 1968px`), làm người dùng phải cuộn rất sâu để bấm `Publish` hoặc `Move to Trash`, trong khi thanh `EntrySaveBar` phía trên chỉ có nút `Save`.

### P2 — Đồng nhất token và chi tiết hoàn thiện

8. **Lệch token màu giữa các component biên tập:**
   - [`TermPickerGroupBody.tsx`](../../cms/admin/src/features/taxonomy/TermPickerGroupBody.tsx) dùng `sky-600/700` và [`PanelFieldSliceForm.tsx`](../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx) dùng `slate-*`, lệch với cặp token `od-accent` (blue) và `zinc-*` của toàn trang Editor.

---

## Goals & Non-Goals

### Goals
- **0 va chạm thanh cố định:** `EntrySaveBar` neo ngay dưới `.od-topbar` (`0px` chồng lấn) trên Desktop và ghim gọn ở `top-0` trên Mobile `<720px`.
- **Trạng thái & CTA rõ ràng:** Entry mới hiện `"New draft"`, không còn `"Saved"` giả; thống nhất nút `Save draft` + `Publish`/`Update` (với `draft_publish`) và bỏ chỉ báo `● Unsaved` trùng ở dòng `Visibility`.
- **Gỡ `.od-legacy-scope` & chuẩn hóa Tailwind 100%:** Toàn bộ `EntrySeoPanel`, `SeoProposalInbox`, `RobotsFields`, `InlineRichTextEditor`, `MixedBodyEditor`, `PanelFieldSliceForm` dùng chung hệ thiết kế `zinc-*` + `od-accent` (không còn viền đen mặc định, bullet `•`, gạch chân trong nút hay viền focus cam).
- **SEO Checklist & Preview chính xác:** Hiển thị nhãn `"Internal links"` cho rule `"internal_link"`, mô tả tích cực cho mục `Pass`, thông điệp URL rõ cho bản nháp đã lưu, và trình bày bảng proposal gọn dễ đọc.
- **Body Toolbar gọn & một nút `Edit with Builder`:** Gộp `Visual | HTML` + `Clear` + một nút `Edit with Builder` duy nhất lên hàng điều khiển gọn, bỏ nhãn lặp và ẩn bộ đếm byte khi dung lượng còn an toàn.
- **Hoàn thiện khoảng trống i18n trên Editor (`0` thay đổi Rust & `0` SQL migration):** Sửa placeholder tiêu đề (`"Enter post title..."`, `"Enter page title..."`, CPT qua `metadataLabel`), bỏ `(custom_path)`, cập nhật `opendash.pot` & `vi.po`, giữ nguyên tên CPT tùy biến của người dùng.
- **Responsive hợp lý & đồng nhất token:** Đủ không gian cho TinyMCE tại `1024×768`, thao tác lưu/xuất bản ngay trên thanh dính ở `390×844`, `0` tràn ngang.

### Non-Goals
- **0 thay đổi Rust (`opendash-core` / `opendash-server`), 0 SQL migrations, 0 dependencies mới.**
- Không sửa kiến trúc TinyMCE plugins/commands, không sửa chế độ Customize Studio ([`cms/admin/src/studio/`](../../cms/admin/src/studio/README.md)) hay Theme Code Editor.
- Không thay đổi API backend hoặc ngữ nghĩa `Save draft` vs `Publish` trên server.
- Không đụng `EditorDraftStore`, `401`/`412` quarantine/recovery hay bộ lọc C-SEC/CSP trên HTML.

---

## Critical User Journeys (CUJs)

### CUJ-1: Tạo, chỉnh sửa và cuộn bài viết trên Desktop (`1440×900`)
- **Given:** Quản trị viên/Biên tập viên mở `#/posts/new`.
- **When:** Trang mới mở (chưa sửa gì), sau đó nhập tiêu đề và nội dung rồi cuộn xuống `380px` để chỉnh SEO.
- **Then:**
  - Ban đầu `EntrySaveBar` hiển thị `"New draft · ⌘/Ctrl+S"` với nút `Save draft` và `Publish` (không hiển thị `"Saved"`).
  - Sau khi chỉnh sửa, chỉ báo chưa lưu hiển thị rõ mà không chèn `● Unsaved` vào dòng `Visibility:` của `PublishBoxPanel`; nhấn `⌘/Ctrl+S` lưu bản nháp (`draft`) mà không tự xuất bản.
  - Khi cuộn `380px`, `.od-topbar` giữ nguyên ở `y = 0..63px` và `EntrySaveBar` neo ngay phía dưới (`top >= 63px`), không che mất tiêu đề trang hay nút `Sign out`.

### CUJ-2: Kiểm tra và chỉnh sửa SEO (`EntrySeoPanel`)
- **Given:** Người dùng mở phần `SEO` của một bài nháp đã lưu (`#/posts/1/edit`).
- **When:** Chuyển qua lại giữa `Search appearance`, `SEO checklist`, `Agent proposals` và mở `Advanced SEO` / `Sitemap decision`.
- **Then:**
  - Tab đang chọn có đường viền dưới màu `od-accent` và chữ nổi bật, tách biệt hẳn tab chưa chọn; các nút `Refresh context`, `Use default...`, `Choose social image`, `Edit field` dùng kiểu nút chuẩn (`AdminButton` / ghost / secondary), không có chữ gạch chân nằm trong khung nút.
  - Khung SERP preview, thẻ disclosure `Advanced SEO` / `Sitemap decision`, và `RobotsFields` có bo góc, viền `zinc-200/300` mềm, chevron đóng/mở rõ ràng; bản nháp đã lưu ghi `"Public URL available after publishing"`.
  - Tab `SEO checklist` không có bullet `•`, có badge màu cho `Pass` / `Review` / `Unknown`, hiển thị `"Internal links"` thay vì `"internal_link"`, và các mục `Pass` hiện mô tả đạt chuẩn (không hiện thông điệp cảnh báo ngược nghĩa).

### CUJ-3: Soạn nội dung Visual / HTML source / MixedBody và mở Builder trên Page
- **Given:** Người dùng đang soạn Post hoặc mở `#/pages/new`.
- **When:** Chuyển đổi qua lại giữa `Visual` và `HTML source` hoặc chuyển sang chỉnh sửa bằng Visual Builder.
- **Then:**
  - Card nội dung đặt segmented switch `Visual | HTML` (cùng nút `Clear` nếu có giá trị và đúng **1 nút** `Edit with Builder` cho các loại nội dung hỗ trợ Builder) ngay trên hàng đầu gọn gàng; không lặp thêm nút `Edit with Builder` thứ hai trong `PublishBoxPanel`.
  - Ở chế độ `HTML source`, `<textarea>` dùng font `font-mono`, bo góc `rounded-lg border-zinc-300`; nhãn nội dung trùng lặp và dòng `"Toolbar: Standard formatting"` bị loại bỏ; bộ đếm dung lượng chỉ xuất hiện khi đạt `>= 75%` ngưỡng `maxBytes`.

### CUJ-4: Hoàn thiện các chuỗi i18n còn sót trên Editor (`en` & `vi`)
- **Given:** Admin mở trình soạn thảo Post (`#/posts/new`), Page (`#/pages/new`) và CPT ở ngôn ngữ `en` và `vi`.
- **When:** Kiểm tra placeholder tiêu đề, nhãn `Custom path`, thẻ panel/trường và tab SEO checklist.
- **Then:**
  - Ở chế độ `en`, placeholder tiêu đề hiển thị số ít tự nhiên (`"Enter post title..."`, `"Enter page title..."`; với CPT dùng `metadataLabel(config, 'label', config.label)` đã dịch); nhãn hiện `"Custom path"` (bỏ `(custom_path)`); rule SEO hiện `"Internal links"` kèm mô tả đạt chuẩn khi `Pass`.
  - Ở chế độ `vi`, toàn bộ chuỗi mới (`New draft`, `Save draft`, placeholder tiêu đề, `Custom path`, mô tả Pass SEO, `Public URL available after publishing`) được dịch đồng bộ qua `vi.po` và đạt `node cms/scripts/check-i18n.mjs --strict`; tên CPT/Field Group do người dùng tự đặt vẫn được bảo toàn.

### CUJ-5: Soạn thảo trên Tablet (`1024×768`) và Mobile (`390×844`)
- **Given:** Người dùng mở bài nháp đã lưu trên `1024×768` và `390×844`.
- **When:** Thao tác gõ nội dung TinyMCE, kiểm tra thanh lưu và hộp xuất bản.
- **Then:**
  - Ở `1024×768`, bố cục chuyển sang 1 cột (`xl:grid-cols-12` chỉ chia 2 cột từ `1280px` trở lên), trả lại đủ chiều rộng (`> 650px`) cho thanh công cụ TinyMCE; các dòng ngày tháng trong `PublishBoxPanel` giữ trên 1 dòng gọn (`tabular-nums whitespace-nowrap`).
  - Ở `390×844`, `0` tràn ngang (`scrollWidth <= innerWidth`), và thanh `EntrySaveBar` cung cấp trực tiếp nút `Save draft` / `Publish` mà không bắt người dùng cuộn qua 700px phần SEO để tìm nút xuất bản.

---

## Technical Plan (Architecture)

### 1. Kiến trúc Sticky Offset, Z-Index & Loại bỏ `.od-legacy-scope`
- Trong [`cms/admin/src/styles.css`](../../cms/admin/src/styles.css):
  - Khai báo biến CSS `--od-topbar-h` (mặc định `63px` ở `>= 720px`) hoặc lớp tiện ích `.od-editor-savebar` đặt `top: var(--od-topbar-h, 63px)` ở `>= 720px` và `top: 0` dưới `720px` (vì ở `<720px` `.od-topbar` chuyển sang `position: relative`). Dùng `ResizeObserver` nhẹ trên phần tử `header.od-topbar` trong [`AdminShell.tsx`](../../cms/admin/src/shell/AdminShell.tsx) để cập nhật `--od-topbar-h` ngay cả khi `.od-topbar` bọc 2 dòng (khi có badge `DEV MODE` hoặc màn hẹp 720–900px), bảo đảm `EntrySaveBar` luôn neo sát đúng mép dưới `.od-topbar`.
  - Tầng `z-index`: `.od-sidebar` (`z-50`) > `.od-topbar` (`z-20`) > `EntrySaveBar` (`z-10`), bảo đảm khi cuộn không bao giờ đè chữ lên Topbar.
  - Đảm bảo mọi component editor ghi tường minh `border-zinc-200` / `border-zinc-300` (tránh fallback về `currentColor` trong Tailwind v4).
- Trong [`cms/admin/src/shell/AdminShell.tsx`](../../cms/admin/src/shell/AdminShell.tsx):
  - Bỏ gắn `od-legacy-scope` trên các section `posts`, `pages`, `cpt` (giữ `od-editor-panel` thuần). Nhờ vậy loại bỏ toàn bộ CSS rò rỉ từ `.od-legacy-scope button/input/select/textarea` mà không ảnh hưởng tới `MediaPicker` (vốn đã dùng Tailwind thuần) hay TinyMCE (dùng skin Oxide riêng).
- Trong [`PanelFieldSliceForm.tsx`](../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx):
  - Chuyển các token `slate-*` sang `zinc-*` và bỏ `underline` trên nút `Clear value` (hiển thị dạng action gọn chuẩn Tailwind).

### 2. Hợp nhất Trạng thái & Hành động Lưu / Xuất bản
- Mở rộng props của [`EntrySaveBar.tsx`](../../cms/admin/src/features/editor/EntrySaveBar.tsx) với `entryId: number | null`, `publicationStatus: 'draft' | 'published'`, `isDraftPublish: boolean`, và `onSave: (intent?: 'draft' | 'published') => void`:
  - Trạng thái hiển thị:
    - Nếu `dirty`: `"Unsaved changes · ⌘/Ctrl+S"` (nhãn vàng nhẹ / chấm trạng thái).
    - Else nếu `entryId === null`: `"New draft · ⌘/Ctrl+S"` (hoặc `"New entry · ⌘/Ctrl+S"` với `immediate` CPT).
    - Else: `"Saved · ⌘/Ctrl+S"`.
  - Nút hành động:
    - Với `isDraftPublish`: hiển thị nút phụ `Save draft` (khi đang là `draft`) + nút chính `Publish` (khi `draft`) hoặc `Update` (khi `published`).
    - Với `immediate`: hiển thị nút chính `Create new` (khi `entryId === null`) hoặc `Update`.
    - Phím tắt `⌘/Ctrl+S` luôn gọi `onSave(currentStatus)` để lưu an toàn trạng thái hiện tại, không vô tình xuất bản bài đang ở nháp.
- Trong [`PublishBoxPanel.tsx`](../../cms/admin/src/features/editor/PublishBoxPanel.tsx):
  - Gỡ bỏ `● Unsaved` ở dòng `Visibility:` để tránh lặp 3 nơi (chỉ giữ trạng thái ở Topbar + `EntrySaveBar`).
  - Gỡ nút `Edit with Builder` trùng khỏi `PublishBoxPanel` (chuyển quyền sở hữu duy nhất về vùng Body/Toolbar trong `PanelRegionRenderer` khi `canOpenBuilder` bật), giữ nút này chỉ tại **1 vị trí duy nhất**.

### 3. Chuẩn hóa Thành phần SEO (`EntrySeoPanel`, `SeoProposalInbox`, `RobotsFields`, `seoLabels.ts`)
- [`cms/admin/src/features/seo/seoLabels.ts`](../../cms/admin/src/features/seo/seoLabels.ts):
  - Ánh xạ cả `"internal_link"` ([giá trị thật từ `analysis.rs`](../../cms/crates/opendash-core/src/seo/analysis.rs)) lẫn alias `"internal_links"` về `__("Internal links")`.
  - Thêm hàm `seoRulePassLabel(rule: string)` trả về câu khẳng định chính xác khi `f.status === 'pass'` (ví dụ `indexing` → `__("Indexing is allowed.")`, `self_canonical` → `__("Canonical URL points to this page.")`, `title_present` → `__("SEO title is set.")`, `description_present` → `__("SEO description is set.")`, `internal_link` / `internal_links` → `__("Includes at least one internal link.")`, v.v.), còn khi `warning` / `unknown` giữ nguyên `seoFindingMessage(f.rule_id, f.message_key)`.
- [`cms/admin/src/features/editor/EntrySeoPanel.tsx`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx):
  - Tab bar kiểu underline gắn liền viền dưới `border-b border-zinc-200`, tab active có `border-b-2 border-od-accent text-od-accent font-semibold`, cùng nút `Refresh context` dạng secondary nhỏ căn phải trên cùng hàng.
  - Chuẩn hóa toàn bộ nút (`AdminButton` hoặc class thống nhất `inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-700 hover:bg-zinc-50`), không còn nút có `underline` bên trong viền.
  - Thay `<details>` thô bằng khung có `rounded-lg border border-zinc-200 bg-zinc-50/70` + `<summary>` có padding, chevron xoay và `focus-visible:outline-2 focus-visible:outline-od-accent`.
  - Checklist tại [`EntrySeoPanel.tsx#L48`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx#L48) dùng `list-none space-y-2`, mỗi mục là card `rounded-lg border border-zinc-200 bg-white p-3` với badge màu (`emerald` cho `Pass`, `amber` cho `Review`, `zinc` cho `Unknown`), nút `Edit field` dạng link/ghost gọn không viền hộp, và nhánh `f.status === 'pass'` dùng `seoRulePassLabel(f.rule_id)`.
  - Khung SERP preview phân biệt khi `workspace?.baseline?.id != null && workspace.baseline.publication_status !== 'published'` → hiển thị `__("Public URL available after publishing")` thay vì `"URL available after saving"`.
- [`cms/admin/src/features/seo/RobotsFields.tsx`](../../cms/admin/src/features/seo/RobotsFields.tsx) & [`cms/admin/src/features/editor/SeoProposalInbox.tsx`](../../cms/admin/src/features/editor/SeoProposalInbox.tsx):
  - Áp dụng viền `border-zinc-200`, spacing đồng đều, nút `Use default` dạng ghost/link sạch, và helper `formatProposalValue(val)` hiển thị thân thiện thay vì chuỗi `JSON.stringify` thô.

### 4. Tinh gọn Body Toolbar, TinyMCE / HTML Source & Khoảng trống i18n còn sót (`0` thay đổi Rust, `0` SQL Migration)
- [`InlineRichTextEditor.tsx`](../../cms/admin/src/fields/controls/InlineRichTextEditor.tsx), [`TinyMceEditor.tsx`](../../cms/admin/src/fields/controls/TinyMceEditor.tsx), [`RichTextControl.tsx`](../../cms/admin/src/fields/controls/RichTextControl.tsx):
  - Thêm prop `hideLabel?: boolean` (tránh in lặp `<label>` nội dung ngay dưới tiêu đề card Body; giữ `aria-label` để đảm bảo a11y) và `headerActions?: React.ReactNode` để đưa segmented toggle `Visual | HTML` + nút `Clear` + `Edit with Builder` lên chung **một hàng điều khiển gọn** ngay phía trên trình soạn thảo.
  - Chế độ HTML source dùng `font-mono text-xs rounded-lg border border-zinc-300 bg-zinc-50/50 p-3 focus-visible:outline-2 focus-visible:outline-od-accent`.
  - Bỏ dòng mô tả `"Toolbar: Standard formatting"`; chỉ hiển thị bộ đếm byte khi `bytes >= maxBytes * 0.75` (hoặc `over`).
- Hoàn thiện 2 điểm sót còn lại trên `origin/main` sau [PR #676](cms-i18n-completeness.md) (PR #676 đã chuẩn hóa phần metadata ở `opendash-core` và gắn `metadataLabel` trên `PanelFieldSliceForm.tsx` / `PanelRegionRenderer.tsx`):
  - Tại [`PanelRegionRenderer.tsx#L188`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L188): với `config.slug === 'post'` dùng `__("Enter post title...")`, `config.slug === 'page'` dùng `__("Enter page title...")`, và với CPT khác dùng `__("Enter {{value1}} title...", { value1: metadataLabel(config, 'label', config.label).toLowerCase() })`.
  - Tại [`PanelRegionRenderer.tsx#L233`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L233): đổi `__("Custom path (custom_path)")` → `__("Custom path")`.
  - Cập nhật `cms/l10n/opendash.pot` và `cms/l10n/vi.po` cho toàn bộ chuỗi mới (`New draft · ⌘/Ctrl+S`, `New entry · ⌘/Ctrl+S`, `Save draft`, `Enter post title...`, `Enter page title...`, `Custom path`, `Public URL available after publishing`, các câu `seoRulePassLabel`), kiểm bằng `node cms/scripts/check-i18n.mjs --strict`.

### 5. Responsive (`1024px` / `390px`), Token Consistency & Kỷ luật LOC
- Đổi lưới 2 cột trong `PanelRegionRenderer.tsx` từ `lg:grid-cols-12` (`1024px`) sang `xl:grid-cols-12` (`1280px`) để Tablet `1024×768` có không gian rộng đầy đủ cho TinyMCE & SEO; đồng thời gắn `tabular-nums whitespace-nowrap` cho nhãn thời gian trong `PublishBoxPanel.tsx`.
- Chuẩn hóa `sky-*` → `od-accent` trong [`TermPickerGroupBody.tsx`](../../cms/admin/src/features/taxonomy/TermPickerGroupBody.tsx) (cùng `slate-*` → `zinc-*` trong `PanelFieldSliceForm.tsx` ở `S01`).
- Kiểm soát giới hạn LOC theo [`cms/scripts/loc-baseline.json`](../../cms/scripts/loc-baseline.json): giữ `SingleEditWorkspace.tsx` (baseline 1354) và `PanelRegionRenderer.tsx` (baseline 781) dưới ngưỡng hiện hành, không tạo thêm file helper vượt 600 dòng.

---

## Alternatives Considered

1. **Gộp `EntrySaveBar` vào trong `<header className="od-topbar">` của `AdminShell`:**
   - *Lý do bác bỏ:* `AdminShell` quản lý điều hướng và khung chung toàn Admin (breadcrumb, View site, DEV MODE, Activity, Auth); đẩy trạng thái `saving`, `dirty`, `publicationStatus`, `isDraftPublish`, `onSave` từ `SingleEditWorkspace` lên `App.tsx` làm tăng coupling qua nhiều tầng. Neo `EntrySaveBar` ngay dưới `.od-topbar` giữ trọn toàn bộ logic biên tập trong `features/editor/` và dễ bảo trì hơn.
2. **Sửa `rule_id` `"internal_link"` và chuỗi `message_key` ngay trong [`analysis.rs`](../../cms/crates/opendash-core/src/seo/analysis.rs):**
   - *Lý do bác bỏ:* Làm thay đổi contract đầu ra của crate lõi `opendash-core` và bắt buộc chỉnh lại test Rust hiện hành chỉ để phục vụ hiển thị UI. Ánh xạ cả `"internal_link"` và `"internal_links"` cùng nhánh `seoRulePassLabel` tại Admin (`seoLabels.ts` + `EntrySeoPanel.tsx`) giữ được `0` thay đổi Rust mà vẫn khắc phục triệt để hiển thị checklist.
3. **Giữ `.od-legacy-scope` và chèn `!important` cho các nút SEO/Editor:**
   - *Lý do bác bỏ:* Chồng rule `!important` tạo nợ kỹ thuật và tiếp tục làm hỏng mọi nút mới thêm về sau. Gỡ `.od-legacy-scope` khỏi các tuyến edit là cách sửa dứt điểm nguyên nhân gốc.

---

## Non-Functional Requirements

- **An toàn dữ liệu & Bảo mật:** Giữ nguyên cơ chế giữ nháp khi `401`/`412` (`EditorDraftStore`), bảo vệ thoát trang khi `dirty`, `flushRichTextEditors()` trước khi lưu/mở Builder, và bộ lọc C-SEC trong `TinyMceEditor` / `MixedBodyEditor`.
- **Khả năng truy cập (Accessibility):** Đồng bộ trạng thái active trên `role="tab"` cả ngữ nghĩa (`aria-selected`) lẫn thị giác; toàn bộ nút, input, `<summary>` dùng `focus-visible:outline-2 focus-visible:outline-od-accent`; giữ `aria-label` đầy đủ khi ẩn nhãn thị giác lặp.
- **Chất lượng mã nguồn & Kích thước:** `0` thay đổi Rust, `0` dependency mới, `0` SQL migration, giữ toàn bộ file mới `<= 600` LOC và không vượt ratchet `loc-baseline.json`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- `cms/admin/src/styles.css`
- `cms/admin/src/shell/AdminShell.tsx`
- `cms/admin/src/features/editor/EntrySaveBar.tsx`
- `cms/admin/src/features/editor/PublishBoxPanel.tsx`
- `cms/admin/src/features/editor/SingleEditWorkspace.tsx`
- `cms/admin/src/features/editor/PanelFieldSliceForm.tsx`
- `cms/admin/src/features/editor/PanelRegionRenderer.tsx`
- `cms/admin/src/features/editor/EntrySeoPanel.tsx`
- `cms/admin/src/features/editor/SeoProposalInbox.tsx`
- `cms/admin/src/features/editor/MixedBodyEditor.tsx`
- `cms/admin/src/features/seo/RobotsFields.tsx`
- `cms/admin/src/features/seo/seoLabels.ts`
- `cms/admin/src/fields/controls/InlineRichTextEditor.tsx`
- `cms/admin/src/fields/controls/TinyMceEditor.tsx`
- `cms/admin/src/fields/controls/RichTextControl.tsx`
- `cms/admin/src/features/taxonomy/TermPickerGroupBody.tsx`
- `cms/l10n/opendash.pot`, `cms/l10n/vi.po`

### Slice S01: Sticky Save Bar, Thống nhất Save/Publish & Gỡ `.od-legacy-scope`
- **Dependencies:** None
- **File Ownership:** `cms/admin/src/styles.css`, `cms/admin/src/shell/AdminShell.tsx`, `cms/admin/src/features/editor/EntrySaveBar.tsx`, `cms/admin/src/features/editor/PublishBoxPanel.tsx`, `cms/admin/src/features/editor/SingleEditWorkspace.tsx`, `cms/admin/src/features/editor/PanelFieldSliceForm.tsx`
- **Acceptance Criteria:**
  - Khi cuộn `350px` ở `1440×900`, `EntrySaveBar.getBoundingClientRect().top >= topbar.getBoundingClientRect().bottom` (`0px` chồng lấn) và `z-10 < z-20`; ở `< 720px`, `EntrySaveBar` ghim sạch ở `top-0`.
  - Trên `#/posts/new` và `#/pages/new` chưa chỉnh sửa, `EntrySaveBar` hiển thị `"New draft · ⌘/Ctrl+S"` (tuyệt đối không hiển thị `"Saved"`).
  - `EntrySaveBar` hiển thị đủ nút `Save draft` (nếu là nháp `draft_publish`) + `Publish`/`Update` (hoặc `Create new`/`Update` với `immediate`), hoạt động đồng nhất với `PublishBoxPanel`; nhấn `⌘/Ctrl+S` lưu đúng trạng thái hiện tại mà không tự xuất bản nháp.
  - Xóa `● Unsaved` ở dòng `Visibility:` của `PublishBoxPanel`; gỡ `.od-legacy-scope` khỏi `posts`/`pages`/`cpt` ở `AdminShell.tsx` mà `MediaPicker` và các control khác hiển thị bình thường; nút `Clear value` dùng action gọn không viền hộp + gạch chân và `PanelFieldSliceForm` chuyển `slate-*` → `zinc-*`.
- **Rollback:** Revert commit `S01` trên nhánh `feat/post-page-editor-ui-polish`.

### Slice S02: Hiện đại hóa SEO Workspace (`EntrySeoPanel`, `SeoProposalInbox`, `RobotsFields`) & Checklist
- **Dependencies:** S01
- **File Ownership:** `cms/admin/src/features/editor/EntrySeoPanel.tsx`, `cms/admin/src/features/editor/SeoProposalInbox.tsx`, `cms/admin/src/features/seo/RobotsFields.tsx`, `cms/admin/src/features/seo/seoLabels.ts`
- **Acceptance Criteria:**
  - Ba tab SEO có style active rõ (`border-b-2 border-od-accent text-od-accent`), `Refresh context` căn phải cùng hàng trên viền `border-zinc-200`.
  - Toàn bộ input, thẻ SERP preview, `<details><summary>` (`Advanced SEO`, `Sitemap decision`), `RobotsFields` dùng bo góc `rounded-lg`, viền `zinc-200/300` (0 viền đen mặc định), chevron đóng/mở và `focus-visible:outline-od-accent`.
  - `SEO checklist` không còn bullet `•`, có pill màu cho `Pass` / `Review` / `Unknown`, nhãn `"Internal links"` cho rule `"internal_link"` (giữ alias `"internal_links"`, 0 snake_case thô), nút `Edit field` không lỗi viền hộp, và mục `Pass` dùng `seoRulePassLabel` hiện mô tả đạt chuẩn (không hiện thông điệp cảnh báo ngược nghĩa).
  - Bản nháp đã lưu hiển thị `"Public URL available after publishing"` trong SERP preview; bảng `SeoProposalInbox` định dạng giá trị dễ đọc thay cho chuỗi `JSON.stringify` thô.
- **Rollback:** Revert commit `S02` trên nhánh `feat/post-page-editor-ui-polish`.

### Slice S03: Tinh gọn Body Card Header, TinyMCE / HTML Source / MixedBody & Một nút `Edit with Builder`
- **Dependencies:** S01
- **File Ownership:** `cms/admin/src/features/editor/PanelRegionRenderer.tsx`, `cms/admin/src/fields/controls/InlineRichTextEditor.tsx`, `cms/admin/src/fields/controls/TinyMceEditor.tsx`, `cms/admin/src/fields/controls/RichTextControl.tsx`, `cms/admin/src/features/editor/MixedBodyEditor.tsx`
- **Acceptance Criteria:**
  - Đầu vùng Body đặt segmented switch `Visual | HTML` + nút `Clear` (khi trường có giá trị) + đúng **1 nút** `Edit with Builder` (khi hỗ trợ Builder) gọn trên một hàng (nút `Edit with Builder` trùng trong `PublishBoxPanel` được gỡ ở `S01`/`S04`).
  - Ở chế độ `HTML source`, `<textarea>` dùng font `font-mono`, viền `border-zinc-300 rounded-lg`; không còn `<label>` trùng với tiêu đề card Body hay dòng `"Toolbar: Standard formatting"`; bộ đếm byte chỉ hiển thị khi đạt `>= 75%` ngưỡng `maxBytes`.
  - Các nút `Apply`, `Undo`, `Restore last valid content` và `<select>` trong `MixedBodyEditor` dùng style Tailwind chuẩn; toolbar Oxide của TinyMCE không bị ảnh hưởng.
- **Rollback:** Revert commit `S03` trên nhánh `feat/post-page-editor-ui-polish`.

### Slice S04: Responsive (`1024px` & `390px`), Remaining Editor i18n Gaps & Token Consistency
- **Dependencies:** S01, S02, S03
- **File Ownership:** `cms/admin/src/features/editor/PanelRegionRenderer.tsx`, `cms/admin/src/features/editor/PublishBoxPanel.tsx`, `cms/admin/src/features/taxonomy/TermPickerGroupBody.tsx`, `cms/l10n/opendash.pot`, `cms/l10n/vi.po`
- **Acceptance Criteria:**
  - Tại [`PanelRegionRenderer.tsx#L188`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L188), built-in `post` dùng `__("Enter post title...")`, `page` dùng `__("Enter page title...")`, và CPT dùng `metadataLabel(config, 'label', config.label)` đã dịch (tránh `"Enter posts title..."` / `"Enter pages title..."`); tại [`PanelRegionRenderer.tsx#L233`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L233), nhãn Custom path bỏ phần `(custom_path)`.
  - Ở cả `en` và `vi`, toàn bộ chuỗi mới của Editor (`New draft`, `Save draft`, placeholder tiêu đề, `Custom path`, `seoRulePassLabel`, `Public URL available after publishing`) hiển thị đồng bộ qua `cms/l10n/opendash.pot` & `cms/l10n/vi.po`, đạt `node cms/scripts/check-i18n.mjs --strict` với `0` lỗi; tên CPT/Field Group do người dùng tự đặt giữ nguyên.
  - Ở `1024×768`, bố cục chuyển sang 1 cột (`xl:grid-cols-12`) giúp TinyMCE có chiều rộng đầy đủ (`> 650px`); ngày giờ trong `PublishBoxPanel` giữ trên 1 dòng (`tabular-nums whitespace-nowrap`); ở `390×844` không có tràn ngang (`scrollWidth <= innerWidth`) và người dùng có thể `Save draft`/`Publish` trực tiếp từ `EntrySaveBar` phía trên.
  - `TermPickerGroupBody` chuyển toàn bộ `sky-*` sang `od-accent` (đồng nhất cặp token `od-accent` / `zinc-*` của toàn trang Editor).
- **Rollback:** Revert commit `S04` trên nhánh `feat/post-page-editor-ui-polish`.

### Verification Plan
- **Tầng 0 (giữa các Slice trung gian `S01`–`S03`):**
  - `python3 cms/scripts/run-tests.py --check`
  - `npm --prefix cms/admin run typecheck`
- **Tầng 1 (gom 1 đợt sau khi xong `S04`, trước Bước 6 báo cáo Owner):**
  - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
  - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
  - `python3 .agents/scripts/check-agent-artifacts.py`
  - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
  - `npm --prefix cms/admin run build && node cms/scripts/check-i18n.mjs --strict`
  - `python3 cms/scripts/run-tests.py --changed` *(`0` thay đổi Rust; kiểm chứng tự động theo phạm vi diff)*
  - Kiểm chứng trình duyệt Chrome thực tế trên Desktop (`1440×900` tại `scrollY=0` và `scrollY=350`), Tablet (`1024×768`), và Mobile (`390×844`) ở cả 2 ngôn ngữ `en` và `vi` (xác nhận 0 overlap, 0 tràn ngang, 0 chuỗi lỗi i18n, lưu nháp/xuất bản và SEO checklist đạt).
  - `git diff --check`
- **Tầng 2:** Để theo đợt release theo [`AGENTS.md`](../../AGENTS.md), không thêm vào Feature PR.
