## full-page-cache.md

*   **[Medium] Intentional deviation**: Chìa khóa còn phụ thuộc thế hệ maintenance và phiên bản SQLite. Một kết nối chỉ đọc riêng theo dõi cả các lần ghi không liên quan.
    *   Design: docs/designs/full-page-cache.md:21,24,37–47 yêu cầu kiểm chứng từng writer với SiteCacheEpoch.
    *   Code: cms/crates/opendash-engine/src/storage/page_generation.rs:1–29 và cms/crates/opendash-server/src/routes/public_content/page_cache.rs:110–227. Khóa bất đồng bộ tuần tự hóa riêng thao tác đọc PRAGMA. Khóa LRU không giữ qua await.
    *   Record: d7df0f31, chú thích đầu page_generation.rs.
    *   Priority: Ngăn tái sử dụng sau commit thiếu bump nhưng tăng số truy vấn và có thể làm giảm tỷ lệ HIT ở site ghi nhiều.
    *   Proposed action: Design correction

*   **[Medium] Intentional deviation**: Giới hạn ở Starter trùng digest và site không có plugin đang bật. Chỉ nhận danh sách bài trên index theo thứ tự xuất bản giảm dần. Cho phép loop-item trực tiếp trong entry-related trên bài đơn.
    *   Design: docs/designs/full-page-cache.md:20,49–53 giới hạn loop-item cho index, loại extension động và liệt kê list tĩnh.
    *   Code: cms/crates/opendash-engine/src/page_cache/audit.rs:41–94,113–125 và cms/crates/opendash-server/src/routes/public_content/page_cache.rs:207–218.
    *   Record: d7df0f31, 9681729c và chú thích về Starter single-post tại audit.rs:84.
    *   Priority: Thay đổi phạm vi site có HIT và cho phép một quan hệ cha con cần thiết để cache bài đơn.
    *   Proposed action: Design correction

*   **[Medium] Unexplained deviation**: Thiếu bộ đếm SQL/request và đo tải riêng cho từng loại trang.
    *   Design: docs/designs/full-page-cache.md:89 yêu cầu SQL/request, home tĩnh, index, post và page.
    *   Code: cms/scripts/full_page_cache_benchmark.py:95–126,281–331,359–367 kiểm tra cả bốn loại, đo tải lặp trên index và đo post/page trong hỗn hợp. Không tìm thấy bộ đếm SQL toàn request trong server.
    *   Priority: Không thể quy phần thời gian tiết kiệm cho số truy vấn hoặc suy rộng p95 index sang home tĩnh.
    *   Proposed action: Code change

*   **[Medium] Unexplained deviation**: Chưa thử riêng mọi biến thể của các đường ghi và render với cache bật.
    *   Design: docs/designs/full-page-cache.md:37–47,61,88 yêu cầu ma trận đầy đủ.
    *   Code: cms/scripts/full_page_cache_writers.py:23–155, cms/scripts/full_page_cache_benchmark.py:97–269 và cms/crates/opendash-server/tests/full_page_cache.rs:21–98. Không thấy ca bật cache kết hợp plugin hook, preview có xác thực, giỏ thật, chỉnh taxonomy, import/bulk hay giao diện nối server cũ.
    *   Priority: Chưa đủ chứng cứ để mở rộng ngoài thí điểm hoặc bỏ các guard bảo thủ.
    *   Proposed action: Code change

*   **[Low] Intentional deviation**: Theo dõi tài liệu render bằng Tokio task-local, dùng lại hàm CSP và loại mọi form trước khi lưu, nên HIT luôn truyền false cho cờ form.
    *   Design: docs/designs/full-page-cache.md:23,33,75 dự tính sửa RenderBudget, nonces.rs và public_csp.rs, lưu cờ form.
    *   Code: cms/crates/opendash-engine/src/page_cache/audit.rs:1–40,95–107, cms/crates/opendash-engine/src/page/node_renderer.rs:417,464–466 và cms/crates/opendash-server/src/routes/public_content/page_cache.rs:307–344.
    *   Record: 4d51d141 và chú thích đầu audit.rs.
    *   Priority: Nếu chuyển render sang task con cần truyền bằng chứng tường minh hoặc từ chối lưu.
    *   Proposed action: Design correction

*   **[Low] Unexplained deviation**: Bỏ qua mọi Cache-Control và Pragma của request. HTML quá lớn bị loại trước publish nên có thể được đếm là dynamic.
    *   Design: docs/designs/full-page-cache.md:31,60 liệt kê chỉ thị cụ thể và nhóm capacity.
    *   Code: cms/crates/opendash-server/src/routes/public_content/page_cache.rs:43–61,237–250,334–340.
    *   Priority: Giảm tỷ lệ HIT với một số client và ảnh hưởng diễn giải số liệu giới hạn bộ nhớ.
    *   Proposed action: Code change
