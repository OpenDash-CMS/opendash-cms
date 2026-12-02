# Admin Sidebar — Site Tools and Content Models verification

Date: 2026-12-02 (Asia/Ho_Chi_Minh)
Source commit: `d827151d42054d525e1e3150a9d94caf2e8a7f8a`
Baseline: `cf9a1985fbc114d100bc6cc84181073a22390b8a`
Feature branch: `feat/admin-sidebar-site-tools`
Spec: [Owner-approved scope](../designs/admin-sidebar-site-tools.md).

## Implemented behavior

Content Models is last in Content; Site Tools contains SEO, Redirects, 404 Monitor and Utilities; Plugins is in System after Users. Utilities retains all five remaining tools. SEO is removed from Settings children. Existing URLs, feature bodies/tabs, permissions, dirty-navigation guards and sidebar header/footer are preserved. Shell titles, breadcrumbs and active parent now follow standalone Site Tools items. Five new labels have Vietnamese translations.

## Automated checks

- Admin production build (includes TypeScript): PASS, 303 modules. Assets `index-DEHkPk3r.js`, `index-BcsaHAM1.css`. Existing >500 kB chunk advisory remains.
- Navigation regressions: PASS, 7/7. Includes independent parent selection, canonical and restore aliases, menu order/groups, dynamic Content/System options and Editor visibility/access restrictions.
- `check-i18n.mjs --strict`: PASS (hardcoded-literal/catalog presence check; not a full translation-coverage audit).
- `python3.13 cms/scripts/check-standards.py` and self-test: PASS.
- `python3.13 cms/scripts/check-plans.py` and self-test: PASS; 13 fixtures.
- `python3.13 .agents/scripts/check-agent-artifacts.py`: PASS.
- `cargo fmt --manifest-path cms/Cargo.toml --all --check`: PASS.
- `python3.13 cms/scripts/run-tests.py --changed`: PASS, Admin-only routing selected no Rust targets.
- `git diff --check`: PASS.

Checks ran on the source working tree before source commit; subsequent changes only close documentation. Plans and diff checks rerun after documentation closure.

## Browser acceptance

Built feature Admin served by Vite preview on isolated port 4173 against unchanged live read APIs on port 18766. Reused existing browser session; no content, settings, plugin or user mutations submitted, and no new login required. Demo binary/assets were not deployed or replaced.

- SEO direct URL: Site Tools / SEO breadcrumb, SEO page title, selected sidebar leaf: PASS.
- Redirects sidebar click and existing 404 tab navigation: correct independent active item and title, Redirects clears selection on 404: PASS.
- 404 Monitor direct reload: selected leaf and breadcrumb restored: PASS.
- Utilities opens Activity history, expands exactly five remaining children and shows Site Tools / Utilities / Activity history: PASS.
- Content Models is last in Content and opens existing Content types screen; all four children preserved: PASS.
- Plugins opens Installed plugins under System: PASS.
- Desktop visual inspection: group labels, icons, header and profile footer intact.
- 390×844 mobile: menu opens; 404 Monitor navigation closes drawer, opens correct view. Viewport reset after verification; temporary tab and preview process closed.

## Compact Goldfish and drift review

Independent plan and final code reviews found no Blocker/Major or runtime defect. Route highlights, dynamic contributions, permissions and header/footer boundaries matched scope. Two minor documentation findings were corrected: old product navigation sections now link to this approved superseding spec; spec describes all five new translation labels. Final documentation cross-check confirms menu IDs, labels, hashes and groups agree with implementation.

## Limits / NOT RUN

No Rust runtime changes or migration. Rust test suites and Tier 2 were not run. Browser acceptance used Admin role; Editor permissions/visibility were covered by navigation regressions, not a separate browser session. Existing feature body labels/tabs are intentionally preserved. Vietnamese catalog UI rendering and full unrelated Admin journeys were not browser-tested. CodeGraph query reported no usable index; required document indexing was attempted but the local engine was unavailable. No new engine installed. Owner subsequently approved merge and demo rollout in chat. PR #663 merged at `cc17645699780e5cf726b118c21101a9575b3a5d`. Deployment evidence is recorded separately in the parent workspace operational file `ops/pr663-rollout-report.txt`; feature checks above do not claim rollout success.
