# Full Page Cache cho khách ẩn danh

- **Document ID:** `full-page-cache`
- **Status:** Draft
- **Author:** Aster
- **Date:** 2026-12-21
- **Baseline:** origin/main 1544e4d8 · feat/full-page-cache
- **Migration:** None. Không thêm dependency, dịch vụ, DB hay đổi plugin ABI.

## Mục tiêu và quyết định

Giảm thời gian chờ HTML và CPU khi nhiều khách đọc cùng một trang. Giữ một binary, mỗi AppState một cache RAM. V1 thí điểm site nội dung Production, bật bằng OPENDASH_FULL_PAGE_CACHE=1 khi khởi động, mặc định tắt. Không có nút cấu hình mới. Đo trước khi mở mặc định. Không hứa loại bỏ SQLite, vì vẫn cần kiểm tra xuất bản, locale, quyền và redirect. Đĩa tăng chi phí đồng bộ và dọn dẹp, CDN thay đổi biên tin cậy và cần purge ngoài tiến trình. Hoãn cả hai, cùng prewarm, stale-while-revalidate và purge từng URL.

## Luồng và ranh giới

- Chụp SiteCacheEpoch trước mọi đọc phụ thuộc site, truyền cùng request qua public.rs (GET / và fallback) tới render. Luôn giữ middleware vận hành, kiểm tra origin, rate limit, SEO, canonical redirect, route và publication. Tra ngay trước render index_home hoặc render_entry_response_with_cache, sau khi xác định trang chủ hợp lệ hoặc entry post/page published. Cả home tĩnh và home danh sách, kể cả đường dẫn locale đã resolve. Không suy ra eligibility chỉ từ URL.
- Chỉ GET chính tắc, origin cấu hình được xác thực, không query, Cookie bất kỳ, Authorization, Range, điều kiện If-*, yêu cầu bỏ cache, preview, customer hoặc cart token. Bỏ qua Dev, Safe, maintenance/restore, host lạ, alias, đường dẫn mơ hồ. Loại API, admin, tìm kiếm, archive, taxonomy, sitemap, CPT, Commerce, redirect, lỗi. V1 bỏ qua cả site bật Commerce và site có extension render/asset động hoặc theme functions có thể tác động render. Không biết chắc thì render thường.
- Khóa gồm site ngầm theo AppState, origin chuẩn (scheme, host, port), locale, canonical path, loại home/index/entry + ID, revision theme và epoch. Không tin forwarded headers tùy ý. Chỉ dùng dữ liệu đã xác thực. Không biến thể theo cookie, thiết bị, IP, thời gian hoặc header khác. Nếu render dùng các đầu vào này thì bỏ qua.
- MISS chạy pipeline cũ. Chỉ nhận kết quả thành công 200 HTML công khai có dấu xác nhận từ renderer. Theo dõi cả shell, part, block lồng và dữ liệu liên kết bằng allowlist thành phần xác định. Mọi form, token, nội dung theo giờ, hook chưa chứng minh tĩnh, cart_used, fallback lỗi, thành phần lạ đều từ chối lưu. Kiểm tra form cuối bằng contains_html_form_tag bổ sung cho cờ render. Không dùng quét chuỗi làm bằng chứng an toàn. Chỉ ghi sau khi xác nhận response cuối trong route không private, Set-Cookie, Vary ngoài Cookie, redirect hoặc header đặc thù chưa hỗ trợ.
- Lưu HTML UTF-8 đã finalize mọi placeholder + cờ form trước public_csp.rs, không lưu HTTP response. HIT dựng lại bằng rendered_layout_with_csp_policy với policy hiện hành, apply_preview_theme_response_headers, giữ admin_bar ngoài cache và middleware nén như cũ. Đảm bảo tương đương header và body. Giữ no-store và Vary Cookie ra mạng theo [RFC 9111 §5.2.2.5](https://www.rfc-editor.org/rfc/rfc9111.html#section-5.2.2.5). Không replay nonce theo request. Nếu không chứng minh tương đương thì bypass.
- Epoch đổi thì xóa lười toàn bộ khi truy cập kế, kiểm tra lại dưới khóa khi lấy và ghi, từ chối ghi nếu khác epoch đầu vào. Không phục vụ stale khi lỗi. Clear caches tăng epoch trước khi dọn RAM ngay, không cho render cũ ghi lại. Request đang trả dở có thể hoàn tất. Rà soát commit trước khi bật theo bảng writer gồm HTTP/MCP, worker, Studio, menu, SEO, locale, media, theme, restore, redirect, settings, quyền hiển thị và publish theo lịch. Thiếu bump sau commit thì bổ sung hoặc loại đường phụ thuộc. Draft có thể làm nguội cache nhưng không lộ bản nháp. Chỉ hỗ trợ một tiến trình ghi qua CMS, không hỗ trợ sửa file/SQLite ngoài luồng.
- LRU giới hạn đồng thời 32 MiB payload, 256 trang, 512 KiB/trang, khóa tối đa 4 KiB, TTL tuyệt đối 60 giây theo Instant. Đây là điểm khởi đầu, RSS còn gồm metadata và request đang chạy. Không giữ khóa trong await. Một leader mỗi khóa, tối đa 32 khóa đang tạo, follower đợi tối đa 150 ms rồi tra lại hoặc render thường không ghi. Hủy/lỗi đánh thức follower bằng guard, cách ly epoch. Quá tải hoặc cache lỗi thì phục vụ theo luồng gốc.
- System health đọc diagnostics có quyền sẵn có, hiển thị bật/tắt, số trang, byte, HIT/MISS/BYPASS, số lần loại bỏ, nhóm lý do bỏ qua, tỷ lệ HIT/(HIT+MISS) và HIT/tổng lượt HTML được xét. Mỗi request đếm một kết quả cuối. Bộ đếm từ lúc chạy, Clear giữ thống kê, restart reset. Không ghi URL, cookie hay ID khách. Không thêm debug header công khai.

## Detailed Implementation Plan

### Slice S01: Audit và bộ nhớ
- **Dependencies:** Baseline. Lập ma trận writer và thành phần render trước khi mở eligibility.
- **File Ownership:** opendash-server/src/page_cache.rs (new), AppState, opendash-engine/src/storage/ nếu thiếu bump, runtime startup.
- **Acceptance Criteria:** Mặc định tắt, kiểm soát byte, TTL, epoch, đồng thời và drop. Không thêm SQL ngoài storage.
- **Rollback:** Tắt cờ và restart.

### Slice S02: HTML công khai
- **Dependencies:** S01.
- **File Ownership:** server routes/public.rs, seo.rs, public_content/{services,index_home_render,assets_and_sitemap/render_entry_response_with_cache}.rs, public_csp.rs, renderer eligibility.
- **Acceptance Criteria:** Home và post/page trên fixture thực có hit, giữ header, draft và mọi bypass. Không bỏ qua tác dụng phụ của hook.
- **Rollback:** Bỏ nối cache, dùng renderer gốc.

### Slice S03: Vận hành và chứng cứ
- **Dependencies:** S02.
- **File Ownership:** routes/operations/diagnostics.rs, admin/src/api/operations.ts, features/system/SystemStatus.tsx, i18n, server tests, docs/verification.
- **Acceptance Criteria:** Clear và số liệu đúng, có benchmark đối chứng, hướng dẫn bật/tắt và giới hạn hỗ trợ.
- **Rollback:** Ẩn phần thống kê, giữ API cũ và tắt cờ.

### Verification Plan

- Tầng 0 giữa slice chỉ python3 cms/scripts/run-tests.py --check và npm --prefix cms/admin run typecheck nếu sửa Admin. Cuối tính năng sync origin/main một lần, chạy check-tier1-fast.py, npm --prefix cms/admin run build, run-tests.py --changed, git diff --check, E2E site riêng và drift report. Tầng 2 theo đợt release.
- Test clock giả, eviction, giới hạn byte, concurrent cold burst, timeout, cancel, clear giữa render, commit giữa đọc và ghi. So sánh OFF/MISS/HIT HTML và headers, phân biệt host/locale, GET/HEAD, query, redirect, 404, preview, CSP, form, theme hook, hai khách, admin bar, giỏ hàng, restore, Dev/Safe. Warm rồi sửa menu/Builder, lưu draft, publish, unpublish, đổi theme, xóa media, ghi MCP. Request mới sau thao tác thành công phải thấy đúng trạng thái. Sai một ca riêng tư hoặc freshness thì không phát hành.
- Cùng binary release, site tách biệt, fixture chủ index và chủ tĩnh, post/page, theme thực, đo OFF và ON xen kẽ 3 lượt 60s sau warm-up, concurrency 1 và 16. Báo p50/p95 TTFB, throughput, CPU, RSS, SQL/request, hit và bypass cho traffic lặp, hỗn hợp cookie/query, nhiều URL và có ghi. Mục tiêu thử nghiệm p95 warm giảm ≥30% trên trang nặng và p95 bypass tăng ≤5%. Nếu không đạt, giữ tắt và phân tích trước khi mở rộng.
