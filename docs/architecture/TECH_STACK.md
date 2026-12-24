# OpenDash — Tech Stack (Hiện hành)

Stack kỹ thuật của OpenDash được chốt và pin cứng phiên bản trong [`cms/Cargo.toml`](../../cms/Cargo.toml) và [`cms/admin/package.json`](../../cms/admin/package.json), nhằm đóng gói toàn bộ CMS thành **một file thực thi duy nhất** (`opendash` / `opendash.exe`).

## Stack đã triển khai

| Thành phần | Công nghệ & Phiên bản đã pin | Vai trò trong `cms/` |
|---|---|---|
| **HTTP server** | **Axum `=0.8.9` + Tokio `=1.54.1` + Tower** | Router, middleware xác thực (`AuthSession`, RBAC `Admin`/`Editor`), `Origin` / `X-CSRF-Token`, `SiteCoordinator` admission lease (`AdmittedMutation`). |
| **SQLite & Migrations** | **SQLx `=0.9.1`** (`sqlite`, `migrate`, `macros`) | Kết nối WAL + `foreign_keys = ON`, migrations V1 [`0001_v1_baseline.sql`](../../cms/migrations/0001_v1_baseline.sql) (hợp nhất lịch sử `0001`–`0086`) và [`0002_commerce_wave3_wishlist_flash_sales.sql`](../../cms/migrations/0002_commerce_wave3_wishlist_flash_sales.sql) nhúng (nâng cấp thuận chiều và từ chối DB tiền-V1 hoặc binary cũ trên schema mới), transaction `BEGIN IMMEDIATE`, `VACUUM INTO` snapshot. |
| **Admin & Visual Builder** | **React `=18.3.1` + TypeScript `=5.6.3` + Vite `=6.4.6` + Tailwind CSS `4.1.17`** | Giao diện quản trị 4 nhóm (`Content`, `Appearance`, `Site Tools`, `System`), Single Edit (`EditorDraftStore` + TinyMCE mixed-body), i18n (`en`/`vi`), và **OpenDash Studio Unified Recursive AST V1 (`BuilderDocument`)** tự dựng (không dùng `dnd-kit` hay `Puck`). |
| **Theme & Public Render** | **MiniJinja `=3.0.5`** (`fuel`, `unstable_machinery`) + **Jiff `=1.0.2`** (`tzdb-bundle-always`) | MiniJinja Template Engine (`Trusted` cho Theme & Plugin blocks theo [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)), `{{ od_hook(...) }}`, `AutoEscape::Html`, fuel/recursion limit, date/format helpers theo timezone, `ExtensionRenderCache` + `SiteCacheEpoch` và trình chuẩn hóa HTML `document::normalize_public_document`. |
| **Extension Runtime (JS + Wasm)** | **Boa `=0.22.0`** (`boa_engine`) + **Wasmi `=2.0.0`** (`wat = "=1.263.0"` cho test) + **Reqwest `=0.12.12`** (`rustls-tls`) | Thực thi hợp nhất `plugin.js` / `functions.js` (zero-build ES2024 qua Boa) và `plugin.wasm` (WebAssembly qua Wasmi) trong tiến trình worker cô lập (`--plugin-worker`, OS RAM/Jetsam cap `256 MiB`), fuel/loop/memory limits, `StagedCommitGuard`, `AsyncHookQueue`, render hooks/scoped custom routes và HTTP egress với DNS pinning chống SSRF. |
| **Extension SDK (JS & Rust)** | **JS `cms/sdk/js/opendash.d.ts`** & **Rust (`cms/crates/opendash-plugin-sdk`)** | Hợp đồng `globalThis.od.*` zero-build cho Theme `functions.js` & Plugin `plugin.js`, cùng Rust Wasm Guest SDK theo `opendash_v1` ABI v1/v1.1 (`PluginEnvelopeV2`, `filter:*`, `od.addRoute`, `SecretStore`, write-time projections và `MockHost`). |
| **Media & Đóng gói** | **Image `=0.25.10`** (`jpeg`, `png`, `webp`) + **WebP `=0.3.1`** (`libwebp-sys` static, encode-only) + **Zip `=9.3.0`** + **RustEmbed `=8.6.0`** | Xử lý ảnh raster/thumbnail thuần Rust (`image` decode/strip EXIF), nén biến thể WebP lossy có size-gate qua `webp =0.3.1` theo ranh giới **encode-only** trên buffer tin cậy đã giải mã (yêu cầu C compiler `cc` lúc build), parser MP4 thuần Rust (`media_video/`), đọc ZIP an toàn (`package.rs`) và nhúng `cms/admin/dist/` vào binary. |
| **Bảo mật, Backup & Email** | **Argon2 `=0.5.3` + Age `=0.13.0` + Lettre `=0.11.26` + Subtle `=2.6.1` + Sha2 `=0.10.9`** | Hash mật khẩu Argon2id, mã hóa bản sao lưu bằng passphrase `age` (scrypt), gửi thông báo qua SMTP TLS/STARTTLS (`lettre`) cùng các HTTP email providers (`Resend`, `Brevo`, `Mailgun`, `SendGrid`, `Postmark`) và Google Sheets Apps Script sync qua `reqwest`. |

## Ghi chú lịch sử đánh giá

- Bản thử nghiệm Python ban đầu *(lịch sử Git)* sử dụng Wasmtime 50.0.1 qua binding Python để chứng minh luồng fuel/memory trước khi chốt **Wasmi (`=2.0.0`)** thuần Rust.
- Các quy trình phản biện và kiểm chứng bản nhập M1/M2 ban đầu (`2026-11-07-m1-m2-import.md` và `2026-11-07-m2-5-core-kernel.md`) được lưu giữ trong Git history.
