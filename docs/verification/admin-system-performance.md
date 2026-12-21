# Admin System & Performance · 2026-12-21

[Thiết kế](../designs/admin-system-performance.md) · baseline `d90a880f` · mã sản phẩm `90a296db` · E2E `3d09a909`. Các commit sau 90a296db chỉ bổ sung kiểm thử và tài liệu. macOS 15.8.2 Intel, Rust 1.99.1, Node 24.22.3, Python 3.13. Dùng site tạm, cổng riêng và Chrome headless.

## Kết quả cục bộ

| Kiểm tra | Kết quả |
| --- | --- |
| Tier 0 qua S01–S03 | Rust check và Admin typecheck đạt |
| Tier 1 tĩnh | 17/17 đạt, gồm rustfmt, i18n strict, Admin unit, standards và plans |
| Admin build | Đạt, Vite cảnh báo chunk lớn |
| Rust changed | 1.295 đạt trên 23 binary, 4 bỏ qua, 2 chậm (nextest 28ca7079) |
| Chrome System & Performance | 12/12 tổ hợp màn hình × EN/VI × 1280/390 px đạt |
| Chrome Official Update Center | Đạt ở 1440 và 390 px |
| Full Page Cache | Đạt smoke OFF/ON, Clear trên Chrome, Commerce, SEO, ngôn ngữ và đổi theme |

### Những gì đã quan sát

- Performance lưu khi gạt bằng phím Space. Kiểm tra no-store, lỗi 400/412/428, giữ thay đổi khi phiên khác ghi, Clear và khởi động lại. Ràng buộc khóa ngoại trì hoãn làm COMMIT thất bại trên DB tạm. GET sau lỗi giữ nguyên ETag, cấu hình và quyền sửa.
- Overview xử lý HTTP 503 giả lập rồi thử lại thành công, hỗ trợ sao chép thủ công khi clipboard bị chặn. Kiểm tra hai URL cũ, back/forward, menu mobile, Editor bị từ chối, server cũ thiếu Performance hoặc thiếu thông tin gói đã cài.
- Hai site đọc cùng nguồn ký cục bộ. Plugin chỉ có trên site thứ hai không lọt vào site thứ nhất. Một theme và một plugin chưa cài trên cả hai, có cảnh báo bảo mật, không lọt vào JSON. Site chính có hai plugin cần cập nhật kể cả một plugin tắt, hai plugin đã mới nhất và một bản Core. Giao diện hiện đúng hai nút cập nhật, badge 3. Đã chạy cập nhật, rollback, xác nhận sửa cục bộ, gỡ và cài lại. Yêu cầu cũ bị từ chối, không kế thừa auto-update hoặc rollback.
- Đo ngắn debug song song với Rust, một lượt 3 giây mỗi tổ hợp OFF/ON, 1/16 kết nối, warm/bypass/mixed. Warm ON ghi nhận 475/475 và 872/872 HIT. Mẫu OFF nhỏ, không suy ra hiệu năng release hoặc so trực tiếp với [benchmark V1](full-page-cache.md).

## Chạy lại

Dùng Python đã cài Playwright và Chrome. Từ checkout feature chạy các lệnh sau.

```bash
RUSTUP_TOOLCHAIN=stable python3 cms/scripts/check-tier1-fast.py
npm --prefix cms/admin run typecheck
npm --prefix cms/admin run build
python3 cms/scripts/run-tests.py --changed
cargo build --locked --manifest-path cms/Cargo.toml --bin opendash
export OPENDASH_E2E_BINARY="$PWD/cms/target/debug/opendash"
python3 cms/scripts/e2e/admin/system_performance_e2e.py --binary "$OPENDASH_E2E_BINARY"
python3 cms/scripts/e2e/admin/official_update_center_e2e.py
python3 cms/scripts/full_page_cache_benchmark.py "$OPENDASH_E2E_BINARY" --browser
python3 cms/scripts/full_page_cache_benchmark.py "$OPENDASH_E2E_BINARY" --benchmark --seconds 3 --rounds 1
```

## Giới hạn và đối chiếu thiết kế

- System dùng chung outlet có kiểm tra view. Quick jump đọc menu. HTTP client và shell cập nhật số lượng khi danh sách cài đặt đổi. Hai runner tự tìm file test mới.
- Logic trusted origin trùng một phần với PR #815. Khi tích hợp cần giữ kiểm tra origin ở cả diagnostics và request công khai.
- Chưa ép đủ mọi thứ tự gỡ gói giữa lúc tải, hủy request, restore và thoát Safe Mode đồng thời. Chưa chạy Tier 2 release, thiết bị di động thật, Windows/Linux hoặc Playground.
