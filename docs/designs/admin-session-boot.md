# Admin session bootstrap

- **Status:** Approved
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
