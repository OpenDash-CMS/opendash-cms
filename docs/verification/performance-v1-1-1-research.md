# Performance V1.1.1 — Kết quả tái hiện và đề xuất

Ngày 22/12/2026 · Aster · Chờ duyệt hướng · [Spec V1.1](../designs/performance-v1-1.md) · [Benchmark V1.1](performance-v1-1/README.md)

Dùng release asp819 từ main `95ec8f28`, SHA-256 `a718fb8788277e666d230551b3ed7059809bb0d6dceff6202766926be99f72fe`. Site SQLite dùng một lần trên loopback, port tự cấp, FPC bật, tắt cập nhật từ xa. Dùng server và setup từ [full_page_cache_benchmark.py](../../cms/scripts/full_page_cache_benchmark.py), dữ liệu media và featured_post từ [benchmark V1.1](../../cms/scripts/performance_v11_benchmark.py). Không thay đổi Playground, ZIP gốc hoặc mã sản phẩm. Các ca kiểm soát dùng site riêng.

## 1. Gốm Làng Mộc 0.2.2 — lỗi 500 có thể sửa trong theme

Chọn index mặc định với ZIP gom-lang-moc-0.2.2-main-4a1ec9c2. Đọc / sau từng thay đổi. Chạy lại từ đầu trên bản sao ZIP chỉ thêm điều kiện quanh ảnh tại `template-part/latest.html:1`.

| Dữ liệu trong nhóm bốn bài mới nhất | Gốc | Bản sao có điều kiện |
|---|---:|---:|
| Không có bài | 200 | 200 |
| Một bài có ảnh | 200 | 200 |
| Thêm bài chỉ có đoạn văn | 500 | 200 |
| Thêm tiếp bài thiếu ảnh | 500 | 200 |

Trang tĩnh vẫn trả 200. [Entry view](../../cms/crates/opendash-engine/src/content_render/entry_view.rs#L147) cho phép cover_url vắng mặt. Theme xuất img vô điều kiện. [Kiểm tra tài liệu](../../cms/crates/opendash-template-sec/src/document/full_document.rs#L94) trả lỗi chung Invalid full HTML document envelope.

Đề xuất sửa ở dự án Theme Studio 01, đóng gói bản vá riêng và kiểm tra hiển thị cả khi không có ảnh. Giữ liên kết và tiêu đề bên ngoài điều kiện. Không đổi bộ kiểm tra của CMS hoặc cấu hình trang chủ để né lỗi. Trong CMS thêm bài hồi quy và thông báo chẩn đoán cho nhà phát triển nếu cần, không đưa HTML thô vào lỗi công khai.

```jinja
{% if e.cover_url %}<img src="{{ e.cover_url }}" alt="">{% endif %}
```

## 2. Full Page Cache — giới hạn thiết kế, lý do chưa rõ

Xóa cache trước mỗi đường dẫn rồi GET ẩn danh hai lần. Chỉ tính HTTP 200.

| Theme | / | /cache-page | /media-case |
|---|---|---|---|
| Starter | MISS → HIT | MISS → HIT | 2 bypass dynamic |
| Storefront | 2 bypass extension | 2 bypass extension | 2 bypass extension |
| Gốm Làng Mộc | Lỗi mục 1 | 2 bypass extension | 2 bypass extension |

[Điều kiện site](../../cms/crates/opendash-server/src/routes/public_content/page_cache.rs#L137) kiểm tra ID, digest và file theme Starter. [Guest key](../../cms/crates/opendash-server/src/routes/public_content/warm.rs#L291) gộp unsupported_theme và extension. Tên extension chưa đủ để kết luận plugin là nguyên nhân.

V1.1.1 nên phân biệt lý do ở Cache, Admin Bar và Warmup, giữ tương thích bộ đếm cũ. Khi site chắc chắn không đủ điều kiện, giải thích cách xử lý trước khi bấm Warm now. Giữ nguyên điều kiện lưu HTML. Mở rộng sang theme khác cần thiết kế và kiểm tra riêng ở V1.2.

## 3. Smart image priority — bỏ sót ảnh nổi bật trên Starter

Trên trang chủ có bài gắn ảnh, bật và tắt Smart đều cho 2 ảnh lazy, 0 High. Trang /media-case có 1 High ở cả hai chế độ. [Home Featured](../../cms/crates/opendash-server/src/builtin_themes/opendash-starter/template-part/home-featured.html#L4) là core/list một bài. [List renderer](../../cms/crates/opendash-engine/src/page/loop_list_renderer.rs#L364) không đi qua nhánh [archive](../../cms/crates/opendash-engine/src/page/blocks_archive_filters.rs#L190). [Planner](../../cms/crates/opendash-engine/src/media_policy.rs#L76) bỏ qua loop-item. Archive tiếp theo nằm sau nhiều section.

Ca kiểm soát riêng dùng bài Stripe trên Starter và PerformanceObserver, không cuộn, Chrome headless, quan sát 1,6 giây sau load. Desktop 1440 × 900 có ảnh đầu tại y=495, ứng viên LCP cuối là IMG. Mobile 390 × 844 có ảnh tại y=849, LCP là H1. Đây là quan sát theo bố cục mẫu, server không biết viewport.

Đề xuất nhận diện vai trò ảnh nổi bật trong danh sách một bài bằng ngữ cảnh render của Starter, không dựa vào ID mẫu hoặc nâng mọi ảnh đầu danh sách. Chỉ nhận ảnh hợp lệ, giữ override, exclusion, giới hạn một High tự động trên toàn phản hồi và không ưu tiên lần lặp lại. Thử nghiệm desktop và mobile trước khi bật quy tắc. Nếu mobile tải thừa đáng kể, chỉ ưu tiên ở desktop bằng cơ chế có điều kiện đã kiểm chứng không tải trùng. Kiểm tra digest FPC nếu thay file theme.

## 4. Poster — chưa chứng minh tiết kiệm trên Chrome

Trên /media-case, ba cặp xen kẽ tắt/bật, mỗi lượt một context Chrome 390 × 844. Trước cuộn 950 ms sau load đều 0 request poster, sau cuộn gần 650 ms đều 1. TaskDuration trước cuộn lần lượt 93/104/80 ms khi tắt và 98/116/115 ms khi bật. Mẫu nhỏ gồm toàn trang, không thể quy chênh lệch riêng cho JS poster. [Observer](../../cms/admin/src/public-blocks/media.js#L6) cùng tồn tại với loading lazy native.

Giữ tùy chọn và mặc định tắt. Bổ sung phép đo A/B cùng binary trên Chrome, Firefox, WebKit, đếm HTTP riêng với data URL, kiểm tra phát sớm và poster lỗi. Chỉ sửa JS khi có bằng chứng tải trùng hoặc chi phí đáng kể. Không tự thay lựa chọn trên Playground.

## 5. Diagnostics — phân biệt file gốc với tài nguyên trình duyệt chọn

[Storage](../../cms/crates/opendash-engine/src/storage/media_inventory.rs#L34) trả byte_size gốc. [Admin](../../cms/admin/src/features/system/MediaInventory.tsx#L110) so sánh >300000 và đã có chú thích nguồn. Trên Chrome mobile, so POST media-info theo img.src với currentSrc và Resource Timing encodedBodySize sau khi ảnh tải.

| Ảnh | Bản gốc trong thư viện | WebP medium được chọn |
|---|---:|---:|
| bench0.jpg | 129.873 B | 73.420 B |
| stripe.png tổng hợp 1200 × 700 | 1.947.840 B | 17.476 B |

Đề xuất đổi cảnh báo và bộ lọc thành “Ảnh gốc trên 300 KB”, hiển thị riêng kích thước biến thể nếu có metadata đã xác minh. Thiếu dữ liệu thì để trống có giải thích. Không tự tải ảnh hay thực thi HTML trong Admin. Chỉ phiên đo trình duyệt riêng mới báo số byte thực của một viewport. Giữ test biên 299999, 300000, 300001.

## 6. Warmup — tái hiện khi có ghi đồng thời

Ba lượt tạo draft rồi publish với home_updated đều tạo đủ hai trang dù sitemap có ghi. Ca kiểm soát tách biệt dùng auto warm sau clear. Thêm một bảng thử nghiệm độc lập trong SQLite tạm, dùng kết nối thứ hai tăng một số nguyên và commit mỗi khoảng 10 ms trong cửa sổ 2,7 giây. Không thao tác dữ liệu thật.

| Lần | Ghi xen kẽ | Kết quả job | Guest status |
|---|---:|---|---|
| 1 | 0 | created | cached |
| 2 | 102 | skipped, dynamic | not_cached |
| 3 | 0 | created | cached |

[Worker](../../cms/crates/opendash-server/src/routes/public_content/warm.rs#L190) đã chờ sitemap trước dispatch. [Kiểm tra freshness](../../cms/crates/opendash-server/src/routes/public_content/page_cache.rs#L226) loại kết quả khi generation đổi. Không có bằng chứng sitemap bình thường luôn làm warm thất bại.

Đề xuất ghi nhận riêng generation_changed cho job, không bỏ kiểm tra trước publish. Nếu duyệt thay quy tắc không retry của V1.1, chỉ auto warm được thử lại một lần sau khoảng yên, với snapshot mới và trong ngân sách thời gian cũ. Hủy khi đổi epoch, có job mới, disable, shutdown hoặc restore. Không retry dynamic do nội dung, không cộng bộ đếm khách. Test ghi liên tục phải dừng hữu hạn và không phục vụ bản cũ.

## Thứ tự đề nghị

1. Sửa theme Gốm ở nguồn riêng. Trong CMS ưu tiên sửa nhãn Diagnostics và lý do bypass.
2. Thử Smart với danh sách nổi bật, đo lại LCP, số request và dung lượng trước cuộn. Phân biệt lỗi warm do ghi xen kẽ và quyết định retry theo kết quả.
3. Đo poster đa trình duyệt. Để việc mở rộng phạm vi FPC và đo tài nguyên trực tiếp trong trình duyệt cho V1.2.

Đây là đề xuất trước khi chốt spec. Chưa có thay đổi schema, API, tính năng hoặc cấu hình vận hành.
