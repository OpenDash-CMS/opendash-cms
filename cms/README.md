# OpenDash CMS Blueprint (`cms/`)

Start with [installation and the clean source build](../README.md). Use the [engineering index](../docs/README.md) for internal design records.

## System Overview

`cms/` contains the development source code, database migrations, plugin SDKs, reference examples, deployment templates, and verification tooling for OpenDash CMS — a single-binary Rust (`1.99.1`) + SQLite CMS built with Axum, MiniJinja, Wasmi (`=2.0.0`), and an embedded React 18 + TypeScript + Tailwind CSS Admin UI (`rust-embed`). Technical architecture, contracts, and EGM Design Specs live at [`../docs/README.md`](../docs/README.md); workspace run instructions live at [`../README.md`](../README.md).

## Local Interface & Invariants

- **Workspace manifest ([`Cargo.toml`](Cargo.toml)):** `resolver = "3"` with 7 workspace members: `crates/opendash-core`, `crates/opendash-embedded-assets`, `crates/opendash-migrations`, `crates/opendash-template-sec`, `crates/opendash-engine`, `crates/opendash-server`, and `crates/opendash-plugin-sdk`.
- **Pinned toolchain & dependencies ([`rust-toolchain.toml`](rust-toolchain.toml), `Cargo.lock`, `admin/package-lock.json`):** Rust `1.99.1` (`minimal` profile); pinned crates include `axum =0.8.9`, `boa_engine =0.22.0`, `sqlx =0.9.1`, `minijinja =3.0.5`, `wasmi =2.0.0`, `wat =1.263.0`, `image =0.25.10`, `age =0.13.0`, `argon2 =0.5.3`, `lettre =0.11.26`, `reqwest =0.12.12`, `rust-embed =8.6.0`, `tokio =1.54.1`, `jiff =1.0.2`, `zip =9.3.0`.
- **Build invariants:** Builds and tests must pass with `--locked` (Cargo) and `npm ci` (Node lockfiles); React Admin output builds into `admin/dist/` before embedding into `opendash-embedded-assets`.

## Subdirectories & System Boundaries

### Rust Crates
- `crates/opendash-core`: [`./crates/opendash-core/README.md`](./crates/opendash-core/README.md) — Pure-Rust domain types across 38 submodules (`src/lib.rs`), validators, redirects/CSV helpers, Builder AST/codec, declarative block schema, RichText sanitizer, icons, and backup contracts.
- `crates/opendash-embedded-assets`: [`./crates/opendash-embedded-assets/README.md`](./crates/opendash-embedded-assets/README.md) — Leaf crate bundling `cms/admin/dist/` (`rust-embed` + `debug-embed`), compiled `.mo` translations (`vi.mo`, `opendash-starter-vi.mo`, `opendash-storefront-{vi,en}.mo`), built-in 87 core blocks, pre-installed `opendash-starter` (`v3.0.0`) & `opendash-storefront` (`v1.1.0`) theme assets, `error_codes.json`, and `opendash.pot`.
- `crates/opendash-migrations`: [`./crates/opendash-migrations/README.md`](./crates/opendash-migrations/README.md) — Leaf crate isolating `sqlx::migrate!("../../migrations")` behind `migrator()`.
- `crates/opendash-template-sec`: [`./crates/opendash-template-sec/README.md`](./crates/opendash-template-sec/README.md) — Pure MiniJinja template validation/rendering (`template_sec/`, Trusted policy) and HTML5 document normalization (`document/`), free of SQLite, Axum, Tokio, Wasmi, Reqwest, and OS I/O.
- `crates/opendash-engine`: [`./crates/opendash-engine/README.md`](./crates/opendash-engine/README.md) — Core CMS engine orchestrating `SiteCoordinator`, `SitePaths`, `AppState`, media/SMTP/backup/restore, [`src/storage/README.md`](./crates/opendash-engine/src/storage/README.md) (100% of `sqlx::query*`/`sqlx::raw_sql`), and [`src/plugin/README.md`](./crates/opendash-engine/src/plugin/README.md) (`--plugin-worker` Wasmi + Boa JS sandbox and DNS-pinned SSRF egress).
- `crates/opendash-plugin-sdk`: [`./crates/opendash-plugin-sdk/README.md`](./crates/opendash-plugin-sdk/README.md) — Guest-side Rust SDK targeting `opendash_v1` ABI v1/v1.1 with `export_plugin!`, typed host wrappers, and native `MockHost`.
- `crates/opendash-server`: [`./crates/opendash-server/README.md`](./crates/opendash-server/README.md) — Axum HTTP server library (`[lib]` `opendash_server`) + thin single-binary CLI entrypoint (`[[bin]]` `opendash`), raw built-in block/theme manifests, and integration `tests/`.
  - `src/routes/`: [`./crates/opendash-server/src/routes/README.md`](./crates/opendash-server/src/routes/README.md) — Axum HTTP handler modules (auth/RBAC, CSRF, `If-Match`, `AdmittedMutation`; zero direct SQL).

### React Admin (`admin/src/`)
- `admin/src/api`: [`./admin/src/api/README.md`](./admin/src/api/README.md) — Single HTTP transport (`client.ts`) and typed endpoint layer across 44 TypeScript files (`index.ts` + 43 modules).
- `admin/src/shell`: [`./admin/src/shell/README.md`](./admin/src/shell/README.md) — 4-group navigation frame (`AdminShell`: Content, Appearance, Site Tools, System + Dashboard), auth/bootstrap panel, RBAC guards, and hash URL router (`router.ts`).
- `admin/src/studio`: [`./admin/src/studio/README.md`](./admin/src/studio/README.md) — Fullscreen OpenDash Studio workspace combining Mode 1 site customizer/template overrides and Mode 2 entry visual page builder.
- `admin/src/builder`: [`./admin/src/builder/README.md`](./admin/src/builder/README.md) — Unified Recursive AST V1 (`BuilderDocument`) visual builder, schema-driven forms, responsive controls, and sandboxed preview frame.
- `admin/src/features`: [`./admin/src/features/README.md`](./admin/src/features/README.md) — Domain feature panels/workspaces across `features/*` subdirectories (`cloud-library/`, `contact/`, `content/`, `dashboard/`, `editor/`, `media/`, `operations/`, `patterns/`, `plugins/`, `themes/`, `updates/`, etc.).
- `admin/src/components`: [`./admin/src/components/README.md`](./admin/src/components/README.md) — Reusable Tailwind + React 18 UI, form, and locale-tab primitives.
- `admin/src/i18n`: [`./admin/src/i18n/README.md`](./admin/src/i18n/README.md) — GNU Gettext (`.pot`/`.po`/`.mo`) site-wide i18n provider (`__`, `_x`, `_n`, `_nx`) backed by `cms/l10n/` (`opendash.pot`, `vi.po`, `error_codes.json`) and `Intl` formatters.

### Database, SDK, Packages, Tooling & Deployment
- `migrations/`: [`./migrations/README.md`](./migrations/README.md) — 2 V1 SQLite migrations ([`0001_v1_baseline.sql`](migrations/0001_v1_baseline.sql), consolidating `0001`–`0086`, and [`0002_commerce_wave3_wishlist_flash_sales.sql`](migrations/0002_commerce_wave3_wishlist_flash_sales.sql)).
- `l10n/`: Canonical Gettext catalog (`opendash.pot`), Vietnamese translation (`vi.po`), and `error_codes.json` compiled into `opendash-embedded-assets`.
- `packages/`: Distributable developer packages — [`./packages/opendash-sdk/README.md`](./packages/opendash-sdk/README.md) (`@opendash/sdk` TypeScript types & offline JS test harness) and [OpenDash Skills](https://github.com/OpenDash-CMS/opendash-skills) (separate repository).
- `sdk/`: [`./sdk/README.md`](./sdk/README.md) — Canonical JS type contract (`sdk/js/opendash.d.ts`) for `globalThis.od.*` and Rust WASM ABI reference (`crates/opendash-plugin-sdk`).
- `scripts/`: [`./scripts/README.md`](./scripts/README.md) — Build, grouped fast test, worktree, architecture/plan/i18n gate, CodeGraph, Cloud Library, Update Feed, benchmark, and live-browser E2E scripts.
- `deploy/`: [`./deploy/README.md`](./deploy/README.md) — Linux installer, hardened `systemd` unit, Caddy/Nginx reverse-proxy templates, and Docker Distroless bundle.

### Examples & Fixtures
- `examples/plugins/plugin-js-example`: Minimal JS plugin example (`Boa =0.22.0` runtime) with Gettext `.pot`/`.po`.
- `examples/plugins/rust-seo-plugin`: [`./examples/plugins/rust-seo-plugin/README.md`](./examples/plugins/rust-seo-plugin/README.md) — Standalone Rust WASM plugin example (`manifest_schema: 4`) with `MockHost` tests.
- `examples/plugins/vietqr-webhook-plugin`: [`./examples/plugins/vietqr-webhook-plugin/README.md`](./examples/plugins/vietqr-webhook-plugin/README.md) — Signed VietQR IPN JavaScript example (`manifest_schema: 4`) using `od.commerce.*`.
- `examples/themes/theme-js-starter`: [`./examples/themes/theme-js-starter/README.md`](./examples/themes/theme-js-starter/README.md) — Theme Format V1 example with server-side `functions.js`.
- `fixtures/`: [`./fixtures/README.md`](./fixtures/README.md) — Baseline SQLite upgrade fixture (`baseline_0001.sqlite`), [`./fixtures/storefront-demo/README.md`](./fixtures/storefront-demo/README.md) (`SiteBlueprintV1`), and [`./fixtures/m7/README.md`](./fixtures/m7/README.md) (`video-avc-aac.mp4`) *(website corpus moved to `OpenDash-CMS/opendashcms-website`; Cloud Template catalog moved to `OpenDash-CMS/opendash-templates`; legacy `starter-blog` fixture retired to Git history)*.

**Local development:** Default `python3 dev.py` launches a blank site at the repository root pre-installed with built-in `opendash-starter` (`v3.0.0`, active) and `opendash-storefront` (`v1.1.0`, inactive) on port `18767`. Live-main is Owner-managed; see the [runbook](../docs/operations/live-main-demo.md).

## Global Invariants

- **Strict layering:** `opendash-core` stays pure Rust without I/O, HTTP, SQL, or Wasm; `opendash-template-sec` stays free of SQLite/HTTP/Tokio/Wasmi/OS I/O; 100% of production `sqlx::query*`/`sqlx::raw_sql` statements reside in `opendash-engine/src/storage/` (`0%` in `opendash-server/src/`); all authenticated HTTP mutations enforce `require_*_with_csrf` and `AdmittedMutation`.
- **Single frontend HTTP boundary:** Every `fetch` in `admin/src/` goes through `admin/src/api/client.ts` with `X-CSRF-Token`, `If-Match` concurrency checks, and in-memory draft preservation on `401`/`412`.
- **Runtime data separation (`SitePaths`):** Source code under `cms/` never stores website runtime data (`database/`, `themes/<slug>/`, `plugins/<slug>/`, `uploads/YYYY/MM/`, `backups/`, `config/site.json`, `languages/`, `runtime/`); smoke/E2E harnesses isolate via `OPENDASH_SITE_ROOT`.

## Global Side Effects

- Compiling and testing writes build outputs into gitignored paths (`cms/target/`, `cms/admin/dist/`, `cms/admin/node_modules/`).
- Running the `opendash` server opens the SQLite WAL database, acquires a single-instance site lockfile, writes staged files under `SitePaths`, and spawns isolated `--plugin-worker` / `--operations-worker` child processes.

## System Verification

- Run: `python3 cms/scripts/check-tier1-fast.py`
- Run: `node cms/scripts/check-i18n.mjs --strict && npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build`
- Run: `cargo fmt --manifest-path cms/Cargo.toml --all --check && python3 cms/scripts/run-tests.py --changed` (pre-release full suite: `python3 cms/scripts/run-tests.py --group all --release`)
- E2E browser suites live under [`cms/scripts/e2e/`](scripts/e2e/README.md) (`python3 cms/scripts/run-e2e.py --list`).

## Theme contracts and operator checks

The CMS owns [core-catalog.json](contracts/core-catalog.json). Regenerate it after schema changes with
`cargo run --locked --manifest-path cms/Cargo.toml -p opendash-core --example theme_catalog -- --write` from the repository root. Review the diff and run the same command with `--check`. Keep skill edits in OpenDash Skills. A pinned snapshot can lag main. Discover actual site capabilities before writing.

For the following optional browser tests, use a trusted, reviewed checkout of OpenDash Skills containing `skills/` and `packages/`. The path points at the checkout root. Supply an existing debug binary and an isolated test environment. Scripts from the selected checkout or ZIP execute locally.

```sh
python3 cms/scripts/e2e/ecosystem/remote_website_builder_e2e.py --binary "$CMS_BINARY" --skills-repo "$SKILLS_REPO"
python3 cms/scripts/e2e/studio/core_blocks_v3_and_studio_route_e2e.py --binary "$CMS_BINARY" --visual-qa --skills-repo "$SKILLS_REPO"
python3 cms/scripts/e2e/themes/remote_theme_e2e.py --binary "$CMS_BINARY" --skills-repo "$SKILLS_REPO"
# Alternatively, with an independently verified ZIP and no Skills checkout
python3 cms/scripts/e2e/themes/remote_theme_e2e.py --binary "$CMS_BINARY" --kit "$ZIP" --sha256 "$SHA256"
```
