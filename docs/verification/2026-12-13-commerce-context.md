# Commerce context and transaction layouts

Scope: [T04, T09, Commerce S04–S05](../designs/commerce-context.md). Implementation evidence only. The full production P0 gate remains open.

## Reproduction

Run from the feature checkout with the Playwright Chromium environment and a locally built debug binary. The scripts provision and remove isolated test sites. Do not target a working shop.

```sh
python3 cms/scripts/commerce_theme_baseline.py --binary cms/target/debug/opendash --context --attributes --transactions
python3 cms/scripts/commerce_core_e2e.py --binary cms/target/debug/opendash --transactions
python3 cms/scripts/commerce_reinstall_e2e.py --binary cms/target/debug/opendash
```

## Observed results

- Debug storefront, Intel macOS, code through 07f7b2cc. Test extensions through e747e36a. Admin typecheck and production build, 7 component and 20 Studio UX tests passed. Tier 1 static checks passed after registering Vietnamese strings.
- Two storefront forks via HTTP MCP. Seven transaction routes at 1440×900, 768×1024, 390×844 and 320×640 each passed status, cache header and overflow checks. Readback matched the generated layouts. An invalid checkout batch failed without changing the previous document. Mobile touch checkout with reversed component order passed after an invalid coupon. Separate COD checkout succeeded on the first layout.
- 17 Commerce browser checks passed including VietQR, order lookup, address prefill, digital file access, another authenticated buyer denied access, and Commerce off/on. Browser console checks apply to the tested flows only.
- Product card controls remained independent across two cards. A separate run with S03 attributes verified red to blue, cotton, fallback text and discount visibility. Signed-in, guest and signed-in reads of the same page returned only the expected branch with no-store and no ETag.
- Exported 30 synthetic theme files through MCP, installed on a fresh CMS, validated and activated. The claim preview omitted a synthetic URL token. Admin checkout preset creation, reordering, saving and reopening passed.
- Setup, token minting and teardown use a local test harness. Theme file handoff uses remote requests. No live theme or customer data was used.

## Limits

- [Historical S01 measurements](2026-12-12-commerce-theme-baseline.md) reported 492761 bytes of external scripts. This run reported 497395 bytes, up 4634 bytes across the intervening changes. Median responseStart for Home, shop and product was 252.7, 201.7 and 221.3 ms during concurrent compilation. The prior binary and workload differ, so these numbers cannot isolate the cost of this PR. SQL counts and an idle-machine performance comparison remain NOT RUN.
- Editing uses the Admin theme code editor, route presets and sibling ordering. Localized JSON files must be included explicitly on export. There is no independent canvas or database override workflow for transaction layouts. The template shell check verifies a single insertion point and rejects common unsafe placements. It cannot prove final visibility under arbitrary CSS or scripts.
- Preview is anonymous with an empty cart. Filled checkout, authenticated and receipt states require a separate test session. The tests do not certify all keyboard, focus, network interruption, mixed cart or expiry cases on both layouts. Tier 2 release suite NOT RUN.
