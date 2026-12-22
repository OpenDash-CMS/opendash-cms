# Performance V1

[Spec](../../designs/performance-media.md) · [Chrome benchmark](../../../cms/scripts/media_performance_benchmark.py) · [Admin E2E](../../../cms/scripts/e2e/admin/media_performance_e2e.py)

## Môi trường và cách đọc

Ngày 22/12/2026, macOS Intel, Chrome headless 159.0.8154.113. Binary debug local trước thay đổi dùng code public tương đương `807ffe6e` (khác biệt từ `b9bad856` đến `807ffe6e` chỉ thuộc Admin, test và tài liệu). Binary sau thay đổi có renderer `db9144df`. Không dùng bản release hay truy cập Playground.

Dùng database tạm trên loopback với cùng URL, một trang Builder, chín ảnh từ gói Gốm Làng Mộc 0.2.2, gallery, slider, video nền, video có controls và Vimeo. Fixture MP4 tổng hợp 1.027 byte của M7 dùng để kiểm tra request và preload. Kích thước này và phản hồi Vimeo cố định 13 byte không phản ánh dung lượng phim hoặc trình phát thực. Không đo chất lượng phát âm thanh. Cả ba theme đều render đủ 9 ảnh, 2 video và một embed.

Mỗi ca dùng một lượt làm nóng và bảy browser context mới. CPU chậm 4 lần, mạng 10 Mbps, trễ 80 ms, khung 1440 × 900 hoặc 390 × 844. Mỗi lượt xóa cache qua API trước khi mở trang. Chụp số đo sau 5 giây, rồi mới bấm phát và cuộn ở lượt số 0. CDP đếm byte của request đã hoàn tất. LCP và TTFB theo ms, CLS theo cửa sổ phiên. Cột CLS dùng p75 nearest-rank, các cột khác dùng trung vị. Dữ liệu thô có số request, HTML, thời gian, bộ đếm FPC và lý do bypass từng lượt. Bộ đếm cấp site có thể gồm cả request tài nguyên.

Không dùng số liệu này làm cam kết tốc độ production. Máy cùng lúc chạy một số tác vụ biên dịch và kiểm thử. Trang nhiều media luôn bypass khi FPC bật. Starter bị loại do nội dung động, hai theme còn lại ngoài allowlist. Trên bài viết Starter đủ điều kiện, kiểm tra riêng sau khi làm nóng route và clear cho kết quả MISS → HIT → lưu responsive off → MISS (không còn srcset) → HIT. Đã khôi phục cấu hình.

## Kiểm chứng giao diện

| Tab | Desktop | Mobile |
|---|---|---|
| Cache | [1440](vi-cache-1440.png) | [390](vi-cache-390.png) |
| Images | [1440](vi-images-1440.png) | [390](vi-images-390.png) |
| Videos | [1440](vi-videos-1440.png) | [390](vi-videos-390.png) |
| Diagnostics | [1440](vi-diagnostics-1440.png) | [390](vi-diagnostics-390.png) |

Chrome kiểm tra EN/VI ở 1440, 390, 320 và 720 CSS px. 720 px là kiểm tra chiều rộng, chưa mô phỏng zoom 200% thật. Có thử chuyển tab bằng phím, xung đột 412, giữ draft, lỗi API, URL bị chặn, HTML inert, redirect, MIME, giới hạn dung lượng, lưu và khởi động lại. Hồi quy session boot, Updates Summary và System Performance đạt. Full Page Cache E2E với --browser đạt cả đổi theme, locale, SEO và HTTPS qua proxy. Bộ public blocks JS đạt 9/9 nhóm. Bản sau sửa poster đạt các ca đổi chiều rộng qua ngưỡng mobile, giảm chuyển động, tắt JS (còn controls và liên kết thay thế) và thiếu IntersectionObserver trên Starter.

## Đối chiếu thiết kế

- S01 giữ API Cache cũ, tách hai option riêng với CAS. Không có migration. Panel media có draft độc lập. Các file Admin nằm cùng thư mục system thay vì thêm một cấp thư mục.
- S02 và S04 dùng snapshot task-local cho HTTP render, truyền chính sách qua ngân sách nonce vào od_image. Đường HIT trả sớm. Không tăng allowlist FPC. Hero dựa trên cấu trúc tài liệu, không suy ra LCP thật.
- S03 thêm chunk có điều kiện để giữ bundle chính dưới 16 KiB. Lượt thử đầu dùng preload none vẫn tải poster ở xa. Chrome hỗ trợ loading lazy trên video nên bản đo cuối thêm gợi ý native này. Trình duyệt cũ có thể vẫn tải poster.
- S05 phân tích HTML trên trình duyệt. Không gửi session tới URL công khai, không gắn nội dung vào DOM sống. Không suy ra HIT từ thời gian.
- Chưa kiểm chứng toàn bộ ma trận phụ trong spec, gồm mọi biến thể preview và template bên thứ ba, lỗi thiết bị, mất mạng, toàn bộ tổ hợp accessibility và từng dạng AST cũ. Tier 2 thuộc đợt phát hành.
