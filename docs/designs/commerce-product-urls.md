# Commerce — Gom truy vấn URL sản phẩm

**Status:** Approved

**Approved By:** Owner

**Approval Evidence:** 2026-12-13, “Duyệt cả 4 đề xuất và triển khai” sau #759.

**Goldfish Review:** design_critic và implementation_readiness, 1 vòng, 3 Major và 2 Nit gộp thành 4 đề xuất đã duyệt.

**Date:** 2026-12-13

## Mục tiêu

Giảm SQL khi dựng danh sách sản phẩm, kể cả related-products và product-card có cây layout. Đo trên 26 sản phẩm của commerce_theme_baseline bằng bộ đếm sự kiện sqlx::query quanh hydrate_commerce_blocks_in_conn. Trước thay đổi đo 20 câu cho 4 thẻ và 60 cho 24 thẻ, bằng nhau khi phẳng và lồng stack. Vòng lặp tra trạng thái public và permalink theo từng ID tạo 2N truy vấn.

## Lựa chọn

Giữ vòng lặp làm đường chính tốn 2N. SQL mới riêng cho Commerce sẽ lặp điều kiện công khai và locale của SEO. Trả map rỗng khi lô lỗi sẽ làm mất cả URL hợp lệ. Dùng helper SEO theo lô và giữ đường dự phòng từng ID.

## Hợp đồng

- Dùng cùng kết nối đọc và helper SEO resolve_public_entry_paths_by_entry_ids_in_conn (storage/seo/view_context/resolve_public_entry_path_in_tx.rs L24–69). Đọc theo lô tối đa 500 ID, không có ID thì không truy vấn. Chuyển kết quả sang HashMap hiện tại. Không dùng locale của request thay locale bản ghi. Không thêm cache, SQL, migration, API hoặc quyền.
- Giữ điều kiện published, không trash, CPT public đang hoạt động, locale bật hợp lệ và claim entry khớp ID cùng locale. Đối chiếu hàm đơn L4–22 và canonical_entry_path_in_tx trong storage/permalinks/path_builders.rs. Không tự ghép URL. Thiếu claim hay không công khai thì không có URL. Giữ thứ tự sản phẩm và ID trùng từ danh sách nguồn.
- Khi lỗi truy vấn lô, giữ hành vi best effort bằng cách quay về helper cũ tra từng ID, bỏ qua ID lỗi. Helper trả Err làm mất cả lô thành công trước đó. Chạy lại toàn bộ đầu vào, tối đa số lô đã thử cộng 2N truy vấn. Không đổi các caller ngoài Commerce hay cơ chế facet, giỏ hàng, chọn SKU và phân trang.

## Detailed Implementation Plan

### Slice S01 — Đổi helper dùng chung và kiểm chứng

- **Dependencies:** #756, #757, #759 đã nhập main. Engine dùng helper SEO hiện hành, không thêm dependency.
- **File Ownership:** cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs L166–179 và tests trong cms/crates/opendash-engine/src/storage/commerce/storefront_enrich/url_tests.rs, khai báo #[cfg(test)] mod url_tests ở module cha. Đối chiếu storage/commerce/storefront.rs L208–225, related.rs và storefront_hydration.rs L338–459. Ghi kết quả tại docs/verification/2026-12-13-commerce-product-urls.md.
- **Acceptance Criteria:** URL trả về bằng helper cũ cho từng ID. Một lô cho 1–500 ID, hai lô cho 501 ID. Tổng dự kiến 13 truy vấn cả 4 và 24 thẻ trên cùng fixture. Không tăng SQL theo node. Không công khai nội dung ẩn.
- **Rollback:** Revert commit thay helper và test. Không cần chuyển đổi dữ liệu.

### Verification Plan

- Test đối chiếu helper đơn và lô với đầu vào rỗng, trùng, ID thiếu, ID 501, thiếu claim, draft, trash, CPT ẩn hoặc tắt, locale phụ tắt và bật, claim sai locale. Trong SQLite bộ nhớ, tạo CPT có definition_json hỏng ở lô thứ hai để json_extract báo lỗi. Xác nhận helper lô trả Err, đường dự phòng vẫn giữ URL hợp lệ ở cả hai lô và bỏ ID lỗi, ID ẩn.
- Ghi mã đo và lệnh tái hiện trong docs/verification/2026-12-13-commerce-product-urls.md. Dùng subscriber chỉ đếm sqlx::query trên kết nối riêng, đặt lại trước từng lời gọi. Đo helper SEO với 0/1/500/501 phần tử đầu vào trước loại trùng, chờ 0/1/1/2 truy vấn. Đo riêng hydrate_commerce_blocks_in_conn dự kiến 13 câu.
- Chạy check-tier1-fast.py, run-tests.py --changed, git diff --check và E2E commerce_theme_baseline --context --attributes trên site tạm. Kiểm tra URL, related, preview và public. Đo truy vấn trước/sau trên cùng fixture 4/24 thẻ, phẳng và lồng stack, ghi SHA và phạm vi. Không thay binary main.
