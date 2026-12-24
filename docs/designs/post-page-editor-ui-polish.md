# OpenDash Post & Page Content Editor — UI/UX Polish & Consistency (`post-page-editor-ui-polish`)

**Status:** Implemented
**Date:** 2026-12-04
**Author:** Nova / Elephant
**Approved By:** Owner (chat approval 2026-12-04)
**Approval Evidence:** Owner reviewed live blank-site screenshots, requested removing EntrySaveBar, switching Main/Sidebar grid to 9/3, and placing flush top-right tabs (HTML | Preview | Edit with Builder) on TinyMCE, then confirmed "chốt danh sách" in chat on 2026-12-04.
**Goldfish Review:** Skipped (isolated Admin UI/l10n scope with 0 Rust changes and 0 SQL migrations, per AGENTS.md Step 2 fast-track after direct Owner visual review and approval on 2026-12-04)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này nâng cấp toàn diện giao diện và trải nghiệm biên tập trên màn hình **Post / Page / CPT Content Editor** (`#/posts/new`, `#/posts/:id/edit`, `#/pages/new`, `#/pages/:id/edit`, `#/cpt/:type/...`) dựa trên kết quả kiểm tra thực tế trên site trắng tại trình duyệt sạch ở các kích thước **Desktop (`1440×900`)**, **Tablet (`1024×768`)** và **Mobile (`390×844`)**, kết hợp phản hồi trực tiếp của Owner.

Phạm vi gồm 4 Slice tuần tự (`S01`–`S04`) hoàn toàn trong tầng Admin, Localization & E2E scripts (`cms/admin/src/`, `cms/l10n/`, `cms/scripts/`; **`0` thay đổi Rust, `0` SQL migration, `0` dependency mới**):
1. **Gỡ bỏ hoàn toàn `EntrySaveBar`** (loại bỏ va chạm sticky với `.od-topbar`, trạng thái `"Saved"` giả trên bài mới, nút `Save` trùng lặp và chỉ báo `Unsaved` thứ 3), chuyển phím tắt `⌘/Ctrl+S` vào hook `useEditorSaveShortcut.ts` (giữ `SingleEditWorkspace.tsx` không vượt baseline LOC), dồn thao tác lưu/xuất bản về `PublishBoxPanel.tsx` với `data-testid` ổn định, xóa nút `Edit with Builder` trùng trong `PublishBoxPanel`, cập nhật các script E2E & inventory liên quan và gỡ `.od-legacy-scope` khỏi các màn hình editor.
2. Chuẩn hóa toàn diện giao diện vùng SEO (`EntrySeoPanel`, `SeoProposalInbox`, `RobotsFields`, `seoLabels.ts`) theo thiết kế Tailwind đồng nhất, có active tab rõ ràng, sửa lỗi bullet thô, viền đen sắc và rule key thô `"internal_link"` / thông điệp cảnh báo gắn nhầm trạng thái `Pass`.
3. **Đưa dải tab gắn sát mép trên bên phải khung TinyMCE (`HTML` | `Preview` | `Edit with Builder`)** (trong đó `Preview` là chế độ soạn thảo trực quan TinyMCE mặc định, `HTML` mở `<textarea>` mã nguồn HTML monospace, và `Edit with Builder` hiện cho loại nội dung hỗ trợ Builder; đồng thời giữ tab `Edit with Builder` gắn sát mép trên phải của `MixedBodyEditor`), bỏ nhãn lặp thừa, bỏ `"Toolbar: Standard formatting"` và chỉ hiện bộ đếm byte khi `>= 75%` ngưỡng `maxBytes`.
4. **Đổi tỷ lệ cột Main / Sidebar từ `8/4` sang `9/3` (`xl:grid-cols-12` → `xl:col-span-9` / `xl:col-span-3`)**, bảo đảm hiển thị gọn trong sidebar `3/12` và responsive sạch ở `1024×768` / `390×844`, hoàn thiện các khoảng trống i18n còn sót sau [PR #676](cms-i18n-completeness.md) (`Enter post title...` / `Enter page title...`, bỏ `(custom_path)`, cập nhật `opendash.pot` / `vi.po`) và đồng nhất token màu `od-accent` / `zinc-*`.

Không thay đổi mã Rust (`opendash-core` / `opendash-server`), không thay đổi hợp đồng API lưu nháp/xuất bản, không thêm migration SQL, không thêm dependency mới, không làm yếu cơ chế giữ bản nháp `401`/`412` (`EditorDraftStore`) hay vệ sinh HTML C-SEC/CSP trên TinyMCE & `MixedBodyEditor`.

---

## The Problem

Qua đánh giá thực tế trên site trắng (`1440×900`, `1024×768`, `390×844`), đối chiếu mã nguồn trên `origin/main` trong [`cms/admin/src/features/editor/`](../../cms/admin/src/features/editor/SingleEditWorkspace.tsx) và rà soát ảnh chú thích của Owner, các lỗi UI/UX sau đang tồn tại:

### P0 — Lỗi bố cục, va chạm lớp và sai lệch trạng thái

1. **Thanh `EntrySaveBar` dư thừa, đè lên `.od-topbar` và làm rối luồng lưu/xuất bản:**
   - [`.od-topbar`](../../cms/admin/src/styles.css) cố định ở `sticky top-0 z-20` (`63px` tại `1440×900`), trong khi `cms/admin/src/features/editor/EntrySaveBar.tsx` cũng dùng `sticky top-0 z-30` (`63px`). Khi cuộn xuống `350px` ở `1440×900`, `EntrySaveBar` che đè lên breadcrumb, tiêu đề trang, nút `View site ↗`, chuông Activity và nút `Sign out`.
   - Trên `#/posts/new` và `#/pages/new`, trước khi lưu lần nào, `EntrySaveBar` hiển thị `"Saved · ⌘/Ctrl+S"` giả kèm nút xanh `Save`.
   - Khi sửa nội dung, chỉ báo chưa lưu xuất hiện đồng thời ở **3 nơi**: pill `● Unsaved changes` trên `.od-topbar`, dòng `Unsaved changes · ⌘/Ctrl+S` trong `EntrySaveBar`, và `● Unsaved` chèn vào dòng `Visibility:` của [`PublishBoxPanel.tsx`](../../cms/admin/src/features/editor/PublishBoxPanel.tsx#L150).
   - Thực tế `PublishBoxPanel` ở sidebar đã đảm nhiệm đầy đủ `Save draft`, `Preview draft` và nút chính `Publish` / `Update` theo bất biến của [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md); việc giữ `EntrySaveBar` vừa thừa thãi, vừa chiếm chiều cao màn hình và tạo hai nút CTA chính cạnh tranh nhau.
2. **Rủi ro mất phím tắt `⌘/Ctrl+S` và vỡ E2E nếu chỉ xóa file đơn thuần:**
   - Listener bàn phím `keydown` (`(metaKey || ctrlKey) + S`), i18n inventory ([`check-i18n-inventory.json`](../../cms/scripts/check-i18n-inventory.json)) và bộ E2E ([`editor_dashboard_media_ux_e2e.py`](../../cms/scripts/e2e/content/editor_dashboard_media_ux_e2e.py), [`tinymce_editor_e2e.py`](../../cms/scripts/e2e/content/tinymce_editor_e2e.py)) hiện gắn trực tiếp vào `EntrySaveBar.tsx` / `data-testid="entry-save-bar"`. Cần tách listener sang hook `useEditorSaveShortcut.ts` (để `SingleEditWorkspace.tsx` không vượt ratchet 1354 LOC trong [`loc-baseline.json`](../../cms/scripts/loc-baseline.json)) và chuyển các E2E assertion sang `PublishBoxPanel` + `⌘/Ctrl+S` + `.od-topbar`.
3. **Khu vực SEO (`EntrySeoPanel`, `SeoProposalInbox`, `RobotsFields`) mang giao diện thô & lỗi checklist:**
   - Nhiều class Tailwind v4 dùng `border` / `border-b` không chỉ định màu (như `border-zinc-200`), rơi về `currentColor` tạo viền đen sắc và đường kẻ đậm tách rời.
   - Ba tab `Search appearance`, `SEO checklist`, `Agent proposals` trong [`EntrySeoPanel.tsx`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx) chỉ gắn `aria-selected` mà không có style phân biệt tab đang chọn với tab không chọn.
   - Các nút `Clear value` ([`PanelFieldSliceForm.tsx`](../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx)), `Edit field` ([`EntrySeoPanel.tsx#L48`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx#L48)) và `Use default` ([`RobotsFields.tsx`](../../cms/admin/src/features/seo/RobotsFields.tsx)) có class `underline` đặt trong phạm vi `.od-legacy-scope button`, tạo giao diện lỗi chữ gạch chân nằm trong khung nút có viền.
   - Hai mục đóng/mở `<details><summary>` (`Advanced SEO`, `Sitemap decision`) hiển thị như thanh xám phẳng thiếu padding/chevron chuẩn và mang viền focus mặc định màu cam của trình duyệt.
   - Tab `SEO checklist` có dấu đầu dòng `•` thô bên ngoài hộp thẻ, thiếu pill màu cho `Pass` / `Review` / `Unknown`, làm lộ mã rule thô `"internal_link"` (do [`analysis.rs`](../../cms/crates/opendash-core/src/seo/analysis.rs) phát `"internal_link"` trong khi [`seoLabels.ts#L13`](../../cms/admin/src/features/seo/seoLabels.ts#L13) khai báo key `"internal_links"`), và [`EntrySeoPanel.tsx#L48`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx#L48) luôn in chuỗi `seoFindingMessage(f.rule_id, f.message_key)` vốn là thông điệp khắc phục tiêu cực ngay cả khi `f.status === 'pass'`.
   - Khung xem trước kết quả tìm kiếm (`Search result preview`) trên bài nháp đã lưu (`#/posts/1/edit`) vẫn in `"URL available after saving"` thay vì phân biệt bản mới chưa lưu với bản nháp chưa xuất bản.
   - [`SeoProposalInbox.tsx`](../../cms/admin/src/features/editor/SeoProposalInbox.tsx) hiển thị trực tiếp `JSON.stringify(...)` trong bảng so sánh Before/Proposed.

### P1 — Kiến trúc thông tin, CSS scope, tỷ lệ 8/4 và khoảng trống i18n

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
   - Phía trên TinyMCE xếp nhiều hàng rời rạc: hàng nút `Edit with Builder` riêng ở góc phải ([`PanelRegionRenderer.tsx#L251-L254`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L251-L254)), hàng nút `HTML source` đứng trơ bên trái ([`InlineRichTextEditor.tsx#L25-L27`](../../cms/admin/src/fields/controls/InlineRichTextEditor.tsx#L25-L27)), rồi tới `<label>` lặp tên trường ngay sát mép trên TinyMCE ([`TinyMceEditor.tsx#L153`](../../cms/admin/src/fields/controls/TinyMceEditor.tsx#L153)).
   - Nút `Edit with Builder` bị lặp **2 lần** trên `#/pages/new`: vừa ở đầu card Body vừa bên trong [`PublishBoxPanel.tsx`](../../cms/admin/src/features/editor/PublishBoxPanel.tsx#L234-L242).
   - Bên dưới TinyMCE luôn in `0/204800 bytes` ([`InlineRichTextEditor.tsx#L41`](../../cms/admin/src/fields/controls/InlineRichTextEditor.tsx#L41)) và `"Toolbar: Standard formatting"` ([`RichTextControl.tsx#L40`](../../cms/admin/src/fields/controls/RichTextControl.tsx#L40)) gây nhiễu thị giác; nút/select của [`MixedBodyEditor.tsx`](../../cms/admin/src/features/editor/MixedBodyEditor.tsx) thiếu style đồng bộ.
7. **Tỷ lệ cột `8/4` chưa ưu tiên vùng soạn thảo chính & chèn ép ở Tablet (`1024×768`) / Mobile (`390×844`):**
   - Trong [`PanelRegionRenderer.tsx#L538-L544`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L538-L544), lưới đang chia `lg:grid-cols-12` với tỷ lệ `8/4` (`lg:col-span-8` / `lg:col-span-4`). Trên Desktop, vùng biên tập chính TinyMCE & SEO bị giới hạn ở `8/12` thay vì tỷ lệ `9/3` rộng rãi hơn theo yêu cầu Owner.
   - Ở `1024×768`, lưới `lg:grid-cols-12` cộng sidebar Admin 244px ép cột chính xuống chỉ còn `438.66px` (toolbar TinyMCE gập phần lớn nút vào `...`); nếu giữ 2 cột ở `1024px` khi chuyển sang tỷ lệ `9/3`, sidebar chỉ còn `~179px` và bị vỡ bố cục nút/ngày tháng.
   - Ở `390×844`, khối SEO dài đẩy các khối dưới sâu, trong khi các nút/ngày tháng trong `PublishBoxPanel` cần wrap sạch mà không gây tràn ngang.

### P2 — Đồng nhất token và chi tiết hoàn thiện

8. **Lệch token màu giữa các component biên tập:**
   - [`TermPickerGroupBody.tsx`](../../cms/admin/src/features/taxonomy/TermPickerGroupBody.tsx) dùng `sky-600/700` và [`PanelFieldSliceForm.tsx`](../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx) dùng `slate-*`, lệch với cặp token `od-accent` (blue) và `zinc-*` của toàn trang Editor.

---

## Goals & Non-Goals

### Goals
- **Xóa bỏ `EntrySaveBar` & 0 va chạm Topbar:** Gỡ hẳn `EntrySaveBar` khỏi màn hình editor; giữ phím tắt `⌘/Ctrl+S` qua `useEditorSaveShortcut`, dồn thao tác lưu/xuất bản về `PublishBoxPanel.tsx` với `data-testid` chuẩn và chỉ giữ 1 chỉ báo `● Unsaved changes` duy nhất trên `.od-topbar`.
- **Tỷ lệ cột `9/3` & Responsive sạch:** Đổi lưới `PanelRegionRenderer.tsx` sang `xl:grid-cols-12` với `xl:col-span-9` (Main, `~838px` tại `1440×900`) và `xl:col-span-3` (Sidebar, `~279px` tại `1440×900`); chuyển 1 cột dưới `1280px` để Tablet `1024×768` đủ rộng cho TinyMCE và giữ `PublishBoxPanel` wrap gọn trên sidebar `3/12` lẫn Mobile `390×844` (`0` tràn ngang).
- **Dải tab gắn mép trên bên phải TinyMCE (`HTML` | `Preview` | `Edit with Builder`):** Gom nút chuyển HTML, khung TinyMCE (`Preview`), và `Edit with Builder` thành một dải tab gọn sát mép trên bên phải khung editor (xóa nút `Edit with Builder` trùng trong `PublishBoxPanel`), bỏ nhãn lặp, bỏ `"Toolbar: Standard formatting"` và chỉ hiện bộ đếm byte khi `>= 75%` ngưỡng.
- **Gỡ `.od-legacy-scope` & chuẩn hóa Tailwind 100%:** Toàn bộ `EntrySeoPanel`, `SeoProposalInbox`, `RobotsFields`, `InlineRichTextEditor`, `MixedBodyEditor`, `PanelFieldSliceForm` dùng chung hệ thiết kế `zinc-*` + `od-accent` (không còn viền đen mặc định, bullet `•`, gạch chân trong nút hay viền focus cam).
- **SEO Checklist & Preview chính xác:** Hiển thị nhãn `"Internal links"` cho rule `"internal_link"`, mô tả tích cực cho mục `Pass`, thông điệp URL rõ cho bản nháp đã lưu, và trình bày bảng proposal gọn dễ đọc.
- **Hoàn thiện khoảng trống i18n trên Editor (`0` thay đổi Rust & `0` SQL migration):** Sửa placeholder tiêu đề (`"Enter post title..."`, `"Enter page title..."`, CPT qua `metadataLabel`), bỏ `(custom_path)`, cập nhật `opendash.pot`, `vi.po` & `check-i18n-inventory.json`, giữ nguyên tên CPT tùy biến của người dùng.

### Non-Goals
- **0 thay đổi Rust (`opendash-core` / `opendash-server`), 0 SQL migrations, 0 dependencies mới.**
- Không sửa kiến trúc TinyMCE plugins/commands, không sửa chế độ Customize Studio ([`cms/admin/src/studio/`](../../cms/admin/src/studio/README.md)) hay Theme Code Editor.
- Không thay đổi API backend hoặc ngữ nghĩa `Save draft` vs `Publish` trên server.
- Không đụng `EditorDraftStore`, `401`/`412` quarantine/recovery hay bộ lọc C-SEC/CSP trên HTML.

---

## Critical User Journeys (CUJs)

### CUJ-1: Tạo, chỉnh sửa, dùng phím tắt `⌘/Ctrl+S` và cuộn bài viết trên Desktop (`1440×900`)
- **Given:** Quản trị viên/Biên tập viên mở `#/posts/new`.
- **When:** Quan sát bố cục `9/3`, nhập tiêu đề và nội dung, cuộn xuống `350px` rồi bấm `⌘/Ctrl+S` hoặc nút trong `PublishBoxPanel`.
- **Then:**
  - Không còn thanh `EntrySaveBar` phía trên hay che đè `.od-topbar` khi cuộn; `.od-topbar` cố định sạch ở `y = 0..63px` và hiển thị pill `● Unsaved changes` duy nhất khi dirty (không chèn `● Unsaved` ở dòng `Visibility:` của `PublishBoxPanel`).
  - Vùng soạn thảo chính chiếm `9/12` (`xl:col-span-9`, `~838px`), sidebar `Publish & Status` chiếm `3/12` (`xl:col-span-3`, `~279px`) chứa các nút `Save draft` / `Publish` / `Update` vừa vặn không tràn hay va chạm.
  - Phím tắt `⌘/Ctrl+S` lưu an toàn trạng thái hiện tại (`draft` khi là bản nháp, không tự xuất bản) và xóa trạng thái `dirty`.

### CUJ-2: Kiểm tra và chỉnh sửa SEO (`EntrySeoPanel`)
- **Given:** Người dùng mở phần `SEO` của một bài nháp đã lưu (`#/posts/1/edit`).
- **When:** Chuyển qua lại giữa `Search appearance`, `SEO checklist`, `Agent proposals` và mở `Advanced SEO` / `Sitemap decision`.
- **Then:**
  - Tab đang chọn có đường viền dưới màu `od-accent` và chữ nổi bật, tách biệt hẳn tab chưa chọn; các nút `Refresh context`, `Use default...`, `Choose social image`, `Edit field` dùng kiểu nút chuẩn (`zinc-*` / link sạch), không có chữ gạch chân nằm trong khung nút.
  - Khung SERP preview, thẻ disclosure `Advanced SEO` / `Sitemap decision`, và `RobotsFields` có bo góc, viền `zinc-200/300` mềm, chevron đóng/mở rõ ràng; bản nháp đã lưu ghi `"Public URL available after publishing"`.
  - Tab `SEO checklist` không có bullet `•`, có badge màu cho `Pass` / `Review` / `Unknown`, hiển thị `"Internal links"` thay vì `"internal_link"`, và các mục `Pass` hiện mô tả đạt chuẩn (không hiện thông điệp cảnh báo ngược nghĩa).

### CUJ-3: Soạn nội dung qua dải tab góc phải (`HTML` | `Preview` | `Edit with Builder`) & MixedBody
- **Given:** Người dùng đang soạn Post hoặc mở `#/pages/new`.
- **When:** Nhìn vùng Body, chuyển qua lại giữa `Preview` (TinyMCE) và `HTML` (`<textarea>` mã nguồn HTML), hoặc bấm `Edit with Builder`.
- **Then:**
  - Ngay sát mép trên bên phải khung soạn thảo là dải tab gắn liền `[ HTML | Preview | Edit with Builder ]` (tab `Edit with Builder` chỉ xuất hiện khi loại nội dung hỗ trợ Builder; mặc định `Preview` đang chọn và hiển thị TinyMCE WYSIWYG); không còn nút `Edit with Builder` trùng lặp trong `PublishBoxPanel`.
  - Bấm `HTML` chuyển sang `<textarea>` `font-mono` bo góc chuẩn; bấm `Preview` quay lại TinyMCE (giữ nguyên sanitize HTML C-SEC & media resolution).
  - Không còn `<label>` lặp tên trường Body sát trên TinyMCE hay dòng `"Toolbar: Standard formatting"`; bộ đếm byte chỉ xuất hiện khi đạt `>= 75%` ngưỡng `maxBytes`. Với trang có `<!-- od:... -->` (`MixedBodyEditor`), tab `Edit with Builder` vẫn gắn gọn trên mép trên bên phải của khung soạn thảo hỗn hợp.

### CUJ-4: Hoàn thiện các chuỗi i18n còn sót trên Editor (`en` & `vi`)
- **Given:** Admin mở trình soạn thảo Post (`#/posts/new`), Page (`#/pages/new`) và CPT ở ngôn ngữ `en` và `vi`.
- **When:** Kiểm tra placeholder tiêu đề, nhãn `Custom path`, nhãn tab `HTML` / `Preview`, thẻ panel/trường và tab SEO checklist.
- **Then:**
  - Ở chế độ `en`, placeholder tiêu đề hiển thị số ít tự nhiên (`"Enter post title..."`, `"Enter page title..."`; với CPT dùng `metadataLabel(config, 'label', config.label)` đã dịch); nhãn hiện `"Custom path"` (bỏ `(custom_path)`); rule SEO hiện `"Internal links"` kèm mô tả đạt chuẩn khi `Pass`.
  - Ở chế độ `vi`, toàn bộ chuỗi mới (`HTML`, `Preview`, `Editor mode`, `Enter post title...`, `Enter page title...`, `Custom path`, mô tả Pass SEO, `Public URL available after publishing`, `Empty`) được dịch đồng bộ qua `vi.po` và đạt `node cms/scripts/check-i18n.mjs --strict`; tên CPT/Field Group do người dùng tự đặt vẫn được bảo toàn.

### CUJ-5: Soạn thảo trên Tablet (`1024×768`) và Mobile (`390×844`)
- **Given:** Người dùng mở bài nháp đã lưu trên `1024×768` và `390×844`.
- **When:** Thao tác gõ nội dung TinyMCE, đóng/mở SEO và kiểm tra hộp `PublishBoxPanel`.
- **Then:**
  - Ở `1024×768`, bố cục chuyển sang 1 cột (`xl:grid-cols-12` chỉ chia `9/3` từ `1280px` trở lên), trả lại đủ chiều rộng (`> 650px`) cho thanh công cụ TinyMCE mà không bóp hẹp sidebar `3/12` xuống `~179px`.
  - Ở `390×844`, `0` tràn ngang (`scrollWidth <= innerWidth`), các nút (`Save draft` / `Preview draft`, `Move to Trash` / `Publish`) và nhãn ngày giờ (`Created:` / `Updated:`) trong `PublishBoxPanel` wrap gọn sạch sẽ (`min-w-0 flex-wrap tabular-nums`), dải tab trên Body vừa gọn, và `⌘/Ctrl+S` hoạt động bình thường trên thiết bị có bàn phím.

---

## Technical Plan (Architecture)

### 1. Xóa bỏ `EntrySaveBar`, Di chuyển `⌘/Ctrl+S` & Gỡ `.od-legacy-scope`
- Xóa file `cms/admin/src/features/editor/EntrySaveBar.tsx` và bỏ import/render `<EntrySaveBar />` trong [`SingleEditWorkspace.tsx`](../../cms/admin/src/features/editor/SingleEditWorkspace.tsx). Không thêm biến CSS `--od-topbar-h` hay `ResizeObserver` vào `AdminShell.tsx`.
- Tạo hook [`cms/admin/src/features/editor/useEditorSaveShortcut.ts`](../../cms/admin/src/features/editor/SingleEditWorkspace.tsx) (~14 LOC) đăng ký `window.addEventListener('keydown', ...)` bắt `(event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's'`, gọi `event.preventDefault()` và nếu `!latest.current.saving` gọi `latest.current.onSave()`. Gọi `useEditorSaveShortcut(saving, () => void handleSave(draftRef.current?.publication_status))` không điều kiện trong `SingleEditWorkspace.tsx` (giữ `SingleEditWorkspace.tsx` dưới hoặc bằng baseline `1354` LOC).
- Trong [`PublishBoxPanel.tsx`](../../cms/admin/src/features/editor/PublishBoxPanel.tsx):
  - Gắn `data-testid="publish-box-save-draft"` cho nút `Save draft` và `data-testid="publish-box-primary-action"` cho nút chính (`Publish` / `Update` / `Create new`).
  - Gỡ bỏ `● Unsaved` ở dòng `Visibility:`, chỉ giữ pill `● Unsaved changes` ở `.od-topbar`.
  - Gỡ nút `Edit with Builder` trùng khỏi `PublishBoxPanel.tsx` (quyền sở hữu duy nhất thuộc dải tab trên khung Body trong `PanelRegionRenderer`).
- Cập nhật các tệp E2E & inventory phụ thuộc `entry-save-bar`:
  - [`cms/scripts/editor_dashboard_media_ux_e2e.py`](../../cms/scripts/e2e/content/editor_dashboard_media_ux_e2e.py) và [`cms/scripts/tinymce_editor_e2e.py`](../../cms/scripts/e2e/content/tinymce_editor_e2e.py): thay các selector `get_by_test_id("entry-save-bar")` bằng `get_by_test_id("publish-box-save-draft")` / `get_by_test_id("publish-box-primary-action")` kết hợp `⌘/Ctrl+S` và xác nhận HTTP `PUT .../composite` `200` / mất badge unsaved trên `header.od-topbar`.
  - [`cms/scripts/check-i18n-inventory.json`](../../cms/scripts/check-i18n-inventory.json): xóa entry `"120c5865d5fb4925758d82fe"` từng trỏ tới `EntrySaveBar.tsx:10`.
- Trong [`cms/admin/src/shell/AdminShell.tsx`](../../cms/admin/src/shell/AdminShell.tsx):
  - Bỏ gắn `od-legacy-scope` trên các section `posts`, `pages`, `cpt` (giữ `od-editor-panel` thuần).
- Trong [`PanelFieldSliceForm.tsx`](../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx) & [`cms/admin/src/styles.css`](../../cms/admin/src/styles.css):
  - Chuyển các token `slate-*` sang `zinc-*`, bỏ `underline` trên nút `Clear value`, và đảm bảo mọi component editor ghi tường minh `border-zinc-200` / `border-zinc-300`.

### 2. Chuẩn hóa Thành phần SEO (`EntrySeoPanel`, `SeoProposalInbox`, `RobotsFields`, `seoLabels.ts`)
- [`cms/admin/src/features/seo/seoLabels.ts`](../../cms/admin/src/features/seo/seoLabels.ts):
  - Ánh xạ cả `"internal_link"` ([giá trị thật từ `analysis.rs`](../../cms/crates/opendash-core/src/seo/analysis.rs)) lẫn alias `"internal_links"` về `__("Internal links")`.
  - Thêm hàm `seoRulePassLabel(rule: string)` trả về câu khẳng định chính xác khi `f.status === 'pass'`, còn khi `warning` / `unknown` giữ nguyên `seoFindingMessage(f.rule_id, f.message_key)`.
- [`cms/admin/src/features/editor/EntrySeoPanel.tsx`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx):
  - Tab bar kiểu underline gắn liền viền dưới `border-b border-zinc-200`, tab active có `border-b-2 border-od-accent text-od-accent font-semibold`, cùng nút `Refresh context` dạng secondary nhỏ căn phải trên cùng hàng.
  - Chuẩn hóa toàn bộ nút (`inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white ...`), thay `<details>` thô bằng thẻ bo góc `border-zinc-200 bg-zinc-50/70` + `<summary>` có chevron xoay và `focus-visible:outline-2 focus-visible:outline-od-accent`.
  - Checklist tại [`EntrySeoPanel.tsx#L48`](../../cms/admin/src/features/editor/EntrySeoPanel.tsx#L48) dùng `list-none space-y-2`, thẻ `rounded-lg border border-zinc-200 bg-white p-3`, badge màu (`emerald` / `amber` / `zinc`), nút `Edit field` dạng link/ghost gọn, và nhánh `f.status === 'pass'` dùng `seoRulePassLabel(f.rule_id)`.
  - Khung SERP preview phân biệt khi `workspace?.entryId != null && workspace.baseline?.publication_status !== 'published'` → `__("Public URL available after publishing")` thay vì `"URL available after saving"`.
- [`cms/admin/src/features/seo/RobotsFields.tsx`](../../cms/admin/src/features/seo/RobotsFields.tsx) & [`cms/admin/src/features/editor/SeoProposalInbox.tsx`](../../cms/admin/src/features/editor/SeoProposalInbox.tsx):
  - Áp dụng viền `border-zinc-200`, spacing đồng đều, nút `Use default` dạng link sạch, và helper `formatProposalValue(...)` hiển thị thân thiện thay vì `JSON.stringify` thô.

### 3. Dải tab gắn mép trên bên phải TinyMCE (`HTML` | `Preview` | `Edit with Builder`) & MixedBodyEditor
- [`TinyMceEditor.tsx`](../../cms/admin/src/fields/controls/TinyMceEditor.tsx):
  - Thêm prop `hideLabel?: boolean` (khi bật chỉ giữ `aria-label` trên `<textarea>` và bỏ `<label>` nhìn thấy để tránh lặp nhãn ngay sát TinyMCE).
- [`InlineRichTextEditor.tsx`](../../cms/admin/src/fields/controls/InlineRichTextEditor.tsx):
  - Thêm prop `hideLabel?: boolean` và `trailingTabAction?: React.ReactNode`.
  - Đưa thanh chế độ về góc phải dính sát mép trên khung editor (`-mb-px relative z-10 flex items-end justify-between`): `[ HTML | Preview | Edit with Builder (khi có trailingTabAction) ]` với `rounded-t-md border border-b-0 border-zinc-200`, tab đang chọn (`Preview` mặc định, hoặc `HTML` khi bật source) dùng nền `bg-white font-semibold text-zinc-950 border-zinc-300`.
  - `<textarea>` ở tab `HTML` dùng `font-mono text-xs rounded-b-lg rounded-tl-lg border border-zinc-300 bg-zinc-50/40 p-3 focus-visible:outline-2 focus-visible:outline-od-accent`.
  - Chỉ hiển thị bộ đếm byte khi `over || bytes >= maxBytes * 0.75`.
- [`RichTextControl.tsx`](../../cms/admin/src/fields/controls/RichTextControl.tsx), [`UnifiedFieldForm.tsx`](../../cms/admin/src/fields/UnifiedFieldForm.tsx), [`PanelFieldSliceForm.tsx`](../../cms/admin/src/features/editor/PanelFieldSliceForm.tsx):
  - Truyền `hideLabel` & `trailingTabAction` từ trường `body` xuống `InlineRichTextEditor`, và gỡ bỏ dòng `"Toolbar: Standard formatting"` / `"Toolbar: Minimal formatting"` khỏi chế độ inline.
- [`PanelRegionRenderer.tsx`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx):
  - Trong `case 'body_editor'`: bỏ hàng nút `Edit with Builder` đứng riêng phía trên; truyền nút `Edit with Builder` (`data-testid="open-ux-builder-toolbar"`, tạo kiểu tab gắn liền mép phải) làm `bodyRichTextTrailingTab` cho TinyMCE thông thường, và đặt cùng kiểu tab gắn mép trên phải ngay phía trên `<MixedBodyEditor />` khi `hasOdBlocks` bật.
- [`MixedBodyEditor.tsx`](../../cms/admin/src/features/editor/MixedBodyEditor.tsx):
  - Truyền `hideLabel` vào `<TinyMceEditor projected hideLabel />`, chuẩn hóa `<select>` và các nút `Apply`, `Undo`, `Restore last valid content`, `Retry` sang Tailwind `zinc-300` / `od-accent`.
- [`cms/scripts/editor_dashboard_media_ux_e2e.py`](../../cms/scripts/e2e/content/editor_dashboard_media_ux_e2e.py): cập nhật các bước bấm nút `"HTML source"` / `"Visual"` sang `"HTML"` / `"Preview"`.

### 4. Lưới 9/3 (`xl:col-span-9` / `xl:col-span-3`), Responsive, i18n còn sót & Token Consistency
- **Tỷ lệ cột 9/3 & Responsive (`1024px` / `390px`):**
  - Trong [`PanelRegionRenderer.tsx#L538-L544`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L538-L544), đổi `lg:grid-cols-12` (`lg:col-span-8` / `lg:col-span-4`) sang **`xl:grid-cols-12` với `xl:col-span-9` (Main) và `xl:col-span-3` (Sidebar)** (thêm `min-w-0` cho cả hai cột).
  - Trong [`PublishBoxPanel.tsx`](../../cms/admin/src/features/editor/PublishBoxPanel.tsx), bổ sung `min-w-0`, `flex-wrap`, `tabular-nums` cho các hàng nút và hàng ngày giờ (`Created:` / `Updated:`) để vừa gọn trong sidebar `3/12` (`~235–279px`) lẫn Mobile `390×844` mà không tràn hay đè chữ.
- **Hoàn thiện 2 điểm i18n còn sót trên `origin/main` sau [PR #676](cms-i18n-completeness.md) (`0` Rust, `0` SQL Migration):**
  - Tại [`PanelRegionRenderer.tsx#L188`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L188): với `config.type_key === 'post'` dùng `__("Enter post title...")`, `config.type_key === 'page'` dùng `__("Enter page title...")`, và với CPT khác dùng `__("Enter {{value1}} title...", { value1: metadataLabel(config, 'label', config.label).toLowerCase() })`.
  - Tại [`PanelRegionRenderer.tsx#L233`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L233): đổi `__("Custom path (custom_path)")` → `__("Custom path")`.
  - Cập nhật `cms/l10n/opendash.pot` và `cms/l10n/vi.po` cho toàn bộ chuỗi mới, kiểm bằng `node cms/scripts/check-i18n.mjs --strict`.
- **Token Consistency & LOC Discipline:**
  - Chuẩn hóa `sky-*` → `od-accent` trong [`TermPickerGroupBody.tsx`](../../cms/admin/src/features/taxonomy/TermPickerGroupBody.tsx) (cùng `slate-*` → `zinc-*` trong `PanelFieldSliceForm.tsx` ở `S01`).
  - Giữ `SingleEditWorkspace.tsx` (baseline 1354) và `PanelRegionRenderer.tsx` (baseline 781) tuân thủ [`cms/scripts/loc-baseline.json`](../../cms/scripts/loc-baseline.json).

---

## Alternatives Considered

1. **Giữ `EntrySaveBar` và neo xuống dưới `.od-topbar`, hoặc nhét vào `AdminShell.tsx`:**
   - *Lý do bác bỏ:* Owner nhận thấy `EntrySaveBar` không cần thiết vì `PublishBoxPanel` đã hiển thị đủ nút `Save draft` / `Publish` / `Update` và `.od-topbar` đã có chỉ báo `● Unsaved changes`. Gỡ hẳn `EntrySaveBar` và tách phím tắt `⌘/Ctrl+S` vào hook `useEditorSaveShortcut.ts` vừa giữ đủ tiện ích bàn phím vừa không tăng LOC của `SingleEditWorkspace.tsx`.
2. **Đặt dải tab `HTML | Preview | Edit with Builder` như một thanh nút tách rời bên ngoài card Body hoặc giữ cả 2 nút `Edit with Builder`:**
   - *Lý do bác bỏ:* Theo ảnh chú thích của Owner, đặt dải tab gắn sát mép trên bên phải khung soạn thảo giúp tối ưu không gian dọc, tạo liên kết thị giác rõ ràng với khung TinyMCE và chấm dứt việc nhân đôi nút `Edit with Builder` ở `PublishBoxPanel`.
3. **Giữ tỷ lệ cột `8/4` hoặc giữ 2 cột `9/3` từ breakpoint `lg` (`1024px`):**
   - *Lý do bác bỏ:* `8/4` làm hẹp vùng viết TinyMCE và SERP preview; trong khi để `9/3` ở `1024px` (khi đã có Admin sidebar `244px`) chỉ để lại `~179px` cho cột Sidebar `3/12`, khiến `PublishBoxPanel` và `TermPicker` chật chội nặng nề. Đặt `xl:grid-cols-12` (`xl:col-span-9` / `xl:col-span-3` từ `1280px`) vừa đáp ứng tỷ lệ `9/3` ở Desktop vừa bảo vệ không gian soạn thảo tại `1024×768`.
4. **Sửa `rule_id` `"internal_link"` và chuỗi `message_key` ngay trong [`analysis.rs`](../../cms/crates/opendash-core/src/seo/analysis.rs):**
   - *Lý do bác bỏ:* Làm thay đổi contract đầu ra của crate lõi `opendash-core` và bắt buộc chỉnh lại test Rust hiện hành chỉ để phục vụ hiển thị UI. Ánh xạ cả `"internal_link"` và `"internal_links"` cùng nhánh `seoRulePassLabel` tại Admin (`seoLabels.ts` + `EntrySeoPanel.tsx`) giữ được `0` thay đổi Rust mà vẫn khắc phục triệt để hiển thị checklist.

---

## Non-Functional Requirements

- **An toàn dữ liệu & Bảo mật:** Giữ nguyên cơ chế giữ nháp khi `401`/`412` (`EditorDraftStore`), bảo vệ thoát trang khi `dirty`, `flushRichTextEditors()` trước khi lưu/chuyển `HTML`↔`Preview`/mở Builder, và bộ lọc C-SEC trong `TinyMceEditor` / `MixedBodyEditor`.
- **Khả năng truy cập (Accessibility):** Đồng bộ trạng thái active trên `role="tab"` lẫn nút chuyển chế độ (`aria-pressed`); toàn bộ nút, input, `<summary>` dùng `focus-visible:outline-2 focus-visible:outline-od-accent`; giữ `aria-label` đầy đủ khi ẩn `<label>` nhìn thấy trên Body và bảo toàn phím tắt `⌘/Ctrl+S`.
- **Chất lượng mã nguồn & Kích thước:** `0` thay đổi Rust, `0` dependency mới, `0` SQL migration, giữ toàn bộ file mới `<= 600` LOC và không vượt ratchet `loc-baseline.json`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- `cms/admin/src/features/editor/useEditorSaveShortcut.ts` *(tạo mới, ~14 LOC)*
- `cms/admin/src/features/editor/EntrySaveBar.tsx` *(xóa bỏ)*
- `cms/admin/src/features/editor/SingleEditWorkspace.tsx`
- `cms/admin/src/features/editor/PublishBoxPanel.tsx`
- `cms/admin/src/features/editor/PanelFieldSliceForm.tsx`
- `cms/admin/src/styles.css`
- `cms/admin/src/shell/AdminShell.tsx`
- `cms/admin/src/features/editor/PanelRegionRenderer.tsx`
- `cms/admin/src/features/editor/EntrySeoPanel.tsx`
- `cms/admin/src/features/editor/SeoProposalInbox.tsx`
- `cms/admin/src/features/editor/MixedBodyEditor.tsx`
- `cms/admin/src/features/seo/RobotsFields.tsx`
- `cms/admin/src/features/seo/seoLabels.ts`
- `cms/admin/src/fields/UnifiedFieldForm.tsx`
- `cms/admin/src/fields/controls/InlineRichTextEditor.tsx`
- `cms/admin/src/fields/controls/TinyMceEditor.tsx`
- `cms/admin/src/fields/controls/RichTextControl.tsx`
- `cms/admin/src/features/taxonomy/TermPickerGroupBody.tsx`
- `cms/scripts/editor_dashboard_media_ux_e2e.py`
- `cms/scripts/tinymce_editor_e2e.py`
- `cms/scripts/check-i18n-inventory.json`
- `cms/l10n/opendash.pot`, `cms/l10n/vi.po`

### Slice S01: Gỡ bỏ `EntrySaveBar`, Giữ `⌘/Ctrl+S`, Gỡ `.od-legacy-scope` & Cập nhật E2E
- **Dependencies:** None
- **File Ownership:** `cms/admin/src/features/editor/useEditorSaveShortcut.ts` *(tạo mới)*, `cms/admin/src/features/editor/EntrySaveBar.tsx` *(xóa)*, `cms/admin/src/features/editor/SingleEditWorkspace.tsx`, `cms/admin/src/features/editor/PublishBoxPanel.tsx`, `cms/admin/src/features/editor/PanelFieldSliceForm.tsx`, `cms/admin/src/styles.css`, `cms/admin/src/shell/AdminShell.tsx`, `cms/scripts/editor_dashboard_media_ux_e2e.py`, `cms/scripts/tinymce_editor_e2e.py`, `cms/scripts/check-i18n-inventory.json`
- **Acceptance Criteria:**
  - `EntrySaveBar.tsx` bị xóa và `<EntrySaveBar />` không còn render trên `#/posts/*`, `#/pages/*`, `#/cpt/*`; khi cuộn `350px` ở `1440×900`, `.od-topbar` (`y = 0..63px`) không bị bất kỳ thanh phụ nào che đè.
  - Phím tắt `⌘/Ctrl+S` thông qua `useEditorSaveShortcut.ts` trong `SingleEditWorkspace.tsx` gọi đúng `handleSave(draftRef.current?.publication_status)` khi không `saving`, giữ nguyên bản nháp (`draft`) mà không tự xuất bản; `SingleEditWorkspace.tsx` không vượt baseline `1354` LOC.
  - `PublishBoxPanel.tsx` có `data-testid="publish-box-save-draft"` (nút `Save draft`) và `data-testid="publish-box-primary-action"` (nút `Publish`/`Update`/`Create new`); xóa `● Unsaved` trùng lặp tại dòng `Visibility:` và xóa nút `Edit with Builder` trùng lặp bên trong `PublishBoxPanel`.
  - Gỡ `.od-legacy-scope` khỏi `posts`/`pages`/`cpt` ở `AdminShell.tsx` mà `MediaPicker` và các control khác hiển thị bình thường; nút `Clear value` dùng action gọn không viền hộp + gạch chân và `PanelFieldSliceForm` chuyển `slate-*` → `zinc-*`.
  - `editor_dashboard_media_ux_e2e.py`, `tinymce_editor_e2e.py` và `check-i18n-inventory.json` được cập nhật sạch không còn tham chiếu `entry-save-bar` hay `EntrySaveBar.tsx`.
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

### Slice S03: Dải tab góc phải trên TinyMCE (`HTML` | `Preview` | `Edit with Builder`), Body & `MixedBodyEditor`
- **Dependencies:** S01
- **File Ownership:** `cms/admin/src/features/editor/PanelRegionRenderer.tsx`, `cms/admin/src/features/editor/PanelFieldSliceForm.tsx`, `cms/admin/src/fields/UnifiedFieldForm.tsx`, `cms/admin/src/fields/controls/InlineRichTextEditor.tsx`, `cms/admin/src/fields/controls/TinyMceEditor.tsx`, `cms/admin/src/fields/controls/RichTextControl.tsx`, `cms/admin/src/features/editor/MixedBodyEditor.tsx`, `cms/scripts/editor_dashboard_media_ux_e2e.py`
- **Acceptance Criteria:**
  - Ngay sát mép trên bên phải khung TinyMCE là dải tab gắn liền `[ HTML | Preview | Edit with Builder ]` (`Preview` chọn mặc định cho TinyMCE WYSIWYG, `HTML` chuyển sang `<textarea>` HTML monospace bo góc `border-zinc-300`, `Edit with Builder` mang `data-testid="open-ux-builder-toolbar"` khi `canOpenBuilder` bật; trên `MixedBodyEditor` có `<!-- od:... -->` vẫn gắn tab `Edit with Builder` sát mép trên phải).
  - Không còn hàng nút `Edit with Builder` đứng riêng hay `<label>` lặp tên trường Body sát trên TinyMCE (vẫn giữ `aria-label` đầy đủ), không còn dòng `"Toolbar: Standard formatting"`; bộ đếm byte chỉ hiển thị khi đạt `>= 75%` ngưỡng `maxBytes`.
  - `MixedBodyEditor` truyền `hideLabel` cho `TinyMceEditor` và chuẩn hóa nút `Apply`, `Undo`, `Restore last valid content`, `Retry` & `<select>` sang Tailwind `zinc-300` / `od-accent`; toolbar Oxide của TinyMCE không bị ảnh hưởng; `editor_dashboard_media_ux_e2e.py` cập nhật khớp nhãn tab `HTML` / `Preview`.
- **Rollback:** Revert commit `S03` trên nhánh `feat/post-page-editor-ui-polish`.

### Slice S04: Lưới `9/3` (`xl:col-span-9` / `xl:col-span-3`), Responsive (`1024px` & `390px`), i18n & Token
- **Dependencies:** S01, S02, S03
- **File Ownership:** `cms/admin/src/features/editor/PanelRegionRenderer.tsx`, `cms/admin/src/features/editor/PublishBoxPanel.tsx`, `cms/admin/src/features/taxonomy/TermPickerGroupBody.tsx`, `cms/l10n/opendash.pot`, `cms/l10n/vi.po`
- **Acceptance Criteria:**
  - [`PanelRegionRenderer.tsx#L538-L544`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L538-L544) đổi sang `xl:grid-cols-12` với `xl:col-span-9` (Main) và `xl:col-span-3` (Sidebar); ở `1440×900` vùng chính rộng `~838px` (`9/12`), cột bên rộng `~279px` (`3/12`); dưới `1280px` (`1024×768` & `390×844`) chuyển về 1 cột để TinyMCE đạt `> 650px` ở `1024px` và `0` tràn ngang ở `390px`.
  - Trong `PublishBoxPanel.tsx`, các nút (`Save draft` / `Preview draft`, `Move to Trash` / `Publish`) và nhãn ngày giờ (`Created:` / `Updated:`) dùng `min-w-0`, `flex-wrap`, `tabular-nums`, wrap gọn sạch sẽ trong sidebar `3/12` (`~235–279px`) lẫn Mobile `390×844` mà không tràn hay va chạm.
  - Tại [`PanelRegionRenderer.tsx#L188`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L188), built-in `post` dùng `__("Enter post title...")`, `page` dùng `__("Enter page title...")`, và CPT dùng `metadataLabel(config, 'label', config.label)` đã dịch (tránh `"Enter posts title..."` / `"Enter pages title..."`); tại [`PanelRegionRenderer.tsx#L233`](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx#L233), nhãn Custom path bỏ phần `(custom_path)`.
  - Ở cả `en` và `vi`, toàn bộ chuỗi mới của Editor (`HTML`, `Preview`, `Editor mode`, `Enter post title...`, `Enter page title...`, `Custom path`, `seoRulePassLabel`, `Public URL available after publishing`, `Empty`) hiển thị đồng bộ qua `cms/l10n/opendash.pot` & `cms/l10n/vi.po`, đạt `node cms/scripts/check-i18n.mjs --strict` với `0` lỗi; tên CPT/Field Group do người dùng tự đặt giữ nguyên.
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
  - Chạy E2E liên quan (`editor_dashboard_media_ux_e2e.py`, `tinymce_editor_e2e.py`) hoặc kiểm chứng trình duyệt Chrome thực tế trên Desktop (`1440×900` tại `scrollY=0` và `scrollY=350` xác nhận tỷ lệ `9/3`, dải tab `HTML | Preview | Edit with Builder` & không có `EntrySaveBar`), Tablet (`1024×768`), và Mobile (`390×844`) ở cả 2 ngôn ngữ `en` và `vi` (0 overlap, 0 tràn ngang, 0 chuỗi lỗi i18n, phím tắt `⌘/Ctrl+S`, lưu nháp/xuất bản qua `PublishBoxPanel` và SEO checklist đạt).
  - `git diff --check`
- **Tầng 2:** Để theo đợt release theo [`AGENTS.md`](../../AGENTS.md), không thêm vào Feature PR.
