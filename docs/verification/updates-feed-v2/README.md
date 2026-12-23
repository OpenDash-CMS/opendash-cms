# Official Updates V2 · kiểm chứng trên máy phát triển

[Thiết kế](../../designs/updates-feed-v2.md) · [Vận hành](../../operations/updates-feed-publishing.md)

Mốc mã ứng dụng 3be9f4f7, bộ kiểm thử 9ff125d1, nền 6de6a8b5. Môi trường macOS Intel, Chrome headless, cổng loopback động, site và khóa tạm. Mã trên nhánh giữ nguyên phiên bản phát hành. Để kiểm tra phép so sánh semver, bản build cô lập từ cùng mã ứng dụng đặt phiên bản bảy crate OpenDash và các mục tương ứng trong Cargo.lock thành 0.7.1, build Admin và chạy cargo build --locked --release --bin opendash. Các binary cũ là release x86_64-apple-darwin của v0.6.0 và v0.7.0. Không dùng khóa ký chính thức.

## Kết quả

| Phạm vi | Cách kiểm tra | Kết quả |
| --- | --- | --- |
| Tầng 1 | check-tier1-fast.py, npm --prefix cms/admin run build, git diff --check | Đạt 17/17, build và diff sạch |
| Rust | run-tests.py --changed, nextest toàn workspace | 1.313 đạt, 4 bỏ qua. 1.371,1 giây, run ID 1eaa907b-f9bc-4783-9167-b6ea1e0c7be0 |
| Đóng gói | build-updates-feed.py --self-test, test_updates_readiness.py | Self-test đạt, 9/9 |
| Hub | cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test ops updates_v2 | Đạt, gồm hai lần publish cạnh tranh, retry, no-op, conflict, 304, ZIP, GC, index hỏng, backup và đọc lại thế hệ 2 cùng PREV sau restore |
| Tương thích | updates_upgrade_matrix.py với ba binary thật | Đạt 24 lần khởi động và kịch bản 304 |
| Chrome | official_update_center_e2e.py --protocol v1 và v2 | Đạt 1440×900 và 390×844 cho cả hai kênh |
| Smoke | smoke_updates_candidate.py --protocol v1 và v2 trên hai site mỗi kênh | Đạt cả bốn tổ hợp |

Hai lượt Tầng 1 ban đầu lần lượt dừng do site Blueprint chưa lắng nghe cổng và do test V1 cũ yêu cầu retry ngay sau chữ ký sai. Lượt cuối dùng ba worker và cho phép tối đa hai retry. Test V1 bổ sung xác nhận không báo fresh và không tạo mốc trong cooldown, sau 15 giây kiểm tra lại thành công. Test Hub riêng dùng OPENDASH_DEBUG_FAST_TEST=1 cùng DB mẫu sau hai lần quá thời gian khởi động khi biên dịch song song.

## Nâng và hạ phiên bản

Mỗi đường dùng lại một DB, tài khoản và thư mục site. Mỗi bước tắt hẳn tiến trình trước khi khởi động binary tiếp theo. Kiểm tra đăng nhập, phiên bản hiện tại, thông báo Core, chữ ký và mốc lưu. Trên 0.6.0 dùng các trường signature_verified, stale, last_error vì phiên bản này chưa có feed_status.

- 0.6.0 → 0.7.0 → 0.7.1 → 0.7.0 → 0.6.0 → 0.7.1.
- 0.6.0 → 0.7.1 → 0.6.0 trên site độc lập.
- V1 ở 40 và V2 ở 1, sau đó V2 lên 41 và client 0.7.0 vẫn đọc V1 ở 40. Kiểm tra restart, mirror, cùng sequence khác byte, lùi sequence, phục hồi, thiếu khóa thử và chặn HTTP khi không cho phép loopback.
- Fixture V2 từ 2020 được đọc nguyên chữ ký. Kiểm tra 304 khi chưa có cache, retry vô điều kiện, 304 nóng, cooldown và summary không gọi mạng.

## Giao diện và monitor

Chrome ở 1440×900 và 390×844. Kiểm tra trang Updates, badge, gói chưa cài, chính sách, cập nhật plugin, rollback và xác nhận ghi đè file sửa cục bộ. Với V2, giả lập riêng DTO lỗi 48 giờ, Safe Mode và disabled để kiểm giao diện EN/VI. Phím Enter thực hiện refresh tới CMS thật. Unit test kiểm mốc 48 giờ. Kiểm tra bổ sung ngoài kịch bản có sẵn dùng site sạch. Sau một lần thành công, bỏ file chữ ký trên máy chủ loopback, kiểm tra thất bại, dừng CMS, đặt riêng failure_since của site tạm về 49 giờ trước. Khởi động lại với cùng DB, xác nhận cảnh báo 48 giờ trên mobile tiếng Việt không can thiệp phản hồi API. Trả chữ ký, đợi hết cooldown và nhấn Enter. API báo fresh, xóa failure_since và cảnh báo biến mất. Không chờ 48 giờ thực.

Bản V1 đã ký dùng để so sánh có sequence 4, SHA-256 2e18eed67798fd472652912fe0a5d1c0365b6d4a00e49539850cd46db8ecbe8b. Đã xác minh chữ ký và 14 ZIP với manifest 0.7.0. Monitor phát hiện sai lệch khi metadata GitHub còn là 0.6.0. Sau khi lấy đúng release 0.7.0, kiểm cả hai bộ ZIP với pin tạm chỉ trong tiến trình test. [Manifest](../../operations/updates/approved-v2.json) lưu kích thước, SHA-256 và content digest từng gói, gồm lịch sử Starter 1.2.1 và 3.0.0. SHA-256 sau chỉ dùng cho fixture tái ký tạm.

| Dữ liệu thử | SHA-256 |
| --- | --- |
| V1 sequence 40 | debf9ccb3d7c33f9ca64bcc9538e1e1c066531e2ae731951b153c250a2351204 |
| V2 sequence 1 | 7bb3badd8c3534a807eddcba124572af60b5d1ef0592134300b052f3a5b53e1a |
| Binary 0.6.0 | 3508ab373e4b0c12789d419d381e7eefe7a214669baa0cc173d2083c551901e0 |
| Binary 0.7.0 | f920536ec92ec18670511e9eb07d5222800dfa3af3381f879180d56f74a1ddb1 |
| Binary 0.7.1 thử | 2d2ee58d561790081e760e3e0ba0400e944e089d52d3002b490b5ff7c35a756d |

## Phạm vi và sai khác với thiết kế

- Mốc lưu là một đối tượng gồm sequence, hash và key. Bản sao trạng thái V1 cũng lưu mốc để phát hiện thay đổi sau downgrade. Hub nhận nguyên request prepare trong trường request khi publish. Receipt audit nằm cùng transaction với journal trên DB site.
- Worker snapshot chỉ đọc nên từ chối backup khi publication còn pending. Phục hồi qua startup hoặc Hub rồi chạy lại backup. Không tự sửa DB trong worker.
- Mô phỏng gián đoạn tại rename, sync, đổi pointer và transaction audit. Chưa ngắt điện vật lý. Test Hub dùng catalog nhỏ, kiểm đủ 14 gói ở monitor và smoke. Không chạy phát hành thật, CDN, ký production, Tầng 2 hay kiểm thử Windows/Linux.
- Trước khi phân phối client mới phải bootstrap V2 trên Hub, đối chiếu hostname thật rồi mới bật monitor hai kênh. Tiếp tục gia hạn V1. Mốc chống lùi không bảo đảm phát hiện một bản cũ hợp lệ bị trả lại liên tục cho site chưa từng thấy mốc mới.
