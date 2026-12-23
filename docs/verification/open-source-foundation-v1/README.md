# Open Source Foundation V1 — audit trước khi cấp phép

Ngày 23/12/2026 · CMS 182e95f5 · v0.7.0 · [Thiết kế](../../designs/open-source-foundation-v1.md). Đây là kiểm kê kỹ thuật phục vụ quyết định cấp phép. Chưa cấp phép lại, chưa xác nhận tuân thủ pháp lý cho bất kỳ bản phát hành nào.

## Bằng chứng và giới hạn

- [Rust](rust.tsv) có 422 cặp package/version từ cargo metadata, gồm 415 bên ngoài và 7 trong workspace. Đối chiếu bằng cargo tree cho opendash-server, cạnh normal, bỏ proc macro, feature mặc định. Cột 1 nghĩa là package có mặt trong đồ thị của target. Tổng hợp 310 cặp gồm 304 bên ngoài và 6 crate Core. Linux 301 mỗi kiến trúc, macOS 302 mỗi kiến trúc, Windows 308. Một dòng 0 trên mọi target vẫn có thể sinh mã hoặc dữ liệu được nhúng.
- [Admin](npm.tsv) có 155 vị trí ngoài root từ package-lock v3, 6 không có cờ dev. React, React DOM, scheduler, js-tokens, loose-envify dùng MIT. TinyMCE tham chiếu tệp riêng. Không suy luận thành phần bundle từ cờ dev. Ví dụ [trình tạo runtime](../../../cms/admin/scripts/build-public-tailwind-runtime.mjs) đưa Tailwind vào JavaScript được phục vụ công khai. 12 mục MPL-2.0, 3 Apache-2.0 và 1 CC-BY-4.0 phía dev cần đối chiếu với đầu ra.
- [Kho gói](packages.tsv) đối chiếu 14 ZIP đã tải qua V2 sequence 1, SHA-256 từng ZIP trùng [manifest](../../operations/updates/approved-v2.json). Đọc trường license trong theme.json hoặc manifest.json và tên tệp chứa license. Bảy theme ghi MIT, hai ghi chung Open Source, ba thiếu, cả hai plugin thiếu. Cả 12 tệp FONT-LICENSES chỉ mô tả font. Phải kiểm nội dung từng gói, giấy phép và ảnh độc lập. Không sửa ZIP đã công bố hoặc suy ra quyền từ trường mô tả.
- GitHub công khai, chưa có LICENSE gốc. Hai tệp [TinyMCE](../../../cms/admin/public/assets/licenses/) khớp từng byte với license.md và notices.txt của bản cài 8.11.1. [Cấu hình](../../../cms/admin/src/fields/controls/TinyMceEditor.tsx#L78) dùng gpl, đúng [quyết định giới hạn ở TinyMCE](../../designs/tinymce-editor.md#L287). Thông báo của TinyMCE còn liệt kê DOMPurify 3.5.0 (MPL-2.0 OR Apache-2.0), PrismJS 1.30.0 và prism-themes 1.9.0 (MIT).
- Đã kiểm tra tải ẩn danh macOS Intel v0.7.0. SHA-256 9592d7b039ba11506cab92f2a74761071ee87383c36417e6f1211448de52706c khớp SHA256SUMS. Archive có binary, QUICKSTART, checksums và manifest, thiếu LICENSE riêng. Chưa phân tích byte bốn target còn lại hay các lớp OCI. Website EN/VI ghi MIT / Apache-2.0 và còn CTA v0.6.0. Trong workspace, chỉ Plugin SDK khai báo MIT OR Apache-2.0.
- Git shortlog có nhiều danh tính, gồm bí danh agent. Không thể suy quyền tác giả, quan hệ lao động hoặc chuyển nhượng qua tên commit. Không đưa email, hợp đồng hay danh sách người đóng góp riêng tư vào hồ sơ công khai.

## Ma trận xử lý

| Phạm vi | Nhận định và hành động trước phát hành |
|---|---|
| Mã gốc Core | Sáu crate opendash-core, embedded-assets, engine, migrations, server, template-sec chưa có license trong Cargo. Chỉ áp dụng GPL-2.0-or-later cho phần dự án có quyền cấp, kể cả mã Admin và công cụ tự viết sau khi xác minh. Loại trừ SDK, phần nhúng có quyền riêng, nhãn hiệu và dữ liệu người dùng. |
| Apache bắt buộc | calendrical_calculations 0.2.4, minijinja 3.0.5, self_cell 0.10.3, sync_wrapper 1.0.2, zopfli 0.8.4 chỉ ghi Apache-2.0. ring 0.17.14 yêu cầu Apache-2.0 AND ISC. Cả sáu ở cả năm đồ thị. Không chấp thuận phân phối tổ hợp này chỉ theo GPLv2. Đề xuất chọn v3 qua quyền “or later” cho tổ hợp. Giữ nguyên thông báo và điều khoản từng thành phần. |
| Lựa chọn | self_cell 1.3.0 chọn Apache-2.0 trong tổ hợp v3, tránh nhánh GPL-2.0-only. Với MIT OR Apache-2.0 ưu tiên MIT khi tệp gốc cho phép. Tôn trọng mọi vế AND, ngoại lệ và giấy phép dữ liệu. Không chuyển dấu gạch chéo cũ thành OR nếu chưa đọc giấy phép. |
| Thành phần ngoài metadata | Kiểm tiếp ring LICENSE-other-bits, LICENSE-BoringSSL, fiat, minijinja/src/vendor/self_cell, libwebp-sys 0.9.6 vendor/COPYING và PATENTS, nguồn SQLite thực sự biên dịch trong libsqlite3-sys 0.37.0, CRT/toolchain, ICU Unicode-3.0 và webpki-roots 0.26.11, 1.0.11 theo CDLA-Permissive-2.0. Chưa kết luận quyền từng tệp. |
| Admin, giao diện | Kiểm mã nguồn có thể sửa của TinyMCE và mã nhúng, giữ notices. Đối chiếu ba subset WOFF2 với [OFL](../../../cms/crates/opendash-server/src/builtin_themes/opendash-starter/assets/fonts/FONT-LICENSES.txt), tên dành riêng, nguồn và thao tác subset. Giữ [Lucide và Feather](../../../cms/icons/LICENSE-Lucide.txt). Kiểm riêng screenshot Starter, Storefront, hai MP4 fixture và tám ảnh kiểm chứng nếu đưa vào nguồn phát hành. |
| Quyền và phân phối | Chặn khi không có căn cứ cấp phép cho phần đóng góp, tài nguyên hoặc nguồn bên thứ ba. Xác minh riêng nền distroless, kênh tải OCI, installer và gói cũ. Xử lý sai sót lịch sử bằng thông báo và nguồn bổ sung theo phiên bản. Không tự đổi giấy phép hồi tố. |

## Tái lập

Chạy từ gốc checkout tại SHA nêu trên, có Cargo và Python 3. Lưu JSON tạm ngoài Git vì chứa đường dẫn máy. Với mỗi target ghi ở hàng tiêu đề rust.tsv, thay TARGET bằng tên tương ứng.

~~~sh
cargo metadata --locked --manifest-path cms/Cargo.toml --format-version 1
cargo tree --locked --manifest-path cms/Cargo.toml -p opendash-server --target TARGET --edges normal,no-proc-macro --prefix none --format '{p}'
~~~

Đối chiếu packages theo tên và phiên bản sau khi kiểm không trùng nguồn, sắp xếp tăng dần theo chuỗi, lấy license thô hoặc dấu trừ. Bỏ dấu lặp (*) trong tree. Với npm lấy packages trừ khóa rỗng, sắp theo đường dẫn, dùng 0 khi thiếu dev. Với ZIP dùng thứ tự manifest, so zip_sha256 trước khi đọc trực tiếp trong archive. Các bảng là ảnh chụp tại SHA nêu trên. Chưa kiểm nhị phân bằng linker map, kiểm toàn bộ điều khoản từng tệp, chạy build hoặc xác minh quyền sở hữu.

## Căn cứ

[SPDX GPL-2.0-or-later](https://spdx.org/licenses/GPL-2.0-or-later.html) cho phép chọn phiên bản sau. [Apache Software Foundation](https://www.apache.org/licenses/GPL-compatibility.html) phân biệt GPLv2 với GPLv3. Đối chiếu [GPLv3 §§4–7](https://spdx.org/licenses/GPL-3.0-only.html) cho phân phối mã kết hợp và nguồn tương ứng, [TinyMCE 8](https://www.tiny.cloud/docs/tinymce/latest/license-key/) cho chế độ GPL. [GitHub](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository) giải thích giới hạn của repository public khi chưa có giấy phép. Tham chiếu [WordPress](https://wordpress.org/about/license/) về mục tiêu cộng đồng. Không suy ra tương thích mã hoặc giấy phép phần mở rộng từ mô hình của dự án khác.

## Goldfish

Hai vòng độc lập trên [bản thiết kế](../../designs/open-source-foundation-v1.md), ba vai trò mỗi vòng. Owner cho phép tự tiếp nhận đề xuất. Vòng 2 chỉ xem phần sửa của các vai trò có Major. Bảng ghi các nhóm vấn đề sau khi gộp ý trùng.

| Vòng | Vai trò | Kết quả đã tích hợp |
|---|---|---|
| 1 | Thiết kế | 2 Major và 1 Nit. Chặn trước khi đưa giấy phép lên nhánh công khai, tách công bố theo tag khỏi chuyển latest, giới hạn cam kết SOURCE.md cho bản mới. |
| 1 | Đối chiếu mã | 4 Major. Mở đúng đường dẫn Docker, truyền SHA ngoài Git, thay phép đếm cố định bằng tập 13 tên, lưu đúng byte để thử lại. |
| 1 | Cấu trúc và khả năng triển khai | 3 Major và 1 Nit. Tách hash đầu vào và đầu ra, kiểm song ngữ và biểu mẫu, xác định snapshot stable, tách bàn giao GitHub khỏi nghiệm thu live. |
| 2 | Thiết kế và đối chiếu mã | Hai reviewer cùng phát hiện một Major về retry bản cũ sau khi bản mới đã lên stable. Mục B quy định đọc lại cặp pointer trước từng bước, dừng khi khác biên nhận, kiểm sau ghi. Verification Plan có ca A → B → retry A. |
| 2 | Khả năng triển khai | 2 Nit. Quy định digest null và lưu bằng chứng kiểm offline, đọc lại trước khi áp dụng snapshot. |

Elephant đã đối chiếu các sửa cuối với từng đề xuất. Dừng ở giới hạn hai vòng, không tuyên bố hai vòng sạch liên tiếp. Đây là review thiết kế, chưa kiểm thử workflow tương lai hay xác nhận quyền pháp lý.

## Đối chiếu archive lần triển khai

[Inventory theo SHA-256](archive-inventory.json) được tạo từ 415 crate và 155 vị trí npm. Toàn bộ 570 archive tải được và khớp checksum lockfile. Bộ quét thấy 864 tệp có tên liên quan đến giấy phép hoặc thông báo trong 496 mục. 74 mục cần truy tiếp upstream hoặc tệp nguồn, trong đó có các package nhị phân esbuild và Rollup theo nền tảng. Đây là kết quả kiểm theo tên tệp, không phải kết luận 74 package không có giấy phép. Không coi danh sách này là chứng nhận tương thích.

Owner xác nhận quyền phần tự tạo. Lịch sử fixture cho thấy video-avc-aac được tổng hợp theo README M7. performance.mp4 được thêm ở 7b4d72ba. Lịch sử commit chưa thay thế hồ sơ nguồn. Việc đối chiếu từng tệp và image vẫn đang mở. Không đưa thông tin liên hệ cá nhân vào inventory.
