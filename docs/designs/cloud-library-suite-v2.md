# Cloud Library Suite V2 — Uncropped Canvas Previews, MCP/REST API v1 Composition & Studio-to-Cloud Exporter

- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner directed executing all three streams in parallel via `/swarm` on 2026-12-07 (`"/swarm Triển khai song song cho Cloud Library: (1) Sửa triệt để lỗi cắt ảnh preview + chụp lại 52 ảnh .webp qua layout canvas + cuộn dọc modal + mặc định full-width khi tạo draft page; (2) Mở MCP tools + REST API /api/v1/cloud-library* + nâng cấp builder/compose ghép từ cloud:<slug>; (3) Làm Studio-to-Cloud Exporter (UI + CLI). Giữ nguyên orion-opendash-commerce-core, kiểm chứng đủ Tầng 1 và dừng ở cổng duyệt PR trước khi merge."`).
- **Scope:** Uncropped Canvas Preview Capture & Scrollable Modal UX, Default `full-width` Page Layout on Cloud Draft Page Import, Bearer REST API `/api/v1/cloud-library*` & MCP `list_cloud_templates` / `import_cloud_template` + Multi-Source `builder/compose` (`cloud:<slug>` / `pattern:<slug>`), and Studio-to-Cloud ZIP Exporter + CLI (`opendash cloud-library export`)
- **Author:** Orion / Coordinator
- **Created:** 2026-12-07
- **Baseline:** `61dc8a9bf`
- **Goldfish Review:** Architecture & Contract Alignment Verified (Coordinator audit against `CORE_FOUNDATION.md`, `M8_WRITER_INVENTORY.md`, `ADMIN_UI_STYLE_A.md` · `0` Blocker / `0` Major · `0` new external crates · `0` SQL migrations)
- **Related Specs & ADRs:** [Cloud Template Library](cloud-template-library.md), [Full-Stack Remote Website Builder over MCP/API v1](remote-website-builder-mcp-and-skills.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [M8 Writer & Recovery Inventory](../contracts/M8_WRITER_INVENTORY.md), [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md)
- **Migrations:** `0`
- **New Dependencies:** `0` *(reuses existing `zip`, `sha2`, `reqwest`, `axum`, `AdminButton`, `requestBlob`)*
- **Feature Branch:** `feat/cloud-library-suite`

---

## Overview

Sau khi phát hành 26 mẫu Cloud Library V2, kiểm tra trực tiếp cho thấy ba điểm nghẽn chính:
1. Ảnh preview `.webp` hiện bị cắt cứng `800px` / `620px` và chụp qua `page.html` mặc định (lặp `<h1>`, bó hẹp `max-w-5xl`, `.od-prose` làm mất chữ nút CTA); đồng thời trang tạo từ **Create draft page** chưa chọn sẵn `full-width`.
2. Endpoint Cloud Library hiện mới phục vụ Admin session cookie, chưa mở qua REST `/api/v1/*`, `/mcp`, hoặc phép ghép `builder/compose` trực tiếp từ `cloud:<slug>`.
3. Chưa có trình xuất từ **My Patterns / Page Builder** sang gói `CloudTemplatePackageV1` (`.zip` kèm `"$media:<key>"`) phục vụ đóng gói mẫu nhanh trên Studio và CLI.

Đợt nâng cấp này chia làm 4 lát cắt nội bộ (`S01`–`S04`) không thay đổi `sqlite_schema` (`0` migration, `0` dependency mới).

---

## Non-Goals

- Không tạo bảng SQLite mới hoặc thay đổi `CloudLibraryV1` schema theo hướng phá vỡ tương thích ngược.
- Không giữ `MutationLease` (`admit_mutation`) trong suốt quá trình HTTP fetch Cloud hoặc `decode_image` / đọc file ảnh.
- Không sửa `main` hoặc worktree `orion-opendash-commerce-core`.

---

## Open Questions

Không có câu hỏi mở — Owner đã chốt phạm vi đầy đủ cả 3 luồng qua lệnh `/swarm` ngày 2026-12-07.

---

## Detailed Implementation Plan

### Slice S01 - Uncropped Canvas Previews, Scrollable Preview Modal & Default `full-width` Draft Page

- **Goal:** Sửa script chụp preview dùng layout `canvas` không cắt ngang nội dung, chụp lại đủ 52 ảnh `.webp`, đổi khung Card/Modal hỗ trợ `object-top` + cuộn dọc mượt, và tự chọn `full-width` cho `create_draft_page`.
- **Dependencies:** `61dc8a9bf`.
- **File Ownership:**
  - *Modify:* `cms/crates/opendash-engine/src/storage/cloud_library/{mod.rs,commit.rs}`, `cms/scripts/capture-cloud-library-previews.py`, `cms/admin/src/features/cloud-library/{CloudLibraryBrowser.tsx,CloudTemplatePreviewModal.tsx}`, `cms/examples/themes/opendashcms-theme/assets/style.css`, `cms/cloud-library/previews/*.webp`.
- **Acceptance Criteria:**
  1. `preflight_cloud_import` chấp nhận `requested_page_layout: Option<&str>` kiểm chứng theo active theme `page_layouts` (`full_width` mặc định nếu theme khai báo, `full-width` fallback nếu chỉ có hyphen, else `None`, `422` nếu layout chỉ định không tồn tại).
  2. `capture-cloud-library-previews.py` chụp `full_page=True` trên `page_layout_key: "canvas"`, scale giữ tỷ lệ chuẩn không cắt mất card/CTA hay lặp `<h1>`, tái tạo toàn bộ 52 `.webp` và pass `build-cloud-library.py --check`.
  3. Card ngoài dùng `aspect-[16/10] object-cover object-top`; Preview Modal (`CloudTemplatePreviewModal.tsx` & `/templates` `.odc-cloud-dialog-frame`) cuộn dọc mượt và reset scroll khi đổi mẫu/viewport.
- **Rollback:** Hoàn tác các file preview script, engine preflight, CSS/Admin modal và 52 ảnh `.webp`.

### Slice S02 - REST API `/api/v1/cloud-library*`, MCP Tools & Multi-Source `builder/compose`

- **Goal:** Chia sẻ pipeline Cloud Library cho Bearer API v1, MCP HTTP/stdio và phép ghép `builder/compose` nhận `cloud:<slug>` & `pattern:<slug_or_id>`.
- **Dependencies:** `S01` (`CloudImportPreflight` signature).
- **File Ownership:**
  - *Create:* `cms/crates/opendash-server/src/routes/cloud_library/service.rs`, `cms/crates/opendash-server/src/routes/api_v1/cloud_library.rs`, `cms/crates/opendash-server/tests/builder/cloud_library_api_mcp.rs`.
  - *Modify:* `cms/crates/opendash-server/src/routes/cloud_library/{mod.rs,import.rs}`, `cms/crates/opendash-server/src/routes/api_v1/{mod.rs,builder.rs,openapi.rs}`, `cms/crates/opendash-server/src/routes/mcp_http/{mod.rs,dispatch.rs,tools_content.rs,tools_design.rs}`, `cms/crates/opendash-server/tests/builder.rs`, `docs/contracts/M8_WRITER_INVENTORY.md`.
- **Acceptance Criteria:**
  1. `/api/v1/cloud-library` (`GET`, `content:read`) và `/api/v1/cloud-library/import` (`POST`, direct `require_api_scope_for_mutation` + `MediaWrite` khi có media) ghi Bearer audit sạch sẽ và không giữ `MutationLease` qua HTTP fetch/decode.
  2. `POST /api/v1/entries/{type_key}/{id}/builder/compose` & MCP `compose_page_from_patterns` hỗ trợ đồng thời theme patterns, `cloud:<slug>`, và `pattern:<slug_or_id>`; acquire `admit_mutation()` chỉ quanh `save_entry_builder`.
  3. MCP `list_cloud_templates` & `import_cloud_template` hoạt động qua HTTP & stdio; integration tests trong `cloud_library_api_mcp.rs` pass 100%.
- **Rollback:** Gỡ routes `api_v1/cloud_library.rs`, MCP tools mới và khôi phục `builder.rs` / `routes/cloud_library/`.

### Slice S03 - Studio-to-Cloud Package Exporter (Core, Storage, CLI & Admin Patterns UI)

- **Goal:** Xây dựng trình xuất mẫu Studio (Pattern/Builder Page) sang gói `CloudTemplatePackageV1` (`.zip` + thư mục `items/` & `assets/`) với `$media:<key>` hợp chuẩn.
- **Dependencies:** `61dc8a9bf`.
- **File Ownership:**
  - *Create:* `cms/crates/opendash-core/src/cloud_library/export.rs`, `cms/crates/opendash-engine/src/storage/cloud_library_export.rs`, `cms/crates/opendash-server/src/{cli_cloud_library.rs,routes/cloud_library_export.rs}`, `cms/crates/opendash-server/tests/builder/cloud_library_exporter.rs`.
  - *Modify:* `cms/crates/opendash-core/src/cloud_library/mod.rs`, `cms/crates/opendash-engine/src/storage/mod.rs`, `cms/crates/opendash-server/src/{cli.rs,lib.rs,routes/mod.rs}`, `cms/admin/src/{api/cloudLibrary.ts,features/patterns/PatternsPage.tsx}`, `cms/l10n/{opendash.pot,vi.po}`, `cms/crates/opendash-server/tests/builder.rs`.
- **Acceptance Criteria:**
  1. `opendash-core::cloud_library::export` kiểm tra block hợp lệ và trích/ghi đè toàn bộ 64-hex `media_id` sang `"$media:<key>"` thuần Rust (`0` I/O/SQL).
  2. `GET /api/admin/cloud-library/export/{source_kind}/{id}` (`require_admin`) và `opendash cloud-library export` xuất `.zip`/folder hợp chuẩn `build-cloud-library.py`.
  3. Nút `Export Cloud ZIP` trên `PatternsPage.tsx` dùng `requestBlob` + Style A (`<AdminButton>`) và đạt `0` lỗi `check-i18n.mjs --strict`; unit + integration tests pass 100%.
- **Rollback:** Gỡ module export ở core/engine/server, route export, nút UI và test `cloud_library_exporter.rs`.

### Slice S04 - Unified Integration, 52 `.webp` Capture & Tier 1 Verification

- **Goal:** Tích hợp 3 luồng, build binary thống nhất, tái tạo 52 ảnh `.webp`, chạy QA trực quan + Chrome E2E + kiểm chứng toàn bộ Tầng 1 trước khi mở PR.
- **Dependencies:** `S01`–`S03`.
- **File Ownership:** Toàn bộ tích hợp trên `feat/cloud-library-suite` + cập nhật `docs/designs/{cloud-library-suite-v2.md,SITEMAP.md}`.
- **Acceptance Criteria:**
  1. `capture-cloud-library-previews.py` chạy sạch 26/26 mẫu (52 `.webp`) và `build-cloud-library.py --check` PASS.
  2. Toàn bộ cổng Tầng 1 (`check-tier1-fast.py` + `--self-test`, Admin `typecheck`/`build`/`test:nav`, `run-tests.py --changed`, `cloud_template_library_e2e.py`, `git diff --check`) PASS.
- **Rollback:** Đóng PR / xóa worktree `orion-cloud-library-suite`.

---

### Verification Plan

#### Tầng 0 (Giữa các Slice trung gian)
```bash
python3 cms/scripts/run-tests.py --check
npm --prefix cms/admin run typecheck
```

#### Tầng 1 (Cuối tính năng trước Bước 6 báo cáo Owner)
```bash
python3 cms/scripts/check-tier1-fast.py && python3 cms/scripts/check-tier1-fast.py --self-test
python3 cms/scripts/build-cloud-library.py --source-dir cms/cloud-library --self-test --check
npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build
node cms/admin/scripts/test-admin-navigation.mjs
python3 cms/scripts/run-tests.py --changed
"/Users/thientran/Local Sites/opendash-workspace/.venv-e2e/bin/python" cms/scripts/cloud_template_library_e2e.py
git diff --check
```

#### Tầng 2 (Theo đợt release)
- `python3 cms/scripts/run-tests.py --group all --release` — `NOT RUN` *(lưu lịch chạy gom theo đợt release per `AGENTS.md`)*.

---

## Verification Log (Tier 1)

- **Static & Hygiene Gates:** `check-tier1-fast.py` (`14/14 PASS`, gồm `check-standards.py` + `--self-test`, `check-plans.py` + `--self-test`, `check-agent-artifacts.py`, `bump-version.py --self-test`, `run-tests.py --self-test`, `worktree.py --self-test`, `pack-plugin.py --verify` + `--self-test`, `cargo fmt --all --check`, `check-i18n.mjs --strict`, `opendash-sdk/test.mjs`, `git diff --check`) + `check-tier1-fast.py --self-test` (`3/3 OK`).
- **Cloud Library Asset & Feed Validation:** `capture-cloud-library-previews.py` chụp lại trọn bộ **52 `.webp` previews** (`canvas` layout `full_page=True`, không cắt card/CTA; 6 full-page templates tái chụp với trần chiều cao mở rộng `desk_max_src_h=8400` / `mob_max_src_h=14000`), `build-cloud-library.py --self-test --check` (`26 templates validated` PASS).
- **Admin Build & Nav:** `npm --prefix cms/admin run typecheck`, `npm --prefix cms/admin run build` (`394 modules`), `node cms/admin/scripts/test-admin-navigation.mjs` (`8/8 PASS`).
- **Chrome Playwright E2E (`cloud_template_library_e2e.py`):** PASS (public `/templates`, Admin `#/patterns/cloud`, mặc định `page_layout_key == "full_width"` khi `create_draft_page`, chèn mẫu trong Studio + tải ảnh sideloaded, nút `Export Cloud ZIP` trên `#/patterns` & xác thực archive `items/<slug>.json` hợp chuẩn `CloudTemplatePackageV1`).
- **Rust Workspace (`run-tests.py --changed`, `cargo nextest`):** **`1,092 passed; 0 failed; 3 skipped`** trên 21 binaries (`569.65s` / `598.5s` tổng).
- **Visual QA Follow-up Note (Out of Scope / Pre-existing Core Block Token):** `cta-launch-countdown.webp` (và phần footer CTA trong `saas-landing-starter.webp`) có nút `variant: contrast` / `outline` nền tối bị thiếu tương phản trên token của `core/banner` (`opendashcms-theme` / builtin `core/button`); giữ nguyên phạm vi không sửa renderer lõi trong PR này.
