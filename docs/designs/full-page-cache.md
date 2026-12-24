# Full Page Cache cho khách ẩn danh

- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** “Mình duyệt V1, auto accept các đề xuất của Goldfish. Bạn hoàn thiện spec và chạy review vòng 2 nhé.”
- **Goldfish Review:** R1 implementation-readiness và codebase-details, 7 phát hiện gộp 5 mục, đã tiếp nhận toàn bộ. R2 ngày 2026-12-21 cả hai reviewer xác nhận đóng 1 Blocker và 6 Major trong phạm vi R1 ở mức thiết kế.
- **Document ID:** `full-page-cache`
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
- Khi không có bản lưu, chạy pipeline cũ. Chỉ nhận kết quả thành công 200 HTML công khai có dấu xác nhận từ renderer. Theo dõi cả shell, part, block lồng và dữ liệu liên kết bằng allowlist thành phần xác định. Mọi form, token, nội dung theo giờ, hook chưa chứng minh tĩnh, cart_used, fallback lỗi, thành phần lạ đều từ chối lưu. Kiểm tra form cuối bằng contains_html_form_tag bổ sung cho cờ render. Không dùng quét chuỗi làm bằng chứng an toàn. Chỉ ghi sau khi xác nhận response cuối trong route không private, Set-Cookie, Vary ngoài Cookie, redirect hoặc header đặc thù chưa hỗ trợ.
- Lưu HTML UTF-8 đã finalize mọi placeholder + cờ form trước public_csp.rs, không lưu HTTP response. HIT dựng lại bằng rendered_layout_with_csp_policy với policy hiện hành, apply_preview_theme_response_headers, giữ admin_bar ngoài cache và middleware nén như cũ. Đảm bảo tương đương header và body. Giữ no-store và Vary Cookie ra mạng theo [RFC 9111 §5.2.2.5](https://www.rfc-editor.org/rfc/rfc9111.html#section-5.2.2.5). Không replay nonce theo request. Nếu không chứng minh tương đương thì bypass.
- Epoch đổi thì xóa lười toàn bộ khi truy cập kế, kiểm tra lại dưới khóa khi lấy và ghi, từ chối ghi nếu khác epoch đầu vào. Không phục vụ stale khi lỗi. Clear caches tăng epoch trước khi dọn RAM ngay, không cho render cũ ghi lại. Request đang trả dở có thể hoàn tất. Rà soát commit trước khi bật theo bảng writer gồm HTTP/MCP, worker, Studio, menu, SEO, locale, media, theme, restore, redirect, settings, quyền hiển thị và publish theo lịch. Thiếu bump sau commit thì bổ sung hoặc loại đường phụ thuộc. Draft có thể làm nguội cache nhưng không lộ bản nháp. Chỉ hỗ trợ một tiến trình ghi qua CMS, không hỗ trợ sửa file/SQLite ngoài luồng.
- LRU giới hạn đồng thời 32 MiB payload, 256 trang, 512 KiB/trang, khóa tối đa 4 KiB, TTL tuyệt đối 60 giây theo Instant. Đây là điểm khởi đầu, RSS còn gồm metadata và request đang chạy. Không giữ khóa trong await. Một leader mỗi khóa, tối đa 32 khóa đang tạo, follower đợi tối đa 150 ms rồi tra lại hoặc render thường không ghi. Hủy/lỗi đánh thức follower bằng guard, cách ly epoch. Quá tải hoặc cache lỗi thì phục vụ theo luồng gốc.
- System health đọc diagnostics có quyền sẵn có, hiển thị bật/tắt, số trang, byte, HIT/MISS/BYPASS, số lần loại bỏ, nhóm lý do bỏ qua, tỷ lệ HIT/(HIT+MISS) và HIT/(HIT+MISS+BYPASS). Mỗi request đếm một kết quả cuối. Bộ đếm từ lúc chạy, Clear giữ thống kê, restart reset. Không ghi URL, cookie hay ID khách. Không thêm debug header công khai.

## Hợp đồng request và renderer

1. Tại public_page thêm Method, OriginalUri, State<AppState>. Tại public_fallback_with_admin_bar dùng extractor sẵn có. Tạo một context chứa Arc cache, epoch và quyết định sơ bộ trước get_default_locale_code hay lần đọc site đầu tiên. Truyền qua seo::public_fallback, public_fallback_with_services và build_public_render_services tới PublicRenderServices. Không tăng số extractor ở fallback. Các caller nội bộ thiếu context luôn bypass.
2. Chỉ nhận GET, kể cả HEAD được Axum chuyển đến GET cũng phải bypass theo method gốc. Từ chối cache nếu có query kể cả rỗng, If-*, Range, Cache-Control no-store/no-cache/max-age=0, Pragma no-cache, Cookie hoặc Authorization. So authority duy nhất với public_origin của site (chuẩn hóa scheme, host và cổng mặc định), kiểm tra cả URI tuyệt đối nếu có. Chỉ nhận scheme được xác lập bởi listener hoặc cấu hình origin triển khai tin cậy. Không dùng extract_origin_host hoặc forwarded headers làm bằng chứng. Thiếu, trùng, sai hay mâu thuẫn thì bỏ qua. So path gốc với canonical path sau phân giải.
3. services.rs giữ Result của is_commerce_enabled trước unwrap_or(false). Chỉ Ok(false) đi tiếp. Err là error kể cả khi đã có HTML. Giữ hành vi renderer cũ khi bypass. Phải xác nhận theme revision, chế độ site, registry hook, locale và nguồn dữ liệu trước lookup. Kiểm tra lại epoch và chế độ khi follower thức dậy, trước chọn HIT và trước insert. Epoch đổi thì bỏ context cũ, không gắn epoch mới lên dữ liệu đọc trước đó.
4. Đặt lookup ở đầu render_index_home_response_for_locale hoặc render_entry_response_with_cache trước snapshot, sau các guard ở caller. Khi chưa có bản lưu, mang cờ từ chối một chiều xuyên suốt render, kể cả budget con và shell. Giữ ứng viên HTML cục bộ tới khi có kết quả cuối của route trước nén, trả qua response extensions nội bộ tới public.rs, tiêu thụ và gỡ sau admin bar. Chỉ leader được insert. Lỗi, hủy hoặc thiếu bằng chứng thì hủy ứng viên. Nếu có metadata riêng cần cho bước sau mà không thể dựng lại thì bypass.

## Ma trận mở quyền lưu HTML

Mặc định đóng. S01 lập bảng đối chiếu từng dependency với writer thực tế trong chứng cứ S03. Kiểm tra cả HTTP, MCP, import, bulk và worker dùng chung hoặc đi vòng qua storage. Số dòng dưới là điểm có bump ở baseline, chưa phải kết quả kiểm thử. Mỗi nhóm chỉ được mở sau khi rà đủ đường ghi và có ca warm → thay đổi → GET trong bộ kiểm chứng cuối. Writer thiếu bump phải bổ sung sau commit trước báo thành công hoặc khóa nhóm phụ thuộc. Khi thiếu bằng chứng cho dependency toàn site, khóa toàn site. Không dựa vào TTL để giải quyết quyền hiển thị.

| Nhóm | Điểm kiểm tra dưới cms/crates/opendash-engine/src/storage/ | Điều kiện chấp nhận |
| --- | --- | --- |
| post, page và danh sách | entries/body_and_refs/{commit_composite_entry_save.rs:398,set_publication_status.rs:132,commit_entry_translation.rs:200}, entry_lifecycle/validation_and_fences.rs:489, revisions/restore.rs:107 | Lưu nháp không rò rỉ, publish, unpublish, trash, restore, bản dịch và bulk cập nhật cả trang liên quan. Bypass nếu kết quả có thể đổi theo giờ mà không có commit. |
| Menu, đích liên kết | menu/items_and_slots.rs:122,282 và menu/types/resolve_and_build_menu_view.rs:360,395 | Đổi slot, sửa đích và ẩn đích cập nhật header/footer. |
| Theme và Studio | overrides/{template_document.rs:488,536,theme_override_ops.rs:133}, settings/theme_options/{storage.rs:153,381,design_tokens_storage.rs:265}, package_installations/lifecycle.rs:72,506 | Kiểm tra đổi theme, part, template, pattern, options và lưu Builder immediate. |
| Cấu hình và locale | settings/{general.rs:473,reading.rs:343,public_site.rs:282,locales/mutations.rs:139,commerce_settings.rs:127} | Đổi home, origin, ngôn ngữ, hiển thị site, bật Commerce. |
| Media và taxonomy | media/{queries.rs:151,replace_jobs.rs:382,variants.rs:282}, taxonomy/{delete_term.rs,types/create_term_with_locale.rs} | Thay ảnh, xóa ảnh, thay term hoặc quan hệ. |
| SEO và URL | seo/{entry_routes.rs:128,242,sparse_metadata.rs:128,profiles.rs:143} | Đổi slug, canonical, metadata, redirect và quyền index. |
| Blueprint, restore, plugin | blueprint/activation_guard.rs:170, settings/extension_settings/write.rs:514 và server routes/operations/restore_and_maintenance.rs:148–190 | Chặn trước chuyển trạng thái, dọn và tăng epoch sau đồng bộ trước khi mở lại, lỗi giữ bypass. Không dùng riêng safe_mode=false làm bằng chứng hoàn tất recovery. |

**Allowlist ứng viên V1** (tên core/). Bắt đầu trên opendash-starter. Duyệt cấu trúc thực đã resolve và mọi nhánh dữ liệu thực được gọi. Không suy ra an toàn chỉ từ tên theme hoặc block.

- section, row, column, stack, card, divider, badge, button, heading, list, text với props tĩnh hoặc option công khai đã kiểm chứng theo nhóm Theme và Studio (ví dụ contact_cta của Starter). template-part và entry-content phải kiểm tra đệ quy. Chỉ cho phép template helpers xác định theo khóa và dữ liệu đã kiểm soát, gồm dịch chuỗi theo locale, od_part, od_head và od_footer không có extension động.
- site-brand, menu, breadcrumbs, language-switcher, social-share và toc sau kiểm tra cấu hình, URL, locale và dữ liệu liên kết. entry-title, entry-excerpt, entry-meta (ngày tuyệt đối), entry-featured-image, entry-terms, entry-nav và entry-related phụ thuộc thêm các nhóm liên quan ở bảng trên.
- archive-loop, loop-item và archive-pagination chỉ trong home danh sách mặc định, xét từng item published. Starter index.html dòng 53 có archive-pagination ngay ở trang đầu. Chỉ lưu phần liên kết khi tổng số trang phụ thuộc cùng tập bài đã kiểm chứng, vẫn bypass URL có query. Không mở route archive. Cấm truy vấn tùy ý, random, mã động, form, hook chưa xác định, nội dung ngoài danh sách và nguồn ngoài epoch. Không chứng minh được thì từ chối cả trang. Điều kiện phát hành là HIT thực trên Starter index, home tĩnh, post và page. Nếu một fixture chưa đạt thì giữ tắt và báo nguyên nhân.

## Hợp đồng diagnostics

Thêm full_page_cache tùy chọn cho client cũ/mới trong JSON diagnostics có quyền Admin. Rust serialize enabled: bool, entries và payload_bytes là gauge, hits, misses, bypasses, evictions là bộ đếm u64, bypass_by_reason là object có đủ các khóa bên dưới với giá trị u64 kể cả 0. TypeScript dùng boolean, number và Record<BypassReason, number>. Nếu server cũ thiếu object thì ẩn mục này. Không lưu payload thống kê vào DB.

- Đếm một kết quả cho mỗi request hoàn tất qua hai handler public nói trên, không tính API/tài nguyên ngoài các handler và request bị hủy. HIT gồm follower lấy được HTML. MISS chỉ khi leader insert thành công. Còn lại BYPASS, gồm follower không lấy được kết quả. Lý do đầu tiên khi dừng theo trình tự guard, không chạy thêm truy vấn để phân loại.
- disabled (cờ tắt), mode (Dev/Safe/đang chuyển trạng thái), request (method, query, credential, điều kiện), origin, route (gồm redirect/404), commerce, extension, dynamic (gồm epoch thay đổi), error (lỗi tại bất kỳ bước nào, kể cả trạng thái không đọc được hoặc leader hỏng), capacity (quá giới hạn), timeout (follower hết 150 ms). Follower nhận từ chối từ leader dùng cùng lý do. Evictions chỉ đếm mục LRU bị đẩy ra vì giới hạn. Dọn mục hết TTL hoặc sai epoch trước khi đọc gauge.
- Snapshot nhất quán, tổng nhóm lý do bằng bypasses. Mẫu số 0 hiện “—”. Kiểm thử contract Rust + TS, dữ liệu cũ, đếm sau Clear và restart, bản dịch Admin Style A. Không công khai header debug.

Các đường dẫn dưới đây dùng E = cms/crates/opendash-engine/src, S = cms/crates/opendash-server, R = S/src/routes, A = cms/admin/src. Dấu ngoặc nhọn liệt kê từng file cùng thư mục.

## Detailed Implementation Plan

### Slice S01: Audit và bộ nhớ
- **Dependencies:** Baseline. Lập ma trận writer và thành phần render trước khi mở eligibility.
- **File Ownership:** Tạo E/page_cache.rs. Sửa E/{lib,state}.rs, S/src/cli_main.rs. Đặt Arc<FullPageCache> trong AppState, không phụ thuộc server. Sửa khởi tạo test tại S/src/metadata_middleware_benchmark_tests.rs, R/{operations/tests/tests,plugin/tests/declarative_ui_tests,updates/scheduler_tests,fields,auth_security/test_support}.rs và S/tests/{site_media_seo/sitemap_privacy_ingress,ops/legacy_theme_assets,ops/blueprint_v1_2}.rs. Chỉ sửa writer E/storage trong ma trận nếu thiếu bump. Sửa R/operations/restore_and_maintenance.rs để chặn recovery chưa xong.
- **Acceptance Criteria:** Mặc định tắt, kiểm soát byte, TTL, epoch, đồng thời và drop. Không thêm SQL ngoài storage.
- **Rollback:** Tắt cờ và restart.

### Slice S02: HTML công khai
- **Dependencies:** S01.
- **File Ownership:** Tạo R/public_content/page_cache.rs. Sửa R/{public,seo,public_csp}.rs, R/public_content/{mod,types,services,index_home_render,assets_and_sitemap/render_entry_response_with_cache}.rs, cms/crates/opendash-template-sec/src/template_sec/nonces.rs (RenderBudget).
- **Acceptance Criteria:** Home và post/page trên fixture thực có hit, giữ header, draft và mọi bypass. Không bỏ qua tác dụng phụ của hook.
- **Rollback:** Bỏ nối cache, dùng renderer gốc.

### Slice S03: Vận hành và chứng cứ
- **Dependencies:** S02.
- **File Ownership:** Sửa R/operations/diagnostics.rs, A/{api/operations.ts,features/system/SystemStatus.tsx}, cms/l10n/{vi.po,opendash.pot}. Tạo S/tests/full_page_cache.rs và docs/verification/full-page-cache.md.
- **Acceptance Criteria:** Clear và số liệu đúng, có benchmark đối chứng, hướng dẫn bật/tắt và giới hạn hỗ trợ.
- **Rollback:** Ẩn phần thống kê, giữ API cũ và tắt cờ.

### Verification Plan

- Tầng 0 giữa slice chỉ python3 cms/scripts/run-tests.py --check và npm --prefix cms/admin run typecheck nếu sửa Admin. Cuối tính năng sync origin/main một lần, chạy check-tier1-fast.py, npm --prefix cms/admin run build, run-tests.py --changed, git diff --check, E2E site riêng và drift report. Tầng 2 theo đợt release.
- Test clock giả, eviction, giới hạn byte, concurrent cold burst, timeout, cancel, clear giữa render, commit giữa đọc và ghi. So sánh OFF/MISS/HIT HTML và headers, phân biệt host/locale, GET/HEAD, query, redirect, 404, preview, CSP, form, theme hook, hai khách, admin bar, giỏ hàng, restore, Dev/Safe. Warm rồi sửa menu/Builder, lưu draft, publish, unpublish, đổi theme, xóa media, ghi MCP. Request mới sau thao tác thành công phải thấy đúng trạng thái. Sai một ca riêng tư hoặc freshness thì không phát hành. Giả lập lỗi SQLite tại is_commerce_enabled trên cache cold và warm, xác nhận không đọc/ghi cache và đếm error. Thử Host trùng, scheme sai, thiếu public_origin, cookie rỗng, HEAD /, no-cache, follower timeout, lỗi leader, hủy leader và thay đổi epoch giữa resolve với lookup.
- Cùng binary release, site tách biệt, fixture chủ index và chủ tĩnh, post/page, theme thực, đo OFF và ON xen kẽ 3 lượt 60s sau warm-up, concurrency 1 và 16. Báo p50/p95 TTFB, throughput, CPU, RSS, SQL/request, hit và bypass cho traffic lặp, hỗn hợp cookie/query, nhiều URL và có ghi. Mục tiêu thử nghiệm p95 warm giảm ≥30% trên trang nặng và p95 bypass tăng ≤5%. Nếu không đạt, giữ tắt và phân tích trước khi mở rộng.

### Runtime configuration

[Settings → Performance](admin-system-performance.md) supersedes the startup-only switch and diagnostics placement. Site policy takes precedence for enabled when set, with the original environment fallback. Limits remain bounded by V1.
