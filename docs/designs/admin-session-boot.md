# Admin session bootstrap

- **Status:** Implemented
- **Approved By:** Owner (Thiên Trần)
- **Approval Evidence:** 2026-12-21 · “Mình duyệt hướng này nhé. Bạn làm EGM gọn, triển khai trọn gói, chạy Tier 1 và E2E desktop/mobile.”
- **Goldfish Review:** One independent readiness pass, no Blocker or Major. Adopt AbortSignal and isolate post-login loading from the identity check. Test delayed plugins.
- **Author:** Aster · feat/admin-fixes · b9bad856

## Detailed Implementation Plan

### S01 — Resolve initial identity before rendering Admin

Gate the initial React tree in AppContent before OAuth and AdminShell. While GET /auth/me is pending, show a neutral surface with the existing OpenDash mark and translated status after 200 ms. On success hand off immediately to existing session activation including mandatory 2FA and keep the deep link subject to existing route guards. Only 401 enters guest flow. Transport and server failures show an accessible localized error and retry. Cancel stale checks on cleanup. Preserve post-boot logout, draft recovery, setup, reset and sign-in. No persisted identity, API contract, DB or permission changes.

### Verification Plan

Run Tier 1, Admin production build and isolated Chrome at desktop and 390×844. Observe DOM during delayed valid reload, guest, expired session, network failure, 5xx and recovery. Check route, delayed indicator, normal login and mandatory 2FA. No PR or deployment.

### Verification results · 2026-12-21

- Tier 1 passed all 17 static gates. Admin passed 201 tests, typecheck and production build. The changed-file runner selected no Rust targets. Debug binary built with locked dependencies.
- Chrome passed [session_boot_e2e.py](../../cms/scripts/e2e/admin/session_boot_e2e.py) at 1440×900 and emulated 390×844. A DOM observer checked guest UI insertion across reload and retry. Tested a revoked cookie, delayed auth and plugins, network abort, HTTP 503, malformed payload, and simulated mandatory 2FA.
- Additional auth_security_reset_2fa_sessions_e2e.py reached the final HTTP assertion and failed on three 401 responses from GET /api/admin/updates/summary on both the baseline main debug binary and this branch. An instrumented rerun also observed a 401 from /api/admin/users. No assertion exemptions added.
- Focused drift review found no differences in S01.

### S02 — Updates Summary across login and logout

Owner requested the Updates Summary 401 fix on the same branch on 2026-12-21. During rapid sign-in and sign-out, a trace showed two concurrent Summary fetches on Dashboard login, with pending responses arriving after sign-out. Reuse one in-flight request across the sidebar, Dashboard and package hints. Bind background reads to an eligible admin session. Retire pending summary and package status reads before logout and on user change or unmount. Resume after failed logout only for the original active session. Keep refresh on route, focus, inventory and policy changes. Preserve the independent System Overview refresh and timeout, server permission checks and the strict HTTP assertions.

Verification covers a held Summary, failed and successful logout, sign-in again, invalidation and mobile navigation. Rerun the original password reset, 2FA and sessions regression unmodified.

### S02 verification · 2026-12-21

- One focused Goldfish pass. Addressed the risk of reactivation by focus or inventory during logout and stale resume after a session change. No drift found in the scoped review.
- All 17 Tier 1 checks, Admin typecheck and production build passed. The changed-file runner selected no Rust targets.
- The unmodified auth_security_reset_2fa_sessions_e2e.py passed, including its unexpected HTTP error assertion. The S01 Summary failure did not recur.
- session_boot_e2e.py passed on Chrome desktop and emulated mobile. A held fetch verified one request per Dashboard login, cancellation before logout, suppression during logout, recovery after HTTP 503, inventory refresh and re-login.
- system_performance_e2e.py passed in English and Vietnamese at 1280 and 390 pixels, including editor access checks and restart.
