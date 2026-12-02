# Combined Redirects & 404 sidebar entry

**Author:** Codex / Elephant
**Date:** 2026-12-03
**Status:** Verified
**Approved By:** Owner
**Approval Evidence:** Owner: “Mình muốn gộp Redirects và 404 Monitor lại như cũ, chứ k muốn tách ra” (2026-12-03), correcting the approved sidebar grouping.
**Goldfish Review:** Compact independent Goldfish review on 2026-12-03 against baseline 3aad36201: no Blocker/Major. Confirmed shared active-parent selection and preserved guarded tabs; regression expectation updated for shared destination.

**Merged:** [PR #665](https://github.com/thientran2359/opendash-cms/pull/665) at `e9a31cc86fa2e790312a7d26f3cfda2c82dfab80`, after Owner approved merge in chat on 2026-12-03.

**Verification:** [Results and limits](../verification/combined-redirects-menu.md).

## Overview

Site Tools contains SEO, Redirects & 404, Utilities. A single Redirects & 404 leaf opens existing `#/tools/redirects`; its existing Redirects and 404 Log tabs remain intact. Both existing URLs (`#/tools/redirects`, `#/tools/404-log`) select that same sidebar item, including direct reload and tab switches. View titles remain specific to the current screen; breadcrumb names the shared parent. All other groups, permissions, dirty guards, sidebar header/footer, routes and feature bodies remain unchanged. No migration, backend or dependency changes.

This supersedes only the separate Redirects/404 sidebar entries in [Site Tools design](admin-sidebar-site-tools.md).

## Detailed Implementation Plan

### Slice S01: Restore combined navigation

- **Dependencies:** Owner correction above and compact Goldfish review.
- **File Ownership:** `cms/admin/src/shell/{AdminShellMenu.tsx,README.md}`, `cms/admin/scripts/test-admin-navigation.mjs`; this spec, prior spec supersession note, `docs/designs/SITEMAP.md`, product navigation supersession notes, `docs/verification/combined-redirects-menu.md`.
- **Acceptance Criteria:** Exactly one Redirects & 404 leaf in Site Tools; both deep links resolve to its ID; existing tabs still navigate through guarded navigation; SEO/Utilities/Content Models/Plugins grouping unchanged. Reuse existing translated Redirects & 404 label.
- **Rollback:** Revert this feature; no data conversion.

### Verification Plan

One final Tier 1 batch: standards+self-test, plans+self-test, agent artifacts, cargo fmt, Admin build, strict i18n, existing navigation regressions updated for shared parent, changed-test routing, diff check. Browser acceptance on isolated preview port: combined menu, both tabs and direct 404 reload maintain shared highlight; surrounding menu/header/footer unchanged. One compact final drift check. Single Feature PR; merge/demo update remain separate approval steps.
