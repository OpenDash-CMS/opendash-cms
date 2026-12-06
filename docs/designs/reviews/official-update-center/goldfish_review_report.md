# Goldfish Review Report — `official-update-center.md`

- **Reviewed Document:** `docs/designs/official-update-center.md`
- **Baseline SHA:** `f93ce0e3`
- **Date:** 2026-12-06
- **Swarm Reviewers (Round 1 + Round 2 Targeted):**
  1. `egm-design` (Architecture, Security, Supply-Chain, Concurrency)
  2. `egm-codebase-details` (7-Crate Boundaries, Existing APIs, Reusability, Line Caps)
  3. `egm-implementation-readiness` (Exact Schemas, Error Codes, CLI/UI Actionability)
  4. `egm-structural` (EGM Structure, `SITEMAP.md`, Markdown Links, `check-plans.py`)

---

## Round 1 Findings & Resolutions

### Blockers (Resolved)

1. **Broken Markdown links to future S01 file (`egm-structural`):**
   - *Finding:* Clickable relative link to `../operations/updates-feed-publishing.md` failed `check-plans.py` because the file does not exist until S01 is implemented.
   - *Resolution:* Replaced with inline code `` `docs/operations/updates-feed-publishing.md` `` everywhere until S01 creates it.

2. **Self-deadlock on non-reentrant `package_fs::gate().write()` (`egm-design` #1):**
   - *Finding:* `package_installations::publish_checked` already acquires `crate::package_fs::gate().write().await` (`lifecycle.rs#L32`), so acquiring `gate().write()` in `updates::{apply, rollback}` before calling `publish_with_options` would deadlock.
   - *Resolution:* Factored internal `publish_checked_with_gate(..., _gate: &tokio::sync::RwLockWriteGuard<'_, ()>)` and `delete_with_preconditions_with_gate` helpers; `updates::apply` and `updates::rollback` acquire `package_fs::gate().write().await` **once** and pass the lock proof into the internal helper.

3. **Phase 1 → Phase 2 Code Editor TOCTOU, Pre-Commit Snapshot Overwrite & Split SQLite Commits (`egm-design` #2):**
   - *Finding:* Theme Code Editor mutates files & `installed_packages` without bumping `install_generation`, creating a TOCTOU window between Phase 1 and Phase 2; writing `runtime/update-rollbacks/<kind>/<id_key>/` before `publish` destroys prior rollback state on failure; committing `_updates_state.installed_official_digests` in a separate tx causes split-brain on crash.
   - *Resolution:* Re-verify `installed.content_digest`, `installed.updated_at`, and current on-disk digests *inside* the single `AdmittedMutation` + `package_fs::gate().write()` window; stage rollback snapshots into `.staging-<tx>` and atomically promote `<id_key>` only after DB commit; persist `_updates_state.installed_official_digests` inside the same `BEGIN IMMEDIATE` transaction as `package_installations::register_with_options`; add startup `.staging-*`/`.prev-*` cleanup in `cli_main.rs`.

4. **`allow_adopt_existing_folder` missing `"removed"` tombstones, custom folder slugs & `was_registered == false` rollback (`egm-design` #3, `egm-codebase-details` #4):**
   - *Finding:* `remove_in_tx` leaves `availability = 'removed'` rows with `install_generation >= 1`; folder packages can have custom directory names (`folder.slug != release.slug`); rolling back an adopted folder with `publish_with_options` fails to un-register it.
   - *Resolution:* Switch `package_fs::prepare` to `"update"` whenever `allow_adopt_existing_folder && (old.is_none() || old.availability == "removed") && root.join(&draft.folder_slug).exists()`; resolve `folder_slug` from `installed.folder_slug`, else matching `scan_folder_{themes,plugins}`, else `release.slug`; on rollback when `was_registered == false`, restore files via `package_fs` + `remove_in_tx` / clean inactive registrations.

5. **Schema `1..=3` Plugin `content_digest` mismatch & Rollback Directory Preflight API (`egm-design` #4, `egm-codebase-details` #2, `egm-implementation-readiness` #3, #5):**
   - *Finding:* Schema `1..=3` plugins re-serialize JSON and drop `README.md` in `plugin_files()`, diverging from raw ZIP hashes; rollback specified `parse_theme_zip` and 1-arg `PluginPackage::from_dir` on `files/` directory.
   - *Resolution:* Restrict official feed plugins in `build-updates-feed.py` to `manifest_schema == 4` (raw `accepted_files` parity) and pin the exact `compute_canonical_file_map_digest` formula; use `load_theme_files_from_dir` + `validate_theme_files_detailed` for Theme rollback preflight and `PluginPackage::from_dir_default_engine` (consistent OS junk filtering) for Plugin rollback preflight; include `previous_file_digests` inside `snapshot.json`.

6. **`maybe_spawn_projection_recompute` crate boundary & split `UpdatesService` state (`egm-codebase-details` #1, #3, `egm-implementation-readiness` #2):**
   - *Finding:* `maybe_spawn_projection_recompute` lives in `opendash-server` (unreachable from `opendash-engine`); constructing `UpdatesService` in `app_setup.rs` creates a separate instance from `cli_main.rs`'s background scheduler.
   - *Resolution:* Move `maybe_spawn_projection_recompute` into `opendash-engine::storage::plugin_projections` and place a single shared `pub updates_service: Arc<UpdatesService>` field on `AppState` (`opendash-engine/src/state.rs`), shared across `cli_main.rs` scheduler, `app_setup.rs`, and all routes.

7. **Underspecified HTTP JSON DTOs, Status Codes, `error_codes.json` & Candidate Pinning (`egm-implementation-readiness` #1, `egm-design` #8):**
   - *Finding:* Missing exact request/response DTO fields, error envelope mapping, Cold-cache / Safe-Mode behavior on `GET /api/admin/updates`, and `expected_version`/`expected_content_digest` candidate pinning on `POST /api/admin/updates/apply`.
   - *Resolution:* Defined complete JSON request/response DTOs, `If-Match` / candidate version+digest pinning (`409`/`412`), `core_json_error` structured conflict payloads (`modified_files`, `permission_changes`, `major_upgrade_required`), `MutationAdmissionError::into_response()` (`503` + `Retry-After: 3`), full `(Condition -> HTTP Status -> error_codes.json key -> EN/VI message)` matrix, and non-blocking degraded `200` on `GET /api/admin/updates` vs strict `503`/`502`/`504` on `?refresh=true`.

8. **Unsatisfied Ed25519 Key Initialization & Test Key Loopback Rules (`egm-implementation-readiness` #3, `egm-design` #6):**
   - *Finding:* Placeholder/zero key representation, rotation revocation, and `OPENDASH_UPDATES_TEST_PUBKEY_HEX` `key_id` matching were ambiguous.
   - *Resolution:* Modeled `OFFICIAL_UPDATE_PUBKEYS: &[(&str, Option<[u8; 32]>)]` + `REVOKED_UPDATE_KEY_IDS` rejecting all-zero keys; specified exact `OPENDASH_UPDATES_TEST_PUBKEY_HEX` fail-closed loopback semantics (`allow_loopback && is_loopback_host(base_url)` only, replacing trusted keys for that test host); enforced `sig.schema_version == 1`, `index.schema_version == 1`, `generated_at < expires_at <= 30d`, full DTO validation before advancing `last_verified_sequence`, and `304` expiration checks.

### Majors (Resolved)

1. **`check-standards.py` CSRF Audit, `GET ?refresh=true` / Scheduler `AdmittedMutation`, & `GET /updates/v1/*` 64 MiB Streaming (`egm-design` #5, #6, `egm-codebase-details` #5, #10):**
   - Added `'routes/updates/mod.rs'` (binding `crate::routes::updates::...` handlers) to `router_files` in `cms/scripts/check-standards.py#L807`; required two-stage `AdmittedMutation` on `GET ?refresh=true` & scheduler DB writes; specified bounded streaming (`tokio::fs::File` + `http_body::Body` + `tokio::io::AsyncReadExt`, matching `FileStreamBody` in `routes/operations/types.rs`, zero new crates) on `/updates/v1/*` instead of 64 MiB `tokio::fs::read`; added `.pool_max_idle_per_host(0)` and early stream abort to `transport.rs`.

2. **Plugin Worker Drain, `PluginDbManager::evict_plugin`, Plugin Block Cache & Safe DB-vs-Code Rollback Retention (`egm-design` #7, #8, `egm-codebase-details` #8, #9, `egm-implementation-readiness` #5, #8):**
   - Added `PluginManager::drain_and_evict_plugin(&id, 5s)` (`active_workers`, `active_action_leases`, `WarmWorkerPool::invalidate_plugin`, `PluginDbManager::evict_plugin`) before `VACUUM INTO` / swap (`db_path.is_file()` + `ensure_no_reparse_or_symlink` guard); added `BlockTemplateCache::global().clear()` + `ThemeCompositionCache::global().clear()` to Plugin reload; fixed `plugins.provenance_json` to record `draft.source_origin`; retained `plugin-pre-update.db` in `runtime/update-rollbacks/` while clearing `files/` & setting `rollback_available: false` on rollback + checking `plugin_db_schema_changed`; enforced parity guards (`is_calendar`, `recovery_safe_mode`, `!dev_overlay_active`, `!STARTER_THEME_ID`) across both `apply` and `rollback`.

3. **CLI & `build-updates-feed.py` Specifications (`egm-implementation-readiness` #4):**
   - Pinned exact flags, exit codes, PKCS#8 DER + 64-hex pubkey output filenames, and JSON schemas for `opendash updates keygen|sign-index` and `build-updates-feed.py`.

4. **Admin UI RBAC, LOC Caps, `App.tsx` Wiring, `test-admin-navigation.mjs`, `activity_logs` 17 Fields & `run-tests.py` (`egm-implementation-readiness` #6–#8, `egm-codebase-details` #6–#7, #10):**
   - Guarded `DashboardUpdateBanner` strictly on `isAdmin` (`App.tsx` -> `DashboardPage.tsx`) so Editors never hit `403` on `/api/admin/updates/summary`; wired `onPackageUpdated` callback from `AdminToolsOutlet` (`App.tsx` `<= 879` LOC) and placed theme notice pill inside `ThemeRevisionActions.tsx` (`ThemesPanel.tsx` unchanged/under `590` LOC); updated `AdminShellMenu.tsx#getAdminSubLabel`, `test-admin-navigation.mjs`, `DashboardActivityCard.tsx#describeActivityAction`, exact 17-field `NewActivityLog` mappings, and `cms/scripts/run-tests.py` prefix/filter rules.

### Minors (Resolved)

- Added `## Alternatives Considered` and `## Non-Functional Requirements` sections (`egm-structural` #2).
- Unified `UpdatesNoticeBanners.tsx` naming (`egm-structural` #3, `egm-implementation-readiness` #6, `egm-codebase-details` #11).
- Clarified Admin CSP (`connect-src 'self'{origin_token}`), `check_admin_style_a.py` exact enforced regexes, `SemverVersion` prerelease precedence (wrapping rather than calling `cms_satisfies_min_version` raw), canonical `PluginPermissions` comparison + `public_assets` confirmation diff, consistent OS artifact filtering on plugin disk hashing, exact Channel CLI upgrade commands (`get-opendash.sh` / `install.ps1`), and `cms/l10n/error_codes.json` + `.pot`/`.po` inventory requirements.

---

## Round 2 Targeted Re-Verification & Final Resolution

Targeted Round 2 reviews (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`) returned:
- `egm-implementation-readiness`: **0 Blockers · 0 Majors** (`2` Nits: `storage/plugin_projections/mod.rs` path & `crate::routes::updates::...` handler path in `routes/updates/mod.rs`).
- `egm-design`: **0 Blockers · 2 Majors · 1 Minor** (per-plugin `drain_and_evict_plugin` lock ordering before `package_fs::gate().write()`, `was_registered == false` active/enabled rollback guard, `safe_mode` vs `OPENDASH_UPDATES_DISABLED` clarity).
- `egm-codebase-details`: **1 Blocker · 4 Majors · 2 Minors** (`ReaderStream` / `tokio-util` absent from `Cargo.lock` -> replaced with `http_body::Body` + `tokio::io::AsyncReadExt` `FileStreamBody` pattern from `routes/operations/types.rs#L158-L207`; `invalidate_plugin_worker` singular + `RuntimeOwner::plugin`; `storage/plugin_projections/mod.rs`; `routes/updates/mod.rs` guarded in `check-standards.py`; `ApiClientError.details` in `cms/admin/src/api/client.ts`; `test-admin-navigation.mjs` full line pointers).

All remaining Round 2 findings were applied directly to `docs/designs/official-update-center.md`, leaving **0 remaining Blocker/Major discrepancies** against `f93ce0e3` and passing `python cms/scripts/check-plans.py` cleanly.
