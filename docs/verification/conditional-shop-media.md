# Conditional Shop media verification

2026-12-14 · [CMS-23](../designs/conditional-shop-media.md) · baseline `8443b0b0` · tested head `8ed5c021`

## Reproduction and checks

Use disposable site roots and separate ports. The baseline and candidate must be different binaries. The fixture creates its own administrator and synthetic media. It never opens an existing site. The Rust test suite exercises the projection directly, including states rejected by normal installation.

```sh
python3 cms/scripts/check-tier1-fast.py
python3 cms/scripts/run-tests.py --changed
python3 cms/scripts/theme_source_media_e2e.py --binary "$CANDIDATE" --artifacts "$TEMP/ordinary"
python3 cms/scripts/conditional_shop_media_e2e.py --baseline "$BASELINE" --binary "$CANDIDATE" --artifacts "$TEMP/shop"
```

## Scope

The new grant covers direct literal calls to Builder parts in the exact public guard on the page shell. Other branches receive no new access. An HTML or JSON Shop override, even in another locale, disables the extra grant conservatively. A stale path claim can keep a legitimate image unavailable until the claim is removed. Existing public references and deletion pins are independent.

The query plan on a temporary SQLite site used the media and path primary keys, the option key index, the route claim and redirect path indexes and the manual redirect source index. These checks are part of the existing reference query. The plan inspection does not measure production latency.

## Observed results

The final local binary was built from `8ed5c021` on Intel macOS 15.8.2 with Rust 1.99.1 and Node 24.22.3. The unchanged Admin assets came from the matching main build. No site migration or release is part of this change.

| Check | Evidence |
| --- | --- |
| Static Tier 1 | 15/15 passed, including strict i18n, format, documentation and standards checks. |
| Changed Rust selection | 643 distinct tests passed across runs. Core 290, template security 83, Engine 152, Server 16 and content/theme integration 102. |
| Existing media E2E | 6/6 steps passed, including masking, reset and theme switch with cache validators. |
| Conditional Shop E2E | 14/14 steps passed. Chrome Playwright session and anonymous HTTP clients on a disposable site. |
| Additional upgrade probe | A separate fixture upgraded with Commerce disabled, enabled it without a theme edit and restarted while enabled. All four checks passed. |

The stock binary rendered both Shop references and returned 404 to anonymous requests for those uploads. The updated binary returned image bytes identical to authenticated reads before the first Shop visit, including an empty catalog. The test covered GET, HEAD, canonical upload URLs, IDs, thumbnail and generated variants. It required nonempty validators and checked denial with and without If-None-Match.

A nested conditional image remained private. An independent index reference survived disabling Commerce. Publishing an unrelated page did not grant access. Replacing a part removed only its own grant. Reset, theme switch, reload and restart followed the effective document and live Commerce setting.

**Restore behavior.** The existing [restore worker](../../cms/crates/opendash-engine/src/storage/restore.rs#L344-L350) intentionally clears generated variants. The first test expected WebP immediately and received 404. The corrected test verifies originals and thumbnails immediately, missing variants while pending, then regenerates via the existing Admin endpoint and checks all bytes and permissions again before visiting the Shop. No change to backup or restore behavior.

Graph boundary and cycle tests use synthetic graphs. They do not install oversized themes. These checks do not cover a production deployment, a visual theme refactor, a release build or full Tier 2.


## Rust reruns and baseline

The initial `run-tests.py --changed` run stopped on a temporary server readiness timeout after 65 integration passes. The same test then passed with lower concurrency. The direct nextest rerun covered all 102 selected integration tests. It passed 85 and encountered 17 startup failures with the unnormalized macOS temporary path. The direct runner had omitted the canonical TMPDIR used by run-tests.py. The binary rejected the /var symlink. Repeating those 17 by exact name with a resolved TMPDIR and one worker passed 17/17. No timeout, assertion or safety check was relaxed. One integration test excluded by the runner is outside this count.

The final typed limit diagnostics also passed the same 152 Engine tests on rerun. The selected test counts exclude unrelated filtered tests and never count a retry twice. For a direct nextest invocation on macOS use the project runner’s canonical temporary path, for example `export TMPDIR="$(cd "$TMPDIR" && pwd -P)"`.

The checks above cover the feature on the recorded baseline. Main advanced to `30af952a` during verification. Retest the combined revision at the merge checkpoint, including theme activation.
