# Goldfish Review Report — `shell-dashboard-media-contact`

- **Reviewed Spec:** [shell-dashboard-media-contact.md](../../shell-dashboard-media-contact.md) & [SITEMAP.md](../../SITEMAP.md)
- **Worktree / Branch:** `nova-shell-dashboard-media-contact` (`feat/shell-dashboard-media-contact`)
- **Baseline SHA:** `74cf4dae` (post-P0 `origin/main`)
- **Reviewer:** `@verifier-3` (Swarm Goldfish Reviewer)
- **Review Date:** 2026-12-07
- **Outcome:** `2` Rounds · Round 1 (`0` Blocker, `2` Major, `3` Minor) -> Round 2 **PASS** (`0` Blocker, `0` Major, `0` Minor)
- **Lifecycle State:** `Draft` (pending Owner Gate #1 / Step 4 approval)

---

## Summary of Findings & Resolutions

| # | Severity | Round 1 Finding (`#95`) | Resolution Verified in Round 2 (`#100`) |
| :-: | :--- | :--- | :--- |
| **1** | **Major** | Removing `'contact'` from `BASELINE_FEATURE_DIRS` in [check_admin_style_a.py](../../../../cms/scripts/check_admin_style_a.py) would break on untouched sibling files [EmailProviderFields.tsx](../../../../cms/admin/src/features/contact/EmailProviderFields.tsx#L112) (`#L112, #L154, #L186`) and [SmtpSettingsPanel.tsx](../../../../cms/admin/src/features/contact/SmtpSettingsPanel.tsx#L281) because `SELECT_OR_TEXTAREA_RE` stops on `=>` when `onChange={(e) => ...}` precedes `className`, and edited files ([MediaLibraryGrid.tsx](../../../../cms/admin/src/features/media/MediaLibraryGrid.tsx#L32), [MediaPicker.tsx](../../../../cms/admin/src/features/media/MediaPicker.tsx#L262), [ContactPanel.tsx](../../../../cms/admin/src/features/contact/ContactPanel.tsx#L238)) also needed explicit Style A element & attribute-order rules. | Graduated `'dashboard'` and `'media'` out of `BASELINE_FEATURE_DIRS` and removed `MediaPicker.tsx` from `FROZEN_DARK_BG_CAPS` (leaving untouched `MediaVariantsRegenerateCard.tsx` clean). Kept `'contact'` in `BASELINE_FEATURE_DIRS` solely for untouched `EmailProviderFields.tsx` and `SmtpSettingsPanel.tsx` (deferred to P2), while opting `ContactPanel.tsx`, `ContactFormSheetPanel.tsx`, `ContactInboxPanel.tsx`, and `ContactMessageDrawer.tsx` into strict mode via `STRICT_OPT_IN_MARKERS`. Explicitly specified `ADMIN_CHECKBOX_CLASS` on `MediaLibraryGrid.tsx#L32`, `<AdminButton variant="ghost">` on `MediaPicker.tsx#L262`, `<AdminButton>` form pills on `ContactPanel.tsx#L238`, and `className={...}` before `onChange={(e) => ...}` across all modified Media/Contact `<select>`/`<input>` controls. |
| **2** | **Major** | [ContactPanel.tsx](../../../../cms/admin/src/features/contact/ContactPanel.tsx#L397) and [ContactInboxPanel.tsx](../../../../cms/admin/src/features/contact/ContactInboxPanel.tsx#L9) shared `onCountChange`, piping filtered `data.total` into `inboxUnreadCount` and corrupting the `Inbox` tab unread badge whenever search or status filters changed. | Extracted `refreshUnreadCount()` in `ContactPanel.tsx` calling `getContactInbox({ triage_status: 'unread', limit: 1 })` on mount and passed `onInboxMutated={refreshUnreadCount}` into `ContactInboxPanel.tsx`, triggering it on auto-`read`, manual triage, bulk triage, or deletion while keeping `contact-inbox-total` synced to filtered results ([admin_ops_ux_e2e.py](../../../../cms/scripts/admin_ops_ux_e2e.py#L77-L79)). |
| **3** | **Minor** | Modularizing [AdminShell.tsx](../../../../cms/admin/src/shell/AdminShell.tsx#L20-L27) below `450` LOC risked accidentally dropping exported router helpers/types (`isRouteAllowed`, `isViewAllowed`, `parseAdminRoute`, `parseAdminView`, `AdminView`, `ParsedRoute`) used across the app and `test-admin-navigation.mjs`. | Explicitly mandated preserving all `AdminShell.tsx#L20-L27` router re-exports in Section 1.4 and the Target Files table. |
| **4** | **Minor** | Clarify `expandedMenus` dependencies and chevron toggle behavior so route-sync additive merge keeps user-expanded sibling groups open without overriding manual group collapse on the active route. | Specified `useEffect` dependency list `[activeParentId, activeParentHasChildren]` with additive merge `prev[activeParentId] ? prev : { ...prev, [activeParentId]: true }`, parent link click merge, and `!isExpanded` chevron toggle preserving [admin_sidebar_ia_e2e.py](../../../../cms/scripts/admin_sidebar_ia_e2e.py) CUJ 3 manual collapse. |
| **5** | **Minor** | Align E2E line-level updates cleanly with concurrent Wave 2 P1-A edits in [editor_dashboard_media_ux_e2e.py](../../../../cms/scripts/editor_dashboard_media_ux_e2e.py). | Pinned exact line targets `editor_dashboard_media_ux_e2e.py#L194` (`.od-media-details-open` -> `[data-testid="media-details-drawer"]`) and `#L199` (`"Recent entries"` -> `"Recent drafts & edits"`, strictly disjoint from P1-A `#L156, #L162`), plus [contact_google_sheets_e2e.py](../../../../cms/scripts/contact_google_sheets_e2e.py#L277) (`"disabled"` -> `"Disabled"`). |

---

## Round 2 Audit & Governance Checks (`2026-12-07`)

- **Cross-Lane Conflict Check:** `0` backend/SQL changes, `0` new Rust/npm deps, `0` component or E2E overlap with P1-A (`single-edit-and-terms-flow`) or P1-C (`themes-and-ops-screens`); `MediaVariantsRegenerateCard.tsx`, `EmailProviderFields.tsx`, `SmtpSettingsPanel.tsx`, `App.tsx`, `router.ts`, `useAdminDirtyNavigation.ts`, and `styles.css` remain untouched.
- `python cms/scripts/check-plans.py`: **PASS**
- `python cms/scripts/check-plans.py --self-test`: **PASS** (`13` fixtures)
- `git diff --check origin/main...HEAD`: **PASS**
- Unresolved placeholder scan: **0 matches**
