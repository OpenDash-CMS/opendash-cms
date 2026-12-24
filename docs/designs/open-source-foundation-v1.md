# Open Source Foundation V1 — từ mã nguồn công khai đến bản cài có thể phân phối lại

- **Document ID:** open-source-foundation-v1
- **Author:** OpenDash CMS
- **Date:** 2026-12-23
- **Status:** Verified ([Inventory](../verification/open-source-foundation-v1/README.md))
- **Approved By:** Owner (Thiên Trần)
- **Approval Evidence:** 2026-12-23 — “Mình duyệt spec Open Source Foundation V1 và GPLv3 cho binary kết hợp nhé.”
- **Goldfish Review:** [Hai vòng độc lập, đã tiếp nhận toàn bộ đề xuất](../verification/open-source-foundation-v1/README.md#goldfish).
- **Baseline:** 182e95f5 · feat/open-source-foundation-v1
- **Owner direction:** Ngày 23/12/2026, Owner duyệt phạm vi sáu slice, chọn GPLv2-or-later cho Core và cho phép tích hợp đề xuất của hai vòng Goldfish. Owner đã duyệt triển khai. Chưa duyệt phát hành v0.7.1.

## Overview

Một người chưa có tài khoản OpenDash có thể tìm hiểu sản phẩm, tải và vận hành website, lấy đúng mã nguồn để sửa, phân phối lại theo giấy phép và đóng góp. Dự án phục vụ người dùng cá nhân lẫn doanh nghiệp. Cách cài đặt vẫn dùng một executable Rust và SQLite. Tài liệu giải thích quyền và nghĩa vụ theo từng phần của bản tải.

## The Problem

[Audit và ba bảng kiểm kê](../verification/open-source-foundation-v1/README.md) cho thấy repository chưa có giấy phép gốc, website gán MIT / Apache-2.0 cho cả sản phẩm, dù chỉ SDK khai báo lựa chọn này. Bản tải Intel thiếu giấy phép riêng. Website quảng bá v0.6.0 khi GitHub đã ở v0.7.0. README đưa khách mới vào quy trình nội bộ trước khi họ có thể chạy thử.

## Goals

1. Cấp quyền rõ ràng theo GPL-2.0-or-later cho mã do dự án kiểm soát, giữ quyền của các bên khác. Cho phép dùng thương mại. Nêu nghĩa vụ khi phân phối, tránh hàm ý người dùng cần công khai nội dung website hoặc các thay đổi chỉ dùng nội bộ.
2. Đặt giấy phép, thông báo và cách lấy nguồn tương ứng ngay tại điểm tải hoặc cài. Kiểm chứng trên năm target và hai kiến trúc OCI.
3. Cho người dùng EN/VI đường đi ngang nhau để thử, tự host, học, báo lỗi và góp mã. Chặn thông báo sai giấy phép hoặc sai stable.

## Non-Goals

Không đổi phiên bản, tag, feed, thuật toán ký, ABI, DB, cơ chế update, schema manifest gói hoặc pin dependency. Không đổi quyền truy cập của repo riêng, áp giấy phép Core cho mọi plugin, cấp quyền nhãn hiệu, buộc CLA hay hứa hỗ trợ 24/7. Không tự xử lý quyền của người khác. Panel, Studio, website vận hành và secrets vẫn riêng tư. Các thao tác live không nằm trong phê duyệt soạn spec.

## Critical User Journeys (CUJs)

1. **Given** khách chưa đăng nhập trên điện thoại, **When** mở README hoặc trang tải bằng EN/VI, **Then** họ tìm được demo, stable, checksum, nguồn và giấy phép, tải không cần token rồi tạo admin cục bộ.
2. **Given** người phân phối lại một bản từ lần đầu áp dụng quy trình này trở đi, **When** mở SOURCE.md hoặc trang release cùng tag, **Then** lấy đúng mã nguồn và công cụ build của bản đó, biết phần nào thuộc GPLv2+, phần nào chịu GPLv3 khi kết hợp và phần nào có điều khoản khác.
3. **Given** người lần đầu góp mã, **When** mở hướng dẫn, **Then** có thể báo lỗi, gửi PR hoặc báo lỗ hổng riêng mà không cần tài khoản nội bộ. Họ biết quy tắc quyền đóng góp trước khi gửi.
4. **Given** nguồn bị thiếu, checksum lệch hoặc không chứng minh được quyền, **When** chuẩn bị release, **Then** quy trình dừng trước khi có binary công khai mới, ghi nguyên nhân và giữ stable cũ.
5. **Given** chủ site dùng theme ngoài, **When** đọc điều khoản, **Then** phân biệt được giấy phép CMS, điều khoản dịch vụ website, dữ liệu riêng và quyền đối với từng gói.

## Technical Plan (Architecture)

### A. Ranh giới quyền

Giấy phép gốc và SPDX của sáu crate cùng mã Admin, công cụ, tài liệu tự viết đủ quyền là GPL-2.0-or-later. LICENSE chứa nguyên văn GPLv2, README và NOTICE nêu rõ quyền chọn phiên bản sau. Kèm văn bản GPLv3 cho tổ hợp. Giữ SDK MIT OR Apache-2.0 và cả hai văn bản trong package SDK. Phạm vi ngoại lệ theo đường dẫn và nguồn gốc trong NOTICE, gồm SDK, bản sao bên thứ ba, media, font và nhãn hiệu. Không thay header bên ngoài. Bản cấp phép có hiệu lực từ commit được chấp nhận, không tự gắn cho các tag cũ.

Năm crate chỉ Apache-2.0 cùng ring có Apache-2.0 AND ISC trên cả năm đồ thị. Theo [ASF](https://www.apache.org/licenses/GPL-compatibility.html), không thể cam kết chạy toàn bộ tổ hợp dưới GPLv2 đơn thuần. Chọn quyền dùng phiên bản sau của mã Core và TinyMCE để phân phối tác phẩm kết hợp hiện tại theo **GPLv3**. Giữ lựa chọn GPL-2.0-or-later đối với mã Core gốc. Không tự nâng giấy phép thành phần GPL-2.0-only. Chọn nhánh Apache cho self_cell 1.3.0. Với AND phải đáp ứng hết, với OR lưu nhánh được chọn, WITH lưu ngoại lệ. Tách rõ thành phần độc lập trong image và phần liên kết. Xem [căn cứ và giới hạn](../verification/open-source-foundation-v1/README.md#căn-cứ).

Một bản ghi JSON cho mỗi nguồn, phiên bản và phạm vi với id, version, origin, digest SHA-256, paths, targets, role, declared, selected, evidence, notices, preferred_source, status và reviewer_role. role thuộc first_party, bundled, generated, data, build, test hoặc system. status thuộc pending, cleared hoặc excluded. Mặc định pending. excluded cần lý do và bằng chứng không phát hành thành phần đó hoặc cơ sở ngoại lệ pháp lý đã xem xét. Nguồn và binary có danh sách riêng. Lưu chứng cứ quyền riêng tư ngoài Git, chỉ tham chiếu bằng mã hồ sơ đã lược thông tin. Không dùng tên commit làm xác nhận. Người phụ trách quyền kiểm tra đóng góp, nguồn sao chép, license từng tệp và điều khoản dữ liệu. Owner xác nhận bằng văn bản các quyền có căn cứ và phương án phân phối tổ hợp, chuyển trường hợp chưa rõ cho tư vấn phù hợp. Không ký xác nhận thay chủ thể quyền. Thiếu quyền thì xin phép, thay hoặc bỏ theo thay đổi riêng trước khi phát hành.

**Cổng trước khi cấp quyền.** Trước lần push công khai đầu tiên chứa LICENSE, SPDX, NOTICE hoặc nội dung tuyên bố quyền, người phụ trách quyền lập biên bản theo từng đường dẫn trên Git tree của commit ứng viên local. Owner đối chiếu và duyệt riêng biên bản gồm tree ID, SHA nền, digest policy, danh sách ngoại lệ và bằng chứng quyền. Chỉ cho qua khi không còn pending trong phạm vi công bố. Kể cả tệp bị loại khỏi binary vẫn phải có quyền đưa lên Git. Lưu biên bản ngoài tree. Đổi tree phải kiểm lại trước push và merge, cả khi đưa sang nhánh release. Cổng này độc lập với duyệt spec và duyệt phát hành.

**Tránh tự tham chiếu.** rights.json chỉ chứa quyền đầu vào theo đường dẫn hoặc mẫu và digest cố định cho nguồn bên ngoài. Trong rights.json, digest được phép null chỉ cho first_party và generated đã định danh theo đường dẫn. Báo cáo ngoài Git luôn ghi digest thực. Quyền đối với policy, sổ quyền và tệp sinh do quy tắc first_party bao phủ khi có căn cứ, không tự ghi hash. Báo cáo ngoài Git khóa tree ID, mọi digest đầu vào kể cả hai JSON, nguồn, notices, đầu ra và OCI theo từng bước. Không đưa báo cáo, bản nguồn nén, SOURCE.md sinh cho release hoặc checksum đầu ra vào chính input tạo chúng. Sinh hai lần từ cùng đầu vào và so byte bảng kiểm kê, nguồn và notices trước khi build.

### B. Từ kiểm kê đến bản tải

~~~text
SHA + locks + năm cây dependency + asset reports + quyền đã xác minh
  -> kiểm chính sách -> tạo nguồn và notices -> build sạch từ nguồn
  -> kiểm archive + installer + OCI offline -> duyệt phát hành riêng
  -> công bố nguồn cùng binary trên GitHub -> kiểm GET ẩn danh
  -> đẩy image theo digest -> kiểm lại -> đồng bộ giới thiệu
~~~

Nguồn tương ứng theo [GPLv3 §6(d)](https://spdx.org/licenses/GPL-3.0-only.html) nằm tại cùng release, không yêu cầu tài khoản, không thu thêm phí. Tạo opendash-source-vX.Y.Z.tar.gz từ commit phát hành với đường dẫn tương đối, thời gian cố định từ commit, thứ tự ổn định. Bao gồm mã có thể sửa, schema, migrations, header, interface, lockfile, cấu hình, patches, script sinh tài nguyên, cài và build, nguồn khớp của thành phần cần cung cấp, cả phần nhúng và vendor. Bản minify, URL tới main hoặc lockfile đơn lẻ không đủ. Lập chỉ mục nguồn cho từng target và layer, nêu ngoại lệ hệ thống hoặc công cụ phổ thông kèm căn cứ. Dùng checkout sạch và danh sách cho phép theo Git cùng vendor đã xác minh. Cấm runtime, database site, khóa, token, tệp cá nhân, link thoát thư mục và tệp không xác định. Kiểm cả input sinh tự động. Lưu nguồn, checksum, giấy phép và hướng dẫn chừng nào còn cung cấp bản tương ứng, kể cả sau rollback.

Bốn tệp văn bản trong mỗi archive là LICENSE, NOTICE, THIRD_PARTY_NOTICES.txt và SOURCE.md. NOTICE liệt kê phạm vi, thay đổi, lựa chọn GPLv3 và văn bản v3, THIRD_PARTY_NOTICES.txt tổng hợp attribution cùng văn bản bắt buộc. SOURCE.md có tag, source_sha, tên, URL release cố định và SHA-256 nguồn. Tạo trước checksums.txt, không đổi manifest v1 hay tên năm binary. Dùng nguồn ngoài danh sách targets, thêm vào assets của release-index với size và SHA, một dòng duy nhất trong SHA256SUMS. Kiểm cả Linux staging và archive cuối trên mọi OS. Installer sao chép bốn tệp vào thư mục version bên cạnh cài đặt, in vị trí và URL. Image đặt dưới /usr/share/doc/opendash, kèm label source, revision, version và đường dẫn nguồn. Không gán một license cho mọi layer. Giữ executable tự chạy khi copy riêng, chỉ dẫn nguồn và giấy phép trong CLI help cho trường hợp Panel chỉ giữ binary.

#### Nguồn và đóng gói

**Build không cần repo riêng.** Thêm SOURCE-REVISION.json vào nguồn, chứa tag, commit SHA đầy đủ và tree ID lấy từ checkout đã xác minh. Bản ghi này không chứa digest của archive. Cả build-release-linux.sh và package-release.py nhận OPENDASH_SOURCE_SHA và OPENDASH_SOURCE_TAG trong chế độ đóng gói từ archive. Đối chiếu với metadata, tag yêu cầu, SHA kỳ vọng ngoài archive từ job nguồn và HEAD khi có Git. Thiếu hoặc sai khi build release thì dừng, không dùng giá trị self-test. Bản source đã kiểm SHA-256 được giải nén ngoài mọi checkout. Build từ thư mục này trên năm target, với toolchain đã ghi và dependency offline đã chuẩn bị. Chạy smoke không có .git hoặc repo nội bộ.

**Kiểm cấu trúc.** Source chỉ xuất hiện một lần trong assets của index, không thêm vào ASSET_ALLOWLIST dùng chung cho checksum vì glob đã thu tar.gz. Workflow thay điều kiện 5/12 bằng so tập tên chính xác, cấm trùng, sai tag và extra. Có năm archive đích, một archive nguồn, sáu tệp cài và cấu hình cùng release-index.json, tổng 13 dòng SHA256SUMS. Không tự băm SHA256SUMS. Kiểm cả trường hợp thêm một tên giả và mất một tên hợp lệ. Với mỗi linux-amd64 và linux-arm64, giải nén đúng executable và bốn tệp ở gốc bundle, cho phép chính xác tám đường dẫn văn bản mới trong .dockerignore. Dockerfile chép theo TARGETARCH, kiểm từng digest từ filesystem image cuối, không phụ thuộc shell bên trong distroless.

#### Thứ tự công bố và khôi phục

Hiện release.yml đẩy GHCR trước job publish. Đổi DAG để job kiểm OCI không push, build local cả hai kiến trúc, lưu OCI layout theo digest. Job publish sau tất cả kiểm tra, stage đầy đủ vào draft GitHub, xác minh assets rồi mới công khai đồng thời nguồn và binary với [make_latest=false](https://docs.github.com/en/rest/releases/releases) dưới tag đã duyệt, chưa chuyển stable. Job riêng chỉ đẩy đúng digest đã kiểm sau khi tải lại nguồn thành công. Cấm ghi đè release có sẵn, retry chỉ với đúng SHA và digest, so sánh trước khi tiếp tục. Lỗi trước publish giữ draft riêng. Lỗi sau publish giữ nguồn, chưa cập nhật latest, website hay feed, báo Owner xử lý. Không xóa nguồn hoặc sửa release đã tải. Không chạy job ghi ở PR hoặc dry run.

**Thứ tự chuyển stable.** Khóa theo repo, giữ bộ byte đã kiểm gồm archive, installers, index có timestamp, checksums, OCI layout và biên nhận ngoài Git theo tag và SHA. Lưu riêng tag và digest latest cũ. Retry dùng lại đúng bộ byte, không nén hoặc sinh index lại. Thiếu bộ byte sau công bố thì dừng. Sau khi đọc lại ẩn danh đủ asset và hash, đẩy image theo tag phiên bản và kiểm cả hai kiến trúc qua digest. Chỉ sau đó chuyển GitHub latest (make_latest=true) rồi GHCR :latest, kiểm sau mỗi bước. Trước mỗi lần ghi, kể cả retry và phục hồi, đọc lại cả hai pointer trong khóa, so release ID, tag, SHA và digest với biên nhận ban đầu bất biến. Chỉ cho phép tiến từ (cũ, cũ) sang (mới, cũ) rồi (mới, mới). Đúng trạng thái đích thì bỏ qua bước đã xong. Trạng thái khác, lỗi đọc hoặc ứng viên thấp hơn stable thì dừng và báo Owner, không thay mốc cũ bằng giá trị vừa đọc. Kiểm ngay sau ghi, dùng điều kiện ghi theo phiên bản nếu dịch vụ hỗ trợ. Hạn chế quyền ghi thủ công vì vẫn có thể có tác nhân ngoài khóa xen vào giữa đọc và ghi.

Nếu mất phản hồi thì đọc lại từng đích. Nếu thành công một phần, dừng website và feed, chỉ thử lại bước thiếu với digest đã kiểm. Khi không thể hoàn tất, phục hồi pointer đã đổi về giá trị cũ nếu còn trùng giá trị mới do job ghi và có quyền khôi phục, nếu drift thì báo Owner. Không hứa tính nguyên tử giữa hai dịch vụ. Bản public theo tag có thể vẫn truy cập được sau lỗi. Với prerelease không đổi pointer stable.

### C. Giới thiệu và cộng đồng

README mặc định tiếng Anh, README.vi.md cùng thứ tự và liên kết chéo. Mở đầu bằng lợi ích của CMS miễn phí tự host và quyền kiểm soát dữ liệu, ảnh có quyền và alt, demo, bản tải, nguồn, điều kiện phân phối. Tách người cài, developer và người viết extension. Sau đó mới dẫn tới tài liệu nội bộ nếu cần. Mô tả tự host không cần tài khoản OpenDash, tạo tài khoản quản trị tại site, dịch vụ ngoài tùy chọn có thể tốn phí. Không dùng logo bên thứ ba hoặc ngụ ý tương thích plugin WordPress. Liên kết roadmap công khai chỉ chứa nội dung đã duyệt.

GitHub, website và release dùng cùng bảng thông điệp EN/VI. Mục tiêu About là “Free, open-source CMS built with Rust and SQLite. Self-host blogs, websites and stores with one executable.” Chỉ sử dụng sau khi quyền và tài liệu có hiệu lực. Trước đó dùng mô tả trung tính “Self-hosted CMS built with Rust and SQLite.” Giữ URL chính thức, thêm topics cms, rust, sqlite, self-hosted, open-source khi phù hợp. Stable lấy từ GitHub latest đã đối chiếu release-index, checksum và monitor hai feed, không từ branch, draft hay biến phiên bản của website. Render từ snapshot đã xác minh khi đồng bộ nội dung, không gọi GitHub mỗi request. Nếu nguồn lỗi, giữ snapshot đúng gần nhất hoặc CTA trung tính trỏ releases. Không sửa lịch sử bài viết cũ.

## Alternatives Considered

- Chỉ công khai repository bỏ ngỏ quyền sửa và phân phối lại. MIT cho toàn bộ sản phẩm không giải quyết bản TinyMCE GPL và không bảo đảm tính mở cho bản sửa được phân phối.
- GPLv2-only buộc thay nhiều phụ thuộc Apache. GPLv3-only cho cả mã gốc thu hẹp lựa chọn của người tái sử dụng Core. Tách phạm vi cho phép giữ quyết định Owner.
- Chỉ dẫn tới archive GitHub tự sinh tiết kiệm dung lượng nhưng có thể thiếu vendor và mã sinh. Đóng gói nguồn tách riêng giảm kích thước bản cài và cho phép kiểm lại từ môi trường sạch.
- Ghi số phiên bản trực tiếp trong từng CTA làm tăng sai lệch giữa các ngôn ngữ. Snapshot stable cần bước kiểm thêm khi phát hành nhưng cho phép quay lại trạng thái đã kiểm.

## Non-Functional Requirements

Không thêm dịch vụ bắt buộc khi khởi động. Không thêm truy vấn, migration, API hay secret cho CMS. Quy trình kiểm nguồn chỉ đọc, fail khi có dữ liệu thiếu hoặc sai. Workflow ghi dùng quyền tối thiểu theo job, không thực thi mã PR với token phát hành. Kiểm giới hạn kích thước GitHub trước upload và báo dung lượng theo target. Không thu thập dữ liệu khách. Giữ link cũ, hỗ trợ bàn phím, tránh tràn ngang ở 390px. Lưu log đã che dữ liệu nhạy cảm. Không thu hồi các quyền đã cấp khi rollback.

## Detailed Implementation Plan

### Target Files to Create/Modify

Các danh sách dưới đây dùng gốc repo CMS trừ khi ghi rõ repo khác. Một PR CMS chứa thay đổi của CMS và kế hoạch bàn giao. Mỗi repo liên quan có checkout, owner, kiểm tra và duyệt riêng trước khi ghi. Thứ tự S01–S06 là thứ tự chuẩn bị. Công bố giấy phép, merge, thay metadata live và phát hành là các thao tác riêng sau phê duyệt. Khi còn chặn quyền vẫn được viết và thử bản nháp trung tính trong local. Không đưa nội dung cấp quyền chưa xác minh lên nhánh công khai.

### Slice S01: Kiểm kê và chứng cứ quyền

- **Dependencies:** SHA gốc, lockfile, năm target trong rust.tsv, manifest chính thức và bằng chứng nguồn. Không migration.
- **File Ownership:** Tạo cms/scripts/audit_licenses.py, cms/scripts/test_audit_licenses.py, docs/operations/licensing/{policy.json,rights.json,README.md}. Cập nhật hồ sơ audit theo SHA mới trong docs/verification/open-source-foundation-v1/. Giữ snapshot gốc.
- **Acceptance Criteria:** audit_licenses.py --check --policy docs/operations/licensing/policy.json so sánh inventory đã chuẩn hóa theo nguồn, digest và target với rights.json. Xuất JSON ổn định và mã 0 khi khớp đầy đủ, 1 khi vi phạm, 2 khi không đọc được. Lưu riêng license và hash của từng đầu vào, build script, bundle report, output và lớp image. Lần theo build.rs, proc macro, vendor C, font, generated JS, fixture và tệp docs. Báo mọi thay đổi so với bảng gốc. Lập danh sách xử lý từng phiên bản đã công bố, gồm các gói chưa đủ bằng chứng, chỉ cấp quyền khi có căn cứ. Gói ngoài Core chưa rõ không được quảng bá là mã mở. Nếu bản thân gói được nhúng, gói chặn Core.
- **Rollback:** Giữ kết quả kiểm kê, bỏ bản nháp chính sách sai, tiếp tục chặn khi thiếu quyền.

### Slice S02: Giấy phép và nguồn tương ứng

- **Dependencies:** S01 và xác nhận phạm vi quyền tại A trước khi áp dụng. Thử với fixture độc lập trước đó.
- **File Ownership:** Tạo LICENSE, NOTICE, THIRD_PARTY_NOTICES.txt, LICENSES/GPL-3.0.txt, cms/crates/opendash-plugin-sdk/{LICENSE-MIT,LICENSE-APACHE}, cms/scripts/{release_licenses.py,test_release_licenses.py}. Sửa Cargo.toml của sáu crate ở mục audit, cms/admin/package.json và package-lock.json (metadata root), cms/crates/opendash-server/src/cli_dev.rs, cms/scripts/{build-release-linux.sh,package-release.py,verify-release-artifact.py}, cms/deploy/{get-opendash.sh,install-linux.sh,install.ps1,docker/Dockerfile,docker/.dockerignore}, .github/workflows/{release,release-validation}.yml.
- **Acceptance Criteria:** release_licenses.py source --tag TAG --out DIR tạo nguồn tại SHA sạch đã duyệt. Lệnh stage --source FILE --bundle DIR tạo bốn tệp mục B, verify --source FILE --bundle DIR đối chiếu chính xác inventory, nội dung, SHA, tag, đường dẫn, archive và checksum. Mã thoát theo S01. Kiểm đường build Linux riêng, đường đóng gói Python cho cả năm target, hai layout OCI, CLI, installer, SDK và Panel strict. Giữ đường đọc release cũ. Không đẩy trước khi nguồn tương ứng đã sẵn sàng.
- **Rollback:** Hủy staging lỗi. Sau công bố giữ nguồn đã cấp, chặn promotion, thông báo sai sót và tạo bản sửa mới qua duyệt riêng. Không dùng lại tag.

### Slice S03: Tài liệu cho người sử dụng

- **Dependencies:** S02 xác định thông điệp, quyền ảnh và tên tệp. Dùng chỉ dẫn trung tính cho release cũ.
- **File Ownership:** Sửa README.md, cms/README.md, cms/deploy/QUICKSTART.md, docs/README.md. Tạo cms/scripts/check_public_docs.py, README.vi.md, docs/ROADMAP.md và docs/assets/opendash-overview.webp sau xác minh quyền.
- **Acceptance Criteria:** Hai ngôn ngữ có cùng lối đi mục C. Tải trực tiếp theo nền tảng, kiểm SHA, giải nén, init và serve trong site mới, tạo admin, mở trang, dừng và chạy lại giữ nội dung. Có Docker, hướng build sạch từ nguồn trên máy chưa có dist, link hướng dẫn sao lưu, nâng cấp và giới hạn hỗ trợ. Không cần repo riêng hoặc skill nội bộ.
- **Rollback:** Quay lại copy trung tính, duy trì đường dẫn giấy phép và nguồn đã công bố.

### Slice S04: Đóng góp và bảo mật

- **Dependencies:** S01–S03, kiểm kênh tiếp nhận riêng trước khi dẫn link.
- **File Ownership:** Tạo CONTRIBUTING.md, CODE_OF_CONDUCT.md, SECURITY.md và .github/ISSUE_TEMPLATE/{bug,feature}.yml. Mở rộng cms/scripts/check_public_docs.py và sửa .github/PULL_REQUEST_TEMPLATE.md, giữ hai form nội bộ hiện có.
- **Acceptance Criteria:** Có tóm tắt VI, hướng dẫn fork, test theo phạm vi, cấp phép theo phần sửa và xác nhận quyền đóng góp. Issue nội bộ và EGM không bắt buộc với khách gửi PR. Owner và người phụ trách bảo mật xác nhận bằng văn bản phạm vi hỗ trợ cùng kênh riêng đã thử. Nêu người tiếp nhận, cách xử lý vi phạm, dải phiên bản thực sự hỗ trợ. Chỉ dẫn private vulnerability reporting khi đã kiểm khả dụng cho khách, nếu thiếu thì dùng kênh riêng đã được Owner xác nhận hoặc chặn công bố chỉ dẫn. Không đưa PoC nhạy cảm vào issue. Kiểm YAML và thử luồng mà không gửi thật.
- **Rollback:** Phục hồi template trước, giữ kênh báo cáo riêng đã xác minh.

### Slice S05: GitHub và hệ sinh thái

- **Dependencies:** S01–S04, quyền quản trị từng repo và duyệt thay đổi công khai.
- **File Ownership:** Tạo docs/operations/licensing/github-profile.md chứa bảng before/after và thủ tục áp dụng. Repo OpenDash-CMS/{opendash-themes,opendash-plugins,opendash-templates,opendash-skills} bàn giao README.md và bảng đường dẫn giấy phép từng phần. Mỗi owner lập danh sách tệp thực tế theo SHA trước PR tương ứng.
- **Acceptance Criteria:** Nghiệm thu bàn giao bằng diff giả lập và mô phỏng drift, không tính là xác minh live. Repo CMS nhận description, homepage và topics ở C. Bốn repo liên quan chỉ cập nhật description và liên kết tới tài liệu đúng phạm vi sau kiểm quyền riêng. Tổ chức chỉ cập nhật description và blog trỏ https://opendashcms.com theo nội dung duyệt. Chụp About, homepage, topics và mô tả org trước khi ghi. So sánh lại ngay trước ghi, nếu có drift thì dừng. Chỉ đổi trường duyệt, hợp nhất topics, không sửa visibility, quyền, đăng ký hay feed. Đọc lại bằng khách. SDK giữ hai lựa chọn. Không tự thêm license vào theme hoặc manifest chưa hỗ trợ. ZIP bổ sung cần version mới, digest mới và duyệt feed riêng.
- **Rollback:** Phục hồi riêng trường còn khớp giá trị đã ghi. Không ghi đè thay đổi đồng thời.

### Slice S06: Website và điều khoản song ngữ

- **Dependencies:** S03–S05, xác minh stable, duyệt nội dung điều khoản riêng. Website có quy trình EGM riêng.
- **File Ownership:** Tạo docs/operations/licensing/website-handoff.md trong CMS. Tại opendashcms-website, đối chiếu bc1ab11, sửa site-content/{pages.json,docs.json,vi/pages.json,vi/docs_part1.json,vi/docs_part2.json,manifest.json}, themes/opendashcms-theme/{theme.json,languages/opendashcms-theme.pot,languages/opendashcms-theme-vi.po,blocks/footer-legal-bar/render.html}, scripts/tests/{test_catalog_and_copy.py,test_opendashcms_theme_browser.mjs}. Tạo site-content/stable.json và scripts/check_public_copy.py cho snapshot và kiểm liên kết. Truy nguồn dữ liệu lưu trong CMS và bản dịch thực trước khi sửa.
- **Acceptance Criteria:** Dùng python3 scripts/check_public_copy.py --prepare để ghi snapshot tạm ngoài cây nội dung, --check để kiểm offline và --apply-local để thay nguyên tử tại local sau khi kiểm lại. Bước chuẩn bị lưu ngoài Git trong thư mục riêng của lần chạy cả phản hồi release, tag, index, checksum, archive, hai feed nguyên byte cùng chữ ký và snapshot dự kiến. --check đọc bộ bằng chứng này để dựng lại snapshot, xác minh schema, SHA từng tệp, chữ ký với khóa công khai ghim, hạn V1 và các liên kết trong hai locale. Thiếu bằng chứng thì dừng. --apply-local đọc lại release, tag, index, checksum và cả hai feed cùng chữ ký qua HTTPS ngay trước khi ghi, so với bằng chứng đã kiểm, đổi dù chỉ một sequence cũng buộc chuẩn bị lại.

  JSON gồm version, tag, commit, release_url, index_sha256, checksums_sha256, targets theo tên gồm url và sha256, source_url và source_sha256 (null cho bản trước chính sách), v1 và v2 gồm sequence và index_sha256. Yêu cầu release công khai chính thức, tag khớp commit, target và checksum khớp byte, hai feed có chữ ký hợp lệ cùng core version và release_url, V1 còn hạn. Chặn downgrade và giữ nguyên snapshot khi lệch, mất kết nối, thiếu nguồn bắt buộc hoặc sai hash. Nếu chưa có snapshot đúng, bỏ số phiên bản và chỉ dẫn trang Releases. Trang chủ, About, Download, Docs, Terms, Releases và footer EN/VI cùng phân biệt phạm vi quyền, stable, nguồn, đóng góp. Loại MIT/Apache toàn dự án và tuyên bố mọi ZIP đều có giấy phép. Không hứa ký binary bằng chữ ký của feed. Kiểm cả SEO, CTA, locale fallback, setting footer đã lưu, cache và bản dịch biên dịch. Tính lại sha256 và catalog_sha256, chạy load_fixture. Thử trên bản sao, so diff chỉ trường đã duyệt. Backup trước khi đồng bộ live riêng, không seed đè nội dung.
- **Rollback:** Phục hồi trường và template đã thay, làm mới cache liên quan, dùng bản trung tính nếu snapshot cũ có phát biểu sai. Giữ nguyên releases, vault, hai feed và bài viết cá nhân.

### Verification Plan

- Sau khi duyệt triển khai, chạy python3 cms/scripts/run-tests.py --check giữa các slice, thêm npm --prefix cms/admin run typecheck khi sửa Admin. Đồng bộ main một lần trước Tier 1, chạy python3 cms/scripts/check-tier1-fast.py, npm --prefix cms/admin run build, python3 cms/scripts/run-tests.py --changed và git diff --check. Kiểm drift theo từng CUJ.
- Chạy python3 -m unittest discover -s cms/scripts -p 'test_*licenses.py', python3 cms/scripts/package-release.py --self-test và python3 cms/scripts/verify-release-artifact.py --self-test. Test âm với license trống, nhánh sai, AND thiếu, CDLA thiếu text, lock drift, nguồn minify thiếu input, archive path traversal, secret giả, checksum sai, source mất, tag sai, duplicate và job thiếu quyền. Mỗi trường hợp phải dừng trước bước ghi.
- Dry run không publish, giải nén và xác minh năm target, hai kiến trúc image, cài thử và kiểm quyền nonroot. Build lại từ gói nguồn không dùng checkout riêng, chạy --version và /api/health trên site tạm. Mô phỏng mất kết nối sau mỗi bước, thử lại cùng digest, bảo vệ bản cũ. Xác nhận client và Panel đọc được v0.7.0 lẫn ứng viên.
- Chạy python3 cms/scripts/check_public_docs.py --check và --self-test riêng. Đối chiếu ID mục và link chuẩn hóa theo locale, link tương đối có thật, yêu cầu demo, download, source, license, đóng góp, security. Ca âm xóa liên kết VI, trỏ sai repo, form bắt buộc danh tính hoặc mã nội bộ, thiếu kênh bảo mật. Tất cả phải thất bại. Thử lỗi sau public trước GET, giữa hai lần đổi latest và khi pointer bị thay ngoài job. Mô phỏng A lỗi sau lần ghi đầu, B thành công sau đối soát, retry A. Phải dừng trước khi ghi và giữ cả hai pointer ở B.
- Chrome 1440×900 và 390×844, EN/VI, khách chưa đăng nhập. Đi qua từng CUJ, kiểm link, console, bàn phím, khả năng tải không cookie, không gửi báo cáo thật. Tại website chạy python3 -m unittest discover -s scripts/tests và node --test scripts/tests/test_opendashcms_theme_browser.mjs trên site thử theo cấu hình repo. Thử đổi sequence sau prepare, mất chữ ký offline, latest khác feed, GitHub lỗi, snapshot cũ, dịch thiếu và drift trường.
- Ghi SHA, lệnh, logs đã lọc, checksum, kết quả từng target, phạm vi chưa chạy và phê duyệt quyền. Chưa được ghi Verified khi còn thiếu bằng chứng. Chạy lại audit trên commit tích hợp vào nhánh release vì gói thử v0.7.1 trước feature chưa bao gồm các thay đổi này.
