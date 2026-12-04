# Themes của website

Thư mục cấp gốc lưu các thư mục theme trực tiếp của Theme Format V1 (`manifest_version: 1`) theo mô hình Direct Package Storage (`0069`), tách biệt khỏi mã nguồn trong [`cms/`](../cms/README.md).

- **Bố cục lưu trữ:** Mỗi theme đã cài nằm trực tiếp tại `themes/<slug>/` (staging tạm trong `runtime/staging/`) và được theo dõi trong bảng `installed_packages` (`themes/.gitignore` giữ nội dung ngoài Git).
- **Cơ chế hoạt động & Quản lý:** Hỗ trợ cài theme ZIP qua Admin (`#/appearance/themes`), chỉnh sửa trực tiếp theme thư mục / Admin Theme Code Editor / `--dev-theme` hot-reload, và kiểm tra offline bằng `opendash --check-theme <path>`. Tài nguyên công khai phục vụ qua URL đọc được `/themes/<slug>/...` (giữ tương thích route cũ `/theme/...`). Toàn bộ file theme cài đặt bị `.gitignore` bỏ qua (chỉ giữ `README.md`). Xem [`docs/designs/direct-package-and-calendar-media-storage.md`](../docs/designs/direct-package-and-calendar-media-storage.md) và [`docs/designs/live-editable-auto-discovered-themes.md`](../docs/designs/live-editable-auto-discovered-themes.md).
