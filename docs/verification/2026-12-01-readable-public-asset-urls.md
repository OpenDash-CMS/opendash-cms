# Readable public asset URLs

Design: [Readable public asset URLs](../designs/readable-public-asset-urls.md). Base: `origin/main@ca6e8fd9f`. Code heads: `af869c127` for the workspace Rust targets other than theme, and the migrated fixture, `a06aff3ed` for the dev stack correction and its reruns. macOS 15.8.2, Rust 1.99.1 and Node 24.22.3. Native and browser test sites are isolated. Feature verification completed on the isolated worktree.

The canonical theme and public plugin asset paths contain the registered folder slug and exact file key. Public uploads use the current stored calendar filename. There are no new SQL migrations or runtime deploys. Existing public theme and media aliases are exercised explicitly.

## Executed checks

- Tier 0 Rust check passed for S01, S02 and S03; Admin typecheck passed for S01 and S02.
- Admin production build, strict i18n, and all five media/preview helper checks passed.
- Standards and negative fixtures, plan checks and negative fixtures, and artifact checks passed.
- Chrome `158.0.8127.37` passed all 12 reader checks on `a06aff3ed`, including the relative stylesheet font, both Starter static imports, dynamic imports after a theme update, ZIP and folder plugin imports and dependency replacement on reload. It compared old and new theme/media bytes, denied readable draft URLs and performed encrypted schema-4 plugin asset backup/restore. The binary SHA-256 was `2ded50ce404e7c51de438bb46e36b6b727662708bbb690dc25af0d3c74d9afc2`. Untracked changes were verification documentation.
- The privacy-fix binary passed 34 Rust tests selected by `public_`, including the three new filename visibility regressions for taxonomy, custom options, and theme option defaults.
- Rust test coverage totaled **858 passed, 1 ignored**. The `--changed` runner on `af869c127` passed core (187), SDK (6), server unit (385), Builder (24), content (54), i18n (19), Ops (34), plugin (30), plugin egress (1), and media/SEO (22). The entire theme target was rerun on `a06aff3ed` with 96 passes, including the isolated dev test, and one ignored external legacy-binary case. This is a combined scoped result, not a claim that a single run on one SHA produced all 858 passes.
- CodeGraph indexed 71 documentation inputs and returned the new design in a readback query.
- The migrated Chrome/CLI matrix passed all five scenarios on `af869c127` with a fixture exported from actual SQLx schema 0068. The Chrome fixture verifies that the migrated digest alias and readable slug URLs return identical CSS bytes. This fixture uses the embedded Starter for the legacy alias check, while the full ES module graph is tested with the standalone Starter in the reader suite.

## Review and status

Taxonomy, site and theme option projections must preserve ID URLs when stored references do not establish public visibility, to avoid leaking a filename even when serving the file would be denied. The final review fix wave also compares the public field keys of the selected persisted theme with the render schema; manifest whitespace does not hide authorized image URLs. The dev render test reproduced a Boa parser stack overflow during the initial run. The final commit moves dev theme snapshot loading and syntax validation onto the blocking pool. The exact dev-mode integration test passed afterward. Earlier overlapping suites showed timeouts in test server startup and job polling. The sequential workspace run resolved those groups. The dev regression reproduced in isolation and required the source fix above. Release mode, native Windows and the external old-binary round trip were not run.
