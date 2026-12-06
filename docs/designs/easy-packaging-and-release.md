# Easy Packaging, Multi-Channel Distribution & Self-Hosting Release UX

- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval ("chốt", 2026-12-06)
- **Goldfish Review:** 4-agent swarm (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`) · 2 rounds · 0 Blocker/Major remaining · 2026-12-06 · baseline `c8083be7` ([report](reviews/easy-packaging-and-release/goldfish_review_report.md))
- **Author:** Nova / Elephant
- **Created:** 2026-12-06
- **Baseline SHA:** `c8083be7`
- **Related Contracts & ADRs:** [M8_OPERATIONS_RELEASE.md](../contracts/M8_OPERATIONS_RELEASE.md), [ADR-0015](../decisions/ADR-0015-m8-operations-release.md), [CORE_FOUNDATION.md](../contracts/CORE_FOUNDATION.md), [PRODUCT_REQUIREMENTS.md](../product/PRODUCT_REQUIREMENTS.md), [phase4-dev-cli-and-sdk-distribution.md](phase4-dev-cli-and-sdk-distribution.md)
- **Migrations:** `0` (`sqlite_schema` object budget unchanged)
- **New Dependencies:** `0` (zero new Rust crates, zero new npm packages; uses existing Rust stdlib/workspace deps, Python 3.11+ stdlib, POSIX `sh`/`bash`, and Windows PowerShell 5.1+/7+)

---

## Overview

OpenDash CMS already compiles into a single self-contained executable (`opendash` / `opendash.exe`) with embedded React Admin assets, SQLite WAL migrations, and a 5-target GitHub Actions release pipeline ([release.yml](../../.github/workflows/release.yml) + [package-release.py](../../cms/scripts/package-release.py), tagged at `v0.1.1`). However, installing, configuring, containerizing, and upgrading OpenDash as an end user or VPS operator still requires multiple manual steps and trips on strict loopback-only bindings, unclear startup output, and missing container/installer tooling.

This specification upgrades OpenDash packaging, runtime binding safety, CLI onboarding, and multi-channel distribution across the **three channels** approved by the Owner on 2026-12-06:

1. **Channel 1 — Linux VPS 1-Command Production Installer & Multi-Site Lifecycle:**
   - Online POSIX installer `install.sh` (authored at `cms/deploy/get-opendash.sh`) that auto-detects OS/CPU (`x86_64`/`aarch64`), downloads the matching archive and `SHA256SUMS.txt` from GitHub Releases, verifies checksums fail-closed, and dispatches either non-root CLI installation (`~/.local/bin/opendash`) or root VPS installation via [install-linux.sh](../../cms/deploy/install-linux.sh).
   - Enhanced [install-linux.sh](../../cms/deploy/install-linux.sh) supporting default single-site (`opendash.service`) and multi-site (`--site <slug>` via `opendash@.service`), automatic **Caddy v2 auto-HTTPS** (with `--proxy caddy` when `--domain` is set) or **Nginx** (`--proxy nginx`) or `--proxy none`, `OPENDASH_PUBLIC_ORIGIN` / `--domain` wiring, `--external-db-dir` systemd `ReadWritePaths` drop-in, `--enable-service`, post-start `opendash healthcheck`, `--upgrade` (with `--confirm-backup` acknowledgment and copy-first SQLite migration preflight before switching `current`), and `--rollback <version>` (with fail-closed `_sqlx_migrations` compatibility validation).
2. **Channel 2 — Docker Distroless Image, Compose Stacks & GHCR Multi-Arch Publishing:**
   - Multi-arch (`linux/amd64`, `linux/arm64`) OCI image `ghcr.io/<owner>/opendash-cms` built from the verified static musl binaries produced by `build-linux` on `gcr.io/distroless/static-debian12:nonroot` (`USER 65532:65532`), with built-in `HEALTHCHECK` calling `opendash healthcheck` (no shell or `curl` needed).
   - Ready-to-run `compose.yml` (OpenDash behind Caddy v2 auto-HTTPS on a private Docker network) and `compose.local.yml` (1-container `http://localhost:18766` evaluation stack).
   - Backed by a **guarded M8 D07 Container Proxy Bind Amendment**: an opt-in, host-only `OPENDASH_BIND_ADDR=0.0.0.0` (or `::`) mode that leaves `PortableRuntimeConfigV1` (`config/site.json`) strictly loopback-only, enforces mandatory `OPENDASH_PUBLIC_ORIGIN` (`https://...` or loopback `http://localhost|127.0.0.1|[::1]`), and restricts internal `127.0.0.1:<port>` loopback healthchecks strictly to loopback `GET /api/health`.
3. **Channel 3 — Desktop (macOS / Windows) Onboarding, Ops CLI & User-Facing Release Packaging:**
   - Windows PowerShell installer `install.ps1` (`cms/deploy/install.ps1`) supporting PowerShell 5.1+ with TLS 1.2, `-UseBasicParsing`, fail-closed `Get-FileHash -Algorithm SHA256`, extraction into `%LOCALAPPDATA%\OpenDash\bin`, and optional User `PATH` updates.
   - New ergonomic CLI commands and flags: `opendash init [dir]`, `opendash doctor [--site <dir>] [--json]`, `opendash healthcheck`, `opendash check <migration|db-compat>`, global `--site <dir>`, and `opendash serve [--site <dir>] [--port <u16>] [--open]` with a user-friendly `/admin/` startup banner (including first-run setup guidance when `is_setup_required` is true) plus safe `SitePaths` detection so a PATH-installed binary never creates `database/` inside `/usr/local/bin` or `~/.local/bin`.
   - Bundle user-facing `QUICKSTART.md` (`cms/deploy/QUICKSTART.md`) inside release archives instead of the contributor [README.md](../../README.md), publish machine-readable `release-index.json` alongside `SHA256SUMS.txt`, and ship `cms/scripts/bump-version.py` for clean release preparation.

---

## The Problem

1. **No verified 1-command installer:** Users must manually visit GitHub Releases, locate the right archive among 5 target triples, download and check `SHA256SUMS.txt` manually, extract the archive, and pass `--bundle-dir` and `--version` to [install-linux.sh](../../cms/deploy/install-linux.sh).
2. **[install-linux.sh](../../cms/deploy/install-linux.sh) stops mid-way:** It creates `/etc/opendash/opendash.env` and `/var/lib/opendash` and flips `/usr/local/lib/opendash/current`, but does not install or enable [opendash.service](../../cms/deploy/opendash.service), does not configure `OPENDASH_PUBLIC_ORIGIN` (leading first-time deployers straight into `400 Bad Request` / `403 Origin không hợp lệ.` from [app_origin.rs](../../cms/crates/opendash-server/src/app_origin.rs)), does not source `.env` during `--check-config`, breaks `--external-db-dir` under `ProtectSystem=strict`, lacks Caddy auto-HTTPS, cannot manage multiple sites per VPS, and does not perform copy-first upgrade validation or service restarts.
3. **M8 D07 `listen_ip` blocks container bridge networking:** [backup.rs](../../cms/crates/opendash-core/src/backup.rs#L63-L65) validates `listen_ip` as strictly `127.0.0.1` or `::1`, and [main.rs](../../cms/crates/opendash-server/src/main.rs#L468) parses only `portable.listen_ip`. Inside a standard Docker bridge container (`docker compose`), a reverse proxy container (Caddy/Nginx/Traefik) cannot reach `127.0.0.1:18766` inside the OpenDash container. Furthermore, [main.rs](../../cms/crates/opendash-server/src/main.rs#L506-L511) passes `address.to_string()` directly as `expected_host` to `build_router_with_telemetry`; binding `0.0.0.0` would both break internal loopback healthchecks unless normalized AND allow `Host: 127.0.0.1` spoofing across non-loopback peers unless scoped specifically to loopback `GET /api/health`.
4. **Desktop / PATH CLI ergonomics fail silently or confuse new users:**
   - [paths.rs](../../cms/crates/opendash-server/src/paths.rs#L378-L390) falls back to `executable_dir` when `OPENDASH_SITE_ROOT` is unset and the binary is not inside `cms/target/`. If a user installs `opendash` into `/usr/local/bin`, `~/.local/bin`, or `%LOCALAPPDATA%\OpenDash\bin`, running `opendash` from `~/my-site` attempts to write `database/` and `runtime/site.lock` into the shared binary directory instead of `~/my-site`.
   - [main.rs](../../cms/crates/opendash-server/src/main.rs#L513) prints `OpenDash: http://{address}/builder` instead of `/admin/`, does not indicate the active `site_root`, `trusted_public_origin`, or first-run setup URL, and offers no `--site`, `--port`, `--open`, `init`, `doctor`, or `healthcheck` helpers. Meanwhile, global `--site` cannot be handled inside `async_main` alone because `try_run_subcommand` and `--check-config` run earlier in `main.rs`, and `19` downstream call sites across `14` server files re-invoke `SitePaths::from_env()`.
5. **Release bundles expose contributor docs and lack machine-readable metadata:** [build-release-linux.sh](../../cms/scripts/build-release-linux.sh#L58) and [package-release.py](../../cms/scripts/package-release.py#L148) pack the repository root [README.md](../../README.md) (which documents `dev.py`, EGM, CodeGraph, and test suites) instead of an end-user quickstart, `write_checksums` only hashes `.tar.gz`/`.zip`, there is no `release-index.json` or GHCR OCI pipeline, and `hook_tests.rs#L111` hardcodes `"0.1.1"` (`CURRENT_HOST_VERSION`).

---

## Goals

1. **Zero-guesswork 1-command install on Linux VPS, macOS, Windows, and Docker** with fail-closed SHA-256 checksum verification across all downloaded archives, Compose helpers, installers, and images.
2. **Preserve every M8 security and backup invariant:**
   - Keep `PortableRuntimeConfigV1` (`config/site.json`) strictly loopback-only (`127.0.0.1 | ::1`), preserving Backup/Restore format v1 compatibility and safe bare-metal restores.
   - Keep `X-Forwarded-*` and `Forwarded` headers untrusted for auth, Host, Origin, CSP, and redirects ([app_origin.rs](../../cms/crates/opendash-server/src/app_origin.rs), [public_csp.rs](../../cms/crates/opendash-server/src/routes/public_csp.rs), [redirects/mod.rs](../../cms/crates/opendash-server/src/routes/redirects/mod.rs)).
   - Allow `OPENDASH_BIND_ADDR=0.0.0.0` (or `::`) **only** as an explicit opt-in host environment variable paired with a valid `trusted_public_origin` (`https://...` or exact-host loopback `http://localhost|127.0.0.1|[::1]`).
3. **Production-ready multi-site VPS and Compose defaults:** Provide `opendash@.service` (`UMask=0077`), Caddy v2 auto-HTTPS (`4100MiB` body cap), Nginx option, copy-first SQLite migration preflight during `--upgrade`, fail-closed `_sqlx_migrations` compatibility guard during `--rollback`, and a non-root `distroless` OCI image with zero shell/curl attack surface.
4. **Frictionless desktop & PATH CLI ergonomics:** Provide `opendash init`, `opendash doctor`, `opendash healthcheck`, and `opendash serve --site <dir> --port <port> --open`, while keeping every `.rs` source file strictly `<= 600` LOC (`check-standards.py`) and adding zero new `unsafe` Rust blocks.
5. **Maintain single-action Owner release governance (ADR-0015 D10):** Automate packaging, verification, `release-index.json`, and GHCR publishing on Owner-pushed tags or explicit `workflow_dispatch` with `publish=true`; never push tags or run silent background auto-updaters.

## Non-Goals

- **No automatic background self-updater or scheduled upgrade cron** inside `opendash` or `systemd` (explicit operator `--upgrade` only, per [M8_OPERATIONS_RELEASE.md](../contracts/M8_OPERATIONS_RELEASE.md#L88)).
- **No relaxation of `PortableRuntimeConfigV1` (`config/site.json`) `listen_ip`** (`0.0.0.0` is never serialized into `config/site.json` or encrypted backups).
- **No trusting `Forwarded`, `X-Forwarded-Host`, or `X-Forwarded-Proto`** headers.
- **No built-in ACME/TLS termination inside the `opendash` Rust server** (TLS remains the reverse proxy's job via Caddy/Nginx/Cloudflare).
- **No third-party package manager publishing** (Homebrew Tap, Scoop, Winget, APT/RPM repos) and no `opendash-panel` control-plane changes in this delivery.
- **No shared PHP hosting, NFS/SMB site roots, or symlinked `site_root`/`db_path` support** (existing [paths.rs](../../cms/crates/opendash-server/src/paths.rs#L198-L214) guards remain unchanged).
- **No automatic Git tagging or public release execution** from CI or helper scripts (`bump-version.py` updates manifests locally and prints exact Owner git commands).

---

## Open Questions

All product scope and security policy questions were resolved by the Owner on 2026-12-06 before finalizing this specification:

- **Distribution Channels (Owner Decision 2026-12-06):** Ship all three channels together — Linux VPS 1-command installer, Docker/Docker Compose/GHCR multi-arch image, and macOS/Windows Desktop & CLI installers/onboarding (Homebrew/Scoop/Winget deferred).
- **M8 D07 Container Networking Amendment (Owner Decision 2026-12-06):** Allow opt-in `0.0.0.0` / `::` bind via host environment variable `OPENDASH_BIND_ADDR` with fail-closed guardrails requiring an explicit `trusted_public_origin`, while keeping `PortableRuntimeConfigV1` (`config/site.json`) loopback-only and keeping `X-Forwarded-*` headers untrusted.
- **Linux VPS Automation Scope (Owner Decision 2026-12-06):** Provide full 1-command VPS automation (SHA-256 verified download, single-site + `opendash@.service` multi-site support, Caddy auto-HTTPS default when `--domain` is provided + Nginx option, systemd activation, copy-first `--upgrade`, and schema-checked `--rollback`).

---

## Critical User Journeys (CUJs)

### CUJ 1: Linux VPS 1-Command Production Deploy & Multi-Site
- **Given:** A fresh Ubuntu 24.04 VPS (`x86_64` or `aarch64`) with ports `80`/`443` open and DNS `A` record for `cms.example.com` pointing to the VPS.
- **When:** The operator runs `curl -fsSL https://github.com/thientran2359/opendash-cms/releases/latest/download/install.sh | sudo sh -s -- --domain cms.example.com --proxy caddy --enable-service --yes`.
- **Then:** `install.sh` fetches `release-index.json` + `SHA256SUMS.txt` + the matching Linux musl tarball, verifies SHA-256 fail-closed (anchored 64-hex match, piped-stdin safe), executes `install-linux.sh` to create user `opendash`, installs `/usr/local/lib/opendash/<ver>/opendash` + symlink `/usr/local/bin/opendash`, writes `/var/lib/opendash` & `/etc/opendash/opendash.env` (`OPENDASH_PUBLIC_ORIGIN=https://cms.example.com`), validates `--check-config` with `.env` loaded, enables `opendash.service`, configures Caddy (`/etc/caddy/sites-enabled/default.caddy` + ensures `/etc/caddy/Caddyfile` imports `sites-enabled/*.caddy` + `caddy validate`), confirms `opendash healthcheck` passes, and prints `https://cms.example.com/admin/`. Adding a second site with `--site blog --domain blog.example.com --port 18768 --proxy caddy --enable-service --yes` provisions isolated `/var/lib/opendash/sites/blog` and `opendash@blog.service` sharing the same binary.

### CUJ 2: Linux VPS Explicit Upgrade & Safe Rollback
- **Given:** An existing Linux VPS running one or more OpenDash sites (`opendash.service` and/or `opendash@*.service`) on `v0.1.1`.
- **When:** After taking an encrypted `.odbackup.age` backup in Admin, the operator runs `curl -fsSL .../install.sh | sudo sh -s -- --upgrade --version v0.1.2 --confirm-backup`.
- **Then:** The installer downloads & verifies `v0.1.2`, installs it alongside `v0.1.1`, sources every configured site `.env` (`/etc/opendash/opendash.env` + `/etc/opendash/sites/*.env`) to run `$TARGET_DIR/opendash --check-config`, cleanly **stops** active OpenDash services, copies each site's SQLite database (`+ -wal/-shm`) into a temp directory and runs `$TARGET_DIR/opendash check migration --db <copy>` (M8 D08 data-copy preflight) **before** flipping `/usr/local/lib/opendash/current` or modifying any live DB, then flips `current`, restarts all active services, and verifies `opendash healthcheck` per site. If `--rollback v0.1.1` is invoked (without requiring `--bundle-dir`/`--version`), `install-linux.sh` first runs `opendash check db-compat --manifest /usr/local/lib/opendash/v0.1.1/release-manifest.json` against every active site read-only; if any site has applied migrations newer than `v0.1.1`, it **refuses** to flip `current` (preventing a systemd crash loop) and prints the M8 D08 `.odbackup.age` restore-to-new-root instructions.

### CUJ 3: Docker Compose Production (HTTPS) & Local Evaluation
- **Given:** A user on Linux/Docker Desktop with `docker compose`.
- **When (Production):** They download `compose.yml`, `Caddyfile`, and `env.example` (renamed to `.env`), set `OPENDASH_DOMAIN=cms.example.com` in `.env`, and run `docker compose up -d`.
- **Then:** OpenDash starts inside `ghcr.io/thientran2359/opendash-cms` (`USER 65532:65532` distroless) with `OPENDASH_BIND_ADDR=0.0.0.0` and `OPENDASH_PUBLIC_ORIGIN=https://cms.example.com` on an internal bridge network (host port `18766` NOT exposed publicly), passes Docker `HEALTHCHECK` (`opendash healthcheck`), and serves HTTPS via Caddy (`cms.example.com`). If `OPENDASH_PUBLIC_ORIGIN` is omitted or set to plain remote `http://...`, OpenDash exits non-zero immediately before creating `site.lock` or opening SQLite.
- **When (Local):** They download `compose.local.yml` and run `docker compose -f compose.local.yml up`.
- **Then:** OpenDash binds `0.0.0.0:18766` inside the container, publishes `127.0.0.1:18766:18766`, sets `OPENDASH_PUBLIC_ORIGIN=http://localhost:18766`, and `/admin/` works immediately on the host browser.

### CUJ 4: Desktop (macOS / Windows) 1-Command Install & CLI Onboarding
- **Given:** A developer or creator on macOS (`arm64`/`x64`) or Windows (`x64`) with no Rust/Node toolchain installed.
- **When:** They run `curl -fsSL .../install.sh | sh` (macOS) or `irm .../install.ps1 | iex` (Windows), then execute:
  ```sh
  opendash init ./my-site
  opendash doctor --site ./my-site
  opendash serve --site ./my-site --open
  ```
- **Then:** The installer verifies SHA-256 and places `opendash` in `~/.local/bin` (macOS/Linux) or `%LOCALAPPDATA%\OpenDash\bin` (Windows). `opendash init` scaffolds `my-site/{config/site.json,database,themes,plugins,uploads}` cleanly without creating `opendash.sqlite`. `opendash doctor` performs read-only checks on paths, config, symlink safety, lock state, DB status, and local `/api/health` probe, returning exit code `0` right after `init` (reporting `warn` for not-yet-created DB and unstarted server). `opendash serve --open` prints the friendly startup banner showing `OpenDash: http://127.0.0.1:18766/admin/` + first-run setup hint and opens the browser to `/admin/`. Running `opendash serve` from an uninitialized empty directory with a PATH-installed binary fails with an actionable error instead of creating `database/` inside `~/.local/bin` or `%LOCALAPPDATA%\OpenDash\bin`.

### CUJ 5: Maintainer Release Cut & Multi-Platform + GHCR CI Pipeline
- **Given:** Clean `main` ready for version `X.Y.Z`.
- **When:** The Owner runs `python3 cms/scripts/bump-version.py X.Y.Z`, inspects the diff, pushes commit + tag `vX.Y.Z` (or triggers `release.yml` with `publish=true`).
- **Then:** `.github/workflows/release.yml` validates tag parity, builds and smoke-tests all 5 native archives (`linux-musl` x86_64/aarch64, `darwin` arm64/x86_64, `windows` x86_64) bundling `QUICKSTART.md`, builds and smoke-tests the multi-arch `distroless` OCI container (`publish-docker`, verifying both fail-closed missing/HTTP-origin rejection and live `opendash healthcheck`), stages `install.sh`, `install.ps1`, `compose.yml`, `compose.local.yml`, `Caddyfile`, and `env.example`, generates `release-index.json` + comprehensive `SHA256SUMS.txt` (12 entries total), publishes the GitHub Release, and pushes `ghcr.io/<owner>/opendash-cms:vX.Y.Z` + `:latest` (skipped on prereleases).

---

## Technical Plan (Architecture)

### 1. M8 D07 Container Proxy Bind Amendment (`config.rs`, `app_origin.rs`, `dev_mode/`, `main.rs`, `public_csp.rs`, `redirects/`)

Keep `PortableRuntimeConfigV1` ([backup.rs](../../cms/crates/opendash-core/src/backup.rs#L19-L83)) **100% unchanged** (`listen_ip` strictly `127.0.0.1` or `::1`, `deny_unknown_fields` preserved) so encrypted backups and cross-host restores ([snapshot_exec.rs](../../cms/crates/opendash-server/src/backup_worker/service/snapshot_exec.rs#L341-L360), [restore.rs](../../cms/crates/opendash-server/src/restore.rs#L226-L318)) remain bit-compatible and a restored copy always defaults safely to loopback.

Extend `RuntimeConfigV1` ([config.rs](../../cms/crates/opendash-server/src/config.rs#L19-L23)) with host-only binding state derived exclusively from the environment variable `OPENDASH_BIND_ADDR`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindMode {
    Loopback,
    ContainerProxy,
}

impl BindMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Loopback => "loopback",
            Self::ContainerProxy => "container_proxy",
        }
    }
}

pub struct RuntimeConfigV1 {
    pub portable: PortableRuntimeConfigV1,
    pub ready_marker: Option<RestoreReadyMarker>,
    pub bind_addr: std::net::IpAddr,
    pub bind_mode: BindMode,
}
```

- **Loader signature & port precedence (`config.rs`):**
  - Add `RuntimeConfigV1::load_with_port_override(paths: &SitePaths, cli_port: Option<u16>) -> ApiResult<Self>`; preserve `RuntimeConfigV1::load(paths)` delegating to `load_with_port_override(paths, None)`.
  - Precedence: `defaults < config/site.json < OPENDASH_PORT < --port`. If `OPENDASH_PORT` is non-empty and invalid (or `0`), always fail with `ApiError::bad_request(...)`; if `cli_port` is `Some(0)`, fail with `ApiError::bad_request(...)`; otherwise `cli_port` overrides `portable.port`.
- **Allowlisted `OPENDASH_BIND_ADDR` & Fail-Closed Guardrails (`config.rs`):**
  - When `OPENDASH_BIND_ADDR` is unset or whitespace-empty: `bind_addr` parses `portable.listen_ip` (`127.0.0.1` or `::1`) and `bind_mode = BindMode::Loopback`.
  - When `OPENDASH_BIND_ADDR` is set and non-empty: allow **only** exact trimmed values `"127.0.0.1"`, `"::1"`, `"0.0.0.0"`, `"::"` (reject arbitrary LAN IPs or hostnames).
  - Set `bind_mode = if bind_addr.is_unspecified() { BindMode::ContainerProxy } else { BindMode::Loopback }`.
  - If `bind_mode == BindMode::ContainerProxy` (`0.0.0.0` or `::`):
    1. Require `portable.trusted_public_origin` to be `Some(...)` (from `config/site.json` or `OPENDASH_PUBLIC_ORIGIN`). Missing origin returns `ApiError::bad_request(...)`.
    2. Canonicalized `trusted_public_origin` MUST satisfy `origin.starts_with("https://")` **or** `is_loopback_http_origin(&origin)` implemented via `url::Url::parse(origin)` checking `parsed.scheme() == "http"` AND `matches!(parsed.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))` (exact host check — rejects `http://localhost.evil.com` or remote plain `http://cms.example.com`).
    3. `portable.recovery_safe_mode` remains independently enforced (safe mode may boot inside a container for operator recovery, still requiring a valid `trusted_public_origin`).
- **Scoped Loopback Healthcheck & Host/Origin Enforcement (`config.rs`, `app_origin.rs`, `app_setup.rs`, `main.rs`):**
  - Add `RuntimeConfigV1::expected_listener_host(&self, bound_addr: std::net::SocketAddr) -> String`:
    - When `bound_addr.ip().is_unspecified()`: return `format!("127.0.0.1:{}", bound_addr.port())` for IPv4 or `format!("[::1]:{}", bound_addr.port())` for IPv6.
    - Otherwise return `bound_addr.to_string()`.
  - In [main.rs](../../cms/crates/opendash-server/src/main.rs#L468-L470): bind `runtime_cfg.bind_addr` instead of `runtime_cfg.portable.listen_ip.parse()?`, and pass `runtime_cfg.expected_listener_host(address)` into `build_router_with_telemetry` ([main.rs](../../cms/crates/opendash-server/src/main.rs#L506-L511)).
  - In [main.rs](../../cms/crates/opendash-server/src/main.rs#L330-L337): run read-only symlink/reparse validation + `RuntimeConfigV1::load_with_port_override(&paths, serve_opts.port)` **before** `SiteCoordinator::acquire` and `storage_migration::check_startup`, so an invalid `OPENDASH_BIND_ADDR=0.0.0.0` config exits non-zero immediately without creating directories, `site.lock`, or opening SQLite.
  - In [app_setup.rs](../../cms/crates/opendash-server/src/app_setup.rs#L99-L105), pass `state.runtime_config.bind_mode` into `app_origin::attach_host_origin_guards`, and clone `trusted_origin` before moving it into `attach_host_origin_guards` so `attach_fallback_extensions` (`app_setup.rs#L119-L150`) also receives `trusted_origin.as_deref()` and `state.runtime_config.bind_mode` (leaving `finalize_app_router` signature and `app.rs` LOC unchanged).
  - In [app_origin.rs](../../cms/crates/opendash-server/src/app_origin.rs#L11-L140):
    - When `bind_mode == BindMode::Loopback`: preserve existing behavior (`raw == expected_host` or `trusted_host`, and `origin == expected_origin` or `trusted_origin`).
    - When `bind_mode == BindMode::ContainerProxy`:
      - Regular routes (`/admin`, `/api/admin/*`, `/auth/*`, public routes) ONLY match `trusted_host`, and mutation `Origin` checks ([app_origin.rs](../../cms/crates/opendash-server/src/app_origin.rs#L102-L105)) ignore `origin == expected_origin` (`http://127.0.0.1:<port>`) and accept ONLY `trusted_origin` — **never** accept `Host: 127.0.0.1:<port>` or `Origin: http://127.0.0.1:<port>` from non-loopback peers on a Docker bridge.
      - `raw == expected_host` (`127.0.0.1:<port>` or `[::1]:<port>`) is accepted **strictly** for `request.method() == Method::GET && request.uri().path() == "/api/health"` AND when `request.extensions().get::<ConnectInfo<SocketAddr>>()` is loopback (`addr.ip().is_loopback()`) or absent in non-socket router unit tests.
      - Set `ExpectedListenerOrigin` ([app_origin.rs](../../cms/crates/opendash-server/src/app_origin.rs#L19-L21) and [app_setup.rs](../../cms/crates/opendash-server/src/app_setup.rs#L147-L149)) to `trusted_origin.clone().unwrap_or_else(|| format!("http://{expected_host}"))` when `bind_mode == BindMode::ContainerProxy`.
- **Untrusted `x-forwarded-proto` Hardening (`public_csp.rs`, `redirects/`):**
  - In [public_csp.rs](../../cms/crates/opendash-server/src/routes/public_csp.rs#L187-L192) (`safe_host_origin`): when `runtime_cfg.is_some_and(|c| c.portable.trusted_public_origin.is_some() || c.bind_mode == BindMode::ContainerProxy)`, determine `https` vs `http` strictly via `RuntimeConfigV1::trusted_origin_is_https` and ignore `x-forwarded-proto`.
  - In [redirects/mod.rs](../../cms/crates/opendash-server/src/routes/redirects/mod.rs#L94-L106) and callers [csv.rs](../../cms/crates/opendash-server/src/routes/redirects/csv.rs#L37) / [rules.rs](../../cms/crates/opendash-server/src/routes/redirects/rules.rs#L115,L170): extract `runtime_cfg: Option<Extension<RuntimeConfigV1>>` (already layered in [app_setup.rs](../../cms/crates/opendash-server/src/app_setup.rs#L62)) and pass `runtime_cfg.as_deref()` directly (which implements `Deref<Target = RuntimeConfigV1>`) to `extract_public_origin_from_headers(&headers, runtime_cfg.as_deref())` so `x-forwarded-proto` is ignored whenever `trusted_public_origin` is set or `ContainerProxy` is active. (Note: [oauth/mod.rs](../../cms/crates/opendash-server/src/routes/oauth/mod.rs#L26-L28) already returns `trusted_origin_normalized()` first when configured.)
- **Dev Mode & Summary Alignment (`dev_mode/types.rs`, `dev_mode/service.rs`, `dev_mode/tests/tests.rs`, `config.rs`):**
  - Move `validate_startup_guards` from [dev_mode/service.rs](../../cms/crates/opendash-server/src/dev_mode/service.rs#L11-L32) (`595` LOC, near `600` LOC ceiling) into [dev_mode/types.rs](../../cms/crates/opendash-server/src/dev_mode/types.rs) (`499` LOC — still re-exported identically as `crate::dev_mode::validate_startup_guards` via [dev_mode/mod.rs](../../cms/crates/opendash-server/src/dev_mode/mod.rs#L6-L9)) with signature `validate_startup_guards(has_dev_flags, portable, bind_mode, allow_dev_remote)`, rejecting dev flags when `bind_mode == BindMode::ContainerProxy && !allow_dev_remote`. Update all `5` existing test calls in [dev_mode/tests/tests.rs](../../cms/crates/opendash-server/src/dev_mode/tests/tests.rs#L6-L15).
  - Update `RuntimeConfigV1::redacted_summary_json()` ([config.rs](../../cms/crates/opendash-server/src/config.rs#L185-L194)) to include `"bind_addr": self.bind_addr.to_string()` and `"bind_mode": self.bind_mode.as_str()`.

### 2. Safe `SitePaths` Resolution & Worker Propagation (`paths.rs`, `paths_resolve.rs`, `operations_worker_process.rs`, `app.rs`, `app_setup.rs`, `main.rs`)

[paths.rs](../../cms/crates/opendash-server/src/paths.rs) is `565` LOC and [operations_worker_process.rs](../../cms/crates/opendash-server/src/operations_worker_process.rs) is `583` LOC (both near the `600` LOC ceiling in `check-standards.py`). Place smart discovery and shared env-propagation helpers in `cms/crates/opendash-server/src/paths_resolve.rs` (`<= 220` LOC, declared via `mod paths_resolve;` in `main.rs`) and place integration tests in `cms/crates/opendash-server/tests/ops/runtime_bind_test.rs`.

- **Process-wide safe `--site` override without `unsafe std::env::set_var`:**
  - `paths.rs` holds `static CLI_SITE_ROOT_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();` with `pub fn set_cli_site_root_override(path: PathBuf)` and `pub fn cli_site_root_override() -> Option<&'static Path>`.
  - `SitePaths::from_env()` resolves `configured_site_root` as `cli_site_root_override().map(|p| p.as_os_str().to_owned()).or_else(|| std::env::var_os("OPENDASH_SITE_ROOT"))`, ensuring all `19` downstream call sites across `14` server files honor `--site <dir>` consistently without `unsafe` environment mutation.
  - Eliminate the 3 redundant `SitePaths::from_env()` fallbacks during server boot:
    - [main.rs](../../cms/crates/opendash-server/src/main.rs#L472-L474): pass `paths.themes_dir()` directly instead of re-calling `SitePaths::from_env()`.
    - [app_setup.rs](../../cms/crates/opendash-server/src/app_setup.rs#L32-L35): use `state.coordinator.paths().smtp_secrets_dir()` instead of `SitePaths::from_env()`.
    - [app.rs](../../cms/crates/opendash-server/src/app.rs#L87-L91) (`build_router`): use `state.coordinator.paths().themes_dir()` instead of `SitePaths::from_env()`.
  - **Unconditional child worker propagation:** In `operations_worker_process.rs`, add helper `paths_resolve::apply_cli_site_root_to_command` (for non-macOS `spawn` at [line 196](../../cms/crates/opendash-server/src/operations_worker_process.rs#L196-L205) and `spawn_worker_process` at [line 83](../../cms/crates/opendash-server/src/operations_worker_process.rs#L83-L97)) and `paths_resolve::apply_cli_site_root_to_env_map` (for macOS `macos::spawn_with_config` at [line 363](../../cms/crates/opendash-server/src/operations_worker_process.rs#L363-L387)) so whenever `cli_site_root_override()` is `Some(path)`, `OPENDASH_SITE_ROOT` is **unconditionally** injected/overridden in the child process environment (even if the parent shell originally had a different `OPENDASH_SITE_ROOT`). This covers **both** `--operations-worker` and `--plugin-worker` (called via [worker_pool.rs](../../cms/crates/opendash-server/src/plugin/runtime/worker_pool.rs#L259)) on Windows, Linux, and macOS without expanding `worker_pool.rs` (`591` LOC).
- **Smart auto-discovery precedence in `SitePaths::from_env()` via `paths_resolve::resolve_auto_site_root(executable_dir, invoked_exe, cwd)`:**
  Keep `SitePaths::resolve_from(...)` intact for existing unit tests in `paths.rs#L392-L565`. When `SitePaths::from_env()` runs without `--site` or `OPENDASH_SITE_ROOT`:
  1. **Workspace dev build check (preserved):** If `executable_dir` is under `<site>/cms/target/` with `Cargo.toml`, return `<site>` ([paths.rs](../../cms/crates/opendash-server/src/paths.rs#L378-L390)).
  2. **Initialized current working directory check:** If `cwd.join("config").join("site.json").is_file()` OR `cwd.join("database").join("opendash.sqlite").is_file()`, return `cwd`.
  3. **Shared binary install guard (`is_shared_bin_dir`):** Inspect both `executable_dir` and `std::env::args_os().next()` parent (before symlink resolution, e.g. `/usr/local/bin/opendash` pointing into `/usr/local/lib/opendash/<ver>/`). Strip Windows `\\?\` prefix, normalize slashes, and match case-insensitively on Windows against shared install locations:
     - Unix exact: `/bin`, `/usr/bin`, `/usr/local/bin`, `/opt/homebrew/bin`, `/usr/local/lib/opendash`
     - Unix suffix/prefix: `/.local/bin`, `/usr/local/lib/opendash/*`
     - Windows suffixes: `\opendash\bin`, `\programs\opendash\bin`
     If matched, return `io::Error::new(io::ErrorKind::InvalidInput, "No OpenDash site found in the current directory. Run 'opendash init <dir>' or pass '--site <dir>' / set OPENDASH_SITE_ROOT.")`.
  4. **Portable standalone fallback (preserved):** Otherwise return `executable_dir`.

### 3. Onboarding, Upgrade-Check & Ops CLI (`cli_setup/`, `storage/upgrade_checks.rs`, `cli.rs`, `cli_dev.rs`, `main.rs`)

[main.rs](../../cms/crates/opendash-server/src/main.rs) is `594` LOC and [cli_dev.rs](../../cms/crates/opendash-server/src/cli_dev.rs) is `568` LOC. To stay comfortably under the `600` LOC ceiling:
- Create modular `cms/crates/opendash-server/src/cli_setup/{mod.rs,doctor.rs,probe.rs,upgrade_checks.rs}` (each module well below `600` LOC) and `cms/crates/opendash-server/src/storage/upgrade_checks.rs` (`<= 120` LOC, registered in `storage/mod.rs`).
- Move `DevCliOptions` & `parse_dev_cli_options` out of [main.rs](../../cms/crates/opendash-server/src/main.rs#L240-L326) into `cli_setup.rs` (reducing `main.rs` by ~85 lines, keeping `main.rs <= 550` LOC).
- Keep [cli.rs](../../cms/crates/opendash-server/src/cli.rs) (`<= 465` LOC) and [cli_dev.rs](../../cms/crates/opendash-server/src/cli_dev.rs) (`<= 595` LOC) diffs minimal.

**Global Pre-Dispatch Argument Extraction (`cli_setup::extract_global_cli_args` in `main.rs`):**
Before `--check-theme`, `--check-plugin`, `--l10n-*`, `try_run_subcommand`, or `--check-config` in [main.rs](../../cms/crates/opendash-server/src/main.rs#L194-L214), parse and strip global `--site <dir>` / `--site=<dir>` (plus alias `--site-root <dir>` / `--site-root=<dir>`).
- Missing value after `--site` or `--site=` exits `1` immediately with an explicit error (never falls through to launching the server).
- Non-empty path is converted to absolute against `current_dir()` and registered via `paths::set_cli_site_root_override(abs_dir)`.
- The remaining stripped `args` slice is passed to `try_run_subcommand` and `serve`, so `opendash --site /dir doctor`, `opendash doctor --site /dir`, `opendash --site /dir check config`, `opendash check config --site /dir`, `opendash --site /dir --check-config`, and `opendash --check-config --site /dir` all behave identically.
- `opendash --check-config` and `opendash check config` also accept optional `--port <u16>` (via `ServeCliOptions` / `RuntimeConfigV1::load_with_port_override`), never creating directories or SQLite files on disk, and reject unknown flags with exit code `1`.

**Subcommands & Flags in `cli_setup.rs`:**

1. **`opendash init [dir] [--port <u16>] [--origin <url>] [--force]`**
   - Default `dir`: `.`. Validates `dir` and ancestors against symlinks/reparse points cleanly without creating `runtime/`.
   - Refuses to overwrite existing `config/site.json` unless `--force` is passed; **never** deletes or overwrites an existing `database/opendash.sqlite`.
   - Validates `--port` (`1..=65535`) and optional `--origin` via `opendash_core::backup::canonicalize_trusted_origin`.
   - Creates `config/`, `database/`, `themes/`, `plugins/`, `uploads/` (applying `ensure_private_directory_tree` on `config/` and `database/`), writes validated `PortableRuntimeConfigV1` (`version: 1`, `listen_ip: "127.0.0.1"`, `port`, `trusted_public_origin`, `log_level: "info"`, `recovery_safe_mode: false`) atomically to `config/site.json`, and prints `opendash serve --site <dir> --open`.

2. **`opendash doctor [--site <dir>] [--json]`**
   - Strictly **read-only**: never calls `SitePaths::canonicalize_for_runtime()`, never calls `storage::init_db`, never executes SQL outside `storage/`, and never creates `database/` or `runtime/site.lock`.
   - JSON output schema (`doctor --json`):
     ```json
     {
       "ok": true,
       "site_root": "/abs/path/to/site",
       "checks": [
         { "id": "site_paths", "status": "pass", "detail": "..." },
         { "id": "runtime_config", "status": "pass", "detail": "..." },
         { "id": "site_layout", "status": "pass", "detail": "..." },
         { "id": "site_lock", "status": "pass", "detail": "..." },
         { "id": "database", "status": "warn", "detail": "..." },
         { "id": "http_health", "status": "warn", "detail": "..." }
       ]
     }
     ```
   - Allowed `status` enum: `"pass" | "warn" | "fail"`. `ok` is `true` iff zero checks have `"fail"`. Exit code `0` when `ok == true`, `1` when `ok == false`.
   - Check rules:
     - `site_paths`: `"pass"` when `SitePaths::from_env()` resolves; `"fail"` on shared-bin-dir guard failure (stopping dependent checks cleanly).
     - `runtime_config`: `"pass"` when `RuntimeConfigV1::load` succeeds; `"fail"` on invalid `site.json`, invalid `OPENDASH_BIND_ADDR`, or missing HTTPS `OPENDASH_PUBLIC_ORIGIN` in container mode.
     - `site_layout`: `"pass"` when `site_root` exists (not a symlink/reparse point) and managed subdirs (`config/`, `database/`, `themes/`, `plugins/`, `uploads/`) are free of symlinks/reparse points; `"warn"` if `site_root` exists without `config/site.json`; `"fail"` if `site_root` does not exist or any path is a symlink/reparse point.
     - `site_lock`: if `runtime/site.lock` does not exist, `"pass"` (`"no active lock file"`); if it exists, open read-write without `create(true)` and call `try_lock()`: `"pass"` if unlocked (dropped immediately without unlinking), `"warn"` if busy (`"active server holds lock"`).
     - `database`: `"pass"` if `db_path` exists and is a regular non-symlink file (`size_bytes` in detail); `"warn"` if absent (`"not initialized yet; created on first serve"` — so `doctor` immediately after `init` exits `0`).
     - `http_health`: `500ms` TCP loopback probe to `/api/health`: `"pass"` if `200 OK` + `"status":"ok"`; `"warn"` if connection refused (`"server not running"` — exits `0` right after `init`); `"fail"` if a listener replies with non-200 or invalid JSON.

3. **`opendash healthcheck [--site <dir>] [--port <u16>] [--timeout-ms <ms>] [--json]`**
   - JSON schema (`healthcheck --json`): `{"ok": true, "url": "http://127.0.0.1:18766/api/health", "status": 200}` on success, or `{"ok": false, "url": "...", "error": "..."}` on failure.
   - Port resolution precedence: `--port` > `OPENDASH_PORT` > `config/site.json` (if `SitePaths::from_env()` resolves; ignore shared-bin-dir `SitePaths` error when `--port` or `OPENDASH_PORT` is provided) > `18766`.
   - Probe IP precedence: `OPENDASH_BIND_ADDR` (`"::"` or `"::1"` → `[::1]`; `"0.0.0.0"` or `"127.0.0.1"` → `127.0.0.1`) > `config/site.json` `listen_ip` (`"::1"` → `[::1]`) > `127.0.0.1`.
   - Uses `std::net::TcpStream::connect_timeout` + `set_read_timeout(Some(timeout))` + `set_write_timeout(Some(timeout))` (default `2000ms`), caps response read at `64 KiB`, splits headers/body on `\r\n\r\n`, verifies HTTP `200`, decodes `Transfer-Encoding: chunked` frames if header present, and asserts JSON `body["status"] == "ok"`. Acquires zero `site.lock`.

4. **`opendash check migration --db <temp_sqlite_path>` & `opendash check db-compat --manifest <release_manifest.json> [--site <dir>]`**
   - Implemented in `cli_setup.rs` + `storage/upgrade_checks.rs` (keeping all `sqlx` queries inside `storage/`):
   - `check migration --db <copy_path>` rejects non-existent paths, directories, or symlinks/reparse points (`storage::init_db` sets `.create_if_missing(true)`, so typos must never create a blank DB and pass) and refuses if `<copy_path>` resides inside the configured `site_root` or matches `paths.db_path()`, then runs `storage::init_db(&copy_path)` on the isolated copy to prove forward migrations succeed cleanly before switching binaries.
   - `check db-compat --manifest <path>` opens existing `paths.db_path()` strictly **read-only** (`SqliteConnectOptions::read_only(true)`), reads `SELECT version, success FROM _sqlx_migrations ORDER BY version ASC` (failing if empty or any row has `success = 0`, matching `storage/restore.rs#L172-L185`), parses the leading numeric `NNNN` version prefixes from `migration_checksums` keys in `<old_ver>/release-manifest.json` (e.g. `"0065_agent_api_tokens.sql"` → `65`), and exits `0` iff every applied `version` in SQLite exists in the target manifest's version set (preserving compatibility with existing `v0.1.1` manifests — do **not** compare `_sqlx_migrations`'s SQLx 48-byte SHA-384 bytes against `release-manifest.json`'s 32-byte SHA-256 SQL file hashes). Exits `1` with exact conflicting version diagnostics otherwise.

5. **`opendash serve [--site <dir>] [--port <u16>] [--open] [--dev ...]` (and `opendash [FLAGS]`)**
   - Rejects unknown flags and unexpected positional arguments (exit code `1` + usage hint) rather than silently skipping typos.
   - Startup banner (`<display_host>` = `runtime_cfg.expected_listener_host(address)`, `<public_url>` = `runtime_cfg.trusted_origin_normalized().unwrap_or_else(|| format!("http://{display_host}"))`):
     ```text
     OpenDash: http://<display_host>/admin/
       Site root : <canonical_site_root>
       Public URL: <public_url>
       Setup     : Create first admin at <public_url>/admin/   # (printed only when is_setup_required(&db) is true)
     ```
     Note: Existing `OpenDash: http://` prefix is preserved (`cms/scripts/make_baseline_fixture.py#L40` targets pre-M1.1 binaries only; all active E2E scripts parse `/api/health` or explicit ports).
   - `--open` spawns the OS browser (`open` on macOS, `cmd /C start ""` on Windows, `xdg-open` on Linux) **only** after TCP bind succeeds AND **only** when `runtime_cfg.bind_mode == BindMode::Loopback && runtime_cfg.portable.trusted_public_origin.is_none()`.

### 4. Linux VPS & Desktop Installers (`cms/deploy/`)

- **`cms/deploy/QUICKSTART.md`:** Clean end-user guide bundled into all `.tar.gz`/`.zip` release archives (replacing contributor `README.md`): covers 1-minute desktop launch (`init`, `serve --open`), Linux VPS 1-command install (`install.sh`), Docker Compose (`compose.yml` / `compose.local.yml`), backup `.odbackup.age` reminder, and upgrade/rollback commands.
- **`cms/deploy/opendash.service` & `cms/deploy/opendash@.service`:**
  - Hardened systemd single-site (`opendash.service`) and multi-site template (`opendash@.service` where `%i` = `[a-z0-9][a-z0-9-]*`, `WorkingDirectory=/var/lib/opendash/sites/%i`, `EnvironmentFile=/etc/opendash/sites/%i.env`, `ReadWritePaths=/var/lib/opendash/sites/%i`, `ExecStart=/usr/local/lib/opendash/current/opendash serve`).
  - Add strict hardening to both units: `UMask=0077`, `RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX`, `PrivateDevices=yes`, `ProtectKernelTunables=yes`, `ProtectKernelModules=yes`, `ProtectControlGroups=yes` alongside existing directives.
- **`cms/deploy/Caddyfile.example`:**
  - `request_body { max_size 4100MiB }` (base-2: `4,299,161,600` bytes > `MAX_ENCRYPTED_ARCHIVE_BYTES` `4,297,064,448` bytes in [backup_archive.rs](../../cms/crates/opendash-server/src/backup_archive.rs#L27), preventing `413` on valid 3.82–4.002 GiB restore uploads!).
  - `reverse_proxy 127.0.0.1:18766 { header_up Host {host}; flush_interval -1; transport http { response_header_timeout 300s } }`
  - Multi-site snippet showing second block `blog.example.com` → `127.0.0.1:18768`.
- **Enhanced [install-linux.sh](../../cms/deploy/install-linux.sh):**
  - Backward-compatible with `--bundle-dir <dir> --version <ver> [--upgrade] [--external-db-dir <dir>]`.
  - Exempts `--rollback <version>` from requiring `--bundle-dir` and `--version`.
  - Adds VPS flags:
    - `--site <slug>` (validated `^[a-z0-9][a-z0-9-]*$`, switches paths to `/var/lib/opendash/sites/<slug>`, `/etc/opendash/sites/<slug>.env`, `opendash@<slug>.service`; default site remains `/var/lib/opendash`, `/etc/opendash/opendash.env`, `opendash.service`).
    - `--domain <host>` (validates hostname without scheme/path/whitespace; writes/updates `OPENDASH_PUBLIC_ORIGIN=https://<host>` in site `.env`).
    - `--port <u16>` (defaults to `18766` for primary site; for `--site <slug>` on first install, defaults to the first unused port `>= 18768` across `/etc/opendash/*.env` and `/etc/opendash/sites/*.env`; preserves existing `.env` port on re-runs unless `--port` is explicitly passed).
    - `--external-db-dir <dir>`: in addition to `install -d -m 0700 -o opendash -g opendash`, writes `OPENDASH_DB_PATH=<dir>/opendash.sqlite` into the site `.env` file and installs systemd drop-in `/etc/systemd/system/<unit>.d/external-db.conf` adding `ReadWritePaths=<dir>` so `ProtectSystem=strict` allows SQLite/WAL/lock writes.
    - `--proxy caddy|nginx|none`: defaults to `caddy` when `--domain` is passed on fresh install (or `none` without `--domain` / offline bundle installs).
      - Under `caddy`: writes `/etc/caddy/sites-enabled/<site-or-default>.caddy` (`4100MiB`, `Host {host}`, `flush_interval -1`, `response_header_timeout 300s`); checks `/etc/caddy/Caddyfile` for `import /etc/caddy/sites-enabled/*.caddy` and appends/inserts cleanly (or prints manual instructions if non-standard custom config) before running `caddy validate --config /etc/caddy/Caddyfile` and `systemctl reload caddy`. If `caddy` binary is missing on Debian/Ubuntu, prompts via `/dev/tty` when interactive or fails with clear install commands unless `--install-proxy` is passed alongside `DEBIAN_FRONTEND=noninteractive ... </dev/null`.
      - Under `nginx`: renders `/etc/nginx/sites-available/<site-or-default>.conf`, symlinks into `sites-enabled/` only if TLS certs exist (otherwise prints `certbot` command cleanly so `nginx -t` does not fail on missing `/etc/letsencrypt/live/...` files).
    - `--enable-service`: installs `opendash.service` / `opendash@.service` to `/etc/systemd/system/`, enables & restarts service, and verifies health via `opendash healthcheck --port <port> --timeout-ms 10000`.
    - Creates/updates symlink `/usr/local/bin/opendash -> /usr/local/lib/opendash/current/opendash`.
    - Safe `.env` loader helper (`load_site_env`): parses `KEY=VALUE` lines cleanly (no `source` code execution) so `--check-config` and `opendash healthcheck` test real `OPENDASH_PORT`, `OPENDASH_PUBLIC_ORIGIN`, `OPENDASH_BIND_ADDR`, and `OPENDASH_DB_PATH`.
    - **`--upgrade` flow (M8 D08 safe):**
      1. Requires `--confirm-backup` when non-interactive (or explicit `y` from `/dev/tty` when `[ -t 0 ]` / `-e /dev/tty`; `--yes` alone never silently skips backup acknowledgment).
      2. Discovers all active site `.env` files (`/etc/opendash/opendash.env` + `/etc/opendash/sites/*.env`) and runs `$TARGET_DIR/opendash --check-config` with each `.env` loaded.
      3. Stops active `opendash` / `opendash@*` services cleanly so SQLite WAL is flushed.
      4. Copies each existing site SQLite DB (`+ -wal/-shm` if present) into a secure `mktemp -d` folder and runs `$TARGET_DIR/opendash check migration --db <copy>` (copy-first preflight!). If any copy fails migration, restarts previous services immediately and aborts without touching `current` or live DBs.
      5. Atomically updates `/usr/local/lib/opendash/current`, starts/restarts previously active services, and runs `opendash healthcheck` per active site.
    - **`--rollback <version>` flow (M8 D08 safe):**
      1. Verifies `/usr/local/lib/opendash/<version>/opendash` and `release-manifest.json` exist.
      2. For every active site `.env` with an existing DB, runs `/usr/local/lib/opendash/current/opendash check db-compat --manifest /usr/local/lib/opendash/<version>/release-manifest.json` (read-only). **Fails closed** if any site DB contains forward migrations absent from `<version>`, printing exact `.odbackup.age` new-root restore instructions.
      3. Runs `--check-config` with `<version>/opendash` per active site, updates `current` symlink, restarts services, and verifies `opendash healthcheck`.
- **POSIX 1-Command Installer `cms/deploy/get-opendash.sh` (published as release asset `install.sh`):**
  - Pure POSIX `sh` (`#!/bin/sh`, `set -eu`), zero bashisms, `curl` with `wget` fallback.
  - Never reads prompts from piped `stdin` (`curl ... | sh`): interactive prompts read only from `/dev/tty` when available; non-interactive mode requires explicit flags (`--yes`, `--confirm-backup`, `--domain`, etc.).
  - Strict input validation: `--repo` matches `^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$`; `TAG` matches `^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$` (accepts `--version 0.1.2` or `v0.1.2`, normalizing `v` prefix); extracted archive/asset names validated as single-segment basenames with no `/` or `..`.
  - Parses `"tag"` from `release-index.json` using portable POSIX `sed`/`awk` (no `jq`/`python3` required on target host).
  - Verifies SHA-256 fail-closed against `SHA256SUMS.txt` using anchored POSIX `awk` (`$2 == fname || $2 == ("*" fname)` matching `^[0-9a-fA-F]{64}$` after stripping `\r`), comparing `sha256sum` (Linux) or `shasum -a 256` (macOS).
  - Supports `--dry-run`, `--cli-only` (installs to `~/.local/bin/opendash` on macOS/Linux), and forwards VPS flags (`--site`, `--domain`, `--port`, `--proxy`, `--enable-service`, `--install-proxy`, `--upgrade`, `--confirm-backup`, `--rollback`, `--yes`) to extracted `deploy/install-linux.sh` on Linux (rejecting Linux VPS flags clearly on macOS/Windows-Git-Bash).
- **Windows Installer `cms/deploy/install.ps1` (published as release asset `install.ps1`):**
  - Compatible with Windows PowerShell 5.1 and PowerShell 7+.
  - Sets `[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12` and passes `-UseBasicParsing` on all `Invoke-WebRequest` / `Invoke-RestMethod` calls.
  - Never relies on `$PSScriptRoot` (works cleanly under `irm .../install.ps1 | iex`).
  - Parameters: `-Version`, `-Repo`, `-InstallDir` (default `$env:LOCALAPPDATA\OpenDash\bin`), `-NoPath`, `-DryRun`.
  - Validates `-Version`/`-Repo`, resolves `release-index.json`, downloads `opendash-<tag>-x86_64-pc-windows-msvc.zip` + `SHA256SUMS.txt` into a unique temp directory, checks exact lowercase/uppercase-normalized `Get-FileHash -Algorithm SHA256` fail-closed, extracts `opendash.exe` + `QUICKSTART.md` cleanly from `<stem>/...` into `-InstallDir` (catching locked `opendash.exe` with an actionable message to stop running servers), updates User `PATH` unless `-NoPath`, and prints `opendash init` / `opendash serve --open` next steps.

### 5. Docker Distroless Image, Compose Stacks & Release Pipeline

- **`cms/deploy/docker/Dockerfile` & `.dockerignore`:**
  - Strict `.dockerignore` excluding everything except `dist/` (`linux-amd64/opendash`, `linux-arm64/opendash`) when built in CI or clean staging directory.
  - Two-stage build using `FROM --platform=$BUILDPLATFORM alpine:3.21 AS prep` (zero QEMU emulation for `arm64`!) to pick `dist/linux-${TARGETARCH}/opendash`, `chmod 0755`, create empty `/stage/data` (`0700`, `chown 65532:65532`), and `FROM gcr.io/distroless/static-debian12:nonroot`:
    ```dockerfile
    FROM gcr.io/distroless/static-debian12:nonroot
    COPY --from=prep /out/opendash /usr/local/bin/opendash
    COPY --from=prep --chown=65532:65532 /stage/data /data
    USER 65532:65532
    WORKDIR /data
    VOLUME ["/data"]
    EXPOSE 18766
    ENV OPENDASH_SITE_ROOT=/data \
        OPENDASH_PORT=18766 \
        OPENDASH_BIND_ADDR=0.0.0.0 \
        OPENDASH_LOG_LEVEL=info
    HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
      CMD ["/usr/local/bin/opendash", "healthcheck"]
    ENTRYPOINT ["/usr/local/bin/opendash"]
    CMD ["serve"]
    ```
- **Docker Compose Stacks (`cms/deploy/docker/`):**
  - `compose.yml` + `.env.example` (published on Releases as `env.example`) + `Caddyfile`:
    - `opendash`: `image: ${OPENDASH_IMAGE:-ghcr.io/thientran2359/opendash-cms:latest}`, `OPENDASH_PUBLIC_ORIGIN=https://${OPENDASH_DOMAIN:?Set OPENDASH_DOMAIN in .env}`, `OPENDASH_BIND_ADDR=0.0.0.0`, `volumes: [opendash_data:/data]`, internal `opendash_net` only (no public port `18766` mapping).
    - `caddy`: `image: caddy:2-alpine`, ports `80:80`, `443:443`, `443:443/udp`, mounts `./Caddyfile:/etc/caddy/Caddyfile:ro` + `caddy_data:/data` + `caddy_config:/config`, `depends_on: opendash: condition: service_healthy`.
    - `cms/deploy/docker/Caddyfile` enforces parity with `Caddyfile.example`: `request_body { max_size 4100MiB }`, `reverse_proxy opendash:18766 { header_up Host {host}; flush_interval -1; transport http { response_header_timeout 300s } }`.
  - `compose.local.yml`: single `opendash` service (`image: ${OPENDASH_IMAGE:-ghcr.io/thientran2359/opendash-cms:latest}`, `ports: ["127.0.0.1:18766:18766"]`, `OPENDASH_PUBLIC_ORIGIN=http://localhost:18766`, `OPENDASH_BIND_ADDR=0.0.0.0`, `volumes: [opendash_local_data:/data]`).
- **Release Scripts, `release-index.json`, & `bump-version.py`:**
  - Update [build-release-linux.sh](../../cms/scripts/build-release-linux.sh) and [package-release.py](../../cms/scripts/package-release.py):
    - Bundle `cms/deploy/QUICKSTART.md` (instead of contributor `README.md`), plus `opendash@.service` and `Caddyfile.example` inside Linux `deploy/`.
    - Extend `package-release.py` `write_checksums` to hash all `.tar.gz`/`.zip` archives **plus** allowlisted deploy/index files (`install.sh`, `install.ps1`, `compose.yml`, `compose.local.yml`, `Caddyfile`, `env.example`, `release-index.json`).
    - Add `package-release.py index --tag <tag> --assets-dir <dir> --repo <owner/repo>` outputting `release-index.json`:
      ```json
      {
        "schema_version": 1,
        "tag": "v0.1.2",
        "version": "0.1.2",
        "prerelease": false,
        "published_at": "2026-12-06T00:00:00Z",
        "repo": "thientran2359/opendash-cms",
        "targets": {
          "x86_64-unknown-linux-musl": {
            "archive": "opendash-v0.1.2-x86_64-unknown-linux-musl.tar.gz",
            "sha256": "...",
            "size_bytes": 12345678
          }
        },
        "assets": {
          "install.sh": { "sha256": "...", "size_bytes": 4567 },
          "install.ps1": { "sha256": "...", "size_bytes": 3456 },
          "compose.yml": { "sha256": "...", "size_bytes": 789 },
          "compose.local.yml": { "sha256": "...", "size_bytes": 456 },
          "Caddyfile": { "sha256": "...", "size_bytes": 234 },
          "env.example": { "sha256": "...", "size_bytes": 123 }
        }
      }
      ```
    - Update `package-release.py --self-test` and `verify-release-artifact.py --self-test` fixtures for `QUICKSTART.md`, Linux `deploy/*` templates, `index`, and extended `checksums`.
  - `cms/scripts/bump-version.py` (`--check`, `<X.Y.Z>`, `--self-test`):
    - Pure Python stdlib (no `cargo` subprocess or network dependency so `--self-test` runs offline anywhere): updates `version` across `cms/crates/{opendash-core,opendash-server,opendash-plugin-sdk}/Cargo.toml` and rewrites the matching `[[package]]` blocks for those 3 workspace crates in `cms/Cargo.lock`, printing exact next git commands without committing/tagging automatically.
    - Update [hook_tests.rs](../../cms/crates/opendash-core/src/plugin/tests/hook_tests.rs#L111) to `assert!(host_satisfies_min_version(CURRENT_HOST_VERSION, "0.1.1"));` and [cli_dev.rs](../../cms/crates/opendash-server/src/cli_dev.rs#L321) to interpolate `env!("CARGO_PKG_VERSION")` instead of hardcoding `"0.1.1"` so version bumps keep tests and plugin scaffolds in sync.
- **CI Workflows ([release.yml](../../.github/workflows/release.yml), [release-validation.yml](../../.github/workflows/release-validation.yml)):**
  - `publish-docker` job (`needs: [validate-tag, build-linux]`, `permissions: contents: read, packages: write`):
    - Downloads ONLY `opendash-x86_64-unknown-linux-musl` and `opendash-aarch64-unknown-linux-musl` `.tar.gz` artifacts into an isolated temp `docker-ctx/` and extracts `dist/linux-amd64/opendash` + `dist/linux-arm64/opendash` (zero raw binaries placed under `opendash-*` artifacts).
    - Builds `linux/amd64` with `--load` and runs 3 container smoke tests: (1) missing `OPENDASH_PUBLIC_ORIGIN` under `0.0.0.0` exits non-zero; (2) plain remote `http://cms.example.com` under `0.0.0.0` exits non-zero; (3) `OPENDASH_PUBLIC_ORIGIN=http://localhost:18766` passes `opendash healthcheck`.
    - When `github.event_name == 'push' || inputs.publish == true`, pushes multi-arch `linux/amd64,linux/arm64` to lowercase `ghcr.io/<owner>/opendash-cms:<tag>` (plus `:latest` when `is_prerelease == false`).
  - `publish` job (`needs: [validate-tag, build-linux, build-macos, build-windows, publish-docker]`):
    - Stages `install.sh` (`cms/deploy/get-opendash.sh`), `install.ps1`, `compose.yml`, `compose.local.yml`, `Caddyfile`, `env.example` alongside the 5 downloaded `.tar.gz`/`.zip` archives into `release-assets/`.
    - Executes `package-release.py index` BEFORE `package-release.py checksums` (so `release-index.json` is hashed in `SHA256SUMS.txt`).
    - Updates [release.yml](../../.github/workflows/release.yml#L351-L392) `"Generate and verify SHA256SUMS.txt"` to assert `5` archive entries AND `12` total checksum lines (including `release-index.json`, `install.sh`, `install.ps1`, `compose.yml`, `compose.local.yml`, `Caddyfile`, `env.example`) and updates release notes to highlight `install.sh`, `install.ps1`, and Docker Compose.
  - [release-validation.yml](../../.github/workflows/release-validation.yml) runs `test-deploy-scripts.py --self-test`, `bump-version.py --self-test`, and single-arch Docker distroless smoke validation (`--load`) alongside `verify-release-artifact.py` on PRs.

---

## Alternatives Considered

| Alternative | Reason Rejected | Chosen Approach |
| --- | --- | --- |
| Add `0.0.0.0` directly to `PortableRuntimeConfigV1.listen_ip` (`config/site.json`) | Would allow backup snapshots or restored copies to accidentally carry non-loopback network bindings across hosts, violating M8 D05/D07 safe-by-default restore semantics. | Keep `PortableRuntimeConfigV1` strictly loopback-only; gate `0.0.0.0`/`::` behind host-only `OPENDASH_BIND_ADDR` + mandatory `OPENDASH_PUBLIC_ORIGIN`. |
| Build Docker image on `alpine:latest` with `curl`/`sh` for `HEALTHCHECK` | Increases image attack surface (shell, `apk`, `curl`, `musl` libc duplicates) when `opendash` is already a statically linked musl binary. | `gcr.io/distroless/static-debian12:nonroot` + built-in `opendash healthcheck` subcommand. |
| Bundle Caddy + OpenDash inside a single Docker container via `s6`/supervisor | Breaks single-process container conventions, complicates upgrades, and creates conflicts for users behind Traefik, Coolify, Dokploy, or external Nginx. | 2-container `compose.yml` (`opendash` private internal bridge + `caddy:2-alpine`) + `compose.local.yml`. |
| Build Docker image from source inside `Dockerfile` (`cargo build` under QEMU for `arm64`) | Multi-arch Rust QEMU builds take 45–90 minutes and drift from the native `build-linux` artifacts. | Reuse the exact verified musl binaries extracted from `build-linux` tarballs via `FROM --platform=$BUILDPLATFORM`. |
| Replace [install-linux.sh](../../cms/deploy/install-linux.sh) entirely with online `get-opendash.sh` | Breaks offline, air-gapped, and local bundle installations that already rely on `install-linux.sh --bundle-dir ...`. | Keep `install-linux.sh` self-contained inside bundles and layer `get-opendash.sh` cleanly on top as the online downloader/verifier. |
| Add a background auto-update daemon or `opendash upgrade` self-downloader | Directly violates [M8_OPERATIONS_RELEASE.md](../contracts/M8_OPERATIONS_RELEASE.md#L88) prohibition against unattended auto-updaters. | Explicit operator-driven `install.sh --upgrade` / `install-linux.sh --upgrade` with `--confirm-backup`, copy-first DB preflight, and schema-checked `--rollback`. |

---

## Non-Functional Requirements

- **Supply-Chain & Checksum Integrity:** Both `get-opendash.sh` and `install.ps1` MUST verify exact 64-hex SHA-256 digests against `SHA256SUMS.txt` before extracting or executing anything and MUST fail closed if verification tools or matching checksums are unavailable.
- **Zero-Regression Host/Origin Security:**
  - `OPENDASH_BIND_ADDR=0.0.0.0` / `::` refuses startup before creating site locks or opening SQLite unless a valid `trusted_public_origin` (`https://...` or exact loopback `http://localhost|127.0.0.1|[::1]`) is configured.
  - `X-Forwarded-*` / `Forwarded` headers remain untrusted across `app_origin.rs`, `public_csp.rs`, and `redirects/mod.rs`; `127.0.0.1` loopback bypass under `ContainerProxy` is strictly locked to loopback-peer `GET /api/health`.
- **Least Privilege & Filesystem Safety:**
  - Distroless Docker container runs as non-root `65532:65532` with `/data` pre-created (`0700`) so [secrets](../../cms/crates/opendash-server/src/secrets/types.rs) ACL checks (`0700`/`0600`) succeed without root.
  - Linux VPS `opendash.service` and `opendash@.service` enforce `UMask=0077`, `RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX`, `ProtectSystem=strict`, and site-scoped `ReadWritePaths`.
  - Zero **new** `unsafe` Rust blocks (specifically zero `unsafe { std::env::set_var(...) }` calls under Rust 2024 edition).
  - No SQL queries outside `cms/crates/opendash-server/src/storage/` (`opendash doctor` uses read-only filesystem/HTTP probes; `check db-compat` and `check migration` call `storage::upgrade_checks`).
- **LOC & Dependency Hygiene:** Zero new Rust/npm dependencies, `0` SQL migrations, and every `.rs` source file under `cms/crates/` remains strictly `<= 600` LOC (`check-standards.py`).
- **Upgrade & Rollback Safety (M8 D08):** `--upgrade` validates configs and runs `check migration` on temp DB copies before modifying `current` or any live DB; `--rollback <version>` checks `_sqlx_migrations` read-only against `<version>/release-manifest.json` and fails closed if forward migrations already applied, guiding operators to `.odbackup.age` new-root restoration.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- **Create (Rust Server & Tests):**
  - `cms/crates/opendash-server/src/paths_resolve.rs` — Smart auto-site-root discovery (`cwd` site markers, shared-bin-dir guard, workspace/portable fallback) and read-only path symlink validation (`<= 220` LOC).
  - `cms/crates/opendash-server/src/cli_setup/{mod.rs,doctor.rs,probe.rs,upgrade_checks.rs}` — Global `--site` extractor, `ServeCliOptions` (`--site`, `--port`, `--open`, dev flags), startup banner printer, safe `--open` browser launcher, `init`, read-only `doctor`, raw-TCP `healthcheck`, `check migration`, and `check db-compat` subcommands (`<= 600` LOC per file).
  - `cms/crates/opendash-server/src/storage/upgrade_checks.rs` — Read-only `_sqlx_migrations` compatibility reader (`check db-compat`) and isolated temp-copy migration preflight (`check migration`) (`<= 120` LOC).
  - `cms/crates/opendash-server/tests/ops/runtime_bind_test.rs` — Integration tests for `OPENDASH_BIND_ADDR=0.0.0.0` guardrails, scoped loopback `/api/health`, remote `Host: 127.0.0.1` rejection, `x-forwarded-proto` hardening, and smart `SitePaths` resolution.
  - `cms/crates/opendash-server/tests/ops/cli_setup_test.rs` — Integration tests for `init`, `doctor` (read-only guarantee), `healthcheck` (including chunked responses & `::1`), `check migration`, `check db-compat`, global `--site`, and `serve --site --port`.
- **Modify (Rust Server & Core Test/Scaffold):**
  - `cms/crates/opendash-core/src/plugin/tests/hook_tests.rs` — Update `hook_tests.rs#L111` to `assert!(host_satisfies_min_version(CURRENT_HOST_VERSION, "0.1.1"));`.
  - `cms/crates/opendash-server/src/config.rs` — Add `BindMode`, `bind_addr`, `load_with_port_override`, `OPENDASH_BIND_ADDR` + `url::Url`-based `is_loopback_http_origin` validation, `expected_listener_host`, and `redacted_summary_json` fields.
  - `cms/crates/opendash-server/src/paths.rs` — Add `CLI_SITE_ROOT_OVERRIDE` (`OnceLock<PathBuf>`), `set_cli_site_root_override`, `cli_site_root_override`, and delegate `SitePaths::from_env()` auto-discovery to `paths_resolve`.
  - `cms/crates/opendash-server/src/operations_worker_process.rs` — Unconditionally propagate `--site`/`--site-root` (`OPENDASH_SITE_ROOT`) via self-contained `cli_site_root_from_process_args` into child `--operations-worker` and `--plugin-worker` processes across Windows/Linux/macOS (retaining standalone `#[path]` integration test compilation; `<= 600` LOC).
  - `cms/crates/opendash-server/src/dev_mode/service.rs`, `cms/crates/opendash-server/src/dev_mode/types.rs`, `cms/crates/opendash-server/src/dev_mode/tests/tests.rs` — Relocate `validate_startup_guards` to `types.rs` with 4th `BindMode` parameter and update all `5` test call sites.
  - `cms/crates/opendash-server/src/app_origin.rs`, `cms/crates/opendash-server/src/app_setup.rs`, `cms/crates/opendash-server/src/app.rs` — Pass `BindMode`, enforce loopback-only `/api/health` scope for `expected_host` under `ContainerProxy`, update `ExpectedListenerOrigin`, and replace redundant `SitePaths::from_env()` calls with `state.coordinator.paths()`.
  - `cms/crates/opendash-server/src/routes/public_csp.rs`, `cms/crates/opendash-server/src/routes/redirects/{mod.rs,csv.rs,rules.rs}` — Ignore `x-forwarded-proto` when `trusted_public_origin` or `ContainerProxy` is active.
  - `cms/crates/opendash-server/src/storage/mod.rs` — Export `pub mod upgrade_checks;`.
  - `cms/crates/opendash-server/src/cli.rs`, `cms/crates/opendash-server/src/cli_dev.rs`, `cms/crates/opendash-server/src/main.rs` — Global `--site` pre-extraction, early `RuntimeConfigV1` validation before `SiteCoordinator::acquire`, bind `runtime_cfg.bind_addr`, `init`/`doctor`/`healthcheck`/`check` subcommands, dynamic `env!("CARGO_PKG_VERSION")` in `cli_dev.rs#L321`, `/admin/` startup banner, and guarded `--open`.
  - `cms/crates/opendash-server/tests/ops.rs` — Register `runtime_bind_test` and `cli_setup_test`.
- **Create (Deployers, Containers, Release Scripts & Docs):**
  - `cms/deploy/QUICKSTART.md`, `cms/deploy/opendash@.service`, `cms/deploy/Caddyfile.example`, `cms/deploy/get-opendash.sh`, `cms/deploy/install.ps1`
  - `cms/deploy/docker/{Dockerfile,.dockerignore,compose.yml,.env.example,Caddyfile,compose.local.yml}`
  - `cms/scripts/bump-version.py`, `cms/scripts/test-deploy-scripts.py`
  - `docs/operations/self-hosting.md`
- **Modify (Deploy, Scripts, CI & Docs):**
  - `.gitattributes`
  - `cms/deploy/{install-linux.sh,opendash.service,README.md}`
  - `cms/scripts/{build-release-linux.sh,package-release.py,verify-release-artifact.py,run-tests.py}`
  - `.github/workflows/{release.yml,release-validation.yml}`
  - `README.md`, `docs/README.md`, `docs/contracts/M8_OPERATIONS_RELEASE.md`, `docs/designs/SITEMAP.md`
  - `cms/examples/themes/opendashcms-theme/patterns/download-self-host.json`, `cms/fixtures/opendashcms-site/docs.json`

---

### Slice S01: Guarded Container Bind, Scoped Loopback `expected_host`, Origin Hardening & Smart `SitePaths`

- **Dependencies:** None
- **File Ownership:**
  - `cms/crates/opendash-server/src/config.rs`
  - `cms/crates/opendash-server/src/paths.rs`
  - `cms/crates/opendash-server/src/paths_resolve.rs` *(new)*
  - `cms/crates/opendash-server/src/operations_worker_process.rs`
  - `cms/crates/opendash-server/src/dev_mode/{service.rs,types.rs,tests/tests.rs}`
  - `cms/crates/opendash-server/src/{app.rs,app_origin.rs,app_setup.rs}`
  - `cms/crates/opendash-server/src/routes/{public_csp.rs,redirects/{mod.rs,csv.rs,rules.rs}}`
  - `cms/crates/opendash-server/src/main.rs` *(early config validation, `bind_addr`, `expected_listener_host`, `paths.themes_dir()`)*
  - `cms/scripts/run-tests.py` *(map `paths_resolve.rs` -> `{"ops"}`)*
  - `cms/crates/opendash-server/tests/ops.rs` & `cms/crates/opendash-server/tests/ops/runtime_bind_test.rs` *(new)*
- **Acceptance Criteria:**
  - `PortableRuntimeConfigV1` in `opendash-core` remains untouched (`listen_ip` strictly `127.0.0.1 | ::1`).
  - `OPENDASH_BIND_ADDR=0.0.0.0` (or `::`) exits non-zero **before** creating `site.lock` or opening SQLite when `trusted_public_origin` is missing or plain non-loopback `http://`, and succeeds with `https://...` or exact-host `http://localhost|127.0.0.1|[::1]` (validated via `url::Url`).
  - Under `ContainerProxy`, non-loopback requests with `Host: 127.0.0.1:<port>` or `Origin: http://127.0.0.1:<port>` are rejected across `/auth/*`, `/admin`, and `/api/admin/*`; loopback `GET /api/health` succeeds while raw IP `Host` scans return `400`; `x-forwarded-proto` is ignored in `public_csp.rs` and `redirects/` when `trusted_public_origin` or `ContainerProxy` is set.
  - `dev_mode::validate_startup_guards` enforces `BindMode::ContainerProxy` checks and all `5` tests in `dev_mode/tests/tests.rs` pass; `cli_site_root_override()` propagates unconditionally to child `--operations-worker` & `--plugin-worker` processes across OSes; `SitePaths` guards shared binary install dirs while keeping Cargo/portable fallbacks.
  - All modified/new `.rs` files remain `<= 600` LOC (and `app.rs <= 883` baseline) with zero new `unsafe` blocks; `runtime_bind_test` passes.
- **Rollback:** `git revert` S01 commit; zero SQLite migrations or schema changes.

### Slice S02: Onboarding, Upgrade-Preflight & Ops CLI (`init`, `doctor`, `healthcheck`, `check migration|db-compat`, `serve --site/--port/--open`)

- **Dependencies:** S01
- **File Ownership:**
  - `cms/crates/opendash-server/src/storage/mod.rs`
  - `cms/crates/opendash-server/src/storage/upgrade_checks.rs` *(new)*
  - `cms/crates/opendash-server/src/cli_setup/{mod.rs,doctor.rs,probe.rs,upgrade_checks.rs}` *(new modular directory)*
  - `cms/crates/opendash-server/src/{cli.rs,cli_dev.rs,main.rs}`
  - `cms/scripts/run-tests.py` *(map `cli_setup.rs` and `storage/upgrade_checks.rs` -> `{"ops"}`)*
  - `cms/crates/opendash-server/tests/ops.rs` & `cms/crates/opendash-server/tests/ops/cli_setup_test.rs` *(new)*
- **Acceptance Criteria:**
  - Global `--site` / `--site-root` works identically before OR after subcommands (`--site <dir> doctor`, `doctor --site <dir>`, `--site <dir> check config`, `--check-config --site <dir>`) and `--check-config` / `doctor` on non-existent dirs never create `database/`, `runtime/`, or `opendash.sqlite`.
  - `opendash init` scaffolds private dirs and validated `config/site.json` without creating `opendash.sqlite`; `opendash doctor [--json]` emits the exact JSON schema and returns exit `0` right after `init` (reporting `"warn"` for absent DB and stopped server); `opendash healthcheck [--json]` handles `::1`/`OPENDASH_BIND_ADDR`, `set_read_timeout`/`set_write_timeout`, `64 KiB` cap, and chunked framing cleanly.
  - `opendash check migration --db <temp_copy>` rejects missing/dir/symlink/live DB paths and validates forward migrations on an isolated copy; `opendash check db-compat --manifest <manifest.json>` reads `(version, success)` from `_sqlx_migrations` read-only via `storage/upgrade_checks.rs`, parses leading numeric version prefixes from `migration_checksums` keys in `<manifest.json>` (without comparing SQLx SHA-384 against SQL-file SHA-256), and fails closed when applied versions exceed the target manifest.
  - `opendash serve --site <dir> --port <u16> [--open]` rejects unknown flags, prints `/admin/` startup banner (with `Setup` line when `is_setup_required` is true), and restricts `--open` to pure local loopback mode.
  - All modified/new `.rs` files remain `<= 600` LOC with zero SQL outside `storage/`; `cli_setup_test` and `cli_dev_test` pass.
- **Rollback:** `git revert` S02 commit; existing `--dev` flags and subcommands remain unaffected.

### Slice S03: Linux VPS 1-Command Installer, Multi-Site `systemd`, Caddy/Nginx & Windows Installer

- **Dependencies:** S01, S02
- **File Ownership:**
  - `.gitattributes` *(enforce LF line endings on `.sh`, `.service`, `Caddyfile*`, `cms/deploy/docker/*`)*
  - `cms/deploy/{QUICKSTART.md,opendash@.service,Caddyfile.example,get-opendash.sh,install.ps1}` *(new)*
  - `cms/deploy/{install-linux.sh,opendash.service,README.md}`
  - `cms/scripts/test-deploy-scripts.py` *(new)*
- **Acceptance Criteria:**
  - `opendash.service` and `opendash@.service` enforce `UMask=0077`, `RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX`, and private filesystem sandboxing.
  - `Caddyfile.example` enforces `max_size 4100MiB` (`> 4,297,064,448` bytes), `Host {host}`, `flush_interval -1`, `response_header_timeout 300s`.
  - `install-linux.sh` remains backward-compatible with `--bundle-dir --version`, handles `--site`, `--domain`, `--port`, `--external-db-dir` (`OPENDASH_DB_PATH` + systemd `ReadWritePaths` drop-in), `--proxy caddy|nginx|none` (verifying `/etc/caddy/Caddyfile` `import /etc/caddy/sites-enabled/*.caddy` + `caddy validate`), `--enable-service` + `opendash healthcheck`, `--upgrade` (`--confirm-backup` + `.env`-loaded `--check-config` + stop services + copy-first `check migration`), and `--rollback <ver>` (exempt from `--bundle-dir`/`--version`, gated fail-closed by `check db-compat`).
  - `get-opendash.sh` passes `sh -n`, handles piped-stdin safely, validates `--repo`/`tag`/filenames strictly, verifies exact 64-hex SHA-256 against `SHA256SUMS.txt` fail-closed, and dispatches `--cli-only` vs Linux VPS modes.
  - `install.ps1` passes PowerShell parser validation, sets TLS 1.2 + `-UseBasicParsing`, avoids `$PSScriptRoot` (`irm | iex`), verifies SHA-256 fail-closed, extracts `opendash.exe` + `QUICKSTART.md`, and handles User `PATH`.
  - `python cms/scripts/test-deploy-scripts.py --self-test` passes offline on Windows and Linux.
- **Rollback:** `git revert` S03 commit; original offline `install-linux.sh` behavior preserved.

### Slice S04: Docker Distroless Image, Compose Stacks & Multi-Platform + GHCR Release Pipeline

- **Dependencies:** S01, S02, S03
- **File Ownership:**
  - `cms/deploy/docker/{Dockerfile,.dockerignore,compose.yml,.env.example,Caddyfile,compose.local.yml}` *(new)*
  - `cms/scripts/{build-release-linux.sh,package-release.py,verify-release-artifact.py}`
  - `cms/scripts/bump-version.py` *(new)*
  - `cms/crates/opendash-core/src/plugin/tests/hook_tests.rs`
  - `cms/crates/opendash-server/src/cli_dev.rs` *(dynamic `env!("CARGO_PKG_VERSION")` at line 321)*
  - `.github/workflows/{release.yml,release-validation.yml}`
- **Acceptance Criteria:**
  - `package-release.py --self-test`, `verify-release-artifact.py --self-test`, and `bump-version.py --self-test` all exit `0`; `package-release.py` bundles `QUICKSTART.md`, generates `release-index.json`, and hashes all 5 archives + 7 helper/index files (12 entries) in `SHA256SUMS.txt`; `bump-version.py` + `hook_tests.rs` + `cli_dev.rs` pass simulated version bump cleanly offline.
  - `cms/deploy/docker/Dockerfile` builds `distroless/static-debian12:nonroot` using `FROM --platform=$BUILDPLATFORM` + `HEALTHCHECK CMD ["/usr/local/bin/opendash", "healthcheck"]`; `compose.yml` exposes only Caddy ports `80`/`443` while `docker/Caddyfile` enforces `4100MiB`, and `compose.local.yml` binds `127.0.0.1:18766`.
  - `.github/workflows/release.yml` extracts Linux binaries from tarball artifacts in `publish-docker` (zero artifact glob collision), smoke-tests `linux/amd64` with `--load` (both fail-closed origin rejection and live `healthcheck`), runs `publish` after `publish-docker`, verifies all `12` `SHA256SUMS.txt` entries, and publishes `ghcr.io/<owner>/opendash-cms` + GitHub Release assets only on tag push or `publish=true`.
  - `.github/workflows/release-validation.yml` validates deploy scripts, `bump-version`, and container smoke check on PRs touching release/deploy paths.
- **Rollback:** `git revert` S04 commit; does not publish tags or touch live releases until Owner pushes a tag.

### Slice S05: Self-Hosting Runbook, M8 D07/D08 Amendment Note, `/download` Fixture Sync & Tier-1 Verification

- **Dependencies:** S01, S02, S03, S04
- **File Ownership:**
  - `docs/operations/self-hosting.md` *(new)*
  - `docs/README.md`, `README.md`, `docs/contracts/M8_OPERATIONS_RELEASE.md`, `docs/designs/SITEMAP.md`
  - `cms/examples/themes/opendashcms-theme/patterns/download-self-host.json`, `cms/fixtures/opendashcms-site/docs.json`
- **Acceptance Criteria:**
  - `docs/operations/self-hosting.md` documents end-to-end setup, upgrade, backup, restore, and rollback for Linux VPS, Docker Compose, and macOS/Windows CLI using relative Markdown links.
  - `M8_OPERATIONS_RELEASE.md` records the scoped Container Proxy Bind Amendment (`OPENDASH_BIND_ADDR`) and copy-first multi-site upgrade automation clearly without weakening existing invariants.
  - Official website fixture (`download-self-host.json` & `docs.json`) reflects the 1-command install experience and new CLI flags (`opendash init`, `opendash serve --open`).
  - Full Tier-1 verification passes and compact drift check records zero unresolved discrepancies prior to PR submission.
- **Rollback:** `git revert` S05 commit.

---

### Verification Plan

1. **Prerequisites in fresh worktrees (`RustEmbed` embeds `cms/admin/dist/` at compile time):**
   - Build Admin assets before Rust checks/tests if `cms/admin/dist/` is not yet present:
     `npm --prefix cms/admin ci && npm --prefix cms/admin run build`
2. **Tier 0 (between intermediate Slices `S01`..`S04` — compile check only):**
   - `python3 cms/scripts/run-tests.py --check` (`python` on Windows)
3. **Tier 1 (single batch after completing `S01`..`S05`, before Step 6 Owner report):**
   - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
   - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
   - `python3 .agents/scripts/check-agent-artifacts.py`
   - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
   - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-core`
   - `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test ops -- runtime_bind cli_setup cli_dev runtime_config_and_proxy`
   - `python3 cms/scripts/package-release.py --self-test`
   - `python3 cms/scripts/verify-release-artifact.py --self-test`
   - `python3 cms/scripts/bump-version.py --self-test`
   - `python3 cms/scripts/test-deploy-scripts.py --self-test`
   - `python3 cms/scripts/run-tests.py --changed`
   - `git diff --check`
   - **Native Linux / Docker Verification:** Verified via `.github/workflows/release-validation.yml` (`ubuntu-24.04` static musl build + `verify-release-artifact.py` + Docker distroless `--load` smoke check) and local Windows/available runtime checks; any environment unavailable locally (e.g., native Linux `systemd` / Docker Desktop if stopped) is explicitly reported as `NOT RUN` with exact scope.
4. **Tier 2 (release batch):**
   - `python3 cms/scripts/run-tests.py --group all --release` runs during release batch verification or on explicit Owner request (not per-PR).
