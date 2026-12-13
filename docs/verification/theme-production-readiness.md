# Theme production readiness, first delivery

2026-12-13 · **Implemented** · [Approved scope](../designs/theme-production-readiness-master-plan.md)

This record covers R01, R02, R03 and R07. Other roadmap items are still planned. The checks used Intel macOS, rustc 1.99.1, Node 24.22.3, SQLite 3.51.3, Chrome via Playwright, disposable site roots, dynamic ports and synthetic content. No customer site, release or live rollout was involved.

## Revisions and results

- **PASS** on `04ab80b3` against `225d303c`. `python3 cms/scripts/run-tests.py --changed --base origin/main` selected 22 Rust test binaries. 1,177 tests passed, 4 skipped. This included remote media and form placeholders, Builder validation, Commerce and restoration coverage.
- **PASS** after integrating `e4b59925` at `4a167c38`. `npm --prefix cms/admin run build` and `cargo build --locked --manifest-path cms/Cargo.toml -p opendash-server --bin opendash` rebuilt the embedded Admin. Vite reported large bundles. Rust emitted warnings including a future compatibility warning for proc-macro-error2. There were no changes to Rust source, Cargo inputs or migrations since the Rust suite. The Studio footer retains the updated explanations for disabled links and uses the saved Builder metadata instead of a second route lookup.
- **PASS** on the integrated Admin. `node cms/admin/scripts/test-mixed-body-editor.mjs` passed 10/10 and `node cms/admin/scripts/test-studio-lifecycle.mjs` passed 6/6. Tests include legacy recovery, stale metadata, a failed refresh and navigation during a request.
- **PASS** on the Engine test binary. Filters `compiled_schema_budget source_media reading_settings_reclaims` selected 6 tests. The server-only filter selected zero tests and was excluded. Schema usage was 490 objects, 5,988 bytes for the largest statement and 196,597 bytes total. The synthetic shared graph generated 65,536 root-node pairs in 169 ms on the last run. This measurement excludes SQL and HTTP.
- **PASS** on the integrated branch. `python3 cms/scripts/check-tier1-fast.py` completed all 15 static checks.

## End-to-end evidence

Test scripts are recorded at `1a8f8209`. The debug application was built from `4a167c38`. Run each script from `cms/scripts/` with `--binary <debug-opendash>` and an isolated `--artifacts <folder>`, except for the fallback fixture which takes `--binary <debug-opendash> --fallback-fixture`.

| Check | Outcome |
| --- | --- |
| `blueprint_builder_contract_e2e.py` | PASS. Compared duplicate IDs, a multiline heading and restricted HTML across REST, Admin JSON, ZIP, CLI, HTTP MCP and stdio. REST and HTTP MCP checks include dry run and apply. Tested scoped and unscoped overrides, a foreign region, missing scope, stale tokens and offline seed. |
| Activation recovery in the same script | PASS. A temporary SQLite trigger rejected the entry insert after activation. The previous theme and digest returned, the selection version advanced twice, public access to the old image was restored and no entry remained. Reapplying the selected theme, opening the imported page, saving in Builder and reading it as a guest succeeded. |
| `theme_source_media_e2e.py --upgrade-from <pre-0086-debug-opendash>` | PASS. On one disposable site the old binary returned 404 on both image paths. Upgrade and a second startup returned 200 on both before any save or login. A separate fresh site exercised inactive, active, masked, reset, switched and reactivated states with cached validators on both routes. |
| `studio_template_regions_e2e.py` | PASS on five targets. Edited the header, footer, single, index and archive. Checked preview, save, reopen, reset and public output, plus stale writes and same-version isolation when changing themes. |
| `tinymce_editor_e2e.py` | PASS on three editor round trips. Checked the saved Studio link and target page, marker integrity and recovery after 401 and 412. |
| `studio_tailwind_and_blueprint_import_e2e.py` | PASS on the synthetic fallback fixture. |

## Drift and limits

- The locale view joins the current projection to enabled site locales. The underlying template graph is locale-neutral. This avoids duplicating nodes and makes changes to enabled locales immediately visible.
- Preflight validates structure, typed media, form placeholders, patterns and prospective block availability. Some dynamic database references in a batch that also seeds dependencies or changes provider configuration get their full check only in the write transaction. A successful dry run can still be followed by a failed apply. Recovery is conditional on the exact selection and version. A successful compensation can advance the version and the intermediate theme may be briefly visible.
- Computed and conditional part calls alone cannot grant anonymous access. The server logs skipped calls. A dedicated warning for remote authors remains open.
- **NOT RUN**. Full concurrent activation and compensation fault matrix, every provider and locale combination, a complete independent theme portability audit, Tier 2 release tests, Windows and Linux browser coverage. These results do not certify the remaining roadmap.
