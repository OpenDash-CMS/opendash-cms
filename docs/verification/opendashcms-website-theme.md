# OpenDash CMS Official Website Theme (`opendashcms.com`) — Feature Verification

- **Date:** 2026-12-04
- **Author / Implementer:** Orion (`feat/opendashcms-theme`)
- **Status:** Implemented (feature-worktree checks verified; awaiting Owner review & PR merge)
- **Baseline:** `origin/main@6126d3f9a`
- **Checkpoints on Branch:** Design `ae7260b8f` / `9e0e6e8ce`, S01 `ea836faf6`, S02 `ce07f0ff2`, S03 `a04ddfe1a`, S04 `a78d88c89`, followed by Chromium E2E / locale / LOC remediation and this verification commit.
- **Environment:** macOS (Darwin x86_64), Python 3.13 (system scripts & runner), `.venv-e2e/bin/python3` (Playwright headless Chromium), `opendash 0.1.1` debug binary compiled cleanly via `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server --bin opendash`.
- **Related Docs:** [Design Spec](../designs/opendashcms-website-theme.md) · [Stitch Analysis](../research/2026-12-04-opendashcms-stitch-analysis.md) · [Goldfish Review](../designs/reviews/opendashcms-website-theme/goldfish_review_report.md) · [Theme README](../../cms/examples/themes/opendashcms-theme/README.md) · [Fixture README](../../cms/fixtures/opendashcms-site/README.md)

---

## Delivered Scope & Architectural Boundaries

- **Unified Theme Format V1 (`cms/examples/themes/opendashcms-theme/`, `theme_id: "opendashcms-theme"`, `version: "1.0.0"`):**
  - 15 root templates covering `/`, `/features`, `/docs`, `/docs/<slug>`, `/docs-section/<slug>`, `/showcase`, `/showcase/<slug>`, `/showcase-type/<slug>`, `/blog`, `/<post-slug>`, `search.html`, and `404.html`.
  - 4 page layouts (`default`, `full_width`, `landing`, `canvas`), 13 template parts (`header` and `footer` as Studio Mode 1 `"blocks"` parts; 11 `"html"` context parts with explicit `part_editor` declarations), 11 declarative `block.json` Studio blocks, and 4 reusable Studio patterns (`home_landing`, `features_architecture`, `download_self_host`, `docs_quickstart`).
  - Theme declarations for `doc` (`doc_section`, `doc_meta`) and `showcase_item` (`showcase_category`, `showcase_meta`), 25 public Theme Options, self-hosted Latin/Vietnamese OFL fonts, compiled `vi` Gettext catalog (`opendashcms-theme-vi.{pot,po,mo}`), and 4 progressive ESM modules.
- **Reproducible Website Fixture & Isolated Runner (`cms/fixtures/opendashcms-site/`, `cms/scripts/opendashcms-site.py`, `cms/scripts/opendashcms_site/`):**
  - Deterministic seeding solely via authenticated OpenDash HTTP APIs (`seed`, `inspect`, `serve`), writing runtime credentials strictly to `0600` `seed-meta.json` (excluded from Git/docs), rejecting existing/symlinked roots and port `18766`, defaulting to `18769`.
- **Zero-Modification Guarantees:** `0` SQL migrations, `0` new Rust or npm dependencies, `0` changes to core Rust (`cms/crates/{opendash-core,opendash-server}/src/`) or `cms/admin/src/` or `dev.py` or `opendash-starter-theme`, and main repo directory remained clean at `main`.

---

## Executed Checks

| Check | Command / Scope | Observed Result |
| --- | --- | --- |
| Theme Package Check | `./cms/target/debug/opendash --check-theme cms/examples/themes/opendashcms-theme` | **PASS** (`ok: true`, 15 templates, 13 parts, 4 page_layouts, 4 patterns, 11 blocks, 10 assets, `options_count: 25`; folder == `package_theme()` ZIP parity verified in Rust test) |
| L10n Compile | `./cms/target/debug/opendash --l10n-compile .../opendashcms-theme-vi.po` | **PASS** (`entries: 57`, `ok: true`) |
| Standards & Security | `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test` | **PASS** (`131` CSRF mutation registrations / `131` resolved; boundary & negative regression checks clean) |
| Plans & Artifacts | `python3 cms/scripts/check-plans.py && --self-test`; `python3 .agents/scripts/check-agent-artifacts.py` | **PASS** (`13` fixtures on `--self-test`) |
| Formatting & Diff | `cargo fmt --manifest-path cms/Cargo.toml --all --check`; `git diff --check` | **PASS** (`0` warnings/errors) |
| Runner & LOC Tests | `python3 cms/scripts/test_opendashcms_site_runner.py` | **PASS** (`6/6 OK`; validates port `18766` guard, checksums, symlink rejection, and `<= 600` LOC across new scripts/tests) |
| Theme Browser JS Unit | `node cms/scripts/test_opendashcms_theme_browser.mjs` | **PASS** (Vietnamese TOC slugging, duplicate ID suffixes, safe DOM search builder) |
| Feature Rust Integration | `cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test theme opendashcms_theme` (canonical `TMPDIR`) | **PASS** (`2/2 OK` in `17.82s`: folder/ZIP parity, zero auto-seeding on activation, `doc`/`showcase_item` schema & options, `A -> B -> A` switch preservation, draft canary isolation) |
| Full `tests/theme` Sweep | `RUST_TEST_THREADS=4` run (`95/102` passed) + 1-thread reruns for startup-contended tests (`sample_import_` `2/2`, `theme_functions_dev_e2e` `3/3`, `trusted_js_svg_enqueue` `2/2`, `site_menus_ssr` `1/1` in `10.19s`) with canonical `TMPDIR` | **PASS** across all `102` non-ignored tests across those runs (`1` pre-existing ignored test requiring external `OPENDASH_STARTER_V100_BIN`) |
| Affected `ops` Check | `RUST_TEST_THREADS=1 cargo test ... --test ops media_reconcile::` (canonical `TMPDIR`) | **PASS** (`1/1 OK` in `18.22s`, re-verified after earlier 4-thread contention failure; `33/34` prior `ops` passed before rerun) |
| Determinism Parity | Two fresh seeds `verify-a` & `verify-b` + `inspect` after final pattern/theme edits, then deleted | **PASS** (`semantic_sha256: da36891a4e282596024b041c6c9055184811d851b226170c6ddc9e9759d86a09`; `resources_sha256: e61f1a0f553aef4b6854207a64d92f5532105ae3b8e34762919e614faece260e`; `4` pages, `6+1d` docs, `6+1d` showcase, `5+1d` posts) |
| Playwright Chromium E2E | `.venv-e2e/bin/python3 cms/scripts/opendashcms_site_e2e.py --binary cms/target/debug/opendash` | **PASS** (`status: PASS`, `12` public surfaces, all `6` asset bundles, Docs TOC/Vietnamese+duplicate IDs/Copy/Pager, `Cmd+K` modal `ArrowDown`+`Escape`, anonymous search & `404` canary exclusion, JS-off `<details open>` & `/?s=`, `1440×900` / `1024×768` / `390×844` / `320×700` `0` overflow & mobile drawer, Admin Studio Mode 2 + preview `iframe` + Theme Options `version_badge` update) |

---

## Asset, Font & LOC Budgets

- `assets/style.css`: `19,381` bytes (budget `<= 70 KiB`)
- Combined ESM JS (`site.mjs`, `docs-reader.mjs`, `code-copy.mjs`, `docs-search.mjs`): `17,897` bytes (budget `<= 25 KiB`)
- Packaged `.woff2` fonts (`inter`, `jetbrains-mono`, `space-grotesk`): `211,532` bytes total (budget `<= 500 KiB`)
- Max LOC across new `.rs`, `.py`, and `.mjs` files: `562` LOC (`opendashcms_theme.rs`; budget `<= 600` LOC)

---

## Drift Audit Summary & Adjustments

Compared line-by-line against [opendashcms-website-theme.md](../designs/opendashcms-website-theme.md): **0 Blocker / 0 Major** behavioral or architectural drifts. Adjustments uncovered and resolved during implementation and Chromium verification:

1. **Fresh DB Default Locale Flow:** Fresh OpenDash SQLite DBs boot with `"vi"` default and `multilingual_enabled = false`; both `opendashcms_theme.rs` and `seed.py` enable multilingual cleanly, add/default `"en"`, remove unused `"vi"`, and restore `multilingual_enabled = false` before seeding single-locale English URLs.
2. **E2E Accessibility & Responsive Refinements:**
   - Added boolean `as_hero` prop (`default: false`) to `opendashcms-theme/architecture-schematic` and enabled `"as_hero": true` on `patterns/features-architecture.json` so `/features` renders a semantic `<h1>` while `/` keeps `<h2>`.
   - Added explicit `Escape` keydown listener on `[data-odc-search-modal]` in `assets/docs-search.mjs` so Chromium reliably closes the `<dialog>` when focus is inside `<input type="search">`.
   - Compacted mobile header layout (`<= 768px`, `<= 420px`) in `assets/style.css` so all routes render with `0px` horizontal overflow down to `320px`.
3. **Host Live-Main Separation:** No changes to live-main (`127.0.0.1:18766`) or workspace `main` directory; local preview panel uses dedicated port `18769`.

---

## Known Caveats & `NOT RUN` Scope

- **Pre-existing `run-tests.py --self-test` Baseline Gap:** `origin/main@6126d3f9a` has 5 unrelated `seo_*` tests missing from `GROUPS` (`run-tests.py` additions for `opendashcms-theme` and `opendashcms-site` pass their targeted mapping checks).
- **Pre-existing `opendash pack theme` CLI Caveat:** The generic `opendash pack theme` subcommand packs root `README.md` into archives whereas `parse_theme_zip` rejects root `README.md`; `fixtures.package_theme()` and `opendashcms_theme.rs` omit `README.md` cleanly and pass identical directory/ZIP `--check-theme` validation.
- **`NOT RUN`:** Tier 2 workspace release suite (`python3 cms/scripts/run-tests.py --group all --release`), CI workflows, and Windows/Linux browser checks remain `NOT RUN` (deferred to the release batch per project policy).
