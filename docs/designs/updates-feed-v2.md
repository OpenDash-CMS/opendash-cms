# Official Updates V2 — phát hành theo phiên bản cho OpenDash 0.7.1

- **Document ID:** updates-feed-v2
- **Author:** Aster
- **Date:** 2026-12-23
- **Status:** Approved
- **Approved By:** Owner (Thiên Trần)
- **Approval Evidence:** 2026-12-23 — “Mình duyệt spec Feed V2 cho v0.7.1 nhé. Bạn triển khai trọn gói cả 5 slice, chạy Tier 1, E2E desktop/mobile, kiểm thử nâng cấp và downgrade giữa v0.6.0, v0.7.0 và v0.7.1 rồi mở PR cho mình nhé.”
- **Goldfish Review:** 2 vòng độc lập, đã tiếp nhận và tích hợp các đề xuất. Sau vòng hai, Elephant sửa thêm độ bền khi rename, fixture tin cậy, phạm vi file và kiểm thử retry. Chưa có vòng thẩm định thứ ba.
- **Baseline:** v0.7.0 · 6de6a8b5 · feat/updates-feed-v2
- **Owner direction:** Đã duyệt hướng đơn giản hóa và tương thích ngược. Spec đã duyệt cho triển khai.

## Overview

Admin vẫn xem System → Updates và bấm Check for updates. Nếu sáu tháng không có bản mới, một website trực tuyến vẫn xác minh được danh sách chính thức. Chỉ thay nội dung phát hành mới cần ký V2. Tạm thời duy trì V1 trên đường dẫn cũ để người dùng cũ tìm được bản nâng cấp.

| Trường hợp | Nguồn mặc định | Nếu không xác minh được |
| --- | --- | --- |
| CMS đến 0.7.0 có Update Center | V1 có hạn | Giữ xử lý cũ. Có thể cập nhật binary thủ công. |
| CMS từ 0.7.1 không cấu hình riêng | V2 không hết hạn | Báo lỗi, ngừng áp dụng gói, không âm thầm đổi nguồn. |
| Đã cấu hình mirror riêng | V1 đến khi chọn V2 rõ ràng | Giữ cấu hình, cho thử lại. |
| Hạ binary về 0.7.0 | V1 | Bỏ override URL V2 trước khi chạy cũ. Giữ mốc hai kênh. |

## The Problem

Tại baseline, core/src/updates/mod.rs giới hạn 30 ngày. engine/src/updates/crypto.rs kiểm thời hạn cả lúc ký và đọc. service.rs:174–345 kiểm thêm hạn khi cache hit và 304. Một lỗi vận hành ký lại có thể làm bản tin đúng bị từ chối. scheduler.rs:14–42 chờ 60 giây, chạy mỗi 6 giờ nếu policy cho phép, cache 12 giờ và cooldown 15 giây. Chu kỳ này độc lập với hạn chữ ký. Hub đang tạo ngày từ published_at và link từ source_repo_url, có thể khác lịch sử đã ký.

## Goals

1. Không có phát hành mới thì không cần thay byte, ký, đổi sequence hoặc chạy tác vụ gia hạn V2. Không tăng tần suất kiểm tra tự động.
2. Giữ chữ ký, nguồn tin cậy, kiểm tra gói và chống quay lui theo từng kênh. Mỗi kênh có bộ đếm riêng.
3. Người dùng phân biệt được không có bản mới với không xác minh được. Chỉ hiển thị theme/plugin đã cài.
4. Chạy song song hai đời CMS mà không buộc khách cũ thay URL, reset DB hoặc hạ mức kiểm tra V1.

## Non-Goals

Không đổi cơ chế cập nhật Core thủ công, quyền auto-update từng gói, overlay dev, recovery, ABI, định dạng ZIP hoặc vòng đời Cloud Library. Không đưa khóa lên server, không thêm dịch vụ nền trên website. Không sửa binary cũ. Không phát hành, tắt LaunchAgent hay đổi feed thật trong bước thiết kế hoặc test.

## Critical User Journeys (CUJs)

- Website 0.7.0 đang dùng V1 nhận thông báo 0.7.1. Sau thay binary, site dùng V2 mặc định. Cài đặt, digest đã cài và chính sách theo từng gói được giữ. Khi chạy lại 0.7.0, site đọc V1 với mốc cũ.
- Website 0.7.1 nhận 200 hợp lệ, sau đó 304 có cache đủ điều kiện. Trang báo đã kiểm tra thành công dù ngày phát hành xa. Khi có bản mới, hiện đúng bản cài và bản mới. Không đưa gói chưa cài vào badge, danh sách hay cập nhật tự động.
- Mạng lỗi, chữ ký sai hoặc nguồn bị lùi. Hiện thời điểm thành công cuối và lỗi, cho thử lại. Không áp dụng gói từ trạng thái lỗi. Mất mạng không làm hỏng trang công khai.
- Người phát hành tạo hai bản tin từ cùng dữ liệu. Chỉ V1 cần ký định kỳ. Khi V1 ngừng hỗ trợ theo quyết định riêng, V2 không phụ thuộc file hoặc tác vụ nào của V1.

## Technical Plan (Architecture)

### A. Giao thức và chọn nguồn

    Bản phát hành đã duyệt + ZIP đã kiểm chứng
        ├── ký V2 ngoại tuyến → Hub /updates/v2/ → CMS mới
        └── ký V1 ngoại tuyến → Hub /updates/v1/ → CMS cũ và nguồn tùy chỉnh V1
    CMS → xác thực → lưu mốc tin cậy → cache → tóm tắt, danh sách, kiểm tra lại trước khi áp dụng

Giữ nguyên mọi hằng và hàm V1 cho Hub, CLI, test và khách cũ. Thêm FeedVersion và cấu hình nguồn bất biến khi khởi động. Không đặt OPENDASH_UPDATES_URL thì dùng https://opendashcms.com/updates/v2/ mặc định từ 0.7.1. Có URL tường minh thì mặc định V1, kể cả mirror khác tên đường dẫn. Thêm OPENDASH_UPDATES_PROTOCOL=v1|v2 để chỉ định, nếu thiếu URL chọn base chính thức tương ứng. Giá trị sai hoặc URL chính thức trái protocol gây lỗi cấu hình, không đoán qua JSON. Giữ from_parts cho V1, thêm constructor có protocol. Không log URL, query, userinfo hoặc token khi lỗi, chỉ log mã và protocol. Không fallback mạng sang V1 kể cả 404, lỗi chữ ký, timeout hoặc thiếu cache. V1 là lựa chọn vận hành tường minh khi khôi phục.

V2 dùng GET index.json và index.json.sig bên dưới base V2. JSON UTF-8 schema_version 2, sequence nguyên dương u64, generated_at UTC RFC3339, core và packages cùng trường, giới hạn, ngữ nghĩa V1. Không có expires_at, kể cả null. Từ chối trường thừa và trùng ở envelope. Từ chối thời điểm tương lai quá 300 giây, không giới hạn tuổi. Chữ ký rời schema_version 2, algorithm ed25519, key_id thuộc danh sách tin cậy chưa bị thu hồi, signature_base64 đúng 64 byte sau giải mã. Ký đúng chuỗi ASCII opendash-updates-v2 nối một byte NUL rồi byte gốc index.json, không serialize lại. Chọn domain bằng protocol đã cấu hình. Không tái sử dụng chữ ký V1. Adapter chuyển kết quả đã xác minh thành VerifiedFeed chung (protocol, sequence, generated_at, core, packages, hạn chỉ cho V1, key_id, SHA-256 byte gốc). Không điền ngày giả.

Giữ giới hạn 2 MiB/4 KiB, 500 gói, 32 digest lịch sử, kiểm semver, kind/id duy nhất, HTTPS, DNS pinning, chống redirect, timeout, kích thước và hash. download_url V2 chỉ nhận chuỗi tương đối ASCII chính xác packages/{themes|plugins}/{id}-{version}.zip sinh từ kiểu, id và version đã kiểm tra. Không slash đầu, escape, query, fragment, backslash hoặc URL tuyệt đối. Client, Hub và readiness resolve cùng chuỗi qua resolve_safe_update_url theo origin và prefix của base đã chọn. Mirror chỉ sao chép byte, không ký lại. Giữ giới hạn 64/5 MiB và kiểm content_digest trước khi commit. Ngoại lệ loopback và khóa thử theo đúng guard hiện hữu. Tách validators chung khỏi phần thời hạn V1.

### B. Trạng thái tin cậy và bộ nhớ đệm

Giữ _updates_policy và _updates_state gồm installed_official_digests, last_auto_run_at và mốc V1. Dùng option riêng _updates_feed_v2 trong site_global_option_values theo storage/updates.rs, không migration SQL. Bản ghi có schema_version, sequence, raw_sha256, key_id, last_attempt_at, last_success_at, last_error và failure_since. Mốc (sequence, raw_sha256, key_id) cùng có hoặc cùng vắng. Có thể lưu lỗi trước lần thành công đầu mà không tạo mốc giả. Một mốc V2 cho mỗi site kể cả đổi mirror chính thức. Trống lần đầu khác dữ liệu hỏng. Lỗi đọc, định dạng sai hoặc ghi thất bại phải chặn áp dụng. Backup/restore phải giữ bản ghi khi có, khôi phục backup cũ làm mất mốc mới hơn là giới hạn cần ghi rõ.

Khách 0.7.1 chọn V1 vẫn cập nhật _updates_state theo hợp đồng cũ. Bổ sung option _updates_v1_health chỉ chứa last_success_at, failure_since và bản sao last_checked_at/last_error, cập nhật cùng transaction với kết quả V1. Nếu thiếu hoặc lệch bản sao sau downgrade, bỏ lịch sử không chắc chắn, hiển thị chưa rõ. Lỗi đầu ghi thời điểm hiện tại, lỗi tiếp không đặt lại. Không dùng lần thử lỗi làm lần thành công. V1 và V2 không dùng chung lỗi hay sequence. Chỉ policy, digest cài và last_auto_run_at là chung.

Trong lease SiteCoordinator và BEGIN IMMEDIATE đọc lại mốc V2. Chấp nhận số lớn hơn, số bằng chỉ khi hash byte trùng. Lùi số hoặc cùng số khác byte là lỗi, không thay mốc. Commit trước khi công bố cache cho caller. Không bỏ qua lỗi ghi như service.rs:328. Ghi lỗi chỉ đổi thông tin lần thử, không xóa lần thành công. Cache gắn protocol, base URL, hash, sequence và key. Giữ single-flight, TTL và cooldown. 304 chỉ gia hạn lần kiểm tra với cache cùng nguồn đã xác minh, ETag đã gửi, khóa còn hợp lệ, mốc và hash khớp. Thiếu điều kiện thì thử một GET vô điều kiện trong ngân sách cũ, lỗi tiếp thì chặn. V1 vẫn xét expires_at. Không ghi DB cho hit RAM, badge không truy cập mạng.

Ngay khi refresh thất bại hoặc persist lỗi, đánh dấu snapshot bị chặn trong RAM và tăng revision trước khi nhả single-flight. Mọi đường đọc gồm hot hit, cooldown, summary, apply đều kiểm tra cờ và mốc DB, không trả fresh hoặc cấp quyền apply. Cooldown trả lỗi có thể thử lại. Chỉ một lượt xác minh thành công kèm commit mới xóa cờ, yêu cầu 200 khi đã mất niềm tin vào cache. Không có cache RAM sau restart. Lỗi DB không thể ghi chỉ hiện trong phiên đó, không dựng lịch sử giả. Dữ liệu hỏng phải báo lỗi rõ và yêu cầu sửa hoặc khôi phục, không tự ghi đè bằng default.

Mọi nhánh service/status/apply/scheduler phải đọc mốc và lỗi đúng protocol. Gói thủ công và tự động kiểm tra lại snapshot trước khi commit, chặn khi có lỗi, hết TTL, thay generation, thay hash, đổi policy hay mất quyền. Không giữ transaction hoặc lease qua tải mạng. Giữ các kiểm tra ghi đè chỉnh sửa cục bộ, tương thích, confirmation và rollback gói hiện có.

Điểm quyết định apply nằm sau staging rollback. Truyền điều kiện gồm protocol, sequence, hash, key, hạn TTL đơn điệu, revision, policy đã duyệt, package và install_generation qua PublishPackageOptions của luồng update. rollback.rs truyền None, builtin_sync.rs giữ ..Default::default() với guard mặc định None. Chỉ luồng apply update nhận Some. Thứ tự khóa là admission hiện có → package gate ghi → khóa ngắn bảo vệ revision → BEGIN IMMEDIATE. Refresh không lấy gate gói, lấy cùng khóa revision trước khi ghi DB và thay cache. Không await ngược thứ tự. Trong storage/package_installations/official_updates.rs, tách phần register dùng connection để tránh transaction lồng. Kiểm tra lại guard, lỗi, policy và generation trên cùng connection trước journal.publish(), giữ khóa qua ghi metadata, digest và commit. Lỗi phải rollback journal và DB, dọn staging, không tăng generation. Giữ recovery khi crash. Điểm sửa là register_with_options và publish_checked_with_gate dòng 15–107.

### C. Trải nghiệm Admin

Mở rộng DTO state theo kiểu cộng thêm feed_protocol, last_success_at, failure_since và trạng thái lỗi. Dùng cùng nguồn dữ liệu cho summary và trang đầy đủ. Khi kiểm tra thành công và không có cập nhật mới hiện Up to date. Khi chưa kiểm tra, lỗi, disabled hoặc safe mode, hiển thị trạng thái riêng, không báo đã mới nhất. Lỗi hiện ngay, sau 48 giờ liên tục từ lần lỗi đầu hiển thị cảnh báo kéo dài có thời gian và nút thử lại nếu cho phép. Xác minh thành công xóa lỗi. Không suy luận mất kết nối từ tuổi generated_at. Giữ danh sách đã cài, nhãn Managed by Core, không lộ chi tiết nhạy cảm. Dùng API client, Style A, bản dịch EN/VI, bàn phím và mobile. Không thêm setting cho người dùng phổ thông.

### D. Hub và quy trình phát hành

Thêm đường đọc /updates/v2/{*rel_path} cùng allowlist và guard như public_feed.rs, root updates/v2 tách biệt. Chỉ phục vụ qua CURRENT hợp lệ. Stage releases/seq-N độc lập, chứa cả ZIP nên xóa V1 không ảnh hưởng V2. ETag theo SHA-256 byte thật, revalidate metadata. Lệch cặp index/chữ ký khi chuyển generation được thử lại có giới hạn, không dùng bản chưa xác minh.

#### D1. Một ứng viên để ký

Hub là nơi duy nhất sinh byte V2. Công cụ release chuẩn bị manifest phê duyệt, gọi Hub và kiểm tra kết quả, lưu nguyên byte UTF-8 trả về để ký. POST /api/admin/hub/updates/v2/prepare nhận expected_sequence và expected_sha256 của V2 hiện hành (0 và null khi chưa khởi tạo), bootstrap_v1_sha256 khi khởi tạo, và delta. Delta gồm core tùy chọn dạng đầy đủ, packages là mảng bản ghi thay thế đầy đủ theo (kind, package_id), rỗng nếu không đổi gói. Không hỗ trợ xóa. Không chấp nhận trường thừa hoặc trùng. Dùng wire schema của A. Manifest duyệt gồm snapshot nghiệp vụ đích với core và danh sách packages đầy đủ, sắp ổn định theo kind/id. So sánh manifest với ứng viên độc lập trước khi ký. Không đưa khóa ký vào server, CI hoặc manifest.

Bootstrap chỉ khi cả DB, CURRENT, PREV và thư mục generation V2 đều trống. Xác minh V1 hiện hành còn hạn, đúng SHA đã duyệt. Copy toàn bộ dữ liệu, thay download_url bằng đường dẫn tương đối, bắt đầu V2 ở 1. Lần sau dùng V2 đã xác minh làm nền. Bảo toàn lịch sử gồm released_at, link ghi chú, min CMS, advisory và known_version_digests. Cấm lùi version, thay ZIP, kích thước hay digest cùng version, mất digest cũ, vượt 32 digest hoặc thiếu gói. Bản mới thêm digest bản cũ và bản mới. Cho phép sửa thông tin mô tả, URL ghi chú hoặc advisory khi có delta riêng được duyệt và giữ version, ngày phát hành lẫn dữ liệu cài đặt. Không đổi release bằng thay ngày hay đổi thứ tự.

Đối chiếu dữ liệu kỹ thuật đích với CPT đã publish và ZIP vault (kind/id, version, min CMS, hash, kích thước, content digest, lịch sử, advisory). Dừng khi thiếu hoặc khác, không suy ra xóa từ skipped_packages. Không tự thêm CPT ngoài manifest. URL repo và ngày đăng CPT không đè dữ liệu lịch sử. Nếu nội dung đích trùng nền trả 200 unchanged, không tăng sequence hoặc ký. Nếu khác, Hub gán sequence kế tiếp theo checked_add, generated_at UTC giây và serialize một lần. Trả raw_index_json, raw_sha256, sequence, diff, skipped_packages. CLI updates sign-index --protocol v2 ký đúng file byte gốc đã kiểm, mặc định vẫn v1.

POST cùng prefix /publish nhận bộ expected và delta như prepare kèm raw_index_json và signature. Xác minh chữ ký, hash, ngày, số và nội dung nghiệp vụ dựng lại từ nền và delta dưới hub lock. Không tạo lại timestamp. Kiểm tra lại CPT và ZIP trước commit. Không nhận raw tùy ý dù chữ ký đúng. Sai base hoặc cạnh tranh trả 409, lỗi xác thực dữ liệu 422. GET /status chỉ Admin trả sequence, digest, generated_at, số gói, trạng thái đối soát. Dùng hub mode, admin, CSRF cho POST, giới hạn body prepare 4 MiB và publish 20 MiB tính cả JSON escape, vẫn chặn index đã giải mã trên 2 MiB và signature trên 4 KiB, safe mode, admission rồi hub lock, không giữ lease qua mạng. Giữ API V1. Không để auto_sign.rs, sync GitHub hay rollback V1 chạm V2.

#### D2. Mất điện, audit và GC

Option riêng _hub_updates_v2 chứa committed (sequence/hash), pending (mốc mới, mốc cũ, actor, thời điểm và generation đích) và trạng thái audit. Mọi ghi qua storage. Dưới lock, xác minh rồi lần lượt thực hiện các bước sau.

1. Stage trên cùng filesystem, ghi và sync từng file rồi từng thư mục từ lá lên, kể cả thư mục cha chứa stage và cha của releases nếu mới tạo. Kiểm tra lại hash. Ghi cả đường dẫn stage tương đối đã kiểm tra vào pending và commit bền vững trước rename.
2. Rename stage thành releases/seq-N không ghi đè. Phải sync thư mục cha nguồn và đích (releases) trước khi đổi bất cứ pointer nào, nếu trùng cha thì sync một lần. Không nhận EXDEV hoặc fallback copy không nguyên tử.
3. Ghi PREV từ mốc cũ khi có, sau đó CURRENT. Với từng pointer dùng file tạm cùng thư mục, sync file, thay nguyên tử rồi sync thư mục cha trước bước kế. Không coi lỗi sync là thành công. Trên nền tảng thiếu bảo đảm bền vững tương đương, chặn publish V2 ngay từ preflight và vẫn hỗ trợ đọc.
4. Cuối cùng một transaction nâng committed, ghi audit đúng một lần và xóa pending. Chỉ trả thành công khi hoàn tất. Không bỏ qua lỗi DB hoặc audit. Generation đã dành số chỉ được tiếp tục với cùng SHA. Retry cùng sequence và hash của bản đã commit xác minh chữ ký và trả lại kết quả trước khi kiểm tra expected cũ, không ghi lặp. Khác hash luôn 409.

Đối soát lúc startup trước phục vụ V2, trước prepare/publish, GC và backup. Nếu pending có stage hoặc final đúng hash, chữ ký và ZIP, hoàn tất các bước còn thiếu theo mốc lưu, kể cả CURRENT đã mới. Trước pending chỉ dọn stage mồ côi, không ảnh hưởng CURRENT. Nếu không đủ file, con trỏ lạ, lệch DB, chữ ký sai hoặc audit chưa thể commit, khóa ghi và GC, báo degraded và 503 cho V2 khi không xác định được bản an toàn. Khôi phục đúng bundle đã ký theo hash trước khi tiếp tục. Không tự lùi PREV. Khôi phục nghiệp vụ bằng sequence cao hơn và version gói mới khi nội dung đổi.

GC giữ hợp tham chiếu vault của CPT và CURRENT/PREV cả hai đời dưới cùng lock. Phân biệt chưa khởi tạo, PREV vắng hợp lệ ở lần đầu, V1 dạng phẳng và trạng thái hỏng. Không xóa gì nếu không đọc hoặc kiểm chứng đủ tham chiếu, kể cả V1 hết hạn. Backup nhận root updates/v2, allowlist pointer và generation như V1, loại staging. Restore kiểm hash, symlink, chữ ký và mốc trước mở phục vụ. Không dùng bản backup Hub V2 cho binary Hub cũ, giữ bản sao riêng DB và file Hub trước triển khai.

### E. Chuyển tiếp và rủi ro

Triển khai Hub hỗ trợ hai protocol trước. Chạy thử V2 với release stable hiện hành trên staging, kiểm tra route qua CDN và CLI. Bật V2 thực với stable hiện hành trước khi bất kỳ binary mới nào được phân phối. Khi 0.7.1 stable đã tải được, cập nhật V2 trước, đọc lại từ hostname thật rồi mới công bố V1 thông báo nâng cấp. Nếu nửa sau lỗi giữ V2 và retry V1 theo đúng manifest. Không hạ sequence. Duy trì quy trình gia hạn V1 trên Mac, theo dõi riêng. Tránh chạy publisher V1 đồng thời với gia hạn. Đọc lại mốc V1 trước khi ký, nếu có thay đổi thì chuẩn bị lại V1 từ manifest đã chốt, không ký lại V2. Đánh giá sau 90 ngày kể từ 0.7.1, chỉ dừng khi Owner duyệt, có thông báo trước và hướng dẫn cập nhật thủ công. Không mặc định tắt theo lịch.

V2 chấp nhận rủi ro nhận lặp vô hạn một bản cũ hợp lệ, nhất là cài mới, restore hoặc chưa từng thấy sequence cao hơn. Kiểm tra định kỳ và 304 không chứng minh đây là bản mới nhất. Monitor độc lập đối chiếu GitHub stable và gói đã duyệt, cảnh báo sai lệch. Giới hạn này áp dụng cả gói tự động đã opt-in. Chỉ Owner chấp nhận rủi ro còn lại khi duyệt spec.

## Alternatives Considered

- Bỏ expires_at ngay trong V1 làm client cũ từ chối feed. Tách endpoint duy trì được hai hợp đồng.
- Kéo dài hạn hoặc ký lại mãi vẫn cần khóa thường trực khi không phát hành.
- Tự hạ về V1 khi lỗi làm kết quả phụ thuộc trạng thái mạng và che sai cấu hình. Giữ công tắc khôi phục tường minh.

## Quyết định đã duyệt

Duyệt spec đồng nghĩa chấp nhận giới hạn chống phát lại nêu tại E, chọn ngưỡng cảnh báo 48 giờ và mốc đánh giá V1 sau 90 ngày. Việc triển khai production, ký chính thức và dừng V1 là các quyết định riêng.

## Non-Functional Requirements

Không thêm dependency, migration, worker, telemetry hoặc dịch vụ bắt buộc. Giữ Rust single binary, core thuần, SQL trong storage, giới hạn 600 LOC và ngân sách tải cũ. Không ghi secret vào log. Không dùng khóa hoặc dữ liệu production trong kiểm thử. Ghi rõ điều kiện khôi phục và người vận hành trong runbook.

## Detailed Implementation Plan

Không xóa file. Các file hiện hữu dưới đây là Modify, tên đánh dấu Create là file mới. Đường dẫn Rust dưới cms/crates/opendash-{core,engine,server}/src theo tiền tố. Riêng server/tests/ trỏ tới cms/crates/opendash-server/tests/ ở ngoài src. Một nhánh, một PR. Thay đổi interface phải cập nhật caller để mỗi checkpoint biên dịch được.

### Slice S01: Hợp đồng V2 và chữ ký

- **Dependencies:** Baseline v0.7.0, không migration.
- **File Ownership:** core/updates/{mod,validation}.rs, engine/updates/{mod,crypto}.rs, server/cli_updates.rs, Create core/updates/v2.rs, engine/updates/crypto_v2.rs và server/tests/fixtures/updates-v2.json.
- **Acceptance Criteria:** Ký/đọc hai schema riêng, fixture byte ổn định, V1 30 ngày không đổi. V2 quá 180 ngày vẫn hợp lệ, sai domain hoặc có hạn bị từ chối. Dùng chung validator gói.
- **Rollback:** Bỏ module mới và cờ CLI trước khi mở nguồn V2.

### Slice S02: Kiểm tra, lưu mốc và áp dụng

- **Dependencies:** S01.
- **File Ownership:** engine/updates/{service,transport,apply,apply_stage,rollback,scheduler,status,inventory}.rs, engine/storage/updates.rs, engine/storage/package_installations/{mod,official_updates}.rs, server/routes/updates/actions.rs, Create engine/storage/updates/feed_health.rs, docs/contracts/M8_WRITER_INVENTORY.md.
- **Acceptance Criteria:** Cả ba đường nền, thủ công, apply dùng cùng protocol. Thử restart, concurrency, mirror, rollback binary và ghi DB lỗi. Chưa đổi default đến S05.
- **Rollback:** Chọn V1 tường minh, giữ option V2, kiểm tra V1 còn hoạt động.

### Slice S03: Hub Publisher và phân phối

- **Dependencies:** S01–02.
- **File Ownership:** core/hub/{mod,backup_rules}.rs, engine/hub/{mod,updates_feed,vault}.rs, engine/storage/hub/mod.rs, engine/backup_worker/service/hub_collection.rs, engine/restore.rs, server/routes/{hub/mod,updates/mod,updates/public_feed}.rs và M8_WRITER_INVENTORY.md. Create engine/hub/{publish_v2,reconcile_v2}.rs, engine/storage/hub/updates_v2.rs, server/routes/hub/updates_v2.rs.
- **Acceptance Criteria:** Hai root độc lập. Chỉ publish có chữ ký và ZIP đúng. Kiểm tra quyền, cạnh tranh, lỗi stage và khôi phục sau mất điện. Không đổi public V1 hay chạy renewal V2.
- **Rollback:** Chặn ghi V2, giữ đọc generation hợp lệ và toàn bộ V1.

### Slice S04: Trạng thái người dùng

- **Dependencies:** S02–03.
- **File Ownership:** engine/updates/{dto,status}.rs, server/routes/updates/actions.rs, cms/admin/src/api/updates.ts, cms/admin/src/features/updates/{UpdatesCenterPage,UpdatesNoticeBanners,CoreUpdateNoticeCard,PackageUpdatesList}.tsx, cms/admin/src/features/system/SystemStatus.tsx và cms/l10n/{opendash.pot,vi.po} qua pipeline i18n.
- **Acceptance Criteria:** Summary không tự fetch nguồn ngoài. Trạng thái lỗi/khôi phục nhất quán, cảnh báo đúng biên 48 giờ, danh sách đúng theo gói cài. Admin xử lý phản hồi thiếu trường mới từ V1.
- **Rollback:** Ẩn phần mở rộng, giữ trạng thái lỗi và khóa apply.

### Slice S05: Release, chuyển mặc định và nghiệm thu

- **Dependencies:** S01–04.
- **File Ownership:** engine/updates/service.rs, cms/scripts/{updates_readiness,build-updates-feed,smoke_updates_candidate,test_updates_readiness}.py, .github/workflows/updates-readiness.yml, server/tests/ops.rs, cms/scripts/e2e/admin/official_update_center_e2e.py, docs/operations/updates-feed-publishing.md. Create server/tests/ops/updates_v2.rs, cms/scripts/updates_v2.py, docs/verification/updates-feed-v2/README.md.
- **Acceptance Criteria:** Default V2 trong candidate 0.7.1. Dry-run đủ hai kênh không ghi production, kiểm tra no-op và tình huống chỉ một kênh thành công. Có runbook và bằng chứng trước cổng phát hành riêng.
- **Rollback:** Dừng rollout, giữ endpoint đọc cả hai và V1 renewal. Phục hồi dịch vụ bằng bản đã ký sequence cao hơn. Không đưa binary mới ra trước khi kiểm chứng V2.

#### Monitor và nguồn duyệt

Create docs/operations/updates/approved-v2.json chứa manifest nghiệp vụ công khai được review theo từng release và checksum file ZIP, không tự tạo từ kết quả monitor. Đối chiếu CMS stable qua GitHub Releases và từng gói theo manifest, tải lại hai nguồn độc lập, resolve URL, kiểm chữ ký và ZIP bằng checker. Chuẩn hóa khác biệt URL V1 tuyệt đối và V2 tương đối, không so sequence chéo. Health exit 0 khi cả hai đạt, 2 chỉ cảnh báo V1 còn tối đa 72 giờ, 1 nếu bất kỳ lỗi kể cả lệch một kênh, lỗi ưu tiên hơn cảnh báo. Trước khi bootstrap giữ monitor V1 và chạy V2 trên staging, kích hoạt bắt buộc cả hai ngay khi V2 public. Workflow chạy PR offline, scheduled và manual chỉ đọc public. Health CLI chính thức chỉ nhận public key đã đóng gói. Chỉ inject public key thử vào hàm kiểm tra trong unit test. Phân biệt CLI ký file bằng khóa chỉ định với trình xác minh chữ ký.

Integration và smoke dùng đúng binary release trong site tạm. Dùng updates keygen sinh cặp khóa tạm ngoài site và updates sign-index với protocol tương ứng. V1 giữ cách dựng fixture hiện có. Cho V2 dùng HTTP fixture độc lập trên 127.0.0.1 phục vụ byte đã ký, thêm integration Hub kiểm tra generation thật qua API. Đặt OPENDASH_UPDATES_URL tại loopback và OPENDASH_UPDATES_PROTOCOL tường minh theo --protocol cho cả hai tiến trình clean và populated, chỉ tiến trình con có OPENDASH_UPDATES_ALLOW_LOOPBACK=1 và OPENDASH_UPDATES_TEST_PUBKEY_HEX tương ứng mới chấp nhận khóa thử. Không thêm trust anchor production. Thử âm trên release bằng cách bỏ biến public key trong khi vẫn cho phép loopback, yêu cầu invalid signature, không lưu mốc hay apply. Bỏ cờ loopback phải chặn HTTP. Test hàm verify với HTTPS ngoài loopback và cả hai biến vẫn không tin khóa thử. Kiểm tra tương tự cho Hub V2. Dọn thư mục và biến sau test.

### Verification Plan

- Tầng 0 sau S01–04 chỉ chạy python3 cms/scripts/run-tests.py --check và npm --prefix cms/admin run typecheck nếu có Admin. Sync origin/main một lần trước đợt cuối.
- Tầng 1 chạy check-tier1-fast.py, Admin build, run-tests.py --changed, python3 cms/scripts/build-updates-feed.py --self-test, python3 cms/scripts/test_updates_readiness.py, cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test ops updates_v2, python3 cms/scripts/e2e/admin/official_update_center_e2e.py, git diff --check, EGM drift. Tầng 2 trước phát hành chạy python3 cms/scripts/run-tests.py --group all --release. Ghi SHA, lệnh, kết quả và NOT RUN riêng.
- Unit với đồng hồ giả, TTL 12 giờ, cooldown 15 giây, 304 nóng/lạnh, key bị thu hồi, giới hạn kích thước, clock skew 300/301, V1 hạn đúng 30 ngày và quá một giây, V2 ngày 181. Lỗi endpoint, chữ ký, package và CSRF phải không commit.
- Integration trên site tạm tách biệt, khóa thử loopback và clock giả. Ma trận 0.6.0/0.7.0 với V1, 0.7.1 với cả hai, 0.7.0 → 0.7.1 → 0.7.0 cùng DB. V1 sequence lớn hơn V2 và ngược lại, restart, restore, nguồn trống, 304 sai, apply đổi snapshot giữa tải. Không ghi đè dữ liệu người dùng.
- Dùng python3 cms/scripts/smoke_updates_candidate.py --binary <binary> --candidate <dir> --protocol v2 và v1. Test default không env bằng unit constructor không nối Internet, URL tùy chỉnh mặc định V1, cấu hình sai, mirror hai origin cùng byte, thiếu ETag và log đã che. Trong từng protocol kiểm tra N−1, N cùng hash, N khác hash (V2 từ chối, V1 giữ luật cũ), N+1 và trạng thái sau restart. Cache nóng gặp refresh lỗi cộng DB lỗi trong cooldown không báo fresh. Kiểm tra V1 trước/sau downgrade và lần lỗi đầu chưa có mốc, biên 48 giờ.
- Chèn lỗi sau staging rollback trước journal.publish, thay policy hoặc mốc, kiểm filesystem và DB nguyên vẹn. Hub thử hai prepare cạnh tranh, ngắt trước/sau từng bước D2, audit lỗi, GC có ZIP chỉ trong PREV V2, con trỏ và index hỏng, backup/restore. Advisory thay đổi có duyệt ký một lần, renewal V1 và retry idempotent không ký V2. Thử lệch từng kênh và exit code monitor.
- Mô phỏng mất điện ngay trước/sau sync cha stage, pending, rename, từng sync cha nguồn/đích, từng lần thay PREV/CURRENT, và transaction audit. Kiểm tra không có CURRENT trỏ thư mục thiếu, không tái dùng sequence đã dành, không phục vụ bản chưa xác minh. Khi mất phản hồi sau commit, gửi lại chính request với expected cũ phải thành công, chỉ một audit và sequence giữ nguyên. Cùng sequence khác hash trả 409.
- E2E desktop 1440×900 và mobile 390×844 EN/VI. Fresh, lỗi 48 giờ, retry thành công, disabled, safe mode, gói chưa cài, Core quản lý và thông báo plugin/theme. Test publisher, CLI, GC, monitor với fixture có 14 gói và Starter 1.2.1 → 3.0.0.
- Bằng chứng trước release gồm hash hai index, diff nội dung, checksum từng ZIP, cập nhật nhìn từ client cũ/mới, zero re-sign V2 sau mô phỏng sáu tháng, và thử khôi phục độc lập. Không đưa khóa vào evidence.

*Drafted with EGM*
