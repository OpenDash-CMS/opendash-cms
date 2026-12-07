# Goldfish Review Report — `themes-plugins-safety-and-utilities` (Wave 2 P1-C)

- **Design Spec:** [Themes Safety, Studio Mode 1 Exit, Plugins UX, Utilities Sub-Nav & Users/Profile Polish](../../themes-plugins-safety-and-utilities.md) (`Status: Draft`)
- **Review Date:** 2026-12-07
- **Pre-Sync Baseline SHA (Round 1):** `74cf4dae` (post-P0)
- **Verified Baseline SHA (Round 2):** `5aad10c9` (after fast-forward merge of `origin/main` including `PR #720` / `#721` / `#722` / `#717`)
- **Reviewer:** `@verifier-3` (Goldfish Design, Implementation Readiness & Cross-Lane Auditor)

---

## Round 1 Findings & Resolution (`#96`)

| Severity | Found | Status | Resolutions Applied |
| :--- | :---: | :---: | :--- |
| **Blocker** | `0` | — | No architectural, security, migration, or cross-lane conflicts detected. |
| **Major** | `3` | Resolved | 1) **Post-`#720` `5aad10c9` alignment:** Synced `origin/main` into `feat/themes-plugins-safety-and-utilities`; refactored `ThemeFunctionsSection.tsx` (`178` LOC, `<OwnerOptionsForm embedded>`, `enumLabel` role badge, `formatSiteDateTime` logs) inside `ThemeOptionsAndFunctionsTab.tsx`, flattened `ThemeBlueprintImportSection.tsx` (`#L296` `bg-zinc-50/70`, preserving `onBlueprintApplied`) inside `ThemeSampleImportTab.tsx`, added `?tab=installed|options|import` support, and added `studio_tailwind_and_blueprint_import_e2e.py:215-217` + `studio_ux_polish_e2e.py:86` to `S05`.<br>2) **Studio Mode 1 `popstate` & alias origin fix:** Kept `parseAdminRoute` 100% pure (zero `window` reads/mutations); moved `recordStudioOriginRoute(next)` call into `App.tsx:applyAcceptedRoute` (`L219`, post-`mayLeave` & post-redirect normalization, `861 -> 864/868` LOC, `0` P1-A/P1-B overlap, `0` `StudioWorkspace.tsx` edits); added cancelled-`popstate` + alias unit tests in `test-admin-navigation.mjs`.<br>3) **`UsersPanel` E2E & modal duplicate headings:** Preserved `.od-users-table` on the unified responsive table wrapper (removing duplicate `.od-users-cards` & `Version` column); planned S05 update to `auth_security_reset_2fa_sessions_e2e.py:258-259` (`UserRowActionsMenu` before `user-reset-2fa-button`) + `admin_ops_ux_journeys.py:89`; specified removing duplicate inner `<h3>` + manual close buttons across `UserAccountModals.tsx:28-33,103-108`, `UserSessionsModal.tsx:107-126`, and `ProfileTwoFactorTab.tsx:303` with `<ModalDialog ariaLabelledBy>` + `<ModalDialogHeader>`. |
| **Minor** | `3` | Resolved | 1) Clarified `admin_ops_ux_e2e.py` imports `admin_ops_ux_journeys.py` (`#L89` row menu vs preserved `#L82` `Edit account`, `#L132` `"Plugin settings: ..."`, `#L144` `"Workspace"`).<br>2) Documented exact `PluginCronRunRecord` (`storage/plugin/cron.rs`) & `PluginJobRecord` (`storage/plugin/jobs.rs`) DTO fields in `api/plugins.ts` & `PluginCronJobsSection.tsx`.<br>3) Noted existing `<AdminPageHeader>` at `UpdatesCenterPage.tsx:270` and added per-file Strict Style A Opt-In Checklist (`PluginsPanel.tsx:364,572`, `UpdatePolicyCard`/`PackageUpdatesList`, `className` before `onChange={e => ...}`). |

---

## Round 2 Verdict (`#104`)

- **Verdict:** **PASS** — **`0` Blocker, `0` Major, `1` Minor** (post-Round-2 `router.ts:343` conditional `...(tab ? { tab } : {})` applied).
- **Cross-Lane Isolation Verified:** `0` file or selector overlap with Wave 2 peer lanes `P1-A` (`single-edit-and-terms-flow`) and `P1-B` (`shell-dashboard-media-contact`); `App.tsx` limited strictly to 3 lines (`864 <= 868` LOC); `StudioWorkspace.tsx` untouched (`<= 1394` LOC); `'themes'` graduation in `check_admin_style_a.py` disjoint from `P1-A` (`FROZEN_DARK_BG_CAPS`) and `P1-B` (`'dashboard'`, `'media'`).
- **Scope Integrity:** `0` Rust/backend edits, `0` SQLite migrations, `0` new Cargo or npm dependencies (`node --test` + `esbuild` retained).

**Post-Resolution Status:** **0 Blocker / 0 Major remaining** — Spec ready for Owner Gate #1 (Step 3/4).
