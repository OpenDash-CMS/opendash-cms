# Dynamic Data Binding verification

2026-12-15 · [Approved design](../designs/dynamic-data-binding-master-plan.md) · [Field contract](../contracts/UNIFIED_FIELD_SCHEMA.md#linked-term-fields-and-accordion)

CMS baseline `a372e4e9`. The review decisions are recorded at `a548276b`. S01 is `0a525c5c`, S02 is `8fc8204e`, and Studio, discovery and browser coverage span `0c8b5358` through `3a839488`. Approval covers F09 and F11a. The private migration requires a separate merge decision.

## Reproduction and results

- Tier 0 passed after S01 and S02. The branch was synchronized with main before Tier 1.
- Tier 1 static checks passed individually. The initial run passed 14 of 15 checks. Sorting a test module declaration fixed the remaining `cargo fmt --all --check` failure. The format check passed on rerun. Standards, strict i18n and diff checks passed again after the Studio correction.
- Admin typecheck and production build passed. All 61 selected Studio and Builder tests passed. Build output includes an existing large chunk warning.
- All 1,144 selected Rust cases passed across the original run and targeted reruns. The five library runs passed 290 + 10 + 83 + 415 + 36 tests. The 310 integration cases required recovery. The initial `run-tests.py --changed` invocation stopped after 129 passes and a connection refusal at `/auth/setup` in the Blueprint ZIP rollback test. Builder, content and i18n accounted for 109 completed cases. Running the remaining ten binaries with two workers and fail-fast disabled passed 200 of 201, including the ZIP case. The Blueprint dry-run case hit the same setup connection issue. Both Blueprint cases passed in a separate single-worker run with an isolated temporary site and template cache on the same build. Neither aggregate command had a clean exit. The 62 skipped or filtered cases across the original selections are excluded from the total.
- The locked debug server built successfully. The browser fixture used a fresh site directory, ephemeral browser contexts and a separate port. Run the following from the repository root with Playwright, Chrome and a debug binary built against the current Admin bundle.

```sh
python3 cms/scripts/dynamic_data_binding_e2e.py --binary "$CARGO_TARGET_DIR/debug/opendash" --artifacts "$ARTIFACTS"
```

Chrome passed on a post and a product using distinct taxonomies. The test checks public HTML, the Studio preview, the selected category, desktop and narrow post views, keyboard handling, escaping and link attributes. It also verifies the Editor source list, hidden private fields, manual questions after a source switch, undo and redo, saved keys during a discovery failure, and distinct diagnostics for a removed field and an empty Repeater. A term edit removed the questions on the next conditional GET. REST and MCP returned the same Accordion schema and matching errors for an invalid Blueprint dry run.

A stronger Inspector assertion caught a disabled saved option on generic single templates. The server already returned the real sample type. Studio now consumes it and tests require the selected options to be enabled.

## Cost and scope

The scale fixture uses a second Repeater with 50 rows and a 1,220-character answer default. It exercises about 63 kB of projected data while respecting the 16 KiB term request limit. Chrome verified 100 items in 50 separate groups. Opening a second item only closed its own sibling. In a separate debug run, median guest request time over five warm requests was 936 ms with one Accordion and 1,008 ms with 50. Process RSS snapshots were 125,768 and 129,208 KiB. A Rust test build ran concurrently. These are local observations, unsuitable for a production latency target.

A separate LLDB run on the same debug binary counted source-line hits between the start and finish of each guest GET. Breakpoints in `E/storage/public_content/linked_term_fields.rs` covered the three query calls (199, 234, 240), attached group decoding (270), stored term JSON parsing (120) and the projection size serialization (277). These counts apply only to F09 work. The timing run used no breakpoints.

| Request | Added SELECTs | Group decodes | Term parses | Size serializations |
| --- | ---: | ---: | ---: | ---: |
| Single with one linked category and 1 Accordion | 3 | 1 | 1 | 1 |
| Same entry with 50 Accordions | 3 | 1 | 1 | 1 |
| Single without any linked term | 0 | 0 | 0 | 0 |
| Index | 0 | 0 | 0 | 0 |

## File plan and drift

Paths below use the prefixes defined in [amendment B](../designs/dynamic-data-binding-master-plan.md#edit-b).

- `E/content_render/theme_context.rs` adds public fields once. Ordinary serialization skips the shared internal binding, so the loop and cache serializers stay unchanged.
- `E/storage/content/{attached_groups,mod}.rs` exposes the existing decoder internally. `E/field_hydrate/{media_and_links,mod}.rs` shares link policy. `E/storage/builder/context_and_lists/media_hydration.rs` skips dormant children during render planning.
- `A/api/builder.ts`, `A/studio/useStudioMode1DataLoader.ts` and `A/studio/StudioWorkspace.tsx` pass the resolved preview type through the existing client. `A/builder/document/types_and_tree.ts` and `A/studio/StudioBlockTree.tsx` keep generated children out of editing.
- `E/page/blocks_accordion.rs` and `E/page/blocks_runtime.rs` reuse the existing nonce generator for independent groups at each part insertion. Template security primitives remain unchanged.
- `E/storage/public_content/tests/m5_public_context_tests/{linked_term_fields,mod}.rs` uses real transaction fixtures, including a two-connection WAL revocation test. `cms/crates/opendash-server/tests/builder/interactive_blocks_test.rs` uses the existing Builder catalog. The HTTP fixture covers both transports.
- `cms/contracts/core-catalog.json`, `cms/l10n/opendash.pot` and `cms/scripts/check-i18n-inventory.json` reflect the updated manifest, translatable UI and metadata.

## Limits

The selected suites cover private children, malformed rows, first-term selection, defaults, 0/1/50/51 rows, oversized input and output, and concurrent field revocation. The complete locale and membership change matrix, every aggregate budget boundary, out-of-order network responses, and every combination of nested forms, media and repeated parts have no dedicated end-to-end run. Tier 2 release tests and the private site migration remain pending. No release, database migration or customer data is included.
