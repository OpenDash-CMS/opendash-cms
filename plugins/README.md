# Plugins của website

Thư mục cấp gốc lưu các thư mục plugin trực tiếp của OpenDash (`plugins/<slug>/`) theo mô hình Direct Package Storage (`0066` / `0069`), tách biệt khỏi mã nguồn trong [`cms/`](../cms/README.md).

- **Bố cục lưu trữ:** Mỗi plugin đã cài nằm trực tiếp tại `plugins/<slug>/` (staging tạm trong `runtime/staging/`) với descriptor `installed_packages`; hỗ trợ cả plugin **WebAssembly (`Wasmi =2.0.0`, `manifest_schema: 1..=4`)** lẫn plugin **JavaScript zero-build (`plugin.js` trên `Boa =0.22.0`)**, chạy cô lập trong `--plugin-worker`.
- **Quản lý & Ví dụ:** Cài/bật/tắt/gỡ plugin qua Admin (`#/plugins`) hoặc kiểm tra/đóng gói CLI bằng `opendash check --plugin <path>` / `opendash --check-plugin <path>`. Tài nguyên công khai khai báo hợp lệ (`public_assets`) được phục vụ qua `/plugins/<slug>/assets/...`. Xem ví dụ [Rust SEO Plugin](../cms/examples/plugins/rust-seo-plugin/README.md), [Sample Plugin (AssemblyScript)](../cms/examples/plugins/sample-plugin/README.md) và hợp đồng [`docs/contracts/PLUGIN_ABI.md`](../docs/contracts/PLUGIN_ABI.md). Nội dung runtime bị `.gitignore` bỏ qua (chỉ giữ `README.md`).
