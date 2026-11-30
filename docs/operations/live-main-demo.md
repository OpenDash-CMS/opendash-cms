# Demo live theo main trên máy Mac

**Owner vận hành:** Theo xác nhận ngày 2026-11-30, Owner tự cập nhật server demo tại live-main. Tài liệu này chỉ ghi nhận nơi chạy và cách phân biệt với feature worktree; không giao Agent triển khai hay mở rộng cơ chế cập nhật tự động.

Tài liệu này mô tả service mà Owner dùng xem thay đổi trên `main`. Đây là demo vận hành riêng, không phải feature worktree hoặc site root dùng kiểm thử. Các giá trị dưới đây được đọc trực tiếp ngày 2026-11-30; SHA và PID là ảnh chụp tại lúc kiểm tra, không phải trạng thái tự cập nhật của tài liệu.

## Luồng đang chạy

| Thành phần | Giá trị đã xác minh |
| --- | --- |
| Local URL | `http://127.0.0.1:18766/`; Admin tại `/admin/` |
| Public tunnel hiện tại | [Mở demo](https://powell-tba-economics-hybrid.trycloudflare.com) |
| Source checkout | `opendash-workspace/opendash-live-main`, **detached HEAD**; linked worktree thuộc Git repository `opendash-cms-mac-ag`, không thuộc checkout Codex này |
| Ref theo dõi | `origin/main`; không chạy từ branch feature, `agent/aster` hoặc branch `main` local của chat này |
| Binary service | `opendash-workspace/ops/bin/opendash` |
| Site root đang phục vụ | `opendash-workspace/opendash-cms-mac-ag` (DB/uploads/themes/plugins hiện có) |
| LaunchAgent server | `local.opendash.live-server`: `RunAtLoad=true`, `KeepAlive=true` |
| LaunchAgent updater | `local.opendash.live-autoupdate`: `StartInterval=3600`, `RunAtLoad=false` |
| Updater / startup | `ops/auto-update-live-server.sh`, `ops/run-live-server.sh`; cấu hình local trong `ops/live-server.env` |
| Tunnel process | `cloudflared tunnel --url http://127.0.0.1:18766 --http-host-header 127.0.0.1:18766`; không tìm thấy LaunchAgent giám sát tunnel trong inventory đã đọc |

Các đường dẫn `opendash-workspace/...` là ngoài repository hiện tại và không được theo dõi bởi PR của checkout này. Không đưa nội dung env, credential hoặc tunnel token vào Git.

```text
origin/main -> detached opendash-live-main -> build/stage -> ops/bin/opendash
                                                               |
                                          existing persistent site root
                                                               |
                                               127.0.0.1:18766
                                                               |
                                                 cloudflared tunnel
```

## Trạng thái khi kiểm tra

- `origin/main` sau fetch: `a8b1119b` (PR #644 đã merge); checkout Codex/chat: `agent/aster@fc4ac133`, có tài liệu Starter chưa commit. Branch `main` local của checkout Codex còn tại `3156b972`; branch này không cấp mã cho service.
- Live source checkout và `ops/deployed_sha`: `fc4ac133`. Receipt updater lúc **15:38:24 giờ Việt Nam** ghi `DOCS_ONLY_SKIP`, chỉ đồng bộ tài liệu, không build/restart.
- Receipt runtime deployment thành công gần nhất: `5893972`, lúc **13:38:15 giờ Việt Nam**; process listener PID `48616`. Đây là provenance từ log updater, không phải SHA tự nhúng trong binary.
- Binary hiện tại SHA-256: `cb7bc80beec0a7cb5cae82c7f078b41996bbe88853dc30d973baa645a27bff2f`.
- Local `/api/health` HTTP 200, database ready, safe mode false, dev mode false. Public tunnel `/api/health`, `/` và `/admin/` HTTP 200. Trang chủ có title `OpenDash`; không thấy marker Mộc Studio trong HTML trang chủ. Điều này không chứng minh toàn DB không có dữ liệu demo cũ.
- Tại lần kiểm tra, live source còn sau `origin/main` 4 commit và chưa chứa sửa runtime PR #644. Không gắn nhãn “latest main” chỉ từ việc HTTP 200.

## Mức đảm bảo cập nhật hiện tại

Updater fetch `origin/main` theo giờ, bỏ qua checkout bẩn, build Admin/release khi thấy runtime paths đổi, backup SQLite, thử binary trên bản sao ở cổng riêng rồi thay binary và restart riêng server. Nó không chủ động restart tunnel. Thay đổi chỉ ở tài liệu cập nhật `deployed_sha` dù binary giữ nguyên; vì vậy state này chưa phân biệt **observed main SHA** với **binary source SHA**.

Đây là **demo chạy thường trực khi máy và các tiến trình còn hoạt động**, không phải đảm bảo online 24/7 hay cập nhật tức thì sau merge. Sleep, mất mạng, lỗi build/deploy hoặc tunnel dừng có thể làm chậm hoặc mất truy cập. Quick Tunnel có thể đổi URL khi khởi động lại. Hiện chưa xác minh một cơ chế restart/persist cho tunnel; không coi nó tương đương service server có KeepAlive.

Updater hiện chỉ nhận diện runtime paths `cms/admin`, `cms/crates`, `cms/migrations`, `cms/l10n`, `cms/Cargo.toml`, `cms/Cargo.lock`. Nó **chưa theo dõi hay triển khai** standalone theme trong `cms/examples/themes/opendash-starter-theme/`, fixtures mới hoặc thay đổi launcher. Cập nhật host binary và cập nhật gói theme là hai bước riêng.

## Quy tắc vận hành

- Dành riêng port `18766` cho demo live. Feature/E2E/dev launcher dùng site roots riêng và cổng khác; không chạy `dev.py` để takeover port này.
- Không code trực tiếp trong `opendash-live-main` hoặc chỉnh DB để demo theo thiết kế. Source checkout chỉ nhận commit `origin/main` đã merge.
- Không chạy lại seed trên persistent site root. Các dữ liệu Owner đã sửa không được reset chỉ để hiển thị feature mới.
- Khi kiểm tra phiên bản, so sánh remote main SHA, checkout SHA, observed/deployed state, lần runtime build thành công, binary hash và active theme version/digest. Không suy ra source SHA của binary từ HEAD của worktree.
- Lỗi deploy giữ bản đang phục vụ khi còn ở pha staging. Updater hiện chỉ rollback binary tự động sau restart nếu không phát hiện migration mới; một lỗi sau migration cần xử lý phục hồi có chủ đích. Không coi backup SQLite là bản sao đầy đủ của site.
- Lượt kiểm tra này không chạy updater thủ công, không restart server/tunnel, không đổi env và không sửa runtime DB.

## Sử dụng Starter mới trên demo live

Agent cung cấp gói theme đã kiểm chứng và hướng dẫn demo local theo [spec Starter](../designs/opendash-starter-theme-and-blog-demo.md). Owner tự quyết định và thực hiện việc cập nhật server demo, cài theme hoặc chọn site root trên live-main.

Feature Starter không bao gồm nâng cấp updater, tạo lịch/trigger cập nhật, chuyển dữ liệu hay triển khai lên server live. Không lấy độ mới của demo live làm điều kiện nghiệm thu feature. Các giới hạn updater đã ghi ở trên là kết quả audit tại thời điểm kiểm tra; không phải danh sách công việc Agent phải sửa.
