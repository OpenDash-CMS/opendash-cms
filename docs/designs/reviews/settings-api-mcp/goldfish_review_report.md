# Goldfish Review Report — `settings-api-mcp.md`

- **Feature Spec:** [`docs/designs/settings-api-mcp.md`](../../settings-api-mcp.md)
- **Baseline SHA:** `3b4bf942`
- **Review Date:** 2026-12-07
- **Review Round:** Round 1 (Compact UI/Admin Review — `egm-structural` [`flash`], `egm-implementation-readiness` [`inherit`])
- **Status:** **Resolved (`0` remaining Blocker / `0` remaining Major)**

---

## Summary of Findings & Resolutions

| Severity | Count | Status | Summary |
| :--- | :---: | :--- | :--- |
| **Blocker** | 2 | **Resolved** | (1) Replaced `<AdminSubPanel as="form">` (invalid against `AdminPrimitives.tsx#L314`) with `<AdminSubPanel><form ...>...</form></AdminSubPanel>`; (2) Replaced pre-implementation Markdown links to uncreated `ApiMcpSettingsPage.tsx` (`check-plans.py` failure) with inline code paths. |
| **Major** | 4 | **Resolved** | (1) Removed `cms/packages/opendash-theme-kit/` from S02 File Ownership and fixed `pack-plugin.py` command to `--verify`; (2) Fixed `Verification Plan` E2E runner (`admin_ops_ux_e2e.py` instead of module-only `admin_ops_ux_journeys.py`) and required `--binary` / `--artifact-dir` flags; (3) Locked exact 7 columns (`Name`, `Account`, `Prefix`, `Scopes`, `Status`, `Last used`, `Actions`), `formatSiteDateTime`, and exact `Scopes` badge rendering (`_n("{{count}} scope", "{{count}} scopes", tok.scopes.length)` + `warning` badges for `theme_code:write` / `plugin_code:write` / `admin`); (4) Fixed reference citations (`system/GeneralSettingsPanel.tsx`, `settings/ReadingSettingsPanel.tsx`) and exact `ApiAuditLogPanel` header pill-link layout beside `Refresh`. |
| **Minor** | 2 | **Resolved** | (1) Locked clipboard copy fallback (`navigator.clipboard.writeText` + off-screen `<textarea>` `document.execCommand('copy')` + `__('Copy failed')`), `2000ms` reset timer, outside-JSX URL variables (`i18n-inventory.mjs`), and distinct `aria-label` / `data-testid` per endpoint button; (2) Added lazy-boot zero-request assertion + `#/users` negative check + `#/settings/mcp` redirect to `mcp_theme_oauth_e2e.py`, Editor `403` checks to `admin_sidebar_ia_e2e.py`, and `/settings/api` to `cms_i18n_completeness_e2e.py`. |
| **Nit** | 5 | **Resolved** | Fixed escaped slashes in `` `#/settings/${sub}` `` and `router.ts` object shape (no `typeKey`); normalized `---` dividers; kept `ApiAuditLogPanel` nesting inside `ApiTokensPanel` explicit; noted `"consumer"` line updates in `check-i18n-inventory.json`; aligned `SITEMAP.md` Components column. |

---

## Detailed Reviewer Records

### 1. `egm-structural` (Structural & Template Audit)
- **Blocker #1:** Active links pointing to uncreated `../../cms/admin/src/features/settings/ApiMcpSettingsPage.tsx` at `settings-api-mcp.md:21,50` failed `cms/scripts/check-plans.py` because the file does not exist yet on disk. **Resolution:** Converted both to inline code paths.
- **Nits #1–#4:** Escaped slashes (`#\/settings\/`), H2/H3 `---` divider symmetry, missing `cms/admin/src/{features,shell}/README.md` in `SITEMAP.md`, and Draft provenance reminder. **Resolution:** All fixed.

### 2. `egm-implementation-readiness` (Implementation & Style A Audit)
- **Blocker #1:** `<AdminSubPanel as="form">` is invalid (`AdminPrimitives.tsx#L313-L345` only accepts `'div' | 'section' | 'fieldset'`). **Resolution:** Locked `<AdminSubPanel><form ...>` wrapper markup.
- **Blocker #2:** Broken relative links to uncreated `ApiMcpSettingsPage.tsx`. **Resolution:** Converted to inline code paths.
- **Major #1:** `cms/packages/opendash-theme-kit/pack-plugin.py` is verify-only (`--verify`), with no generated files tracked in Git. **Resolution:** Updated S02 to edit only `.agents/skills/opendash-theme-authoring/references/remote-site-assembly.md` and run `pack-plugin.py --verify`.
- **Major #2:** `admin_ops_ux_journeys.py` has no CLI entrypoint; `admin_sidebar_ia_e2e.py` requires `--binary` and `--artifact-dir`; `mcp_theme_oauth_e2e.py` needs `--binary` when using `.cargo-target-*`. **Resolution:** Updated `Verification Plan` to `admin_ops_ux_e2e.py` and explicit `--binary` / `--artifact-dir` arguments.
- **Major #3:** Ambiguous `expires_at` / ISO slice vs `formatSiteDateTime` and open `Scopes` badge choice. **Resolution:** Locked 7 columns (`Name`, `Account`, `Prefix`, `Scopes`, `Status`, `Last used`, `Actions`), `formatSiteDateTime`, and pluralized scope count badge + warning high-risk scope badges.
- **Major #4:** Incorrect `SmtpSettingsPanel` pill citation and missing `ApiAuditLogPanel` link placement. **Resolution:** Cited `system/GeneralSettingsPanel.tsx` + `settings/ReadingSettingsPanel.tsx` and locked `flex-wrap` header placement beside `Refresh`.
- **Minors #1–#2 & Nits #1–#5:** Clipboard fallback (`2000ms`, outside-JSX strings, distinct `data-testid`/`aria-label`), E2E coverage for lazy boot / Editor `403` / `#/settings/mcp` / `cms_i18n_completeness_e2e.py`, `router.ts` shape, `ApiAuditLogPanel` nesting, and `check-i18n-inventory.json` `consumer` line numbers. **Resolution:** All incorporated into `docs/designs/settings-api-mcp.md`.
