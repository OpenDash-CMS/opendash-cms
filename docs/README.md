# OpenDash — Mục lục Tài liệu (`docs/`)

Người dùng mới có thể [tạo website đầu tiên](../README.vi.md). Xem [lộ trình](ROADMAP.md) và [hướng dẫn đóng góp](../CONTRIBUTING.md).

Tài liệu kỹ thuật của OpenDash nằm tại `docs/` ở gốc workspace, độc lập với mã nguồn trong [`cms/`](../cms/README.md). Đọc [README gốc](../README.md) để biết cách chạy ứng dụng và kiểm chứng trên máy phát triển.

## Quy trình Thiết kế & Phát triển Chuẩn: EGM (Elephant-Goldfish Model)

Từ ngày **20/11/2026**, OpenDash áp dụng quy trình **EGM (Elephant soạn spec → Goldfish review độc lập → Chủ dự án duyệt → Code & Verify → Drift Report)** thay thế hoàn toàn quy trình G0–G5 cũ:

1. **Nạp ngữ cảnh dự án (`Elephant`):** Đọc skill [`.agents/skills/opendash-elephant/SKILL.md`](../.agents/skills/opendash-elephant/SKILL.md) cùng các tài liệu nền tảng trong `product/`, `architecture/` và `contracts/`.
2. **Khám phá & Soạn thảo Spec (`/egm-brainstorm` → `/egm-draft`):** Soạn đặc tả thiết kế kỹ thuật (gồm kiến trúc + `## Detailed Implementation Plan`) tại [`docs/designs/<feature>.md`](designs/README.md) và đăng ký vào [`docs/designs/SITEMAP.md`](designs/SITEMAP.md).
3. **Review Độc lập bằng Goldfish (`/egm-review` / `/egm-review-loop` + `/egm-resolve`):** Các subagent Goldfish trong ngữ cảnh mới kiểm tra spec đối chiếu với code thật trong `cms/` và các hợp đồng trong `contracts/` trước khi chủ dự án duyệt.
4. **Triển khai & Kiểm chứng (`Implement & Verify`):** Theo [quy trình 7 bước hiện hành](designs/README.md): giữa các Slice chỉ chạy Tầng 0; gom build/test Tầng 1 và drift-check ở cuối tính năng, trước khi Owner chốt merge. Sau sửa lỗi hoặc sync `main`, kiểm chứng lại phần bị ảnh hưởng; lưu SHA, kết quả và giới hạn vào [`docs/verification/`](verification/README.md). Tầng 2 chạy theo đợt; `--group all --release` chỉ chạy Rust tests, Admin/E2E được ghi riêng theo phạm vi nghiệm thu.
5. **Kiểm tra Độ lệch (`/egm-drift-report`):** Đối chiếu tài liệu với code thật ngay cuối Bước 5 trên feature worktree; rà tổng hợp trước đợt release. Các bước tóm tắt ở đây không thay thế hai cổng Owner duyệt thiết kế và chốt merge trong quy trình 7 bước.

## Nguồn Quyết định và Thứ tự Ưu tiên

1. Chỉ đạo mới nhất của chủ dự án.
2. [Yêu cầu sản phẩm V1](product/PRODUCT_REQUIREMENTS.md) — phạm vi sản phẩm và ràng buộc nghiệp vụ đã xác nhận.
3. [Bộ khung lõi & Quy chuẩn code](contracts/CORE_FOUNDATION.md), [Unified Field Schema](contracts/UNIFIED_FIELD_SCHEMA.md), [Plugin ABI](contracts/PLUGIN_ABI.md) và [Writer & Recovery Inventory](contracts/M8_WRITER_INVENTORY.md) — các bất biến phân tầng, Base APIs, hệ kiểu trường thống nhất dùng chung (Content · Options · Studio), sandbox Wasmi và khóa bảo trì `SiteCoordinator`.
4. [Design Sitemap (`docs/designs/SITEMAP.md`)](designs/SITEMAP.md) — danh mục các đặc tả thiết kế EGM và các hợp đồng nền tảng (`0001_v1_baseline.sql` và `0002_commerce_wave3_wishlist_flash_sales.sql`; hợp đồng M5–M8 & tháng 11/2026 đã chuyển vào [`archive/contracts/`](archive/contracts/M5_THEME_TEMPLATES.md)).
5. [Tech stack](architecture/TECH_STACK.md) và [Kiến trúc CMS](architecture/CMS_ARCHITECTURE.md) — cấu trúc workspace 7 crate (`opendash-core`, `opendash-embedded-assets`, `opendash-migrations`, `opendash-template-sec`, `opendash-engine`, `opendash-server`, `opendash-plugin-sdk`) + React Admin.

## Demo và preview vận hành

- [Theme mặc định cài sẵn (`opendash-starter` `v3.0.0` & `opendash-storefront` `v1.1.0`)](designs/builtin-starter-and-storefront-themes.md): nhúng & cài sẵn cả hai theme 100%-core-block vào single binary (`opendash-starter` active mặc định, `opendash-storefront` cài sẵn không tự kích hoạt, zero tự đổ dữ liệu mẫu); từ `v0.3.0`, `python3 dev.py` chạy trực tiếp site trống dùng built-in `opendash-starter` & `opendash-storefront` (các thư mục ví dụ trùng lặp ở `cms/examples/themes/opendash-{starter,storefront}-theme/` đã hợp nhất về `cms/crates/opendash-server/src/builtin_themes/`). *(Lịch sử thiết kế cũ: [opendash-starter-theme-and-blog-demo.md](designs/opendash-starter-theme-and-blog-demo.md), PR #645)*
- [Cloud Template Library Publishing Runbook](operations/cloud-library-publishing.md): đóng gói, tái tạo preview `.webp` từ CMS thật (`capture-cloud-library-previews.py`), phát hành nguyên tử `/cloud-library/v1/*` trên single binary và rollback an toàn (nguồn template lưu tại repo riêng `OpenDash-CMS/opendash-templates`).
- [Demo live theo main](operations/live-main-demo.md): chạy trực tiếp `cms/target/debug/opendash` từ `opendash-workspace/repos/opendash-cms` (`main`), cổng `18766`, tunnel và cập nhật thủ công bởi Owner. Không dùng feature worktree để chạy đè demo này.
- [Official Updates Feed Publishing Runbook](operations/updates-feed-publishing.md): ký số Ed25519 và phát hành kho cập nhật `/updates/v1/*` trên single binary.
- [Self-Hosting, Install, Upgrade & Rollback Runbook](operations/self-hosting.md): hướng dẫn cài đặt 1 lệnh cho Linux VPS (`systemd` + Caddy/Nginx), Docker Distroless + Compose, macOS/Windows CLI (`init`/`doctor`/`healthcheck`), nâng cấp copy-first và rollback an toàn.

## Cấu trúc Thư mục `docs/`

| Mục đích | Vị trí | Quy ước |
| --- | --- | --- |
| **Đặc tả thiết kế tính năng (EGM)** | [`designs/`](designs/README.md) · [**`SITEMAP.md`**](designs/SITEMAP.md) | Mỗi tính năng 1 file spec hoàn chỉnh (`FeatureRange` + `Detailed Implementation Plan`); đăng ký trong `SITEMAP.md` |
| **Phạm vi và hành vi sản phẩm** | [`product/`](product/PRODUCT_REQUIREMENTS.md) — [PRODUCT_REQUIREMENTS](product/PRODUCT_REQUIREMENTS.md) · [Admin Navigation & Edit Screen](product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md) | Ràng buộc sản phẩm cốt lõi đã xác nhận bởi chủ dự án |
| **Kiến trúc và lựa chọn stack** | [`architecture/`](architecture/CMS_ARCHITECTURE.md) — [CMS_ARCHITECTURE](architecture/CMS_ARCHITECTURE.md) · [TECH_STACK](architecture/TECH_STACK.md) | Ranh giới crate, `SitePaths`, luồng dữ liệu và các thư viện đã pin |
| **Hợp đồng kỹ thuật (Contracts)** | [`contracts/`](contracts/CORE_FOUNDATION.md) — [Core Foundation](contracts/CORE_FOUNDATION.md) · [Admin UI Style A](contracts/ADMIN_UI_STYLE_A.md) · [Unified Field Schema](contracts/UNIFIED_FIELD_SCHEMA.md) · [Plugin ABI](contracts/PLUGIN_ABI.md) · [Writer Inventory](contracts/M8_WRITER_INVENTORY.md) | Hợp đồng kỹ thuật và bất biến hệ thống; dùng làm `GoldfishContext` khi review spec và kiểm tra drift *(các snapshot G2 M5–M8 và hợp đồng tháng 11/2026 đã chuyển vào [`archive/contracts/`](archive/contracts/M5_THEME_TEMPLATES.md): [Admin Nav & Single Edit](archive/contracts/ADMIN_NAVIGATION_AND_SINGLE_EDIT.md) · [Admin Review 2026-11](archive/contracts/ADMIN_REVIEW_2026_11.md) · [Content Foundation 2026-11](archive/contracts/CONTENT_FOUNDATION_2026_11.md))* |
| **Quyết định kiến trúc (ADR)** | [`decisions/`](decisions/ADR-0001-workspace-layout.md) (`ADR-0001` đến `ADR-0023`) | Hồ sơ các quyết định kiến trúc đã chốt qua các giai đoạn phát triển |
| **Bằng chứng thực thi** | [`verification/`](verification/README.md) | Kết quả build, test, smoke/E2E và audit thực chạy kèm SHA và môi trường |
| **Hồ sơ lịch sử** | [`archive/`](archive/README.md) | Trỏ tới lịch sử kế hoạch G0–G5, nghiên cứu cũ và báo cáo drift trong Git |

Sau khi cập nhật tài liệu trong `docs/`, luôn chạy:

```sh
python3 cms/scripts/check-plans.py
python3 cms/scripts/check-plans.py --self-test
git diff --check
```

- [Storage layout migration (đã lưu trữ)](archive/operations/storage-layout-migration.md): hồ sơ lịch sử chuyển đổi từ Format 1 sang thư mục gói trực tiếp & media theo lịch.
