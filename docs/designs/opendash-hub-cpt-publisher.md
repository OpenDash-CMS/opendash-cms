# Official OpenDash Hub CPTs & Admin Feed Publisher (`cloud_template`, `theme_package`, `plugin_package`, `core_release`)

- **Status:** Implemented
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt", 2026-12-07)
- **Implemented Commit:** `3b53ac2ea` *(merged `origin/main` `5aad10c9f` at `b5f46751e`)*
- **Author:** Orion / Elephant
- **Created:** 2026-12-07
- **Baseline SHA:** `5cb36a50f`
- **Goldfish Review:** Round 1 (`egm-design`, `egm-codebase-details`, `egm-structural`) · Resolved all Blocker/Major/Minor findings at `5cb36a50f`
- **Scope:** Zero-CLI Hub Content Management on `opendashcms.com` via 4 Theme-Declared CPTs (`cloud_template`, `theme_package`, `plugin_package`, `core_release`), Private Hub `.zip` Storage Vault, Backup/Restore `BackupFileKind` Parity, Lock-Safe & Generation-Pointer `CloudLibraryV1` & `UpdatesV1` Feed Materializers, and Browser-Side WebCrypto Ed25519 Signing (`#/tools/hub-publisher`)
- **Related Contracts & Specs:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [M8 Writer & Recovery Inventory](../contracts/M8_WRITER_INVENTORY.md), [Unified Field Schema V1](../contracts/UNIFIED_FIELD_SCHEMA.md), [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md), [Official Update Center](official-update-center.md), [Cloud Template Library](cloud-template-library.md), [Cloud Library Suite V2](cloud-library-suite-v2.md)
- **Migrations:** `0` *(không thay đổi `sqlite_schema`; CPT/Taxonomy/Field Group khai báo qua `opendashcms-theme/theme.json`, trạng thái publisher lưu tại `site_global_option_values` của `0048_global_site_options.sql`, và audit ghi vào `activity_logs`)*
- **New Dependencies:** `0` *(tái sử dụng `zip`, `sha2`, `ring`, `opendash-core::{cloud_library, updates}`, WebCrypto `Ed25519` thuần trình duyệt, `AdminButton`/`AdminTabs`/`ModalDialog` Style A; `opendash-core` giữ nguyên chỉ `{serde, serde_json, url}`)*
- **Feature Branch:** `feat/opendash-hub-cpt-publisher`

---

## Overview

Hiện tại các danh mục **Templates (`/templates`)**, **Themes**, **Plugins (`/plugins`)** và thông báo **Core Updates** trên `opendashcms.com` đang bị tách đôi giữa dữ liệu CMS (`showcase_item` trong DB) và các script CLI Python ngoại vi (`cms/scripts/build-cloud-library.py`, `cms/scripts/build-updates-feed.py`, `cms/scripts/opendashcms_site/seed.py`). Điều này khiến quản trị viên không thể tạo mới mẫu, đăng bản cập nhật `.zip` hay phát hành phiên bản Core trực tiếp trên giao diện Admin của OpenDash CMS.

Đặc tả này thống nhất toàn bộ quy trình vận hành `opendashcms.com` ngay trong OpenDash Admin theo mô hình **2 lớp: Quản trị CPT trong Studio/Admin → Kết xuất nguyên tử ra Feed tĩnh Zero-Proxy**, gồm 4 năng lực chính:

1. **4 CPT chuyên biệt thay thế `showcase_item` trong `opendashcms-theme`:** `cloud_template` (`/templates`), `theme_package` (`/theme-catalog` — tránh đụng prefix hệ thống `themes` của static theme assets), `plugin_package` (`/plugins`), và `core_release` (`/releases`, đồng thời cấp dữ liệu cho `/download` qua block `os-download-grid` và `/blog` Changelog).
2. **Cơ chế tạo mới / cập nhật trực tiếp không cần CLI:**
   - **Templates (`cloud_template`):** Thiết kế trực tiếp bằng **OpenDash Studio Builder** ngay trên entry đó, hoặc **Import Cloud ZIP** 1 chạm từ file `.zip` xuất bởi Studio (`Export Cloud ZIP`). Mọi thay đổi `cloud_template` hoặc taxonomy liên quan đều tự động kích hoạt worker gộp (coalescing worker) chuẩn hóa `"$media:<key>"` và kết xuất nguyên tử `<site_root>/cloud-library/v1/`.
   - **Theme / Plugin Releases:** Kéo-thả upload gói `.zip` (`<= 64 MiB` cho Theme, `<= 5 MiB` cho Plugin `manifest_schema == 4`) ngay trên Admin; backend giải nén & chạy `theme_draft` / `plugin_files` + `plugin_draft` trong `spawn_blocking` ngoài `MutationLease`, tự tính `zip_sha256` + `content_digest` đồng nhất 100% với client updater, lưu `.zip` vào `hub-vault/`, tự điền metadata và đẩy phiên bản cũ vào `release_history`.
3. **Kho lưu trữ `.zip` riêng tư + Feed Generation Pointer + Backup/Restore nguyên vẹn:** Tách `<site_root>/hub-vault/packages/{themes,plugins}/<zip_sha256>.zip` khỏi `uploads/`, phục vụ feed qua thư mục thế hệ bất biến (`releases/<gen_id>/`) trỏ bởi tệp `CURRENT` ghi nguyên tử (không rename đè file `.zip` đang stream trên Windows, rollback an toàn), và bổ sung `BackupFileKind::{HubVaultFile, PublishedFeedFile}` vào Backup/Restore.
4. **Ký số Ed25519 ngay trên Trình duyệt (`0` khóa bí mật trên VPS):** Màn hình **Utilities → Hub Publisher** (`#/tools/hub-publisher`, chỉ bật khi `hub_mode` active) cho phép chuẩn bị `UpdatesIndexV1`, xem Diff trực tiếp từ `JSON.parse(raw_index_json)`, chọn file `ed25519.pk8` để ký cục bộ bằng **WebCrypto `Ed25519`** (parse ASN.1 DER OID `1.3.101.112`, hỗ trợ cả PKCS#8 v2 từ `ring` lẫn PKCS#8 v1) và phát hành sau khi server kiểm tra lại khóa công khai + `sequence` + `hub-vault/`.

---

## The Problem

Qua kiểm chứng mã nguồn tại `5cb36a50f`, có **9 rào cản kỹ thuật** cần xử lý đồng bộ:

| Điểm nghẽn / Rủi ro | Vị trí mã nguồn tại `5cb36a50f` | Thiết kế giải quyết |
| :--- | :--- | :--- |
| **`themes` thuộc `RESERVED_SYSTEM_ROOTS`; `core_release` không thể dùng field `version`; boolean là `"boolean"`** | [`id.rs`](../../cms/crates/opendash-core/src/id.rs#L55-L82), [`definitions.rs`](../../cms/crates/opendash-core/src/content/roles/definitions.rs#L11-L33), [`field_schema/spec/types.rs`](../../cms/crates/opendash-core/src/field_schema/spec/types.rs#L90-L153) | Đặt `theme_package` dùng `rewrite_base: "theme-catalog"`; đổi field phiên bản trên `core_release` thành `release_version`; mọi field boolean dùng `"boolean"` và lồng `"public_exposure": "public"` trong `acl`. |
| **`MediaStore` giới hạn `8 MiB`; Backup/Restore bỏ sót vault/feed; `restore.rs` ép quyền `0600` & nhân đôi hardlink** | [`media/types.rs`](../../cms/crates/opendash-engine/src/media/types.rs#L31), [`backup.rs`](../../cms/crates/opendash-core/src/backup.rs#L161-L420), [`backup_manifest_v2.rs`](../../cms/crates/opendash-core/src/backup_manifest_v2.rs#L67-L111), [`restore.rs`](../../cms/crates/opendash-engine/src/restore.rs#L94-L276) | Lưu `.zip` (`0644` trong dir `0700`) tại `<site_root>/hub-vault/`; thêm `BackupFileKind::{HubVaultFile, PublishedFeedFile}` kèm giới hạn kích thước từng loại, lọc `.staging-*`/`.incoming-*`/dotfile, khôi phục quyền riêng cho vault vs `0644` + re-hardlink cho feed. |
| **Rename đè `updates/v1/` gây race stream Windows, cửa sổ crash `404`, và rollback hạ `sequence` phá client** | [`package_fs/fs_ops.rs`](../../cms/crates/opendash-engine/src/package_fs/fs_ops.rs#L1-L31), [`updates/public_feed.rs`](../../cms/crates/opendash-server/src/routes/updates/public_feed.rs#L244-L288), [`updates/service.rs`](../../cms/crates/opendash-engine/src/updates/service.rs#L278-L366) | Feed kết xuất vào thư mục bất biến `releases/<gen>/` và trỏ bởi tệp `CURRENT` qua `write_file_atomic` (fallback về root `v1/` nếu không có `CURRENT`). Rollback `cloud-library/v1` lật `CURRENT`; rollback `updates/v1` chuẩn bị lại manifest thế hệ cũ với `sequence = max_seen + 1` để ký lại hợp lệ. |
| **TOCTOU ký Ed25519 trên trình duyệt & lộ `test_pubkey_env` loopback** | [`updates/crypto.rs`](../../cms/crates/opendash-engine/src/updates/crypto.rs#L158-L276), [`updates-feed-publishing.md`](../operations/updates-feed-publishing.md#L22) | Route publish luôn lấy `base_url` từ `trusted_public_origin` / `OFFICIAL_UPDATES_DEFAULT_URL`, tắt `allow_loopback`/`test_pubkey` ở bản production, xác thực `sequence > min`, `generated_at <= now + 300s`, `expires_at >= now + 60s`, và đối chiếu từng vault `.zip` dưới khóa. |
| **Race giữa `MutationLease`, `begin_maintenance` (Backup), `vault/gc`, và out-of-order feed sync** | [`operations.rs`](../../cms/crates/opendash-engine/src/operations.rs#L254-L335), [`content.rs`](../../cms/crates/opendash-server/src/routes/content.rs#L127-L191) | Xử lý nặng ngoài lease nhưng **giữ `AdmittedMutation` + `HubFeedCoordinator` mutex** cho pha promote vault `.incoming-*` → `<sha256>.zip`, `updates/publish`, `rollback`, `vault/gc`, và coalescing worker `cloud_template` (nhận `maintenance_cancel_rx()`). |
| **Outer `DefaultBodyLimit::max(MAX_ZIP_BYTES)` (`64 KiB`) chặn route upload/import/publish** | [`app.rs`](../../cms/crates/opendash-server/src/app.rs#L342,L857), [`theme/types.rs`](../../cms/crates/opendash-engine/src/theme/types.rs#L27) | Gắn `.layer(DefaultBodyLimit::max(...))` tường minh cho `packages/upload` (`68 MiB`), `templates/import-zip` (`52 MiB`), `updates/publish` (`3 MiB`), và các route POST nhỏ; bọc giải nén/Wasm/JS bằng `spawn_blocking` + `Semaphore(2)`. |
| **Sót điểm gọi `cloud_template` (`api_v1`, `mcp`, `revisions`, `taxonomy`, `duplicate`, `empty_trash`)** | [`builder.rs`](../../cms/crates/opendash-server/src/routes/builder.rs#L430-L458), [`revisions_handlers.rs`](../../cms/crates/opendash-server/src/routes/revisions/revisions_handlers.rs#L169), [`taxonomy/terms.rs`](../../cms/crates/opendash-server/src/routes/taxonomy/terms.rs#L239-L327) | Bắn tín hiệu coalescing (`notify_cloud_feed_dirty`) sau mọi commit chạm `cloud_template` (bất kể `(was_published || is_published || deleted)`) hoặc term `template_category`/`template_collection`. |
| **`hub_mode` cache cứng lúc khởi động & không chặn `public_feed.rs`; `App.tsx` đụng trần `864/868` LOC** | [`config.rs`](../../cms/crates/opendash-engine/src/config.rs#L114-L120), [`auth.rs`](../../cms/crates/opendash-engine/src/auth.rs#L105-L115), [`loc-baseline.json`](../../cms/scripts/loc-baseline.json#L2), [`AdminShellMenu.tsx`](../../cms/admin/src/shell/AdminShellMenu.tsx#L62-L68,L372-L391) | Đánh giá `hub_mode` động qua atomic active-theme trên `AppState` (cập nhật khi đổi theme, fail-closed `404` cả `public_feed.rs` khi `OPENDASH_HUB_MODE=0`); gắn `hub_mode_enabled` vào `AuthResponse` (`types.ts` + `complete_cookie_session_login` + `auth_me`), giữ **`App.tsx` +0 LOC**. |
| **`od_query` 2 positional args lỗi & đụng slug `/templates` trong fixture/E2E** | [`args.rs`](../../cms/crates/opendash-engine/src/storage/template_queries/args.rs#L67-L84), [`blocks/os-download-grid/render.html`](../../cms/examples/themes/opendashcms-theme/blocks/os-download-grid/render.html), [`cloud_template_library_e2e.py`](../../cms/scripts/cloud_template_library_e2e.py#L85,L192), [`test_opendashcms_site_runner.py`](../../cms/scripts/test_opendashcms_site_runner.py#L38-L42) | Dùng `od_query("core_release", limit=1, sort="menu_order_asc")` trong `blocks/os-download-grid/render.html`; xóa `page:templates` & `showcase*`, `archive-template.html` dựng gallery `[data-cloud-card]` cho `/templates`, và cập nhật `cloud_template_library_e2e.py` dùng `/cloud-templates`. |

---

## Goals

1. **Một nguồn dữ liệu duy nhất cho Public Web lẫn Static Feed:** Quản lý mẫu, Theme, Plugin và bản Core phát hành bằng 4 CPT ngay trong Admin; xuất bản/chỉnh sửa tự động đồng bộ cả web SEO công khai lẫn feed tĩnh Zero-Proxy (`/cloud-library/v1/*`, `/updates/v1/*`).
2. **Bảo toàn 100% mô hình bảo mật Ed25519 ngoại tuyến:** Trình duyệt ký cục bộ qua WebCrypto `Ed25519`, không gửi khóa `ed25519.pk8` lên VPS; server kiểm tra chữ ký, mốc thời gian, `sequence` đơn điệu và `hub-vault/` trước khi kích hoạt feed.
3. **An toàn đồng thời (M8 Lease), bền bỉ Windows/POSIX & không phình to site thường:** Xử lý nặng ngoài `MutationLease`, đồng bộ feed/GC dưới `AdmittedMutation` + `HubFeedCoordinator` qua thư mục thế hệ `CURRENT` an toàn open-handle, ẩn tuyệt đối toàn bộ Hub UI & API khi `hub_mode == false`, `0` SQL migration mới.
4. **Sao lưu & di chuyển VPS 1 chạm:** Bảo toàn đầy đủ `hub-vault/`, `cloud-library/v1/` và `updates/v1/` qua `BackupFileKind` chuẩn trong `.odpkg` mà không ảnh hưởng site thường (`0` bản ghi dư thừa).

---

## Non-Goals

- **Không thay đổi giao thức client tiêu thụ (`UpdatesV1` / `CloudLibraryV1` phía site khách):** Mọi site OpenDash khác tiếp tục đồng bộ với `/cloud-library/v1/*` và `/updates/v1/*` như hiện hành.
- **Không lưu khóa bí mật `ed25519.pk8` trong database, `database/secrets/`, hoặc biến môi trường trên VPS.**
- **Không thêm crate Rust hoặc npm package ngoài mới.**
- **Không chạy headless Playwright chụp preview `.webp` bên trong tiến trình server `opendash`:** Mẫu tạo trong Studio dùng `featured_image` (Desktop) và trường `mobile_preview` (Mobile), hoặc nhập sẵn từ gói `Export Cloud ZIP` (`capture-cloud-library-previews.py` giữ làm công cụ phát triển cho repo Git).
- **Không thêm SQL migration mới (`0` migration).**

---

## Alternatives Considered

| Phương án | Quyết định & Lý do |
| :--- | :--- |
| **Lưu file `.zip` Theme/Plugin trong `MediaStore` (`uploads/`)** | **Từ chối.** Giới hạn `8 MiB`, decode media ảnh/video, và làm lộ đường dẫn công khai bản nháp `.zip` trước khi ký phát hành. |
| **Đóng gói Hub Publisher thành Plugin JS/Wasm** | **Từ chối.** Plugin worker bị sandbox không ghi được ra `hub-vault/` / `updates/v1/`, không dùng lại được `parse_theme_zip` / `PluginPackage` / `build_verified_export_package` bản địa. |
| **Swap thư mục `updates/v1` trực tiếp bằng `fs::rename(v1, v1.prev)`** | **Từ chối (sau Goldfish R1).** `public_feed.rs` stream `.zip` 64 MiB giữ file handle mở khiến Windows chặn `rename`, tồn tại cửa sổ crash `404`, và rollback `v1.prev` làm tụt `sequence` khiến client từ chối (`RollbackDetected`). Chuyển sang `releases/<gen>/` + `CURRENT` pointer + rollback tăng `sequence`. |
| **Ký số trên server hoặc giữ nguyên CLI Python** | **Từ chối.** Giữ CLI trái yêu cầu quản trị trực tiếp trên CMS; lưu khóa trên server yếu hơn mô hình khóa ngoại tuyến. |

---

## Non-Functional Requirements

- **Hiệu năng & Concurrency:** Upload/parse `.zip`, kiểm chứng Wasm/JS/Jinja2, giải mã ảnh `MediaStore` và dựng thư mục staging chạy trong `tokio::task::spawn_blocking` dưới `tokio::sync::Semaphore::new(2)`, tuyệt đối **ngoài `MutationLease`**. Giao dịch DB + promote `.incoming-*` + lật `CURRENT` + `vault/gc` chạy nhanh dưới `AdmittedMutation` + `HubFeedCoordinator` mutex; `cloud_template` chạy qua coalescing worker nền (`maintenance_cancel_rx()`), không làm chậm thao tác bấm Save trên Studio.
- **Bảo mật & Phòng thủ:** Toàn bộ `/api/admin/hub/*` kiểm tra `hub_mode` trước (`404` khi tắt), sau đó handler tự gọi trực tiếp `require_admin_with_csrf` (trả `401`/`403`, đạt `check-standards.py` AST check) và đặt `DefaultBodyLimit` tường minh theo từng route; `import-zip` validate toàn bộ item JSON, `BuilderDocument`, SHA-256 & dung lượng trước khi sideload media và dọn dẹp media mới nếu bước lưu draft lỗi; WebCrypto kiểm tra `window.isSecureContext && window.crypto?.subtle` cùng fallback tab Offline Signature JSON khi gặp `NotSupportedError`.
- **Khả năng bảo trì:** `0` SQL ngoài `opendash-engine/src/storage/`; `0` I/O trong `opendash-core`; giữ nguyên `App.tsx` `<= 868` LOC (`+0` LOC); mọi file `.rs`/`.ts`/`.tsx` mới `<= 600` LOC; `check-tier1-fast.py`, Style A (`check_admin_style_a.py`), `check-i18n.mjs --strict` và `check-plans.py` đạt `0` lỗi.

---

## Open Questions

Không có câu hỏi mở — tất cả quyết định kiến trúc, phân bổ route tránh từ khóa hệ thống và cơ chế ký/lưu trữ đã được chốt khớp hợp đồng lõi OpenDash.

---

## Critical User Journeys (CUJs)

### CUJ 1: Tạo mới Template bằng Studio Builder hoặc Cloud ZIP & Tự động Lên Sóng
- **Given:** Site đang bật `hub_mode` với `opendashcms-theme`.
- **When:** Admin tạo entry `cloud_template` trong **Templates → Add New**, thiết kế bằng Studio Builder + gắn `featured_image` & `mobile_preview` + chọn `template_category`/`template_collection`, rồi bấm **Publish** (hoặc **Import Cloud ZIP** từ `#/tools/hub-publisher` rồi Publish).
- **Then:** Coalescing worker tự động chuẩn hóa `"$media:<key>"` qua `build_verified_export_package`, dựng thế hệ mới `<site_root>/cloud-library/v1/releases/<gen>/` và lật `CURRENT` nguyên tử; cả `/templates`, `/templates/<slug>` và feed `/cloud-library/v1/index.json` cập nhật ngay lập tức.

### CUJ 2: Phát hành Bản Cập nhật Theme / Plugin bằng Upload `.zip` & Ký WebCrypto Ed25519
- **Given:** Quản trị viên nắm bản build mới `1.1.0.zip` của Theme hoặc Plugin (`manifest_schema == 4`) và tệp khóa `ed25519.pk8` trên máy cá nhân.
- **When:** Admin kéo-thả `.zip` vào `#/tools/hub-publisher` (chọn entry `theme_package` tại `/theme-catalog` hoặc `plugin_package` tại `/plugins`), publish entry, bấm **Prepare Update Feed**, kiểm tra bảng Diff từ `raw_index_json`, chọn `ed25519.pk8` để WebCrypto ký cục bộ rồi bấm **Verify & Publish Feed**.
- **Then:** `.zip` được kiểm chứng `theme_draft`/`plugin_files`+`plugin_draft` ngoài `MutationLease`, lưu bền vững dưới dạng `0644` tại `hub-vault/packages/{themes,plugins}/<zip_sha256>.zip`, lịch sử bản `1.0.0` đẩy vào `release_history`, server đối chiếu lại `verify_signed_updates_index` (`sequence > current`), hardlink vào `updates/v1/releases/<seq>/` và lật `CURRENT`. Site khách nhận bản `1.1.0` và cập nhật 1 chạm thành công mà VPS chưa từng tiếp xúc khóa bí mật.

### CUJ 3: Phát hành Core Release & Backup / Restore Di chuyển VPS
- **Given:** Admin tạo `core_release` mới (`release_version: "0.2.1"`, `security_advisory: true`, `changelog_highlights`), publish và ký lại `updates/v1/`.
- **When:** Người dùng truy cập `/download` và `/blog`, hoặc Admin chạy **Backup & Restore** `.odpkg` sang máy chủ mới.
- **Then:** `blocks/os-download-grid/render.html` và `blog-changelog-roadmap.html` đọc `0.2.1` động từ `od_query("core_release", ...)`; file backup mang đủ `HubVaultFile` (quyền `0700`/`0600`) và `PublishedFeedFile` (quyền `0755`/`0644` + tái lập hardlink `0` byte trùng), giúp VPS mới hoạt động tức thì.

### CUJ 4: Cô lập Tuyệt đối trên Các Website OpenDash Thông thường
- **Given:** Website tin tức/doanh nghiệp bình thường (`hub_mode = false`, ví dụ `opendash-starter`).
- **When:** Admin mở menu Admin, gọi `/api/admin/hub/*`, hoặc chạy Backup; hoặc thiết lập `OPENDASH_HUB_MODE=0`.
- **Then:** Không hiển thị menu **Hub publisher**, mọi route `/api/admin/hub/*` trả `404 Not Found` (và `public_feed.rs` cũng trả `404` nếu `OPENDASH_HUB_MODE=0`), `cloud_template` worker không chạy, và Backup tạo `0` object Hub.

---

## Technical Plan (Architecture)

### 1. Cơ chế `hub_mode` Động & Cô lập Đa lớp

- `PortableRuntimeConfigV1` (`cms/crates/opendash-core/src/backup.rs#L21`): thêm `#[serde(default, skip_serializing_if = "std::ops::Not::not")] pub hub_mode: bool`. Config cũ thiếu trường này vẫn deserialize hợp lệ.
- `AppState` giữ một `Arc<AtomicBool>` phản ánh trạng thái theme hiện hành (`active_theme_is_hub`), khởi tạo khi boot và cập nhật tức thì trong `activate_revision` / `PUT /api/admin/themes/active` (`activate_revision.rs`).
- Quy tắc `hub_mode_enabled()`:
  1. `OPENDASH_HUB_MODE=0|false` → `false` (chặn cứng cả `/api/admin/hub/*`, worker đồng bộ feed, lẫn `routes/{cloud_library,updates}/public_feed.rs`).
  2. `OPENDASH_HUB_MODE=1|true` → `true`.
  3. Mặc định → `runtime_config.portable.hub_mode || active_theme_is_hub.load(Ordering::Acquire)`.
- `AuthResponse` (`cms/crates/opendash-engine/src/auth.rs#L105-L115`) bổ sung `#[serde(default)] pub hub_mode_enabled: bool`, điền đầy đủ trong **cả hai** hàm `complete_cookie_session_login` (`routes/auth.rs#L219-L233`) và `auth_me` (`routes/auth.rs#L245-L267`). Frontend `AuthResponse` (`cms/admin/src/types.ts#L16-L24`) nhận trực tiếp giúp `AdminShell` / `AdminShellMenu` đọc `Boolean(user?.hub_mode_enabled)` mà **không sửa thêm bất kỳ dòng nào trong `App.tsx`** (`864/868` LOC giữ nguyên).

### 2. Bốn CPT & Taxonomy Chuẩn Hợp đồng (`opendashcms-theme/theme.json`)

Thay thế `showcase_item` / `showcase_category` cũ. Mọi field `FieldSpec` tuân thủ `#[serde(deny_unknown_fields)]`: boolean dùng `"boolean"`, `public_exposure: "public"` đặt trong `"acl": { "min_view_role": "editor", "min_edit_role": "editor", "public_exposure": "public" }`, và các trường kỹ thuật do upload điền không đặt `required: true` nếu khóa sửa bởi editor:

| CPT Key | `rewrite_base` | `supports` | Taxonomies | Custom Fields (`core_descriptor` chuẩn V1) |
| :--- | :--- | :--- | :--- | :--- |
| `cloud_template` | `templates` (`has_archive: true`) | `builder`, `featured_image`, `excerpt`, `menu_order` | `template_category` (`single`), `template_collection` (`single`) | `template_kind` (`select`: `section`/`page`), `min_cms_version` (`text`), `mobile_preview` (`media`, `image`), `tags_csv` (`text`) |
| `theme_package` | `theme-catalog` (`has_archive: true`) | `editor`, `builder`, `featured_image`, `excerpt`, `menu_order` | `theme_category` (`single`) | `package_id` (`text`), `latest_version` (`text`), `min_cms_version` (`text`), `security_advisory` (`boolean`), `changelog_summary` (`textarea`), `live_demo_url` (`link`), `source_repo_url` (`link`), `screenshots` (`gallery`), `zip_sha256` (`text`), `zip_size_bytes` (`number`), `content_digest` (`text`), `release_history` (`repeater` `<= 32`: `version`, `content_digest`, `zip_sha256`, `released_at`, `changelog`) |
| `plugin_package` | `plugins` (`has_archive: true`) | `editor`, `builder`, `featured_image`, `excerpt`, `menu_order` | `plugin_category` (`single`) | `package_id` (`text`), `runtime_kind` (`select`: `wasm`/`js`/`hybrid`), `latest_version` (`text`), `min_cms_version` (`text`), `security_advisory` (`boolean`), `changelog_summary` (`textarea`), `permissions_summary` (`text`), `source_repo_url` (`link`), `zip_sha256` (`text`), `zip_size_bytes` (`number`), `content_digest` (`text`), `release_history` (`repeater` `<= 32`) |
| `core_release` | `releases` (`has_archive: true`) | `editor`, `excerpt`, `menu_order` | — | `release_version` (`text`, SemVer — tránh khóa hệ thống `version`), `security_advisory` (`boolean`), `release_url` (`url`), `changelog_highlights` (`repeater` `<= 16`: `highlight: text`) |

- `/templates` do `archive-template.html` đảm nhiệm hiển thị trực tiếp lưới `[data-cloud-card]` + bộ lọc + preview modal Desktop/Mobile (`cloud-gallery.mjs`), vừa đạt SEO link tới từng `/templates/<slug>` (`single-template.html`) vừa giữ 100% trải nghiệm mượt. Page trùng `"templates"` được gỡ khỏi `opendashcms-site/pages.json`; `cloud_template_library_e2e.py` dùng `/cloud-templates` để kiểm thử pattern độc lập trên `page`.
- `/download` đọc phiên bản mới nhất qua `blocks/os-download-grid/render.html` gọi đúng cú pháp `od_query("core_release", limit=5)` (chọn SemVer cao nhất) kèm fallback về options mặc định nếu chưa có entry; `template-part/blog-changelog-roadmap.html` đọc `od_query("core_release", limit=6)`.

### 3. Lưu trữ `.zip` (`hub-vault`), Generation Pointer (`CURRENT`) & Backup/Restore

```text
<site_root>/
├── hub-vault/                                  # Dir 0700 (private), bên trong chứa file 0644
│   ├── .incoming-<uuid>.zip                    # Staging upload tạm ngoài lease (GC bỏ qua < 15 phút)
│   └── packages/
│       ├── themes/<zip_sha256>.zip             # <= 64 MiB (MAX_THEME_UPDATE_ZIP_BYTES)
│       └── plugins/<zip_sha256>.zip            # <= 5 MiB (MAX_PLUGIN_UPDATE_ZIP_BYTES)
│
├── cloud-library/v1/
│   ├── CURRENT                                 # Tên gen active (atomic write_file_atomic)
│   ├── PREV                                    # Tên gen trước (hỗ trợ rollback tức thì cloud-library)
│   └── releases/<gen_id>/                      # Thư mục thế hệ bất biến (categories, collections, index, items/*, assets/*, previews/*)
│
└── updates/v1/
    ├── CURRENT                                 # Tên gen active (atomic write_file_atomic)
    └── releases/<seq_gen>/                     # index.json, index.json.sig, packages/{themes,plugins}/<id>-<ver>.zip
```

- **Lý do dùng `CURRENT` + thư mục thế hệ `releases/<gen>/`:**
  1. `routes/cloud_library/public_feed.rs` và `routes/updates/public_feed.rs` đọc nhanh tệp `CURRENT` (tối đa `64` bytes, `[a-z0-9_-]+`); nếu tồn tại `CURRENT` thì phân giải vào `releases/<gen>/<rel_path>`, nếu không có `CURRENT` thì fallback y nguyên đọc trực tiếp `<feed>/<rel_path>` (tương thích 100% với `build-cloud-library.py`, `build-updates-feed.py` và thư mục test sẵn có).
  2. Thay đổi feed luôn ghi đầy đủ thế hệ mới + `sync_all()` trước khi lật `CURRENT` nguyên tử bằng `package_fs::write_file_atomic` — **không bao giờ rename thư mục đang có luồng stream `.zip` 64 MiB mở handle trên Windows** và **không bao giờ tồn tại cửa sổ crash `404`**.
  3. **Hardlink / Copy an toàn:** Trong `hub-vault/`, thư mục cha `0700` bảo vệ tách biệt, còn file `<zip_sha256>.zip` tạo quyền `0644` để hardlink sang `updates/v1/releases/...` phục vụ đọc công khai an toàn (nếu `hard_link` gặp `EXDEV` khác mount thì fallback `fs::copy` + `sync_all`).
  4. **Rollback đúng chuẩn an toàn sequence:**
     - `cloud-library/v1` lật ngược `CURRENT` về `PREV` ngay dưới khóa.
     - `updates/v1` không được lật ngược về `sequence` cũ (vì client kiểm tra `RollbackDetected`); endpoint `POST /api/admin/hub/updates/rollback-candidate` nạp lại danh sách gói/core từ thế hệ trước (`PREV`) nhưng gán **`sequence = max_seen + 1`** và trả `raw_index_json` để Admin ký lại ngay trên modal!
- **Backup/Restore (`BackupFileKind` trong `backup.rs` & `backup_manifest_v2.rs`):**
  - `HubVaultFile`: khóa `hub-vault/packages/{themes,plugins}/<64-hex>.zip`, enforce `<= MAX_THEME_UPDATE_ZIP_BYTES` (`64 MiB`) cho themes và `<= MAX_PLUGIN_UPDATE_ZIP_BYTES` (`5 MiB`) cho plugins.
  - `PublishedFeedFile`: khóa `cloud-library/v1/...` (chỉ `{json, webp, png, jpg, jpeg}`, `<= 8 MiB` asset / `<= 2 MiB` JSON) hoặc `updates/v1/...` (`index.json`, `index.json.sig`, `packages/{themes,plugins}/*.zip`), reject mọi segment bắt đầu bằng `.` (`seg.starts_with('.')`), `..`, symlink; trên `snapshot_exec.rs` chỉ thu thập đúng thư mục active (`CURRENT` được ánh xạ về gốc `v1/` hoặc thu `CURRENT` + đúng `releases/<active_gen>/`), bỏ qua `.incoming-*`/`.staging-*`/generation cũ; trên `restore.rs`, `HubVaultFile` ghi quyền riêng `0700`/`0600` (hoặc `0644` trong `0700` dir) còn `PublishedFeedFile` ghi quyền đọc công khai `0755`/`0644` và tái sử dụng hardlink từ `hub-vault/` nếu cùng SHA-256.

### 4. Ký số Ed25519 trên Trình duyệt (`ed25519BrowserSign.ts`) & Xác thực Server

- `POST /api/admin/hub/updates/prepare`: nhận `{ expires_days }`, gom SemVer cao nhất của `core_release` đã `published` (nếu chưa có bản nào đã publish, trả `422` yêu cầu publish ít nhất 1 `core_release` hoặc dùng bản live đang active) + mọi `theme_package` & `plugin_package` đang `published` có `.zip` khớp `zip_sha256` & `zip_size_bytes` trong `hub-vault/`. Tính `sequence = max(live_seq, stored_seq) + 1`, sinh `raw_index_json` chuẩn `UpdatesIndexV1` (kiểm tra `validate_updates_index` theo `base_url` của site) và trả `{ raw_index_json, sequence, expires_at }`. UI parse `JSON.parse(raw_index_json)` để render bảng Diff xác nhận trực quan.
- **Phía trình duyệt:**
  1. Kiểm tra `window.isSecureContext && window.crypto?.subtle`; nếu HTTP non-localhost hoặc gặp `NotSupportedError` từ Ed25519 → hướng dẫn ngay sang tab **Offline Signature JSON** (tải `index.json` về ký CLI và dán `index.json.sig`).
  2. Giải mã đầy đủ ASN.1 DER trên `ArrayBuffer` file `ed25519.pk8`: kiểm tra `SEQUENCE`, version `0` (PKCS#8 v1, 48 B) hoặc `1` (PKCS#8 v2 của `ring`, 85 B), OID `1.3.101.112` (`06 03 2b 65 70`), rút ra chính xác `32`-byte `seed` bên trong `OCTET STRING` lồng nhau, nếu có optional `[1]` public key trên v2 thì đối chiếu public key khớp trước khi bọc header PKCS#8 v1 `[0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20]` để gọi `crypto.subtle.importKey('pkcs8', v1Der, { name: 'Ed25519' }, false, ['sign'])`.
  3. Ký trên `concat(TextEncoder("opendash-updates-v1\0"), TextEncoder(raw_index_json))`, đặt `UpdatesIndexSignatureV1 { schema_version: 1, key_id, algorithm: "ed25519", signature_base64 }`, xóa `0` các mảng đệm khóa trong khối `finally`, rồi gửi `{ raw_index_json, signature }` lên `POST /api/admin/hub/updates/publish`.
- **Phía server (`publish` giữ `AdmittedMutation` + `HubFeedCoordinator` mutex):**
  - Xác định `base_url` từ `RuntimeConfigV1.trusted_public_origin` (+ `"/updates/v1/"`) fallback `OFFICIAL_UPDATES_DEFAULT_URL`; **chỉ** bật test loopback key khi build/chạy chế độ kiểm thử (`allow_loopback` & `OPENDASH_UPDATES_TEST_PUBKEY_HEX` khớp `is_loopback_host`).
  - Truyền `min_sequence = max_persisted_or_live_sequence + 1` vào `verify_signed_updates_index`, kiểm tra `generated_at <= now + 300s` và `expires_at >= now + 60s`, đối chiếu mọi package trong `raw_index_json` đều có tệp thực khớp `zip_sha256` & `zip_size_bytes` trong `hub-vault/`, rồi dựng `releases/<seq>/` + lật `CURRENT` + lưu `_hub_publisher_state` + ghi `activity_logs`.

### 5. Danh mục Route Hub (`/api/admin/hub/*`, mặc định `404` khi `!hub_mode`)

| Endpoint | Method | Body Limit | Guard | Tác vụ |
| :--- | :--- | :--- | :--- | :--- |
| `/api/admin/hub/status` | `GET` | Default | `hub_mode` → `require_admin` | Trạng thái live feeds, `sequence`, `expires_at`, cảnh báo `< 72h`, thống kê `hub-vault`, danh sách cảnh báo entry `cloud_template`. |
| `/api/admin/hub/templates/sync` | `POST` | `64 KiB` | `hub_mode` → `require_admin_with_csrf` | Chạy đồng bộ & validate toàn bộ `cloud_template` đang `published`, trả danh sách hợp lệ & lỗi block. |
| `/api/admin/hub/templates/import-zip` | `POST` | `52 MiB` | `hub_mode` → `require_admin_with_csrf` | Kiểm tra ZIP hợp lệ hoàn toàn trước → sideload media (`DECODE_SLOTS`, cleanup nếu DB lỗi) → tạo/cập nhật `draft` `cloud_template`. |
| `/api/admin/hub/packages/upload` | `POST` | `68 MiB` | `hub_mode` → `require_admin_with_csrf` | `spawn_blocking` + `Semaphore(2)`: chạy `theme_draft` / `plugin_files`+`plugin_draft` (`manifest_schema=4`) ngoài lease → `.incoming-*` → promote `hub-vault/` + cập nhật CPT & `release_history` trong `AdmittedMutation`. |
| `/api/admin/hub/updates/prepare` | `POST` | `64 KiB` | `hub_mode` → `require_admin_with_csrf` | Tổng hợp `raw_index_json` cho `UpdatesIndexV1` với `sequence = max + 1`. |
| `/api/admin/hub/updates/publish` | `POST` | `3 MiB` | `hub_mode` → `require_admin_with_csrf` | Xác thực Ed25519 + vault dưới khóa → dựng `releases/<seq>/` + lật `CURRENT`. |
| `/api/admin/hub/updates/rollback` | `POST` | `64 KiB` | `hub_mode` → `require_admin_with_csrf` | Lật `PREV` cho `cloud-library/v1`, hoặc chuẩn bị rollback candidate `sequence = max + 1` cho `updates/v1`. |
| `/api/admin/hub/vault/gc` | `POST` | `64 KiB` | `hub_mode` → `require_admin_with_csrf` | Dưới `AdmittedMutation`: xóa `.zip` mồ côi & thế hệ cũ không tham chiếu (giữ `.incoming-*` < 15 phút). |

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **Create:**
  - `cms/crates/opendash-core/src/hub/{mod.rs, backup_rules.rs, tests.rs}`
  - `cms/crates/opendash-engine/src/hub/{mod.rs, vault.rs, cloud_feed.rs, cloud_import.rs, updates_feed.rs, worker.rs}`
  - `cms/crates/opendash-engine/src/storage/hub/{mod.rs, packages.rs, state_and_counts.rs, templates.rs}`
  - `cms/crates/opendash-engine/src/backup_worker/service/hub_collection.rs`
  - `cms/crates/opendash-server/src/routes/hub/{mod.rs, status.rs, templates.rs, packages.rs, updates.rs}`
  - `cms/admin/src/api/hub.ts`, `cms/admin/src/features/hub/{HubPublisherPage.tsx, UpdatesSignModal.tsx, ed25519BrowserSign.ts}`
  - `cms/examples/themes/opendashcms-theme/{archive-template, single-template, taxonomy-template-category, taxonomy-template-collection, archive-theme-package, single-theme-package, taxonomy-theme-category, archive-plugin-package, single-plugin-package, taxonomy-plugin-category, archive-core-release, single-core-release}.html`
  - `cms/fixtures/opendashcms-site/hub_catalog.json`, `cms/scripts/opendashcms_site/hub_seed.py`
  - `cms/crates/opendash-server/tests/ops/{hub_publisher.rs, hub_publisher_support.rs}`, `cms/scripts/opendash_hub_publisher_e2e.py`
- **Modify:**
  - `cms/crates/opendash-core/src/{lib.rs, backup.rs, backup_tests.rs}`
  - `cms/crates/opendash-engine/src/{lib.rs, auth.rs, config.rs, operations.rs, restore.rs, hooks/types/{definitions.rs, dispatch_core.rs}, backup_worker/service/{mod.rs, snapshot_exec.rs}, plugin/tests/suite_01.rs, storage/{mod.rs, api_tokens.rs, auth.rs, oauth.rs, builder/read_and_preview/mutate_entry_builder.rs, builder/tests/tests.rs, entries/tests/tests/{mod.rs, suite_04.rs}, entry_lifecycle/tests/tests/mod.rs, revisions/capture_tests.rs, taxonomy/tests/tests.rs}}`
  - `cms/crates/opendash-server/src/{app_setup.rs, routes/{mod.rs, auth.rs, cloud_library/public_feed.rs, updates/public_feed.rs, entries/composite_update.rs, revisions/revisions_handlers.rs, api_v1/entries.rs, mcp_http/tools_content.rs, taxonomy/terms.rs, themes/options_and_import.rs}}`
  - `cms/admin/src/{types.ts, shell/{AdminShell.tsx, AdminShellMenu.tsx}, features/operations/AdminToolsOutlet.tsx}`, `cms/admin/scripts/test-admin-navigation.mjs`, `cms/l10n/{opendash.pot, vi.po}`
  - `cms/examples/themes/opendashcms-theme/{theme.json, README.md, index.html, search.html, blocks/os-download-grid/render.html, template-part/blog-changelog-roadmap.html, patterns/features-architecture.json, languages/{opendashcms-theme.pot, opendashcms-theme-vi.po}}`
  - `cms/fixtures/opendashcms-site/{manifest.json, pages.json, posts.json, README.md}`, `cms/scripts/{check-standards.py, run-tests.py, cloud_template_library_e2e.py, opendashcms_site_e2e.py, test_opendashcms_site_runner.py, opendashcms_site/{fixtures.py, seed.py}}`, `cms/crates/opendash-server/tests/{ops.rs, theme/opendashcms_theme.rs}`
- **Delete / Remove:**
  - `cms/fixtures/opendashcms-site/showcase.json`
  - `cms/examples/themes/opendashcms-theme/{archive-showcase.html, single-showcase.html, taxonomy-showcase-category.html, template-part/showcase-spotlight.html, template-part/showcase-cli-strip.html}`

---

### Slice S01 - Core Contracts (`hub_mode`, Hub DTOs & Backup/Restore Extension)

- **Goal:** Mở rộng `opendash-core` với `hub_mode`, DTO thuần `{serde, serde_json, url}` trong `opendash-core::hub`, cập nhật `BackupFileKind::{HubVaultFile, PublishedFeedFile}` qua cả v1 lẫn v2, và hoàn thiện snapshot/restore ở `opendash-engine`.
- **Dependencies:** Baseline `5cb36a50f`.
- **File Ownership:**
  - *Create:* `cms/crates/opendash-core/src/hub/mod.rs`.
  - *Modify:* `cms/crates/opendash-core/src/{lib.rs, backup.rs, backup_manifest_v2.rs, backup_tests.rs}`, `cms/crates/opendash-engine/src/{config.rs, state.rs, restore.rs, backup_worker/service/{snapshot_exec.rs, package_collection.rs}}`.
- **Acceptance Criteria:**
  1. `PortableRuntimeConfigV1` nhận `hub_mode: bool` (mặc định `false`); `RuntimeConfigV1` & `AppState` xử lý ưu tiên động `OPENDASH_HUB_MODE` > `portable.hub_mode || active_theme_is_hub`.
  2. `validate_logical_key` và `validate_logical_key_v2` tách riêng rule kiểm tra kích thước & extension cho `HubVaultFile` (`<= 64 MiB` themes, `<= 5 MiB` plugins) và `PublishedFeedFile` (chống dot-segment, chỉ phép file hợp lệ theo từng feed).
  3. Snapshot bỏ qua `.incoming-*`/`.staging-*`/generation không active, tạo `0` object Hub trên site thường, và Restore khôi phục đúng `0700`/`0600` cho `HubVaultFile` cùng `0755`/`0644` (+ SHA-256 hardlink dedup) cho `PublishedFeedFile`.
- **Rollback:** Hoàn tác module `hub`, cờ `hub_mode`, 2 biến thể `BackupFileKind` và logic collect/restore.

### Slice S02 - Engine Hub Vault, Generation Feeds (`CURRENT`) & Materializer Worker

- **Goal:** Xây dựng kho lưu trữ `hub-vault/`, trình upload/validate `.zip` (`theme_draft` / `plugin_files`+`plugin_draft`), importer `Export Cloud ZIP`, coalescing worker đồng bộ `cloud-library/v1/`, và publisher `updates/v1/` dùng kiến trúc thế hệ bất biến + tệp `CURRENT`.
- **Dependencies:** `S01`.
- **File Ownership:**
  - *Create:* `cms/crates/opendash-engine/src/hub/{mod.rs, vault.rs, cloud_feed.rs, updates_feed.rs, worker.rs}`, `cms/crates/opendash-engine/src/storage/hub.rs`.
  - *Modify:* `cms/crates/opendash-engine/src/{lib.rs, paths.rs, storage/mod.rs, storage/cloud_library_export.rs, storage/theme/read/activate_revision.rs}`, `cms/crates/opendash-server/src/routes/{cloud_library/public_feed.rs, updates/public_feed.rs}`.
- **Acceptance Criteria:**
  1. `100%` `sqlx::query*` đặt trong `storage/hub.rs`; không giữ `MutationLease` trong khi chạy `spawn_blocking` / `Semaphore(2)` giải nén, kiểm chứng Wasm/JS, hay copy media; promote & swap `CURRENT` thực hiện dưới `AdmittedMutation` + `HubFeedCoordinator`.
  2. `public_feed.rs` (cả Cloud Library & Updates) hỗ trợ phân giải qua `CURRENT` → `releases/<gen>/` (fallback root `v1/` khi thiếu `CURRENT`) và fail-closed `404` khi `OPENDASH_HUB_MODE=0`.
  3. `upload_package_zip` khớp 100% `content_digest` với `apply_stage.rs`; `cloud_feed` trích category fallback `"general"`, lọc `<= 12` tags, bảo vệ giới hạn ảnh `8 MiB`; `updates_feed` kiểm chứng vault + `sequence > min` + `rollback_candidate` giữ tính đơn điệu `sequence = max_seen + 1`.
- **Rollback:** Gỡ `opendash-engine::hub`, `storage/hub.rs` và giữ `public_feed.rs` đọc đường dẫn trực tiếp.

### Slice S03 - Server Routes (`/api/admin/hub/*`), `AuthResponse`, Mutation Triggers & Guards

- **Goal:** Mở router `/api/admin/hub/*` chia file gọn (`<= 600` LOC), cập nhật `AuthResponse` cả backend & `/auth/me` + `/auth/login`, nối tín hiệu `notify_cloud_feed_dirty` vào toàn bộ điểm ghi `cloud_template` & taxonomy liên quan, và đăng ký `check-standards.py`.
- **Dependencies:** `S02`.
- **File Ownership:**
  - *Create:* `cms/crates/opendash-server/src/routes/hub/{mod.rs, status.rs, templates.rs, packages.rs, updates.rs}`.
  - *Modify:* `cms/crates/opendash-engine/src/auth.rs`, `cms/crates/opendash-server/src/routes/{mod.rs, auth.rs, content.rs, builder.rs, entries/{crud.rs, composite_update.rs, lifecycle_and_translations/{entry_metadata_patch.rs, is_builtin.rs, duplicate_and_empty_trash.rs}}, revisions/revisions_handlers.rs, api_v1/entries.rs, mcp_http/tools_content.rs, taxonomy/terms.rs}`, `cms/scripts/{check-standards.py, run-tests.py}`.
- **Acceptance Criteria:**
  1. Mọi endpoint `/api/admin/hub/*` đặt `if !hub_mode { return Err(not_found); }` trước `require_admin_with_csrf` trực tiếp ở top-level mỗi handler, gắn `DefaultBodyLimit` chuẩn từng route (`68 MiB` / `52 MiB` / `3 MiB` / `64 KiB`), và pass `check-standards.py` (`100%` `direct_guarded`).
  2. `AuthResponse.hub_mode_enabled` có mặt nhất quán trong `auth_me` và `complete_cookie_session_login`.
  3. Mọi đường ghi (Admin, Builder, API v1, MCP, Revisions `restore`, Duplicate, Empty Trash, Taxonomy patch/delete) chạm `cloud_template` với `(was_published || is_published || deleted)` đều đánh thức coalescing worker; `run-tests.py` ánh xạ `hub/` sang nhóm `ops`.
- **Rollback:** Gỡ `routes/hub/`, revert trường `hub_mode_enabled` và bỏ trigger `notify_cloud_feed_dirty`.

### Slice S04 - Admin Hub Publisher UI & Browser-Native WebCrypto Ed25519 Signing

- **Goal:** Tạo màn hình `#/tools/hub-publisher` theo Style A (`<= 600` LOC/file), bộ giải mã ASN.1 DER PKCS#8 v2/v1 ký WebCrypto `Ed25519`, menu điều kiện theo `AuthUser.hub_mode_enabled` mà không chạm `App.tsx`, và đầy đủ bản dịch `vi.po`/`opendash.pot`.
- **Dependencies:** `S03`.
- **File Ownership:**
  - *Create:* `cms/admin/src/api/hub.ts`, `cms/admin/src/features/hub/{HubPublisherPage.tsx, UpdatesSignModal.tsx, ed25519BrowserSign.ts}`.
  - *Modify:* `cms/admin/src/{types.ts, shell/{AdminShell.tsx, AdminShellMenu.tsx}, features/operations/AdminToolsOutlet.tsx}`, `cms/admin/scripts/test-admin-navigation.mjs`, `cms/l10n/{opendash.pot, vi.po}`.
- **Acceptance Criteria:**
  1. `App.tsx` giữ nguyên `864` LOC (`<= 868` ratchet); `AdminShellMenu.tsx` hỗ trợ `hubMode: boolean = false` và `getAdminSubLabel('hub-publisher')`; `AdminToolsOutlet.tsx` hiển thị thông báo rõ ràng nếu truy cập `#/tools/hub-publisher` khi `!hubModeEnabled`.
  2. `ed25519BrowserSign.ts` xử lý an toàn PKCS#8 v2 (`ring` 85 B) lẫn v1 (48 B), verify optional `[1]` pubkey nếu có, ký payload `b"opendash-updates-v1\0" || raw_index_json`, zeroize buffer trong `finally`, và chuyển mượt sang tab Offline JSON nếu thiếu `isSecureContext` hoặc gặp `NotSupportedError`.
  3. `test-admin-navigation.mjs`, `typecheck`, `build`, Style A, và `check-i18n.mjs --strict` đạt `0` lỗi.
- **Rollback:** Gỡ `features/hub/`, `api/hub.ts`, điều kiện menu và nhãn i18n mới.

### Slice S05 - `opendashcms-theme` 4 CPTs, Seed Integration & End-to-End Verification

- **Goal:** Cắt chuyển `opendashcms-theme` từ `showcase_item` sang 4 CPT (`cloud_template`, `theme_package`, `plugin_package`, `core_release`), đồng bộ tất cả template, patterns, fixture + SHA-256 (`hub_catalog.json`), `seed.py`, unit/integration Rust tests (`hub_publisher.rs`) và Chrome E2E (`opendash_hub_publisher_e2e.py`, `opendashcms_site_e2e.py`, `cloud_template_library_e2e.py`).
- **Dependencies:** `S04`.
- **File Ownership:** xem đầy đủ danh sách *Create*, *Modify* và *Delete / Remove* ở mục `Target Files to Create/Modify` bên trên.
- **Acceptance Criteria:**
  1. `opendash --check-theme cms/examples/themes/opendashcms-theme` pass, `check-i18n.mjs --strict` pass, không còn tham chiếu chết tới `showcase_item` hay `showcase_category`.
  2. `blocks/os-download-grid/render.html` và `blog-changelog-roadmap.html` đọc đúng `core_release` via `od_query("core_release", limit=...)`; `archive-template.html` phục vụ `/templates` với `[data-cloud-card]` tương thích `opendashcms_site_e2e.py`; `cloud_template_library_e2e.py` dùng `/cloud-templates` pass sạch.
  3. Rust integration test `tests/ops/hub_publisher.rs` + Chrome Playwright `opendash_hub_publisher_e2e.py` (upload `.zip`, publish `cloud_template` & `core_release`, ký ngay trên trình duyệt bằng file `.pk8` thật trong Playwright, restore Backup `.odpkg`) pass `100%`.
- **Rollback:** Khôi phục `opendashcms-theme`, `fixtures/opendashcms-site/`, và xóa tests mới.

---

### Verification Plan

#### Tầng 0 (Giữa các Slice trung gian S01–S04)
```bash
python3 cms/scripts/run-tests.py --check
npm --prefix cms/admin run typecheck
```

#### Tầng 1 (Chạy một đợt sau khi code xong S01–S05 và sync `origin/main` ở cuối Bước 5)
```bash
python3 cms/scripts/check-tier1-fast.py && python3 cms/scripts/check-tier1-fast.py --self-test
npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build
node cms/admin/scripts/test-admin-navigation.mjs
cargo run --manifest-path cms/Cargo.toml -p opendash-server --bin opendash -- --check-theme cms/examples/themes/opendashcms-theme
python3 cms/scripts/run-tests.py --changed
python3 cms/scripts/test_opendashcms_site_runner.py
python3 cms/scripts/cloud_template_library_e2e.py
python3 cms/scripts/opendashcms_site_e2e.py
python3 cms/scripts/opendash_hub_publisher_e2e.py
git diff --check
```

#### Tầng 2 (Theo đợt release)
- `python3 cms/scripts/run-tests.py --group all --release` *(lưu lịch chạy gom theo đợt release per `AGENTS.md`; **NOT RUN** trên PR này)*.

---

## Verification Evidence (`3b53ac2ea` / `b5f46751e`)

- **Static & Policy Gates (`3b53ac2ea`):**
  - `python3 cms/scripts/check-tier1-fast.py`: **14/14 PASS** (`10.23s`; `standards`, `standards-self-test`, `plans`, `plans-self-test`, `agent-artifacts`, `bump-version-self-test`, `run-tests-self-test`, `worktree-self-test`, `theme-kit-verify`, `theme-kit-self-test`, `cargo-fmt`, `i18n-strict`, `sdk-package-parity`, `git-diff-check`), plus `check-tier1-fast.py --self-test` (`3/3 OK` at `b5f46751e`).
  - `App.tsx` & `app.rs` diff vs `origin/main`: `+0` LOC.
- **Admin Build & Nav Tests (`b5f46751e`, không đổi `cms/admin/` sau đó):**
  - `npm --prefix cms/admin run typecheck`: `PASS` (`0` errors).
  - `npm --prefix cms/admin run build`: `PASS` (`424 modules transformed`).
  - `node cms/admin/scripts/test-admin-navigation.mjs`: `PASS` (`9/9`).
- **Theme Check & Seed Unit Suite:**
  - `./cms/target/debug/opendash --check-theme cms/examples/themes/opendashcms-theme`: `{"ok":true,"theme_id":"opendashcms-theme","version":"1.0.0"}`.
  - `python3 cms/scripts/test_opendashcms_site_runner.py`: `PASS` (`6/6 OK`).
- **Chrome Playwright E2Es (binary build `3b53ac2ea`):**
  - `cloud_template_library_e2e.py`: `PASS` (`26 templates`).
  - `opendashcms_site_e2e.py`: `PASS` (`21 surfaces`, 4 Hub CPTs + 4 draft canaries).
  - `opendash_hub_publisher_e2e.py`: `PASS` (sidebar link, Hub Vault `.zip` upload, `/download` `v0.2.1`, WebCrypto `Ed25519` `.pk8` signing + `/updates/v1/*`, Cloud ZIP import + `/templates` + `/templates/hub-e2e-hero`, `0` console/page/CSP/overflow errors).
- **Scoped Rust Workspace Tests (`3b53ac2ea`):**
  - `python3 cms/scripts/run-tests.py --changed`: `PASS` (`cargo nextest`: `1107 passed, 0 failed, 3 skipped` across `21` binaries trong `587.833s` / `727.7s` tổng).
