# Theme Admin readiness and paged audit

2026-12-14 · [Approved design](../designs/theme-admin-readiness.md) · [Skills draft #5](https://github.com/OpenDash-CMS/opendash-skills/pull/5)

## Scope

CMS baseline `d3a3afab`. Engine and transport `05e85b5b`, Admin `7db1f40a`, Commerce `79ba564c`, tests, translations and page navigation through `e9078cb9`. Public example `200efa5` and local client `06cf5d0` use per-transport discovery. No change to the catalog pin, migration, shared binary or release.

## Operator checks

1. Open **Appearance → Themes** and use **Check theme** on the intended revision. Only the active theme includes site documents. The check reads saved state. Inspect the diagnostics and skipped checks even for a passing static result. Use **Continue** when automatic paging pauses.
2. In **Install new theme**, choose a ZIP. Activation is optional and changes the live site. After activation, choose **Add sample content**, select a separate Blueprint V1 JSON file and preview it. Confirm only the intended creations. An expired or stale preview requires another review. A sample import failure preserves the installed theme.
3. In **Studio → Templates → Commerce layouts**, choose a missing route on a writable active theme with Commerce enabled. Review the affected languages and path. Discard to leave the disk unchanged. Saving can immediately change storefront rendering. Existing HTML remains on disk when explicitly superseded by JSON.

## Evidence

- The Admin production build and 16 Node tests passed. Fixtures include 513 blocks, 126 references and a parent and child on opposite sides of a page boundary.
- The Skills kit contract, two sync self-tests, 20 Skills tests and 50 local client tests passed. The clients reported identical coverage for 875 blocks across 39 targets on a temporary server.
- Chromium exercised ZIP upload, an inactive audit, activation, starter preview and apply. Changed revision, digest, selection version and omitted selection binding were rejected. REST and both HTTP and stdio MCP returned identical V2 pages. A tail-only entry change invalidated an earlier cursor. Mobile Admin at 390 px traversed earlier and later pages. V1 remains the default without `inventory_page`.
- A separate synthetic debug run used 20,875 blocks across 239 targets. Of five concurrent first-page requests, two succeeded in 7.68–7.70 seconds and three returned 429 within 20 ms. A concurrent Blueprint write completed in 0.574 seconds. A later scan succeeded in 7.35 seconds. These are local end-to-end measurements with other builds running. They do not isolate lock duration or predict production throughput.

## Limits

Each page recomputes the snapshot. The 500-block threshold now limits one page in V2. Legacy V1 remains bounded. A page can also stop at 200 targets, 500 references or the 512 KiB response budget. Clients pause after 8 pages or 4 MiB. A 32 MiB or 2,000-document scan cutoff is still incomplete even after the final page. Static audit cannot confirm rendering or installation.

## Reproduction

Run these checks against a feature binary and an environment with Chromium and Python Playwright. All three scripts allocate temporary sites.

```sh
python3 cms/scripts/theme_admin_readiness_e2e.py --binary cms/target/debug/opendash
python3 cms/scripts/theme_admin_readiness_e2e.py --binary cms/target/debug/opendash --localized
python3 cms/scripts/theme_portability_e2e.py --binary cms/target/debug/opendash --artifacts "$TMPDIR/portable"
python3 cms/scripts/commerce_theme_baseline.py --binary cms/target/debug/opendash --transactions
```

The first test initially hit Playwright's five-second assertion timeout while a debug audit was running. A 60-second browser assertion budget allowed the test to complete. Server limits were unchanged. The shared setup was then extracted for the localized run.

- Created, saved and reopened all seven default layouts on a writable installed folder, discarded an unsaved cart and rejected stale or duplicate creation attempts. A saved layout invalidated the previous audit cursor.
- The Vietnamese 390 px run checked the audit action and the cart diagram. The server rejected stale locale and disabled Commerce requests, required HTML acknowledgement and preserved custom HTML across shared and localized JSON creation.
- The two-site portability test passed reference remapping, conflicts, permissions, existing data preservation, V1 parity, stored and unified documents, missing media and invalid overrides.
- The transaction scenario exercised two stores, 56 browser cases, invalid checkout, stale file edits, language precedence, session recovery, physical and digital totals, guest access and order tracking.

A separate Chromium probe injected an activation 412, shortened the preview lifetime to two seconds and injected a starter 409. Explicit retries worked. Changing the selected file discarded its preview. Two clicks in one event loop sent one apply request.

A separate ZIP supplied custom HTML on all seven routes, alternating between `commerce/` and `templates/commerce/`. The English 1440 px flow requested an additional confirmation, saved each JSON layout and preserved the original HTML bytes on readback.

With both audit slots occupied on a 20,875-block site the third request received 429. After closing both clients, a request sent 400 ms later succeeded in 6.23 seconds. In another run an audit took 8.19 seconds and a concurrent theme file creation returned 201 after 13.53 seconds including validation, write and reload. The measurement does not isolate the package lock.

The complete cross product of every layout, locale, viewport and session-expiry state was not run. No shared demo, production site, Tier 2 release run or release publication was part of this check.

## Local verification totals

On Intel macOS 15.8.2 with Rust 1.99.1 and Node 24.22.3, `python3 cms/scripts/check-tier1-fast.py` passed 15/15 after classifying the new i18n boundaries. `python3 cms/scripts/run-tests.py --changed` selected the full workspace. Nextest passed 1,201 tests across 22 binaries, with 4 skipped. Admin typecheck, production build, feature E2E, localized E2E, two-site portability and the full Commerce transaction scenario passed. Final documentation edits were checked separately.
