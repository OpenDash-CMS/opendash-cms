# Starter regression coverage

The [approved design](../../../docs/designs/opendash-starter-theme-and-blog-demo.md) defines CUJ1–CUJ7. [Executed evidence](../../../docs/verification/opendash-starter-theme-and-blog-demo.md) records actual results and limits.

| Layer | Command from repository root | Covered behavior |
| --- | --- | --- |
| Native | `python3 cms/scripts/run-tests.py --files cms/crates/opendash-server/tests/theme/starter_blog.rs` | Real package validation, directory/ZIP parity, unsafe asset rejection; existing theme tests cover native rendering/preservation/security. |
| Runner | `python3 cms/scripts/test_starter_blog_demo.py` | Corpus hashes/counts, category page-size guard, unique media, path/symlink/existing-root rejection, foreign DB symlink, failed-stage receipts and credential redaction. |
| Launcher | `python3 cms/scripts/test_dev_launcher.py` | No reseed, preserve partial data, explicit/no-demo roots, source mount/watch and reserved live port protection. |
| Browser units | `node cms/scripts/test_starter_theme_browser.mjs` | Vietnamese/duplicate TOC IDs, actual code input, safe bookmark URLs, corrupt/blocked storage, dedupe and 100-item cap. |
| Reader | `python3 cms/scripts/starter_blog_e2e.py --binary cms/target/debug/opendash --artifact-dir /absolute/path/reader` | Four surfaces, 24-post pagination, populated/empty taxonomy, search, exact clipboard, storage failure, initialization cleanup, 320/390/768/1440 reflow, TOC position, keyboard/no-JS navigation, private draft/media and real 404. |
| Admin + recovery | `python3 cms/scripts/starter_blog_admin_e2e.py --binary cms/target/debug/opendash --artifact-dir /absolute/path/admin` | Save/publish, native CAS/RBAC/ACL, option/term/entry pickers, menus, permalink changes, media replacement, draft/null references, Builder/classic pages/template override, actual 401/412 UI retention, contact network failure/validation/dedupe, revision switch/restart and encrypted restore/Safe Mode. |
| Visual | `python3 cms/scripts/starter_blog_visual_e2e.py --binary cms/target/debug/opendash --artifact-dir /absolute/path/visual` | Eight pinned light captures, two dark captures, font/image readiness, decoded-pixel comparison, environment/hash guard and expected/actual/diff artifacts. |

Use the existing Playwright development environment and installed Chrome for browser scripts. No browser package is added to CMS runtime dependencies. All three acceptance entry points create fresh named roots under `runtime/starter-blog` and always record source SHA/dirty status, binary version/hash, duration and PASS/FAIL. No script accepts an arbitrary existing site URL.

For two-run reproducibility, seed two unused names, inspect both and compare `semantic_sha256`, `inspection.counts` and `inspection.resources_sha256`. The resource hash normalizes site-local media IDs and includes entry values/status/taxonomy relationships; credentials and timestamps are excluded.

Baseline writes require `--update-baselines` explicitly. Review all four desktop/mobile captures before accepting an update; ordinary runs cannot replace them. Pin the browser/OS/fonts recorded in `visual-baselines/manifest.json`. The threshold is 0.2 per normalized RGB channel and at most 1% differing pixels. Contact is exercised separately, never included as a fabricated Stitch screen.

Theme changes run affected native/reader/visual checks. Fixture changes also run two fresh seeds and runner guards. Relevant CMS/Admin/ops changes run the Admin/recovery journey. Tier 2 Rust release tests remain a separate release-batch gate, as defined in the project workflow.
