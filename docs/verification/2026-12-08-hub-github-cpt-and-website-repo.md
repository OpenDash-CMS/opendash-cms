# Website Repo Extraction (`opendashcms-website`), `opendash-hub` Plugin V4 & GitHub-Backed CPT Static Feed Sync — Feature Verification

- **Date:** 2026-12-08
- **Author / Implementer:** Orion (`PR #737` `feat/hub-github-cpt-and-website-repo` -> `main@c01404df2`, `PR #739` `feat/hub-monorepo-library-sync`)
- **Status:** Implemented (PR #737 merged into `main@c01404df2`; PR #739 S06 + metabox/activity-log fixes approved by Owner for Gate 2 merge on top of `origin/main@4a2f0a87`)
- **Baseline:** `origin/main@bd2f072f9` (PR #737), then `origin/main@4a2f0a87` (PR #739 post-sync)
- **Checkpoints on Branch:** Design `7094ca7a5`, S02 `43fd6c9fe`, S03 `f0a48f1d9`, S04 `39eaa352c`, `origin/main` merge `76912d92a`, S05 merge `c01404df2` (`PR #737`); follow-up S06 `6b96c481`, `PluginMetaboxPanel`/`record_hub_activity` fixes `2f8254ca` & `f4711b16` (`PR #739`).
- **Standalone Website Repo:** `OpenDash-CMS/opendashcms-website` at `main@77f6e01` (`110` Cloud Templates / `12` Themes / `2` Schema-4 JS Plugins / `3` Core Releases) + `OpenDash-CMS/opendash-templates` at `main@6e30f49`.
- **Environment:** macOS (`Darwin`), Python 3.13 (`/Users/thientran/.local/bin/python3` & `.venv-e2e/bin/python`), `opendash` dev binary built via `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server --bin opendash` (`188,797,136` bytes), headless Chrome via Playwright.
- **Related Docs:** [Design Spec](../designs/hub-github-cpt-and-website-repo.md) · [Design Sitemap](../designs/SITEMAP.md) · [M8 Writer & Recovery Inventory](../contracts/M8_WRITER_INVENTORY.md) · [Plugin ABI](../contracts/PLUGIN_ABI.md)

---

## Delivered Scope & Architectural Boundaries

1. **Standalone `opendashcms-website` Repository (`main@7293b79`):**
   - Contains `themes/opendashcms-theme/` (`theme_id: "opendashcms-theme"`, `version: "1.0.0"`), `plugins/opendash-hub/` (`manifest_schema: 4`, `plugin_id: "opendash-hub"`, `version: "0.2.1"`, hooks `["plugin/after_enable"]`), `site-content/` (`26` Cloud Library templates, docs, posts, pages, catalog entries), and isolated runner tooling (`scripts/dev_site.py`, `scripts/pack_website.py`, `scripts/tests/`).
   - Default local origin `127.0.0.1:18890`, runtime isolated under `./runtime/local-site/`, rejecting reserved ports (`18766`, `10002`).
2. **Core Decoupling in `opendash-cms`:**
   - Removed all `opendashcms-theme` website assets, `fixtures/opendashcms-site/`, and `cms/scripts/opendashcms_site/` from `opendash-cms` (`cms/admin/` has `0` references to `opendashcms-theme`).
   - Replaced theme-name coupling with dynamic 4-CPT active/declared non-`user` detection + `SiteCacheEpoch` invalidation and `React.lazy` `HubPublisherPage` splitting in [AdminToolsOutlet.tsx](../../cms/admin/src/features/operations/AdminToolsOutlet.tsx).
   - Self-contained test fixture in [hub_test_fixture.py](../../cms/scripts/e2e/ecosystem/hub_test_fixture.py) and [hub_publisher_support.rs](../../cms/crates/opendash-server/tests/ops/hub_publisher_support.rs) (`theme_id: "hub-test-theme"`).
3. **GitHub-Backed CPT -> Static Feed Materialization & Optional Auto-Sign:**
   - Added constant-time HMAC webhook `POST /api/public/hub/github-webhook` ([webhook.rs](../../cms/crates/opendash-server/src/routes/hub/webhook.rs), exempted from browser `Origin` checks in [app_origin.rs](../../cms/crates/opendash-server/src/app_origin.rs)), SSRF-safe Pinned-DNS GitHub archive fetcher & ZIP-bomb/subpath validator ([github_fetch.rs](../../cms/crates/opendash-engine/src/hub/github_fetch.rs), [github_sync.rs](../../cms/crates/opendash-engine/src/hub/github_sync.rs)), direct CAS writeback preserving `published` status for `cloud_template` ([storage/hub/github.rs](../../cms/crates/opendash-engine/src/storage/hub/github.rs), [github_events.rs](../../cms/crates/opendash-engine/src/storage/hub/github_events.rs)), and dirty hooks across Admin/API v1/MCP/Revisions paths.
   - Added optional external Ed25519 auto-sign & expiry renewal worker ([auto_sign.rs](../../cms/crates/opendash-engine/src/hub/auto_sign.rs), [updates_rollback.rs](../../cms/crates/opendash-engine/src/hub/updates_rollback.rs), [crypto.rs](../../cms/crates/opendash-engine/src/updates/crypto.rs)), Agent REST endpoints `/api/v1/hub/{status,sync}` ([api_v1/hub.rs](../../cms/crates/opendash-server/src/routes/api_v1/hub.rs)), MCP `hub_get_status` / `hub_sync_feeds` ([tools_hub.rs](../../cms/crates/opendash-server/src/routes/mcp_http/tools_hub.rs), [mcp/tools.rs](../../cms/crates/opendash-server/src/mcp/tools.rs)), and integration coverage ([hub_github_sync.rs](../../cms/crates/opendash-server/tests/ops/hub_github_sync.rs)).
4. **Zero-Migration & Dependency Invariants:**
   - `0` SQL migrations (`cms/crates/opendash-migrations/` diff empty vs `origin/main`).
   - `0` Rust or npm dependency additions (`cms/Cargo.lock`, `cms/admin/package.json`, `cms/admin/package-lock.json` diffs empty vs `origin/main`).

---

## Executed Verification Checks

| Check | Command / Scope | Observed Result |
| --- | --- | --- |
| Tier 1 Static Gate (after final doc edits) | `/Users/thientran/.local/bin/python3 cms/scripts/check-tier1-fast.py` | **PASS** (`14/14` gates: `standards`, `standards-self-test`, `plans`, `plans-self-test`, `agent-artifacts`, `bump-version-self-test`, `run-tests-self-test`, `worktree-self-test`, `theme-kit-verify`, `theme-kit-self-test`, `cargo-fmt`, `i18n-strict`, `sdk-package-parity`, `git-diff-check`) |
| Admin Production Build (after final TS edits) | `npm --prefix cms/admin run build` | **PASS** (built in `7.66s`, `HubPublisherPage` lazy chunk emitted) |
| Workspace Rust Test Suite (after final Rust edits) | `/Users/thientran/.local/bin/python3 cms/scripts/run-tests.py --changed` | **PASS** (`1,121` passed, `0` failed, `3` skipped across `21` binaries in `829.9s` / `547.452s` nextest; includes `hub_github_sync` & full `--workspace --lib --tests` triggered by `app_origin.rs`) |
| Binary Build | `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server --bin opendash` | **PASS** (`Finished dev profile` in `4m 05s`) |
| Test Theme Fixture CLI Check | `opendash check theme <hub-test-theme.zip>` | **PASS** (`ok: true`, `7` templates, `2` parts, `3` page_layouts, `3` patterns, `2` blocks, `1` asset) |
| Playwright Chrome E2E — Hub Publisher | `.venv-e2e/bin/python cms/scripts/opendash_hub_publisher_e2e.py --binary ...` | **PASS** (`PASS opendash_hub_publisher_e2e.py`, `0` page/console/CSP/overflow errors) |
| Playwright Chrome E2E — Cloud Library | `.venv-e2e/bin/python cms/scripts/cloud_template_library_e2e.py --binary ...` | **PASS** (`Built cloud-library: 26 templates`, `PASS cloud_template_library_e2e.py`) |
| Standalone Website Pack & CLI Validation | `scripts/pack_website.py --binary ...` (in `repos/opendashcms-website` `7293b79`) | **PASS** (`opendashcms-theme` folder & `.zip` `ok: true` `359,293` B; `opendash-hub` `manifest_schema: 4` folder & `.zip` `ok: true` `6,860` B) |
| Standalone Website Browser JS Unit | `node scripts/tests/test_opendashcms_theme_browser.mjs` | **PASS** (`test_opendashcms_theme_browser: PASS`) |
| Standalone Website Runner Unit Tests | `/Users/thientran/.local/bin/python3 -m unittest discover -s scripts/tests -p "test_*.py" -v` | **PASS** (`6/6` tests in `0.244s` OK, including `<= 600` LOC guard) |
| Standalone Website Live Smoke | `/Users/thientran/.local/bin/python3 scripts/dev_site.py smoke --binary ...` | **PASS** (`{"ok": true, "surfaces": 9, "plugin_id": "opendash-hub"}`) |

---

## Not Run / Deferred Scope

- **Tier 2 (`--release`) Batch Suite:** `python3 cms/scripts/run-tests.py --group all --release` — **NOT RUN** in this feature verification (deferred to the next release batch per EGM 3-tier policy).
- **External GitHub Remote & Production Cutover:** Creating/pushing the remote GitHub repository for `opendashcms-website` (completed at `OpenDash-CMS/opendashcms-website` `main@77f6e01`) and provisioning `OPENDASH_HUB_SIGNING_KEY_FILE` outside `SitePaths` on live `opendashcms.com` remain Owner deployment steps.

---

## Slice S06 & PR #739 Follow-Up Verification

1. **Delivered in `feat/hub-monorepo-library-sync` ([PR #739](https://github.com/OpenDash-CMS/opendash-cms/pull/739)):**
   - **Monorepo Hub Sync (`S06`, `6b96c481`):** Slashed-archive `cloud_template` slicing by `slug` for `library/` monorepos (`> 256` files without root `item.json`) in `github_fetch.rs` & `cloud_import.rs`, per-cycle `CycleArchiveCache` in `github_sync.rs`, `OPENDASH_HUB_AUTO_SYNC` worker toggle (`config.rs`, `hub/worker.rs`), scoped `refs/heads/<branch>` + `<slug|package_id>-v` / `@` GitHub webhooks (`webhook.rs`, `github_events.rs`), and end-to-end integration test `monorepo_library_slug_slicing_dedup_cache_and_scoped_webhooks` in [hub_monorepo_sync.rs](../../cms/crates/opendash-server/tests/ops/hub_monorepo_sync.rs).
   - **CPT Edit White-Screen & `activity_logs` Fixes (`2f8254ca`, `f4711b16`):** Removed `skip_serializing_if = "Vec::is_empty"` on `PanelKind::PluginMetabox::fields` in [layout_types.rs](../../cms/crates/opendash-core/src/content/editor_projection/layout_types.rs) (with unit test `plugin_metabox_serializes_empty_fields_and_deserializes_omitted_fields`), added defensive `fields?:` / `fields = []` fallbacks in [types.ts](../../cms/admin/src/features/content/types.ts), [PluginMetaboxPanel.tsx](../../cms/admin/src/features/editor/PluginMetaboxPanel.tsx) & [PanelRegionRenderer.tsx](../../cms/admin/src/features/editor/PanelRegionRenderer.tsx), and updated `record_hub_activity` in [state_and_counts.rs](../../cms/crates/opendash-engine/src/storage/hub/state_and_counts.rs) to emit `channel = "admin_ui"`, `category = "system"`, `outcome = "ok"` matching `activity_logs` SQLite `CHECK` constraints.
2. **Post-`origin/main` (`4a2f0a87`) Sync & Sibling Repo Checks:**
   - Post-merge re-verification on merged tree (`origin/main@4a2f0a87` + `f4711b16`): `npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build` (**PASS**, `454` modules in `7.65s`), `check-tier1-fast.py` (**PASS**, `14/14` in `14.02s`), `run-tests.py --check` (**PASS**), `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-core editor_projection` (**PASS**, `1/1` in `0.01s`), `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test ops hub` (**PASS**, `5/5` in `24.05s`).
   - Standalone `opendashcms-website` (`main@77f6e01`) + `opendash-templates` (`main@6e30f49`): `124/124` entries synced live from GitHub (`110` templates, `12` themes, `2` Schema-4 JS plugins, `0` errors), `test_website_runner.py` (`6/6`), `website_e2e.py` (`22` surfaces x 4 viewports + CPT edit/metabox checks), and live Playwright sweep across `40` desktop public + `7` mobile public + `66` Admin routes (including `#/cpt/theme_package/124/edit`) **PASS** (`0` issues).
