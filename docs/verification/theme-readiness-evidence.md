# Theme editability and installation evidence — R13, R14

[Approved design](../designs/theme-readiness-evidence.md) · [R12 baseline](commerce-style-tokens.md) · 2026-12-14

## Reproduce on an isolated checkout

Use the debug binary from the feature checkout. The Python commands need Python 3.11 or newer, Playwright and local Chrome. Choose a private directory outside Git for `$OUT`. Each run creates fresh local sites and uses dynamic loopback ports. No supplied site, credentials, remote server or external theme is required.

```sh
python3 cms/scripts/check-tier1-fast.py
cargo build --locked --manifest-path cms/Cargo.toml --bin opendash
python3 cms/scripts/run-tests.py --changed
cargo nextest run --manifest-path cms/Cargo.toml --locked -p opendash-engine --lib storage::theme::audit
BIN=cms/target/debug/opendash
python3 cms/scripts/theme_portability_e2e.py --binary "$BIN" --artifacts "$OUT/portable"
for run in first second
do
  python3 cms/scripts/theme_lifecycle_e2e.py --binary "$BIN" --artifacts "$OUT/$run" || exit 1
done
cmp "$OUT/first/lifecycle-evidence.json" "$OUT/second/lifecycle-evidence.json"
python3 cms/scripts/theme_lifecycle_e2e.py --binary "$BIN" --artifacts "$OUT/negative" --fail-after-upgrade
# The last command must exit 1 with forced_failure at upgrade.
```

## Interpreting the checks

- The report budget counts the complete compact JSON value. Pretty printing and MCP framing can make messages larger. The inventory can report a local fixed reference after a portable logical key has already resolved. Inspect the source and the stored copy separately.
- The synthetic packages come from the shipped starter. A and B share an ID. C keeps the required `od_content()` call but removes the Builder region. D has a different package ID. The negative case for C requires a successful clean install, followed by a separate update that leaves the exact saved override in storage and produces `override.stale`. A malformed archive would not exercise this behavior.
- Checks compare selected theme, runtime digest and generation, relevant package files, stored edits and public HTML on independent temporary roots. Rollback uploads A again with the current generation. It restores the shipped files and advances the generation. It cannot recover unexported edits to package files.
- The runner uses Playwright request contexts. These checks do not measure visual fidelity, exercise every browser interaction or certify a customer theme. The static operation always reports install, reinstall and browser as `not_run`. Skills distribution, private Studio integration, live sites and Tier 2 are outside this verification.

## Findings during verification

The initial restart probe read the auxiliary AST table directly. Startup deliberately migrates ordinary imported documents into the entry body and removes the auxiliary rows. R13 now scans marked bodies when no stored AST remains, including mixed editor content, using the selected catalog and the same budget. R14 reads the effective document from Builder and checks the list's reference path in the audit. The portability suite independently verifies equivalent reports across that storage transition without recreating the missing row.

The initial C package lacked the required content call. The corrected fixture removes only the Builder region. The negative test for labels also uses the full URL as a sentinel because the old hostname alone matched a legitimate diagnostic code.

## Local verification on macOS Intel

- R13 and R14 code and probes at `8e4ea37d`, extending R12 at `4abd6592`. Shared main and its binary were left alone.
- The fast Tier 1 suite passed 15/15 at `d86ce451`. Subsequent scoped checks include standards, rustfmt and diff checks. R12 Admin results are unchanged. No additional Admin build was required.
- The six targeted Rust audit tests passed on the final Engine, including exact row and compact byte limits, detection of an error beyond the diagnostic prefix, aliases, protected ancestors and opaque providers.
- The portability exercise passed on two disposable sites. CLI, REST and HTTP and stdio MCP agreed. Checks include source, overrides, missing media, untrusted labels, nested group and repeater fields, inherited locks, a malformed target key, active and inactive coverage, and equivalent reports from the unified entry body.
- The forced failure exited with code 1 after four passing stages. The runner recorded the injected upgrade failure and nine subsequent checks as blocked. This is independent of expected rejections on the successful path.
- Both full runs passed 14/14 checks with byte-identical evidence. The stale package, source token and record version returned 412 independently. The wrong package returned 409. None changed the selected package or owner snapshot. C installed on a clean site and produced the expected stale diagnostic for the preserved edit on another site.
- Generation advanced from 1 to 2 to 3 across A, B and A. Restart retained generation 3 and the A runtime digest. The product reference still resolved to the local product through Builder, and the unchanged site retained its initial state.
- The selected Rust run started at `d86ce451` and passed 834 tests across five commands with 209 skipped by selection. It overlapped the scoped corrections. The final audit code was checked again with the six targeted tests and both E2E suites above. The 834 count is not a fresh full-suite run on the final commit.

### Local fixture fingerprints

These SHA-256 values identify the test inputs on this checkout. The runtime digest describes the installed files separately from the ZIP hash.

| Input | SHA-256 |
|---|---|
| Debug binary | `3ad4f95715276b404a1dd8e2e075f226a4d2b4e8a9449dc5f6d793a7a1d31c51` |
| A | `22a59564ea997600ef7b284463c5dfa9f1eba29505db24f60f5b396cb6021e22` |
| B | `facddcbea92bd725c8deaec9c832d2398d4d4c9e928f31ab94ad6904a8d362d0` |
| C | `a9b09025ff6b8bb76e1d27065221be0c62a5db8f3baad81c248885c8f42d5075` |
| D | `e67edc160d41d75620980de9d063fff61111fb978097ade9c1e475741ede906d` |
