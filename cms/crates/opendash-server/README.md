# OpenDash Server (`opendash-server`)

## Overview

Single-binary Axum HTTP frontend (`[lib]` `opendash_server` in [`src/lib.rs`](src/lib.rs) + thin `[[bin]] name = "opendash"` in [`Cargo.toml`](Cargo.toml) calling `cli_main::run_main`) depending on [`opendash-core`](../opendash-core/README.md), [`opendash-embedded-assets`](../opendash-embedded-assets/README.md), [`opendash-template-sec`](../opendash-template-sec/README.md), and [`opendash-engine`](../opendash-engine/README.md). Owns HTTP routing ([`src/routes/README.md`](src/routes/README.md)), Host/Origin & i18n error/metadata HTTP middlewares ([`src/app.rs`](src/app.rs), [`src/app_origin.rs`](src/app_origin.rs), [`src/error_middleware.rs`](src/error_middleware.rs), [`src/metadata_response.rs`](src/metadata_response.rs)), CLI commands (`src/cli*`), MCP stdio (`src/mcp/`), raw `src/builtin_blocks/` & `src/builtin_themes/`, and domain-grouped integration `tests/` — with zero direct production SQL (100% SQLite queries live in [`opendash-engine/src/storage/`](../opendash-engine/src/storage/README.md)).

See [Core Foundation](../../../docs/contracts/CORE_FOUNDATION.md), [CMS Architecture](../../../docs/architecture/CMS_ARCHITECTURE.md), and [M8 Writer Inventory](../../../docs/contracts/M8_WRITER_INVENTORY.md).

## Interface

- **CLI & Process Entrypoints** ([`src/main.rs`](src/main.rs), [`src/cli_main.rs`](src/cli_main.rs), [`src/cli.rs`](src/cli.rs), [`src/cli_setup/mod.rs`](src/cli_setup/mod.rs)):
  - Thin `main.rs` delegates immediately to `opendash_server::cli_main::run_main()`: HTTP server (`async_main`, with optional local Dev Live-Edit flags `--dev`, `--dev-theme <dir>`, `--dev-plugin <dir>`, `--allow-dev-remote`), `--check-theme <path>`, `--check-plugin <path>`, `--check-config`, `--operations-worker` (`opendash_engine::backup_worker::run_operations_worker_from_stdio`), and `--plugin-worker` (`opendash_engine::plugin::worker::run_worker_from_stdio`).
- **Router, Setup & HTTP Middleware** ([`src/app.rs`](src/app.rs), [`src/app_setup.rs`](src/app_setup.rs), [`src/error_middleware.rs`](src/error_middleware.rs), [`src/metadata_response.rs`](src/metadata_response.rs)):
  - `[app.rs:build_router]`, `[app.rs:build_router_with_themes_root]`, and `[app.rs:build_router_with_telemetry]` (Host/Origin validation via `HostOriginRejected`, i18n error localization via `PrelocalizedErrorResponse`/`localize_error_response`, metadata projection headers, safe-mode `X-Robots-Tag`, fallback routing, redirect telemetry extension).
- **Subsystems (Server vs Engine)**:
  - [`src/routes/README.md`](src/routes/README.md): Axum handler modules (`auth`, `builder`, `contact`, `content`, `entries`, `extensions`, `fields`, `operations`, `plugin`, `public`, `public_content`, `redirects`, `seo`, `settings`, `themes`, etc.).
  - [`../opendash-engine/README.md`](../opendash-engine/README.md): Domain runtime engine, [`storage`](../opendash-engine/src/storage/README.md), [`plugin`](../opendash-engine/src/plugin/README.md), media/SMTP/backup/restore, and `AppState` (`../opendash-engine/src/state.rs`).

## Invariants

- **Single-Instance & Maintenance Admission**: `SiteCoordinator::acquire` enforces an exclusive per-site lockfile, and `AdmittedMutation` gates concurrent writers during maintenance/backup/restore windows (`[cli_main.rs:async_main]`, `[operations.rs:SiteCoordinator]`).
- **Host/Origin & CSRF Protection**: `build_router_with_themes_root` validates a single `Host` header against the bound address or `trusted_host`, and rejects cross-origin mutating requests (except `/api/public/contact/*`) before handler dispatch (`[app.rs:build_router_with_themes_root]`).
- **Startup Crash Recovery**: Before accepting HTTP traffic, `async_main` recovers orphaned theme imports, inflight SMTP notifications, interrupted operation jobs, pending media delete jobs, and stale plugin staging directories (`[cli_main.rs:async_main]`).
- **Template & Subprocess Sandboxing**: All theme/block rendering runs in MiniJinja Template Engine (`opendash-template-sec`: Trusted default with `AutoEscape::Html` & fuel/memory caps, plus strict Untrusted opt-out policy); Wasm plugins and backup/restore archives execute in dedicated `--plugin-worker` / `--operations-worker` child processes (`[cli_main.rs:run_main]`).
- **Graceful Drain on Shutdown**: On `SIGINT`/`SIGTERM`, `async_main` waits up to `10s` for HTTP drain, `30s` for `BackupRuntimeRegistry::cancel_and_drain_all`, and `15s` for `SiteCoordinator::drain_for_shutdown` before closing SQLite (`[cli_main.rs:async_main]`).

## Side Effects

- Binds a TCP listener on `listen_ip:port`, acquires the site lockfile, opens SQLite WAL, and runs startup recovery tasks (`[cli_main.rs:async_main]`).
- Reads and writes runtime files under `SitePaths` (`database/`, `themes/`, `plugins/`, `uploads/`, `secrets/`).
- Spawns `--plugin-worker` and `--operations-worker` subprocesses, background async hook workers, media cleanup/delete jobs, and outbound email deliveries via `opendash-engine`.

## Verification

Run the standards, formatting, build, and test suites from the repository root:

```powershell
python cms/scripts/check-standards.py
cargo fmt --manifest-path cms/Cargo.toml --all --check
cargo check --manifest-path cms/Cargo.toml --workspace --all-targets --locked
python cms/scripts/run-tests.py --changed
```
