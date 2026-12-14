# Core-first authoring and Theme Options verification

2026-12-14 · [Approved scope](../designs/theme-core-first.md) · [Transaction pages](../operations/commerce-simplification.md)

CMS baseline `8169506f`, implementation `e193b6f7`. Skills candidate [800158a](https://github.com/OpenDash-CMS/opendash-skills/pull/6). The private workflow and acceptance evidence stay outside the public repositories.

## Admin and transactions

- Workspace cargo check, Admin TypeScript and production build passed. All 15 Tier 1 static gates passed, including strict translation inventory and formatting. No exception inventory changes were required.
- Twelve Node tests passed across the Studio Commerce, installed styles, readiness and theme operations suites. Coverage includes editor draft isolation across owners, stale sessions, explicit clearing and retirement of the separate style editor.
- Chromium on a disposable server passed `commerce_theme_baseline.py --transactions`. The options tab sent no theme manifest requests. The ordinary options fixture retained input after a cancelled leave, a simulated 401 and a simulated 412, then discarded and saved as expected. A separate browser check exercised editable Theme Functions, discard and a theme with no settings.
- The transaction run covered four responsive widths, two existing legacy layouts, default routes, customer flows, two palettes, site precedence, the merged token limit, a fresh ZIP installation, independent key rendering and reset in three CSS modes. Prices and server-calculated totals remained consistent. The fixture seeds installed tokens through conditional file writes.

## Rust selection

`python3 cms/scripts/run-tests.py --changed` selected i18n and ops. All 471 selected tests passed, including 290 Core tests, 87 Engine tests, 11 server unit tests and 83 integration tests. Filters excluded 402 additional tests from the unit binaries.

## Skills and private Studio

The Skills contract, 22 unit tests, 4 checker self-tests and a Python 3.11 local bundle build passed. The distribution inventory includes the new reference. No source repin or publication. CI for the candidate passed on Ubuntu and Windows.

The private Studio suite passed 59 tests, including broken responsive tabs, incomplete or stale runtime coverage, exact option references, path checks and redaction. The selected local checkout recognized a reviewed Core block that the earlier list missed. Offline validity still requires live context and editor verification.

## Private pilot and limitations

- Compared the active sources and overrides on the existing shared main server. Removal of the dedicated style form was verified separately on a disposable branch build. No deployment or modification of the shared binary.
- Compared 14 URLs at two widths. Checked public links, form destinations, layout, image responses and script errors. Standard Studio QA passed 14 route checks and 12 read-only transaction checks. Previewed edits to three parts using the Admin API and confirmed no override was created. Existing overrides retained their documents and versions.
- Retained media fields for conditionally included parts. A media reference in a part reached solely through a conditional template call was insufficient for public access in the pilot. Keep the public file request in the verification matrix. Do not broaden media permissions to work around it.
- The architecture review still requires human disposition of retained options, scripted interactions, HTML wrappers and custom blocks. No save to inherited live parts, production rollout, clean import of the revised private package, release build or Tier 2 run.
