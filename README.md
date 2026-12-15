# OpenDash

CMS cho blog và website giới thiệu, dành cho người dùng quen WordPress. Rust, SQLite, một file thực thi cho mỗi bản cài và hệ theme/plugin riêng.

**Hiện trạng:** Hệ thống đã triển khai xuyên suốt các cột mốc nền tảng và các đặc tả EGM (đóng gói trong migration nền V1 [`0001_v1_baseline.sql`](cms/migrations/0001_v1_baseline.sql)): Auth/RBAC (`Admin`/`Editor`), Posts/Pages (`draft`/`published`, TinyMCE + mixed-body adapter, Revisions & Autosave), CPT & Field Groups có cấu hình `publication` (`immediate` | `draft_publish`), Custom Taxonomy (kèm term meta & ảnh đại diện term), Media Library (ảnh WebP responsive, MP4 video, thay thế tại chỗ & lifecycle/reconcile, lưu theo lịch `uploads/YYYY/MM/`), **OpenDash Studio** (Customizer Mode 1 + Entry/Pattern UX Builder Mode 2, **Unified Recursive AST V1 (`BuilderDocument`)**, Declarative `block.json`, private Pattern CPT & Pattern Library), **Theme Format V1** (built-in `opendash-starter`, thư mục trực tiếp `themes/<slug>/` sửa sống + Admin Code Editor, Tailwind-first public frontend, template helpers, trusted inline JS/SVG & asset enqueue, CLI `check theme`), **Plugin Platform** (`plugins/<slug>/` hoặc ZIP, Wasm `Wasmi =2.0.0` `manifest_schema: 4` + JS `Boa =0.22.0` trong `--plugin-worker`, Cron, Dashboard Widgets, `SecretStore`, CLI `check plugin`), WordPress-style Permalinks, Admin UI & API i18n (`en`/`vi`), Đa ngôn ngữ nội dung & Theme L10n, Menus, Tìm kiếm FTS5, SEO Authoring & Sitemap Index quy mô lớn, Contact Form + Email đa nhà cung cấp (SMTP/HTTP) & đồng bộ Google Sheets, API v1 + MCP Server v2 (`OAuth 2.1 / DCR` & scoped tokens), Cloud Template Library (`/cloud-library/v1/*`), Bảo mật tài khoản (`2FA` TOTP & thu hồi phiên), Trung tâm Cập nhật Chính thức (`Ed25519`), Thương mại điện tử tích hợp (Toggleable Commerce Core), và Encrypted Backup/Restore.

Quá trình thiết kế và kiểm chứng tuân theo quy trình **EGM (Elephant-Goldfish Model)** trong [`AGENTS.md`](AGENTS.md) và [`docs/designs/SITEMAP.md`](docs/designs/SITEMAP.md).

## Phát triển theme qua MCP và REST

[Xem hướng dẫn cài đặt và cập nhật Theme Development Kit](https://github.com/OpenDash-CMS/opendash-skills). Bộ 7 skill hỗ trợ dựng, kiểm tra và bàn giao theme từ xa. Bản 1.4.0 đang chờ phát hành.

## Cấu trúc thư mục

| Thư mục | Nội dung |
|---|---|
| [`cms/`](cms/README.md) | Mã nguồn và công cụ phát triển: `crates/` (`opendash-core`, `opendash-embedded-assets`, `opendash-migrations`, `opendash-template-sec`, `opendash-engine`, `opendash-server`, `opendash-plugin-sdk`), `admin/`, `packages/`, `sdk/`, `examples/`, `l10n/`, `migrations/` (`0001_v1_baseline.sql`), `fixtures/`, `deploy/`, `scripts/`; chứa `Cargo.toml` và `Cargo.lock` |
| [`docs/`](docs/README.md) | Tài liệu sản phẩm, kiến trúc, contracts, thiết kế EGM (`designs/`), quyết định (`decisions/`), bằng chứng (`verification/`) và lưu trữ lịch sử (`archive/`) |
| [`themes/`](themes/README.md) | Theme đã cài của website |
| [`plugins/`](plugins/README.md) | Plugin đã cài của website |
| [`uploads/`](uploads/README.md) | Ảnh/video và media người dùng tải lên (không commit vào Git) |
| [`database/`](database/README.md) | SQLite `opendash.sqlite`, WAL/SHM và `secrets/` (không commit vào Git) |
| [`.agents/`](.agents/README.md) | Skill ngữ cảnh `opendash-elephant` cho quy trình EGM và hồ sơ lịch sử |

## Bắt đầu ở đâu

1. Đọc [quy trình làm việc EGM](AGENTS.md) và [mục lục tài liệu](docs/README.md).
2. Đọc [yêu cầu sản phẩm](docs/product/PRODUCT_REQUIREMENTS.md), [Tech Stack](docs/architecture/TECH_STACK.md) và [Kiến trúc CMS](docs/architecture/CMS_ARCHITECTURE.md).
3. Tra cứu hợp đồng lõi tại [`CORE_FOUNDATION.md`](docs/contracts/CORE_FOUNDATION.md), [`PLUGIN_ABI.md`](docs/contracts/PLUGIN_ABI.md), [`M8_WRITER_INVENTORY.md`](docs/contracts/M8_WRITER_INVENTORY.md) và danh mục thiết kế tại [`docs/designs/SITEMAP.md`](docs/designs/SITEMAP.md).

## Chạy OpenDash Dev (Windows và macOS)

Mặc định `python dev.py` build và chạy bản debug (`cms/target/debug/opendash`, `.exe` trên Windows) trực tiếp trên **thư mục gốc repository** (`database/`, `themes/`, `plugins/`, `uploads/` — đều đã được `.gitignore`), tự khởi tạo một site trống cài sẵn cả 2 theme chính thức (`opendash-starter` `v3.0.0` active mặc định và `opendash-storefront` `v1.1.0` sẵn sàng kích hoạt, không có dữ liệu mẫu) tại cổng `18767`:

```sh
python dev.py --port 18767
# Hoặc chạy một thư mục site riêng (dùng chung binary debug):
python dev.py --site-root /duong/dan/site-rieng --port 18767
```

Yêu cầu Python 3.10+ có Tkinter (hoặc `--headless`), Node.js 22+ và Rust/Cargo trong `PATH`. `--site-root` không tự nhập demo; `--no-demo` được giữ lại để tương thích ngược; `--no-watch` tắt auto-rebuild. Không chạy launcher phát triển chiếm cổng demo live `18766`. Hai theme mặc định `opendash-starter` (`v3.0.0`, active) và `opendash-storefront` (`v1.1.0`, inactive) được nhúng trực tiếp trong binary (xem nguồn tại [`cms/crates/opendash-server/src/builtin_themes/`](cms/crates/opendash-server/src/builtin_themes/)).

**Demo live theo `main`:** xem [runbook và kết quả kiểm tra](docs/operations/live-main-demo.md). Đây là service riêng trên máy Mac, tách khỏi feature worktree; **Owner tự cập nhật server demo**. Agent chỉ ghi nhận thông tin vận hành, không quản lý việc cập nhật live-main.

## Build Release trên Windows & Linux

**Windows:**
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File cms/scripts/build.ps1 -Release
.\cms\target\release\opendash.exe
```

**Linux (`x86_64-unknown-linux-musl`):**
```sh
bash cms/scripts/build-release-linux.sh
```

Binary bind loopback mặc định tại cổng `18766`, tự chạy migration V1 baseline [`0001_v1_baseline.sql`](cms/migrations/0001_v1_baseline.sql) khi khởi động. Khởi tạo site mới bằng `opendash init ./my-site && opendash serve --site ./my-site --open`. Xem hướng dẫn tự vận hành (Linux VPS 1 lệnh, Docker Compose, Windows/macOS CLI, nâng cấp & rollback) tại [`docs/operations/self-hosting.md`](docs/operations/self-hosting.md) và [`cms/deploy/QUICKSTART.md`](cms/deploy/QUICKSTART.md).

## Kiểm chứng tại workspace

```powershell
python cms/scripts/check-standards.py
python cms/scripts/check-standards.py --self-test
python cms/scripts/check-plans.py
python cms/scripts/check-plans.py --self-test
python .agents/scripts/check-agent-artifacts.py
cargo fmt --manifest-path cms/Cargo.toml --all --check
python cms/scripts/run-tests.py --changed
# Hoặc chỉ định nhóm (--group theme,builder) · trước release chạy:
# python cms/scripts/run-tests.py --group all --release
git diff --check
```

## CodeGraph (Tra cứu mã nguồn & tài liệu)

OpenDash chuẩn hóa trên **CodeGraph CLI + MCP (`codegraph` v1.6+)** xuyên suốt macOS, Linux và Windows (tương thích công cụ MCP `codegraph_explore` trong Antigravity IDE; chỉ mục `.codegraph/` lưu cục bộ và đã được bỏ qua trong `.gitignore`; `@astudioplus/codegraph-mcp` cũ đã ngừng dùng mặc định, chỉ giữ fallback khi đặt `CODEGRAPH_ENGINE_PATH`):

```bash
# Khởi tạo chỉ mục lần đầu (hoặc đồng bộ tăng dần sau khi merge/đổi code):
codegraph init -y
codegraph sync
# Hoặc dùng script wrapper kiểm tra tài liệu chuẩn + tự động init/sync:
node cms/scripts/codegraph-index-docs.mjs
```

Tra cứu qua MCP `codegraph_explore`, CLI `codegraph explore <query>`, hoặc wrapper không phụ thuộc hệ điều hành:
```bash
node cms/scripts/codegraph-query.mjs status
node cms/scripts/codegraph-query.mjs explore "customer session"
node cms/scripts/codegraph-query.mjs symbol HookDispatcher
node cms/scripts/codegraph-query.mjs callers dispatch
node cms/scripts/codegraph-query.mjs docs "plugin ABI"
```
