# Admin Sidebar — Site Tools and Content Models

**Author:** Codex / Elephant
**Date:** 2026-12-02
**Status:** Verified
**Approved By:** Owner
**Approval Evidence:** Owner approved Site Tools, Utilities, separate Redirects and 404 Monitor, Plugins under System; then: “Ok, đặt Content Models cuối nhóm Content nhé. Bạn triển khai các thay đổi menu đã thống nhất đi.” (2026-12-02).
**Goldfish Review:** Compact independent Goldfish review on 2026-12-02 against baseline cf9a1985f; no Blocker/Major. Reviewed active parent, selected hash, titles, dynamic options and existing dirty guards. All three route/title watchpoints included in implementation.

**Merged:** [PR #663](https://github.com/thientran2359/opendash-cms/pull/663), `cc17645699780e5cf726b118c21101a9575b3a5d`, after Owner explicitly approved merge and demo rollout in chat.

**Verification:** [Checks and browser acceptance](../verification/admin-sidebar-site-tools.md).

> The separate Redirects/404 sidebar entries below are superseded by [Combined Redirects & 404 sidebar entry](combined-redirects-menu.md), approved by Owner on 2026-12-03. Other grouping remains in force.

## Overview

Help administrators find content definitions and site operations in the agreed sidebar groups. Content Models replaces the Content structure label and appears last in Content, after Contact (and all dynamically contributed Content items). Appearance remains unchanged. Site Tools replaces Extensions and contains SEO, Redirects, 404 Monitor, Utilities in that order. System contains Users, Plugins, Settings, while contributed System options retain their grouping.

## User-facing behavior

- Content Models retains Content types, Taxonomies, Field groups, Options pages children.
- SEO opens existing `#/settings/seo`, removed from Settings children.
- Redirects and 404 Monitor are independent sidebar leaves at existing `#/tools/redirects` and `#/tools/404-log`.
- Utilities uses the existing tools parent, default Activity history, and children Activity history, Backup & restore, Search index, Media reconciliation, System health. Redirects is removed from these children.
- Plugins retains its existing children and moves to System after Users.
- Active item, expanded parent, breadcrumb and browser/page titles follow the new group and leaf, including direct deep links and switching between the existing Redirects/404 tabs.
- Keep URLs, existing tabs/content, Admin permissions, dirty-navigation safeguards, dynamic CPT/options items, sidebar header/footer and mobile interaction unchanged. Only user-visible navigation changes; no backend, schema, dependency or migration changes.
- Add Vietnamese translations for Site Tools, Utilities, Content Models, Redirects and 404 Monitor. Reuse the existing SEO label.

## Technical Plan

Update `AdminShellMenu.tsx` menu order/groups and introduce a small route-to-Site-Tools-parent resolver shared by shell and navigation regressions. Update `AdminShell.tsx` group rendering and route highlighting; SEO title becomes SEO. Utilities child titles and Content Models child labels remain specific. Keep the router and permission guards intact. Rename no canonical routes.

## Detailed Implementation Plan

### Slice S01: Sidebar regrouping and navigation consistency

- **Dependencies:** Owner direction above; compact Goldfish review of this plan and actual shell/router.
- **File Ownership:** `cms/admin/src/shell/{AdminShellMenu.tsx,AdminShell.tsx,README.md}`; `cms/admin/scripts/test-admin-navigation.mjs`; `cms/l10n/{opendash.pot,vi.po}`; this spec, `docs/product/{PRODUCT_REQUIREMENTS.md,ADMIN_NAVIGATION_AND_EDIT_SCREEN.md}` (navigation supersession notes), `docs/designs/SITEMAP.md`, `docs/verification/admin-sidebar-site-tools.md`.
- **Acceptance Criteria:** Content Models is last in Content including custom items; Site Tools has four agreed entries; System has Users/Plugins/Settings; all deep links highlight exactly their own parent; Utilities never highlights on Redirects/404, Settings never highlights on SEO; Editor permissions/visibility unchanged. Header/footer markup unchanged. Mobile menu remains usable.
- **Rollback:** Revert feature commits; original URLs and stored data remain compatible.

### Verification Plan

One final Tier 1 batch: standards/self-test, plans/self-test, agent artifacts, cargo fmt check, Admin build, strict i18n, existing navigation regressions extended for menu groups and active parent, `run-tests.py --changed`, diff check. Browser acceptance with feature Admin assets served on an isolated port against read-only live APIs (no writes), or disposable site: direct links + sidebar clicks for Content Models/SEO/Redirects/404/Utilities/Plugins; breadcrumb and selected state; mobile menu and profile/header. Record actual verification, limitations and compact drift result before one Feature PR. Merge and demo deployment require separate Owner approval.
