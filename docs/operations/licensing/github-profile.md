# GitHub profile handoff

Historical pre-release GitHub metadata snapshot (reviewed 2026-12-23 prior to shipping `LICENSE` and `v0.7.1`). Preserved verbatim in the table below for `cms/scripts/profile_preview.py`; check live repository settings before updating GitHub metadata again.

| Resource | Current description | Proposed description | Proposed destination |
| --- | --- | --- | --- |
| OpenDash-CMS | | Tools for building and self-hosting websites with OpenDash CMS. | https://opendashcms.com |
| opendash-cms | | Self-hosted CMS built with Rust and SQLite. Build blogs, websites and stores with one executable. | https://opendashcms.com |
| opendash-themes | | Themes for OpenDash CMS. Check each package for source and asset terms. | https://opendashcms.com/themes |
| opendash-plugins | Official and showcase Plugin V1-V4 packages for OpenDash CMS | Official and example extensions for OpenDash CMS. | https://opendashcms.com/plugins |
| opendash-skills | Official OpenDash skills for building and verifying editable CMS themes with REST and MCP | Build and verify editable OpenDash themes using REST and MCP. | https://github.com/OpenDash-CMS/opendash-skills#readme |
| opendash-templates | Research, design specs, and CloudLibraryV1 template collections for OpenDash CMS | Reusable templates and design references for OpenDash CMS. | https://github.com/OpenDash-CMS/opendash-templates#readme |

All repository homepages, topics and organization blog were empty at the 2026-12-23 review. Note that once `LICENSE` (`GPL-2.0-or-later`), `NOTICE`, and `SOURCE.md` shipped with `open-source-foundation-v1`, the CMS repository now uses open-source metadata (`cms`, `rust`, `sqlite`, `self-hosted`, `open-source`) while keeping external repos scoped to their own shipped licenses.

## Applying an approved diff

1. Read organization description and blog, repository description, homepage and topics through GitHub. Store the timestamp and before values privately. Abort if a field has changed since review. Verify the destination works without login.
2. Obtain approval for each repository and the org independently. Apply only the approved fields. For topics take the union, preserving existing values. Read back immediately and verify as a signed-out visitor.
3. If another edit appears, stop. Restore only values still equal to the applied result. Restore the original set of topics only if the entire set is unchanged since the write.

## Companion repositories

For each owner, pin the revision and attach a file list to the companion PR. Link the README to installation, support and package terms. Inventory source, screenshots, fonts, example data and templates separately. Identify authors, modifications, redistribution conditions and the preferred source for each version. Do not infer rights from the Core or SDK. Start with [the 14 reviewed packages](../../verification/open-source-foundation-v1/packages.tsv). Preserve historical digests and request approval for a new version before publishing any revised ZIP.

Dry-run cases include an empty profile, an existing unrelated topic, a concurrent description edit, failed readback and rollback with a subsequent maintainer edit. A preview is not a live verification.

For a read-only preview, save two independently fetched JSON objects keyed by the exact resource names in the table. Include description and blog for the organization (GraphQL websiteUrl maps to blog), and description, homepage and topics for each repository. Preserve nulls and arrays. Run `python3 cms/scripts/profile_preview.py BEFORE.json CURRENT.json` to compare snapshots and print only proposed values. Keep both files outside Git. This tool cannot apply changes.
