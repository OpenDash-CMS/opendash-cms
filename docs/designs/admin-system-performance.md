# Admin System & Performance

- **Status:** Proposed
- **Document ID:** admin-system-performance
- **Author:** Aster · 2026-12-21 · baseline `d90a880f` · `feat/admin-system-performance`
- **Owner direction:** “Mình duyệt prototype này.” Owner yêu cầu “trang System → Updates không được đưa ra các update các plugin và theme không được cài đặt trong admin nhé.” Đã ủy quyền tiếp nhận đề xuất hai vòng Goldfish. Phê duyệt UX tách khỏi phê duyệt hợp đồng kỹ thuật.
- **Reference:** Prototype opendash-system.html SHA-256 `9f461ac77dce16f302ea451c75f69bc3133a0486d42c02b6b6c54c2bb85867e9`. Các trạng thái và hành vi dưới đây là hợp đồng để triển khai độc lập với file demo.
- **Migration:** Không. Dùng option nội bộ hiện có. Không thêm dependency, schema, plugin ABI hay tiến trình.

## Mục tiêu và ranh giới

Admin cần biết cache có phục vụ khách được không, hệ thống có cần xử lý không và những gì trên site thực sự cần cập nhật. Thành công khi có thể thay đổi cache không restart, chẩn đoán một site bật nhưng không đủ điều kiện, tìm và xử lý bản cập nhật mà không thấy lời mời cài mới. Không thay đổi cơ chế xuất bản, quyền truy cập, kênh cài mới, feed công khai, backup, CDN, tự nâng cấp Core hay hỗ trợ thêm theme cho cache. Không đưa nút giả lập, dữ liệu mẫu, reset demo, số phiên bản cố định vào sản phẩm.

Thay phần UI và cấu hình khởi động của [Full Page Cache V1](full-page-cache.md), giữ giới hạn an toàn render, quyền, origin và invalidation. Thay phần phạm vi gói của [Official Update Center](official-update-center.md) cho Admin và scheduler, giữ kiểm chứng, chính sách phiên bản, rollback và cảnh báo rủi ro. Áp dụng [Core Foundation](../contracts/CORE_FOUNDATION.md), [Style A](../contracts/ADMIN_UI_STYLE_A.md), [writer inventory](../contracts/M8_WRITER_INVENTORY.md). PR #815 về tunnel độc lập, không giả định đã merge và không nới kiểm tra origin tại đây.

Quy ước đường dẫn dưới cms/ gồm A = admin/src, E = crates/opendash-engine/src, R = crates/opendash-server/src, T = crates/opendash-server/tests. Mốc dòng theo baseline. Mã SQL thuộc E/storage, API Admin đi qua A/api/client.ts. Mọi endpoint ở đây chỉ cho Admin và trả no-store. Ghi yêu cầu CSRF, admission đúng một lần, không giữ khóa đồng bộ khi await.

## Điều hướng và trải nghiệm chung

| Vị trí | Hash chính | Quy ước |
| --- | --- | --- |
| Settings → Performance | `#/settings/performance` | Sau Commerce, trước trang mở rộng. |
| System → Overview | `#/system/overview` | Mặc định của nhóm System cuối sidebar, sau Settings. |
| System → Updates | `#/system/updates` | Badge chỉ khi số bản cần xử lý lớn hơn 0. |

Giữ nhóm sidebar SYSTEM, Users, Plugins, các trang còn lại và Utilities gồm lịch sử, backup, search, media, Hub khi có. Dùng view system riêng. Chuyển `#/tools/health`, `#/tools/updates` và `#/system` bằng redirectHash + replace một lần về đích tương ứng, không tạo vòng lặp Back. Không nhận sub lạ. Cập nhật title, breadcrumb, menu cha/con, Quick jump, dashboard, thông báo, liên kết từ theme/plugin và tài liệu. Guard cả hash cũ, mới, menu, mount và API. Editor không thấy badge, không tải dữ liệu, deep link theo fallback quyền hiện có.

Dùng AdminPageHeader, primitive hiện có, một mặt phẳng mỗi khu vực, không lồng khung. Desktop 1280px, mobile 390px chuyển bảng thành hàng xếp dọc có nhãn phiên bản, giữ action, không tràn ngang. Dùng sidebar mobile hiện hữu. Hỗ trợ bàn phím, focus khi mở/đóng dialog, aria-live khi lưu, nhãn văn bản đi kèm màu, EN/VI và số nhiều. Tách loading/error/retry từng phần. Hủy request cũ và bỏ kết quả đến muộn khi đổi route, phiên hoặc site. Không ghi đè draft bẩn khi Refresh, bảo vệ điều hướng và reload. Trên 401 giữ draft cùng site/user khi tái xác thực, xóa khi logout/đổi danh tính. 412 giữ bản nhập và cho so sánh, tải lại hoặc áp dụng lại có xác nhận trên phiên bản mới.

## Settings → Performance

1. Đầu trang đặt Full Page Cache, công tắc bật, trạng thái thực tế và hướng xử lý. Toggle lưu tức thời chỉ trường enabled, khóa khi đang gửi hoặc có thay đổi TTL/RAM chưa lưu. Không báo thành công trước phản hồi. Safe Mode, recovery, maintenance chỉ xem. Dev có thể lưu cho Production, hiện rõ đang bypass. Không tự đổi theme, domain, plugin hay Commerce.
2. Hiển thị HIT/(HIT+MISS), số trang và MiB HTML đang dùng / hạn mức. Bên dưới là Lifetime (giây), Memory limit (MiB), Save settings và Discard. Phần Cache activity có HIT, MISS, BYPASS, evictions, tỷ lệ HIT/tổng và lý do thu gọn theo 11 nhóm V1. Mẫu số 0 hiện “—”. Cập nhật khi mở, Refresh, sau lưu và sau Clear. Không dùng số liệu lịch sử để kết luận đang cache được.
3. Nút Clear caches dùng POST /api/admin/system/cache-clear hiện có, giải thích dọn cả template, composition, render và HTML trên site. Chặn bấm lặp, báo kết quả, giữ thống kê từ lúc restart. Số trang có thể tăng lại do request mới. Epoch và số liệu kỹ thuật đặt ở Overview. Khi server cũ thiếu API mới, thông báo không hỗ trợ chỉnh, vẫn cho đọc dữ liệu tương thích và Clear nếu đủ quyền.

### Hợp đồng cấu hình và trạng thái

GET và PUT `/api/admin/settings/performance`. JSON GET gồm `settings:{enabled:boolean,ttl_seconds:integer,max_mib:integer}`, `enabled_source:default|environment|site`, `revision:integer`, `runtime:{state,reasons[],observed_since,eligible_hits,eligible_misses}`, `stats` cùng shape full_page_cache V1. ETag mạnh `"performance-N"` áp dụng cho bản cấu hình. PUT nhận đúng một trong `{"enabled":true}` (hoặc false) và `{"ttl_seconds":60,"max_mib":32}`. Từ chối trường lạ, null, số thực và ngoài khoảng bằng 400. If-Match bắt buộc, thiếu 428, sai revision 412. Thành công trả 200 cùng DTO mới. 401/403 theo guard hiện có, chặn ghi 503 khi trạng thái site không cho phép. Lỗi đọc không trả default như dữ liệu đã lưu. Audit người thao tác và giá trị đổi, không lưu cookie hay URL.

- Option riêng `_full_page_cache_v1` trong site_global_option_values (0001 dòng 474), JSON chứa schema_version=1, revision, enabled tùy chọn, TTL 1–60 giây, RAM 1–32 MiB. Giới hạn ban đầu chỉ cho giảm để giữ trần V1. Không đổi 256 mục, 512 KiB/trang, khóa 4 KiB, 32 leader, follower 150 ms. Không đưa option vào Theme Options, template, API công khai hoặc import theme.
- Khi chưa lưu, revision=0, TTL 60, RAM 32. Enabled đã lưu thắng biến môi trường, nếu chưa có dùng quy tắc OPENDASH_FULL_PAGE_CACHE=1 của V1, cuối cùng tắt. Chỉ lưu giới hạn không được cố định enabled. Runtime an toàn luôn thắng. Sau restore/restart nạp lại từ DB. Khóa hoặc giá trị hỏng thì bypass, báo lỗi riêng, không tự ghi đè hoặc làm hỏng khởi động. Không dựa vào process env để ghi đè site đã lưu khi rollback.
- Một coordinator ghi theo AppState. Trong transaction ghi SQLite, đọc lại và so revision, chỉ tăng khi đổi. Dùng mutex async riêng tuần tự hóa thay đổi và publish. Chặn lookup/insert từ trước commit, commit rồi thay cấu hình, tăng epoch, dọn entries và đánh thức follower dưới cùng khóa LRU, giữ counters. Nếu commit lỗi giữ cấu hình cũ khi rollback chắc chắn, nếu kết quả không rõ giữ bypass tới khi đọc lại DB. Hoàn tất kể cả khi client ngắt. Request đã phát có thể hoàn tất. Không cho render cũ lưu lại sau đổi. Không đọc option mới trên mỗi GET HTML. Không giữ khóa qua I/O mạng.
- Dùng cùng logic điều kiện site với request V1. Theo thứ tự ưu tiên, Disabled khi tắt, Inactive khi không thể chứng minh site đủ điều kiện (mode, thiếu/sai public origin, Commerce, theme khác Starter nguyên bản theo digest, plugin bật, lỗi kiểm tra), Warming up khi đủ điều kiện và chưa có HIT trong cửa sổ hiện hành, Active khi có HIT, Limited nếu đã có HIT và có từ chối do nội dung động hoặc giới hạn. Không coi Cookie/query hay người dùng đăng nhập là lỗi site. Sau clear, epoch/cấu hình đổi, restart hoặc TTL hết toàn bộ, bắt đầu cửa sổ mới. Khi chỉ có từ chối động mà không có HIT/MISS, hiện Limited. Mỗi reason có hướng dẫn tương ứng tới General, Themes, Plugins, Commerce hoặc Overview. Không suy ra từ tên theme, lịch sử thống kê hoặc request Admin. Không thu thập dữ liệu từng khách.

## System → Overview

Header System overview + Refresh, thời điểm kiểm tra. Một hàng tổng trạng thái, phiên bản và môi trường, ba ô Application, Database, Updates. Trạng thái tách biệt OK, cần chú ý, lỗi, chưa xác định. Chỉ báo dịch vụ cốt lõi bình thường khi HTTP OK, SQLite ready và không Safe Mode. Lỗi hoặc timeout nguồn riêng chỉ hạ phần phụ thuộc. Dùng kết quả độc lập health, recovery status, diagnostics và summary Updates, có retry. Không coi chưa kiểm tra là cập nhật đầy đủ.

Site information hiển thị theme active, số plugin đang bật, trạng thái thực cache và link Performance. Updates mở màn chi tiết. Chỉ hiện cảnh báo Dashboard cần hành động cho Admin, dùng cùng dữ liệu. Technical diagnostics và Developer information mặc định thu gọn, gồm epoch, môi trường, safe mode, asset counts, Tailwind, dev overlay và số hook. Không có Clear hay cài đặt tại đây.

Mở rộng diagnostics theo hướng cộng trường tùy chọn `active_theme_name`, `enabled_plugin_count`, `page_cache_runtime` dùng chung DTO. Thiếu dữ liệu hiện “—”. Copy system report chỉ tạo văn bản từ allowlist phiên bản CMS, mã trạng thái HTTP/SQLite chuẩn hóa, mode, số plugin, cache state, số cập nhật và thời gian. Không sao chép nguyên JSON, hostname, đường dẫn, email, token, lỗi thô, tên tùy chỉnh hoặc nội dung site. Clipboard bị chặn thì hiển thị văn bản đã lọc để chọn thủ công.

## System → Updates

Header gồm số bản cần xử lý, lần kiểm tra gần nhất và Check for updates. Cảnh báo bảo mật trước. Khối Core tách riêng, hiển thị phiên bản cài, bản đã xác minh, changelog và hướng dẫn theo deployment_channel hiện có. Không chạy lệnh hoặc tự thay binary. Không đoán Panel từ hệ điều hành. Khi chưa có tín hiệu quản lý tin cậy, hiện hướng dẫn thủ công. Safe Mode tạm dừng check, policy, update, rollback. OPENDASH_UPDATES_DISABLED chặn từ xa, vẫn cho rollback offline nếu hợp lệ.

Chỉ một danh sách Installed themes & plugins. Tab All / Themes / Plugins chỉ lọc hàng có bản mới. Sắp security trước, rồi tên và ID. Hiện tên, loại, trạng thái kích hoạt, phiên bản hiện tại → mới, cảnh báo, changelog, action Update. Không có Install, khám phá kho, nút hoặc đường dẫn cài mới. Nhóm Up to date thu gọn chỉ chứa gói có bằng chứng so sánh. Tách Unknown, không có metadata, local mới hơn, không tương thích, managed by Core và lỗi file bằng nhãn chính xác. Bản mới bị chặn vẫn được tính nếu đã xác minh và gói đủ tư cách, kèm nguyên nhân. Chỉ hiện All up to date nếu có đủ bằng chứng. Không có gói nào thì ẩn bộ lọc và hiện thông báo trống, Core hoạt động độc lập.

Update preferences chứa kiểm tra tự động và lựa chọn auto patch/minor từng gói đủ điều kiện. Rollback options chỉ cho bản sao còn hợp lệ của gói đang cài. Giữ modal cảnh báo sửa file, thay đổi quyền, major, schema và điều kiện phiên bản, không tự bật plugin hoặc chuyển theme sau update. Hủy dialog không ghi. Sau thao tác đồng bộ danh sách, counter, badge và cảnh báo. Luôn cho phép đóng lỗi, đọc hướng dẫn và thử lại phù hợp.

### Một nguồn xác định cài đặt cho mọi đường

- Khóa `(site,kind,package_id)`. Bắt đầu từ registry installed_packages của đúng DB (0001 dòng 194–211), chỉ availability=ready, kiểm chứng thư mục hợp lệ theo package loader cùng identity và generation dương. Theme inactive và plugin disabled vẫn là đã cài. Loại feed-only, chưa đăng ký dù có folder, removed, missing, invalid, sai identity, chỉ còn snapshot, orphan policy. Không suy luận bằng slug, tên, display_version hay việc có trong feed. Gói có registry và thư mục hợp lệ nhưng thiếu version hiện Unknown, không có action dựa trên version. Built-in do Core quản lý không có update riêng. Không để mất chứng cứ khi DB scan thất bại, báo inventory unavailable và vô hiệu thao tác, không fallback catalog.
- Chỉ ghép feed đã xác minh theo kind+ID sau lọc, version nghiêm ngặt mới hơn mới được tính. Lọc trước serialize cả packages, cảnh báo, rollback, auto_update_packages và metadata liên quan. Status và summary dùng chung phép chiếu trong E/updates/status.rs thay hợp registered + folder_only + feed_map. Giữ feed gốc và trạng thái chống phát lại nguyên vẹn. Bổ sung `inventory_status`, `feed_status` và `is_active` trên item cho client mới, không đổi kiểu trường cũ. Badge = package_updates_count + 1 nếu core_update_available. Số tab không tính Core hay rollback. Summary không tự gọi mạng. Feed stale/degraded đánh dấu rõ, không đưa số cũ vào badge như đã xác minh mới, giữ rollback offline. Nếu inventory lỗi chỉ báo phần Core đã biết.
- Dùng chung kết quả cho API Admin status/summary, policy, sidebar, Dashboard, notifications, banner từng gói, action và scheduler. Chặn render dữ liệu cũ sau khi đổi site, logout hoặc refresh. Khi cài, gỡ, cập nhật, rollback hay thay chính sách, hủy cache summary/status, bỏ promise cũ, fetch lại. Tái kiểm khi focus, đổi route và sau thay đổi từ tab khác. Không hiện cảnh báo chỉ vì catalog có gói bảo mật chưa cài.
- PUT policy chỉ nhận khóa đủ tư cách, khóa lạ 422. Xóa lựa chọn cũ khi gỡ hẳn để cài lại không kế thừa auto-update. Scheduler kiểm tra lại trạng thái trước tải và trước commit, skip gói mất tư cách hoặc policy bị bỏ. API apply hiện có nhánh generation=0 để cài mới, loại bỏ nhánh này cho Updates. Giữ luồng Install theme/plugin độc lập. Manual apply/rollback bắt buộc expected_generation dương đúng với registry, giữ If-Match tương thích, xác minh lại kind, ID, generation, digest, trạng thái folder/live và trạng thái site ngay trước swap trong gate ghi. Thiếu/thay đổi trả 412, không tải ZIP nếu phát hiện từ đầu, không resurrect. Giữ semaphore và thứ tự lease/gate hiện hữu, không khóa lại gate trong helper hoặc giữ qua tải mạng. Rollback chỉ dùng snapshot khớp, giữ chặn drift. Không thay đổi xác minh chữ ký, checksum, giới hạn ZIP hay audit.

## Detailed Implementation Plan

### Slice S01 — Quy tắc gói đã cài

- **Dependencies:** Baseline và bộ fixture signed hiện có. Không phụ thuộc PR #815.
- **File Ownership:** E/updates/{mod,inventory,status,dto,apply,apply_stage,rollback,scheduler}.rs, E/storage/{updates,package_installations/lifecycle}.rs, R/routes/updates/{actions,scheduler_tests}.rs, A/api/updates.ts. Tạo inventory.rs, chia module theo trách nhiệm nếu gần 600 dòng. Sửa test T/ops/official_updates/ đang giả định có thể cài bằng apply.
- **Acceptance Criteria:** Cùng dữ liệu ở status, summary, policy, manual và auto. Không có đường nào tái cài package đã gỡ. Cài mới riêng vẫn hoạt động. Kiểm chứng lỗi metadata, drift và permission.
- **Rollback:** Revert cùng client Updates nếu cần, không bật lại đường cài từ feed trên phiên bản mới. Không xóa lịch sử rollback.

### Slice S02 — Cấu hình cache và diagnostics

- **Dependencies:** S01 là checkpoint, runtime độc lập. Đồng bộ định nghĩa trusted origin với nhánh #815 nếu đã merge.
- **File Ownership:** E/{page_cache,state,storage/settings/mod,storage/settings/performance}.rs, R/{app,cli_main,routes/settings,routes/public_content/page_cache,routes/operations/diagnostics}.rs và A/api/{operations,performance}.ts. Thêm module performance dưới storage/settings và API Admin. Đăng ký writer trong M8, cập nhật contract cache và test khởi tạo AppState.
- **Acceptance Criteria:** Đúng thứ tự cấu hình, TTL, byte, mode, Clear, guard, CAS và race. Diagnostics và Performance trả cùng trạng thái không rò rỉ dữ liệu.
- **Rollback:** Tắt trong Admin, gỡ env và restart nếu về binary V1. Bản cũ bỏ qua option riêng, ghi nhận cấu hình trước khi rollback.

### Slice S03 — Điều hướng, Performance và Overview

- **Dependencies:** S02.
- **File Ownership:** A/{App.tsx,shell/router.ts,shell/AdminShell.tsx,shell/AdminShellMenu.tsx,shell/AdminSettingsOutlet.tsx,shell/useAdminDirtyNavigation.ts,features/operations/AdminToolsOutlet.tsx}, A/features/system/{SystemStatus,PerformanceSettings,PageCacheStatus,SystemOutlet}.tsx. Tách PageCacheStatus đang nằm trong SystemStatus, giữ data-testid hữu ích. Sửa liên kết và test router.
- **Acceptance Criteria:** Cả ba route hoạt động, đúng quyền và lịch sử. Toggle, save, discard, clear, Refresh, copy đã lọc và lỗi cục bộ theo hợp đồng. Chỉ một chỗ chỉnh cache.
- **Rollback:** Khôi phục route cũ kèm alias ngược một chiều, trả action Clear về chỗ cũ, giữ server mới.

### Slice S04 — Updates, cảnh báo và kiểm chứng

- **Dependencies:** S01–S03.
- **File Ownership:** A/features/updates/{UpdatesCenterPage,PackageUpdatesList,CoreUpdateNoticeCard,UpdatePolicyCard,UpdateConfirmModals,UpdatesNoticeBanners}.tsx, A/features/{dashboard/DashboardActivityCard,themes/InstalledThemesTab}.tsx, shell và nơi thay đổi package, admin/scripts, scripts/e2e/admin, scripts/full_page_cache_benchmark.py, l10n/{vi.po,opendash.pot}. Cập nhật docs hướng dẫn, SITEMAP và tạo docs/verification/admin-system-performance.md khi có bằng chứng.
- **Acceptance Criteria:** Không hiện gói chưa cài ở bất kỳ tab hay thông báo. Đạt toàn bộ ma trận bên dưới, không dùng dữ liệu giả trong sản phẩm.
- **Rollback:** Revert UI theo cặp với routing, giữ bộ lọc server. Không tự động hạ phiên bản package hoặc khôi phục DB.

### Verification Plan

- Tầng 0 sau mỗi slice trung gian chỉ chạy `python3 cms/scripts/run-tests.py --check` và `npm --prefix cms/admin run typecheck` nếu sửa Admin, commit checkpoint. Cuối feature fetch/merge origin/main một lần, chạy check-tier1-fast.py, npm --prefix cms/admin run build, run-tests.py --changed, git diff --check, E2E, drift trước một Feature PR. Ghi SHA, lệnh, kết quả và phần chưa chạy. Tầng 2 theo lịch release. Nếu router test không chọn đủ, chạy trực tiếp test mới.
- E2E trên site tạm cổng riêng, Chrome 1280 và 390, EN/VI, keyboard, light UI, quyền Admin/Editor, URL cũ/mới, back/forward, mobile sidebar, không tràn. Kiểm tra dữ liệu cũ thiếu trường, API lỗi độc lập, clipboard bị chặn, báo cáo không có dữ liệu nhạy cảm. Dashboard không lặp cảnh báo.
- Kiểm thử cache env 0/1/unset × DB true/false/absent/corrupt, lưu rồi restart/restore, biên và sai kiểu, If-Match thiếu/sai, hai tab, 401, 412, rollback, hủy, lỗi commit, giảm TTL/RAM, clear/tắt khi leader và follower đang chạy. Test clock giả, no-store, cookie, query, form, plugin, theme tùy biến, Commerce, public origin thiếu/lệch, proxy tin cậy, Safe/Dev. Kiểm chứng MISS → HIT thực, counters cũ và cửa sổ mới, không phục vụ HTML trước khi đổi policy. Đối chứng hiệu năng V1 khi đụng hot path.
- Fixture hai site chung feed, mỗi site có tập gói khác nhau. Hai gói chưa cài có cảnh báo bảo mật, hai gói đã cài cần update (một inactive), hai gói current, Core current. Badge 2, chỉ 2 action và 2 current. Thử không giao nhau, trùng ID khác kind, folder-only, removed có folder sót, missing, invalid, builtin, version trống, feed lỗi/hết hạn, inventory lỗi. Không xuất hiện ở DOM, API liên quan, badge, rollback, policy hay scheduler. Core mới cộng đúng 1. Kiểm tra cài/gỡ qua Admin và đổi tab.
- Gỡ trong lúc download rồi thử apply, auto, rollback, policy từ tab cũ. Kiểm tra generation 0, cài lại cùng ID, đổi quyền, schema, local modification, major, signature lỗi, skip Dev, Safe Mode, remote disabled, offline rollback, hủy dialog và double-click. Không ghi ngoài ý muốn, không đổi trạng thái active, không để mất nội dung. Lỗi rò gói, stale HTML, vượt quyền hoặc thao tác cài ngầm chặn phát hành.
