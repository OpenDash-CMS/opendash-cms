# Performance V1.1.1 — Trạng thái cache, ảnh nổi bật và Diagnostics

- **Status:** Approved
- **Approved By:** Owner (Thiên Trần)
- **Approval Evidence:** “Mình duyệt spec Performance V1.1.1 nhé. Bạn triển khai trọn gói cả 5 slice, chạy Tier 1, E2E desktop/mobile, benchmark trước và sau trên cả 3 theme rồi mở PR cho mình nhé.”
- **Document ID:** performance-v1-1-1
- **Author:** Aster · feat/performance-v1-1-1 · nền 95ec8f28 · 22/12/2026
- **Owner direction:** Owner đã duyệt phạm vi năm slice, tách bản vá Gốm Làng Mộc và duyệt prototype Diagnostics, Cache. Spec đã được duyệt sau hai vòng Goldfish.
- **Goldfish Review:** [Hai vòng đã hoàn tất](../verification/performance-v1-1-1/goldfish_review_report.md). Đã tiếp nhận toàn bộ đề xuất, không còn phát hiện mở.
- **Migration:** Không đổi schema, ABI, phiên bản dependency, mặc định hay cài đặt site.
- **UX baseline:** SHA-256 của prototype đã duyệt, theo thứ tự index.html, app.js, review.css, v11.css
  - prototype/index.html `9d9f923e3cff343b9ef9bbfee13769cf50f3d265142ae10027219efaa3092623`
  - prototype/app.js `e7df8763feb6fea2020c70d8236f51e5d1372b579eec3b9a5d3ebc07681eed79`
  - prototype/review.css `82d0a8c13aaf463772ca89e71ed1295a5bfb3ac752dba01b5bfe9663f2129849`
  - prototype/v11.css `c92c3f0df4879fce1e5e2c969907049fefe2e5d2e7fced50ac7dd5706af7a1cd`

## Overview

Tiếp nối [V1.1](performance-v1-1.md), giữ bốn tab Cache, Images, Videos, Diagnostics và các hợp đồng V1.1 trừ ngoại lệ retry tự động bên dưới. Người quản trị thấy vì sao HTML khách bị bỏ qua, ảnh gốc nào đáng xem lại và liệu warm đã chuẩn bị được trang. Chỉ tăng ưu tiên ảnh khi biết vai trò render và qua kiểm chứng đa thiết bị.

## The Problem

[Tái hiện trên asp819](../verification/performance-v1-1-1-research.md) cho thấy hai theme ngoài Starter cùng báo extension, ảnh nổi bật Starter bị bỏ qua trên desktop nhưng nằm dưới màn hình mobile, ảnh gốc 1.947.840 B có thể chỉ tải 17.476 B. Warm thành công cả ba lần publish thường nhưng mất kết quả khi có ghi xen kẽ. Trên Chrome trì hoãn poster và native cùng có 0 request trước cuộn, 1 sau cuộn.

## Goals

Giải thích đúng từng trạng thái và mức độ chắc chắn. Giảm bỏ sót ứng viên ảnh chính trên Starter. Giới hạn chi phí retry. Chứng minh tác động bằng dữ liệu có thể chạy lại.

## Non-Goals

Không mở rộng allowlist FPC, tự đổi theme, sửa ZIP Gốm Làng Mộc, thay bộ kiểm tra HTML, đo mạng từ Admin, thêm tab, dịch vụ nền, telemetry hay triển khai lên Playground. Lỗi 500 khi thiếu cover_url thuộc Theme Studio riêng. Không hứa tăng tốc mọi thiết bị.

## Critical User Journeys (CUJs)

1. Bật FPC trên Storefront, lưu rồi xem lý do Inactive, mở Check page và Analyze đường dẫn thật. Trở về Cache giữ bản nháp. Trên Starter warm trang chủ rồi kiểm tra khách đã có bản lưu trước khi phát sinh HIT.
2. Từ cảnh báo ảnh gốc, chọn View files, mở một mục để đối chiếu kích thước, biến thể và loading. Mở đúng block Studio khi đủ quyền trên desktop. Trên mobile chuyển đến Images hoặc Videos.
3. Xuất bản bài có ảnh khi đang có ghi khác. Xem một kết quả cuối cho từng đích. Khi trang thay đổi liên tục thấy lý do bỏ qua, khách không nhận HTML cũ.

## Technical Plan (Architecture)

Quy ước A = cms/admin/src, E = cms/crates/opendash-engine/src, S = cms/crates/opendash-server/src, P = /api/admin/settings/performance. Dùng A/api/client.ts cho Admin, SQL chỉ trong E/storage, giữ Core thuần. Mọi trường mới chỉ bổ sung, đọc được khi server cũ thiếu trường. Giữ admin, CSRF cho POST/PUT, If-Match của thao tác đang yêu cầu, no-store cả lỗi, kiểm tra quyền ở server. Không ghi URL riêng, khóa, nội dung hay ID nội bộ vào phản hồi công khai.

### Cache và Admin Bar

GET P vẫn lấy snapshot đã lưu. Dùng state hiện có của Window (E/page_cache/policy.rs dòng 54–74). Ưu tiên lỗi đọc Unavailable, sau đó Disabled, Inactive khi bị chặn, Limited khi từ chối nội dung/dung lượng, Active khi đã HIT, còn lại Warming up. Chỉ nói chưa có lưu lượng đủ điều kiện khi hits và misses của cửa sổ đều bằng 0. Có MISS nhưng chưa HIT thì nói đang chờ HIT. Warming up khác job đang chạy. Refresh không thay draft, lỗi giữ số cũ có nhãn lần đọc trước hoặc —. Tôn trọng can_edit, can_clear, khóa thao tác khi không biết quyền. 401 giữ draft qua đăng nhập, 412 báo xung đột và cho tải lại có xác nhận.

Chung một phân loại từ site_check và guest_key. Giữ thứ tự thực thi, không sắp xếp lại server. Snapshot thêm dev nếu có, khi cache.status hợp lệ kiểm observe (check_failed) rồi thêm lỗi đầu từ site_check (resolve origin, đọc scope có thể thiếu trả unsupported_theme, commerce, origin cấu hình, extension, xác minh theme), cuối cùng nối blocked_by theo policy. UI dùng runtime.state, hiển thị nguyên nhân chính theo thứ tự blocked_by đầu tiên, check_failed, lý do đầu còn lại, liệt kê các lý do khác một lần. HTTP 200 enabled + check_failed vẫn Inactive, 503 config_unavailable hiện Unavailable và khóa ghi. Kiểm kết hợp dev + check_failed + maintenance và commerce + origin_mismatch. Tỷ lệ dùng runtime.eligible_hits và runtime.eligible_misses từ observed_since. Thanh hoạt động dùng stats.hits, misses, bypasses từ lúc khởi động, clear không reset, tổng 0 thì thanh rỗng. Giữ nguyên ID, digest, matches_live_theme và guard từng request. GET P/guest-status và từng kết quả warm thêm detail tùy chọn thuộc unsupported_theme, extension, commerce, generation_changed khi có bằng chứng. Giữ state, outcome, reason cũ kể cả extension và dynamic, bộ đếm cũ không tách hồi tố. Không suy đoán plugin cụ thể. Với theme chưa xác minh gợi ý Starter tích hợp, extension gợi ý kiểm tra tương thích, commerce giải thích nội dung cá nhân hóa, lỗi đọc gợi ý Refresh. Mã lạ dùng câu chung. Admin Bar dùng cùng nghĩa, không đưa dữ liệu vào HTML khách. Peek không render, tăng stats hay chạm LRU.

Cache bên trái có công tắc, badge, giải thích và hành động, tỷ lệ hits/(hits+misses) cùng cửa sổ (mẫu rỗng dùng —), số trang và bộ nhớ HTML đã dùng/giới hạn, Refresh, auto warm và phạm vi, Warm now chỉ trang chủ, TTL và RAM. Khóa warm kèm lý do khi Disabled, Inactive hoặc Unavailable, server vẫn kiểm tra lại theo hợp đồng cũ. Sự cố job hiện riêng, không ghi đè trạng thái site. Bên phải là Cache activity với thanh tỷ trọng HIT/MISS/bypass cùng kỳ, số và lý do, Check page sang Diagnostics, Clear all caches qua hộp xác nhận có Hủy. Dùng dữ liệu thật, không đưa Preview state, Reset demo hoặc URL mẫu vào sản phẩm.

### Ảnh nổi bật Starter

S xác nhận Starter tích hợp đúng digest và file, index trang chủ mặc định, part home-featured thực sự đang render. Truyền vai trò nội bộ có phạm vi vào E, không dùng cờ do HTML hay người dùng cung cấp. Trong part chỉ nhận core/list dynamic, type_key post, limit 1, nhánh hiển thị section → row → column → list → loop-item → entry-featured-image như S/builtin_themes/opendash-starter/template-part/home-featured.html dòng 1–6. Không hardcode ID. Chỉ nhận sort published_at_desc và pagination_mode none. Đặt scope trước render_public_part ở nhánh part gốc từ theme, không dùng HTML đã chèn tại blocks_runtime. Loại override index/part, part được dùng nhiều lần hoặc không xác minh được số lần dùng. Kiểm tra trước khi render part vì part được dựng trước document cha. Truyền ứng viên qua render_loop_item_iterations đến đúng iteration trong loop_engine.rs. Trường hợp không chứng minh được ngữ cảnh thì giữ V1.1.

Chỉ khi hero và smart bật, không preview/pattern, không hidden, không bị exclude, không override hoặc dành chỗ cho High, dùng candidate theo entry ID trong đúng iteration đầu. Khôi phục scope khi thoát kể cả lỗi hoặc hủy. Đi qua cùng apply và ngân sách task-local của E/media_policy.rs như archive. Nhánh fallback cover_url hoặc picture lỗi không nhận ứng viên tự động mới, giữ loading và ưu tiên tác giả kể cả low. Kiểm low trên cả hai nhánh. Chỉ tiêu thụ khi xuất img hợp lệ, tối đa một High tự động trên toàn response, lần lặp sau giữ chính sách thường. Không sửa srcset, sizes, markup theme, không preload, không phân nhánh theo UA. Không dùng lại fragment có thuộc tính ưu tiên giữa các scope hoặc request. Kiểm cả MISS và HIT. Smart mặc định bật, quy tắc mới chỉ được giữ sau cổng S05.

### Diagnostics

Khi Analyze, xác thực đường dẫn public cùng origin theo V1.1, gọi GET P/guest-status trước GET HTML khách để ghi trạng thái tại lúc kiểm tra. Hiển thị mốc thời gian, đường dẫn, badge và link Cache. GET HTML có thể thay đổi cache. Lỗi peek không ngăn phân tích HTML. Giữ GET không credentials, chặn redirect, timeout 5 giây, 2 MiB, phân tích bất hoạt không chạy script hoặc tải tài nguyên từ markup. Hủy lượt cũ khi đổi URL/chạy lại/rời tab, bỏ phản hồi muộn theo ID. Giữ số liệu HTML V1 trong phần chi tiết thu gọn.

Card Media inventory có cảnh báo “Ảnh gốc trên 300 KB” khi bytes gốc >300000 cho ảnh và poster, loại video. View files lọc rồi focus danh sách. Năm bộ lọc All media, Originals over 300 KB, Lazy images, Videos, Unknown size. Tối đa 100 dòng đầu theo DOM, đếm tổng phần tử toàn mẫu, ghi rõ phạm vi lọc/cảnh báo khi bị cắt. Mỗi img kể cả picture một dòng, video và poster riêng, không đếm source. Hàng gồm thumbnail thư viện đã xác minh lazy hoặc placeholder, tên, loại, vai trò ứng viên, bytes gốc và pixel, một biến thể với bytes, format, width và loading. Chi tiết mở rộng giải thích đây là metadata thư viện, trình duyệt có thể chọn file khác. Đơn vị thập phân, so sánh byte chính xác. Không có biến thể, nguồn ngoài, lỗi metadata, trống và không có kết quả lọc có thông báo khác nhau, thiếu số hiện —. Giữ Review priority/video và POST P/studio-target của V1.1 với kiểm tra lại quyền, revision, ánh xạ duy nhất tại mở, bảo vệ draft và fallback tab.

POST P/media-info giữ giới hạn 32 KiB, 100 path khác nhau đã kiểm tra /uploads/ hoặc /media/{id}/file. Trong cùng transaction với public_info, chỉ lấy ID active đã qua kiểm tra public reference. Thêm tối đa một truy vấn theo lô media_variants với version = media_assets.version = variants_ready_version, chỉ ảnh có width, height, byte_size dương. Chọn biến thể nhỏ nhất theo byte_size rồi spec, format tăng dần. Trả variant nullable {bytes,width,height,format}, không trả đường dẫn biến thể hay ID. “Không trả đường dẫn biến thể” áp dụng cho variant. Chỉ dùng trường thumb có sẵn từ public_info dạng /media/{id}/thumbnail?v={version} với id hợp lệ, cùng origin, đúng version, thumbnail đã tạo và giới hạn kích thước theo pipeline thư viện. Không lấy src/srcset/poster từ markup làm nguồn ảnh, không fallback file gốc. Khi thiếu xác nhận hoặc lỗi ảnh dùng placeholder. Test network khi mở và cuộn chỉ cho phép endpoint thumbnail này đối với ảnh trong danh sách. Không truy vấn thêm từng hàng, đọc file hoặc fetch URL. Thiếu quyền, không tồn tại và private không thể phân biệt. Lỗi batch vẫn hiển thị phân tích HTML và trạng thái chưa xác định.

### Warmup

Một worker, debounce 500 ms tối đa 2 giây và chờ sitemap như V1.1. Lưu trigger auto/manual riêng với id job và ID entry nếu có, q.manual chỉ là timestamp throttle. Khi dispatch giữ stamp (epoch,generation,maintenance) và tối đa hai đích. Truyền kết quả nội bộ có kiểu từ kiểm tra freshness đến worker thay vì suy từ dynamic. Chỉ gán generation_changed nếu đọc thành công và chỉ generation đổi, mọi guard khác đạt. Không suy từ lỗi SQL, timeout, opt-out, nội dung động hoặc đổi epoch. Khách và warm không dùng lẫn trạng thái, không tính warm vào lưu lượng.

Ngoại lệ duy nhất cho quy tắc không retry của V1.1 là mỗi đích auto được thử lại tối đa một lần khi Visit::finish ở Progress::Building đã có Candidate, shareable và audit đạt, nhưng fresh cuối loại vì generation_changed. Không retry lỗi fresh trước render, quan sát đảo thứ tự, thiếu candidate, Leader::publish trả Dynamic hoặc mismatch stamp đầu đích. Nếu trước render key hợp lệ nhưng stamp lệch riêng generation thì skipped/dynamic với detail generation_changed, không render. Nếu các trường khác lệch thì giữ lý do cũ không detail. Ca hai đích cùng stamp g, home bị loại rồi thành công tại g+1, updated chưa bắt đầu có stamp g. Mong đợi home created với hai render và chỉ lưu khóa g+1, updated skipped/dynamic với detail generation_changed, không render, không lưu khóa nào, done=2. Dùng cùng deadline đơn điệu 5 giây mỗi đích gồm cả hai lần, đọc và chờ. Đọc generation mới, đợi 200 ms, đọc lại phải bằng nhau. Nếu còn ghi, dừng skipped/dynamic kèm detail. Hết giờ failed/timeout. Không lặp chờ. Trước thử lại xác minh id còn mới nhất, auto và scope không đổi, enabled, site_check, epoch, maintenance, không shutdown/restore, entry vẫn published và canonical path không đổi. Tạo lại guest key, so sánh mọi thành phần trừ generation, render mới từ đầu. Không đổi stamp cho đích khác hay mở thêm job. Không retry manual, HIT, sự cố hoặc khi không đủ bằng chứng.

Kiểm lại freshness và quyền sở hữu job ngay trước publish, không giữ khóa queue qua await I/O. Sau fresh, lấy khóa queue, so id và shutdown, giữ khóa qua Leader::publish đồng bộ rồi nhả trước thao tác async tiếp theo. Không lấy khóa queue khi đang giữ khóa cache. Giữ kiểm tra epoch, pending và blocked trong publish. Hủy phải giải phóng single-flight, không ghi đè job mới, một outcome cuối mỗi đích và done chỉ tăng một lần. Guest status khi retry dùng stamp riêng của đích đang chạy, không báo warming cho khóa cũ. Khi generation đổi lần nữa, loại HTML và hiện lý do riêng. Không đưa kết quả bị loại vào RAM.

## Alternatives Considered

- Mở cache cho theme tùy chỉnh có thể tăng HIT nhưng chưa chứng minh an toàn với nội dung cá nhân hóa. Giữ allowlist và giải thích blocker.
- Nâng mọi ảnh đầu list dễ triển khai nhưng tranh ngân sách với hero thật. Preload theo media query có thể tránh tải sớm trên mobile nhưng dễ tải trùng khi picture khác srcset. Chọn scope hẹp, rút quy tắc nếu vượt ngân sách.
- Đo currentSrc trong iframe có dữ liệu viewport nhưng phát sinh request, script và sai lệch phiên. Chọn metadata, chấp nhận không biết transfer thực.
- Retry vô hạn dễ thành công sau một đợt ghi dài nhưng chiếm worker. Bỏ qua mọi race ít tốn CPU hơn nhưng mất cơ hội làm nóng sau ghi ngắn. Chọn một lần trong deadline cũ.
- Bật poster mặc định có thể lợi trên engine thiếu native lazy nhưng chưa chứng minh trên Chrome. Giữ opt-in và đo độc lập.

## Non-Functional Requirements

EN/VI, Style A, thứ tự focus theo DOM, nhãn văn bản ngoài màu, live region cho lỗi/kết quả, Escape và trả focus khi đóng dialog. Hai cột xếp dọc, bảng chuyển thành thẻ ở mobile, không tràn 320 px. Không thêm truy vấn trên cache HIT khách. Không thay ETag hay invalidation V1.1. Rủi ro còn lại gồm stale giữa peek và GET, metadata chưa sẵn sàng, mobile tải sớm và retry thất bại khi ghi liên tục. Hiển thị thời điểm, giá trị thiếu, áp cổng đo và giới hạn đã nêu.

## Detailed Implementation Plan

### Target Files to Create/Modify

Đường dẫn theo A/E/S ở trên. Tách thành phần mới dưới 600 dòng, giữ ratchet file cũ. Các slice tuần tự trên một worktree. Không xóa file. L = cms/l10n/{vi.po,opendash.pot}. Test Rust trong module sở hữu, E2E tích hợp ở S05. Khi rollback gỡ phần phụ thuộc trước, không cần di chuyển dữ liệu.

### Slice S01 — Trạng thái Cache
- **Goal:** Phân biệt cài đặt đã lưu, site, URL và job.
- **Dependencies:** V1.1.
- **File Ownership:** Sửa S/routes/settings/{performance,guest_status}.rs, S/routes/public_content/{page_cache,warm}.rs, A/features/system/{PerformancePage,CacheMetrics,Warmup}.tsx và cacheReasons.ts, A/public-blocks/admin-cache.js, A/api/{performance,operations}.ts và L.
- **Acceptance Criteria:** Active, theme chưa hỗ trợ, extension, commerce, job đổi dữ liệu trên site Active, chưa traffic, unavailable và Disabled/Limited. Kiểm mã cũ, origin, dirty draft, clear/cancel, 401/412, guest peek, thay theme hoặc sửa file Starter vẫn bypass.
- **Rollback:** Bỏ consumer trước rồi detail, giữ reason.

### Slice S02 — Smart priority
- **Goal:** Nhận đúng ảnh nổi bật Starter.
- **Dependencies:** Ngân sách V1.1, S05 quyết định giữ quy tắc.
- **File Ownership:** Sửa S/routes/public_content/{index_home_render,page_cache}.rs, E/storage/overrides/resolve_2axis/{render_public_builder,resolve_template_2axis_on_connection}.rs, E/media_policy.rs, E/page/{node_renderer,loop_list_renderer,loop_engine,blocks_entry,blocks_archive_filters}.rs. Test tại E/media_policy.rs và E/page/loop_engine.rs.
- **Acceptance Criteria:** So smart off/on trên fixture có ảnh hợp lệ từ 0 lên 1 eager+High. Kiểm thiếu cover, nhiều list, lặp ảnh, hidden, override, archive, preview, exclude và render đồng thời.
- **Rollback:** Gỡ nhánh chọn list, giữ archive và lựa chọn đã lưu.

### Slice S03 — Diagnostics
- **Goal:** Phân biệt bản gốc và biến thể.
- **Dependencies:** S01 và resolver V1.1.
- **File Ownership:** Sửa E/storage/media_inventory.rs kèm test, S/routes/settings/media_info.rs, A/features/system/{PerformancePage,PerformanceDiagnostics,MediaInventory}.tsx, A/api/{performance,performanceMedia}.ts và L.
- **Acceptance Criteria:** 299999/300000/300001 B, 100/101 dòng, version sai, thiếu metadata, private, cùng file nhiều block, redirect, response muộn, lỗi riêng từng card, focus, Studio stale và mobile.
- **Rollback:** Bỏ cột và trường variant, bảo toàn bytes gốc.

### Slice S04 — Warmup
- **Goal:** Phục hồi sau một thay đổi generation ngắn.
- **Dependencies:** S01.
- **File Ownership:** Sửa E/page_cache.rs, S/routes/public_content/{warm,page_cache}.rs kèm test worker, S/routes/settings/guest_status.rs, A/features/system/Warmup.tsx, A/api/performance.ts và L.
- **Acceptance Criteria:** Dùng barrier chủ động đổi generation trước publish, ghi một lần tạo bản mới, ghi liên tục dừng hữu hạn. Đếm render, stats, done, kiểm hai đích, manual, supersede, disable, đổi slug, restore, shutdown và không có stale HIT.
- **Rollback:** Tắt nhánh retry, giữ freshness và lý do.

### Slice S05 — Poster và kiểm chứng
- **Goal:** Đo lợi ích và chi phí trước khi giữ tối ưu.
- **Dependencies:** S01–S04.
- **File Ownership:** Sửa cms/scripts/{performance_v11_benchmark,media_performance_benchmark,e2e/admin/performance_v11_e2e}.py, A/public-blocks/media.js chỉ nếu có bằng chứng. Tạo docs/verification/performance-v1-1-1/README.md và đầu ra sinh tự động metrics.jsonl, ranges.csv cùng thư mục.
- **Acceptance Criteria:** Ma trận bên dưới có mẫu thô, median, min/max và kết luận riêng từng engine. Poster mặc định tắt, auto warm tắt. Không tuyên bố tiết kiệm khi ngang nhau.
- **Rollback:** Gỡ thay đổi JS nếu không chứng minh lợi ích, giữ harness và kết quả.

### Verification Plan

- Giữa slice chạy python3 cms/scripts/run-tests.py --check và npm --prefix cms/admin run typecheck nếu sửa Admin. Cuối tính năng sync origin/main một lần, python3 cms/scripts/check-tier1-fast.py, npm --prefix cms/admin run build, python3 cms/scripts/run-tests.py --changed, git diff --check, kiểm thử public blocks, E2E và drift EGM.
- E2E Chrome EN/VI 1440×900, 390×844, 320 px cả bốn tab, bàn phím, các CUJ và ca âm từng slice. Admin và khách tách session, kiểm CSRF, non-admin, no-store, không tải từ HTML. Starter MISS → HIT, Storefront và Gốm bypass. Site tạm loopback cổng riêng.
- Lặp [ma trận 240 mẫu V1.1](../verification/performance-v1-1/README.md) cùng fixture và profile release trước/sau trên ba theme, Gốm trang tĩnh giống nhau. Hai binary đều chạy configure với cùng tùy chọn trước measure, sửa harness cũ chỉ cấu hình after. Dùng 2 bản × 3 theme × 2 trang (home, /media-case) × 2 viewport × 5 cặp cold/warm, 10 Mbps, 80 ms, CPU ×4, cửa sổ 4 giây. Ghi SHA, phiên bản browser, cấu hình, HTTP, HIT, TTFB, LCP và element, CLS, request, bytes trước cuộn và CPU. Bổ sung Starter home có ảnh, Smart off/on cùng binary, 5 cặp xen kẽ mỗi viewport desktop/mobile context lạnh, không cuộn đến load + 1,6 giây. Clear FPC trước mỗi lượt Smart, chỉ nhận cặp MISS/MISS có cùng fixture, lưu số High và đối chiếu thuộc tính ảnh mỗi lượt. Ghi riêng và chạy bù cặp sai trạng thái, không đạt đủ mẫu thì chưa qua cổng. Chặn nếu median LCP tăng >10% hoặc CLS tăng >0,02 theo nhóm. Gỡ quy tắc S02 nếu trên mobile median số request ảnh ON > OFF hoặc median bytes ảnh ON > 1,10 × OFF (nền 0 thì không tăng), tải trùng hoặc desktop không nhận đúng ảnh. Đo lại phần ảnh hưởng.
- Poster ON/OFF cùng binary, Chrome, Firefox và WebKit, desktop/mobile, 5 cặp xen kẽ mỗi nhóm. Đếm request HTTP và data URL riêng tại load + 950 ms và 650 ms sau cuộn gần, CPU khi hỗ trợ. N/A ghi rõ lý do, không thay bằng 0. Kiểm reinit, thiếu observer, no-JS, play sớm và poster 404. Không tải HTTP trùng, vẫn phát được hoặc có liên kết dự phòng. Chỉ sửa JS khi tái hiện tải trùng hoặc chi phí CPU trung vị tăng >10% lặp lại ở hai lượt đo độc lập, sau đó chạy lại ma trận.
