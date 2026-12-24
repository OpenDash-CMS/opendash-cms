# Demo live theo main trên máy Mac

**Owner vận hành:** Owner tự cập nhật và vận hành service demo live trên cổng `18766`. Tài liệu này chỉ ghi nhận cấu hình đang chạy để Agent phân biệt với feature worktree và các bản build release cho `opendash-panel`; không giao Agent tự cập nhật hoặc takeover cổng `18766`.

## Cấu hình đang chạy (từ 2026-12-04)

| Thành phần | Giá trị hiện hành |
| --- | --- |
| Local URL | `http://127.0.0.1:18766/` (Admin tại `/admin/`) |
| Public tunnel | Cloudflare Quick Tunnel trỏ `http://127.0.0.1:18766` (cấu hình tunnel cục bộ ngoài Git; URL Quick Tunnel có thể thay đổi khi khởi động lại) |
| Source checkout | Thư mục `main` dùng chung `opendash-workspace/repos/opendash-cms` (luôn giữ sạch ở nhánh `main`) |
| Binary service | `opendash-cms/cms/target/debug/opendash` (thực thi trực tiếp, không copy ra `ops/bin/`) |
| Site root phục vụ | `opendash-cms/` (site trống khởi tạo bằng theme built-in `opendash-starter`; các thư mục `database/`, `themes/`, `plugins/`, `uploads/`, `runtime/`, `config/`, `languages/` đều nằm trong `.gitignore`) |
| Site starter riêng | `opendash-workspace/sites/opendash-starter` được giữ tách biệt để Owner hoàn thiện trước khi đưa lên `opendash-panel` |
| LaunchAgent | `local.opendash.live-server`: `RunAtLoad=true`, `KeepAlive=true`, chạy `ops/run-live-server.sh` với env trong `ops/live-server.env` (`WorkingDirectory` = `opendash-cms/`) |
| Cập nhật binary | Thủ công qua `bash ../../ops/update-live-server.sh`; LaunchAgent tự động theo giờ (`local.opendash.live-autoupdate`) đã tắt |

Các file vận hành trong `opendash-workspace/ops/` và LaunchAgent `.plist` nằm ngoài Git repository `opendash-cms`. Không đưa env, credential, SQLite hoặc tunnel token vào Git.

```text
origin/main -> opendash-cms (clean main) -> cms/target/debug/opendash
                                                      |
                        OPENDASH_SITE_ROOT = opendash-cms (gitignored runtime)
                                                      |
                                              127.0.0.1:18766
                                                      |
                                             cloudflared tunnel
```

## Cơ chế cập nhật & giới hạn

- **Cập nhật thủ công (`ops/update-live-server.sh`):** chỉ chạy trên macOS; xác minh `opendash-cms` sạch và khớp `origin/main`, build React Admin + `cms/target/debug/opendash`, backup SQLite (nếu đã khởi tạo), dry-run trên cổng tạm `18797`, rồi restart riêng `local.opendash.live-server` qua `launchctl`. Script không đụng `cloudflared` hay `opendash-panel`.
- **Phát hiện thay đổi runtime:** script tự bỏ qua build khi commit mới chỉ sửa tài liệu/hồ sơ ngoài `cms/(admin|crates|migrations|l10n|Cargo.toml|Cargo.lock)` (trừ khi truyền `--force`).
- **Tính sẵn sàng:** đây là service local chạy khi máy Mac và tiến trình còn bật; sleep, lỗi build hoặc dừng tunnel sẽ làm gián đoạn truy cập ngoài. Không lấy trạng thái live-main làm điều kiện nghiệm thu cho Feature PR hay thay cho `dev.py`.

## Quy tắc phối hợp trên máy phát triển

- **Giữ sạch `main` và cổng `18766`:** Agent **không sửa code hay chuyển nhánh** trong `opendash-cms/` (`main`), và **không chạy `dev.py` chiếm cổng `18766`** (`dev.py` mặc định cổng `18767` và từ chối `18766`).
- **Lưu ý `site.lock` trên macOS:** vì LaunchAgent `18766` đang mở và giữ khóa `runtime/site.lock` trên gốc `opendash-cms/`, khi dùng `dev.py` trên máy Mac để phát triển một site riêng (ví dụ `sites/opendash-starter` hoặc `sites/hondamotorbikeroadclub`), luôn truyền `--site-root`:
  ```sh
  python3 dev.py --site-root ../../sites/opendash-starter --port 18767
  ```
- **Trên Windows (không có LaunchAgent `ops/`):** chạy thẳng `python dev.py` ở gốc repo (hoặc `--site-root` cho từng site riêng) để launcher tự build `cms/target/debug/opendash.exe` và phục vụ site trống tại cổng `18767`.
