# Commerce style controls in Studio — R12

[Approved design](../designs/commerce-style-tokens.md) · 2026-12-14 · macOS 15.8.2 Intel, Rust 1.99.1, Node 24.22.3

## Scope and repeatability

Code and final test fixtures at `1eee6323`, based on `03ff92cf`. The selected Rust run started at `8b6a5bb8`. Rust sources and built-in templates were unchanged throughout verification. Changes after the initial run were confined to one Admin reload guard and tests. Use a separate checkout with installed Admin dependencies and a Python environment with Playwright Chromium. The scripts create temporary sites on private ports.

```sh
python3 cms/scripts/check-tier1-fast.py
npm --prefix cms/admin run build
node --test cms/admin/scripts/test-studio-*.mjs cms/admin/scripts/test-admin-navigation.mjs
cargo build --locked --manifest-path cms/Cargo.toml --bin opendash
python3 cms/scripts/run-tests.py --changed
python3 cms/scripts/commerce_theme_baseline.py --context --binary cms/target/debug/opendash
python3 cms/scripts/commerce_theme_baseline.py --transactions --binary cms/target/debug/opendash
git diff --check
```

## Results

- PASS Tier 0 checks at both checkpoints. PASS 15/15 fast gates, including strict i18n, plans and formatting. PASS Admin production build and 63/63 Studio and navigation tests. Rechecked standards, translations, Admin build and affected browser checks after fixing the reload guard.
- PASS 830 selected Rust tests across five Nextest commands (287 + 82 + 253 + 28 + 180), with 209 skipped across those commands.
- PASS Chromium context and transactions. The first R12 run exposed a reload guard using cached disabled state. Reload now checks the current source again. The stale rollback probe checks HTTP 412 and reads the protected file back because this response may be plain text. The full transaction rerun passed.
- PASS Studio edits on two fresh forks with identical transaction sources. Verified computed foregrounds, backgrounds and radii on product cards, cart and checkout at 390 and 1280 px. Checked both default templates and matching composed documents. Reopened the first theme, applied and reset a site override and checked its original colors.
- PASS eight R12 guest COD orders across two themes × two layouts × two product types. Each valid submit produced one order. Invalid form submission produced none. Each digital order cost 100,000 VND. Each physical order cost 130,000 VND including 30,000 VND shipping. Order lookup and masking passed. The original R11 layouts and free shipping cases still passed.
- PASS combined budget of 1,000, rejection of 1,001 with unchanged ETag, safe restore, six individual keys and reset in Core, Runtime and None modes. Installed one ZIP on a clean site with independently seeded product data and checked saved values and rendered card styles.
- PASS additional local probes comparing the unconfigured card, cart and checkout against the main debug binary in all three modes. Isolated browser mocks covered alias values, custom value replacement, reset, stale responses, owner change, read-only files, 409/412/423 and a lost PUT response with read-only reconciliation. Inspected Studio at 390 and 1280 px. The extra probes were local and are outside the two checked-in commands.

## Limits and recovery

Saving edits the active folder theme directly across locales. A sample illustrates theme defaults, and custom CSS or site overrides may change the live result. Unsaved recovery is in memory and does not survive a full browser reload. A concurrent settings update after preflight can make a saved file inactive. Check file status before retrying. Only restore an earlier manifest with the exact ETag from the write being undone. If the file changed, reconcile deliberately. If a later site override takes the merged set over budget, rendering keeps the theme defaults and skips the invalid merged set.

NOT RUN Tier 2 release tests, live payment providers and desktop browser matrices on other operating systems. No existing demo data, published themes or Skills releases were changed.
