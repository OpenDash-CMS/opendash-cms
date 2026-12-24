# Admin Navigation và Bố cục Màn hình Chỉnh sửa

> Tài liệu này tổng hợp thiết kế sản phẩm đã triển khai trong [`AdminShell.tsx`](../../cms/admin/src/shell/AdminShell.tsx), [`AdminShellMenu.tsx`](../../cms/admin/src/shell/AdminShellMenu.tsx), [`router.ts`](../../cms/admin/src/shell/router.ts), [`studioRouter.ts`](../../cms/admin/src/shell/studioRouter.ts), [`commerceRoutes.ts`](../../cms/admin/src/shell/commerceRoutes.ts) và [`SingleEditWorkspace.tsx`](../../cms/admin/src/features/editor/SingleEditWorkspace.tsx). Các chi tiết hợp đồng API/schema xem tại [`ADMIN_NAVIGATION_AND_SINGLE_EDIT.md`](../archive/contracts/ADMIN_NAVIGATION_AND_SINGLE_EDIT.md) và [`ADMIN_REVIEW_2026_11.md`](../archive/contracts/ADMIN_REVIEW_2026_11.md).

## 1. Mục tiêu

Người quen WordPress có thể tìm đúng công cụ trong Admin, quản lý nội dung và chỉnh từng trang theo bố cục nhất quán. Các tính năng mở rộng đăng ký panel/column vào vùng có sẵn theo cấu hình khai báo, không nối thêm panel tùy ý vào màn hình.

## 2. Nhóm Menu Chính, Submenu và Hash Routes

Thanh điều hướng Admin (desktop sidebar thu gọn được + mobile drawer, áp dụng Pure Accordion cho mục cha có submenu và thẻ `<a href>` cho mục lá/mục con; thiết kế tại [`admin-sidebar-site-tools.md`](../designs/admin-sidebar-site-tools.md)) tổ chức thành `Tổng quan` ở đầu trang và **4 nhóm có nhãn rõ ràng** (`Nội dung`, `Giao diện`, `Công cụ website`, `Hệ thống`), kèm lối vào **Hồ sơ của tôi** (`#/users/profile`) và **Đăng xuất** đặt cố định ở chân sidebar (`.od-sidebar-bottom`) và thanh đầu trang để mọi vai trò (kể cả trên mobile) truy cập trực tiếp. Bảng dùng nhãn Tiếng Việt; giao diện mặc định là English (`en`), và nhãn thay đổi theo CMS Language.

| Nhóm | Menu chính | Submenu & Hash Route chính | Quyền |
| --- | --- | --- | --- |
| — | **Tổng quan** | Dashboard (`#/dashboard`) *(cùng trang options/plugin gắn `top_level` nếu có)* | Admin, Editor |
| **Nội dung** (`content`) | **Bài viết** | Tất cả bài viết (`#/posts`) · Thêm mới (`#/posts/new`) · Chuyên mục (`#/posts/categories`) · Thẻ (`#/posts/tags`) | Admin, Editor |
| **Nội dung** (`content`) | **Trang** | Tất cả trang (`#/pages`) · Thêm mới (`#/pages/new`) | Admin, Editor |
| **Nội dung** (`content`) | **CPT tùy chỉnh** | Danh sách (`#/cpt/:typeKey`) · Thêm mới (`#/cpt/:typeKey/new`) · Taxonomy gắn với CPT (`#/cpt/:typeKey/taxonomy/:taxKey`) | Admin, Editor |
| **Nội dung** (`content`) | **Thương mại** *(khi bật Commerce)* | Tổng quan (`#/commerce/overview`) · Sản phẩm (`#/commerce/products`) · Thêm sản phẩm (`#/cpt/product/new`) · Danh mục (`#/cpt/product/taxonomy/product_cat`) · Thẻ (`#/cpt/product/taxonomy/product_tag`) · Thuộc tính (`#/commerce/attributes`, Admin) · Kho hàng (`#/commerce/inventory`) · Đơn hàng (`#/commerce/orders`, `#/commerce/orders/:id`) · Khách hàng (`#/commerce/customers`, Admin) · Mã giảm giá (`#/commerce/discounts`, Admin) · Flash sales (`#/commerce/flash-sales`, Admin) · Đánh giá (`#/commerce/reviews`, Admin) · Cài đặt cửa hàng (`#/commerce/settings?tab=general\|products\|payments\|shipping`, Admin) | Admin, Editor *(mục ghi chú `Admin` chỉ dành cho Admin)* |
| **Nội dung** (`content`) | **Thư viện media** | Media (`#/media`, có liên kết Admin tới Đối soát Media) | Admin, Editor |
| **Nội dung** (`content`) | **Liên hệ** | Biểu mẫu (`#/contact`) · Hộp thư (`#/contact/inbox`, liên thông hai chiều với SMTP) | Admin |
| **Nội dung** (`content`) | **Cấu trúc nội dung** | Loại nội dung (`#/content-structure/content-types`) · Taxonomy tùy chỉnh (`#/content-structure/taxonomies`) · Nhóm trường (`#/content-structure/field-groups`) · Trang tùy chọn (`#/content-structure/options-pages`) | Admin |
| **Giao diện** (`appearance`) | **Theme** | Themes đã cài (`#/appearance/themes`) · Cài theme mới (`#/appearance/themes/install`) · Trình sửa code theme (`#/appearance/themes/editor`) | Admin |
| **Giao diện** (`appearance`) | **Tùy chỉnh giao diện** | OpenDash Studio (`#/studio`, gồm `#/studio/identity`, `#/studio/contact-social`, `#/studio/styles/{colors,typography,layout}`, `#/studio/menus`, `#/studio/reading`, `#/studio/templates-group/:key`, `#/studio/templates/:key`, `#/studio/commerce/templates`, `#/studio/options/{global,theme,custom}/...` và Mode 2 `#/studio/entry/:typeKey/:id`) | Admin |
| **Giao diện** (`appearance`) | **Patterns** | Tất cả Pattern (`#/patterns`) · Thêm Pattern (`#/patterns/new`) · Pattern của Theme (`#/patterns/theme`) · Thư viện Cloud (`#/patterns/cloud`) | Admin |
| **Công cụ website** (`site-tools`) | **SEO** | SEO trang chủ & mặc định (`#/seo`, alias cũ `#/settings/seo`) | Admin |
| **Công cụ website** (`site-tools`) | **Chuyển hướng & 404** | Chuyển hướng (`#/redirects`) · Nhật ký 404 (`#/redirects/404-log`, alias cũ `#/tools/redirects`, `#/tools/404-log`) | Admin |
| **Công cụ website** (`site-tools`) | **Tiện ích** | Lịch sử hoạt động (`#/tools/activity`) · Sao lưu & Phục hồi (`#/tools/backup`) · Chỉ mục tìm kiếm (`#/tools/search`) · Đối soát Media (`#/tools/media-reconcile`) · Hub Publisher (`#/tools/hub-publisher`, chỉ hiện ở chế độ Hub) | Admin |
| **Hệ thống** (`system`) | **Người dùng** | Tất cả người dùng (`#/users`) · Thêm người dùng (`#/users/new`) | Admin *(Editor không thấy các nhóm chỉ dành cho Admin)* |
| **Hệ thống** (`system`) | **Plugins** | Plugins đã cài (`#/plugins`) · Cài plugin (`#/plugins/install`) · Trình sửa code (`#/plugins/:id/code`) | Admin |
| **Hệ thống** (`system`) | **Cài đặt** | Tổng quát (`#/settings/general`) · Đường dẫn tĩnh (`#/settings/permalinks`) · Đa ngôn ngữ (`#/settings/multilingual`) · Thông báo Email SMTP (`#/settings/smtp`) · API & MCP (`#/settings/api`) · Thương mại (`#/settings/commerce`) · Hiệu năng (`#/settings/performance`) | Admin |
| **Hệ thống** (`system`) | **Hệ thống** | Tổng quan (`#/system/overview`, alias cũ `#/tools/health`) · Cập nhật (`#/system/updates`, alias cũ `#/tools/updates`) | Admin |

- Mỗi màn hình có URL riêng hỗ trợ reload, back/forward; ẩn menu không thay thế kiểm quyền server.
- Tổng quát lưu CMS Language (`cms_locale`) toàn site; màn hình Đa ngôn ngữ riêng quản lý ngôn ngữ nội dung, công tắc `multilingual_enabled`, xóa và dọn dữ liệu mồ côi. Tắt đa ngôn ngữ ẩn các công cụ ngôn ngữ phụ nhưng giữ dữ liệu và vẫn cho phép mở màn hình cấu hình này.
- Khu vực `Cấu trúc nội dung` (`#/content-structure/content-types`) dùng để cấu hình schema/field groups/editor layout và quản trị **Bảo trì Thùng rác được giữ lại** (`retained_trash=true`, chỉ Admin, chỉ cho phép xóa vĩnh viễn khi CPT ở trạng thái `provider_inactive`) theo [`entry-lifecycle-bulk-quick-edit.md`](../designs/entry-lifecycle-bulk-quick-edit.md); tuyệt đối không chứa danh sách active hay form nhập liệu entry.
- Danh sách nội dung (`EntryListPage`) có tab/bộ lọc **Thùng rác** (`status=trash`, trả hàng metadata-only) với hành động Chuyển vào thùng rác, Khôi phục (Admin/Editor) và Xóa vĩnh viễn (chỉ Admin, có xác nhận rõ ràng); hỗ trợ **Sửa nhanh** nội tuyến (`QuickEditForm`, một hàng một lúc, lưu qua `PATCH .../metadata` theo múi giờ site) và **Thao tác hàng loạt có giới hạn** (`bulkEntryActions.ts`, tối đa 100 hàng trên trang hiện tại, 1 CPT và 1 ngôn ngữ, chạy tuần tự 1 request tại một thời điểm: Xuất bản/Về nháp cho mọi CPT `draft_publish`, gắn/gỡ/thay thế 1 phân loại, Chuyển vào thùng rác, Khôi phục hàng loạt và Xóa vĩnh viễn hàng loạt chỉ dành cho Admin, kèm phân loại 5 trạng thái kết quả và đối soát mục không chắc chắn trước khi thử lại); mở entry trong Thùng rác qua Single Edit hoặc OpenDash Studio đều trả về trạng thái bị chặn `409 entry_trashed` / `404` và dẫn người dùng quay lại Thùng rác.
- Khi phiên hết hạn (`401`), `EditorDraftStore` quarantine bản nháp và kiểm tra lại quyền hiệu lực (`effective-editor-config`) sau khi đăng nhập lại; logout hoặc đổi tài khoản sẽ xóa sạch bản nháp.

## 3. Các Vùng của Màn hình Single Edit

Áp dụng cho `post`, `page` và các CPT trên desktop (`>= 1024px`):

```text
Thanh màn hình (header_bar): breadcrumb / tiêu đề / Xem trước / Đăng bài hoặc Lưu nháp / Cập nhật
┌──────────────────────────────────┬─────────────────────────┐
│ Tiêu đề nội dung, đường dẫn       │ Xuất bản / trạng thái   │
├──────────────────────────────────┼─────────────────────────┤
│ main_top (panel trên nội dung)    │ sidebar:                │
│ main_primary (nội dung chính /    │ - Thuộc tính / template │
│   mở Page-scoped Builder)         │ - Ảnh đại diện          │
│ main_bottom (panel dưới nội dung: │ - Taxonomy              │
│   nhóm custom fields / SEO)       │ - Nhóm field phụ /      │
│                                   │   Panel mở rộng         │
└──────────────────────────────────┴─────────────────────────┘
```

- Mobile (`< 1024px`) xếp thành 1 cột theo thứ tự `header_bar → main_top → main_primary → main_bottom → sidebar`.
- Các field thuộc nội dung dùng chung trạng thái chưa lưu (dirty state), validation và nút Lưu nguyên tử (`CompositeEntrySaveInput`); các panel hành động độc lập (`PanelKind::Action`) dùng nút và phản hồi riêng.
- Mở Visual Builder cho entry (`page`, CPT có bật Builder) đi vào OpenDash Studio Mode 2 tại `#/studio/entry/:typeKey/:id`, và chỉnh Pattern đi vào `#/studio/entry/pattern/:id` (chỉ Admin; `BuilderWorkspace` tại `#/builder` đã ngừng sử dụng, chỉ giữ HTTP redirect `GET /builder` → `/admin/#/studio` và chuyển hướng hash tương thích cho Pattern sang `#/studio/entry/pattern/:id`).
