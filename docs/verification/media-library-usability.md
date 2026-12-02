# Media Library Usability — Feature Verification

Date: 2026-12-02 (Asia/Ho_Chi_Minh). Base: `3888704f0`. Branch: `feat/media-library-usability`.

Verified application source: `fe891e0669c3ee6923d04fade76db27eea05751c`. Later verification-record edits are documentation-only.

Merged [PR #662](https://github.com/thientran2359/opendash-cms/pull/662) as `446f5e8cd47182e0bd470bd8a65657b9c8325cff` on 2026-12-02 after Owner approval. Main had not advanced from the reviewed baseline before merge; no application source changed after acceptance. Demo rollout uses the workspace manual updater; its operational result is recorded separately at `ops/pr662-rollout-report.txt` in the parent workspace.

## Delivered behavior

The Media page has one filter/search/sort toolbar, on-thumbnail Admin checkboxes, page-scoped Select all/Deselect all and count-specific Delete selected confirmation. Bulk results distinguish in-use files, concurrency conflicts and uncertain completion. The grid uses full width until a native modal details drawer opens. The duplicate heading and global variants card were removed; regeneration remains in Tools. Upload limits appear in the upload dialog. Reload and reconciliation are in More actions. Media-specific shell title is consistent with its navigation label.

## Checks executed

| Check | Result |
| --- | --- |
| Admin TypeScript / production build | PASS; final bundle `index-lSSw8DXV.js`, 303 modules |
| `check-standards.py` and self-test | PASS using Python 3.13 (system Python lacks `tomllib`) |
| `check-plans.py` and self-test | PASS; 13 self-test fixtures |
| `check-agent-artifacts.py` | PASS |
| `cargo fmt --manifest-path cms/Cargo.toml --all --check` | PASS; no Rust changes |
| `check-i18n.mjs --strict` | PASS |
| Vietnamese catalog compile against POT | PASS; 5,930 entries |
| `node --test cms/admin/scripts/test-media-selection.mjs` | PASS 4/4: page boundary/captured versions, refresh reconciliation, mixed outcomes and uncertain completion surviving grid removal |
| `npm --prefix cms/admin run test:media-preview` | PASS 5/5 |
| `npm --prefix cms/admin run test:nav` | PASS 6/6 |
| `run-tests.py --changed` | PASS routing; Admin-only, no Rust targets selected |
| `git diff --check` | PASS |

The production build emits the existing large-chunk advisory; it does not fail. No new dependency was added.

## Native API acceptance

`cms/scripts/media_library_usability_e2e.py` creates an automatically removed temporary site, seeds 38 unique images and one draft referencing an image, and serves the built Admin through an isolated localhost proxy. It uses an existing release backend binary at `/Users/thientran/Local Sites/opendash-workspace/opendash-cms/cms/target/release/opendash`; its exact build commit is not established. This feature has no backend changes. No main/demo runtime was mutated.

- Mixed bulk request: one successful delete, one referenced file retained and one stale-version conflict: PASS.
- Server list pagination after deletion: 36 + 1 active files: PASS.
- Editor bulk-delete request: HTTP 403: PASS.

Native results are saved outside the repo at `/Users/thientran/.codex/visualizations/2026/12/02/media-library-acceptance/native-api-results.json`. Temporary fixture data and credentials are not committed.

## In-app browser acceptance

Performed on the built feature Admin and disposable site, not the live demo:

- Single Media library heading; combined toolbar, no global variants card, no idle details column: PASS, visually inspected.
- Select all chooses 36 current-page files out of 37 total: PASS.
- Delete confirmation includes the captured count; cancel keeps all selections: PASS.
- Search filters to one image and clears prior selection; Select all then selects only that result: PASS.
- Attempt to delete the pinned fixture: image remains, remains selected, and its filename has an in-use reason: PASS.
- Change to page 2 clears selection. Delete its only unreferenced fixture: successful notice, total becomes 36, pagination automatically returns to page 1: PASS.
- Thumbnail opens details without toggling its selection; Escape closes drawer: PASS.
- Edit metadata, close, cancel discard: draft text retained. Save metadata then close: PASS.
- Edit metadata and follow Used in link: discard prompt appears; Cancel stays in details with draft intact: PASS.
- Final drawer opens with focus on Close; clean Escape restores focus to its opening thumbnail: PASS after fixing focus restoration during reload.
- Upload dialog contains format/size guidance and Choose files; cancel returns to library: PASS.
- Editor UI has no Select all, Delete selected or tile checkboxes: PASS; native authorization also tested above.
- 390×844 mobile: two-column grid, wrapped toolbar, no horizontal page overflow, full-width details drawer: PASS, visually inspected. Default desktop viewport also has no horizontal overflow.

Browser checks are manual computer-use acceptance. The Python harness automates fixtures/native API checks, not browser clicks.

## Compact review and drift

One independent compact plan review identified uncertain deletion results and missing focus fallback. The implementation preserves error diagnostics independently of the refreshed grid and restores focus to Upload files if the opener was removed/disabled. Final code review identified two metadata draft-loss paths: editing during initial detail loading and Used in links bypassing the close guard. Both were corrected; the reviewer rechecked the focused fixes with no remaining defects.

Scoped comparison of [the approved design](../designs/media-library-usability.md) with the delivered Media files found no feature/API drift. The automated browser harness was intentionally kept as native fixtures + manual computer-use acceptance, as recorded above.

## Limits and NOT RUN

- No full Rust workspace/release Tier 2 run; the changed-file router selected no Rust tests.
- No Windows/Linux browser, video upload/replace, network-disconnect/401 fault injection, or artificial slow-load browser test. Initial-load editing is disabled and the previous 401/API handlers remain in place; no runtime failure-injection claim is made.
- Pre-merge checks above did not deploy the demo. Merge completed as recorded above; demo rollout has its separate operational record.
- `codegraph-index-docs.mjs` was attempted but could not run because the configured CodeGraph engine is unavailable. No engine was installed and no index rebuild is claimed.
