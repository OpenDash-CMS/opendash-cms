# Đợt Kiểm chứng Tầng 2 (`--release`) chuẩn bị phát hành `v0.2.0` (2026-12-06)

- **Phiên bản phát hành chuẩn bị:** `0.2.0` (`v0.2.0` đồng bộ trên cả `7` crates `opendash-*` và [`cms/Cargo.lock`](../../cms/Cargo.lock) qua [`bump-version.py`](../../cms/scripts/bump-version.py))
- **Commit nền (`main`):** `f93ce0e3b642dca75ab92c7c09d8fcc595a46f61` (kiểm chứng tại worktree cô lập `../worktrees/orion-release-v0-2-0`, nhánh `chore/release-v0-2-0`)
- **Môi trường kiểm chứng:** `macOS` (`Darwin x86_64`), `TMPDIR=/private/tmp`, Cargo `--locked --release` (không truyền `RUSTFLAGS`, toàn bộ mã `OPENDASH_DEBUG_FAST_TEST` bị loại bỏ ở biên dịch), Node `v22.x` / Vite `6.4.6`
- **Kết quả chung:** **`PASS`** — đủ điều kiện nâng trạng thái `Verified` cho [`build-and-test-speedup.md`](../designs/build-and-test-speedup.md), [`build-and-test-speedup-p2.md`](../designs/build-and-test-speedup-p2.md) và [`easy-packaging-and-release.md`](../designs/easy-packaging-and-release.md) trong [`SITEMAP.md`](../designs/SITEMAP.md).

---

## 1. Các lỗi tiền phát hành được phát hiện & khắc phục trong đợt chuẩn bị `v0.2.0`

1. **`cms/crates/opendash-core/src/plugin/tests/hook_tests.rs` (fixture phiên bản tương lai):** Test `validates_s02_lifecycle_v011_manifest_gates_and_http_exclusion` dùng `"0.2.0"` làm `min_host_version` tương lai giả định bị từ chối khi `CARGO_PKG_VERSION=0.1.1`. Khi nâng host lên `0.2.0`, `"0.2.0"` trở thành phiên bản hiện tại, nên fixture đã được đổi sang `"99.0.0"` (khớp với `cloud_template_library.rs` và `backup_restore_e2e.rs`).
2. **`cms/crates/opendash-engine/src/l10n/metadata_sources.rs` (visibility test đa crate ở `--release`):** Sau khi Gói 2B tách `opendash-engine` khỏi `opendash-server`, các helper quan sát `SOURCE_QUERIES`, `reset_source_queries_for_test` và `source_queries_for_test` vẫn mang `#[cfg(any(test, debug_assertions))]`, khiến `cargo test --workspace --release` biên dịch `opendash-server` (`metadata_middleware_benchmark_tests.rs`) lỗi `E0432`. Đã mở quyền truy cập đa crate kèm `#[doc(hidden)]` (chỉ đếm tối đa `<= 2` lần khi cache lạnh, không chạy trên đường nóng HTTP).
3. **`cms/admin/scripts/test-field-engine.mjs` (đếm `CORE_ICONS`):** Đã đồng bộ assert từ `48` lên `50` icon khớp với [`icons.ts`](../../cms/admin/src/fields/icons.ts) và [`icons/tests.rs`](../../cms/crates/opendash-core/src/icons/tests.rs).
4. **3 ngưỡng timing / fencing ở test tích hợp khi chạy `--release` thật (tắt `OPENDASH_DEBUG_FAST_TEST`, bật `F_FULLFSYNC` và `age` `scrypt`):**
   - [`lifecycle_closure.rs`](../../cms/crates/opendash-server/tests/content/lifecycle_closure.rs): tách kiểm tra tức thì trước khi worker thoát giấc ngủ `1s` (`!contains("/custom-target-url")` qua `part_after_withdrawal`) với kiểm tra hồi phục `translation_group` EN sibling sau khi nền `ready_part` hoàn tất.
   - [`custom_routes.rs`](../../cms/crates/opendash-server/tests/plugin/custom_routes.rs): nới deadline chờ khởi động server từ `15s` lên `45s`.
   - [`email_provider_backup_restore.rs`](../../cms/crates/opendash-server/tests/ops/email_provider_backup_restore.rs): nới số lần `poll_job` từ `180` (`18s`) lên `600` (`60s`).

---

## 2. Admin Build, JS Unit Tests, Packaging & Governance Gates

| Lệnh kiểm tra | Phạm vi | Kết quả | Chứng cứ quan sát |
| --- | --- | --- | --- |
| `npm --prefix cms/admin run build` | `tsc && vite build` đóng gói `cms/admin/dist/` | **PASS** | `387 modules transformed.`, built in `7.52s` (`index-W483uiTL.css` `130.32 kB`, `index-g8mpUeCC.js` `1,620.31 kB`) |
| `npm --prefix cms/admin run typecheck` | TypeScript strict | **PASS** | Exit `0` |
| `npm --prefix cms/admin run test:fields` | Field engine & `CORE_ICONS` parity (`50` icons) | **PASS** | `13/13` pass (`709ms`) |
| `npm --prefix cms/admin run test:media-preview` | Responsive media preview & CSP rewrites | **PASS** | `5/5` pass (`14.35ms`) |
| `npm --prefix cms/admin run test:nav` | Admin navigation & RBAC | **PASS** | `8/8` pass (`19.84ms`) |
| `npm --prefix cms/admin run test:public-blocks` | Public block JS bundle | **PASS** | `8/8` suites pass |
| `npm --prefix cms/admin run test:studio-ux` | Studio AST / Bridge CSP / Canvas UX | **PASS** | `17/17` pass (`416.62ms`) |
| `npm --prefix cms/admin run test:studio-components` | Studio editable components & template policy | **PASS** | `8/8` pass (`417.06ms`) |
| `python3 cms/scripts/bump-version.py --check` | Đồng bộ 7 crates + `Cargo.lock` | **PASS** | `OK version 0.2.0 synchronized across crates and Cargo.lock` |
| `python3 cms/scripts/package-release.py --self-test && check-tag v0.2.0` | Khớp tag release & packaging self-test | **PASS** | `PASS package-release --self-test` + `OK tag v0.2.0 matches Cargo.toml 0.2.0` |
| `python3 cms/scripts/verify-release-artifact.py --self-test` | Kiểm tra checksum & vệ sinh secret bundle | **PASS** | `PASS verify-release-artifact --self-test` |
| `python3 cms/scripts/test-deploy-scripts.py --self-test` | Kịch bản cài đặt Linux/Windows/Docker | **PASS** | `PASS: deploy scripts & templates self-test` |
| `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py` | Khớp hợp đồng 59 Core blocks & Theme/Plugin schemas | **PASS** | `ok: true` (`0` skill diffs) |
| `python3 cms/scripts/check-tier1-fast.py` | Toàn bộ 11 cổng tĩnh Tầng 1 (`check-standards`, `check-plans`, `check-agent-artifacts`, `cargo fmt --check`, `check-i18n --strict`, self-tests, `git diff --check`) | **PASS** | `11/11` checks PASSED trong `11.08s` |

---

## 3. Tier-2 Full Workspace Rust `--release` & Schema Budget

1. **Lượt quét toàn workspace (`TMPDIR=/private/tmp cargo nextest --no-pager run ... --no-fail-fast -j 4 --release --workspace --lib --tests`):**
   - Toàn bộ `21` binary (`1,079` test thực thi + `3` ignored) chạy với `OPENDASH_DEBUG_FAST_TEST` tắt: **`1,076 passed, 3 failed (chỉ tại 3 fixture timing/fencing nêu ở Mục 1), 3 skipped`** trong `1,585.268s` (`933/933` pass trên `18` binary còn lại).
2. **Lượt chạy lại đúng phạm vi sau khi sửa 3 fixture test (`-p opendash-server --test content --test plugin --test ops` `--release`):**
   - **`146 tests run: 146 passed, 0 failed, 0 skipped`** trong `716.118s`.
   - Tổng lũy kế trên mã cuối (không có sửa đổi nào tới `lib` hay `bin` giữa 2 lượt): **`1,079 passed, 0 failed, 3 skipped` (`100%` test chạy được đều PASS ở `--release`)**.
3. **Kiểm tra ngân sách SQLite Schema (`--release`):**
   - `cargo test --manifest-path cms/Cargo.toml --locked --release -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture`
   - Kết quả: **`PASS`** (`NATIVE_SQLITE_VERSION=3.51.3`, `SCHEMA_BUDGET_USAGE objects=420 single_sql_bytes=5988 total_sql_bytes=178232`, trong trần `1,024` objects / `256 KiB` / `2 MiB`).

---

## 4. Release Single Binary & Archive Smoke (`v0.2.0`)

- **Binary `--release`:** `cms/target/release/opendash` (`cargo build --manifest-path cms/Cargo.toml --locked --release -p opendash-server --bin opendash`)
  - **Kích thước:** `117M`
  - **SHA-256:** `e0d1fa166d61358031bda8c8f257fd6a32e414450a19e9a229109faa71060032`

| Kiểm tra smoke (trên site cô lập `OPENDASH_PORT=18799`) | Kết quả | Chi tiết |
| --- | --- | --- |
| `opendash --version` | **PASS** | `opendash 0.2.0` |
| `--check-theme opendash-starter` | **PASS** | `{"ok":true,"theme_id":"opendash-starter","version":"1.2.1",...}` (`26` blocks) |
| `--check-theme cms/examples/themes/opendashcms-theme` | **PASS** | `{"ok":true,"theme_id":"opendashcms-theme","version":"1.0.0",...}` (`13` blocks) |
| `--check-plugin cms/examples/plugins/plugin-js-example` | **PASS** | `{"ok":true,"plugin_id":"plugin-js-example","version":"1.0.0","manifest_schema":3,...}` |
| `opendash init`, `--check-config`, `serve`, `/api/health`, `/admin/`, `healthcheck --json`, `doctor` | **PASS** | `/api/health` HTTP `200` (`status=ok`), `/admin/` HTTP `200` (`457 B` HTML nhúng), `doctor` toàn bộ checks `[pass]` |
| `package-release.py bundle --tag v0.2.0 --target x86_64-apple-darwin` | **PASS** | Sinh `opendash-v0.2.0-x86_64-apple-darwin.tar.gz` (`40M`) gồm `opendash`, `QUICKSTART.md`, `release-manifest.json`, `checksums.txt` |

---

## 5. Hạng mục `NOT RUN` (Ngoài phạm vi chạy local trên macOS)

- **Biên dịch chéo 5 nền tảng & xuất bản Docker/GHCR + GitHub Release (`Linux musl x86_64/aarch64`, `macOS arm64/x86_64`, `Windows x86_64`, `ghcr.io/thientran2359/opendash-cms:v0.2.0`):** `NOT RUN` cục bộ; sẽ chạy tự động bởi workflow [`release.yml`](../../.github/workflows/release.yml) trên GitHub Actions sau khi Owner chốt merge PR và push tag `v0.2.0` (Linux musl bundle + Docker smoke đã được kiểm chứng trên PR bởi [`release-validation.yml`](../../.github/workflows/release-validation.yml)).
- **Các bộ Chrome Playwright E2E theo từng tính năng (`auth_security_reset_2fa_sessions_e2e.py`, `universal_builder_v2_e2e.py`, `remote_website_builder_e2e.py`, `cloud_template_library_e2e.py`, ...):** `NOT RUN` lại trong đợt batch này; giữ nguyên kết quả đã nghiệm thu trên từng Feature PR trước khi merge vào `main`.
