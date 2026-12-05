# Goldfish Design & Codebase Audit Report — Package 4 (`open-extensibility-hooks-media-jobs`)

- **Spec Reviewed:** [`open-extensibility-hooks-media-jobs.md`](../../open-extensibility-hooks-media-jobs.md) ([`ADR-0023`](../../../decisions/ADR-0023-open-extensibility-hooks-media-and-jobs.md))
- **Review Date:** 2026-12-05 · **Baseline:** `origin/main@22d93c80e`
- **Reviewers:** `egm-design` (Package 4 Architecture & Security Critic) · `egm-codebase-details` (Package 4 Codebase Details Auditor)
- **Disposition:** **Round 1 Resolved (`0` remaining Blocker / Major)** — awaiting Owner Step 4 approval (`Status: Draft`).

---

## Summary of Findings & Resolutions

### Blockers Resolved (`8 / 8`)

1. **Nested Custom Hook Semaphore Deadlock & `HookDispatcher` / `dispatch_depth` Wiring (`S01`)**
   - *Finding:* `PluginRuntime` acquires non-blocking `try_acquire_owned()` on `admin_semaphore` (`4` permits) or `background_public_semaphore` (`2` permits) while blocking inside `WarmWorkerPool::run_blocking`. A `depth = 4` custom hook chain holding 5 permits simultaneously guarantees `ConcurrencyLimit` failure/deadlock; `PluginManager` also lacked `HookDispatcher` (`Arc` cycle risk) and `dispatch_depth`/`deadline` propagation.
   - *Resolution:* `S01` now specifies dedicated `nested_custom_hook_semaphore` (`8` permits) specifically when `dispatch_depth > 0` (leaving caller permits separate), propagates caller remaining `deadline` (`timeout_override`) and server-owned `dispatch_depth + 1` in `WorkerExecParams` and `HostContext`, and wires `Weak<HookDispatcher>` into `PluginManager` to prevent reference cycles.

2. **Capability & Principal Escalation via `CustomHookEmit`, Empty `route.capabilities`, and `Public` Jobs (`S01`, `S02`, `S04`)**
   - *Finding:* When `route_decl.capabilities.is_empty()`, `lifecycle.rs#L242-246` converts `action_capabilities` to `None`, bypassing capability enforcement; permitting `od.emit` in `ContentBeforeSave` or `RouteGet` -> nested `Standard` risked side effects during pre-save/read-only runs; `Public` `RoutePost` enqueueing a job that always runs as `System` (`Standard`) could escalate writes.
   - *Resolution:* Restricted `"media_write"`, `"custom_hooks"`, and `"jobs"` on routes to **explicit** `action_capabilities.as_deref().is_some_and(...)` (never treating empty `[]` as `None`); removed `ContentBeforeSave` from `CustomHookEmit` allowed modes; locked nested custom hooks/filters emitted from `RouteGet` to read-only constraints + caller principal propagation + server-injected `emitter_plugin_id`; recorded `enqueued_by_principal` on `plugin_jobs` and blocked `content_save`/`media_delete`/`taxonomy_write` inside jobs enqueued by `Public` unless explicitly authorized (forbidden on `Public`-originated jobs).

3. **Axum `DefaultBodyLimit` (`1 MiB` / `64 KiB`) Blocking Multipart & Pre-Auth RAM DoS (`S02`)**
   - *Finding:* `/api/p/*` and `/api/public/p/*` enforce `1 MiB` (`app.rs#L155-180`), and fallback root routes sit under `DefaultBodyLimit::max(MAX_ZIP_BYTES)` (`64 KiB`, `app.rs#L854`), rejecting `> 64 KiB` / `> 1 MiB` before extension routing, while `Bytes` extractor ran before auth/rate-limit/Origin; `check-standards.py#L414-422` strictly enforces `execute_public_post` signature.
   - *Resolution:* Added `app.rs`, `routes/public.rs`, and `check-standards.py` to `S02` File Ownership. Switched `/api/p/*`, `/api/public/p/*`, and `public_fallback_with_admin_bar` to streaming `axum::body::Body` (with safe outer limit `DefaultBodyLimit::max(MAX_MULTIPART_BODY_BYTES)` / `disable()`), performing route lookup, session/CSRF or rate-limiter + Origin admission, and `accepts_multipart` checks **before** buffering bytes (`64 KiB` non-extension fallback, `1 MiB` JSON/form, `16 MiB` ONLY on `accepts_multipart && multipart/form-data`). Updated `check-standards.py` helper matcher accordingly.

4. **Multipart `req.form` Exceeding `8 MiB` IPC Frame + `TempUploadStore` / `MediaStore` / `media_is_referenced` / `MutationLease` (`S02`)**
   - *Finding:* Allowing `64 × 256 KiB` text + `8 × 512 KiB` inline base64 exceeded `MAX_IPC_FRAME_BYTES = 8 MiB`; `tombstone_media_in_tx` requires committing and calling `execute_delete_job(&db, &media_store, job, &lease)`; `allocate_or_save_with_variants` does not write `title`/`alt_text` and deduplicates by SHA-256; `RoutePost` already holds `MutationLease`; `/media/{id}/file` enforces `media_is_referenced(db, id)`.
   - *Resolution:* Capped total `req.form` serialized bytes to `<= 2 MiB` and inline `data_base64` threshold to `<= 128 KiB`, with `upload_token` scoped per invocation in `Mutex<HashMap<...>>` (zero new crates; `DashMap` removed). Reused caller's `&MutationLease` when already leased, passed `Arc<MediaStore>` + called `execute_delete_job` after `tombstone_media_in_tx`, fixed `MediaGet` `"alt": details.asset.alt_text`, normalized `multipart` image MIME parameters + guarded SHA-256 dedup from overwriting existing metadata on `Public` uploads, and aligned CUJ 2 with `media_is_referenced` (attaching uploaded `media_id` to CPT/entry when serving at `/media/{id}/file`, or reading `/api/admin/media/{id}/file` in Admin moderation).

5. **`storage::taxonomy` Requires `&SessionContext` & Blocks `Role::Editor` (`S03`)**
   - *Finding:* `create_term_full`, `patch_term_full`, `delete_term` all call `begin_admin_write(db, actor, ...)` requiring `&SessionContext` (unavailable in worker IPC / `System` principal) and block `Editor` on core updates/deletes.
   - *Resolution:* Added `storage/taxonomy/` to `S03` File Ownership, specified principal-neutral internal helpers taking `TaxonomyWriteActor { System, User { id, role } }` + `MutationLease` (checking `is_actor_role_active` for `Admin`/`Editor` while preserving `Editor` core edit/delete rules matching CMS RBAC policy), auto-deriving `slug` cleanly when omitted, and passing optional `schema_token` / `values` cleanly.

6. **`od.content.list` `values_json`, `FieldType`, `field_filters` & `term_slug` Security Leaks (`S03`)**
   - *Finding:* Spec cited non-existent `e.field_values_json` (actual: `e.values_json`), `"radio"` (actual: `"radio_buttons"`), treated array-backed `"checkbox"` as scalar, checked only `plugin_can_read_field_for_owner` (leaking `Private` fields on public routes), and resolved `term_slug` without `taxonomy_definitions.public`/locale scoping.
   - *Resolution:* Fixed column to `e.values_json` and type to `"radio_buttons"`, enforced **both** `plugin_can_read_field_for_owner` AND `(!is_public_scope || PublicExposure::Public)` on `field_filters`, restricted filters to scalar field types (`Text`, `Textarea`, `Select`, `RadioButtons`, `Number`, `Range`, `Boolean`, `Email`, `Url`, `Date`, `Datetime`, `Time`, `Color`), rejected `Null`/`Array`/`Object`, handled SQLite bool `1`/`0`, required `taxonomy_definitions.public = 1` (unless `Admin`/`System`) + active provider + `resolved_locale` when resolving `term_slug`, aligned `PublishedListSort` + `COUNT(*)`/`rows` via unified `QueryBuilder` with `ESCAPE '\'` `LIKE` escaping, and added `fences_and_terms.rs`/`entries/types.rs`/`hook_subscriptions.rs` to File Ownership.

7. **Migration `0077_plugin_jobs.sql` Object Count (`+4` -> `409 / 1,024`, Not `+3` / `408`) (`S04`)**
   - *Finding:* `id TEXT PRIMARY KEY` without `WITHOUT ROWID` creates implicit `sqlite_autoindex_plugin_jobs_1`, yielding **4** objects (`table` + `autoindex` + `2` explicit indexes -> `409 / 1,024`).
   - *Resolution:* Updated schema budget count across Spec, `ADR-0023`, and `SITEMAP.md` accurately to **`+4` objects (`409 / 1,024`)** and included `budget_tests.rs` `77` list + `plugin_jobs` restore purge verification.

8. **Strict `600`-LOC & `loc-baseline.json` Ratchet Compliance (`S01`–`S04`)**
   - *Finding:* Target files (`main.rs` 599/600, `actions.rs` 942/946, `registration.rs` 760/767, `dispatch_core.rs` 849/857, `host_read.rs` 589/600, `restore.rs` 588/600, `permissions.rs` 584/600, `app.rs` 870/883, `worker.rs` 587/600) had minimal/negative headroom under `check-standards.py`.
   - *Resolution:* Split new logic into dedicated feature submodules (`hooks/types/dispatch_custom.rs`, `subscriptions/custom_hooks.rs`, `store_limits/host_read_ext.rs`, `plugin/permissions_validate.rs`, `host_ops/types_ext.rs`, `routes/plugin/jobs.rs`, `routes/extensions/multipart.rs`, `media/ingest.rs`, `plugin/jobs.rs`, `storage/plugin/jobs.rs`) and included missed callers (`theme/{manifest,enqueue}.rs`, `plugin/{package,package_tests,worker,worker_pool}.rs`, `actions.rs`, `main.rs`, `state.rs`) in File Ownership.

---

### Majors & Minors Resolved (`9 / 9`)

- **Job Worker Safety (`S04`):** Acquired fresh per-job `MutationLease` only after checking `!recovery.is_safe_mode() && !*maint_rx.borrow() && !*shutdown_rx.borrow()` and *before* consuming `attempts`; added loop drain while due jobs exist, startup interrupted-job recovery helper called from `main.rs`, Admin `retry` resetting `attempts = 0` + checking Safe Mode, and explicit staging note (`od.jobs.enqueue` commits immediately like `od.db` / wake-after-dispatch).
- **Wildcard HTTP SSRF Hardening (`S04`):** Restricted `"*"` / `"https://*"` wildcards to standard web ports `80`/`443` (or explicit non-wildcard port grants), canonicalized leading double-slashes in `is_forbidden_internal_path` + added `/api/v1`, `/mcp`, `/oauth`, `/auth`, `/api/customer`, `/api/public`, delegated `is_http_allowed` to `is_http_allowed_with_method`, blocked IPv4-compatible `::/96`, 6to4 `2002::/16`, and Teredo `2001::/32` in `is_forbidden_ip`, and fixed stale `"1 MB"` strings in `egress.rs` -> `"4 MiB"`.
- **Manifest Version Gates (`S01`–`S04`):** Gated new P4 manifest permissions (`custom_hooks_emit`, `HookSubscriptionDecl::Detailed`, `accepts_multipart`, `media_write`, `taxonomy_write`, `jobs_enqueue`, HTTP `"*"`/`"https://*"`) behind `manifest_schema >= 4` (with clean optional `min_host_version` compatibility) while keeping existing `manifest_schema` `1`–`3` plugins working unchanged.
- **JS Bootstrap Filter Chaining & Job Dispatch (`S01`, `S04`):** Separated core `(env)` filter invocation from custom `(value, context)` chaining in `bootstrap_js.rs` (`out` passed forward, `undefined` preserves current `value`), and added explicit `if (kind === "job")` handler dispatch routing to `od.onJob`.
- **Symbol, SDK, Plugin Uninstall & Docs Accuracy:** Corrected `MAX_PLUGIN_JSON_BYTES`, `MediaAsset`/`update_metadata`, `MutationLease`, `routes/mod.rs`, `main.rs`, `delete_plugin_owned_rows_in_tx` (`DELETE FROM plugin_jobs`), `pluginPermissions.ts` label formatting, `opendash-plugin-sdk/src/{host.rs, types.rs, mock.rs}`, and `PLUGIN_ABI.md` (`EnvelopeKind::Cron` note).
