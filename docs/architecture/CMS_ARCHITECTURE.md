# OpenDash — Bản đồ Kiến trúc CMS và Cấu trúc Thư mục

> Storage format 2: [Direct folders and calendar media](../designs/direct-package-and-calendar-media-storage.md) replaces live theme/plugin revision directories and hash-sharded media with one current package descriptor and explicit media paths. Legacy schema/struct names may remain as read adapters; they do not provide a format-2 package history. Guest ABI, content entry revisions and media access rules are unchanged. Follow the [offline migration runbook](../operations/storage-layout-migration.md) for existing sites.

**Nguồn định hướng:**
- [Yêu cầu sản phẩm](../product/PRODUCT_REQUIREMENTS.md): Phạm vi tính năng và ràng buộc nghiệp vụ V1.
- [Tech Stack](TECH_STACK.md): Các thư viện đã pin trong `cms/Cargo.toml` và `cms/admin/package.json`.
- [Bộ khung Lõi & Quy chuẩn Code](../contracts/CORE_FOUNDATION.md): Danh mục Base APIs bắt buộc tái sử dụng và ranh giới phân tầng.

---

## 1. Ranh giới Kiến trúc: Workspace Rust 7 Crates (`opendash-core`, `opendash-embedded-assets`, `opendash-migrations`, `opendash-template-sec`, `opendash-engine`, `opendash-server`, `opendash-plugin-sdk`) và `admin`

Mã nguồn CMS được tổ chức thành **Workspace Rust 7 crates** (`opendash-core`, `opendash-embedded-assets`, `opendash-migrations`, `opendash-template-sec`, `opendash-engine`, `opendash-server`, `opendash-plugin-sdk`) kết hợp với ứng dụng **React Admin** và đóng gói ra **đúng một file thực thi duy nhất** (`opendash` / `opendash.exe`):

```mermaid
flowchart LR
    subgraph Admin["cms/admin/ (React + TS + Vite + Tailwind CSS)"]
        Shell["Admin Shell & Feature Modules\n(Posts/Pages/CPT, Media, Themes, Patterns, Plugins, Operations)"]
        Builder["OpenDash Studio & Builder Core\n(StudioWorkspace Mode 1/2 + BuilderEditorCore, Iframe Preview)"]
        ApiClient["API Client (cms/admin/src/api/client.ts)\n(CSRF, giữ draft khi 401/412 qua EditorDraftStore)"]
        Shell --> ApiClient
        Builder --> ApiClient
    end

    subgraph Server["cms/crates/opendash-server ([lib] opendash_server + thin [[bin]] opendash)"]
        Routes["HTTP Routes, Middlewares & CLI/MCP (src/routes/, app*, cli*, mcp/)\n(Axum, Auth/RBAC, CSRF, AdmittedMutation; 0% SQL)"]
    end

    subgraph Engine["cms/crates/opendash-engine ([lib])"]
        UseCases["Domain Services, State & Workers\n(SiteCoordinator, Media/Backup/SMTP, AppState, l10n)"]
        Storage["Storage (src/storage/, 100% SQLx + SQLite WAL)"]
        PluginHost["Plugin Host & Worker (src/plugin/)\n(Wasmi + Boa JS process-isolated, DNS-pinned Egress)"]
        UseCases --> Storage
        UseCases --> PluginHost
    end

    subgraph Leaves["Leaf Crates"]
        Core["opendash-core (Pure Rust)"]
        TemplateSec["opendash-template-sec (MiniJinja Template Engine & HTML5 Document)"]
        Migrations["opendash-migrations (0001+)"]
        Assets["opendash-embedded-assets (rust-embed Admin/Blocks/Starter/i18n)"]
    end

    ApiClient -->|HTTP / JSON| Routes
    Routes --> UseCases
    Routes --> TemplateSec
    Routes --> Assets
    UseCases --> Core
    UseCases --> TemplateSec
    UseCases --> Migrations
    UseCases --> Assets
    TemplateSec --> Core
```

### 1.1. Trách nhiệm từng phần

1. **`cms/crates/opendash-core` (Thư viện Rust thuần domain & kiểm tra hợp lệ):**
   - Chỉ phụ thuộc `serde`, `serde_json`, `url`. Tuyệt đối không dùng `axum`, `sqlx`, `wasmi`, `tokio`, `reqwest` hoặc `std::{fs, io, net, process, thread}`.
   - Chứa domain models & validators ([`src/lib.rs`](../../cms/crates/opendash-core/src/lib.rs)): `admin_extensions`, `backup`, `block_schema`, `builder`, `builder_blocks`, `contact`, `content`, `field_schema`, `hooks`, `i18n`, `icons`, `id`, `l10n`, `media`, `package_storage`, `plugin`, `redirects`, `registry`, `revisions`, `richtext`, `search`, `theme`, `totp`, `totp_qr`...
2. **`cms/crates/opendash-embedded-assets` (Leaf crate tài nguyên nhúng):**
   - Tách riêng `rust-embed` cho `cms/admin/dist/` (`debug-embed`), `build.rs` biên dịch `cms/l10n/vi.po` → `vi.mo` và `opendash-starter-vi.mo`, `builtin_blocks/`, Starter theme + CSS/JS, `error_codes.json` và `opendash.pot`.
3. **`cms/crates/opendash-migrations` (Leaf crate migrations SQLite):**
   - Chỉ phụ thuộc `sqlx`; đóng gói `sqlx::migrate!("../../migrations")` phía sau `pub fn migrator()` để tách khỏi compile graph của HTTP/domain crates.
4. **`cms/crates/opendash-template-sec` (Crate biên dịch template & chuẩn hóa HTML5):**
   - Chứa `template_sec/` (MiniJinja Template Engine với chế độ mặc định `Trusted` cho Theme/Plugin + `AutoEscape::Html` + giới hạn fuel/bộ nhớ, và chế độ `Untrusted` chặt cho opt-out) và `document/` (`normalize_public_document`), không phụ thuộc `sqlx`, `axum`, `tokio`, `wasmi`, `reqwest` hay `std::{fs, net, process}`.
5. **`cms/crates/opendash-engine` (Engine nghiệp vụ, SQLite & Plugin Runtime):**
   - **`storage/`:** Sở hữu **100% truy vấn sản xuất `sqlx::query*` / `sqlx::raw_sql`**, transactions `BEGIN IMMEDIATE` và migrations qua `opendash-migrations`.
   - **`plugin/`:** Vòng đời plugin, worker cô lập `--plugin-worker` (Wasmi `=2.0.0` + Boa JS `=0.22.0`), `host_ops` và egress chống SSRF.
   - **Hạ tầng engine:** `SiteCoordinator` (`operations.rs`), `SitePaths` (`paths.rs`), `AppState` (`state.rs`), `backup*`/`restore`, `media*`, `smtp`, `secrets`, `config`, `i18n`/`l10n`, `theme`/`page`/`content_render` (re-export `document` và `template_sec` từ `opendash-template-sec`).
6. **`cms/crates/opendash-server` (`[lib]` `opendash_server` + thin `[[bin]]` `opendash`):**
   - **`routes/`, `app.rs`, `app_origin.rs`, `app_setup.rs`, `error_middleware.rs`, `metadata_response.rs`, `cli*`, `mcp/`:** Xác thực phiên/CSRF (`require_*`), `AdmittedMutation`, Host/Origin, i18n middlewares, CLI/MCP và routing HTTP. **0% SQL trực tiếp.** Thin `src/main.rs` gọi `opendash_server::cli_main::run_main()`.
7. **`cms/crates/opendash-plugin-sdk` (Rust Guest SDK cho Plugin WASM):**
   - Thư viện không phụ thuộc ngoài (`edition = "2024"`) nhắm tới `opendash_v1` ABI v1/v1.1 với macro `export_plugin!`, typed wrappers và `MockHost`.
8. **`cms/admin/` (Giao diện quản trị và Builder trên trình duyệt):**
   - **`api/` (`30+` modules):** Mọi lời gọi HTTP đi qua [`client.ts`](../../cms/admin/src/api/client.ts).
   - **`shell/`:** `AdminShell.tsx` (điều hướng 3 nhóm `Nội dung`, `Giao diện`, `Hệ thống`), `router.ts`, `AuthPanel.tsx`.
   - **`builder/` & `studio/`:** `StudioWorkspace.tsx` (Mode 1 Customizer + Mode 2 Entry/Pattern UX Builder), `StudioBlockTree.tsx`, `StudioBlockCatalog.tsx`, `BuilderEditorCore.tsx`, `BuilderInspector.tsx`, `BuilderPreviewFrame.tsx` (`BuilderWorkspace.tsx`, `BuilderCanvas.tsx` và `BuilderTree.tsx` cũ đã được gỡ bỏ hoàn toàn).
   - **`features/` (`cloud-library/`, `updates/`, `contact/`, ...):** `contact/`, `content/`, `dashboard/`, `editor/` (`SingleEditWorkspace.tsx`, `EditorDraftStore.ts`), `extensions/`, `library/`, `media/`, `operations/`, `patterns/`, `plugins/`, `seo/`, `settings/`, `shared/`, `system/`, `taxonomy/`, `themes/`, `users/`.

### 1.2. Luồng Xem trước (Preview), Lưu (Save), Xuất bản (Publish) và Quyền sở hữu Dữ liệu

- **Xem trước (Preview):** Gửi dữ liệu chưa lưu lên route preview có xác thực và `sequence ID` cục bộ; server dùng cùng bộ render MiniJinja (`opendash-template-sec`) trả HTML vào `iframe sandbox=""`. Thay đổi chưa lưu **không ghi đè trang công khai**.
- **Lưu vs Xuất bản:**
  - Với `post`, `page` và các CPT cấu hình `publication: "draft_publish"` (`0038_content_type_settings.sql`), thao tác **Lưu** trên bản `draft` chỉ ghi DB (không công khai URL, archive, sitemap hoặc media ACL); chỉ thao tác **Xuất bản** mới công khai.
  - Với **OpenDash Studio** (template overrides, Global Options, Menus, Reading Settings, Pattern riêng tư và entry CPT cấu hình `immediate`) cùng các CPT `immediate`, thao tác **Lưu** cập nhật trực tiếp ngay; riêng `post`, `page` và CPT `draft_publish` chỉnh sửa trong Studio Mode 2 vẫn giữ ranh giới `draft` / `published`.
- **Tách biệt Dữ liệu Website & Mã nguồn (`SitePaths`):**
  - Toàn bộ dữ liệu runtime của website tách khỏi mã nguồn trong `cms/` thông qua `SitePaths` (`OPENDASH_SITE_ROOT`, `OPENDASH_DB_PATH`): `database/opendash.sqlite`, `database/secrets/smtp/`, `themes/<slug>/`, `plugins/<slug>/`, `uploads/YYYY/MM/`, `uploads/.quarantine/`, `backups/artifacts/`, `config/site.json`, `runtime/site.lock`.
  - Staging cùng ổ đĩa (`runtime/staging/`, `.staging/<run_uuid>/`) đảm bảo `std::fs::rename` nguyên tử trên cả Windows và POSIX.
  - Mọi integration test và smoke script bắt buộc trỏ `OPENDASH_SITE_ROOT` vào thư mục tạm riêng, không ghi đè dữ liệu tại root repository.

---

## 2. Cấu trúc Workspace Thực tế

```text
opendash-cms/
├── .agents/                                # Skill ngữ cảnh opendash-elephant và tài liệu lịch sử
├── cms/                                    # Mã nguồn CMS, migrations và công cụ build/test
│   ├── Cargo.toml                          # [workspace] 7 members (core, embedded-assets, migrations, template-sec, engine, server, plugin-sdk)
│   ├── Cargo.lock
│   ├── crates/
│   │   ├── opendash-core/src/              # Domain models & validators thuần Rust
│   │   ├── opendash-embedded-assets/src/   # Leaf crate: AdminAssets, .mo l10n, blocks, Starter assets
│   │   ├── opendash-migrations/src/        # Leaf crate: sqlx::migrate!("../../migrations")
│   │   ├── opendash-template-sec/src/      # MiniJinja Template Engine & HTML5 document normalizer
│   │   ├── opendash-engine/src/            # Core runtime engine: storage/ (100% SQL), plugin/, theme/, media/, backup/
│   │   ├── opendash-plugin-sdk/src/        # Rust Guest SDK cho Plugin WASM (opendash_v1 ABI v1/v1.1)
│   │   └── opendash-server/src/            # Server [lib] + thin [[bin]] (cli_main.rs): routes/, app*, cli*, mcp/, tests/
│   ├── admin/src/                          # React + TS + Vite + Tailwind CSS (api/, shell/, studio/, builder/, i18n/, features/)
│   ├── migrations/                         # 78 migrations SQLite (0001–0081, bỏ qua 0016, 0078, 0079)
│   ├── fixtures/                           # baseline_0001.sqlite, m7/ (website corpus moved to opendashcms-website)
│   ├── packages/                           # @opendash/sdk & opendash-theme-kit
│   ├── sdk/                                # Canonical AssemblyScript/JS Plugin SDK (sdk/as/opendash.ts, sdk/js/opendash.d.ts)
│   ├── examples/                           # Plugin/Theme mẫu (opendash-starter-theme, plugin-js-example, rust-seo-plugin, ...)
│   ├── deploy/                             # Installer (install.sh/install.ps1), systemd, Caddy/Nginx & Docker Distroless
│   └── scripts/                            # build.ps1, build-release-linux.sh, check-standards.py, check-plans.py, E2E scripts
├── docs/                                   # Tài liệu sản phẩm, kiến trúc, contracts, designs (EGM), verification, archive
├── database/, themes/, plugins/, uploads/  # Thư mục dữ liệu website ở root (tách khỏi cms/)
├── AGENTS.md                               # Quy trình chuẩn EGM & ranh giới kỹ thuật
└── README.md                               # Hướng dẫn chạy dev & build release
```

> Hồ sơ lịch sử chuyển đổi cấu trúc M1/M2 từ 1 crate sang 2 crate (`2026-11-07-m1-m2-module-map.md` và `2026-11-07-layout-migration.md`) được lưu giữ trong Git history.
