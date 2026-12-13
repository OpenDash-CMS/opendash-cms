# Plugin icon and remote discovery verification — R15, R16

2026-12-14 · [Approved design](../designs/theme-plugin-icons-and-discovery.md) · [CMS draft #778](https://github.com/OpenDash-CMS/opendash-cms/pull/778) · [Skills draft #4](https://github.com/OpenDash-CMS/opendash-skills/pull/4)

## Scope

- CMS baseline `ceeafaa6`. S01 raw manifest checks and provider selection at `3fafc761`, S02 rendering and delivery at `003d8d2e`, S03 picker and browser coverage at `a23ae4f0`. Localized validation diagnostics at `45c0bbcf`. Additional byte budget tests and typed MiniJinja fixture at `2dab796d`.
- Skills source `13be6a4`. Studio CLI `859a94a` tested locally alongside pre-existing local changes. No Studio push, main rebuild, deployment or release.
- Catalog SHA-256 `080b6e4516408ddba8f98f744c813202ff398bd2356b24c6325adae81a119f64` matches both repositories. The existing Skills catalog pin stays at `c0d4e98e`. Plugin icons are discovered from the host.

## Consumer contracts

- Skills check_contract, 18 unit tests and two sync self-tests passed. The CMS and Skills sync_contract comparison passed.
- Studio passed 48 tests on temporary fixtures. The local theme kit check with the reviewed Skills checkout reported no missing files or issues. Without a token it reported discovery_required.
- Fixtures cover unsupported and partial results, provider identity, repeated and invalid cursors, a bounded page loop, folder drift, ambiguous revision joins, policy inheritance, observed counts and invalid reference joins.

## Shared site

The existing local Studio listener was left running on the main debug binary. Unauthenticated OpenAPI and theme-list requests returned 401. MCP tools/list returned 403. No API token was available for the site. Authenticated R15 support there remains unverified until main contains these changes and a credentialed discovery run is available. No real project, customer or Panel data was modified.

## Runtime checks

- The feature Admin typecheck, build and locked debug server build passed. No shared service was pointed at the feature binary. Both browser suites used temporary sites and dynamically allocated loopback ports.
- `plugin_icons_e2e.py` passed ZIP and directory validation, two owners with the same local name, an explicit theme winner, a focus race, selection and draft save, entry publication, direct template and part rendering, preview fallback, disable, update, uninstall and reinstall. Exact-name and revision checks agreed over REST, HTTP MCP and stdio MCP, including 403, 404 and 409.
- `icon_library_e2e.py` passed authorization, draft isolation, labels and paging, saved artwork across theme switches, the 320 px layout and browser error checks.
- A separate disposable site ran an authenticated static audit and paginated discovery using both consumers. REST and HTTP MCP agreed on a single folder revision with 199 Core, 2 theme and 1 plugin icons. Both clients reported complete inventory coverage on that fixture. This check exercised synthetic data only.
- The exporter check and byte comparison passed independently after an aggregate catalog check returned nonzero. Initial strict localization findings were resolved by registering English and Vietnamese diagnostics. An initial test compile needed a MiniJinja context instead of a JSON value.

## Reproduce

Use a feature checkout with Admin dependencies, Playwright and Chromium installed.

```sh
npm --prefix cms/admin run typecheck
npm --prefix cms/admin run build
python3 cms/scripts/check-tier1-fast.py
cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server --bin opendash
python3 cms/scripts/run-tests.py --changed
cargo nextest run --manifest-path cms/Cargo.toml --locked -p opendash-engine --lib plugin_icon_snapshot storage::plugin::icons
python3 cms/scripts/icon_library_e2e.py --binary cms/target/debug/opendash
python3 cms/scripts/plugin_icons_e2e.py --binary cms/target/debug/opendash
```

## Test scope

The final Tier 1 static run passed all 15 checks. At `2dab796d`, `python3 cms/scripts/run-tests.py --changed` ran the workspace selection across 22 test binaries. All 1197 executed tests passed, with four skipped by the runner. The scoped Engine run passed three tests on `b854bae6`, including the new 100-block test added after the broader Rust run was started. That fixture selects 256 icons from 16 owners, checks one prepared statement, drops its temporary provider table, then reuses the same geometry across 100 block renders. A new snapshot fails without that table. The separate nonce test checks pointer identity in helper batches. These are behavior checks, not a latency benchmark.

Skills CI passed on Ubuntu, Windows and the pinned CMS source. No Tier 2 release run, live shared-site authentication, Panel deployment or distribution.
