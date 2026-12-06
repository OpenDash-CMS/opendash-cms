# Goldfish Round 1 Review Report — Build & Test Pipeline Speedup (`build-and-test-speedup`)

- **Feature Spec:** [`docs/designs/build-and-test-speedup.md`](../../build-and-test-speedup.md)
- **Reviewed Baseline:** `origin/main @ bb534c9e6` (worktree `../worktrees/orion-build-and-test-speedup`, `Status: Draft`)
- **Review Date:** 2026-12-06
- **Reviewers:**
  - `egm-design` (Architecture & Security Critic · `inherit`)
  - `egm-codebase-details` (Codebase & Toolchain Auditor · `inherit`)
  - `egm-structural` (EGM Spec Structure Validator · `flash`)
- **Outcome:** All **7 distinct Blockers** (across `egm-structural`, `egm-design`, `egm-codebase-details`), **7 distinct Majors**, and **5 Minors** were resolved directly in `build-and-test-speedup.md` and `SITEMAP.md` (**0 remaining Blocker/Major**).

---

## Findings & Resolutions Summary

### Blockers (7 — All Resolved)

| # | Reviewer | Area | Finding | Resolution Applied |
| --- | --- | --- | --- | --- |
| B1 | `egm-structural` | EGM / `check-plans.py` | Heading `## 8. Detailed Implementation Plan` would fail `check-plans.py` (`Approved` exact string check) and `/egm-review` split. | Removed `1.`–`8.` prefixes so exact `## Detailed Implementation Plan` heading matches `docs/designs/README.md` & `check-plans.py`. |
| B2 | `egm-design`, `egm-codebase-details` | `.gitignore` + `S04` | `/cms/target/` & `/cms/admin/node_modules/` with trailing `/` do not match Git symlinks (`120000`), leaving worktrees dirty & breaking `run-tests.py --changed`. | Added `.gitignore` edits (`/cms/target` & `/cms/admin/node_modules`, no trailing slash) to `S04` File Ownership & Target Files. |
| B3 | `egm-design`, `egm-codebase-details` | `S04` (`paths_resolve.rs`, `paths.rs`) | Symlinked `cms/target -> .cargo-target-<agent>` breaks `workspace_dev_site_root`/`default_site_root` (`ends_with("cms/target")`) and could write `database/`/`runtime/` into shared target cache. | Added `paths_resolve.rs` & `paths.rs` `is_shared_bin_dir` `.cargo-target-*` fail-closed guard + documented passing `--site` / `OPENDASH_SITE_ROOT` (`dev.py --site-root`). |
| B4 | `egm-design`, `egm-codebase-details` | `S04` (`worktree.py`, `dev.py`) | Windows `WinError 1314` on `os.symlink`, Python `is_symlink()` missing NTFS junctions (risking `rmtree` into shared target/`main`), broken-symlink `.exists()` false, and `dev.py` running `npm ci` over symlinked `node_modules`. | Added Windows `mklink /J` / graceful `--isolated-target` fallback, reparse-point checks (`is_symlink()` \| `isjunction` \| `FILE_ATTRIBUTE_REPARSE_POINT`) without `.exists()`, `os.rmdir` for Win dir links, `package-lock.json` SHA-256 match before sharing `node_modules`, and `dev.py` unlink-before-`npm ci` guard. |
| B5 | `egm-design`, `egm-codebase-details` | `S02` (`fast_test_template.rs`, `config.rs`, `auth.rs`, `main.rs`) | Unscoped `OnceLock<bool>` breaks single-process dual-mode unit tests; `OPENDASH_BIND_ADDR` string check missed `config/site.json` `listen_ip` & `ContainerProxy`; predictable template path in `/tmp`; Windows `rename` `ERROR_SHARING_VIOLATION` race & missing `create_dir_all` / lock / readiness count check. | Replaced global-only check with pure testable helpers (`debug_fast_test_mode_from_env`, `hash_password_with_fast_mode`, `init_db_with_options`), added `main.rs` fail-closed check against `BindMode::ContainerProxy` & `dev.py` `OPENDASH_LIVE_SERVER=1`, enforced `0o700` `mkdtemp` + mandatory `<schema_block_digest>` + cross-process advisory `.lock` (`File::lock()`) + `sqlite_open_path` + Windows sharing retry + `_sqlx_migrations`/`59` core block verification + `<tpl_path>*` glob cleanup. |
| B6 | `egm-codebase-details` | `S03` (`run-tests.py`) | `10` domain-routed unit-test modules (`api_audit`, `backup::artifact_tests`, `routes::api_v1::media`, `routes::mcp_http::block_digest`, `routes::public_csp`, `storage::{activity_logs,contact_triage,contact_export,restore,template_queries}`) lacked entries in `GROUPS[*].unit_filters`; security-critical `api_auth.rs`, `routes/{api_v1,mcp_http}/{mod,dispatch}.rs`, `routes/{auth*,users,oauth}`, `storage/{api_tokens,oauth,auth*}` were under-escalated; `plugin_db`/`customers`/`public_csp`/`seo`/`media`/`cli_theme`/`seo_openapi`/`template_queries` missed multi-domain groups. | Added all `10` missing `unit_filters` (including `compiled_schema_budget` under `storage::restore`), kept all Bearer/OAuth/Auth/MCP dispatcher/ApiV1 router files at `escalate_all`, and corrected multi-domain group mappings (`check-i18n-inventory.json` also listed if `fast_test_template.rs` adds diagnostics). |
| B7 | `egm-codebase-details` | `S01` (`build.rs` Markdown link) | Active Markdown link to `cms/crates/opendash-server/build.rs` inside `build-and-test-speedup.md` would fail `check-plans.py` as soon as S01 deletes that file. | Replaced with inline code in `build-and-test-speedup.md`. |

---

### Majors (7 — All Resolved)

| # | Reviewer | Area | Finding | Resolution Applied |
| --- | --- | --- | --- | --- |
| M1 | `egm-structural` | `SITEMAP.md` | Table 1 separator line had 7 columns (`\| --- \|` extra) for a 6-column table. | Normalized separator row in `SITEMAP.md` to 6 columns. |
| M2 | `egm-design` | `S04` (`worktree.py`) | Two concurrent worktrees of the same `--agent` sharing `.cargo-target-<agent>` invalidate workspace crates & overwrite `debug/opendash`. | Added active-worktree occupancy check (`parse_worktree_list()`); auto-falls back to isolated target when another active worktree of that agent already holds the shared target, preserving sequential reuse across merges. |
| M3 | `egm-design` | `S02` (`package_fs`, `cli_setup_test`, `storage/mod.rs`) | Skipping all of `sync_dir` masks missing-dir errors; inheriting `OPENDASH_TEST_TEMPLATE_DB` bypasses fresh migration testing in `cli_setup_test` and `Normal` sync testing in `storage::tests`. | Kept `File::open(path)?` in `sync_dir`, cleared `OPENDASH_TEST_TEMPLATE_DB`/`OPENDASH_DEBUG_FAST_TEST` in `cli_setup_test::serve_banner_check_migration_and_db_compat_roundtrip`, and added `init_db_with_options(..., false)` coverage in `storage::tests`. |
| M4 | `egm-design`, `egm-codebase-details` | `S03` (`run-tests.py`) | `routes/api_v1/mod.rs` & `routes/mcp_http/mod.rs` not compatible with `WIRING_ONLY_FILES`; `opendash-embedded-assets` needed `{"theme","builder","i18n","ops"}`; Windows `TEMP`/`TMP` needed canonicalization in `canonical_tmpdir_env`. | Kept `routes/api_v1/mod.rs` and `routes/mcp_http/mod.rs` at `escalate_all`, expanded `opendash-embedded-assets` group coverage + Windows `TEMP`/`TMP` canonicalization in `canonical_tmpdir_env`. |
| M5 | `egm-codebase-details` | `S03` (`cargo-nextest`) | Workspace-wide `cargo nextest run -E '...'` compiles & links all 13 integration binaries (`4m 55s` bottleneck) and lacked explicit matchers/`--workspace --filter`. | Changed `nextest` command builder to pass Cargo `-p`/`--bin`/`--test` target flags alongside explicit `-E` test-name filtersets (`test(/^.../)` / `test(~...)`), plus `--workspace` `--filter` support. |
| M6 | `egm-codebase-details` | `S01` (`opendash-embedded-assets`) | Needed `debug-embed` feature forwarding (`debug-embed = ["rust-embed/debug-embed"]`), updated `check-standards.py --self-test` fixtures, `bump-version.py:181` message, `README` files, and accurate `dev` vs `debug-embed`/`--release` rebuild verification (`vi.po` in `dev`, `admin/dist/` under `debug-embed`/`--release`). | Added `debug-embed` forwarding, `check-standards.py::self_test()` updates, `bump-version.py:181`, `opendash-server/README.md`, `cms/scripts/README.md`, and accurate verification steps in `S01` & `Verification Plan`. |
| M7 | `egm-codebase-details` | `S02` (`customer_auth`, `crypto_ops`, `check-i18n`) | Clarified `customer_auth::DUMMY_CUSTOMER_TIMING_HASH`, kept `plugin/host_ops/crypto_ops.rs` at `Argon2::default()`, and noted `i18n-inventory.mjs` coverage for any new Rust errors. | Documented leaving `crypto_ops.rs` untouched and syncing `check-i18n-inventory.json` if `fast_test_template.rs` adds Rust error diagnostics. |

---

### Minors (5 — All Resolved)

- Corrected embedded core block count across the spec from `54` / `54+` → **`59`** (`+ 26 Starter = 85`).
- Updated unmapped `.rs` baseline count (`174` escalating `.rs` inside `opendash-core` + `opendash-server/src`, noting `25` `field_schema/` files remain intentionally escalating, `4` `tests/support/` files and `1` `build.rs` ignored/moved).
- Added `python3 cms/scripts/worktree.py --self-test`, `sys.executable` portability (for Windows), and clear `cms/admin/node_modules/typescript` missing hint to `check-tier1-fast.py` (`S05`), plus `check_standards.py` scope precision (exclude `opendash-embedded-assets/build.rs` from server/core rules if unneeded, scan `src/*.rs` + `Cargo.toml`).
- Fixed explicit path prefixes in `Target Files to Create/Modify`, eliminated `config.rs` vs `fast_test_template.rs` ambiguity for `debug_fast_test_mode()`, and synced `SITEMAP.md` `Components`.
