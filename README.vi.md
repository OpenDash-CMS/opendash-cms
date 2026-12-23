# OpenDash CMS

[English](README.md) · [Dùng thử](https://playground.opendashcms.com/) · [Tải về](https://github.com/OpenDash-CMS/opendash-cms/releases/latest) · [Tài liệu](https://opendashcms.com/docs) · [Mã nguồn](https://github.com/OpenDash-CMS/opendash-cms)

Tạo blog, website công ty hoặc cửa hàng trên máy tính hay máy chủ của bạn. OpenDash tích hợp trình thiết kế trực quan, máy chủ web và trang quản trị trong một file thực thi viết bằng Rust. SQLite lưu nội dung trên máy của bạn. Bạn có thể bắt đầu mà không cần tài khoản OpenDash.

- Viết bài, xem trước bản nháp, khôi phục phiên bản cũ và xuất bản bằng nhiều ngôn ngữ.
- Thiết kế trang trong Studio, cài theme và mở rộng bằng plugin.
- Bật tính năng bán hàng khi cần quản lý sản phẩm, đơn hàng và tồn kho.
- Cấu hình bộ nhớ đệm cho khách và cách tải ảnh, rồi kiểm tra nội dung khách thực sự nhận được.

![Cấu hình bộ nhớ đệm trang trong giao diện quản trị tiếng Việt](docs/verification/performance-media/vi-cache-1440.png)

## Tạo website đầu tiên

1. Tải gói cài và **SHA256SUMS.txt** từ [cùng một bản phát hành](https://github.com/OpenDash-CMS/opendash-cms/releases/latest). Chọn Linux musl hoặc macOS cho x86_64 hay arm64, hoặc Windows x86_64.
2. Thay FILE bằng tên gói. Dùng `sha256sum FILE` trên Linux, `shasum -a 256 FILE` trên macOS hoặc `Get-FileHash FILE -Algorithm SHA256` trong PowerShell. Dừng nếu mã khác dòng tương ứng trong SHA256SUMS.txt.
3. Giải nén vào thư mục có quyền ghi, mở terminal tại đó và chạy hai lệnh bên dưới. Trên Windows thay `./opendash` bằng `.\opendash.exe`.

~~~sh
./opendash init ./my-site
./opendash serve --site ./my-site --open
~~~

Mở [trang quản trị](http://127.0.0.1:18766/admin/), tạo quản trị viên đầu tiên, xuất bản một trang và xem [website](http://127.0.0.1:18766/). Dừng bằng Ctrl+C. Lần sau chỉ cần chạy lại lệnh serve. Giữ nguyên thư mục my-site khi thay file thực thi.

Nếu dùng Docker, tải [compose.local.yml](https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/compose.local.yml), chạy `docker compose -f compose.local.yml up -d` và mở [localhost](http://localhost:18766/admin/). Khi vận hành công khai, cấu hình HTTPS và kiểm tra bản sao lưu mã hóa trước khi nâng cấp. Xem [cài đặt và khôi phục](cms/deploy/QUICKSTART.md). Máy chủ và dịch vụ bên ngoài có thể phát sinh chi phí.

## Build và mở rộng

Cài Git, bộ biên dịch C/C++, Rust qua rustup và Node.js 22.16.0 kèm npm. Từ thư mục gốc của mã nguồn sạch, chạy các lệnh sau.

~~~sh
npm --prefix cms/admin ci
npm --prefix cms/admin run build
cd cms
cargo build --locked --release -p opendash-server --bin opendash
~~~

File thực thi nằm trong cms/target/release. Dùng tag tương ứng nếu cần bản cũ. Với gói có SOURCE.md, đối chiếu commit, tên archive và checksum trong đó. [Hướng dẫn lập trình](cms/README.md) · [Phát triển theme](https://github.com/OpenDash-CMS/opendash-skills) · [Plugin SDK](cms/crates/opendash-plugin-sdk/README.md) · [Lộ trình](docs/ROADMAP.md)

## Cộng đồng và giấy phép

[Đóng góp](CONTRIBUTING.md) · [Quy tắc cộng đồng](CODE_OF_CONDUCT.md) · [Báo lỗ hổng riêng tư](SECURITY.md) · [Rà soát giấy phép](docs/operations/licensing/README.md)

Mã nguồn được công khai để mọi người xem. Dự án đang chuẩn bị GPL phiên bản 2 trở lên cho mã Core tự viết và GPL phiên bản 3 cho bản thực thi kết hợp. Đề xuất này chưa cấp quyền phân phối lại. Hãy kiểm tra điều khoản đi kèm phiên bản bạn sử dụng. Plugin SDK khai báo MIT OR Apache-2.0. Các phần mở rộng độc lập, font và tài nguyên bên thứ ba có điều khoản riêng. Bạn kiểm soát dữ liệu website của mình.
