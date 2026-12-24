# Performance V1 — Tải media trên trang công khai

- **Status:** Implemented
- **Approved By:** Owner (Thiên Trần)
- **Approval Evidence:** “Mình duyệt spec Performance V1 nhé. Bạn triển khai trọn gói cả 5 slice, chạy Tier 1, E2E desktop/mobile, benchmark trước và sau trên cả 3 theme rồi mở PR cho mình nhé.”
- **Document ID:** performance-media
- **Author:** Aster · 2026-12-22 · feat/performance-media
- **Owner direction:** “Mình duyệt phạm vi V1 nhé” và “Mình duyệt prototype này nhé.” Owner giao tự tiếp nhận đề xuất hai vòng Goldfish.
- **UX baseline:** prototype/index.html trong worktree, SHA-256 859ae6aec3f644f57c71787a1bd0c27eb951f0a39f326d0cfde75eedd5c2006d. Hợp đồng bên dưới đủ dùng độc lập với demo. Không phát hành server demo, dữ liệu mẫu hay localStorage của prototype.
- **Goldfish Review:** Hai vòng độc lập theo ba vai trò trên nền main `807ffe6e`. Đã tiếp nhận mọi đề xuất. Xem biên bản cuối tài liệu.
- **Migration:** Không thêm bảng, dependency, plugin ABI, worker hay dịch vụ bên ngoài.

## Mục tiêu và quyết định

Người quản trị muốn giảm byte tải đầu, giữ ảnh chính xuất hiện sớm và nhận diện media còn tốn tài nguyên. Khách phải xem được nội dung trên mobile, khi tắt JS hoặc giảm chuyển động. Tiếp nối [System & Performance](admin-system-performance.md) và [Full Page Cache](full-page-cache.md). Giữ mô hình một binary, SQLite, quy tắc [Core](../contracts/CORE_FOUNDATION.md), [Style A](../contracts/ADMIN_UI_STYLE_A.md) và [writer](../contracts/M8_WRITER_INVENTORY.md).

Ảnh Core đã có picture, srcset, WebP và thông tin kích thước. Template od_image mặc định lazy/async. Video thường preload metadata, nền preload none nhưng reveal.js gọi play hàng loạt. Embed có poster đã dùng nút phát, thiếu poster xuất iframe lazy. Phân tán quyết định làm khó bảo vệ hero và tránh tải player khi chưa phát.

Chọn chính sách tại renderer sở hữu markup. Thay HTML toàn trang bằng regex sẽ đụng nội dung không tin cậy, nonce và script. Sửa mọi thẻ bằng JS sau tải là quá muộn với trình quét tài nguyên. Không viết lại bài, AST cũ, file, URL đã ký, HTML thủ công của editor/theme/plugin, CSS tùy ý hay tài nguyên bên thứ ba. Không tối ưu Admin, Studio canvas, preview, API, feed, mail, bản xuất. Không thêm Assets, CDN, minify, preload cache, nén lại ảnh, đo Web Vitals trên server hoặc mở rộng eligibility FPC.

## Detailed Implementation Plan

Đường dẫn sau tương đối với cms/. E = crates/opendash-engine/src, S = crates/opendash-server/src, C = crates/opendash-core/src, A = admin/src. Triển khai một worktree, một PR sau duyệt, checkpoint từng slice.

| Slice | Create | Modify | Delete |
|---|---|---|---|
| S01 | E/storage/settings/media_performance.rs, A/features/system/performance/ | S/app.rs, settings/performance.rs, A/api/performance.ts, PerformancePage.tsx, i18n | Không |
| S02 | C/media/loading.rs | C/media/render.rs, E/page, E/field_hydrate, S/builtin_blocks/image/block.json, Studio và catalog | Không |
| S03 | A/public-blocks/media.js | reveal.js, embed.js, entrypoint, E/page và bundle sinh tự động | Không |
| S04 | Test race và render context | E/content_render, template-sec, S/routes/public*, E/page_cache | Không |
| S05 | Diagnostics, E2E và script benchmark | A/api/client.ts, docs/verification khi triển khai | Không |

### Slice S01 — Chính sách, lưu cấu hình và giao diện

- **Dependencies:** Không.
- **File Ownership:** E/storage/settings, S/routes/settings, A/features/system và A/api/performance.ts
- **Rollback:** Dùng binary cũ, giữ hai option riêng trong bản sao SQLite.

- A/features/system/PerformancePage.tsx tách shell và bốn tab Cache, Images, Videos & embeds, Diagnostics theo thứ tự này. Giữ #/settings/performance mặc định Cache, hỗ trợ ?tab=images|videos|diagnostics|cache, phục hồi back/forward, giá trị lạ về Cache. Chỉ admin. Giữ shell, sidebar, typography, nhóm hàng phẳng, preview bên phải 306 px, xuống dưới khi viewport ≤1120 px. Bốn tab đủ đọc ở 320 px, phím mũi tên/Home/End, focus rõ, aria-selected, switch có nhãn và mô tả, vùng chạm ≥44 px, footer cố định không che nội dung, thông báo aria-live. Dịch EN/VI qua i18n và catalog, không thêm literal chưa phân loại.
- Images và Videos có minh họa bằng tài nguyên nội bộ, ghi rõ ví dụ, cập nhật theo draft, phân biệt đầu màn hình và dưới nếp gấp. Preview hiển thị hero, vùng cuộn, responsive, WebP, mobile và trạng thái chờ click theo draft, kèm chú thích override từng block. Không nhúng tài nguyên thật. Advanced settings chứa decode/preload và loại trừ. Cache giữ trạng thái, nguồn cấu hình, giới hạn, thống kê cửa sổ, bypass reasons, Refresh và Clear page cache có xác nhận, không xóa draft. Diagnostics không có footer lưu.
- Mỗi tab có draft riêng trong bộ nhớ, đánh dấu tab bẩn kèm tên truy cập. Restore defaults xác nhận và chỉ đổi draft tab, Discard phục hồi bản đã lưu, Save settings chỉ gửi tab hiện tại, khóa chống submit lặp. Giữ draft khi đổi tab, cảnh báo rời trang qua dirty navigation, bảo toàn khi 401 cùng tài khoản/site và 412, xóa khi đăng xuất chủ động hoặc đổi danh tính/site. 412 hiển thị bản mới và cho chọn reload hoặc giữ thay đổi sau so sánh, không tự ghi đè. Bỏ response cũ theo session epoch và số request. Không giả lập kết quả lưu hoặc clear.
- Giữ API Cache và key _full_page_cache_v1. TTL 1–60 giây, RAM 1–32 MiB. Thêm biến thể Change::Cache trong E/storage/settings/performance.rs nhận {cache:{ttl_seconds,max_mib,enabled?}} trong cùng transaction, vẫn hỗ trợ hai body cũ.
- Thêm reset_enabled?:true trong cache, loại trừ lẫn nhau với enabled. Thiếu cả hai giữ nguyên override. E/page_cache/policy.rs snapshot thêm defaults:{enabled,enabled_source,ttl_seconds:60,max_mib:32} lấy từ env_enabled và nguồn environment/default kể cả khi site override.
- Restore đặt draft 60/32, hiển thị giá trị hiệu lực kèm nguồn và đánh dấu reset_enabled để ghi enabled=None. Sửa limits sau Restore vẫn giữ reset_enabled, đổi toggle chủ động thay cờ bằng enabled. Gửi một PUT, revision tăng một lần nếu khác. Server cũ thiếu defaults giữ UX lưu cũ, ẩn reset và không gửi body mới. Không mở rộng quyền clear.
- Thêm GET/PUT /api/admin/settings/performance/media/{images|videos} qua S/app.rs và S/routes/settings/performance.rs, A/api/performance.ts dùng client.ts. GET trả {schema_version:1,revision,settings,defaults,can_edit,blocked_by,source}, ETag "media-images-<revision>" hoặc "media-videos-<revision>", private no-store kể cả lỗi. source = default|site. PUT full settings đúng tab, admin + CSRF + origin như Cache, kiểm tra trạng thái writable của site theo cùng vòng đời, không phụ thuộc FPC bật, theme hay plugin. 401/403, 428 thiếu If-Match, 400 sai cú pháp/validation, 412 stale, 413 quá 16 KiB, 503 khi không thể đọc/ghi an toàn.
- Adapter riêng cho media dùng DefaultBodyLimit 16 KiB, không kế thừa giới hạn 4 KiB và mapping gom lỗi của Cache. Bảo toàn 413 từ JsonRejection, ETag yêu cầu đúng tab và số thập phân trong dấu nháy, sai dạng 400, khác revision 412. Layer ngoài cùng gắn private, no-store cả GET/PUT thất bại. Giữ nguyên mã lỗi cũ Cache. Trả snapshot mới, lỗi có mã i18n. Từ chối null, enum lạ, trường thiếu/thừa, khóa trùng, số thay boolean, revision overflow.
- Hai key riêng _performance_images_v1, _performance_videos_v1 trong site_global_option_values. Chỉ storage đọc/ghi SQL. Bảo vệ khỏi generic options, import hoặc plugin ghi trực tiếp, xác minh contract backup/restore và inventory writer. Bản ghi {schema_version:1,revision:u64,settings}. Thiếu key = revision 0, mặc định như dưới cho cả site mới và nâng cấp. Lỗi DB, JSON hỏng hoặc version tương lai không tự sửa, khóa tab tương ứng và cho retry. Trang public dùng hành vi cũ cho policy lỗi và bỏ cache HTML liên quan. Không rollback nội dung hay xóa option khi downgrade.
- Tái sử dụng admission, lease, worker chống hủy giữa commit như PUT Cache. BEGIN IMMEDIATE, đọc lại revision trong transaction, so sánh cấu hình chuẩn hóa, no-op không ghi/clear/log. Sau commit thay đổi thật ghi activity settings.performance_updated gồm tab, revision và tên trường, không ghi selector, cookie, URL hay nội dung trang. Lỗi log không đảo commit. Tích hợp hàng rào cache ở S04 trước khi bật route.

- **Acceptance Criteria:** Mỗi tab lưu độc lập, reset đúng nguồn cấu hình. Draft an toàn khi đổi tab, lỗi quyền hoặc xung đột phiên bản.

### Slice S02 — Chính sách ảnh và Studio

- **Dependencies:** S01.
- **File Ownership:** C/media, E/page, E/field_hydrate, S/builtin_blocks/image và Studio
- **Rollback:** Quay lại renderer và catalog cùng phiên bản, giữ bản sao AST trước nâng cấp.

- Images settings chính xác gồm lazy, hero, responsive, webp, dimensions mặc định true, bg false, decode "auto"|"async" mặc định auto, exclude mảng chuỗi rỗng. Videos dùng cùng hợp đồng exclude. UI một selector mỗi dòng, trim, bỏ trống và trùng giữ thứ tự. Giới hạn 32 mục, mỗi mục tối đa 64 byte ASCII, chỉ tên thẻ img/video/iframe hoặc .class, #id với tên [A-Za-z_][A-Za-z0-9_-]*. Không nhận tổ hợp, wildcard, URL, mã JS. Đối chiếu đúng token cuối đã biết tại renderer của phần tử hoặc wrapper block trực tiếp, không tìm ancestor tùy ý. Hiển thị cú pháp và lỗi dòng. Exclude giữ hành vi cũ toàn bộ phần tử kể cả lazy vốn có, không ép eager.
- Kiểu thuần Rust ở C/media, không I/O. Mỗi public render lấy snapshot cả hai policy một lần trước render, truyền trong context đến E/page/media_render.rs, blocks_leaf, blocks_chrome_menu (kể cả as_picture_input của logo), blocks_media_share, blocks_entry, blocks_entry_field_complex, loop_list_card, blocks_layout và blocks_interactive. Dùng metadata hydration có sẵn, không query theo ảnh. Thứ tự ưu tiên an toàn/preview → loại trừ → explicit của tác giả → ngữ cảnh deferred (slide sau, tab ẩn) → hero → global. Không lưu trạng thái hero trên process. Duyệt theo thứ tự cây hiển thị của tài liệu chính, bỏ header/logo/nav, footer, loop, block ẩn, thumbnail và poster phụ. Hero là ảnh chính đầu tiên có vai trò cover/hero hoặc ảnh nội dung đầu tiên ở section hiển thị đầu tiên, không tự đo viewport bằng UA. Nếu không xác định được giữ ảnh đầu có thể thấy ở auto, không gán high tùy tiện.
- Trước emit Core duyệt AST chính hữu hạn trong giới hạn depth/node hiện có để lấy đường dẫn ứng viên và phát hiện explicit high ở các node ảnh chính. Một RenderBudget cấp tài liệu được chia cho mọi subrender, chỉ node ứng viên được tiêu một high tự động nếu cây chính không có explicit high. Pattern đã render trong blocks_runtime.rs, fragment tái sử dụng, loop, template-part và helper không được tự cấp high, không lưu ưu tiên theo từng lần lặp.
- Explicit high trong helper hay pattern độc lập luôn giữ, kể cả khi gọi sau body. Cam kết tối đa một high tự động, không giới hạn high do tác giả. Test pattern lặp, nhiều ứng viên, helper sau body và không rò trạng thái giữa request.
- Đánh dấu trên img của ứng viên Core trước khi chọn loading bằng data-od-hero="1" và data-od-loading-source="explicit|auto|excluded" theo quyết định loading thực tế. Không suy luận override nếu thiếu marker. Không nhận marker từ DOM làm input cho chính sách. Không tự thêm preload link. Deferred mặc định lazy/low khi lazy bật. Hero bật → eager/high, tắt hero giữ ảnh đầu auto. lazy off bỏ lazy tự động, không đổi explicit. Logo eager, ảnh dưới vùng đầu dùng native loading lazy. Không dùng JS thay src ảnh thường.
- Bổ sung thuộc tính tùy chọn loading auto|lazy|eager và fetchpriority auto|high|low cho core/image ở S/builtin_blocks/image/block.json bằng hai select theo [Unified Field Schema](../contracts/UNIFIED_FIELD_SCHEMA.md), cập nhật contracts/core-catalog.json và scripts/fixtures/studio-block-consumers.json theo pipeline, validator, inspector Studio và roundtrip BuilderDocument. Thiếu = auto không ghi lại AST cũ. Chặn cặp lazy/high khi save mới, giải thích ngay tại control. Lazy explicit không được tự gán high, high explicit không tự lazy. Không thay intent của template explicit. Giữ preview như trước, không yêu cầu migration content.
- Auto của Studio là sentinel, không truyền chuỗi auto vào loading của ResponsivePictureInput. Dùng API nội bộ typed với Omit|Lazy|Eager ở C/media/render.rs cho picture và fallback, Omit không in thuộc tính. Giữ nguyên validator công khai lazy|eager và đường cũ của template. Dùng Omit khi không yêu cầu eager/lazy. C/media/render.rs giữ kiểm tra URL, descriptor, alt, escaping và fallback. responsive dùng đúng sizes theo slot đã biết (gallery/cột/loop), không bịa breakpoint, không có dữ liệu giữ sizes an toàn.
- Khi tắt bỏ srcset tự sinh và sizes, dùng một src hợp lệ. webp chỉ dùng variant đã có nhỏ hơn fallback tương ứng và có fallback, tắt không chuyển file WebP gốc.
- Tại E/field_hydrate/media_and_links.rs lấy byte_size gốc nullable qua batch storage của HydratedMediaRow, không thêm query mỗi ảnh. Tạo bộ candidate public riêng song song dữ liệu cũ, truyền riêng qua provenance SafeMediaObject không serialize byte vào payload công khai. So từng WebP cùng width/height và crop, byte dương nhỏ hơn nghiêm ngặt. Thiếu cặp hay không phủ đầy đủ descriptor fallback kể cả kích thước lớn nhất thì bỏ source WebP thay vì upscale thumbnail. Khi responsive off không sinh source variant. Preview, exclude và lỗi policy giữ bộ cũ. dimensions chỉ thêm cặp dương đúng tỷ lệ nếu biết và chưa có, không xóa kích thước tác giả. decode auto giữ mặc định của renderer, async chỉ trên ảnh tương thích.
- bg opt-in chỉ với ảnh nền Core do renderer sở hữu, ngoài vùng đầu, qua lớp ảnh trang trí absolute, alt rỗng, giữ cover/position/overlay, pointer-events none, không xuất trùng CSS URL. Trường hợp không tương đương giữ CSS gốc.

- **Acceptance Criteria:** HTML Core đúng thứ tự ưu tiên, không mất fallback. AST cũ roundtrip không đổi. Preview không đổi cách tải.

### Slice S03 — Video, nền và embed

- **Dependencies:** S02.
- **File Ownership:** A/public-blocks, S/routes/builder_assets và E/page
- **Rollback:** Khôi phục renderer và bundle cũ cùng lúc.

- Videos settings gồm video, background, pause, motion, iframe, click = true, mobile = false (true nghĩa là tắt video nền khi khung nhìn ≤767 CSS px), preload "auto"|"metadata"|"none" mặc định auto, exclude như S02. Chính sách video tự phát của tác giả giữ muted/playsinline và giới hạn trình duyệt. Không tự bật âm, không tự phát video có controls do khách điều khiển.
- E/page/blocks_leaf.rs, blocks_entry_field_complex.rs và blocks_section.rs chỉ đánh dấu video URL đã kiểm tra thuộc block Core. Lazy bật → video controls giữ poster, kích thước, src và preload=none, không autoplay ngoài tầm nhìn. A/public-blocks dùng IntersectionObserver rootMargin 300px cho phép preload gần vùng nhìn, auto tương ứng metadata, none chờ thao tác, không tự play. Đây là gợi ý native, đo request thực trên Chrome. Khi lazy tắt áp dụng preload từ đầu. Giữ controls hoạt động khi JS lỗi và khi click sớm. Poster local hợp lệ hoặc màu nền ổn định nếu thiếu, không tạo ảnh từ video ở server.
- Tách xử lý video nền khỏi vòng play vô điều kiện của reveal.js. Fallback tĩnh luôn có, giữ aria-hidden. Với background bật, preload none và chỉ gắn src từ URL media nội bộ hợp lệ khi gần, chỉ play khi giao nhau thật nếu pause bật. Khi background tắt cho gắn sớm, pause vẫn độc lập. matchMedia mobile, prefers-reduced-motion và document.hidden ưu tiên hơn autoplay.
- Khi khách yêu cầu giảm chuyển động, motion bật chặn gắn src và tải video nền, motion tắt cho phép tải theo khoảng cách nhưng luôn cấm autoplay. UI mô tả rõ khác biệt. Mobile bật luôn chặn src trên màn nhỏ kể cả khi background tắt.
- Đánh dấu nền mới bằng data-od-bg-policy="1", giữ nhánh reveal.js cũ chỉ cho marker legacy không có policy (exclude, lỗi hoặc HTML cũ), không khởi động hai lần. Nghe resize, thay đổi preference, visibility, bfcache, hủy listeners/observer qua signal, chặn promise play cũ và retry storm, bỏ source khi chuyển sang mobile bị chặn. Không có observer → controls native và nền tĩnh. Không JS → ảnh nền fallback. Không fetch URL từ data tùy ý.
- E/page/blocks_embed_toc.rs và A/public-blocks/embed.js giữ allowlist URL/provider, nonce, sandbox, referrer policy, title, permission và giới hạn budget. Poster chủ động tiếp tục click-to-play. Với click bật, YouTube/Vimeo thiếu poster dùng nút có icon Core, title đã escape và nền cục bộ, không gọi oEmbed, DNS hay thumbnail ngoài trước click. Enter/Space thay duy nhất một iframe, chuyển focus, có link an toàn dự phòng khi không JS.
- Validate lại HTTPS, origin chính xác và đường dẫn player theo cùng quy tắc server trước tạo iframe kể cả DOM bị sửa. Không innerHTML. Không được bỏ bước đồng ý của site. Click tắt và không poster → iframe trực tiếp lazy nếu iframe bật, bỏ thuộc tính lazy nếu tắt. Khi click, tải ngay bất kể iframe lazy. Preview giữ placeholder. Dùng pipeline public-blocks có sẵn và needs_blocks_js, không thêm runtime thứ hai.

- **Acceptance Criteria:** Player chỉ được tạo sau tương tác khi click-to-play bật. Video nền tuân thủ mobile và reduced motion. Video thường vẫn phát được khi JS lỗi.

### Slice S04 — Tích hợp theme, cache và tính nhất quán

- **Dependencies:** S03.
- **File Ownership:** S/routes/public_content, E/media_policy, E/page_cache và opendash-template-sec
- **Rollback:** Khởi động lại bằng binary trước nâng cấp để bỏ HTML trong RAM.

- Điểm tạo snapshot là render công khai sau khi quyết định MISS/BYPASS, trước tạo HTML. Mở rộng render context typed từ S/routes/public.rs và các đường public content tương ứng, đi qua E/content_render, E/page, giữ context absent cho preview. Dùng cùng policy cho Core khi plugin/theme tùy biến khiến FPC bypass hoặc FPC tắt. Không nhìn cookie để đổi chính sách khách, không phân nhánh UA trong HTML. Không tối ưu lần hai khi HIT.
- Với crates/opendash-template-sec/src/template_sec/image_nonces.rs, truyền policy thuần dữ liệu từ host cùng SafeMediaObject theo request, không cho template tự tạo provenance. Phân biệt tham số truyền thật theo positional/keyword với default trước extract_str_arg, giữ loading/decoding/fetchpriority/sizes/class/picture_class do tác giả chỉ định. Không suy hero từ thứ tự gọi helper, theme đánh dấu explicit. Không thay ABI od_image, giữ trần 128, substitution vị trí an toàn và budget. Theme và plugin hưởng tự động ở block Core hoặc helper hỗ trợ, phần HTML khác chỉ được thống kê. Không phát sinh quyền đọc media private.
- Storage đọc hai key trong cùng snapshot, lookup dựa trên epoch/generation hiện có. Không mở transaction xuyên render.
- Giữ SiteCoordinator admission và full_page_cache.writer.lock() qua recheck, transaction và cài lại policy. Gọi committing() ngay trước COMMIT thay đổi thực để chặn lookup và publish. Sau COMMIT dùng install đúng một lần với policy Cache hiện tại, hàm này đã bump epoch và reset, không gọi clear riêng. Không tháo pending_commit trước install. Giữ trạng thái disabled/recovery, không reset cấu hình, không cho cửa sổ trả HTML cũ sau save.
- Commit lỗi → rollback, đọc lại nguồn đã commit và giữ bypass nếu không chắc. In-flight trước save có thể hoàn tất cho chính client đó, không được tái populate. Bảo toàn invalidation qua data_version, restore, safe mode và restart. Không cache fragment sinh bởi policy cũ sau bump.
- Media lỗi chỉ render fallback với HTML không được publish. Truyền lỗi qua cờ trong kết quả render, gọi E/page_cache::audit::reject() trong HTTP future có audit scope trước Visit::finish, không dựa vào task-local trong worker. Không dùng POST riêng từ trình duyệt để clear sau PUT.
- Kiểm tra E/page_cache.rs, page_cache/policy.rs và S/routes/public_content/page_cache.rs cho race HIT/leader/follower, admission bị chặn và publish sau epoch. Bổ sung inventory mutation, tài liệu API/theme và hướng dẫn rollback. Đổi mặc định bằng Restore defaults khác với quay về hành vi cũ. Khôi phục vận hành bằng bản binary trước và backup trước nâng cấp, không xóa dữ liệu người dùng.

- **Acceptance Criteria:** Không trả HTML cũ cho request mới sau khi lưu thành công. Theme bypass vẫn có chính sách media. Không thay đổi quyền truy cập hay điều kiện cache.

### Slice S05 — Diagnostics và bằng chứng

- **Dependencies:** S04.
- **File Ownership:** A/api/client.ts, PerformanceDiagnostics.tsx, cms/scripts và docs/verification
- **Rollback:** Gỡ tab chẩn đoán cùng helper đọc HTML, không có báo cáo lưu trên máy chủ.

- Phân tích theo yêu cầu, admin-only, không lưu báo cáo. Dùng browser cùng origin với trang công khai, một GET ẩn danh qua helper riêng trong A/api/client.ts. Không gửi CSRF, credentials, bearer, referrer hay custom headers, redirect error, mode same-origin, cache no-store. Không gọi server fetch URL. Nếu public origin khác Admin thì báo không hỗ trợ. Dùng public origin cấu hình đáng tin, so sánh scheme/host/port sau URL parse.
- Chỉ nhận URL tuyệt đối HTTP(S) ≤2048 ký tự, path public, không userinfo, fragment, query, dấu gạch chéo ngược, mã hóa phân cách, dot segments hay prefix hệ thống. Chỉ nhận / hoặc permalink trang public khớp namespace fallback đã đối chiếu S/app.rs.
- Kiểm tra chuỗi thô trước URL parse và từng segment sau decode UTF-8 đúng một lượt, từ chối encoding lỗi, double-encoding, control, segment rỗng giữa đường dẫn, dot và ký tự phân cách. Kiểm tra lại đường dẫn đã chuẩn hóa, chặn không phân biệt hoa thường mọi prefix hệ thống gồm admin, builder, api, auth, assets, uploads, media, theme, themes, p, preview, robots.txt, sitemap.xml, sitemaps và route dành riêng từ router merge. Fixture parity với router, assert zero GET cho từng URL bị loại. Không xác nhận trước trang tồn tại, 404 báo không hỗ trợ. Không theo liên kết, không tải iframe/script/img. Thông báo lượt đo có thể được ghi trong analytics, no-store có thể khiến FPC bypass.
- Hủy khi đổi tab, hết phiên, chạy yêu cầu mới, unmount hoặc sau 5 giây. Một lần một URL, chỉ 200 text/html UTF-8. Đọc stream giới hạn 2 MiB sau giải nén, hủy khi vượt, lỗi mạng/redirect/timeout/không hỗ trợ có thông điệp và thử lại.
- Parse trong nội dung template inert thuộc document tách biệt không browsing context, tuyệt đối không nối DOM sống, không chạy script, không render chuỗi HTML. Chỉ trả số đếm hữu hạn và mã khuyến nghị nội bộ. Test không gọi subresource, custom elements hay base URL. Nếu CSP không cho parse, báo không hỗ trợ và không nới CSP.
- Summary hiển thị URL, thời điểm, số byte HTML đã giải nén, số img (picture tính một), video, iframe và trigger chờ click riêng, stylesheet link, script ngoài, số img lazy, ảnh thiếu cặp kích thước, nghi vấn hero lazy theo marker Core và player tải trực tiếp.
- External embeds là số iframe HTTP(S) khác origin cộng trigger data-od-embed-trigger của provider ngoài chưa phát, tách tổng theo iframe trực tiếp/iframe lazy/trigger không tính trùng. Chỉ cảnh báo player trực tiếp khi đúng provider và iframe thiếu loading lazy, không suy đã truyền byte. Hero lazy cần marker S02 và loading lazy, ghi nguồn theo marker hợp lệ, không có marker thì chỉ đếm chung. Bỏ template, noscript, inline CSS/JS, không gọi đây là byte truyền mạng hay LCP thực.
- Recommendations chỉ xuất khi có bằng chứng, phân biệt block override, liên kết đúng tab nhưng không tự sửa. Dùng HTML đã lưu, cảnh báo draft chưa áp dụng. Không suy HIT từ tốc độ. Có empty, partial coverage, error, loading, success và trạng thái không có khuyến nghị.

- **Acceptance Criteria:** Báo cáo chỉ dựa vào HTML công khai cùng origin, không phát request phụ và không dùng số minh họa. Có số đo đối chứng theo từng fixture trước PR.

### Verification Plan

1. S01–S04 chỉ chạy python3 cms/scripts/run-tests.py --check, npm --prefix cms/admin run typecheck khi chạm Admin. Sau S05 sync main một lần, build public blocks theo pipeline repo, check-tier1-fast.py, build Admin, run-tests.py --changed, git diff --check, drift và E2E trước PR. Tier 2 theo đợt release.
2. Unit matrix Rust/TS cho defaults, validation và precedence, gallery/loop/slider, explicit template, old AST, ID/media sai, private/preview, CSS fallback, nonce/budget, kích thước và WebP. API test reset rồi đổi TTL, env override, 16 KiB và vượt trần, 400/412/413/428, header lỗi, auth, origin, CSRF, option access, 2 tab/2 browser, stale, no-op, lỗi SQL/commit, khôi phục, cache HIT→save→MISS→HIT, bypass custom theme, epoch race, admin clear khi draft. Chứng minh không đổi stored content.
3. E2E Chrome 1440×900 và 390×844, kiểm tra 320 CSS px, EN/VI, bàn phím, zoom 200%, focus, dirty/401/412, quyền editor, save/reload, deep links, tab error độc lập. Network trace cho hero, scroll gần/xa, pause, đổi mobile và motion, video bấm sớm, offline, JS tắt, thiếu observer, CSP, poster thiếu, không có request player trước click. Diagnostics test URL encoding, redirect, response quá cỡ, MIME, HTML độc hại, custom element, cache warm, stale và zero subrequests. Hồi quy session_boot, system_performance, FPC benchmark, public blocks, template security và Studio roundtrip.
4. Benchmark cùng fixture bản trước và sau trên Starter, Storefront, một showcase tùy biến có gallery, slider, nền và embed, bản sao local. Mỗi tổ hợp desktop/mobile × FPC OFF/ON, ghi eligibility, cold MISS và warm HIT hoặc BYPASS thật. Profile Chrome mới, cùng browser, CPU 4× slowdown, 10 Mbps, RTT 80 ms, cùng nội dung và vị trí cuộn, không extension. Tách Starter hợp lệ core/entry-featured-image với responsive variants để chứng minh HIT → save responsive off → MISS (HTML đổi) → HIT. core/image, gallery, video và embed ngoài allowlist E/page_cache/audit.rs nên đo BYPASS riêng, không nới allowlist. 1 warm-up không ghi số + 7 lần đo từng ca. Mỗi MISS clear có xác nhận trước lượt đo. Mỗi HIT clear và prime GET riêng cùng key trước khi mở context khách mới. Không bật Disable cache, không gửi Cache-Control/Pragma và không dùng Diagnostics đo HIT. Ghi delta counter và lý do bypass trên site cô lập từng lượt. Fixture embed không poster gần viewport để baseline lazy có request ngoài, thêm media xa viewport để đo byte tiết kiệm. Thu request, encoded bytes trước cuộn trong 5 giây, LCP, CLS, TTFB, kích thước HTML, median và p75, sau đó trace cuộn và play. Cố định phản hồi ngoài bằng fixture cục bộ cho cả hai phía. Không tuyên bố kết quả khi thiếu mẫu.
5. Gate từng ca tương đương: không gán lazy tự động cho hero, không request player trước click, không tải nền bị chặn, không tải trùng src, không mất hình/âm thanh/controls. Trang fixture nhiều media dưới nếp gấp phải giảm byte đầu và giảm request ngoài nếu baseline lớn hơn 0, nếu bằng 0 phải giữ 0. Median LCP không xấu hơn quá max(100 ms, 5%), p75 CLS không tăng quá 0.02. Vượt thì điều tra và chạy lại đúng ca, chưa đạt không đề nghị merge. Ghi SHA, dữ liệu thô đã bỏ thông tin nhạy cảm, giới hạn, screenshot và kết quả thật trong docs/verification trước khi đổi SITEMAP thành Verified.

## Biên bản Goldfish

Bản nháp `b4154499` → bản xử lý vòng 1 `10e38942`. Ba reviewer kiểm tra lại diff ở vòng 2. Tổng 12 lượt Major, gồm hai nhận xét cùng chủ đề reduced motion. Không có Blocker. Tất cả Major đã được xác nhận đóng. Bản cuối sửa thêm dấu phẩy lặp và tách tiêu chí nghiệm thu từng slice để dễ đọc.

| Vai trò | Vòng 1 | Xử lý và kết quả vòng 2 |
|---|---|---|
| Codebase details | 4 Major, 1 Nit | Chốt reset theo environment, adapter lỗi riêng, install đúng một lần, fixture cache hợp lệ và bảng file. Đã đóng. |
| Implementation readiness | 4 Major và ghi chú nhỏ | Chốt bỏ loading auto khi emit, kiểm chứng byte WebP, ngân sách hero, tách nền legacy và mới, bổ sung schema, catalog và logo. Đã đóng. |
| Design critic | 4 Major, 1 Nit | Chốt phạm vi URL, marker, benchmark lạnh và ấm, reduced motion, preview và cách đếm embed. Đã đóng. |

Hai vòng trên là review thiết kế. Các bài kiểm thử và benchmark ở Verification Plan là điều kiện nghiệm thu sau triển khai.
