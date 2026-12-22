# Performance V1.1.1

[Đặc tả](../../designs/performance-v1-1-1.md) · [Tái hiện](../performance-v1-1-1-research.md) · [Goldfish](goldfish_review_report.md) · [Đối chiếu EGM](2026-12-22_DRIFT_REPORT.md)

## Phạm vi kiểm chứng

Ngày 22/12/2026 · Aster · macOS Intel 15.8.2 · Rust 1.99.1 · Node 24.22.3. Mã sản phẩm tại `9ca69c61`, E2E tại `44675700`, harness tại `53afe5c5`. Mọi server dùng thư mục tạm riêng, loopback và port động. Không chỉnh Playground, ZIP hay cấu hình site thật.

- Đạt 17/17 cổng tĩnh Tier 1 sau khi sửa phân loại chuỗi đơn vị trong JSX. Admin typecheck, build, test public blocks 9/9 và hai build debug-embed, release đạt. Vite cảnh báo chunk lớn và Cargo cảnh báo tương thích tương lai của proc-macro-error2 2.0.1.
- `python3 cms/scripts/run-tests.py --changed` đạt 1.306/1.306 bài trên 23 binary, 4 skipped. Lượt đầu song song build release có một test migration 0034 hết hạn chờ startup. Server đã lên sau timeout. Dừng riêng tiến trình còn sót, chạy lại toàn bộ với NEXTEST_TEST_THREADS=3. Không thay thời gian chờ hay mã migration.
- [Performance](../../../cms/scripts/e2e/admin/performance_v11_e2e.py) đạt Chrome EN/VI ở 1440, 390 và 320 px trên bốn tab. Kiểm tra quyền, CSRF, revision, lý do không warm, điều hướng, peek lỗi độc lập, 100/101 hàng, biên 299999/300000/300001 B, biến thể, HTML bất hoạt, redirect, 2 MiB và Studio desktop. Các trạng thái extension, commerce, limited và warming không lưu lượng dùng phản hồi mô phỏng. Starter, Storefront và Gốm dùng server thật trong lab.
- [Media](../../../cms/scripts/e2e/admin/media_performance_e2e.py) đạt EN/VI 1440, 720, 390, 320 px gồm draft và 412. [System](../../../cms/scripts/e2e/admin/system_performance_e2e.py) đạt 1280 và 390 px gồm restart, clear, 412 và tương thích server cũ. Lượt đầu mock 404 chỉ cho V1 đã bỏ sót endpoint V1.1. Đã sửa fixture và chạy lại trên release.
- Poster đạt 15/15 ca trên Chrome, Firefox và WebKit gồm khởi tạo lại, tắt JS, thiếu observer, phát sớm và ảnh 404. Không đổi mặc định poster, auto warm hay Smart.
- Warm thủ công tạo bản khách, không tăng bộ đếm, lượt khách kế tiếp HIT. Draft không phát job, publish tạo đủ hai đích. Test Rust dùng barrier và giả lập thay generation ngay trước publish, kiểm số lần thử, đích cũ và dừng sau lần hai. Kiểm bổ sung bằng kết nối riêng trên SQLite tạm ghi 21–27 lần trong 1,15 giây mỗi lượt. Năm lượt đều skipped và not_cached, bốn lượt có generation_changed, một lượt chỉ có dynamic. Hai đối chứng không ghi đều cached. Không suy diễn nguyên nhân cho dynamic.
- Chưa chạy Tier 2, Windows/Linux, triển khai hay đo production. Không dùng dữ liệu benchmark để xác nhận trang index mặc định của Gốm.

## Benchmark ba theme

[Mẫu gốc](metrics.jsonl) · [Min, median, max](ranges.csv) · [Script](../../../cms/scripts/performance_v11_benchmark.py)

Hai bản release dùng chung bộ dữ liệu. Bản nền main 95ec8f28 asp819 và bản V1.1.1 đều bật Full Page Cache và hoãn poster. Bản nền chạy trước, sau đó chạy bản mới trên cùng site và port, mỗi mẫu mở context lạnh. Năm cặp cold/warm mỗi tổ hợp. Cold xóa cache trước khi đọc. Warm chỉ là lượt đọc kế tiếp, kiểm bộ đếm để xác định HIT. Gốm Làng Mộc 0.2.2 dùng cùng trang chủ tĩnh ở hai bản để tránh [lỗi index của theme](../performance-v1-1-1-research.md). Storefront và Gốm không thuộc allowlist.

Chrome 159.0.8154.113, mạng giả lập 10 Mbps, trễ 80 ms, CPU ×4, quan sát bốn giây trước cuộn. Bảng dùng median trước → sau. CPU là TaskDuration, KiB là tổng encodedDataLength của request hoàn tất, LCP là ứng viên cuối trong cửa sổ. Cột HIT đếm tổng lượt HIT trên bản mới. Ngưỡng theo từng nhóm là LCP tăng trên 10% hoặc CLS tăng trên 0,02.

| Theme | px | Trang | Lượt | TTFB ms | LCP ms | KiB | CPU ms | Δ LCP | Δ CLS | HIT |
|---|---:|---|---|---:|---:|---:|---:|---:|---:|---:|
|opendash-starter | 1440 | /media-case | cold | 176.1 → 154.3 | 724.0 → 716.0 | 507.5 → 507.5 | 482.7 → 484.7 | -1.1% | +0.0000 | 0 |
|opendash-starter | 1440 | /media-case | warm | 175.9 → 164.6 | 748.0 → 716.0 | 507.5 → 507.5 | 490.3 → 475.7 | -4.3% | +0.0000 | 0 |
|opendash-starter | 1440 | / | cold | 199.1 → 196.0 | 960.0 → 736.0 | 440.9 → 440.9 | 487.2 → 445.0 | -23.3% | +0.0000 | 0 |
|opendash-starter | 1440 | / | warm | 86.6 → 86.1 | 876.0 → 652.0 | 440.9 → 440.9 | 457.7 → 495.3 | -25.6% | +0.0000 | 5 |
|opendash-starter | 390 | /media-case | cold | 169.1 → 173.6 | 684.0 → 704.0 | 473.8 → 473.8 | 456.2 → 523.2 | +2.9% | +0.0000 | 0 |
|opendash-starter | 390 | /media-case | warm | 178.2 → 168.2 | 696.0 → 668.0 | 473.8 → 473.8 | 475.7 → 473.9 | -4.0% | +0.0000 | 0 |
|opendash-starter | 390 | / | cold | 167.2 → 163.6 | 680.0 → 724.0 | 440.9 → 440.9 | 471.1 → 456.6 | +6.5% | +0.0000 | 0 |
|opendash-starter | 390 | / | warm | 87.3 → 88.7 | 596.0 → 636.0 | 440.9 → 440.9 | 475.7 → 474.5 | +6.7% | +0.0000 | 5 |
|opendash-storefront | 1440 | /media-case | cold | 125.2 → 123.9 | 1012.0 → 1012.0 | 576.5 → 576.5 | 576.7 → 554.3 | +0.0% | +0.0000 | 0 |
|opendash-storefront | 1440 | /media-case | warm | 120.0 → 118.1 | 1016.0 → 1036.0 | 576.5 → 576.5 | 578.4 → 617.9 | +2.0% | +0.0000 | 0 |
|opendash-storefront | 1440 | / | cold | 105.7 → 93.4 | 876.0 → 876.0 | 434.8 → 434.8 | 368.7 → 389.3 | +0.0% | +0.0000 | 0 |
|opendash-storefront | 1440 | / | warm | 99.1 → 92.4 | 888.0 → 888.0 | 434.8 → 434.8 | 388.2 → 375.8 | +0.0% | +0.0000 | 0 |
|opendash-storefront | 390 | /media-case | cold | 114.4 → 115.1 | 964.0 → 984.0 | 542.9 → 542.9 | 564.6 → 613.3 | +2.1% | +0.0000 | 0 |
|opendash-storefront | 390 | /media-case | warm | 120.5 → 105.9 | 976.0 → 976.0 | 542.9 → 542.9 | 562.9 → 561.7 | +0.0% | +0.0000 | 0 |
|opendash-storefront | 390 | / | cold | 111.4 → 105.5 | 896.0 → 924.0 | 434.8 → 434.8 | 379.2 → 389.9 | +3.1% | +0.0000 | 0 |
|opendash-storefront | 390 | / | warm | 94.2 → 104.6 | 880.0 → 900.0 | 434.8 → 434.8 | 380.8 → 381.3 | +2.3% | +0.0000 | 0 |
|gom-lang-moc | 1440 | /media-case | cold | 176.4 → 181.8 | 916.0 → 916.0 | 703.1 → 703.1 | 555.7 → 602.9 | +0.0% | -0.0001 | 0 |
|gom-lang-moc | 1440 | /media-case | warm | 183.9 → 169.5 | 904.0 → 888.0 | 703.1 → 703.1 | 588.4 → 580.9 | -1.8% | +0.0000 | 0 |
|gom-lang-moc | 1440 | / | cold | 168.7 → 145.7 | 776.0 → 788.0 | 558.3 → 558.3 | 445.9 → 454.1 | +1.5% | +0.0000 | 0 |
|gom-lang-moc | 1440 | / | warm | 157.6 → 143.9 | 760.0 → 776.0 | 558.3 → 558.3 | 432.0 → 435.6 | +2.1% | +0.0000 | 0 |
|gom-lang-moc | 390 | /media-case | cold | 187.0 → 171.2 | 900.0 → 836.0 | 669.4 → 669.4 | 594.8 → 567.5 | -7.1% | +0.0000 | 0 |
|gom-lang-moc | 390 | /media-case | warm | 174.2 → 161.9 | 820.0 → 884.0 | 669.4 → 669.4 | 551.8 → 608.5 | +7.8% | +0.0000 | 0 |
|gom-lang-moc | 390 | / | cold | 180.6 → 156.5 | 780.0 → 808.0 | 558.3 → 558.3 | 429.3 → 427.9 | +3.6% | +0.0000 | 0 |
|gom-lang-moc | 390 | / | warm | 157.7 → 145.0 | 784.0 → 740.0 | 558.3 → 558.3 | 441.5 → 422.7 | -5.6% | +0.0000 | 0 |

240/240 mẫu trả HTTP 200 và có LCP. Không nhóm nào vượt ngưỡng, mức tăng LCP lớn nhất là 7,8% ở trang media Gốm mobile lượt warm. Mỗi bản có 10 MISS và 10 HIT trên trang chủ Starter. Desktop Starter có LCP là IMG, giảm 23,3% khi cold và 25,6% khi warm. Mobile vẫn có LCP là H1, tăng 6,5% và 6,7%. Không suy rộng thành cải thiện đồng đều. Ưu tiên ảnh mới chỉ tác động Starter.

## Đo độc lập

[Script A/B](../../../cms/scripts/performance_v111_ab.py) · [Mẫu A/B](ab.jsonl)

Năm cặp xen kẽ OFF/ON mỗi nhóm, context mới, không ép mạng và CPU. Lượt thử Smart đầu bị loại toàn bộ do Playwright routing khiến request không đủ điều kiện FPC. Harness chuyển sang chặn HTTPS bằng CDP cho Smart, kiểm số MISS của từng lượt và đánh dấu cặp không hợp lệ. Không trộn lượt thử vào kết quả dưới đây.

### Smart trên Starter

Cả 10 cặp Chrome đạt MISS/MISS. Ở load + 1,6 giây, cả 20 lượt đều có đúng một lần tải ảnh nổi bật 46.330 B. OFF cho lazy và 0 High, ON cho eager và 1 High. Không phát hiện tải trùng. Median LCP 1440 px là 364 → 328 ms và 390 px là 332 → 288 ms. CLS bằng 0. Khác biệt về hướng trên mobile so với ma trận giả lập mạng chậm cho thấy không thể khẳng định Smart luôn cải thiện mobile. Giữ quy tắc mới vì cả hai bộ đo đạt ngưỡng.

### Poster trên trang media

HTTP đo tại load + 950 ms và 650 ms sau cuộn gần video. Mỗi ô là số lần tải tích lũy trước → sau cuộn. Cả 60 lượt dùng URL HTTP, không có data URL hay request poster trùng.

| Browser | Desktop OFF | Desktop ON | Mobile OFF | Mobile ON |
|---|---|---|---|---|
| Chrome 159 | 0 → 1 | 0 → 1 | 0 → 1 | 0 → 1 |
| Firefox 159 | 1 → 1 | 0 → 1 | 1 → 1 | 0 → 1 |
| WebKit 27.2 | 1 → 1 | 0 → 1 | 1 → 1 | 0 → 1 |

Chrome TaskDuration trước cuộn tăng từ 93,1 lên 101,8 ms trên desktop và từ 84,0 lên 90,1 ms trên mobile. Đây là chi phí toàn trang, cả hai dưới 10%. Firefox và WebKit không có chỉ số CDP tương ứng. Hoãn poster giúp lùi thời điểm request trên hai engine này. Chrome đã trì hoãn ở cả hai chế độ. Giữ JS và tùy chọn mặc định tắt.

### Kiểm tra metadata bổ sung

Kiểm tra release trên site tạm với tệp chưa có tham chiếu công khai cho kết quả rỗng. Sau khi xuất bản, ảnh gốc 216.268 B có biến thể được chọn theo thứ tự byte_size, spec, format khớp dữ liệu thư viện WebP 320 × 160, 13.172 B. Đặt variants_ready_version về 0 trong DB tạm cho variant null và giữ nguyên bytes gốc. Kết quả này độc lập với dung lượng tải thực tế.

## Chạy lại

Dùng Python có Playwright, Chrome, Firefox, WebKit. Các biến bên dưới trỏ tới hai binary release và gói theme. Đặt thư mục đầu ra riêng khi chạy lại.

```bash
python3 cms/scripts/performance_v11_benchmark.py --before "$BEFORE" --after "$AFTER" --package "$GOM" --output metrics.jsonl
python3 cms/scripts/performance_v111_ab.py --binary "$AFTER" --package "$GOM" --output ab.jsonl
python3 cms/scripts/e2e/admin/performance_v11_e2e.py --binary "$AFTER" --package "$GOM"
python3 cms/scripts/e2e/admin/media_performance_e2e.py --binary "$AFTER"
python3 cms/scripts/e2e/admin/system_performance_e2e.py --binary "$AFTER"
```

SHA-256 của đầu vào

- BEFORE `a718fb8788277e666d230551b3ed7059809bb0d6dceff6202766926be99f72fe`
- AFTER `f882cad69b3c6a7cae18c9158e982be0c0d370b97192c76edc83f399c4a4e2d9`
- GOM `96a93df7c6a7ad3ea91e715bf1d51d63aaba199afe9eda23c00ec907e9850b43`
