# Goldfish Annotated Review Report

Status: resolved

**Target:** [Performance V1.1.1](../../designs/performance-v1-1-1.md) · L1–128 tại `5bdd1416` · 22/12/2026

Owner yêu cầu tự tiếp nhận toàn bộ đề xuất. Ba reviewer độc lập mỗi vòng. Mỗi mục dưới đây được chấp nhận và áp dụng trong `c932fe2e`. Mười nhận xét được gom thành sáu vấn đề. Số dòng tham chiếu bản được review.

## Prioritized Findings & AI Suggestions

### B1 · Blocker · codebase_details · L42–44

Danh sách blocker phẳng làm sai thứ tự kiểm tra và có thể biến lỗi observe thành lỗi mất kết nối. Giữ chuỗi kiểm tra của S/routes/settings/performance.rs và E/page_cache/policy.rs. Tách thứ tự hiển thị, phân biệt 200 có check_failed với 503 config_unavailable và kiểm nhiều nguyên nhân đồng thời.

### M1 · Major · design_critic, codebase_details, implementation_readiness · L64–68, L113

Stamp cũ trước render và từ chối sau render cùng có thể thành dynamic. Chỉ thử lại khi Visit::finish có candidate hợp lệ và freshness cuối chứng minh generation đổi. Ca hai đích ghi rõ home render hai lần, updated bỏ qua trước render, chỉ khóa home mới được lưu, done=2.

### M2 · Major · design_critic · L58–60, L126

Dùng ảnh trong markup có thể tải bản gốc hoặc gửi request ngoài ý muốn. Chỉ dùng thumb từ public_info đã kiểm tra, còn lại dùng placeholder. Kiểm network cả khi cuộn.

### M3 · Major · implementation_readiness, codebase_details · L91–119

Danh sách thư mục bỏ sót nơi xử lý Analyze và vòng lặp. Ghi rõ tạo/sửa từng file, module kiểm thử, bản dịch và đầu ra. Bổ sung PerformanceDiagnostics.tsx, loop_engine.rs và nhánh render part.

### N1 · Nit · design_critic, implementation_readiness · L127

Cold browser vẫn có thể gặp HIT. Chỉ so cặp MISS/MISS, kiểm HTML mỗi lượt, chạy bù nếu lệch. Tách ngưỡng mobile cho số request và byte.

### N2 · Nit · codebase_details · L52, L99

fallback và cover_attrs không đi qua apply. Loại fallback khỏi quy tắc nâng mới và kiểm override low cho cả hai nhánh.

## Vòng hai

Ba reviewer mới kiểm riêng diff `5bdd1416..c932fe2e` theo các vai trò có Blocker hoặc Major ở vòng một.

| Vai trò | Đã xác nhận xử lý | Phát hiện mới |
|---|---|---|
| design_critic | M1, M2, N1 | 0 |
| codebase_details | B1, M1, M3, N2 | 0 |
| implementation_readiness | M1, M3, N1 | 0 |

Đã đóng toàn bộ góp ý. Kết quả chỉ đánh giá đặc tả. Việc duyệt spec, triển khai và kiểm chứng sản phẩm thuộc các bước sau.
