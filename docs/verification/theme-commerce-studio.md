# Responsive grids and Commerce layouts in Studio

2026-12-13 · **Implemented** · [R10–R11 design](../designs/theme-commerce-studio.md)

Baseline `4f8386d4`. Grid renderer `63585682`, editor `41e2143e`, browser coverage `23c7f296`, recovery and source checks `e4f346d4`, tree alignment `c3a81524`, final dialog status `428c7409` and padded grid probe `0c80b76b`. macOS 15.8.2 x86_64, Rust 1.99.1 and Node 24.22.3. The worktree debug executable had SHA-256 `371367c46a60d95d4c26e3d30b1eb7d8894752cc1d9a3caf3fbc6fb5d4fb4901`. Debug serves the Admin build from this worktree. All orders and accounts belonged to synthetic sites on dynamic loopback ports.

## Automated checks

- Intermediate Rust workspace checks passed. TypeScript typecheck and the production Admin bundle passed. Vite warned about bundle sizes.
- All 15 Tier 1 static checks passed on `23c7f296`. Rechecked standards, strict localization and Admin build after the final UI changes. The Studio and navigation selection passed 59 tests including nine Commerce tests. Those compare all seven required component sets to Core and check unique IDs, static props, depth, conditional source selection and recovery identity.
- `python3 cms/scripts/run-tests.py --changed` passed in 1725.8 seconds. Core 285, Template Security 82, Engine 253, Server 28 and five integration binaries 180. All 828 selected tests passed. Nextest reported 209 skipped across those commands. The Rust sources were unchanged from the start of this run. Subsequent Admin and browser changes were checked separately.

## Browser evidence

All three browser scripts ran against the same executable with different site directories. Initial starts exceeded the shared launch helper's 15 seconds. A local runner repeated only the readiness probe, for up to 90 seconds. The final three site starts took 17.34–20.92 seconds. No change to the checked-in timeout, browser assertions or application behavior.

- `cms/scripts/core_blocks_v3_and_studio_route_e2e.py --fallback-fixture` used a published treatment archive with Commerce off. The saved archive reopened with zero mobile gap. The padded case retained a measured 14 px inset. The public page and Studio preview showed the filtered grid, a scalar grid and an extreme grid together.
- `cms/scripts/commerce_theme_baseline.py --context` checked the product page, preview, saved values, grid, row and slider, cart submission, design token changes and MCP reset. For both suites the preview used the API HTML in a same-origin iframe. The probes measured actual first-row counts, tracks, gaps, card widths and grid overflow at 320, 390, 767, 768, 1023, 1024 and 1440 px. With six requested columns and a 64 px gap, a single card left one track at 288 px available width and six at 1120 px. An isolated Chromium probe of the two CSS rules also matched the expected counts in 528 cases.
- `cms/scripts/commerce_theme_baseline.py --transactions` checked two folder themes, seven routes and four widths per theme, invalid layout rejection, a reversed checkout and invalid coupon. Opened, edited, saved and reopened all seven layouts via Studio, including single-component routes. Confirmed the shared checkout stayed unchanged after a localized save. Verified a concurrent locale file, a conflicting ETag and recovery after expired authentication. The disabled, unavailable and expired settings responses were injected with Playwright. File reads, writes and reauthentication used the local CMS.
- Submitted physical and digital guest orders after increasing quantity and modifying visible client amounts. Each persisted total was 100000 minor units for two items at 50000 each with zero shipping charge. The lookup returned the expected order and masked data. Guest account access did not show the order. Opened the Vietnamese interface. A repeat caught a transient read-only notice during verification. The final run passed after separating that notice from the pending state.
- A separate browser harness with mocked file and settings responses exercised account changes, reset, late replies, read-only mode and a Commerce toggle after preflight. A Vietnamese browser check on a separate CMS site exercised multi-node grouping, shortcut isolation, cancel, discard and reopen.

## Implementation notes

The scoped review found two file mapping differences. The product list adds its own CSS class in blocks_commerce/product_list.rs so other grids keep the original rules. The shared blocks_archive.rs utility function is unchanged. App.tsx clears the isolated Commerce draft on confirmed Studio discard and on a full reset, including resets that remount Studio.

## Operational limits

The editor is for existing JSON files on editable folder themes. Selection follows the active preview locale, then the shared file. Saving writes the theme source directly and may affect visitors immediately. A theme update can replace that file. Preflight cannot freeze theme or Commerce state through the file write. A changed source or uncertain verification is reported separately. Recovery stays in memory and cannot survive a browser reload. The diagram contains labels only. Styling, prices, account data and transaction behavior come from the storefront.

No database migration, production or shared demo change, Skills release or new API. Tier 2, a cross-platform browser matrix and live payment providers were not run.
