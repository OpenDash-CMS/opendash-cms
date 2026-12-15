# Đợt Kiểm chứng Tầng 2 (`--release`) chuẩn bị phát hành `v0.2.1` (2026-12-07)

- **Phiên bản phát hành chuẩn bị:** `0.2.1` (`v0.2.1` đồng bộ trên cả `7` crates `opendash-*` và [`cms/Cargo.lock`](../../cms/Cargo.lock) qua [`bump-version.py`](../../cms/scripts/bump-version.py))
- **Commit nền (`main`):** Quét Tầng 2 ban đầu tại `048cc4c0c3df46e99651d9eceaecf97c097d7a91` (`PR #730`, bao trọn `17` PR tính năng và UX sau `v0.2.0`: `#714`–`#730`); tại Bước 7 đã đồng bộ `origin/main` tới `a063e6bb61b974780bd8508df20c478826c50114` (`PR #731`–`#733`) vào worktree cô lập `../worktrees/orion-release-v0-2-1` (nhánh `chore/release-v0-2-1`) và tái kiểm chứng có phạm vi toàn bộ thay đổi mới.
- **Môi trường kiểm chứng:** `macOS` (`Darwin x86_64`), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo-nextest 0.9.152`, `Node v24.22.3` / Vite `6.4.6`, `TMPDIR=/private/tmp`, Cargo `--locked --release` (toàn bộ mã `OPENDASH_DEBUG_FAST_TEST` bị loại bỏ ở biên dịch)
- **Kết quả chung:** **`PASS`** — đủ điều kiện nâng trạng thái `Verified` cho `14` đặc tả hậu `v0.2.0` (`#714`–`#730`) và [`cloud-template-library.md`](../designs/cloud-template-library.md) trong [`SITEMAP.md`](../designs/SITEMAP.md).

---

## 1. Các lỗi tiền phát hành được phát hiện & khắc phục trong đợt chuẩn bị `v0.2.1`

1. **Vá lỗi concurrency SQLite WAL trên luồng Contact công khai (`cms/crates/opendash-engine/src/{contact.rs, storage/contact.rs}`):**
   - Trong lượt quét `--release`, test `pipelines_and_projections::s03_contact_before_submit_reject_isolation_and_allow_after_submit` gặp `HTTP 500` liên tiếp (`left: 500, right: 422` và `left: 500, right: 303`) khi chạy song song dưới `SqliteSynchronous::Normal`.
   - Nguyên nhân gốc: [`check_and_increment_rate_limits`](../../cms/crates/opendash-engine/src/storage/contact.rs#L440) và [`delete_submission`](../../cms/crates/opendash-engine/src/storage/contact.rs#L388), cùng [`submit`](../../cms/crates/opendash-engine/src/contact.rs#L200), mở transaction `DEFERRED` (`db.begin()`) đọc trước rồi mới nâng cấp sang ghi (`DELETE`/`INSERT`), khiến SQLite WAL trả về `SQLITE_BUSY_SNAPSHOT` tức thì (bỏ qua `busy_timeout`) khi có luồng nền ghi đồng thời.
   - Đã chuyển cả `3` vị trí sang `db.begin_with("BEGIN IMMEDIATE").await?` (`+0` LOC, giữ [`storage/contact.rs`](../../cms/crates/opendash-engine/src/storage/contact.rs) ở `599/600` LOC) và bổ sung in response body khi fail trong [`pipelines_and_projections.rs`](../../cms/crates/opendash-server/tests/plugin/pipelines_and_projections.rs).
2. **Đồng bộ SHA-256 fixture `opendashcms-site` (`opendashcms-cms` lịch sử, nay tách sang `opendashcms-website`):**
   - Commit `822664d76` (`PR #728`, chuyển URL GitHub sang org `OpenDash-CMS`) đã sửa `docs.json` và `hub_catalog.json` nhưng chưa cập nhật lại digest trong `cms/fixtures/opendashcms-site/manifest.json`, làm `opendashcms_site_e2e.py` lỗi `Fixture checksum mismatch: docs.json`. Đã cập nhật đúng SHA-256 cho `docs.json` và `hub_catalog.json`.
3. **Đồng bộ số migration `0081` trong tài liệu tổng quan:**
   - Cập nhật [`README.md`](../../README.md) và [`SKILL.md`](../../.agents/skills/opendash-elephant/SKILL.md) từ `0001`–`0080` (`77` migrations) sang `0001`–`0081` (`78` SQLite migrations).
4. **Khắc phục `5` lỗi script Playwright E2E phát hiện khi chạy đồng loạt trên `main`:**
   - [`patterns_inline_editor_e2e.py`](../../cms/scripts/e2e/studio/patterns_inline_editor_e2e.py): bổ sung loại trừ `/favicon.ico` (`404` console error tự động của Chromium) khớp với `13` E2E script còn lại.
   - [`single_edit_and_terms_flow_e2e.py`](../../cms/scripts/e2e/content/single_edit_and_terms_flow_e2e.py): chờ `<option value="...">` trong `quick-edit-parent` hoàn tất nạp bất đồng bộ từ `listContentEntries` trước khi đọc danh sách option.
   - [`core_blocks_v3_and_studio_route_e2e.py`](../../cms/scripts/e2e/studio/core_blocks_v3_and_studio_route_e2e.py): bấm tab `themes-workspace-tabs-import` trên `#/appearance/themes` (khớp bố cục 3 tab từ `PR #725`) và loại trừ `/favicon.ico`.
   - [`official_update_center_e2e.py`](../../cms/scripts/e2e/admin/official_update_center_e2e.py): thêm `.resolve()` cho thư mục tạm (`root = Path(tmp).resolve()`) để tránh lỗi symlink `/var -> /private/var` mặc định trên macOS.
   - `opendashcms_site_e2e.py` *(đã tách sang `opendashcms-website`)*: thu hẹp selector mở drawer mobile thành `button[data-odc-sidebar-open]` sau khi `PR #732` bổ sung `data-odc-sidebar-open="true"` lên `.odc-sidebar-group`.
5. **Nới `3` ngưỡng timeout cho chế độ `--release` thật (`F_FULLFSYNC` & `age::scrypt`):**
   - [`content_hooks.rs`](../../cms/crates/opendash-server/tests/plugin/content_hooks.rs#L148) và [`content_type_bridge.rs`](../../cms/crates/opendash-server/tests/plugin/content_type_bridge.rs#L106): nới deadline chờ khởi động server từ `15s` lên `45s`.
   - [`hub_publisher_support.rs`](../../cms/crates/opendash-server/tests/ops/hub_publisher_support.rs#L371): nới `poll_op_job` từ `240` (`12s`) lên `1,200` lần lặp (`60s`).

---

## 2. Admin Build, JS Unit Tests, Packaging & Governance Gates

| Lệnh kiểm tra | Phạm vi | Kết quả | Chứng cứ quan sát |
| --- | --- | --- | --- |
| `npm --prefix cms/admin run build` | `tsc && vite build` đóng gói `cms/admin/dist/` | **PASS** | `454 modules transformed.`, built in `8.81s` (`index-CT_u2RE5.css` `132.01 kB`, `index-BLvq8oaY.js` `1,816.61 kB`, `tinyMceBundle-BhGFSOtv.js` `1,586.23 kB`, `tinymce-source.js` `1,896.65 kB`) |
| `npm --prefix cms/admin run typecheck` | TypeScript strict | **PASS** | Exit `0` |
| `npm --prefix cms/admin run test:fields` | Field engine & `CORE_ICONS` parity (`50` icons) | **PASS** | `15/15` pass (`6` suites, `82.82ms`) |
| `npm --prefix cms/admin run test:media-preview` | Responsive media preview & CSP rewrites | **PASS** | `5/5` pass (`11.64ms`) |
| `npm --prefix cms/admin run test:nav` | Admin navigation, Hub IA & RBAC | **PASS** | `12/12` pass (`19.77ms`) |
| `npm --prefix cms/admin run test:public-blocks` | Public block JS bundle | **PASS** | `8/8` suites pass |
| `npm --prefix cms/admin run test:studio-ux` | Studio AST / Bridge CSP / Parent Tailwind | **PASS** | `20/20` pass (`284.82ms`) |
| `npm --prefix cms/admin run test:studio-components` | Studio editable components & template policy | **PASS** | `8/8` pass (`243.49ms`) |
| `node --test cms/admin/scripts/test-*.mjs` (`5` bộ Wave 3) | Zero-baseline Style A, Settings/SEO sweep, Shell/Dashboard/Media/Contact, Single Edit/Terms, Themes/Plugins/Ops/Users | **PASS** | `2/2` + `6/6` + `5/5` + `5/5` + `7/7` = `25/25` tests pass |
| `python3 cms/scripts/bump-version.py --check` | Đồng bộ `7` crates + `Cargo.lock` | **PASS** | `OK version 0.2.1 synchronized across crates and Cargo.lock` |
| `python3 cms/scripts/package-release.py --self-test && check-tag v0.2.1` | Khớp tag release & packaging self-test | **PASS** | `PASS package-release --self-test` + `OK tag v0.2.1 matches Cargo.toml 0.2.1` |
| `python3 cms/scripts/verify-release-artifact.py --self-test` | Kiểm tra checksum & vệ sinh secret bundle | **PASS** | `PASS verify-release-artifact --self-test` |
| `python3 cms/scripts/test-deploy-scripts.py --self-test` | Kịch bản cài đặt Linux/Windows/Docker | **PASS** | `PASS: deploy scripts & templates self-test` |
| `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py` | Khớp hợp đồng `59` Core blocks & Theme/Plugin schemas | **PASS** | `ok: true` (`0` skill diffs) |
| `python3 cms/scripts/build-updates-feed.py --self-test && build-cloud-library.py --self-test --check` | Updates feed & Cloud Library (`26` mẫu) | **PASS** | Exit `0` |
| `python3 cms/scripts/check-tier1-fast.py` | Toàn bộ `14` cổng tĩnh Tầng 1 (bao gồm lần chạy lại cuối sau khi cập nhật `SITEMAP.md`/specs) | **PASS** | `14/14` checks PASSED |

---

## 3. Chrome Playwright E2E — Nghiệm thu toàn bộ tính năng hậu `v0.2.0` (`13/13` PASS)

Chạy tuần tự (`concurrency: 1`) bằng `.venv-e2e` trên binary `--release` `opendash 0.2.1` (riêng `official_update_center_e2e.py` chạy theo cơ chế tự build nội bộ của script):

| Script E2E | Phạm vi PR liên quan | Kết quả | Ghi chú quan sát |
| --- | --- | --- | --- |
| [`official_update_center_e2e.py`](../../cms/scripts/e2e/admin/official_update_center_e2e.py) | `#714`, `#719` | **PASS** | `7/7` stages (`1440×900` & `390×844`) |
| [`cloud_template_library_e2e.py`](../../cms/scripts/e2e/ecosystem/cloud_template_library_e2e.py) | `#708`, `#710`, `#718` | **PASS** | `26` mẫu, Studio insert, pattern save, draft page, ZIP export |
| [`opendash_hub_publisher_e2e.py`](../../cms/scripts/e2e/ecosystem/opendash_hub_publisher_e2e.py) | `#723` | **PASS** | Hub CPTs, WebCrypto Ed25519 signing, `/updates/v1/*`, `/cloud-library/v1/*` |
| `opendashcms_site_e2e.py` *(tách sang `opendashcms-website`)* | `#723`, `#728`, `#732` | **PASS** | `21` bề mặt `opendashcms-theme` — đã chạy lại trên binary `--release` hậu đồng bộ `main@a063e6bb6` sau khi chỉnh `button[data-odc-sidebar-open]` |
| [`studio_tailwind_and_blueprint_import_e2e.py`](../../cms/scripts/e2e/studio/studio_tailwind_and_blueprint_import_e2e.py) | `#716`, `#720` | **PASS** | `--fallback-fixture`, `console_issues: 0` |
| [`field_controls_and_models_ux_e2e.py`](../../cms/scripts/e2e/content/field_controls_and_models_ux_e2e.py) | `#721` | **PASS** | `6/6` checks (`390×844` `0` overflow) |
| [`patterns_inline_editor_e2e.py`](../../cms/scripts/e2e/studio/patterns_inline_editor_e2e.py) | `#722` | **PASS** | `7/7` checks |
| [`mcp_theme_oauth_e2e.py`](../../cms/scripts/e2e/ecosystem/mcp_theme_oauth_e2e.py) | `#717` | **PASS** | `MCP_THEME_OAUTH_E2E: PASS` |
| [`shell_dashboard_media_contact_e2e.py`](../../cms/scripts/e2e/admin/shell_dashboard_media_contact_e2e.py) | `#724` | **PASS** | `9/9` checks — đã chạy lại xác nhận trên binary `--release` rebuild sau bản vá `contact.rs` |
| [`themes_plugins_safety_and_utilities_e2e.py`](../../cms/scripts/e2e/themes/themes_plugins_safety_and_utilities_e2e.py) | `#725` | **PASS** | `7/7` checks |
| [`single_edit_and_terms_flow_e2e.py`](../../cms/scripts/e2e/content/single_edit_and_terms_flow_e2e.py) | `#726`, `#730` | **PASS** | `5/5` CUJ |
| [`core_blocks_v3_and_studio_route_e2e.py`](../../cms/scripts/e2e/studio/core_blocks_v3_and_studio_route_e2e.py) | `#727` | **PASS** | Đạt cả `--fallback-fixture` và thực tế `aura-dental` (`repos/opendash-themes`) |
| [`settings_seo_style_a_sweep_e2e.py`](../../cms/scripts/e2e/admin/settings_seo_style_a_sweep_e2e.py) | `#729` | **PASS** | `PASS settings_seo_style_a_sweep_e2e.py` |

---

## 4. Tier-2 Full Workspace Rust `--release` & Schema Budget

1. **Kiểm tra ngân sách SQLite Schema (`--release`):**
   - `TMPDIR=/private/tmp cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
   - Kết quả: **`PASS`** (`0.52s`, `NATIVE_SQLITE_VERSION=3.51.3`, `SCHEMA_BUDGET_USAGE objects=420 single_sql_bytes=5988 total_sql_bytes=178281`, dưới trần `1,024` objects / `256 KiB` / `2 MiB`).
2. **Lượt quét toàn workspace ban đầu (`--no-fail-fast -j 4 --release --workspace --lib --tests`):**
   - Toàn bộ `21` binary (`1,114` test thực thi + `3` skipped): **`1,111 passed (4 slow), 3 failed, 3 skipped`** trong `1,611.977s` (`1,012/1,012` pass trên `19` binary còn lại; `3` lỗi nằm ở `content_hooks`, `hub_publisher`, `pipelines_and_projections`).
3. **Lượt kiểm chứng lại theo phạm vi sau khi sửa lỗi `BEGIN IMMEDIATE` ở `contact.rs` & nới `3` ngưỡng timeout `--release`:**
   - `opendash-engine --lib -E 'test(/contact/)'` (`--release`): **`12 passed, 0 failed`** (`1.404s`, `415` filtered out).
   - `opendash-server --test plugin --test ops` (`--release`, `-j 4 --no-fail-fast`): **`102 tests run: 102 passed (2 slow), 0 failed, 0 skipped`** (`562.381s`).
   - Tổng lũy kế toàn workspace sau bản sửa cuối (`19` binary không bị ảnh hưởng đã đạt từ lượt quét đầy đủ + `opendash-engine` contact unit tests + `2` binary tích hợp `plugin`/`ops` chạy lại toàn bộ): **`1,114 passed, 0 failed, 3 skipped`** (`100%` test chạy được đều PASS ở `--release`).
4. **Tái kiểm chứng có phạm vi hậu đồng bộ `origin/main@a063e6bb61b9` (`PR #731`–`#733`):**
   - `python3 cms/scripts/bump-version.py --check` (`0.2.1` trên `7` crates + `Cargo.lock`) & `package-release.py check-tag v0.2.1`: **`PASS`**
   - `python3 cms/scripts/build-cloud-library.py --self-test` & `--check` (`26` mẫu): **`PASS`**
   - `python3 cms/scripts/check-tier1-fast.py`: **`PASS`** (`14/14` checks trong `13.11s`)
   - Biên dịch tăng dần `cms/target/release/opendash` (`opendash 0.2.1`) & `./cms/target/release/opendash --check-theme cms/examples/themes/opendashcms-theme`: **`PASS`** (`"ok": true`)
   - `cargo test -q --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib m6_s05_tests`: **`PASS`** (`22 passed; 0 failed; 0 ignored; 406 filtered out`, `0.03s`)
   - `cargo test -q --manifest-path cms/Cargo.toml --locked --release -p opendash-server --test builder -- cloud_template_library v3_blocks`: **`PASS`** (`3 passed; 0 failed; 0 ignored; 29 filtered out`, `13.98s`)
   - `opendashcms_site_e2e.py --binary cms/target/release/opendash`: **`PASS`** (`21` bề mặt)

---

## 5. Release Single Binary & Archive Smoke (`v0.2.1`)

- **Binary `--release` cuối cùng (hậu đồng bộ `main@a063e6bb61b9`):** `cms/target/release/opendash` (`TMPDIR=/private/tmp cargo build --manifest-path cms/Cargo.toml --locked --release -p opendash-server --bin opendash`)
  - **Kích thước:** `124M`
  - **SHA-256:** `3a7134f2c97d1d6fd788ff5f4851ceb068fb1caced482bf68534a4`

| Kiểm tra smoke (trên site cô lập `/private/tmp/od-v021-smoke2.*`, `OPENDASH_PORT=18799`) | Kết quả | Chi tiết |
| --- | --- | --- |
| `opendash --version` | **PASS** | `opendash 0.2.1` (xác nhận lại trên binary cuối `3a7134f2c97d...`) |
| `--check-theme` / `--check-plugin` | **PASS** | `opendashcms-theme` (`1.0.0`, `"ok": true`) chạy lại trên binary cuối `3a7134f2c97d...`; `opendash-starter-theme` (`1.2.0`, `19` blocks) & `plugin-js-example` (`1.0.0`, `manifest_schema: 3`) chạy trên binary `0.2.1` đầu lượt |
| `opendash init`, `--check-config`, `serve`, `/api/health`, `/admin/`, `healthcheck --json`, `doctor` | **PASS** | `/api/health` HTTP `200` (`"status":"ok"`), `/admin/` HTTP `200` (`456 B` HTML nhúng), `healthcheck --json` `{"ok":true,"status":200}`, `doctor` toàn bộ checks `[pass]` (chạy trên binary `4c8f294ad965...` trước đồng bộ `#733`, vốn chỉ sửa `blocks_section.rs` `+4/-2`) |
| `package-release.py bundle --tag v0.2.1 --target x86_64-apple-darwin` | **PASS** | `opendash-v0.2.1-x86_64-apple-darwin.tar.gz` (`43M`, SHA-256 `94d3773726df3fb8f7c21662181fb425364eb2609bb095f470a258438970e8d4`) |

---

## 6. Hạng mục `NOT RUN` (Ngoài phạm vi chạy local trên macOS)

- **Biên dịch chéo `5` nền tảng & xuất bản Docker/GHCR + GitHub Release (`Linux musl x86_64/aarch64`, `macOS arm64/x86_64`, `Windows x86_64`, `ghcr.io/opendash-cms/opendash-cms:v0.2.1`):** `NOT RUN` cục bộ; sẽ chạy tự động bởi workflow [`release.yml`](../../.github/workflows/release.yml) trên GitHub Actions sau khi Owner chốt merge PR và push tag `v0.2.1`.
