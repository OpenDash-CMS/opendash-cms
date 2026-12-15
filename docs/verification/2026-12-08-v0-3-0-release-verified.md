# Đợt Kiểm chứng Tầng 2 (`--release`) chuẩn bị phát hành `v0.3.0` (2026-12-08)

- **Phiên bản phát hành chuẩn bị:** `0.3.0` (`v0.3.0` đồng bộ trên cả `7` crates `opendash-*` và [`cms/Cargo.lock`](../../cms/Cargo.lock) qua [`bump-version.py`](../../cms/scripts/bump-version.py))
- **Commit nền (`main`):** `9dca0f4e963ffc90afbee34f164794ee975b2b61` (bao gồm `6` PR hậu `v0.2.1`: `#735` equal-height layout, `#736` fix `core/row` `grid_12` mobile overflow, `#737` & `#739` Website Repo Extraction `opendashcms-website` + GitHub-Backed Hub CPT Sync & monorepo library slicing, `#738` built-in `opendash-starter` `v2.0.0` thuần Core blocks, `#740` dọn sạch `starter-blog`, `cms/cloud-library`, `.agents/tasks`, `.agents/templates` và tài liệu cũ) trên worktree cô lập `../worktrees/orion-release-v0-3-0` (nhánh `chore/release-v0-3-0`).
- **Môi trường kiểm chứng:** `macOS` (`Darwin x86_64`), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo-nextest 0.9.152 (26ebeda79 2026-11-13)`, `Node v24.22.3` / Vite `6.4.6`, Chrome `158.0.8127.108` (Playwright `.venv-e2e`), `TMPDIR=/private/tmp`, Cargo `--locked --release` (toàn bộ mã `OPENDASH_DEBUG_FAST_TEST` bị loại bỏ ở biên dịch).
- **Kết quả chung:** **`PASS`** — đủ điều kiện nâng trạng thái **`Verified`** cho [`hub-github-cpt-and-website-repo.md`](../designs/hub-github-cpt-and-website-repo.md) (`#737`, `#739`) và [`universal-builder-v2-bento-drawer-and-blocks.md`](../designs/universal-builder-v2-bento-drawer-and-blocks.md) trong [`SITEMAP.md`](../designs/SITEMAP.md), sẵn sàng để Owner duyệt merge PR và gắn tag `v0.3.0`.

---

## 1. Lỗi tiền phát hành được phát hiện & khắc phục trong đợt chuẩn bị `v0.3.0`

1. **Đồng bộ cơ chế fail-closed `OPENDASH_UPDATES_ALLOW_LOOPBACK` ở `--release` cho Hub GitHub Sync & Auto-Sign ([`github_fetch.rs`](../../cms/crates/opendash-engine/src/hub/github_fetch.rs), [`auto_sign.rs`](../../cms/crates/opendash-engine/src/hub/auto_sign.rs) & [`storage/hub/github.rs`](../../cms/crates/opendash-engine/src/storage/hub/github.rs)):**
   - Trong lượt quét Tầng 2 `--release` ban đầu, `2` bài integration test của PR `#737` / `#739` (`hub_github_sync::github_cpt_sync_auto_sign_webhook_idempotency_and_ssrf_circuit_breaker` trả `HTTP 422` thay vì `200`, và `hub_monorepo_sync::monorepo_library_slug_slicing_dedup_cache_and_scoped_webhooks` báo `source_repo_url must be https://github.com/<owner>/<repo>.`) bị fail vì `3` hàm kiểm tra loopback (`allow_loopback_github_test`, `auto_sign.rs:loopback_allowed`, `normalize_github_repo_id`) chặn thêm bằng `cfg!(debug_assertions)`.
   - Khắc phục: đồng bộ cả `3` vị trí theo đúng hợp đồng bảo mật fail-closed hiện hành của [`updates/service.rs`](../../cms/crates/opendash-engine/src/updates/service.rs#L109), [`updates/crypto.rs`](../../cms/crates/opendash-engine/src/updates/crypto.rs#L199-L200) và [`cloud_library/mod.rs`](../../cms/crates/opendash-engine/src/cloud_library/mod.rs#L121): mặc định chặn tuyệt đối loopback HTTP; chỉ cho phép trên `127.0.0.1` / `localhost` khi biến môi trường `OPENDASH_UPDATES_ALLOW_LOOPBACK=1` (hoặc `true`) được bật tường minh — kể cả trong `host_allows_github_token` và `normalize_github_repo_id` (chặt hơn trước trong debug và hoạt động nhất quán trong `--release`). Giữ [`storage/hub/github.rs`](../../cms/crates/opendash-engine/src/storage/hub/github.rs) ở `594/600` LOC.

---

## 2. Admin Build, JS Unit Tests, Packaging & Governance Gates

| Lệnh kiểm tra | Phạm vi | Kết quả | Chứng cứ quan sát |
| --- | --- | --- | --- |
| `npm --prefix cms/admin run typecheck` | TypeScript strict | **PASS** | Exit `0` |
| `npm --prefix cms/admin run build` | `tsc && vite build` đóng gói `cms/admin/dist/` | **PASS** | `454 modules transformed.`, built in `9.87s` (`index-BJrjy-It.css` `132.15 kB`, `HubPublisherPage-aKWindlG.js` `21.94 kB`, `tinyMceBundle-DAJmYsLK.js` `1,586.23 kB`, `index-pouPzNKy.js` `1,795.13 kB`) |
| `npm --prefix cms/admin run test:fields` | Field engine & `CORE_ICONS` parity (`50` icons) | **PASS** | `15/15` pass (`6` suites, `96.32ms`) |
| `npm --prefix cms/admin run test:media-preview` | Responsive media preview & CSP rewrites | **PASS** | `5/5` pass (`17.77ms`) |
| `npm --prefix cms/admin run test:nav` | Admin navigation, Hub IA & RBAC | **PASS** | `12/12` pass (`56.22ms`) |
| `npm --prefix cms/admin run test:public-blocks` | Public block JS bundle | **PASS** | `8/8` suites pass |
| `npm --prefix cms/admin run test:studio-ux` | Studio AST / Bridge CSP / Parent Tailwind | **PASS** | `20/20` pass (`729.34ms`) |
| `npm --prefix cms/admin run test:studio-components` | Studio editable components & template policy (`opendash-starter` `v2.0.0` + `opendash-starter-theme`) | **PASS** | `8/8` pass (`492.32ms`) |
| `node --test cms/admin/scripts/test-*.mjs` (`7` bộ bổ sung) | Style A zero-baseline, Settings/SEO sweep, Shell/Dashboard/Media/Contact, Single Edit/Terms, Themes/Plugins/Ops/Users, Admin Ops UX, Studio Template Document | **PASS** | `33/33` tests pass (`1,380.84ms`) |
| `python3 cms/scripts/bump-version.py --check` | Đồng bộ `7` crates + `Cargo.lock` | **PASS** | `OK version 0.3.0 synchronized across crates and Cargo.lock` |
| `python3 cms/scripts/package-release.py --self-test && check-tag v0.3.0` | Khớp tag release & packaging self-test | **PASS** | `PASS package-release --self-test` + `OK tag v0.3.0 matches Cargo.toml 0.3.0` |
| `python3 cms/scripts/verify-release-artifact.py --self-test` | Kiểm tra checksum & vệ sinh secret bundle | **PASS** | `PASS verify-release-artifact --self-test` |
| `python3 cms/scripts/test-deploy-scripts.py --self-test` | Kịch bản cài đặt Linux/Windows/Docker | **PASS** | `PASS: deploy scripts & templates self-test` |
| `python3 cms/scripts/build-updates-feed.py --self-test && build-cloud-library.py --self-test` | Updates feed & Cloud Library validator | **PASS** | Exit `0` |
| `python3 -m unittest cms/scripts/test_dev_launcher.py` | Launcher `dev.py` hậu dọn `starter-blog` | **PASS** | `11/11` tests pass |
| `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py` | Khớp hợp đồng `59` Core blocks, `32` theme fields, `23` plugin fields, `25` permissions | **PASS** | `ok: true` (`0` skill diffs) |
| `python3 cms/scripts/check-tier1-fast.py` | Toàn bộ `14` cổng tĩnh Tầng 1 (chạy lại cuối cùng sau cập nhật `SITEMAP.md` & biên bản) | **PASS** | `14/14` checks PASSED |

---

## 3. Tier-2 Full Workspace Rust `--release` & Schema Budget

1. **Kiểm tra ngân sách SQLite Schema (`--release`):**
   - `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
   - Kết quả: **`PASS`** (`0.70s`, `NATIVE_SQLITE_VERSION=3.51.3`, `SCHEMA_BUDGET_USAGE objects=420 single_sql_bytes=5988 total_sql_bytes=178281`, dưới trần `1,024` objects / `256 KiB` / `2 MiB`).
2. **Toàn bộ Workspace Rust `--release` (một lượt liên tục hậu bản vá `hub/`):**
   - `TMPDIR=/private/tmp cargo nextest --no-pager run --manifest-path cms/Cargo.toml --locked --cargo-quiet --show-progress=none --status-level fail --failure-output immediate-final --no-fail-fast -j 4 --release --workspace --lib --tests`
   - Kết quả: **`PASS` — `1,123 tests run: 1,123 passed, 0 failed, 3 skipped`** trên toàn bộ `21` binary trong **`701.829s`** (Nextest run ID `67d60e7c-42ad-469f-b5a8-e70de413d093`).

---

## 4. Chrome Playwright E2E trên Binary `--release` `opendash 0.3.0` (`6/6` PASS)

Chạy tuần tự (`concurrency: 1`) bằng `.venv-e2e` (Chrome `158.0.8127.108`) trên đúng binary `--release` `cms/target/release/opendash` (`2b8f6fae192d...`):

| Script E2E | Phạm vi PR liên quan | Kết quả | Chứng cứ quan sát |
| --- | --- | --- | --- |
| [`opendash_hub_publisher_e2e.py`](../../cms/scripts/e2e/ecosystem/opendash_hub_publisher_e2e.py) | `#737`, `#739` | **PASS** | `PASS opendash_hub_publisher_e2e.py` (Hub CPTs, WebCrypto Ed25519, `/updates/v1/*`, `/cloud-library/v1/*`) |
| [`cloud_template_library_e2e.py`](../../cms/scripts/e2e/ecosystem/cloud_template_library_e2e.py) | `#737`, `#739`, `#740` | **PASS** | `PASS cloud_template_library_e2e.py` (`3` mẫu tự tạo trong `tempfile`, `/templates`, `#/patterns/cloud`, Studio insert copy & Export Cloud ZIP) |
| [`studio_tailwind_and_blueprint_import_e2e.py`](../../cms/scripts/e2e/studio/studio_tailwind_and_blueprint_import_e2e.py) | `#738` | **PASS** | `--fallback-fixture`, `{"ok": true, "mode": "fallback-fixture", "console_issues": 0}` |
| [`core_blocks_v3_and_studio_route_e2e.py`](../../cms/scripts/e2e/studio/core_blocks_v3_and_studio_route_e2e.py) | `#735`, `#736`, `#738` | **PASS** | `--fallback-fixture`, `{"ok": true, "mode": "fallback-fixture", "form_id": "1"}` |
| [`shell_dashboard_media_contact_e2e.py`](../../cms/scripts/e2e/admin/shell_dashboard_media_contact_e2e.py) | Hồi quy Admin Core | **PASS** | `9/9` checks (`setup`, `cuj01`–`cuj05`, `mobile_390_zero_overflow`, `editor_rbac`, `zero_console_and_page_errors`) |
| [`universal_builder_v2_e2e.py`](../../cms/scripts/e2e/studio/universal_builder_v2_e2e.py) | `#735`, `#736`, Builder V2 | **PASS** | `7/7` checks (`status: "PASS"`, `zero_console_http_and_csp_errors`, Chrome `158.0.8127.108`) |

---

## 5. Release Single Binary & Archive Smoke (`v0.3.0`)

- **Binary `--release`:** `cms/target/release/opendash` (`TMPDIR=/private/tmp cargo build --manifest-path cms/Cargo.toml --locked --release -p opendash-server --bin opendash`)
  - **Kích thước:** `126M`
  - **SHA-256:** `2b8f6fae192de007249ec21d318730501d56a33eb3aae51cf3cc0630e1ec8eb6`

| Kiểm tra smoke (trên site cô lập `/private/tmp/od-v030-smoke.*`, `OPENDASH_PORT=18799`) | Kết quả | Chi tiết |
| --- | --- | --- |
| `opendash --version` | **PASS** | `opendash 0.3.0` |
| `--check-theme` / `--check-plugin` | **PASS** | `opendash-starter` (`2.0.0`, `0` custom blocks, `"ok": true`), `opendash-starter-theme` (`1.2.0`, `"ok": true`), `theme-js-starter` (`1.1.0`, `has_functions: true`, `"ok": true`), `plugin-js-example` (`1.0.0`, `manifest_schema: 3`, `"ok": true`) |
| `opendash init`, `--check-config`, `serve`, `/api/health`, `/admin/`, `healthcheck --json`, `doctor` | **PASS** | `/api/health` HTTP `200` (`"status":"ok","database":"ready"`), `/admin/` HTTP `200` (`457 B` HTML nhúng), `healthcheck --json` `{"ok":true,"status":200}`, `doctor` `OpenDash doctor: OK` |
| `package-release.py bundle --tag v0.3.0 --target x86_64-apple-darwin` | **PASS** | `opendash-v0.3.0-x86_64-apple-darwin.tar.gz` (`44M`, SHA-256 `671f846883d41aa348061cd7121415a092546368e3df1af4dadb66191fd005a2`) |

---

## 6. Hạng mục `NOT RUN` (Ngoài phạm vi chạy local trên macOS)

- **Biên dịch chéo `5` nền tảng & xuất bản Docker/GHCR + GitHub Release (`Linux musl x86_64/aarch64`, `macOS arm64/x86_64`, `Windows x86_64`, `ghcr.io/opendash-cms/opendash-cms:v0.3.0`):** `NOT RUN` cục bộ; sẽ chạy tự động bởi workflow [`release.yml`](../../.github/workflows/release.yml) trên GitHub Actions sau khi Owner chốt merge PR và push tag `v0.3.0`.
