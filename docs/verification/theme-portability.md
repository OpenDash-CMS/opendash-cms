# Theme portability and audit

2026-12-13 · **Implemented** · [R04–R06 design](../designs/theme-portability.md) · [R16 handoff](../designs/theme-portability.md#r16-handoff-for-skills-and-studio)

## Environment and scope

Base `f517e36d` with the Engine and server changes through `0444df95` and the extended fixture at `e87e605c`. Intel macOS 15.8.2, rustc 1.99.1, Node 24.22.3 and Chrome 158 via Playwright. Each new site used synthetic data, a temporary site root and a private loopback port. No migration or Admin UI change. The shared main binary and existing sites were outside feature testing.

## Results

- **PASS** on the intermediate slices. `python3 cms/scripts/run-tests.py --check` checked the Rust code between slices.
- **PASS** on the two-site fixture with the test binary and the dedicated feature debug build. `cms/scripts/theme_portability_e2e.py` imported the same Blueprint onto empty and populated sites after installing a synthetic ZIP. Each site stored its own product IDs in the requested order and resolved the theme options to local product and term IDs. A literal caption was unchanged. The suite checked missing and duplicate targets, a cycle, mixed numeric and logical IDs, product-only Builder errors and shared terms.
- **PASS** for optional content. Installation and activation left the entry count unchanged. Two previews raced on the same input, with one success and one conflict. Edited titles, occupied menu slots and existing taxonomy labels survived. The suite covered restricted credentials, discovery, payload and site changes, replay, duplicate uploads, product reapplication and a forced late failure with cleanup.
- **PASS** for static audit. REST, CLI, HTTP MCP and stdio MCP agreed on the clean fixture. REST, CLI and HTTP MCP agreed on an unresolved reference. The suite checked missing media, a corrupt override with a valid source, inactive-theme coverage and ambiguous legacy revisions. It compared selection, entries, Builder documents and media versions before and after inspection.
- **PASS** on the feature debug build. `cargo build --locked --manifest-path cms/Cargo.toml -p opendash-server --bin opendash` produced SHA-256 `9b0d6dd58ed1b671bf8ce56544e8c601246fdcbc9ad61f7d66f7be86f42bb884`. `blueprint_builder_contract_e2e.py` covered validation across Admin, ZIP, CLI, REST and both MCP transports, Builder open/save, public rendering and compensation. `theme_source_media_e2e.py` covered active and inactive theme media, masking, reset and switching.
- **PASS** on all 15 checks from `python3 cms/scripts/check-tier1-fast.py` after classifying the new API and CLI diagnostics in the i18n inventory.
- The first changed-test run stopped on HTTP 422 instead of 200 in `lifecycle_quick_edit_hooks::s03_metadata_prepare_save_scope_veto_sequential_and_projections` after 852 passes. The same test binary passed that case in isolation without code changes. The retry passed that test and stopped at an obsolete stdio tool count. Commit `a3e8d92b` checks 27 tools and asserts both new schemas, and the updated stdio case passed independently. A direct nextest invocation was canceled because it used the macOS /var symlink for temporary files. The repository wrapper resolves this to the real directory.
- **PASS** on `a3e8d92b` against `f517e36d`. The final `python3 cms/scripts/run-tests.py --changed --base origin/main` ran 1,180 tests across 22 binaries in 768.3 seconds, 1,180 passed, 0 failed and 4 skipped. The selected groups included the Blueprint apply, ZIP import, stdio MCP and OAuth MCP tests.

## Limits

An audit does not execute templates or perform a browser visit, install or reinstall. Its report keeps these checks separate. The tests used Playwright for API calls, without a visual sign-off. The two-site fixture does not replace the R14 upgrade and rollback matrix. The starter fingerprint includes site-wide inventory versions, so unrelated changes may require a fresh preview. No release-profile Tier 2 run, Linux or Windows runtime test, public Skills release or deployment was made.
