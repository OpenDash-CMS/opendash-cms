# Performance V1.1

[Đặc tả](../../designs/performance-v1-1.md) · [E2E](../../../cms/scripts/e2e/admin/performance_v11_e2e.py) · [Benchmark](../../../cms/scripts/performance_v11_benchmark.py) · [Mẫu gốc](metrics.jsonl) · [Min, median, max](ranges.csv)

## Môi trường

Ngày 22/12/2026 trên macOS Intel, Rust 1.99.1, Node 24.22.3. Mã ứng dụng tại `7b4d72ba`, E2E tại `77e8bb9d` và benchmark tại `0a680976`. Hai binary debug-embed dùng chung profile. Bản nền từ `56994bcd`. Mọi lượt chạy dùng site tạm, cổng loopback riêng, không thay đổi Playground.

## Kiểm chứng

- Rust `run-tests.py --changed` đạt 1 302/1 302 bài trên 23 binary, 4 skipped.
- 17/17 cổng tĩnh Tier 1. Admin typecheck và build đạt, Vite cảnh báo kích thước chunk. 9/9 nhóm test public blocks đạt. Bundle chính 16 360 B, media 3 297 B, admin cache 1 800 B.
- E2E Chrome EN và VI qua 4 tab ở 1440, 390, 320 px. Bộ V1 chạy thêm 720 px. Kiểm tra CSRF, thiếu If-Match, revision cũ, quyền, hủy clear, chuyển từ Admin Bar sang Diagnostics và mở đúng ảnh trong Studio desktop. Kiểm tra bằng bàn phím, 299999/300000/300001 byte, 100/101 mục, script bất hoạt, lỗi metadata, redirect và HTML vượt 2 MiB.
- Starter tạo bản khách sau warm thủ công, không tăng bộ đếm truy cập khi warm, GET khách kế tiếp HIT và không có Admin Bar. Draft không phát job. Publish làm nóng trang chủ và permalink.
- Chrome, Firefox, WebKit đạt 15/15 ca poster với video H.264/AAC 3 giây tự tạo. Kiểm tra số request khi cuộn gần sau khởi tạo lại, liên kết khi tắt JS, thiếu observer, phát sớm và phát khi ảnh trả 404.

## Đối chiếu EGM

- S01 dùng settings hiện có, không thêm migration. S02 giữ mặc định ưu tiên ảnh thông minh bật và trì hoãn poster tắt. Khi đến gần, JS bỏ loading lazy trên video trước khi gán poster do Chrome có thể bỏ qua request nếu giữ thuộc tính này.
- S03 dùng middleware và tín hiệu phạm vi request. Worker lấy generation lúc dispatch sau khi chờ sitemap trong giới hạn debounce 2 giây. Kiểm tra lại trước publish. Ghi đồng thời vẫn có thể làm job bị bỏ qua.
- S04 dùng liên kết về hộp xác nhận của Admin. S05 dùng handoff trong bộ nhớ và xác minh lại revision khi Studio mở. Không đưa token vào URL. Mobile vẫn có danh sách và bộ lọc, thao tác mở block dành cho desktop.
- Chưa kiểm tra riêng mọi tổ hợp writer REST/MCP, shutdown/restore giữa job, timeout và race giữa nhiều phiên. Không chạy Tier 2 release, Windows, Linux hoặc đo trên thiết bị di động vật lý.

## Benchmark

Chạy `cms/scripts/performance_v11_benchmark.py --before <binary-v1> --after <binary-v11> --package <gom-lang-moc.zip> --output metrics.jsonl` bằng Python có Playwright và Chrome. Cùng dữ liệu và origin, chạy nền trước rồi đến V1.1, bật FPC cả hai, bật tùy chọn hoãn poster trên V1.1. Trang chủ có bài mới gắn ảnh đại diện. Trang /media-case có gallery, slider, video nền, video có controls và embed. Gói Gốm Làng Mộc 0.2.2 cung cấp ảnh.

Mỗi tổ hợp có 5 cặp cold/warm. Cold xóa cache trước lượt đầu, warm mở lại ngay bằng browser context mới. Chỉ cột HIT phản ánh bản khách dùng được. Mạng mô phỏng 10 Mbps, trễ 80 ms, CPU chậm 4 lần. Desktop 1440 × 900 và mobile 390 × 844. Quan sát 4 giây đầu trước khi cuộn. KiB tính trên request đã kết thúc, CPU là TaskDuration của Chrome, đơn vị giây trong CSV và ms trong bảng. LCP là ứng viên cuối trong cửa sổ quan sát. Số đo local không đại diện tốc độ production.

Gốm Làng Mộc trả HTTP 500 với thông báo `Invalid full HTML document envelope` ở index mặc định trên bản nền. Đã loại cả lượt đo dở và chạy lại cả hai bản với cùng trang tĩnh đã xuất bản làm trang chủ riêng cho Gốm. Không suy ra hiệu năng index mặc định của Gốm từ kết quả này.

- 240/240 mẫu có LCP. Không có nhóm nào tăng median LCP quá 10% hoặc tăng CLS quá 0,02. Không thấy cải thiện tốc độ đồng đều.
- Mỗi bản có 10 MISS và 10 HIT trang chủ Starter. Trang media Starter bypass `dynamic`. Storefront và Gốm bypass `extension` do giới hạn FPC hiện hành.
- Cả 60 mẫu media V1.1 đều hoãn một poster, V1 không hoãn bằng thuộc tính riêng. Ảnh chính trên trang media đều đã có High ở V1. Trang chủ không tự thêm High trong fixture này. Archive của Starter nằm sau các section đầu. Chưa chứng minh giảm LCP nhờ Smart trên trang chủ.
- Bảng dưới ghi median V1 → V1.1 và tổng HIT của V1.1 trong 5 lượt.

| Theme | Trang | px | Cache | KiB | Request | LCP ms | TTFB ms | CLS | CPU ms | HIT sau |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| gom-lang-moc | / | 390 | cold | 558.3 → 558.3 | 17 → 17 | 1056 → 1060 | 481 → 454 | 0.000 → 0.000 | 403 → 406 | 0 |
| gom-lang-moc | / | 390 | warm | 558.3 → 558.3 | 17 → 17 | 1088 → 1076 | 489 → 462 | 0.000 → 0.000 | 411 → 413 | 0 |
| gom-lang-moc | / | 1440 | cold | 558.3 → 558.3 | 17 → 17 | 1080 → 1072 | 492 → 465 | 0.002 → 0.002 | 423 → 413 | 0 |
| gom-lang-moc | / | 1440 | warm | 558.3 → 558.3 | 17 → 17 | 1068 → 1056 | 484 → 468 | 0.001 → 0.001 | 398 → 389 | 0 |
| gom-lang-moc | /media-case | 390 | cold | 668.7 → 669.4 | 21 → 24 | 1176 → 1136 | 560 → 528 | 0.000 → 0.000 | 495 → 503 | 0 |
| gom-lang-moc | /media-case | 390 | warm | 668.7 → 669.4 | 21 → 24 | 1168 → 1172 | 535 → 502 | 0.000 → 0.000 | 514 → 553 | 0 |
| gom-lang-moc | /media-case | 1440 | cold | 702.4 → 703.1 | 21 → 24 | 1220 → 1248 | 522 → 515 | 0.000 → 0.000 | 514 → 543 | 0 |
| gom-lang-moc | /media-case | 1440 | warm | 702.4 → 703.1 | 21 → 24 | 1236 → 1292 | 526 → 528 | 0.000 → 0.000 | 502 → 581 | 0 |
| opendash-starter | / | 390 | cold | 440.9 → 440.9 | 10 → 10 | 1120 → 1120 | 640 → 621 | 0.000 → 0.000 | 435 → 453 | 0 |
| opendash-starter | / | 390 | warm | 440.9 → 440.9 | 10 → 10 | 560 → 572 | 86 → 85 | 0.000 → 0.000 | 443 → 445 | 5 |
| opendash-starter | / | 1440 | cold | 440.9 → 440.9 | 10 → 10 | 1388 → 1384 | 632 → 624 | 0.000 → 0.000 | 418 → 423 | 0 |
| opendash-starter | / | 1440 | warm | 440.9 → 440.9 | 10 → 10 | 844 → 820 | 84 → 84 | 0.000 → 0.000 | 436 → 439 | 5 |
| opendash-starter | /media-case | 390 | cold | 473.2 → 473.8 | 13 → 16 | 1028 → 1080 | 542 → 547 | 0.000 → 0.000 | 381 → 425 | 0 |
| opendash-starter | /media-case | 390 | warm | 473.2 → 473.8 | 13 → 16 | 1064 → 1056 | 562 → 543 | 0.000 → 0.000 | 398 → 431 | 0 |
| opendash-starter | /media-case | 1440 | cold | 506.8 → 507.5 | 13 → 16 | 1100 → 1080 | 563 → 532 | 0.000 → 0.000 | 408 → 453 | 0 |
| opendash-starter | /media-case | 1440 | warm | 506.8 → 507.5 | 13 → 16 | 1068 → 1128 | 535 → 588 | 0.000 → 0.000 | 396 → 460 | 0 |
| opendash-storefront | / | 390 | cold | 434.8 → 434.8 | 3 → 3 | 1004 → 1024 | 228 → 211 | 0.000 → 0.000 | 383 → 393 | 0 |
| opendash-storefront | / | 390 | warm | 434.8 → 434.8 | 3 → 3 | 992 → 1032 | 221 → 254 | 0.000 → 0.000 | 371 → 385 | 0 |
| opendash-storefront | / | 1440 | cold | 434.8 → 434.8 | 3 → 3 | 1040 → 1000 | 226 → 212 | 0.000 → 0.000 | 373 → 348 | 0 |
| opendash-storefront | / | 1440 | warm | 434.8 → 434.8 | 3 → 3 | 964 → 1016 | 209 → 223 | 0.000 → 0.000 | 342 → 341 | 0 |
| opendash-storefront | /media-case | 390 | cold | 542.2 → 542.9 | 10 → 10 | 1116 → 1116 | 249 → 261 | 0.000 → 0.000 | 540 → 546 | 0 |
| opendash-storefront | /media-case | 390 | warm | 542.2 → 542.9 | 10 → 10 | 1104 → 1108 | 265 → 255 | 0.000 → 0.000 | 552 → 537 | 0 |
| opendash-storefront | /media-case | 1440 | cold | 575.9 → 576.5 | 10 → 10 | 1120 → 1128 | 235 → 236 | 0.000 → 0.000 | 520 → 574 | 0 |
| opendash-storefront | /media-case | 1440 | warm | 575.9 → 576.5 | 10 → 10 | 1140 → 1148 | 276 → 260 | 0.000 → 0.000 | 573 → 569 | 0 |

## Điều tra ngưỡng

Storefront trang chủ mobile warm có TTFB 221,2 → 253,5 ms (+14,6%), khoảng 191–263 và 197–267 ms. Cả hai đều bypass nên warm vẫn render lại. [Đo riêng 7 cặp mới mỗi bản](storefront-mobile.jsonl) cho warm 221,7 → 225,5 ms (+1,7%) và cold 219,7 → 223,9 ms. Không lặp lại mức tăng trên 10%. Giữ nguyên bộ mẫu ban đầu, chưa đủ bằng chứng gán nguyên nhân cho một thay đổi cụ thể.

Cột Request đếm sự kiện Chrome DevTools Protocol, gồm cả data URL. Khi ghi lại danh sách tài nguyên mobile trên /media-case của Starter và Gốm, ba sự kiện tăng thêm đều là SVG base64 nhúng. Không thấy thêm ba lần tải HTTP. Median dung lượng tăng khoảng 0,6–0,7 KiB trên trang media. Thời gian xử lý của Chrome cũng tăng ở phần lớn nhóm media, chẳng hạn 396 → 460 ms trên Starter desktop warm. Trình duyệt có thể đã tự hoãn poster ở V1. Nên giữ tùy chọn hoãn poster tắt mặc định.
