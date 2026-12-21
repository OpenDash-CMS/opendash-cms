# Official Update Center — Core Release Notifier & Ed25519-Verified Plugin/Theme Updates

- **Status:** Verified
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("duyệt", 2026-12-06)
- **Goldfish Review:** 4-agent swarm · 2 rounds · 0 Blocker/Major remaining · 2026-12-06 · baseline f93ce0e3 (report *(lịch sử review trong Git)*)
- **Scope:** Official OpenDash Update Feed (`UpdatesV1`), Ed25519 Supply-Chain Verification, Core Release Notifier (Notify-Only), 1-Click & Policy-Controlled Official Theme/Plugin Updates, 1-Click Package Rollback, Background Update Checker, Publisher Tooling, and Admin `#/tools/updates` UI
- **Author:** Nova / Elephant
- **Created:** 2026-12-06
- **Baseline SHA:** `f93ce0e3`
- **Related Contracts & Specs:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [M8 Operations & Release](../archive/contracts/M8_OPERATIONS_RELEASE.md), [M8 Writer & Recovery Inventory](../contracts/M8_WRITER_INVENTORY.md), [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md), [Easy Packaging & Release](easy-packaging-and-release.md), [Cloud Template Library](cloud-template-library.md)
- **Migrations:** `0` *(không thay đổi `sqlite_schema`; cấu hình và trạng thái lưu trong `site_global_option_values` của `0048_global_site_options.sql` và nhật ký kiểm toán ghi vào `activity_logs` của `activity.db`)*
- **New Dependencies:** `0` *(không thêm crate hay npm package ngoài mới vào `Cargo.lock`/`package-lock.json`; đưa `ring = "=0.17.14"` vốn đã khóa sẵn trong `cms/Cargo.lock` lên `[workspace.dependencies]` trong `cms/Cargo.toml` cho `opendash-engine`; giữ nguyên `opendash-core` chỉ dùng `{serde, serde_json, url}`)*
- **Feature Branch:** `feat/official-update-center`

---

## Overview

OpenDash CMS hiện đã hỗ trợ đóng gói phát hành đa nền tảng ([Easy Packaging & Release](easy-packaging-and-release.md)), cài đặt/nâng cấp Theme & Plugin qua tệp `.zip` thủ công ([package_lifecycle.rs](../../cms/crates/opendash-server/src/routes/themes/package_lifecycle.rs)), và phân phối thư viện mẫu tĩnh qua `https://opendashcms.com/cloud-library/v1/*` ([Cloud Template Library](cloud-template-library.md)). Tuy nhiên, người vận hành site thực tế vẫn phải tự theo dõi GitHub Releases để biết có bản Core mới, tự tải từng gói Theme/Plugin chính thức về upload lại bằng tay, chưa có chữ ký số Ed25519 xác thực nguồn phát hành gói, chưa có rào chắn chống ghi đè code sửa tay trong Code Editor, và chưa có nút hoàn tác (Rollback) 1 chạm nếu bản nâng cấp Theme/Plugin mới gặp sự cố hiển thị.

Đặc tả này xây dựng **Official Update Center (`UpdatesV1`)** theo đúng 3 quyết định chốt ngày 2026-12-06 của Owner:

1. **Core CMS Update — Chỉ thông báo & hướng dẫn nâng cấp (`Notify-Only`):**
   - Admin UI (`#/tools/updates` và banner nhẹ chỉ dành cho Admin trên Dashboard) kiểm tra phiên bản Core chính thức mới nhất từ feed đã ký Ed25519, hiển thị changelog/cảnh báo bảo mật và lệnh nâng cấp chuẩn xác theo môi trường đang chạy (`docker`, `linux_systemd`, `macos`, `windows`).
   - Tiến trình Web Server **tuyệt đối không** tải xuống hoặc tự ghi đè binary thực thi `opendash` / `opendash.exe`, giữ nguyên chuẩn bảo mật tách quyền của [M8 Operations & Release](../archive/contracts/M8_OPERATIONS_RELEASE.md#L86-L88) (`ProtectSystem=strict`, non-root `distroless`).
2. **Phạm vi Giai đoạn 1 — Chỉ sử dụng Kho Chính thức của OpenDash (`https://opendashcms.com/updates/v1/`):**
   - Chỉ nhận metadata cập nhật và gói `.zip` từ feed chính thức (cho phép ghi đè URL qua biến môi trường `OPENDASH_UPDATES_URL` cho staging/test, bắt buộc HTTPS trừ loopback khi `OPENDASH_UPDATES_ALLOW_LOOPBACK=1`). Chưa mở `"update_url"` từ manifest bên thứ 3 trong giai đoạn 1.
   - Tích hợp route tĩnh streaming zero-proxy `GET /updates/v1/{*rel_path}` trên binary `opendash` để host `opendashcms.com` phục vụ trực tiếp catalog, chữ ký `.sig` và các gói `.zip` mà không cần sidecar server riêng hay nạp 64 MiB vào RAM.
3. **3 Cấp độ Tự động hóa an toàn cho Theme & Plugin Chính thức + Rollback 1 chạm:**
   - **Mặc định an toàn:** Kiểm tra nền định kỳ (`TTL = 12h`, cache trong RAM, có nút kiểm tra thủ công), hiển thị bản mới và cho phép Admin bấm **1-Click Update** (hot-swap tại chỗ qua [package_fs/mod.rs](../../cms/crates/opendash-engine/src/package_fs/mod.rs), **không cần khởi động lại server**).
   - **Tùy chọn Auto-Update theo từng gói:** Admin có thể bật công tắc tự động cập nhật cho từng Plugin/Theme chính thức cụ thể, chỉ áp dụng cho bản nâng cấp tương thích (`>= 1.0.0`: cùng Major; `0.y.z`: chỉ Patch `0.y.z -> 0.y.w`) và luôn tự động **bỏ qua chờ duyệt tay** khi nhảy Major, thiếu `min_cms_version`, Plugin xin thêm `permissions`/`public_assets`, hoặc phát hiện file trên đĩa bị chỉnh sửa cục bộ.
   - **Rollback 1 chạm & Bảo toàn dữ liệu:** Trước khi swap, hệ thống chụp bản sao lưu 1 thế hệ tại `<site_root>/runtime/update-rollbacks/<kind>/<id_key>/` (kèm `VACUUM INTO` snapshot `database/plugins/<id>.db` nếu là Plugin có DB). Nút **Rollback** khôi phục ngay mã nguồn & khai báo bản cũ trong khi **giữ nguyên toàn bộ dữ liệu DB hiện hành** (`data_preserved: true`), đồng thời vẫn giữ nguyên bản `plugin-pre-update.db` dự phòng trên đĩa để vận hành viên kiểm tra nếu có thay đổi schema DB.

---

## The Problem

Qua kiểm chứng mã nguồn tại `f93ce0e3`, có **8 bài toán kỹ thuật** bắt buộc phải khóa chặt trong thiết kế:

| Rào cản / Điểm nhạy cảm | Vị trí mã nguồn tại `f93ce0e3` | Giải pháp trong đặc tả này |
| :--- | :--- | :--- |
| **Admin SPA bị CSP khóa `connect-src 'self'{origin_token}`** | [public_csp.rs](../../cms/crates/opendash-server/src/routes/public_csp.rs#L212-L221) | Trình duyệt trong `/admin` không thể gọi trực tiếp `opendashcms.com/updates/v1/*`; mọi lượt tải index & package đi qua backend SSRF-safe dùng `PinnedDnsResolver`. |
| **Chỉ kiểm SHA-256 không chống được giả mạo mirror/CDN** | [cloud_library/transport.rs](../../cms/crates/opendash-engine/src/cloud_library/transport.rs#L100-L182) | Feed `index.json` bắt buộc kèm `index.json.sig` ký **Ed25519** (`ring = "=0.17.14"` có sẵn trong `Cargo.lock`) với domain-separation `b"opendash-updates-v1\0"`, monotonic `sequence`, và `expires_at`. |
| **`package_fs::gate()` không tái nhập (self-deadlock) & TOCTOU Code Editor** | [package_fs/mod.rs](../../cms/crates/opendash-engine/src/package_fs/mod.rs#L26-L31), [lifecycle.rs](../../cms/crates/opendash-engine/src/storage/package_installations/lifecycle.rs#L32), [editor_sync.rs](../../cms/crates/opendash-engine/src/storage/theme/editor_sync.rs#L115-L129) | Tách `publish_checked_with_gate` để `updates::{apply, rollback}` chỉ giữ `package_fs::gate().write()` **1 lần duy nhất**, tái kiểm tra `content_digest` + `updated_at` + đĩa trong lock, stage rollback vào `.staging-<tx>` và commit `_updates_state` trong cùng `BEGIN IMMEDIATE` tx. |
| **Package chưa đăng ký / đã unregister (`availability = 'removed'`) & Plugin Schema `1..=3`** | [package_installations/mod.rs](../../cms/crates/opendash-engine/src/storage/package_installations/mod.rs#L87-L113,L131-L152), [lifecycle.rs](../../cms/crates/opendash-engine/src/storage/package_installations/lifecycle.rs#L47-L52,L168-L171,L284-L329) | Mở `PublishPackageOptions` cho cả trường hợp `old.is_none()` lẫn `availability == "removed"` với `folder_slug` thực tế trên đĩa; chuẩn hóa `plugins.provenance_json` theo `draft.source_origin`; yêu cầu plugin trên feed chính thức dùng `manifest_schema == 4` (`accepted_files`) để digest 100% đồng nhất. |
| **Plugin worker/DB lock đang mở khi `VACUUM INTO` / swap & thiếu clear cache block** | [worker_pool.rs](../../cms/crates/opendash-engine/src/plugin/runtime/worker_pool.rs#L216-L237), [runtime_lifecycle.rs](../../cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_lifecycle.rs#L62-L65), [plugin_db/pool.rs](../../cms/crates/opendash-engine/src/storage/plugin_db/pool.rs#L186-L205), [types_cache.rs](../../cms/crates/opendash-engine/src/plugin/manager/types_cache.rs#L195-L200) | Thêm per-plugin pause fence + `PluginManager::drain_and_evict_plugin` chạy **trước** `package_fs::gate().write()` (tránh khóa ngược AB-BA), evict `invalidate_plugin_worker` & đóng `PluginDbManager` pool trước `VACUUM INTO` và swap; xóa cả `BlockTemplateCache` & `ThemeCompositionCache` cho plugin. |
| **Ranh giới crate `opendash-engine` vs `opendash-server` & split `UpdatesService`** | [packages_and_lifecycle.rs](../../cms/crates/opendash-server/src/routes/plugin/packages_and_lifecycle.rs#L4-L39), [state.rs](../../cms/crates/opendash-engine/src/state.rs#L8-L27), [cli_main.rs](../../cms/crates/opendash-server/src/cli_main.rs#L354-L367) | Chuyển `maybe_spawn_projection_recompute` xuống `opendash-engine::storage::plugin_projections` và gắn 1 `Arc<UpdatesService>` dùng chung trực tiếp trên `AppState`. |
| **`routes/merged_extension_routers()` bỏ sót kiểm tra CSRF của `check-standards.py` & RAM 64 MiB** | [check-standards.py](../../cms/scripts/check-standards.py#L807-L814), [operations/types.rs](../../cms/crates/opendash-server/src/routes/operations/types.rs#L158-L207) | Đăng ký `routes/updates/mod.rs` vào `router_files` của `check-standards.py` với handler dùng đường dẫn đầy đủ `crate::routes::updates::...`; stream `/updates/v1/*` bằng `http_body::Body` + `tokio::io::AsyncReadExt` (mẫu `FileStreamBody`, `0` crate mới) thay vì đọc 64 MiB vào RAM. |
| **Trần LOC (`ThemesPanel.tsx` `587/600`, `App.tsx` `867/879`) & RBAC Dashboard** | [ThemesPanel.tsx](../../cms/admin/src/features/themes/ThemesPanel.tsx), [App.tsx](../../cms/admin/src/App.tsx#L635), [DashboardPage.tsx](../../cms/admin/src/features/dashboard/DashboardPage.tsx) | Đặt giao diện chính tại `cms/admin/src/features/updates/` (strict Style A), gắn pill ở `ThemeRevisionActions.tsx`, truyền `isAdmin` vào `DashboardPage.tsx` để Editor không gọi endpoint Admin. |

---

## Goals

1. **Core Release Notifier (An toàn, Không tự ghi đè binary):**
   - Phát hiện kênh triển khai hiện tại (`docker`, `linux_systemd`, `macos`, `windows`) dựa trên `BindMode::ContainerProxy` ([config.rs](../../cms/crates/opendash-engine/src/config.rs#L20-L32)), marker container (`/.dockerenv` / biến `container`) và `cfg!(target_os)`, hiển thị changelog + cảnh báo bảo mật + lệnh nâng cấp copy được đúng theo kênh (`cms/deploy/get-opendash.sh`, `cms/deploy/install.ps1`).
   - Không có bất kỳ endpoint, worker hay CLI ẩn nào tự tải hoặc thay thế file thực thi Core từ Web Admin.
2. **Bảo mật chuỗi cung ứng Ed25519 + Chống SSRF + Chống Rollback/Freeze Feed (`0` crate mới):**
   - Dùng `ring::signature` (`0.17.14` có sẵn trong `cms/Cargo.lock`) xác thực `index.json.sig` với `OFFICIAL_UPDATE_PUBKEYS` (`primary` + `Option<[u8; 32]>` `next` + `REVOKED_UPDATE_KEY_IDS`), từ chối khóa toàn số 0.
   - Mọi request đi ra ngoài dùng `resolve_and_pin_addrs_async` + `PinnedDnsResolver`, `.pool_max_idle_per_host(0)`, `.redirect(Policy::none())`, `.no_proxy()`, `.https_only(true)` (chỉ cho loopback HTTP khi `OPENDASH_UPDATES_ALLOW_LOOPBACK=1` và `is_loopback_host(base_url)`; biến test `OPENDASH_UPDATES_TEST_PUBKEY_HEX` chỉ có hiệu lực fail-closed trong đúng điều kiện loopback đó).
   - Xác thực `sig.schema_version == 1`, `index.schema_version == 1`, `generated_at < expires_at <= 30d`, `now < expires_at`, `sequence >= last_verified_sequence`, và validate toàn bộ DTO **trước khi** cập nhật RAM cache hay tăng `last_verified_sequence`.
3. **Hot-Swap Zero-WSOD, Bảo vệ Code Sửa Tay & Rollback 1 chạm:**
   - Preflight toàn phần gói `.zip` (`parse_theme_zip` hoặc `PluginPackage::from_zip_default_engine` + SemVer 2.0.0 `min_cms_version` + permission/asset delta + phát hiện sửa đổi cục bộ) ngoài lock; khóa chặt `expected_version` & `expected_content_digest` từ modal UI đến khi commit.
   - Áp dụng đồng bộ các hàng rào (`is_calendar`, `recovery_safe_mode`, `!dev_overlay_active`, `!STARTER_THEME_ID`) cho cả `apply`, `rollback`, và `policy`.
   - Lưu snapshot 1 thế hệ tại `<site_root>/runtime/update-rollbacks/<kind>/<id_key>/` (chụp sau commit DB qua `.staging-<tx>`, giữ lại `plugin-pre-update.db` dự phòng sau rollback và cảnh báo nếu schema DB plugin thay đổi).
4. **Hạ tầng phát hành Feed Tĩnh Zero-Proxy trên `opendashcms.com`:**
   - Cung cấp CLI `opendash updates keygen` + `opendash updates sign-index`, script `cms/scripts/build-updates-feed.py` (`--self-test`, `--check`), route streaming `GET /updates/v1/{*rel_path}` và tài liệu `docs/operations/updates-feed-publishing.md`.

---

## Non-Goals

- **Không tải hay tự nâng cấp binary Core CMS (`opendash` / `opendash.exe`) từ Web Admin hoặc cron nền:** Admin VPS/Desktop tự chạy lệnh nâng cấp theo [self-hosting.md](../operations/self-hosting.md).
- **Chưa hỗ trợ nguồn cập nhật bên thứ 3 (`update_url` trong `theme.json`/`plugin.json`) trong Giai đoạn 1:** Chỉ hỗ trợ kho chính thức OpenDash (`OPENDASH_UPDATES_URL` mặc định `https://opendashcms.com/updates/v1/`).
- **Không tự động nâng cấp nhảy Major version, `0.y -> 0.(y+1)`, prerelease, hoặc tự duyệt tăng quyền/mở rộng `public_assets` của Plugin:** Luôn dừng lại chờ Admin xác nhận rõ ràng trong modal.
- **Không lưu lịch sử nhiều thế hệ gói (`N > 1`) hoặc tự ghi đè ngược `database/plugins/<id>.db` khi Rollback:** Rollback mã nguồn luôn giữ nguyên dữ liệu DB hiện hành (`data_preserved: true`).
- **Không tạo SQL migration mới (`0` migration) và không thêm crate/npm dependency ngoài mới.**

---

## Alternatives Considered

| Phương án đã cân nhắc | Lý do chọn / từ chối |
| :--- | :--- |
| **Gọi GitHub Releases API (`api.github.com`) trực tiếp từ từng site OpenDash** | **Từ chối.** Bị giới hạn `60 req/giờ/IP` không token (dễ nghẽn sau NAT), không hỗ trợ danh mục tập trung Theme/Plugin chính thức kèm chữ ký Ed25519 offline và `sequence` chống rollback. |
| **Cho Web Admin tự tải và ghi đè binary Core ngay trên Linux VPS** | **Từ chối (Owner chốt 2026-12-06).** Vi phạm `ProtectSystem=strict` / non-root `distroless` trong [M8_OPERATIONS_RELEASE.md](../archive/contracts/M8_OPERATIONS_RELEASE.md#L86-L88) và rủi ro multi-site dùng chung binary; Core chỉ thông báo + đưa lệnh CLI/Docker chuẩn. |
| **Tạo bảng SQLite mới `official_update_state` / `package_rollbacks`** | **Từ chối.** Tốn thêm 1 SQL migration và `compiled_schema_budget` trong khi cấu hình/high-water mark đặt gọn vào `site_global_option_values` (`0048`), kiểm toán dùng `activity_logs`, và payload rollback nằm trong `runtime/update-rollbacks/` cùng ổ đĩa. |
| **Đưa `"update_url"` bên thứ 3 ngay trong Đợt 1** | **Từ chối (Owner chốt 2026-12-06).** Tập trung khóa chặt chuỗi cung ứng kho chính thức Ed25519 và UX hoàn chỉnh ở Giai đoạn 1; `"update_url"` + TOFU key pinning sẽ tách sang đặc tả pha sau. |

---

## Non-Functional Requirements

- **Hiệu năng & Bộ nhớ:**
  - `GET /api/admin/updates/summary` và `GET /api/admin/updates` (khi không truyền `?refresh=true`) không chặn I/O mạng; phục vụ từ RAM cache `< 5 ms`.
  - `GET /updates/v1/{*rel_path}` truyền phát file `.zip` theo từng khối `64 KiB` qua `http_body::Body` + `tokio::io::AsyncReadExt` + `axum::body::Body::new` (cùng mẫu `FileStreamBody` trong [operations/types.rs](../../cms/crates/opendash-server/src/routes/operations/types.rs#L158-L207), `0` crate mới, không nạp cả `64 MiB` vào RAM), tương thích mục tiêu RSS `<= 256 MiB` của M8 ([M8_OPERATIONS_RELEASE.md](../archive/contracts/M8_OPERATIONS_RELEASE.md#L94)).
  - Giới hạn tải outbound: `index.json <= 2 MiB`, `index.json.sig <= 4 KiB`, Theme `.zip <= 64 MiB`, Plugin `.zip <= 5 MiB`; timeout `connect = 5s`, `index = 15s`, `package = 60s`; ngắt stream ngay khi vượt `min(cap, release.zip_size_bytes)`.
  - **0s** giữ `MutationLease` hoặc `package_fs::gate().write()` khi gọi HTTP tải feed/.zip hoặc compile thử `wasmi`/`boa`/`minijinja`.
- **Bảo mật & Cách ly:**
  - Chữ ký Ed25519 offline (`ring 0.17.14`), chống SSRF (`PinnedDnsResolver`, tắt redirect/proxy, HTTPS-only trừ loopback opt-in), chống replay `sequence`, chống freeze `expires_at`, và bảo vệ file/thư mục rollback bằng `ensure_private_directory_tree` / `ensure_no_reparse_or_symlink`.
  - Khi `recovery_safe_mode == true`: chặn 100% kết nối outbound (`503`) và chặn mọi mutation (`PUT policy`, `POST apply`, `POST rollback`), trong khi `GET /api/admin/updates` (không `?refresh=true`) và `/summary` vẫn trả `200 OK` ở chế độ chỉ đọc. Khi `OPENDASH_UPDATES_DISABLED=1` (và không ở Safe Mode): chặn kết nối outbound (`?refresh=true` trả `503`) và chặn `POST apply` (`503`), nhưng vẫn cho phép Admin xem trạng thái cục bộ, chỉnh `PUT policy`, và chạy `POST rollback` cục bộ.
- **Khả năng Bảo trì & Ràng buộc Codebase:**
  - `opendash-core` thuần `{serde, serde_json, url}`; 100% SQLite queries nằm trong `opendash-engine/src/storage/updates.rs` & `package_installations/`; mọi file `.rs`/`.ts`/`.tsx` mới `<= 600` LOC; `ThemesPanel.tsx <= 592` LOC; `App.tsx <= 879` LOC; `check-standards.py`, `check-plans.py`, `check_admin_style_a.py` (strict) và `check-i18n.mjs --strict` đạt `0` lỗi.

---

## Open Questions

Tất cả các câu hỏi sản phẩm và ranh giới bảo mật đã được Owner chốt rõ ngày 2026-12-06:

- **Core Update trên VPS & Desktop:** Chỉ thông báo bản Core mới và hiển thị lệnh cập nhật theo từng môi trường trong Web Admin; Admin VPS/Desktop tự chạy lệnh nâng cấp bên ngoài.
- **Nguồn kho gói (Giai đoạn 1):** Chỉ dùng Kho Chính thức của OpenDash trước (`https://opendashcms.com/updates/v1/`); mở rộng `"update_url"` bên thứ 3 để ở giai đoạn sau.
- **Mặc định tự động hóa:** Tự động kiểm tra nền định kỳ + thông báo bản mới + 1-Click Update làm mặc định, kèm công tắc tùy chọn bật Auto-Update cho từng Theme/Plugin ở các bản nâng cấp tương thích và nút tắt kiểm tra cập nhật hoàn toàn.

---

## Critical User Journeys (CUJs)

### CUJ 1: Admin xem Thông báo Core mới và Sao chép Lệnh Nâng cấp
- **Given:** Site đang chạy Core `0.1.1` (ví dụ trong Docker hoặc Linux VPS `systemd`), feed chính thức phát hành `core.latest_version = "0.2.0"` với `security_advisory: true` và `changelog_highlights`.
- **When:** Admin đăng nhập `/admin`, thấy banner thông báo trên Dashboard hoặc vào **Utilities → Updates** (`#/tools/updates`).
- **Then:** Trang hiển thị thẻ **Core CMS** với phiên bản hiện tại (`0.1.1`), bản mới (`0.2.0`), tóm tắt changelog, và khối lệnh nâng cấp chuẩn xác theo môi trường đang chạy kèm nút **Copy command**; Editor không thấy banner và không gọi API cập nhật; tuyệt đối không có nút tải/ghi đè binary Core trực tiếp từ web.

### CUJ 2: 1-Click Update Plugin/Theme Chính thức & Rollback 1 chạm
- **Given:** Site đã cài đặt plugin chính thức `opendash-commerce` phiên bản `1.0.0` (hoặc theme chính thức `editorial-folio` `1.1.0`) và feed đã ký Ed25519 có bản `1.0.1` (`1.2.0`) tương thích với `min_cms_version`.
- **When:** Admin bấm **Update to 1.0.1** tại `#/tools/updates`.
- **Then:** Server tải `.zip` qua `PinnedDnsResolver`, xác thực Ed25519 của index + `zip_size_bytes` + `zip_sha256`, compile thử toàn bộ Wasm/JS/Jinja2 ngoài `MutationLease`, sau đó trong 1 cửa sổ khóa ngắn thực hiện drain worker + `evict_plugin` + `VACUUM INTO` snapshot DB plugin + swap qua `package_fs` + cập nhật `_updates_state.installed_official_digests` đồng-transaction + promote `runtime/update-rollbacks/plugin/<id_key>/` + nạp lại toàn bộ cache/worker **không cần restart server** + ghi `activity_logs` (`package.updated`). Nếu Admin bấm **Rollback to 1.0.0**, server khôi phục nguyên trạng mã nguồn `1.0.0` trong khi **giữ nguyên dữ liệu hiện hành** trong `database/plugins/opendash-commerce.db` và vẫn giữ `plugin-pre-update.db` dự phòng.

### CUJ 3: Chống Sửa Đè Code Editor, Pinning Ứng viên & Chống Leo thang Quyền
- **Given:** Admin đã chỉnh sửa trực tiếp file template trong **Theme Code Editor** (hoặc Plugin bản mới xin thêm `permissions`/`public_assets`), hoặc feed cập nhật lên phiên bản khác trong lúc modal xác nhận đang mở.
- **When:** Scheduler nền kiểm tra cập nhật hoặc Admin bấm Update thủ công.
- **Then:** Scheduler nền **bỏ qua không tự cập nhật** gói bị sửa tay hoặc đổi quyền/asset và ghi trạng thái rõ trên `#/tools/updates`. Khi Admin bấm tay, giao diện hiển thị `<ModalDialog>` liệt kê `modified_files` / `permission_changes` và gửi kèm `expected_version` + `expected_content_digest`; nếu feed vừa đổi bản mới chưa được xác nhận, backend trả `409 Conflict` (`update_candidate_changed`) và nếu người dùng vừa sửa Code Editor giữa lúc tải (Pha 1 → Pha 2), backend trả `412 Precondition Failed` chống đè ngầm.

### CUJ 4: Auto-Update Nền cho Bản vá An toàn & Ngắt Hoàn toàn khi Safe Mode / Opt-Out
- **Given:** Admin bật công tắc **Auto-update** cho plugin `opendash-seo` (`1.0.0`), sau đó feed phát hành bản vá `1.0.1` hợp lệ, đã ký Ed25519, giữ nguyên `permissions`/`public_assets` và không có sửa đổi cục bộ.
- **When:** Đến chu kỳ chạy scheduler nền của `opendash`.
- **Then:** Server tự động cập nhật `opendash-seo` lên `1.0.1` kèm snapshot rollback `1.0.0` và ghi nhật ký `package.auto_updated` trong `activity_logs`. Ngược lại, khi `recovery_safe_mode = true`, `OPENDASH_UPDATES_DISABLED=1`, hoặc `check_enabled = false`, không có kết nối outbound nào được thực hiện và `#/tools/updates` vẫn đọc được policy & rollback cục bộ (với thông báo trạng thái đã tắt).

---

## Technical Plan (Architecture)

### 1. Hợp đồng Dữ liệu Thuần Rust & Luật SemVer (`cms/crates/opendash-core/src/updates/`)

Tách hoàn toàn kiểu dữ liệu, kiểm tra URL và luật SemVer/Auto-Update vào `opendash-core` (chỉ dùng `{serde, serde_json, url}`, `0` I/O/SQL/crypto, tuân thủ [check-standards.py](../../cms/scripts/check-standards.py#L702-L710)):

- **Remote Feed DTOs (không gắn `#[serde(deny_unknown_fields)]` để tương thích tiến về sau):**
  - `OfficialPackageKind` (`#[serde(rename_all = "snake_case")]`): `Theme | Plugin`.
  - `UpdatesIndexV1`:
    - `schema_version: u8` (`1`)
    - `sequence: u64` (`>= 1`, bắt buộc tăng đơn điệu)
    - `generated_at: String`, `expires_at: String` (RFC 3339 UTC)
    - `core: CoreReleaseChannelV1` (`latest_version`, `released_at`, `security_advisory: bool`, `release_url: String`, `changelog_highlights: Vec<String>`)
    - `packages: Vec<OfficialPackageReleaseV1>` (`<= 500` mục, duy nhất theo `(kind, package_id)`)
  - `OfficialPackageReleaseV1`:
    - `kind: OfficialPackageKind`, `package_id: String`, `slug: String`, `name: String`, `version: String`
    - `min_cms_version: Option<String>`, `released_at: Option<String>`, `security_advisory: bool`
    - `changelog_summary: Option<String>`, `release_url: Option<String>`
    - `download_url: String` (tương đối hoặc cùng origin dưới `base_url`)
    - `zip_sha256: String` (`64` hex), `zip_size_bytes: u64`
    - `content_digest: String` (`64` hex theo chuẩn `compute_canonical_file_map_digest`)
    - `known_version_digests: BTreeMap<String, String>` (tối đa `32` cặp `version -> 64-hex content_digest`)
  - `UpdatesIndexSignatureV1`: `{ schema_version: u8, key_id: String, algorithm: String, signature_base64: String }`.
- **Chuẩn SemVer 2.0.0 (`updates/semver.rs`):**
  - *Lưu ý tái sử dụng:* `cloud_library::validation::parse_semver_triplet` ([validation.rs](../../cms/crates/opendash-core/src/cloud_library/validation.rs#L27-L50)) cắt bỏ phần `-pre`/`+build`, khiến `0.2.0-rc.1 == 0.2.0`. Vì Update Center bắt buộc phân biệt prerelease, `updates::semver::SemverVersion` phân tích đầy đủ `major.minor.patch[-prerelease][+build]` theo SemVer 2.0.0 (`None > Some(pre)` khi so sánh precedence; chuẩn hóa chuỗi prerelease theo định danh số vs chuỗi).
  - `cms_satisfies_min_version_strict(current: &str, min_required: Option<&str>)` kiểm tra `current >= min_required`.
  - `is_auto_update_eligible(current: &str, candidate: &str) -> Result<bool, UpdatesCoreError>`:
    - Phải thỏa `candidate > current` và `candidate.pre.is_none()` (không auto-update sang bản beta/rc).
    - `current.major >= 1`: chỉ cho phép `candidate.major == current.major` (cho phép `minor` & `patch`).
    - `current.major == 0`: chỉ cho phép `candidate.major == 0 && candidate.minor == current.minor && candidate.patch > current.patch` (chỉ vá `patch`).
- **Kiểm tra An toàn URL (`updates/validation.rs`):**
  - `resolve_safe_update_url(base_url, raw)`: dùng lại quy tắc chặt của `resolve_safe_cloud_asset_url` ([validation.rs#L411-L454](../../cms/crates/opendash-core/src/cloud_library/validation.rs#L411-L454)), **đồng thời** từ chối thêm `?query` và `#fragment` (`resolved.query().is_some()` bị chặn) để ép tải đúng tệp tĩnh dưới `base_url.path()`.
  - `validate_public_release_note_url(raw)`: chấp nhận URL `https://` (hoặc `http://` loopback ở test), không userinfo/control chars, chỉ dùng render link UI (`rel="noopener noreferrer"`), không fetch phía server.
  - `validate_updates_index(index: &UpdatesIndexV1)` kiểm tra `schema_version == 1`, `sequence >= 1`, `packages.len() <= 500`, không trùng `(kind, package_id)`, `valid_package_id`, `valid_package_slug`, `SemverVersion` hợp lệ, `zip_sha256` & `content_digest` đúng `64` hex thường, `zip_size_bytes > 0` và `<= V2_MAX_THEME_ZIP_BYTES` (`64 MiB` cho theme) hoặc `<= MAX_PLUGIN_ZIP_BYTES` (`5 MiB` cho plugin), `known_version_digests.len() <= 32`.

### 2. Xác thực Ed25519, Chống SSRF, RAM Cache & Shared `AppState` (`updates/`, `state.rs`)

- **Shared Service trên `AppState` (`cms/crates/opendash-engine/src/state.rs#L8-L27`):**
  - Thêm field `pub updates_service: Arc<crate::updates::UpdatesService>` vào `AppState` (cùng `impl FromRef<AppState> for Arc<UpdatesService>`), khởi tạo 1 lần duy nhất tại `cli_main.rs` (và các test constructor) bằng `UpdatesService::from_env(recovery.clone())` rồi dùng chung cho cả `updates::scheduler` lẫn mọi HTTP handler (`routes/updates/`).
- **Crypto Ed25519 (`updates/crypto.rs`):**
  - Đưa `ring = "=0.17.14"` (đã có sẵn tại `cms/Cargo.lock#L2626-L2638`) lên `[workspace.dependencies]` trong `cms/Cargo.toml` và `cms/crates/opendash-engine/Cargo.toml` (`0` crate mới).
  - Khóa công khai nhúng sẵn:
    - `pub const OFFICIAL_UPDATE_PUBKEYS: &[(&str, Option<[u8; 32]>)]` gồm `"opendash-2026-primary"` (khóa Ed25519 thật sinh bởi `opendash updates keygen` trước khi hoàn tất `S01` — từ chối nếu bất kỳ phần tử nào là `[0u8; 32]`) và `"opendash-2026-next"` (`None` cho tới đợt xoay khóa).
    - `pub const REVOKED_UPDATE_KEY_IDS: &[&str] = &[];` để thu hồi khóa cũ tức thì nếu cần.
  - **Test key cô lập (`OPENDASH_UPDATES_TEST_PUBKEY_HEX`):** Chỉ được nạp khi **đồng thời** `allow_loopback == true` (`OPENDASH_UPDATES_ALLOW_LOOPBACK=1`) **VÀ** `is_loopback_host(base_url)` là true (tái sử dụng `cloud_library::transport::is_loopback_host`). Nếu biến này có giá trị nhưng sai 64-hex hoặc toàn số `0`, hệ thống **fail closed** (`503 Service Unavailable`) thay vì fallback về khóa thật. Khi hợp lệ trên loopback, test key thay thế danh sách tin cậy cho riêng test host đó (chấp nhận mọi `key_id` không rỗng khớp mẫu `[a-z0-9._-]{1,64}` ký bằng test private key). Hoạt động đồng nhất cả debug lẫn `--release` E2E trên loopback, và bị bỏ qua 100% ở mọi URL không phải loopback.
  - **Trình tự xác thực bắt buộc trước khi tin cậy feed:**
    1. Parse `UpdatesIndexSignatureV1` (`<= 4 KiB`), kiểm `schema_version == 1`, `algorithm == "ed25519"`, `key_id` không rỗng & không nằm trong `REVOKED_UPDATE_KEY_IDS`, giải mã 64 byte chữ ký bằng `crate::media::decode_base64_bounded(&sig.signature_base64, 64)`.
    2. Xác thực `UnparsedPublicKey::new(&ED25519, &pubkey).verify(&[b"opendash-updates-v1\0", raw_index_bytes].concat(), &sig_bytes)`.
    3. Parse RFC 3339 bằng `jiff::Timestamp`: bắt buộc `generated_at < expires_at`, `expires_at - generated_at <= 30 ngày`, và `now < expires_at` (`stale_update_feed`).
    4. Kiểm tra `index.sequence >= stored_state.last_verified_sequence` (`feed_rollback_detected`).
    5. Parse & chạy `validate_updates_index(&index)` + xác thực toàn bộ `download_url` bằng `resolve_safe_update_url(base_url, &pkg.download_url)` **trước khi** ghi RAM cache hoặc ghi `last_verified_sequence` vào SQLite.
  - Khi server upstream trả `304 Not Modified`: bắt buộc kiểm tra lại `now < cached.expires_at` và `cached.sequence >= stored_state.last_verified_sequence`; nếu bản cache đã quá hạn `expires_at`, từ chối `stale_update_feed` thay vì gia hạn TTL ảo.
- **Anti-SSRF Transport (`updates/transport.rs`, `updates/service.rs`):**
  - Biến môi trường: `OPENDASH_UPDATES_URL` (mặc định `https://opendashcms.com/updates/v1/`), `OPENDASH_UPDATES_ALLOW_LOOPBACK`, `OPENDASH_UPDATES_DISABLED`, `OPENDASH_UPDATES_TEST_PUBKEY_HEX`.
  - Tạo HTTP client per-request dùng `resolve_and_pin_addrs_async` + `PinnedDnsResolver`, `.pool_max_idle_per_host(0)`, `.redirect(Policy::none())`, `.no_proxy()`, `.https_only(true)` (trừ loopback hợp lệ).
  - Giới hạn byte đọc streaming: `index.json <= 2 MiB`, `index.json.sig <= 4 KiB`, Theme `.zip <= 64 MiB` (`V2_MAX_THEME_ZIP_BYTES`), Plugin `.zip <= 5 MiB` (`MAX_PLUGIN_ZIP_BYTES`), ngắt stream ngay khi vượt `min(cap, release.zip_size_bytes)`. Timeout: `connect = 5s`, `index = 15s`, `package = 60s`.
  - `UpdatesService` giữ RAM cache `TTL = 12h` + `ETag`, `refresh_gate` (`15s` cooldown singleflight), `apply_semaphore = Semaphore(1)` (`try_acquire_owned` cho HTTP handler trả `409 Conflict` `update_in_progress` nếu có tác vụ khác đang chạy; `acquire` cho background scheduler).
- **Nhận diện Kênh Triển khai Core (`DeploymentChannel`):**
  - `docker`: khi `runtime_config.bind_mode == BindMode::ContainerProxy` HOẶC `Path::new("/.dockerenv").exists()` HOẶC env `container` không rỗng.
  - Ngược lại theo OS thực tế: `linux_systemd` (`cfg!(target_os = "linux")`), `macos` (`cfg!(target_os = "macos")`), `windows` (`cfg!(target_os = "windows")`).
  - Lệnh nâng cấp chuẩn theo [get-opendash.sh](../../cms/deploy/get-opendash.sh) & [install.ps1](../../cms/deploy/install.ps1) cho version `V` (`vX.Y.Z`):
    - `docker`: `docker compose pull && docker compose up -d`
    - `linux_systemd`: `curl -fsSL https://github.com/thientran2359/opendash-cms/releases/latest/download/install.sh | sudo sh -s -- --upgrade --version {V} --confirm-backup`
    - `macos`: `curl -fsSL https://github.com/thientran2359/opendash-cms/releases/latest/download/install.sh | sh -s -- --cli-only --version {V}`
    - `windows`: `& ([scriptblock]::Create((irm https://github.com/thientran2359/opendash-cms/releases/latest/download/install.ps1))) -Version {V}`

### 3. Lưu trữ Không Migration, Two-Stage Atomic Apply & Rollback (`storage/updates.rs`, `package_installations/`, `updates/`)

- **Lưu trữ `0` Migration (`storage/updates.rs`):**
  - Lưu trong `site_global_option_values` (`0048`):
    - `_updates_policy`: `{ schema_version: 1, check_enabled: bool, auto_update_packages: Vec<String> }` (mỗi mục dạng `"theme:<id>"` hoặc `"plugin:<id>"`, sort + dedup, tối đa `256`).
    - `_updates_state`: `{ schema_version: 1, last_verified_sequence: u64, last_checked_at: Option<String>, last_auto_run_at: Option<String>, last_error: Option<String>, last_verified_key_id: Option<String>, installed_official_digests: BTreeMap<String, String> }`.
  - Mọi cập nhật DB từ `GET ?refresh=true` hay background scheduler đều đi qua `coordinator.admit_mutation()` ngắn sau khi HTTP verify hoàn tất ([M8_OPERATIONS_RELEASE.md#L28](../archive/contracts/M8_OPERATIONS_RELEASE.md#L28)).
- **Công thức Digest Canonical & Chuẩn Gói Chính thức:**
  - `compute_canonical_file_map_digest` ([storage/theme/types.rs#L127-L149](../../cms/crates/opendash-engine/src/storage/theme/types.rs#L127-L149)): với từng `(rel_path, content)` theo thứ tự từ điển, băm `rel_path || "\0" || sha256_hex(content) || "\0" || u64_le(content.len()) || "\n"`.
  - Để đảm bảo 100% khớp byte digest giữa Python `build-updates-feed.py` và Rust, **tất cả Plugin chính thức trên feed bắt buộc dùng `manifest_schema == 4`** (`accepted_files` giữ nguyên map file gốc từ ZIP không re-serialize JSON hay bỏ `README.md`).
  - Khi băm thư mục trên đĩa để phát hiện sửa đổi cục bộ (`local_modified`) hoặc chụp rollback:
    - Với Theme: dùng logic đọc lọc `is_ignored_theme_entry` như `scan_folder_themes` / `editor_sync`.
    - Với Plugin: đọc thư mục có `ensure_no_reparse_or_symlink` và bỏ qua các tệp rác OS (`.DS_Store`, `Thumbs.db`, `desktop.ini`) một cách nhất quán (cả lúc `local_modified` hash lẫn `from_dir_default_engine` rollback preflight).
- **Bảo toàn Giới hạn Hiện hành & Mở Rộng `package_installations` An Toàn (`package_installations/{mod.rs, lifecycle.rs}`):**
  - Tách helper nội bộ `publish_checked_with_gate(..., _gate: &tokio::sync::RwLockWriteGuard<'_, ()>)` và `delete_with_preconditions_with_gate(...)`; giữ nguyên signature công khai `publish` / `publish_install` / `save_in_tx` với `PublishPackageOptions::default()`.
  - Thêm `PublishPackageOptions { allow_official_public_asset_expansion: bool, allow_adopt_existing_folder: bool }`:
    - Chỉ `updates::{apply, rollback}` bật các cờ này sau khi đã xác thực Ed25519 hoặc đọc rollback nội bộ.
    - Khi `allow_adopt_existing_folder == true` và `(old.is_none() || old.as_ref().is_some_and(|p| p.availability == "removed")) && root.join(&draft.folder_slug).exists()`: giữ `expected_generation = old.map_or(0, |p| p.install_generation)` và đặt `operation = "update"` để `package_fs::prepare` giữ bản trên đĩa vào `.staging/<tx>/old`.
    - Trong `register` (`lifecycle.rs#L168-L171`): đặt `provenance` phản ánh đúng `draft.source_origin` (`{"source": draft.source_origin, "folder_slug": draft.folder_slug}`).
    - Thêm `post_commit` callback / truyền `Option<(&str, &str)>` (`official_digest_update`) vào `register_with_options` để cập nhật `_updates_state.installed_official_digests` **trong cùng `BEGIN IMMEDIATE` transaction** với `installed_packages`, loại bỏ hoàn toàn split commit.
- **Tách `maybe_spawn_projection_recompute` & Rút Worker theo Từng Plugin (`plugin_projections/`, `plugin/manager`, `runtime_lifecycle.rs`):**
  - Chuyển `maybe_spawn_projection_recompute` từ `opendash-server/src/routes/plugin/packages_and_lifecycle.rs#L4-L39` sang `opendash-engine/src/storage/plugin_projections/mod.rs` để cả `routes::plugin` lẫn `updates::{apply, rollback, scheduler}` đều gọi được mà không vi phạm ranh giới crate.
  - Thêm bộ đếm worker đang chạy **theo từng `plugin_id`** (`active_plugin_workers: BTreeMap<String, usize>`) + cờ `draining_plugins: HashSet<String>` (RAII `PluginUpdateFenceGuard`) trong `PluginManager` cùng hàm `PluginManager::drain_and_evict_plugin(&self, plugin_id: &str, max_wait: Duration) -> ApiResult<PluginUpdateFenceGuard>`:
    - Đặt cờ draining chặn các lệnh dispatch mới vào riêng `plugin_id` (`409 plugin_busy`), chờ riêng các worker của `plugin_id` đó + `!active_action_leases.contains(&RuntimeOwner::plugin(plugin_id))` về `0` (tối đa `5s`), gọi `self.runtime.invalidate_plugin_worker(plugin_id).await` (tại [runtime_lifecycle.rs#L63](../../cms/crates/opendash-engine/src/plugin/runtime/store_limits/runtime_lifecycle.rs#L63)), và gọi `self.plugin_db().evict_plugin(plugin_id).await` để đóng mọi handle SQLite trên `database/plugins/<id>.db`.
    - **Thứ tự khóa bắt buộc (chống AB-BA deadlock & nghẽn storefront):** `drain_and_evict_plugin` phải chạy **trước** khi chiếm `package_fs::gate().write()` (giữ `PluginUpdateFenceGuard` xuyên qua cửa sổ Pha 2 cho tới khi swap xong) để một worker đang chờ `package_fs::gate().read()` không bao giờ bị khóa chéo bởi thread đang giữ `package_fs::gate().write()`.
- **Quy trình `updates::apply` (Pha 1 Ngoài Lock → Drain Plugin → Pha 2 Trong 1 Cửa sổ Khóa Duy nhất):**
  - **Pha 1 (Ngoài `MutationLease`, ngoài `PluginUpdateFenceGuard` và ngoài `package_fs::gate()`):**
    1. Kiểm tra điều kiện: Storage Format 2 (`is_calendar`, else `409`), `!recovery.is_safe_mode()` (`503`), `!OPENDASH_UPDATES_DISABLED` (`503`), `!dev_overlay_active(kind, id)` (`409`), `id != STARTER_THEME_ID` (`409`).
    2. Lấy/verify index từ `UpdatesService`, tìm `release` cho `(kind, package_id)`, kiểm tra `expected_version == release.version && expected_content_digest == release.content_digest` (`409 updates.candidate_changed` nếu lệch khi manual apply).
    3. Xác định `folder_slug`: nếu đã đăng ký lấy `installed.folder_slug`; nếu chưa đăng ký tìm trong `scan_folder_themes` / `scan_folder_plugins` khớp `package_id` (lỗi `409 updates.invalid_request` / `duplicate_folder_package` nếu có `>= 2` thư mục trùng ID); nếu chưa cài lấy `release.slug`. Ghi nhận `snapshot_meta = (install_generation, content_digest, updated_at, disk_digest)` để tái kiểm ở Pha 2.
    4. Kiểm tra `min_cms_version`, `confirm_major_upgrade` (nếu nhảy Major hoặc `0.y -> 0.(y+1)`), `permission_changes` (`PluginPermissions` so sánh theo tập hợp canonical + danh sách `public_assets` mới mở rộng — bắt buộc `confirm_permission_changes: true` khi manual và chặn khi auto-update), và `local_modified` (`modified_files` — bắt buộc `allow_overwrite_modified: true` khi manual và chặn khi auto-update).
    5. Tải `.zip`, kiểm `len == release.zip_size_bytes` và `Sha256 == release.zip_sha256`, validate toàn phần (`parse_theme_zip` hoặc `PluginPackage::from_zip_default_engine`), xác thực `pkg.id`, `pkg.version == release.version`, `manifest_schema == 4` (nếu plugin), và `content_digest == release.content_digest`, rồi tạo sẵn `PackageDraft` & map file.
  - **Bước chuyển tiếp Drain (Ngoài `package_fs::gate().write()`):**
    - Nếu là Plugin: gọi `let _fence = state.plugin_manager.drain_and_evict_plugin(&package_id, Duration::from_secs(5)).await?;`.
  - **Pha 2 (Chiếm `coordinator.admit_mutation()` (trả `503 + Retry-After: 3` qua `MutationAdmissionError::into_response` nếu bảo trì), rồi chiếm `package_fs::gate().write()` ĐÚNG 1 LẦN):**
    1. Tái kiểm tra DB (`installed_packages`) & re-hash thư mục trên đĩa khớp `snapshot_meta` (`412 Precondition Failed` nếu có edit Code Editor/MCP/REST xen vào giữa Pha 1 & Pha 2!).
    2. Thu thập bản cũ trên đĩa vào `<site_root>/runtime/update-rollbacks/<kind>/.staging-<tx>/files/` kèm `snapshot.json` (gồm `schema_version: 1`, `rollback_available: true`, `kind`, `package_id`, `folder_slug`, `previous_version`, `previous_source_origin` chỉ `"zip" | "folder"`, `previous_content_digest`, `previous_file_digests: BTreeMap<String, String>`, `was_registered: bool`, `target_version`, `had_plugin_db_snapshot`, `plugin_db_schema_fingerprint: Option<String>`, `created_at`). Nếu là Plugin và `db_path.is_file()` (sau `ensure_no_reparse_or_symlink(&db_path)`), chạy `vacuum_into_plugin_db_snapshot(&db_path, &stage_dir.join("plugin-pre-update.db"))` (dọn `.staging-<tx>` ngay nếu lỗi).
    3. Gọi `publish_checked_with_gate` + `register_with_options` (cùng tx cập nhật `_updates_state.installed_official_digests`). Nếu lỗi trước commit DB, `journal.rollback()` + xóa `.staging-<tx>` (giữ nguyên vẹn bản rollback cũ nếu có!).
    4. Khi DB commit thành công: promote `.staging-<tx>` → `<site_root>/runtime/update-rollbacks/<kind>/<id_key>/` (swap nguyên tử an toàn Windows/Unix qua `.prev-<tx>`), rồi gọi `journal.finish()`.
    5. Nạp lại đầy đủ runtime (cho cả Theme lẫn Plugin xóa `BlockTemplateCache::global().clear()`, `ThemeCompositionCache::global().clear()`, `state.render_cache.clear()`, `SiteCacheEpoch::global().bump()`, `CatalogRegistry::reload_site_with_active_packages`, `content_registry`, `invalidate_live_theme_cache` / `PluginManager::invalidate_cache` + `maybe_spawn_projection_recompute`).
    6. Ghi `activity_logs` đủ 17 trường của `NewActivityLog`.
- **Quy trình `updates::rollback` (Đồng bộ Precondition, Thứ tự Lock & An toàn State/DB):**
  - Áp dụng **đúng tập điều kiện tiên quyết** như `updates::apply`: `is_calendar`, `!recovery.is_safe_mode()` (`503`; riêng `OPENDASH_UPDATES_DISABLED=1` **vẫn cho phép** rollback cục bộ), `!dev_overlay_active`, `!STARTER_THEME_ID`, plus `expected_generation == installed.install_generation` (`412`).
  - Đọc `snapshot.json` qua `package_fs::read_json` (`<= 8 MiB`, không symlink), kiểm tra `snapshot.rollback_available == true`, `previous_source_origin` thuộc `"zip" | "folder"`, `target_version == installed.display_version`, và xác thực SHA-256 mọi file trong `files/` khớp `previous_file_digests`.
  - Preflight ngoài lock bằng **`load_theme_files_from_dir` + `validate_theme_files_detailed`** (Theme) hoặc **`PluginPackage::from_dir_default_engine`** (Plugin); kiểm tra `local_modified` của bản hiện hành (nếu Admin đã sửa bản mới, đòi `allow_overwrite_modified: true`).
  - **Trước** `package_fs::gate().write()`: nếu là Plugin, gọi `let _fence = state.plugin_manager.drain_and_evict_plugin(&package_id, Duration::from_secs(5)).await?;`.
  - Trong `AdmittedMutation` + 1 lần `package_fs::gate().write()`: thực hiện swap theo trạng thái hiện tại của site:
    - Nếu `snapshot.was_registered == true` **HOẶC** gói đang được kích hoạt/bật trên site (`runtime_theme_selection.theme_id == package_id` đối với Theme, hoặc `plugins.enabled == 1` đối với Plugin): gọi `publish_checked_with_gate` + `register_with_options` khôi phục tệp với `source_origin = if snapshot.was_registered { previous_source_origin } else { "folder" }` (bảo toàn 100% theme active / plugin enabled tránh treo `runtime_theme_selection` vào trạng thái `'removed'`) và cập nhật `_updates_state.installed_official_digests` trong cùng tx.
    - Nếu `snapshot.was_registered == false` và gói hiện không active/enabled: dùng `package_fs::prepare(..., "update", &old_files)` + `journal.publish()`, trong cùng `BEGIN IMMEDIATE` tx gọi `remove_in_tx` (cùng dọn `plugins` / `admin_extensions` / `page` / `content_types` inactive như `delete_with_preconditions_with_gate`) và xóa key khỏi `_updates_state.installed_official_digests`.
  - **Bảo toàn dữ liệu & giữ lưới an toàn:** Giữ nguyên `database/plugins/<id>.db` (`data_preserved: true`), xóa thư mục mã nguồn `files/` trong rollback snapshot + cập nhật `snapshot.json` thành `rollback_available: false`, nhưng **giữ lại file `plugin-pre-update.db`** trên đĩa (đến lần update sau ghi đè) để vận hành viên có bản sao lưu trước nâng cấp nếu bản cũ không đọc được schema DB mới. Nạp lại toàn bộ cache/worker và ghi `activity_logs` (`package.rolled_back`).
  - Khi startup (`cli_main.rs` ngay sau `package_fs::recover`): dọn mọi thư mục dở dang `.staging-*` / `.prev-*` trong `runtime/update-rollbacks/{theme,plugin}/`.

### 4. Scheduler, API HTTP DTOs, Mã lỗi `l10n` & Công cụ Phát hành (`routes/updates/`, `cli_updates.rs`, `build-updates-feed.py`)

- **Kiểm tra CSRF tĩnh & Mount Routes:**
  - `routes/updates/{mod.rs, public_feed.rs, actions.rs}` merge qua `routes::merged_extension_routers()`, đăng ký mọi `.route(...)` trong `routes/updates/mod.rs` dùng đường dẫn handler đầy đủ `crate::routes::updates::...` (giống [auth_security/mod.rs](../../cms/crates/opendash-server/src/routes/auth_security/mod.rs#L14-L99)), và thêm `if (server / 'routes/updates/mod.rs').is_file(): router_files.append('routes/updates/mod.rs')` vào [check-standards.py#L807-L809](../../cms/scripts/check-standards.py#L807-L809) để CI tự động xác minh `require_admin_with_csrf(&headers, &state.db).await?` (đồng thời giữ `check-standards.py --self-test` xanh trên repo mẫu tối giản).
- **Chi tiết HTTP Endpoints:**
  1. `GET /updates/v1/{*rel_path}` (`public_feed.rs`):
     - Chỉ cho phép đúng các đường dẫn hợp lệ: `index.json` (`<= 2 MiB`), `index.json.sig` (`<= 4 KiB`), `packages/themes/*.zip` (`<= 64 MiB`), `packages/plugins/*.zip` (`<= 5 MiB`).
     - Truyền phát file bằng `tokio::fs::File` + bộ đệm `64 KiB` qua `tokio::io::AsyncReadExt` + `http_body::Body` + `axum::body::Body::new` (cùng mẫu `FileStreamBody` của [operations/types.rs#L158-L207](../../cms/crates/opendash-server/src/routes/operations/types.rs#L158-L207), `0` crate mới), `Cache-Control: public, max-age=300`, `X-Content-Type-Options: nosniff`, ETag xác định (hash cho `.json`/`.sig`, metadata/cached SHA-256 map cho `.zip`), `404` khi `<site_root>/updates/v1/` không tồn tại.
  2. `GET /api/admin/updates` (`require_admin`, `Cache-Control: no-store`):
     - Nếu `?refresh=true`: trả `503` khi `recovery_safe_mode` hoặc `OPENDASH_UPDATES_DISABLED=1`; khi hợp lệ, fetch feed + verify Ed25519 + ghi `_updates_state` qua `AdmittedMutation` ngắn (nếu upstream/chữ ký lỗi trả `502`/`504`).
     - Nếu không có `?refresh=true`: **luôn trả `200 OK`** kể cả khi `safe_mode`, `updates_disabled`, hoặc RAM cache lạnh/lỗi mạng trước đó (`degraded_error` hiển thị gọn trong UI), đảm bảo Admin vẫn đọc được trạng thái, quản lý `policy` (khi không ở Safe Mode), và thực hiện `rollback` cục bộ.
     - Schema `UpdatesStatusResponse`:
       - `policy: UpdatesPolicyV1`
       - `state: UpdatesStateView` (`last_checked_at`, `last_auto_run_at`, `last_error`, `last_verified_sequence`, `last_verified_key_id`, `cached_at_age_secs: Option<u64>`, `stale: bool`, `signature_verified: bool`)
       - `safe_mode: bool`, `updates_disabled: bool`, `dev_mode: bool`, `degraded_error: Option<String>`
       - `core_notice: CoreNoticeDto` (`current_version`, `latest_version: Option<String>`, `update_available: bool`, `security_advisory: bool`, `released_at: Option<String>`, `release_url: Option<String>`, `changelog_highlights: Vec<String>`, `deployment_channel: DeploymentChannel`, `upgrade_commands: BTreeMap<DeploymentChannel, String>`)
       - `packages: Vec<PackageUpdateItemDto>` (`kind`, `package_id`, `folder_slug`, `name`, `source_origin`, `install_generation`, `installed_version`, `latest_version`, `update_available`, `managed_by_core`, `dev_overlay_active`, `compatible_with_cms: bool`, `min_cms_version`, `major_upgrade_required: bool`, `auto_update_enabled: bool`, `auto_update_eligible: bool`, `local_modified: bool`, `modified_files: Vec<String>`, `permission_changes: PermissionDiffDto { added: Vec<String>, removed: Vec<String>, new_public_assets: Vec<String> }`, `security_advisory: bool`, `changelog_summary: Option<String>`, `release_url: Option<String>`, `content_digest: Option<String>`, `rollback_available: bool`, `rollback_version: Option<String>`, `plugin_db_schema_changed: bool`)
  3. `GET /api/admin/updates/summary` (`require_admin`, `Cache-Control: no-store`):
     - Chỉ đọc từ RAM cache + `installed_packages` + `runtime/update-rollbacks/` (0 network I/O chặn response): trả `{ core_update_available: bool, core_latest_version: Option<String>, core_security_advisory: bool, package_updates_count: usize, rollback_available_count: usize, safe_mode: bool, updates_disabled: bool }`.
  4. `PUT /api/admin/updates/policy` (`DefaultBodyLimit::max(16 * 1024)`):
     - Request (`deny_unknown_fields`): `{ check_enabled: bool, auto_update_packages: Vec<String> }`.
     - Response `200 OK`: `{ policy: UpdatesPolicyV1 }`.
  5. `POST /api/admin/updates/apply` (`DefaultBodyLimit::max(16 * 1024)`):
     - Request (`deny_unknown_fields`): `{ kind: OfficialPackageKind, package_id: String, expected_version: String, expected_content_digest: String, expected_generation: i64, allow_overwrite_modified?: bool, confirm_permission_changes?: bool, confirm_major_upgrade?: bool }` (chấp nhận thêm `If-Match: "pkg-<N>"` nếu gửi; nếu có phải khớp `expected_generation`).
     - Response `200 OK`: `{ updated: true, kind, package_id, previous_version, version, install_generation, rollback_available: true }`.
  6. `POST /api/admin/updates/rollback` (`DefaultBodyLimit::max(16 * 1024)`):
     - Request (`deny_unknown_fields`): `{ kind: OfficialPackageKind, package_id: String, expected_generation: i64, allow_overwrite_modified?: bool }`.
     - Response `200 OK`: `{ rolled_back: true, kind, package_id, version, install_generation, data_preserved: true, plugin_db_schema_changed: bool }`.
- **Ma trận Mã lỗi Chuẩn & `cms/l10n/error_codes.json`:**
  Mọi lỗi cấu trúc từ `POST /apply` & `POST /rollback` tự dựng response JSON `(StatusCode, Json({ success: false, error, code, ...extras })).into_response()` bọc qua `crate::l10n::error_policy::core_json_error` (tại [error_policy.rs#L19-L24](../../cms/crates/opendash-engine/src/l10n/error_policy.rs#L19-L24)) và mở rộng `ApiClientError` trong [client.ts](../../cms/admin/src/api/client.ts#L23-L61,L178-L246) thêm `readonly details?: Record<string, unknown>` để đọc trực tiếp `code`, `modified_files`, `permission_changes`, `new_public_assets`, đồng thời đăng ký đầy đủ key trong `cms/l10n/error_codes.json`, `opendash.pot`, `vi.po` cho `check-i18n.mjs --strict`:
  - `400`: `updates.invalid_request` (input/key sai định dạng)
  - `401`: `auth.unauthenticated` | `403`: `auth.admin_required` / `auth.csrf_invalid`
  - `409`: `updates.storage_migration_required`, `updates.dev_overlay_active`, `updates.builtin_managed_by_core`, `updates.in_progress`, `updates.plugin_busy`, `updates.candidate_changed`, `updates.rollback_unavailable`
  - `412`: `updates.generation_mismatch` (CAS drift hoặc edit Code Editor giữa Pha 1 & Pha 2)
  - `422`: `updates.incompatible_cms`, `updates.local_modified_confirm` (kèm `modified_files`), `updates.permissions_confirm` (kèm `permission_changes`, `new_public_assets`), `updates.major_confirm`, `updates.package_invalid`
  - `502`: `updates.invalid_signature`, `updates.stale_feed`, `updates.feed_rollback`, `updates.digest_mismatch`, `updates.upstream_bad_gateway`
  - `503`: `updates.disabled_or_safe_mode` (hoặc `503 + Retry-After: 3` từ `MutationAdmissionError::into_response()`)
  - `504`: `updates.upstream_timeout`
- **Hợp đồng `activity_logs` Đủ 17 Trường (`storage/activity_logs.rs#L90-L108`):**
  - Manual apply (`package.updated`), Rollback (`package.rolled_back`), Policy (`updates.policy_updated`): `actor_type = "user"`, `actor_user_id = Some(admin.id)`, `actor_label = admin.username`, `token_id = None`, `token_prefix = None`, `channel = "admin_ui"`, `category = "system"`, `outcome = "ok" | "error"`, `http_status = 200 | status_u16`, `ip_address = client_ip`.
  - Background auto-update (`package.auto_updated`): `actor_type = "system"`, `actor_user_id = None`, `actor_label = "scheduler"`, `channel = "system"`, `category = "system"`, `outcome = "ok" | "error"`, `http_status = 200 | 500`, `ip_address = None`.
  - `target_type`: `"theme" | "plugin" | "updates_policy"`, `target_id = Some(package_id)`, `target_title = Some(name)`, `meta_json`: `{ "from_version", "to_version", "data_preserved" }`.
- **CLI & Script Phát hành (`cli_updates.rs`, `cms/scripts/build-updates-feed.py`):**
  - `opendash updates keygen --out-dir <dir> [--force] [--json]`: tạo `<dir>/ed25519.pk8` (raw PKCS#8 DER via `create_private_file`, từ chối ghi đè nếu không có `--force`) và `<dir>/ed25519.pub.hex` (64 hex + snippet Rust `[u8; 32]`); exit `0`/`1`.
  - `opendash updates sign-index --index <file> --key-file <pk8> --key-id <id> [--out <sig>]`: mặc định `--out <index>.sig`, validate JSON là `UpdatesIndexV1`, ký `b"opendash-updates-v1\0" || raw_bytes`, mã hóa `signature_base64` bằng `storage::plugin_db::encode_base64`, tự verify lại bằng public key từ keypair trước khi ghi file nguyên tử.
  - `cms/scripts/build-updates-feed.py --config <feed-config.json> --output-dir <dir> [--sequence <int>] [--expires-hours <int>] [--check] [--self-test] [--json]`:
    - Schema `<feed-config.json>`: `{ "core": { ... }, "themes": [{ "source": "<dir|zip>", "min_cms_version", "changelog_summary", "release_url", "security_advisory", "known_version_digests": {...} }], "plugins": [...] }`.
    - Kiểm tra Plugin bắt buộc `manifest_schema == 4`, đóng gói ZIP deterministic (timestamp cố định, sắp xếp tên tệp), tính chính xác `zip_sha256`, `zip_size_bytes`, và `content_digest` theo đúng công thức `compute_canonical_file_map_digest`, xuất `<output-dir>/updates/v1/{index.json, packages/{themes,plugins}/*.zip}` sẵn sàng để Admin ký `opendash updates sign-index`.

### 5. Giao diện React Admin Style A & Điều hướng (`cms/admin/src/` + `cms/l10n/`)

- **Router, Menu & Test (`router.ts`, `AdminShellMenu.tsx`, `AdminToolsOutlet.tsx`, `test-admin-navigation.mjs`):**
  - Thêm `{ label: __("Updates"), hash: '#/tools/updates' }` vào `tools.children` trong `AdminShellMenu.tsx#L287-L293` (`adminOnly: true`), thêm `'updates': __("Updates")` vào `getAdminSubLabel` (`#L375-L388`), xử lý `sub === 'updates'` trong `AdminToolsOutlet.tsx`, và cập nhật cả `adminRoutes` (`#L271-L302`), `tools.children` (`#L435-L438`), lẫn `getSiteToolMenuId` (`#L471-L478`) trong `cms/admin/scripts/test-admin-navigation.mjs`.
- **Components trong `cms/admin/src/features/updates/` (Strict Style A):**
  - `UpdatesCenterPage.tsx`: dùng `<AdminPageHeader>`, nút `Check for updates` gọi `?refresh=true`, điều phối state và modal xác nhận.
  - `CoreUpdateNoticeCard.tsx`: thông báo Core + chuyển kênh bằng `<AdminTabs>` (`role="tab"`, không raw `<button>`) + khối lệnh copy được.
  - `PackageUpdatesList.tsx`: danh sách Theme/Plugin chính thức, công tắc `Auto-update` chuẩn `role="switch"` / checkbox `accent-od-accent`, nút `Update` và `Rollback` (`<AdminButton>`).
  - `UpdatePolicyCard.tsx`: bật/tắt `check_enabled`, hiển thị `last_checked_at`, `last_verified_key_id`, trạng thái xác thực Ed25519 / `safe_mode` / `updates_disabled`.
  - `UpdateConfirmModals.tsx`: dùng `<ModalDialog>` + `<ModalDialogHeader>` cho xác nhận `modified_files`, `permission_changes` + `new_public_assets`, nhảy Major, hoặc `Rollback` (kèm cảnh báo rõ nếu `plugin_db_schema_changed == true`).
  - `UpdatesNoticeBanners.tsx`: export 3 component gọn:
    1. `DashboardUpdateBanner`: gắn trong `DashboardPage.tsx`, **bắt buộc kiểm `isAdmin` (`App.tsx` truyền `isAdmin={accountContextRole === 'admin'}`)** trước khi gọi `GET /api/admin/updates/summary` để Editor không bị lỗi `403`.
    2. `PackageUpdateNoticePill`: gắn vào `InstalledPluginCard.tsx` (bên cạnh badges/actions) và `ThemeRevisionActions.tsx` (thay vì sửa nhiều vào `ThemesPanel.tsx` đang `587/600` LOC — giữ `ThemesPanel.tsx` `<= 592` LOC và `App.tsx` `<= 879` LOC!).
    3. `ThemesUpdateNotice`: banner tóm tắt đầu danh sách Theme trong `ThemesPanel.tsx` (`1` dòng JSX gọi component).
  - Cập nhật `DashboardActivityCard.tsx#describeActivityAction` cho 4 action mới (`package.updated`, `package.auto_updated`, `package.rolled_back`, `updates.policy_updated`) để không hiện chuỗi kỹ thuật thô.
  - Truyền callback `onPackageUpdated` từ `AdminToolsOutlet` trong `App.tsx` để đồng bộ `setThemeRevision`, `loadPlugins()`, `loadCptTypes()`, `loadPluginPages()` ngay sau khi Update hoặc Rollback thành công.

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- **Core & Crypto Tooling (`S01`):** Sửa `cms/Cargo.toml`, `cms/crates/opendash-core/src/lib.rs`, `cms/crates/opendash-engine/Cargo.toml`, `cms/crates/opendash-engine/src/lib.rs`, `cms/crates/opendash-server/src/{cli.rs,cli_dev.rs}`; tạo mới `cms/crates/opendash-core/src/updates/{mod.rs,semver.rs,validation.rs,tests.rs}`, `cms/crates/opendash-engine/src/updates/{mod.rs,crypto.rs}`, `cms/crates/opendash-server/src/cli_updates.rs`, `cms/scripts/build-updates-feed.py`, `docs/operations/updates-feed-publishing.md`.
- **Storage, Transport, Static Feed & Shared `AppState` (`S02`):** Sửa `cms/crates/opendash-engine/src/{state.rs,storage/mod.rs,updates/mod.rs}`, `cms/crates/opendash-server/src/{app_setup.rs,cli_main.rs,routes/mod.rs}` (và các test helper khởi tạo `AppState`); tạo mới `cms/crates/opendash-engine/src/storage/updates.rs`, `cms/crates/opendash-engine/src/updates/{transport.rs,service.rs}`, `cms/crates/opendash-server/src/routes/updates/{mod.rs,public_feed.rs}`.
- **Apply, Rollback, Scheduler, Worker Drain & Admin API (`S03`):** Sửa `cms/crates/opendash-engine/src/storage/{package_installations/{mod.rs,lifecycle.rs},plugin_projections/mod.rs}`, `cms/crates/opendash-engine/src/plugin/{manager/{mod.rs,lifecycle.rs,types_cache.rs},runtime/store_limits/{runtime_exec.rs,runtime_lifecycle.rs}}`, `cms/crates/opendash-engine/src/updates/mod.rs`, `cms/crates/opendash-server/src/{cli_main.rs,routes/plugin/packages_and_lifecycle.rs,routes/updates/mod.rs}`, `cms/scripts/check-standards.py`, `cms/l10n/{error_codes.json,opendash.pot,vi.po}`, `docs/contracts/M8_WRITER_INVENTORY.md`; tạo mới `cms/crates/opendash-engine/src/updates/{apply.rs,rollback.rs,scheduler.rs}`, `cms/crates/opendash-server/src/routes/updates/actions.rs`.
- **Admin UI Style A & L10n (`S04`):** Sửa `cms/admin/src/App.tsx`, `cms/admin/src/api/client.ts`, `cms/admin/src/shell/{AdminShellMenu.tsx,router.ts}`, `cms/admin/src/features/operations/AdminToolsOutlet.tsx`, `cms/admin/src/features/dashboard/{DashboardPage.tsx,DashboardActivityCard.tsx}`, `cms/admin/src/features/plugins/InstalledPluginCard.tsx`, `cms/admin/src/features/themes/{ThemesPanel.tsx,ThemeRevisionActions.tsx}`, `cms/admin/scripts/test-admin-navigation.mjs`, `cms/l10n/{opendash.pot,vi.po}`; tạo mới `cms/admin/src/api/updates.ts`, `cms/admin/src/features/updates/{UpdatesCenterPage.tsx,CoreUpdateNoticeCard.tsx,PackageUpdatesList.tsx,UpdatePolicyCard.tsx,UpdateConfirmModals.tsx,UpdatesNoticeBanners.tsx}`.
- **Tests, `run-tests.py` & E2E (`S05`):** Sửa `cms/crates/opendash-server/tests/ops.rs`, `cms/scripts/run-tests.py`, `docs/designs/{official-update-center.md,SITEMAP.md}`; tạo mới `cms/crates/opendash-server/tests/ops/official_updates_test.rs`, `cms/scripts/official_update_center_e2e.py`.

### Slice S01 - Core Update Contracts (`opendash-core`), Ed25519 Crypto (`opendash-engine`) & Publisher Tooling

- **Goal:** Xây dựng hợp đồng `UpdatesV1`, chuẩn SemVer 2.0.0 prerelease-aware, kiểm tra URL an toàn không query/fragment trong `opendash-core`, module Ed25519 dùng `ring` trong `opendash-engine`, CLI `opendash updates keygen|sign-index`, công cụ `build-updates-feed.py`, và runbook phát hành.
- **Dependencies:** Không (`f93ce0e3`).
- **File Ownership:**
  - *Modify:* `cms/Cargo.toml`, `cms/crates/opendash-core/src/lib.rs`, `cms/crates/opendash-engine/Cargo.toml`, `cms/crates/opendash-engine/src/lib.rs`, `cms/crates/opendash-server/src/{cli.rs,cli_dev.rs}`
  - *Create:* `cms/crates/opendash-core/src/updates/{mod.rs,semver.rs,validation.rs,tests.rs}`, `cms/crates/opendash-engine/src/updates/{mod.rs,crypto.rs}`, `cms/crates/opendash-server/src/cli_updates.rs`, `cms/scripts/build-updates-feed.py`, `docs/operations/updates-feed-publishing.md`
- **Acceptance Criteria:**
  1. `opendash-core::updates` chỉ dùng `{serde, serde_json, url}` (`check-standards.py` pass); DTO remote không gắn `deny_unknown_fields`; `SemverVersion` & `is_auto_update_eligible` xử lý đúng prerelease, `>= 1.0.0`, `0.y.z`; `resolve_safe_update_url` chặn traversal/query/fragment/origin mismatch.
  2. `cms/Cargo.toml` chỉ thêm `ring = "=0.17.14"` (khớp `cms/Cargo.lock`, `0` crate mới); `updates::crypto` xác thực chữ ký `b"opendash-updates-v1\0" || raw_index_bytes`, từ chối key toàn 0 hoặc revoked, fail-closed `OPENDASH_UPDATES_TEST_PUBKEY_HEX` chỉ khi đồng thời `allow_loopback && is_loopback_host`, kiểm tra `schema_version == 1`, `generated_at < expires_at <= 30d`, `now < expires_at`, và `sequence >= last_verified_sequence`.
  3. `opendash updates keygen` và `opendash updates sign-index` xuất PKCS#8 + 64-hex + `index.json.sig` chuẩn Base64 không cần DB; `python3 cms/scripts/build-updates-feed.py --self-test` kiểm chứng plugin `manifest_schema == 4` + deterministic ZIP + exact `compute_canonical_file_map_digest` và pass 100%; hoàn thiện `docs/operations/updates-feed-publishing.md`.
- **Rollback:** Gỡ `ring` khỏi `cms/Cargo.toml` & `opendash-engine/Cargo.toml`, gỡ `pub mod updates` và `cli_updates`, xóa các file mới tạo trong `S01`.

### Slice S02 - Options Storage, Anti-SSRF Transport, Shared `AppState` & Zero-Proxy Streaming Feed

- **Goal:** Cài đặt `_updates_policy`/`_updates_state` trong `site_global_option_values`, transport chống SSRF & RAM cache có verify chữ ký/304, gắn `Arc<UpdatesService>` duy nhất lên `AppState`, phát hiện `DeploymentChannel` + lệnh CLI Core, và streaming `GET /updates/v1/{*rel_path}`.
- **Dependencies:** `S01`.
- **File Ownership:**
  - *Modify:* `cms/crates/opendash-engine/src/{state.rs,storage/mod.rs,updates/mod.rs}`, `cms/crates/opendash-server/src/{app_setup.rs,cli_main.rs,routes/mod.rs}` (cùng các test harness khởi tạo `AppState`)
  - *Create:* `cms/crates/opendash-engine/src/storage/updates.rs`, `cms/crates/opendash-engine/src/updates/{transport.rs,service.rs}`, `cms/crates/opendash-server/src/routes/updates/{mod.rs,public_feed.rs}`
- **Acceptance Criteria:**
  1. 100% SQLite queries của policy/state nằm trong `opendash-engine/src/storage/updates.rs`; `AppState.updates_service` dùng chung một `Arc<UpdatesService>` duy nhất trên toàn server và scheduler.
  2. `UpdatesService` dùng `PinnedDnsResolver`, `.pool_max_idle_per_host(0)`, tắt redirect & proxy, stream bounded bytes, verify Ed25519 + DTO trước khi cache/ghi `last_verified_sequence`, tái kiểm `expires_at` & `sequence` khi gặp `304`, và chặn egress `503` khi `recovery_safe_mode` hoặc `OPENDASH_UPDATES_DISABLED=1`.
  3. `GET /updates/v1/{*rel_path}` trả `404` khi thiếu thư mục và truyền phát chunked `64 KiB` qua `http_body::Body` + `tokio::io::AsyncReadExt` (mẫu `FileStreamBody`, `0` crate mới, `0` đọc 64 MiB vào RAM) cho `index.json`, `index.json.sig`, `packages/{themes,plugins}/*.zip` kèm `ETag`/`304`/`nosniff`.
- **Rollback:** Gỡ `storage::updates`, `updates::{transport, service}`, `routes::updates`, hoàn tác `state.rs`, `storage/mod.rs`, `app_setup.rs`, `cli_main.rs`, `routes/mod.rs`.

### Slice S03 - Two-Stage Package Apply, Rollback, Worker Drain, Scheduler & Admin API

- **Goal:** Triển khai hoàn chỉnh quy trình 2 pha không deadlock (`publish_checked_with_gate`), bảo vệ Code Editor TOCTOU trong lock, drain/evict plugin worker & DB pool trước `VACUUM INTO`, rollback an toàn (kể cả folder chưa đăng ký), scheduler nền, kiểm tra CSRF trong `check-standards.py`, và trọn bộ Admin HTTP API.
- **Dependencies:** `S02`.
- **File Ownership:**
  - *Modify:* `cms/crates/opendash-engine/src/storage/{package_installations/{mod.rs,lifecycle.rs},plugin_projections/mod.rs}`, `cms/crates/opendash-engine/src/plugin/{manager/{mod.rs,lifecycle.rs,types_cache.rs},runtime/store_limits/{runtime_exec.rs,runtime_lifecycle.rs}}`, `cms/crates/opendash-engine/src/updates/mod.rs`, `cms/crates/opendash-server/src/{cli_main.rs,routes/plugin/packages_and_lifecycle.rs,routes/updates/mod.rs}`, `cms/scripts/check-standards.py`, `cms/l10n/{error_codes.json,opendash.pot,vi.po}`, `docs/contracts/M8_WRITER_INVENTORY.md`
  - *Create:* `cms/crates/opendash-engine/src/updates/{apply.rs,rollback.rs,scheduler.rs}`, `cms/crates/opendash-server/src/routes/updates/actions.rs`
- **Acceptance Criteria:**
  1. `package_installations::publish_checked_with_gate` & `register_with_options` không self-deadlock `package_fs::gate()`, xử lý adoption cho cả `old.is_none()` lẫn `availability == "removed"` theo đúng folder slug trên đĩa, cập nhật `plugins.provenance_json` theo `source_origin`, và ghi `_updates_state.installed_official_digests` trong cùng `BEGIN IMMEDIATE` tx.
  2. `updates::apply` & `updates::rollback` dùng chung bộ precondition (`is_calendar`, `!safe_mode`, `!dev_overlay_active`, `!STARTER_THEME_ID`), tải + preflight Wasm/JS/Jinja2 ngoài lock, chạy per-plugin `drain_and_evict_plugin` (`invalidate_plugin_worker` + `evict_plugin`) **trước** khi chiếm `package_fs::gate().write()`, tái xác thực `content_digest`/`updated_at`/đĩa trong lock trước khi `VACUUM INTO`, stage rollback vào `.staging-<tx>` rồi promote sau khi DB commit, rollback bằng `load_theme_files_from_dir`/`from_dir_default_engine` (giữ `source_origin = "folder"` khi theme đang active hoặc plugin đang enabled) + giữ nguyên `database/plugins/<id>.db` + giữ `plugin-pre-update.db` dự phòng, nạp lại cả `BlockTemplateCache` & `ThemeCompositionCache` + `maybe_spawn_projection_recompute` (đã chuyển vào `opendash-engine`), và ghi đủ 17 trường `activity_logs`.
  3. `GET /api/admin/updates` (trả `200` degraded khi lạnh/lỗi mạng nếu không `?refresh=true`; ghi state qua `AdmittedMutation` khi `?refresh=true`), `GET /api/admin/updates/summary`, `PUT /policy`, `POST /apply` (candidate pinning), `POST /rollback` gọi trực tiếp `require_admin_with_csrf`, đăng ký `routes/updates/mod.rs` (handler `crate::routes::updates::...`) trong `check-standards.py`, `MutationAdmissionError` giữ `503 + Retry-After: 3`, cập nhật `M8_WRITER_INVENTORY.md`, và `error_codes.json` + `.pot`/`.po` đồng bộ 100%.
- **Rollback:** Gỡ `apply.rs`, `rollback.rs`, `scheduler.rs`, `actions.rs`, khôi phục `package_installations`, `plugin_projections/mod.rs`, `plugin/manager`, `runtime/store_limits`, `cli_main.rs`, `check-standards.py`, `M8_WRITER_INVENTORY.md`, `l10n`.

### Slice S04 - Admin Style A Update Center (`#/tools/updates`), RBAC Dashboard & L10n

- **Goal:** Xây dựng API client & UI Style A cho `#/tools/updates` cùng banner/pill gọn trên Dashboard, Plugins và Themes mà không vượt trần LOC hoặc gây lỗi RBAC `403` cho Editor.
- **Dependencies:** `S03`.
- **File Ownership:**
  - *Modify:* `cms/admin/src/App.tsx`, `cms/admin/src/api/client.ts`, `cms/admin/src/shell/{AdminShellMenu.tsx,router.ts}`, `cms/admin/src/features/operations/AdminToolsOutlet.tsx`, `cms/admin/src/features/dashboard/{DashboardPage.tsx,DashboardActivityCard.tsx}`, `cms/admin/src/features/plugins/InstalledPluginCard.tsx`, `cms/admin/src/features/themes/{ThemesPanel.tsx,ThemeRevisionActions.tsx}`, `cms/admin/scripts/test-admin-navigation.mjs`, `cms/l10n/{opendash.pot,vi.po}`
  - *Create:* `cms/admin/src/api/updates.ts`, `cms/admin/src/features/updates/{UpdatesCenterPage.tsx,CoreUpdateNoticeCard.tsx,PackageUpdatesList.tsx,UpdatePolicyCard.tsx,UpdateConfirmModals.tsx,UpdatesNoticeBanners.tsx}`
- **Acceptance Criteria:**
  1. `AdminShellMenu.tsx` (`tools.children` + `getAdminSubLabel`), `router.ts`, `AdminToolsOutlet.tsx` hiển thị `#/tools/updates` (`adminOnly: true`); `test-admin-navigation.mjs` được cập nhật và pass 100%.
  2. `DashboardUpdateBanner` chỉ gọi `/api/admin/updates/summary` khi `isAdmin === true`; `ApiClientError.details` phân tích `modified_files`/`permission_changes`/`new_public_assets` từ `422` JSON; `DashboardActivityCard` dịch đủ 4 action mới; `UpdatesNoticeBanners.tsx` gắn gọn vào `ThemeRevisionActions.tsx` & `InstalledPluginCard.tsx` giữ `ThemesPanel.tsx <= 592` LOC và `App.tsx <= 879` LOC.
  3. Toàn bộ `cms/admin/src/features/updates/` pass `check_admin_style_a.py` chế độ strict (`0` lỗi), `typecheck`, `build`, `check-i18n.mjs --strict`, và hiển thị không tràn ngang trên `1440×900` & `390×844`.
- **Rollback:** Xóa `api/updates.ts` & `features/updates/`, hoàn tác thay đổi trên `App.tsx`, `api/client.ts`, `AdminShellMenu.tsx`, `router.ts`, `AdminToolsOutlet.tsx`, `DashboardPage.tsx`, `DashboardActivityCard.tsx`, `InstalledPluginCard.tsx`, `ThemesPanel.tsx`, `ThemeRevisionActions.tsx`, `test-admin-navigation.mjs`, `l10n`.

### Slice S05 - Integration Tests, `run-tests.py`, Chrome Playwright E2E & Tier 1 Verification

- **Goal:** Mở rộng `run-tests.py`, viết test tích hợp Rust (`official_updates_test.rs`) và kiểm thử Chrome Playwright (`official_update_center_e2e.py`), hoàn tất kiểm chứng Tầng 1 trước Bước 6.
- **Dependencies:** `S01`–`S04`.
- **File Ownership:**
  - *Modify:* `cms/crates/opendash-server/src/routes/updates/mod.rs`, `cms/crates/opendash-server/tests/ops.rs`, `cms/scripts/run-tests.py`, `docs/designs/{official-update-center.md,SITEMAP.md}`
  - *Create:* `cms/crates/opendash-server/src/routes/updates/scheduler_tests.rs`, `cms/crates/opendash-server/tests/ops/official_updates/{mod.rs,support.rs,feed_and_security.rs,apply_and_rollback.rs}`, `cms/scripts/official_update_center_e2e.py`
- **Acceptance Criteria:**
  1. `cms/scripts/run-tests.py` ánh xạ chính xác `updates/`, `storage/updates.rs`, và `routes/updates/` kèm `unit_filters` để không escalate sai sang `all`.
  2. `tests/ops/official_updates/` và `scheduler_tests.rs` bao phủ đủ: Ed25519 verify & loopback test-key isolation, sai chữ ký/`sequence`/`expires_at`/`304` hết hạn, Core Notify-Only + các kênh, cập nhật Theme/Plugin (kể cả folder adopt & mở rộng `public_assets`), chống TOCTOU Code Editor (`412`), pinning candidate (`409`), chặn/confirm `local_modified` & `permissions`, Auto-Update chọn lọc theo SemVer, Rollback giữ nguyên `database/plugins/<id>.db` + `plugin-pre-update.db`, chặn Safe Mode / `--dev-theme`, và streaming `/updates/v1/*`.
  3. `official_update_center_e2e.py` chạy Chrome thật trên `1440×900` & `390×844` (`0` console error, `0` tràn ngang, test đủ Core copy, 1-Click Update, Local Modified modal, Auto-Update toggle, Rollback); toàn bộ Tầng 1 (`check-tier1-fast.py`, `cargo fmt --check`, Admin `build`/`typecheck`/`test:nav`, `check-i18n --strict`, `build-updates-feed.py --self-test`, `run-tests.py --changed --runner nextest`) đạt 100% PASS.
- **Rollback:** Gỡ `scheduler_tests.rs`, `tests/ops/official_updates/` & `official_update_center_e2e.py`, hoàn tác `routes/updates/mod.rs`, `tests/ops.rs` & `run-tests.py`.

---

### Verification Plan

#### Tầng 0 (Giữa các Slice trung gian `S01..S04`)
```bash
python3 cms/scripts/run-tests.py --check
# (Khi sửa cms/admin/: chạy thêm `npm --prefix cms/admin run typecheck`)
```

#### Tầng 1 (Gom một đợt sau khi hoàn tất toàn bộ `S01..S05` và sync `origin/main`)
```bash
python3 cms/scripts/check-tier1-fast.py
cargo fmt --manifest-path cms/Cargo.toml --all --check
npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build
npm --prefix cms/admin run test:nav
node cms/scripts/check-i18n.mjs --strict
python3 cms/scripts/build-updates-feed.py --self-test
python3 cms/scripts/run-tests.py --changed --runner nextest
cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test ops official_updates
python3 cms/scripts/official_update_center_e2e.py
git diff --check
```

#### Tầng 2 (Theo đợt release)
- `python3 cms/scripts/run-tests.py --group all --release` *(giữ lịch theo đợt release gom nhiều tính năng theo `AGENTS.md`).*

### Installed package scope

[System → Updates](admin-system-performance.md) supersedes the old Utilities page and catalog union. Update and rollback require a current registered installation. The package installers remain separate. Old rollback metadata without a target generation cannot authorize a swap.
