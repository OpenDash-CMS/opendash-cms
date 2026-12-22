# Performance V1.1 — Ảnh chính, poster, làm nóng cache và chẩn đoán

- **Status:** Draft
- **Document ID:** performance-v1-1
- **Author:** Aster · feat/performance-v1-1 · nền 56994bcd
- **Owner direction:** Owner duyệt phạm vi và prototype, giao tiếp nhận toàn bộ đề xuất hai vòng Goldfish. Spec chờ duyệt riêng.
- **UX baseline:** SHA-256 index.html `53fa9d05adffa180436025e63454324594fd06fe4a199e542f976148f3d0c4c7`, v11.js `057ea7440d0d98564036deb36b65b421c5ff906aee7f9f61e003ebf097ef58fb`, v11.css `c92c3f0df4879fce1e5e2c969907049fefe2e5d2e7fced50ac7dd5706af7a1cd`. Mọi số liệu demo chỉ minh họa.
- **Migration:** Không đổi schema, dependency hay ABI.

## Overview

Tiếp nối [Performance V1](performance-media.md). Giữ bốn tab Cache, Images, Videos và Diagnostics. Người quản trị có thể tìm ảnh chính đang tải muộn, mở đúng nơi sửa, chuẩn bị HTML cho khách sau thay đổi và kiểm tra kết quả ngay từ trang công khai.

## The Problem

V1 loại cả vòng lặp khỏi lựa chọn ảnh chính. Trên Starter từng có 13 ảnh lazy và không có hero Core. Poster có thể tải sớm khi trình duyệt bỏ qua loading trên video. Sau clear, khách đầu phải chờ render. Báo cáo đếm phần tử chưa giúp tìm đúng tệp, còn phiên admin luôn bỏ qua FPC.

## Goals

Tối đa một ảnh tự động ưu tiên cao trong tài liệu. Hoãn poster ngoài màn hình có điều kiện. Làm nóng tối đa hai trang mỗi thay đổi. Cho biết trạng thái bản khách, nguồn và giới hạn của từng khuyến nghị.

## Non-Goals

Không đo LCP thật trong Admin, sửa hàng loạt, tự nén ảnh, đổi theme, quét website, thêm Assets/preset, purge từng URL, mở rộng allowlist FPC, thay đổi CSP, cấp quyền mới hoặc phát hành dữ liệu mẫu.

## Critical User Journeys (CUJs)

| Given | When | Then |
|---|---|---|
| Admin đang chỉnh Images | Bật Smart, đổi ví dụ thẻ nổi bật, slide hoặc sản phẩm | Preview theo draft, giải thích Auto và override. Lưu chỉ tab này. Studio giữ quyền quyết định từng block |
| Videos đang bật | Tắt rồi bật lại lazy video | Giữ lựa chọn poster, preview phân biệt lúc gần màn hình và khi nhấn phát |
| Cache bật, tự động tắt | Nhấn Warm now với draft chưa lưu | Dùng cấu hình đã lưu, hiện tiến độ và kết quả, không lưu draft |
| Admin trên trang công khai | Mở Page cache rồi Check this page | Xem trạng thái khách, mở Diagnostics đúng đường dẫn. Hủy Clear all không thay đổi cache |
| Trang có ảnh lớn và video | Analyze rồi View files và mở một dòng | Lọc đúng ảnh lớn, xem kích thước, nguồn, cách tải và đường sửa phù hợp |
| Theme không đủ điều kiện hoặc giỏ hàng | Kiểm tra trang | Giải thích lý do bỏ qua cache, vẫn cho xem media của HTML công khai hợp lệ |

## Technical Plan (Architecture)

Quy ước C/E/S lần lượt là cms/crates/opendash-{core,engine,server}/src, A là cms/admin/src. Mọi API mới dưới P = /api/admin/settings/performance. Tên dưới đây là hợp đồng dự kiến.

### Cấu hình và tương thích

Giữ nguyên API và JSON lưu V1. Thêm GET/PUT P/v11/{cache|images|videos} trả cùng snapshot tab V1 cộng options, defaults mở rộng và ETag mạnh "p11-<tab>-<revision V1>-<revision phụ>". PUT nhận {change,options}, change đúng kiểu PUT V1 của tab. Mỗi tab có một option riêng trong kho settings hiện có, khóa performance.v11.<tab>, {version:1,revision:u64,options}. Không ghi khi đọc. Cache {warm:false,scope:"home"} hoặc scope "home_updated", Images {smart:true}, Videos {poster:true}. Thiếu bản ghi dùng mặc định revision 0. Bản ghi lỗi khóa ghi tab, render theo V1, tắt warm và báo unavailable.

Trích transaction V1 thành helper dùng chung trong storage. Đọc hai revision cùng transaction, so cả hai, ghi nguyên tử, tăng từng revision có thay đổi, không wrap. Ghi V1 giữ options. Giữ semantics reset_enabled và giới hạn môi trường. Sau commit áp dụng policy và invalidation một lần như V1, cả thay đổi media phụ. Chỉ đổi warm/scope không xóa HTML. Không dùng hai PUT. No-op không invalidate. Admin + CSRF và kiểm tra origin khi ghi, require_admin khi đọc, AdmittedMutation và khóa writer theo V1, kiểm tra writable lại dưới khóa, audit một thay đổi sau commit. private, no-store cả lỗi. Body tối đa 16 KiB, từ chối thiếu/thừa/trùng/null/sai kiểu. 400 sai dữ liệu, 401/403 quyền, 413 quá lớn, 428 thiếu If-Match, 412 stale, 503 unavailable.

A/api/client.ts là đường HTTP duy nhất của React. Dùng Style A, EN/VI, nhãn và trợ giúp theo prototype, draft riêng mỗi tab, giữ khi chuyển tab, lỗi mạng, 401/412 và xác thực lại cùng tài khoản. Không retry ghi tự động. Khi conflict cho so và tải lại có xác nhận. Reset chỉ đổi draft. Khóa smart theo hero, poster theo video, warm theo cache, scope theo cache và warm, giữ giá trị con. Preview ghi rõ ví dụ, không ghi AST. Server cũ 404 capability dùng UX V1.

### Ảnh chính và poster

E/media_policy.rs#L53-L178 hiện plan lại theo document và lấy budget trước exclusion. Giữ một ngân sách trong task của toàn response. Chỉ xét public, bỏ preview, pattern độc lập, hidden, deferred, ảnh bị loại, tab/slide ẩn và gallery phụ. Giữ thuộc tính tác giả, override Studio V1 và exclusion trước khi cấp ưu tiên. Với smart tắt giữ lựa chọn V1. Khi hero tắt không tự gắn High. Khi cả hai bật, duyệt thứ tự render, chọn ảnh hợp lệ đầu thuộc hero V1, thẻ nổi bật đầu của archive chính, slide hiện đầu tiên, cover chính trang chi tiết sản phẩm hoặc cover được theme đánh dấu. Không đoán theo tên file, class hay mọi vòng lặp. Chỉ renderer Core có ngữ cảnh xác thực được gắn vai trò, helper picture của theme nhận role=cover ở slot đầu đã biết, không parse lại HTML tùy ý. Không chứng minh được thì giữ V1. Gắn loading=eager và fetchpriority=high ngay khi xuất img thành công, giữ picture/srcset/sizes, width/height, decoding. Không tiêu ngân sách nếu thiếu nguồn. Override High thủ công có thể nhiều, không tự sửa. Marker public chỉ chứa enum vai trò, nguồn quyết định và cách tải, không đưa ID bản nháp.

E/media_policy.rs#L196-L214 đã có loading lazy và preload none. Với video Core offscreen đủ điều kiện, poster bật, video lazy, không autoplay, không override/exclude, render ảnh bìa thật loading=lazy alt="" aria-hidden cùng khung có aspect ratio, pointer-events:none, nằm dưới controls trong vùng video. Bỏ poster thật trên video trong nhánh này, giữ src, controls, tracks và preload V1. JS dùng observer V1 để chuyển URL đã kiểm tra sang poster gần viewport, gỡ ảnh khi play/error, hủy observer khi tháo node. Không chặn thao tác trước observer. Không JS phải phát được và ảnh bìa không che playback. Nếu không thể bảo đảm hiển thị và điều khiển native thì giữ poster V1. Không phân nhánh cache theo UA. Không can thiệp background, iframe, motion hay autoplay. Giữ media.js ≤4096 byte và bundle chính ≤16384 theo gate hiện hành.

### Làm nóng HTML

POST P/warm body {} admin + CSRF, origin, writable và admission. GET P/warm admin trả trạng thái gần nhất trong RAM {id,state,done,total,results:[{target,outcome,reason}]}. 202 queued hoặc cùng job đang chạy, 409 disabled/blocked, 429 kèm Retry-After nếu quá một lần thủ công/10s/site. Manual chỉ trang chủ vì không có sự kiện xuất bản, dùng config đã lưu cả khi warm tắt. Poll mỗi giây khi tab mở, dừng khi xong, unmount hoặc 30s, cho refresh, phân biệt chưa chạy, đang chạy, đã có sẵn, tạo mới, bỏ qua và lỗi. Không ghi log URL riêng tư.

Sau clear toàn cục, đổi media có invalidation, bật FPC hoặc commit công khai thành công, nếu warm hiệu lực thì enqueue sau khi epoch mới có hiệu lực và đã nhả lease/lock ghi. Draft, rollback, no-op, preview, lỗi, request warm không phát sự kiện. Builder và CPT immediate theo thay đổi công khai. home_updated chỉ thêm permalink canonical công khai vừa publish/update từ resolver của site. Xóa, đổi slug hoặc thiếu route chắc chắn chỉ dùng home. Không nhận URL từ client. Gộp theo site, generation, epoch và key, debounce 500 ms tối đa 2s, một worker/site, một batch chờ mới nhất, home trước rồi URL cập nhật cuối khác home, tối đa 2. Mỗi target 5s, không retry. Hủy khi shutdown, restore, disable, generation hoặc epoch đổi. Không lưu job qua restart.

Dùng service render công khai trong process, GET anonymous từ origin chuẩn cấu hình, không socket, redirect, cookie, Authorization, query, body, host tùy ý hay header đặc quyền. Chạy cùng audit, allowlist, canonical key, locale, pending-write, single-flight, TTL, dung lượng, điều kiện publish của request khách. Chỉ route đã phân loại an toàn trước render, bỏ qua form động, tài khoản, cart và biến thể cá nhân. Không analytics, side effect hay cộng lượt warm vào hit ratio khách. Leader kiểm tra lại generation, epoch, enabled, writable và key trước publish, kết quả cũ không ghi đè status mới. Lỗi chỉ mất cơ hội warm, không ảnh hưởng commit hay request thật.

### Page cache trên Admin Bar

Chỉ admin theo S/routes/public_content/admin_bar.rs#L82-L138. Khi mở popover, GET P/guest-status?path=... admin, private no-store, xác thực path canonical nội bộ, không query, fragment, ký tự điều khiển, backslash, encoded separator hay đường dẫn admin. Dùng cùng key khách và peek chỉ đọc, không render, thay đổi LRU, TTL, counters hay phát job. Trả disabled, bypass + lý do an toàn, warming đúng key, cached còn hạn, not_cached hoặc unavailable. Ghi rõ phiên đăng nhập bỏ qua cache. Không đoán trạng thái từ cookie admin. Không nhúng token hoặc markup admin vào HTML khách.

Check this page chuyển đến tab Diagnostics kèm path đã encode, xác thực lại trước Analyze. Performance settings mở Cache. Clear all page cache mở hộp xác nhận trong Admin qua link, nêu phạm vi toàn site, hủy là mặc định. Chỉ click xác nhận mới gọi action clear V1 có CSRF, không tự POST từ URL. Báo kết quả và warm nếu bật. Dùng assets cùng origin theo CSP, Esc/ngoài để đóng, trả focus, hỗ trợ bàn phím và mobile.

### Diagnostics

Giữ URL thật V1, chỉ cùng origin trang công khai. Đọc HTML bằng client.ts vô danh bỏ cookie, referrer, custom headers, không redirect, timeout 5s, UTF-8 HTML tối đa 2 MiB kể cả stream. Parse template inert không gắn DOM, không chạy script hay fetch subresource. Hủy lần cũ, bỏ kết quả muộn. Hiện đang đọc, lỗi, rỗng, giới hạn, thời điểm và cảnh báo draft chưa lưu. Giữ số đếm V1, thêm gợi ý có tên file cho ứng viên lazy, override, poster có thể tải sớm, thiếu kích thước và ảnh lớn. Không khẳng định vị trí viewport hoặc LCP từ HTML.

POST P/media-info chỉ đọc, admin + CSRF, private no-store, một lô ≤100 đường dẫn uploads chuẩn khác nhau, ≤32 KiB. Storage chỉ truy vấn có giới hạn trong site, kiểm tra public và quyền đọc từng file, không fetch URL, không đọc file tùy ý. Thiếu, không có quyền và ngoài site cùng hiển thị —. Trả tên, MIME, kích thước pixel, bytes gốc, URL thumbnail công khai đã kiểm tra nếu có. Không đoán kích thước biến thể. Thumbnail chỉ từ thư viện đã xác nhận, lazy, không dùng src lấy từ HTML. Hiển thị tối đa 100 dòng theo thứ tự DOM, báo cắt, cộng tổng toàn mẫu. Mỗi img trong picture một dòng, mỗi video và poster riêng, không đếm source như ảnh khác. Lọc All media, Over 300 KB · images (>300000 byte gốc kể cả poster), Video và Lazy images. View files áp dụng filter rồi focus danh sách. Chi tiết dòng có tên, format, kích thước, source size, loading, role, giải thích và Review priority/Review video. Chỉ Open Studio khi ánh xạ duy nhất sang block hiện tại, đúng revision và quyền sửa được xác nhận phía server, còn lại mở tab phù hợp. Không sửa từ báo cáo.

## Alternatives Considered

- Ưu tiên mọi ảnh đầu vòng lặp dễ tranh băng thông. Chỉ chọn vai trò xác định và giữ override.
- Crawl qua mạng hoặc gọi lại bằng phiên admin có thể cache sai biến thể. Service công khai nội bộ giữ nguyên kiểm tra V1.
- HEAD từng ảnh làm tăng request và lộ lượt truy cập. Metadata cục bộ chấp nhận bỏ trống nguồn ngoài.
- Mở rộng JSON strict V1 làm binary cũ không đọc được. Option phụ đổi lại cần CAS kép.

## Non-Functional Requirements

Không SQL ngoài E/storage, không I/O trong Core. Giữ AST, dữ liệu V1, an toàn khi rollback binary và assets cùng phiên bản, restart xóa RAM, giữ option phụ. Các tính năng dùng được ở 320 px, không tràn ngang, có live region cho tiến độ. Warm không giữ writer trong lúc render. Theo dõi chi phí CPU, byte poster, CLS, LCP, thời gian MISS/HIT và tỷ lệ bỏ qua trước khi phát hành.

## Detailed Implementation Plan

### Target Files to Create/Modify

| Slice | Tạo dự kiến và trách nhiệm | Sửa dự kiến và trách nhiệm |
|---|---|---|
| S01 | E/storage/settings/performance_v11.rs load_tab/save_tab, S/routes/settings/performance_v11.rs get/put, A/api/performanceV11.ts DTO và CAS | E/storage/settings/{performance,media_performance}.rs transaction, S/app.rs route, A/features/system/PerformancePage.tsx draft và i18n |
| S02 | E/page/media_roles.rs role_for, A/features/system/performance/MediaPreview.tsx ví dụ | E/media_policy.rs plan/apply, E/page/blocks_{entry,leaf,interactive}.rs context, A/public-blocks/media.js poster, Studio inspector dùng override V1 |
| S03 | S/routes/public_content/warm.rs enqueue/run, S/routes/settings/warm.rs status/start, A/features/system/performance/Warmup.tsx tiến độ | E/page_cache.rs leader, S/routes/public_content/page_cache.rs render chung, S/app.rs state và route, S/routes/operations/diagnostics.rs clear và các điểm commit công khai |
| S04 | S/routes/settings/guest_status.rs get, asset admin bar cho popover | E/page_cache.rs peek, S/routes/public_content/admin_bar.rs quyền, S/app.rs route, PerformancePage.tsx handoff |
| S05 | E/storage/media_inventory.rs public_info, S/routes/settings/media_info.rs batch, A/features/system/performance/MediaInventory.tsx danh sách, cms/scripts/e2e/admin/performance_v11_e2e.py hành trình | S/app.rs route, A/api/client.ts giới hạn, A/features/system/PerformanceDiagnostics.tsx phân tích, docs/verification/performance-v1-1/README.md bằng chứng |

Mỗi module mới đăng ký ở module cha. Không xóa file. Mỗi slice kèm unit test cạnh mã, locale EN/VI và checkpoint Tầng 0.

### Slice S01 — Cấu hình

- **Dependencies:** Không.
- **File Ownership:** E/storage/settings, S/routes/settings, A/api và PerformancePage.
- **Acceptance Criteria:** Roundtrip V1/V1.1, stale từng revision, rollback transaction, quyền, reset và giữ draft qua lỗi.
- **Rollback:** Quay lại route và client V1, giữ option phụ.

### Slice S02 — Ảnh và video

- **Dependencies:** S01.
- **File Ownership:** E/media_policy.rs, E/page, A/public-blocks và MediaPreview.
- **Acceptance Criteria:** Một High tự động tối đa, không đổi override, poster phát sớm được kể cả thiếu JS.
- **Rollback:** Tắt smart và poster, khôi phục renderer và assets đồng bộ.

### Slice S03 — Warmup

- **Dependencies:** S01, S02.
- **File Ownership:** E/page_cache.rs, S/routes/public_content, S/routes/settings và Warmup.
- **Acceptance Criteria:** Warm thành công dẫn đến HIT khách thật, không cache nội dung riêng hoặc job cũ, không thay đổi bộ đếm khách.
- **Rollback:** Tắt auto, ngừng worker và hủy batch, giữ clear V1.

### Slice S04 — Admin Bar

- **Dependencies:** S03.
- **File Ownership:** S/routes/public_content/admin_bar.rs, guest_status.rs và PerformancePage.
- **Acceptance Criteria:** Chỉ admin có menu, peek không có tác dụng phụ, mọi clear có xác nhận và CSRF.
- **Rollback:** Gỡ menu, endpoint và handoff.

### Slice S05 — Diagnostics và nghiệm thu

- **Dependencies:** S01, S02, S03, S04.
- **File Ownership:** E/storage/media_inventory.rs, S/routes/settings/media_info.rs, A/features/system và E2E.
- **Acceptance Criteria:** Báo cáo đúng ngưỡng, nguồn ngoài an toàn, filter và điều hướng đúng trên desktop/mobile.
- **Rollback:** Quay lại Diagnostics V1 và bỏ route metadata.

### Verification Plan

- Giữa slice chạy `python3 cms/scripts/run-tests.py --check` và `npm --prefix cms/admin run typecheck` khi sửa Admin. Sau S05 đồng bộ origin/main một lần. Chạy `python3 cms/scripts/check-tier1-fast.py`, `npm --prefix cms/admin run build`, `python3 cms/scripts/run-tests.py --changed`, `git diff --check`, drift EGM.
- Rust và Admin kiểm tra toàn bộ lỗi API, race V1/V1.1, duplicate keys, revision overflow, shutdown/restore, TTL, concurrent guest, debounce, stale epoch, disabled, URL độc hại, phân quyền và budget JS. Fixture archive, slide, sản phẩm, theme thường, hidden, excluded, override, nhiều document, video không JS, thiếu observer, nhấn sớm, lỗi poster, reduced motion.
- Chạy `python3 cms/scripts/e2e/admin/performance_v11_e2e.py` trên site riêng, desktop 1440, mobile 390 và 320, EN/VI, keyboard, đủ CUJ, auth expiry, 412, FPC OFF/BYPASS/MISS/HIT, kiểm network và HTML khách sạch. Test 299999/300000/300001 byte, 101 dòng, metadata lỗi, XSS, redirect, timeout và stream vượt giới hạn.
- So sánh nền và candidate cùng fixture, máy, binary profile, mạng và viewport trên Starter, Storefront, Gốm Làng Mộc. Ít nhất 5 lần mỗi tổ hợp cold/warm, ghi median, khoảng dao động, bytes trước scroll, LCP element và thời gian, CLS, request, TTFB, CPU, HIT thật hoặc lý do bypass. Thêm trang video và archive khi homepage thiếu. Điều tra median LCP/TTFB xấu hơn 10% hoặc CLS tăng >0.02 trước PR. Không dùng số demo làm bằng chứng.
