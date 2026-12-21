# Full Page Cache V1 · kiểm chứng ngày 2026-12-21

[Spec đã duyệt](../designs/full-page-cache.md) · [Đối chiếu thiết kế](2026-12-21_DRIFT_REPORT.md) · Nền `1544e4d8` · Rust `fd7a53ae` · bộ đo `1885535e`.

## Phạm vi vận hành

Mặc định tắt. Để thử trên site nội dung Production, dùng một tiến trình, cấu hình public origin của site trùng origin listener tin cậy, dùng Starter nguyên bản, tắt Commerce và các plugin. Khởi động với `OPENDASH_FULL_PAGE_CACHE=1`. Dùng trình duyệt sạch cookie, truy cập trực tiếp hai lần cùng URL chuẩn không query. Kiểm tra chênh lệch MISS rồi HIT ở **Utilities → System health** sau khi Refresh. Nếu không thấy HIT, xem nhóm lý do bỏ qua. Reload có thể gửi Cache-Control và bị bỏ qua.

**Clear caches** tăng epoch, dọn HTML ngay và giữ bộ đếm. Sau restart cache trống và thống kê bắt đầu lại. Gỡ biến hoặc đặt bằng 0 rồi khởi động lại để tắt. Không có migration, dịch vụ cache, thay đổi CDN hay thao tác trên demo. Giới hạn mỗi site là 256 trang, 32 MiB HTML, 512 KiB mỗi trang, TTL 60 giây. RSS còn bao gồm bộ nhớ khác và request đang chạy.

Mỗi HIT vẫn kiểm tra định tuyến, quyền công khai, cấu hình, phiên bản dữ liệu, CSP và middleware. Chỉ dùng lại HTML, giữ `no-store` và `Vary: Cookie`. Không dùng cho ghi trực tiếp ngoài CMS, nhiều tiến trình hoặc theme tùy biến. Cơ chế không bảo đảm tăng tốc với khách mang cookie hoặc site có nhiều ghi nền.

## Đối chiếu writer và đường đọc

Xem [các điểm ghi trong storage](../designs/full-page-cache.md#ma-trận-mở-quyền-lưu-html). Mọi nhóm bên dưới dùng cùng hai lớp bảo vệ. Epoch thay đổi khiến lần truy cập kế dọn cache. Mỗi lần đọc phiên bản SQLite dùng cùng một kết nối chỉ đọc theo site. Commit từ kết nối khác thay đổi khóa ngay cả khi writer không bump epoch. Mục cũ có thể còn chiếm chỗ tới khi hết TTL, đổi epoch hoặc bị LRU loại. Kiểm tra lại trước khi trả HIT và trước khi lưu. Không gắn phiên bản mới cho HTML tạo từ dữ liệu cũ.

| Nhóm và điểm ghi | Kiểm tra riêng khi bật cache | Giới hạn bằng chứng |
| --- | --- | --- |
| Entry, bản dịch, danh sách · entries/body_and_refs, entry_lifecycle, revisions | Tạo draft, publish rồi rút bài, kiểm tra index và URL riêng. Tách nội dung Anh và Việt. | Chưa tách riêng import, bulk, worker và từng thao tác revision. |
| Menu · menu/items_and_slots | Thêm menu, gắn slot, kiểm tra nhãn trước và sau. | Chưa thử từng loại đích ẩn. |
| Studio, theme · overrides, settings/theme_options, package_installations | Sửa Builder trang chủ, Theme Options, đổi sang Storefront rồi quay về Starter. | Giới hạn theo digest Starter. Không mở rộng sang theme khác. |
| Settings · settings/general, reading, public_site, locales, commerce_settings | Thiếu origin, đổi home, đa ngôn ngữ, bật/tắt Commerce, lỗi SQLx giải mã giá trị Commerce khi cold và warm. | Lỗi dữ liệu trên site tạm dẫn tới HTTP 500, tăng error, không tăng HIT/MISS. Không mô phỏng từng lỗi I/O. |
| Media và taxonomy · media, taxonomy | Xóa ảnh chưa tham chiếu sau khi làm nóng, kiểm tra lần đọc kế không HIT. | Chưa thử từng biến thể ảnh đang dùng, thay file hay sửa term với cache bật. |
| SEO, URL · seo | Cập nhật title bằng Admin và MCP, xác nhận HTML mới. Kiểm tra redirect 301 và 404. | Chưa thử mọi biến thể canonical. |
| Blueprint, restore, extension · blueprint, settings/extension_settings, operations/restore_and_maintenance | Backup, restore vào thư mục mới, kiểm tra Safe Mode rồi kích hoạt. Dev Mode bỏ qua cache. | Chưa phối hợp từng hook, Blueprint hoặc lỗi giữa activation với cache bật. |

Unit và integration test kiểm tra TTL theo Instant, LRU, byte, giới hạn 32 lượt tạo đồng thời, follower nhận HIT, timeout, leader bị hủy, clear khi đang tạo, epoch đổi và commit ngoài epoch. Có kiểm tra tài liệu lồng chứa form, sort ngẫu nhiên, Host trùng, scheme sai, cookie rỗng, response private hoặc Set-Cookie. Chưa thử mọi tổ hợp preview, giỏ hàng thực, server cũ hay mọi thời điểm commit giữa hai bước HTTP. Không dùng kết quả này để bật mặc định.

## Chạy lại

Từ gốc worktree, dùng Python có Playwright và Chrome. Các script tự tạo site tạm và cổng riêng, tự dọn sau khi chạy. Bài thử SQLite cố ý tạo dữ liệu sai kiểu trong site tạm duy nhất.

```sh
npm --prefix cms/admin run build
cargo build --manifest-path cms/Cargo.toml --locked --release -p opendash-server --bin opendash
python3 cms/scripts/full_page_cache_writers.py cms/target/release/opendash
python3 cms/scripts/full_page_cache_benchmark.py cms/target/release/opendash --browser --benchmark
```

## Phương pháp đo

macOS 15.8.2 x86_64, Rust 1.99.1, Node 24.22.3, Python 3.13. Một binary chạy trên loopback. Mỗi lượt dùng OFF rồi ON, khởi động lại và làm nóng trước khi đo. Ba lượt, mỗi ô 60 giây, 1 hoặc 16 kết nối HTTP. Thống kê trung vị của ba giá trị từng cột, không gộp các phân vị thành phân vị của toàn bộ request.

- **Warm** lặp lại trang chủ danh sách Starter có 12 bài trong cơ sở dữ liệu.
- **Bypass** cùng trang với cookie. **Mixed** chọn từ 14 URL gồm index, page và 12 post, xác suất 20% cookie, 20% query, một luồng cập nhật settings khoảng mỗi giây khi theo kịp.
- Thời gian từ lúc gửi request đến lúc đọc xong header xấp xỉ TTFB. RPS gồm cả đọc body và thời gian thao tác ghi. CPU là giây CPU tiến trình server. RSS lấy số lớn hơn ở đầu và cuối mỗi ô, có thể bỏ sót đỉnh giữa chừng. Binary chưa có bộ đếm SQL/request. Kết quả cục bộ không dự báo độ trễ qua Internet.

## Kết quả đo

[36 mẫu gốc](full-page-cache-benchmark.csv). Mỗi cặp số theo thứ tự **OFF → ON**. Ba cột cuối đếm tổng khi bật qua ba lượt. Khi tắt tất cả request trong mẫu đều là BYPASS.

| Tải | Kết nối | p50 ms | p95 ms | Δ p95 | RPS | CPU s | RSS MiB | HIT | MISS | BYPASS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| warm | 1 | 136.46 → 2.20 | 156.06 → 3.05 | -98.04% | 7.21 → 415.30 | 62.93 → 60.10 | 108.10 → 91.20 | 74413 | 3 | 0 |
| warm | 16 | 861.98 → 15.83 | 969.51 → 20.12 | -97.92% | 18.36 → 968.41 | 308.02 → 215.60 | 214.20 → 179.90 | 177226 | 3 | 45 |
| bypass | 1 | 137.09 → 137.23 | 157.20 → 156.05 | -0.73% | 7.17 → 7.13 | 63.11 → 63.06 | 116.90 → 115.60 | 0 | 0 | 1287 |
| bypass | 16 | 854.01 → 852.43 | 949.20 → 946.20 | -0.32% | 18.61 → 18.65 | 308.51 → 307.96 | 221.60 → 221.60 | 0 | 0 | 3369 |
| mixed | 1 | 159.94 → 159.44 | 182.72 → 184.93 | +1.21% | 6.41 → 7.09 | 62.67 → 62.78 | 124.10 → 125.40 | 131 | 610 | 532 |
| mixed | 16 | 1021.43 → 998.66 | 1175.14 → 1196.17 | +1.79% | 16.03 → 17.36 | 305.83 → 306.64 | 237.30 → 234.90 | 220 | 270 | 2660 |

Hai ngưỡng thử nghiệm đều đạt trên fixture. P95 warm giảm trên 30% và p95 bypass tăng dưới 5% ở cả hai mức tải. Với mixed, p95 tăng 1,21–1,79% dù throughput tăng. Tỷ lệ HIT trên tổng request mixed ở 16 kết nối chỉ đạt 220/3150 (6,98%). Ghi settings thường xuyên làm mất khả năng tái sử dụng trên nhiều URL. Không dùng kết quả warm để ước tính hiệu năng toàn site. Tổng HIT + MISS + BYPASS bằng số request ở cả 36 mẫu.

## Kết quả kiểm tra

- Tầng 0 đạt ở S01 và S02. Tầng 1 đạt 17/17 cổng với Python 3.13 sau khi Python hệ thống thiếu tomllib. Admin build gồm tsc và Vite đạt, 536 module, còn cảnh báo kích thước chunk.
- `run-tests.py --changed` chọn toàn workspace. Lượt đầu dừng vì timeout Commerce. Lượt điều tra phát hiện tràn stack ở handler public và bị gián đoạn do biên dịch đè binary đang chạy. Đã chuyển các future lớn lên heap trong `fd7a53ae`. Chạy lại toàn bộ bằng `cargo nextest run --manifest-path cms/Cargo.toml --locked -j 3 --workspace --lib --tests --no-fail-fast`, dùng TMPDIR vật lý, template DB riêng, OPENDASH_DEBUG_FAST_TEST=1, RUST_TEST_THREADS=4, TOKIO_WORKER_THREADS=2, stack mặc định. Kết quả 1.290 đạt, 4 bỏ qua, 0 lỗi trong 1.464,764 giây.
- Release build đạt, SHA-256 `6c5c5367dac767a8bd64b27be2e7edd7da1c9b7c88a23e866dde1847df9f480e`. Cargo cảnh báo tương thích tương lai với proc-macro-error2 2.0.1.
- Cả hai script trên đạt. Chrome 1280 và 390 px không tràn ngang, Clear caches trả thành công và đưa số trang về 0. HTML OFF/ON cùng hash cho index, page, post, home tĩnh. Mỗi nhóm 5 lượt ON có ít nhất một MISS và một HIT. Body và các header ngoại trừ Date, Connection khớp giữa lượt lạnh và các lượt kế trong cùng chế độ. Xác nhận thanh Admin chỉ xuất hiện với phiên đăng nhập và không đi sang khách ẩn danh.
- Chưa chạy Tầng 2 toàn workspace release. Không triển khai hoặc bật cache cho site thật.
