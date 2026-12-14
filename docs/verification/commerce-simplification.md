# Commerce Simplification verification

2026-12-14 · [Approved design](../designs/commerce-simplification.md) · [Theme guide](../operations/commerce-simplification.md)

Baseline `f5a440d2`. Application code `d89dfc7c`. Follow-up `5ab96f8f` only isolates a deliberate 404 in a browser test. Test correction `9d4802f8` distinguishes a malformed directory from a valid read-only path. Browser test extension `4f9a6abe` covers profile recovery, quotas, revocation and rejected style writes. macOS x86_64, Rust 1.99.1, Node 24.22.3. All sites were disposable, with synthetic products and customers, using the feature debug binary. No production service or shared demo was changed.

## Build and automation

- Tier 0 passed for the Admin and file writer changes. The first Rust preflight needed the ignored Admin assets. Existing dist was used for the preflight only. The final Admin bundle was rebuilt before the binary.
- `python3 cms/scripts/check-tier1-fast.py` passed all 15 checks, including strict translations, format and governance. Admin typecheck, Vite build and debug binary build passed. Vite reported large chunks. Rust emitted compiler warnings and a future incompatibility notice for proc-macro-error2.
- Eight Node checks passed across test-studio-commerce, test-studio-commerce-styles and test-theme-readiness.

### Rust test selection

The first four groups selected by `python3 cms/scripts/run-tests.py --changed` passed (290 + 83 + 262 + 28). The initial integration run stopped when a new test expected 422 for a path outside the theme package allowlist. The corrected test requires 400 for that invalid path, 422 for otherwise valid read-only files and no partial writes. No runtime path checks were relaxed.

A direct nextest rerun omitted the repository runner's temporary path normalization and fast test environment. Three Builder starts timed out in parallel and passed individually. Some i18n servers rejected the macOS /var symlink. That direct run was interrupted. Use the project runner for the integration selection.

The project runner passed the full affected integration selection with `python3 cms/scripts/run-tests.py --group theme,builder,i18n,ops,commerce --no-unit`. Its five test binaries match the integration command from the changed plan. All 182 selected integration tests passed, including the corrected test. Combined results across the five groups were 845 passed and 211 skipped by nextest (194 + 16 + 1). Counts exclude repeated probes.

## Browser checks

| Command under cms/scripts with the isolated --binary | Result |
| --- | --- |
| commerce_theme_baseline.py --transactions | Passed. Seven default routes at 1440, 1024, 390 and 320 pixels. Blocked JavaScript, 56 legacy route and viewport combinations, MCP denial and readback, reverse order layout, empty and out-of-order shipping rates, duplicate submission and retry key. |
| commerce_reinstall_e2e.py | Passed. 24 exported files, editable HTML, no Commerce preset, clean install, anonymous preview and activation. |
| theme_admin_readiness_e2e.py --localized | Passed. Admin rejection of obsolete header and reserved writes, localized and shared ZIP layouts, both HTML paths. |
| theme_admin_readiness_e2e.py | Passed. ZIP setup, starter workflow, pagination, stale selection, REST and MCP parity, mobile UI and no Studio layout entry point. |
| commerce_storefront_ux_e2e.py | Passed on Starter and Storefront, including mobile account tabs, focus and overflow checks. |
| commerce_core_e2e.py --transactions | Passed all 18 checks after the denial probe was isolated. Includes synthetic checkout, refunds, signed-in addresses, digital delivery, customer isolation, local VietQR simulation and no unexpected browser errors. |

The negative claim case originally triggered the suite's general console-error check. The revised test requires exactly one POST denial with 404 on its own page. The buyer page retains its zero-error check.

Two synthetic palettes passed with default and legacy layouts. Server records reported 100,000 VND for digital delivery and 130,000 VND including 30,000 shipping for a physical order. Style verification covered six controls, independent settings, discard, disabled Commerce, stale files, 401 recovery, 409, 412, 422, 423, interrupted readback, token limits, clean ZIP install and reset.

## Additional probes and limits

A second local administrator reauthenticated in the same tab after a simulated 401. The new session saw the original saved color and a disabled save button. The previous draft color was absent from both sessionStorage and localStorage.

Local Chromium probes passed for Back and Forward cancellation, explicit route discard, the beforeunload event, a valid full HTML document and rejection of a malformed legacy ZIP. An incomplete full document without integration calls and metadata saved but failed public rendering. Use the full document contract in the guide.

On a separate disposable site the extended digital order scenario uploaded three more files. The Admin API reported zero downloads after GET and exactly one additional use per successful POST. The limits of one and three returned 403 for the next attempt without increasing usage. The unlimited grant delivered five files. A full local refund revoked all grants. A further attempt on the unlimited grant returned 403 and left the count unchanged. A failed profile update preserved the input. The next save showed success and survived reload. No external payment or delivery service was involved.

With the script request held and separately with an HTTP 503, account, lookup and populated checkout kept sensitive fields and submit buttons disabled. Click and Enter caused no writes or navigation. Releasing the delayed script enabled the forms.

Mocked browser responses exercised claim body tokens, session CSRF, a lost response, duplicate submits, binary downloads and redirects. With scripting disabled the form sent a single POST with the synthetic token for file, redirect and denial responses. Mocked delivery does not verify an external provider. Time-based grant expiry remains untested in the browser. The checks do not cover every locale, failure response or browser combination. The script timing and native delivery probes were local extensions to the published suites. The quota, refund and profile probes now run in commerce_core_e2e.py. The expanded conflict checks passed in an isolated rerun of the recover scenario from studio_commerce_styles_e2e.py.

Tier 2 release tests, external payment, real email, deployment, shared-site update and release were not run. D04–D06 remain deferred.
