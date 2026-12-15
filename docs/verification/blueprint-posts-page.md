# Blueprint Homepage and Posts Page verification

2026-12-16 · [Design](../designs/blueprint-posts-page.md) · implementation 904d49fb · macOS 15.8.2 x86_64 · Rust 1.99.1 · Node 24.22.3

## Automated checks

- `python3 cms/scripts/check-tier1-fast.py` passed all 16 checks. No Admin code changes. The test executable used the existing Admin assets from the matching main checkout.
- The five tests in `ops::blueprint_reading` passed. Coverage includes both assignments, partial updates, nulls, duplicate and invalid targets, projected Page visibility, locale change, late rollback, occupied Starter roles and the first write when no settings row exists. The initial standalone run had one server startup timeout. The isolated retry and the serial group with the debug test setting passed.
- Six focused transport and CLI tests passed including Admin import, ZIP, CLI dry run and site setup. Three initial standalone CLI checks used the macOS /var symlink. They passed with the canonical temporary path used by the project runner.
- `python3 cms/scripts/run-tests.py --changed` passed all 992 selected tests across five runs (288, 82, 336, 33, 253). Nextest excluded 142 tests. No unresolved failures. The scoped drift review found no differences from the approved Reading design.

## Clean sites

Used the feature debug binary and separate temporary site roots and loopback ports. CLI previews preceded each import. Both databases passed SQLite integrity and foreign key checks. Reading, REST and HTTP MCP reported matching published Pages and version 2. The CLI schema exposed both nullable slugs. REST and MCP returned matching schema documents and accepted dry runs without advancing the version.

1. A new synthetic site received a post before the two Pages. The root rendered the landing body. The archive rendered the post while retaining the stored Page body. The post opened successfully. A subsequent MCP write supplying only the Posts Page preserved the Homepage and advanced the version once.
2. A separate storefront used the directory theme and ordinary Blueprint imports. The 64-item media limit required two independent batches. The second supplied both Page slugs at once. The destination assigned fresh IDs, opened the 69-block Homepage in Studio and rendered seven articles in the archive. The archive, category, article and root returned 200 at 1440 and 390 px with one H1 each and no horizontal overflow or broken image elements. The previous posts URL preserved its query parameters in a 301. The landing slug redirected to the root.

The default header and archive artwork differed from the source site's saved Studio overrides. This test covers Reading assignment and routing. It does not certify full visual replication, the separate theme demo package format, release builds or production deployment. All site data and browser evidence stay outside the public repository.
