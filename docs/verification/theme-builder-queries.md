# Builder editing policies and contextual lists

2026-12-13 · **Implemented** · [R08–R09 design](../designs/theme-builder-queries.md)

Base `6692b991`. CMS implementation `ae86f16f`, transport coverage `6eac18fe`, catalog assertion through `c0d4e98e`. Tests used synthetic data on disposable sites with separate roots, databases and dynamic ports. No migration or distribution release.

## Checks

- Intermediate Rust checks and Admin typecheck passed. The production Admin build passed with a chunk size warning. All 65 selected Node tests passed across Studio, Builder, mixed body and contextual lists.
- The first static run detected a 603-line file. The final run of `python3 cms/scripts/check-tier1-fast.py` passed all 15 checks after shortening the file. Strict i18n and generated catalog checks include 99 blocks.
- Rust regression checks first exposed stale 98-block assertions and two test callers missing the creation authority argument. A focused engine test also exposed an invalid one-character marker ID in the fixture. These were corrected without relaxing validation.
- The full Rust selection contained 1,185 runnable tests and 4 ignored tests. The first Builder HTTP run expected 60 active Core blocks without Commerce. The updated assertion for 61 and core/term-list passed in a focused run. A subsequent `run-tests.py --changed` reached 911 passes before the token fixture could not connect during setup. An isolated cold bootstrap took about 21 seconds against a roughly 20-second readiness loop.
- With a prewarmed test database, nextest reran the remaining groups including i18n, ops, plugin, SEO, media, theme and template security. Of 300 tests, 297 passed including the token case. The render hook footer assertion, plugin template HTTP response and JS runtime time limit failed under concurrent load. All three passed on a sequential nextest rerun with unchanged checks and time limits. These groups overlap. No single uninterrupted green run of the entire selection is claimed.
- `cms/scripts/theme_builder_queries_e2e.py` used real REST, MCP, browser and public requests. All seven groups passed on the final test binary (SHA-256 `885a05295bf231952377bc6c7c0daab79b8ad8d454b8c581fa5d95095045a4c0`). Checks included anonymous and Editor denial, new Admin Blueprint creation versus API rejection, policy-only writes, rejected combined writes, stale saves, undo, reload, unlock, revision rollback, entry and template-part reset, and matching Studio preview and public results across two entries and two taxonomy archives. Returning to the first target checked for stale results.
- `cms/scripts/blueprint_builder_contract_e2e.py` passed on the feature debug build. It checked REST, Admin JSON and ZIP, CLI, HTTP MCP, stdio, offline seed, compensation and a public heading after import.
- A separate SQLite trace replayed the exact directory statement on a migrated temporary database. Ordered selections of 1, 24 and 1 terms issued one statement per call and preserved order. This measurement covers the directory statement alone.
- A separate disposable Blueprint check imported two logical term references through a manual directory in reverse alphabetical order. Dry run, apply and the public order passed.
- Studio's read-only discovery client recognized REST and MCP audit and starter operations on the isolated binary. The same client read the Builder schema and the two block schemas through MCP. A live Studio configuration check against the older shared host reported no missing skill files and required authenticated discovery. The live host was left unchanged.

## Review and limits

The single-entry scope uses the globally unique entry ID, with locale and queried type supplied to the resolver separately. The implementation shares checks across the entry write and Blueprint preflight paths. Transport tests live in the Chrome fixture. Bulk reset has no fenced fallback, so a protected override requires individual reset with source and version checks. New fields require live schema discovery. An older strict host may reject them.

Browser coverage includes keyboard and tree state, with drag availability checked through the rendered control. No full pointer drag matrix, exhaustive provider combinations, explicit event counting, production rollout or Tier 2 release suite. Studio clients using an earlier shared binary must continue discovering capabilities on that host.
