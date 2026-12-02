# Combined Redirects & 404 menu verification

Date: 2026-12-03
Source: `f747ff04fba6d7c1ca20f24784b0942e6fc0a7ae`
Baseline: `3aad362011ed7d2d34d6b135b70f9b2061ac7614`
Spec: [Combined menu](../designs/combined-redirects-menu.md).

## Results

- Admin build (TypeScript + Vite): PASS, 303 modules; `index-DcOhXTdW.js`, `index-BcsaHAM1.css`. Existing large-chunk advisory remains.
- Navigation regressions: 7/7 PASS; includes shared active parent for redirects/404 deep links, three Site Tools entries, other menu groups and Editor restrictions.
- Standards and self-test, plans and self-test (13 fixtures), agent artifacts, cargo fmt, strict i18n: PASS.
- Changed-test routing: PASS, Admin-only changes selected no Rust tests.
- Diff check: PASS.
- Browser on isolated built-Admin preview port 4173 with unchanged live read APIs: PASS. Shared menu selected on initial 404 deep link, clicking combined item opened Redirects tab, switching to 404 retained shared selection, reload retained correct parent/breadcrumb. Existing user session reused; no writes submitted. Preview process and temporary tab closed.
- Compact independent Goldfish plan/code review: no runtime defects. Reviewer identified inherited literal conflict markers in the touched SITEMAP section; removed markers while retaining all rows. Documentation drift cross-check complete. Plans/diff checks rerun for final documentation closure.

## Limits

No backend/routes/permissions/tab bodies/header/footer changes. No migration or dependency changes. No Rust tests or Tier 2 run. No separate mobile or Editor browser run for this small menu correction (role coverage is in navigation tests). Existing translated label reused. CodeGraph indexing attempted; local engine unavailable. Owner approved merge on 2026-12-03; [PR #665](https://github.com/thientran2359/opendash-cms/pull/665) merged at `e9a31cc86fa2e790312a7d26f3cfda2c82dfab80`. Demo deployment was not performed in this merge operation.
