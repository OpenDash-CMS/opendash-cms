# ADR-0021 — Open Plugin Platform, Isolated Plugin SQLite (`od.db`) & Warm Worker Pool

**Owner:** Owner / Orion · **Date:** 2026-12-05 · **Status:** ACCEPTED (Autonomous Package 2 of 3 per Owner Directive 2026-12-05; [Spec](../designs/open-plugin-engine-sql-http-mail-crypto.md)).

## Context

Following Package 1 (`#690`, opening the Theme Engine, Page Builder, Global Queries, Tailwind v4 Runtime, CSP policy, and RichText HTML freedom), real-world commerce and SaaS plugins (WooCommerce-scale storefronts, carts, webhooks, invoices, transactional email workflows) remain blocked by Package 2 constraints in the plugin runtime:

1. Ephemeral per-call `--plugin-worker` spawning and recompilation overhead under Web/API load.
2. `ERR_MIXED_WRITE_SCOPE` forbidding combining KV writes, multi-entry content saves, and lifecycle commands in one invocation.
3. No relational SQLite storage (`plugin_kv` is key-value only; plugins cannot maintain indexed tables for products, carts, orders, or transactions).
4. Restrictive HTTP routes (`/api/public/p/{pkg}/*` prefix-only, `GET`/`POST`-only, no `Set-Cookie`, no `302` redirects, no custom headers, no binary file responses, no form-urlencoded input).
5. Missing native `od.crypto` primitives (HMAC-SHA256, timing-safe comparison, CSPRNG, base64) and missing `od.mail.send` host access.
6. No built-in Admin Code Editor, REST v1 (`/api/v1/plugins/*`), or MCP authoring tools for folder plugins (unlike Themes in `#674` and `#682`).

At the same time, OpenDash must preserve hard operational invariants: zero external runtime dependencies, `<= 1024` compiled schema budget on core `opendash.sqlite` (`0` CMS SQL migrations added), 100% SQL in `storage/`, and durable backup/restore.

## Decision

Adopt a six-part extension to the OpenDash Plugin Platform (`manifest_schema` `4`, backwards-compatible with `1`–`4`):

1. **Warm Persistent Worker Pool (`--plugin-worker --persistent`, `\x00ODIPC3\x00`):** Keep process-isolated workers (`PLUGIN_WORKER_MEMORY_LIMIT_BYTES = 256 MiB`, updated proof `opendash-plugin-jetsam-256mib-v1`) while pooling warm persistent child processes (per-`plugin_id` worker affinity for active plugins, byte-bounded LRU module cache `16 MiB` / max `16` compiled `wasmi::Module`s + JS sources, plus semaphore alignment so slow `RoutePost` work never starves `FilterRender`/`RouteGet`), creating a fresh `boa_engine::Context` / `wasmi::Store` per invocation so globals never leak. Recycle after `256` calls, `300s` idle, any error/timeout, or plugin reload. Support `OPENDASH_PLUGIN_WORKER_PERSISTENT=1` alongside `--persistent` for test harness parity and keep `\x00ODIPC2\x00` one-shot framing compatible.
2. **Physically Isolated Per-Plugin SQLite Databases (`database/plugins/<plugin_id>.db`):** Keep core `opendash.sqlite` schema completely untouched (`0` CMS migrations). Grant authorized plugins (`"db_read"`, `"db_write"`, `"db_migrate"`, `"db"`) relational SQLite APIs (`od.db.query`, `queryOne`, `exec`, `batch`) executing in the host `storage::plugin_db` layer against an isolated per-plugin SQLite file (`WAL`, `busy_timeout = 5000`, `foreign_keys = ON`, `trusted_schema = OFF`, hard `PRAGMA max_page_count = 65536` `256 MiB` limit, bounded LRU pool max `16` DBs). Execute `od.db.query` / `FilterRender` / `RouteGet` strictly over `query_only = ON` connections, reject mutating statements/cross-DB `ATTACH`/`DETACH`/`PRAGMA`/multi-statement injection via a full SQL tokenizer/allowlist in `sql_guard.rs` + query timeouts, snapshot every `database/plugins/*.db` cleanly via dedicated `vacuum_into_plugin_db_snapshot` (without `_sqlx_migrations`) under `BackupFileKind::PluginDb`, validate `trusted_schema = OFF` + `PRAGMA integrity_check` on restore, preserve data on disable/upgrade, and gate physical `.db` deletion on explicit uninstall `purge_data` after closing open pools.
3. **Multi-Write Lifting (`ERR_MIXED_WRITE_SCOPE` Removed):** Lift the artificial mixed-write prohibition so plugins can combine `od.kv.set`/`delete`, `od.db.*`, up to `16` `content.save` commands, and logs in one invocation, while preserving Admin-only `content_restore`/`content_purge` confirmation gates and Writer Lease serialization.
4. **Full HTTP Semantics & Clean Root Routes:** Support `GET | POST | PUT | PATCH | DELETE` routes, optional `"mount": "root"` URLs (resolved cleanly in fallback after core system routes and CMS permalinks/redirects so slugs like `/cart`, `/checkout`, `/shop/:slug` work cleanly), request `headers`/`cookies`/`raw_body`/form-urlencoded decoding, and response `redirect`, custom `headers`, `cookies` (`Set-Cookie`, blocking core session cookie names), and binary `body_base64` payloads (up to `4 MiB`).
5. **Zero-Dep Native `od.crypto` & `od.mail.send`:** Expose host-backed `od.crypto` (`sha2`, `subtle`, `OsRng`) and `od.mail.send` (reusing existing `SmtpService` across SMTP/Resend/Brevo/Mailgun/SendGrid/Postmark + optional HTML body, capped per invocation and blocked in Safe Mode).
6. **Folder Plugin Authoring Parity:** Mirror Theme Code Editor ergonomics for folder plugins across Admin UI, Admin API (`/api/admin/plugins/*`), REST v1 (`/api/v1/plugins/*`), and MCP (`ApiScope::PluginCodeWrite`), updating `file_digests_json` atomically and evicting warm worker pools on save/reload.

## Consequences

- **Positive:** Plugins can build full WooCommerce-class backends (products/orders/sessions in relational SQLite, `/cart` & `/checkout` routes with cookies & `302` redirects, webhook HMAC verification, PDF/CSV invoice downloads, transactional HTML order emails) with fast warm execution, zero extra binaries, zero core CMS DB bloat, and full Backup/Restore support.
- **Trade-offs:** Long-lived warm worker processes require explicit pool eviction on plugin reload/restore/error and strict fresh `Context`/`Store` creation per call to prevent state leakage; per-plugin `.db` files scale independently of the `1024`-object core schema budget while requiring dedicated `BackupFileKind::PluginDb` handling in backup/restore.
- **Compatibility:** Existing Wasm/JS plugins (`manifest_schema` `1`–`4`), one-shot `\x00ODIPC2\x00` worker protocol, `plugin_kv`, and pre-Package-2 backup archives remain 100% compatible.
