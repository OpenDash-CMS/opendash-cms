# Working research & EGM Drift Reports

Lưu các ghi chú nghiên cứu đang mở, tài liệu vận hành CoS còn dùng, thử nghiệm EGM và các báo cáo `/egm-drift-report` sau mỗi Design Spec (`docs/designs/`). Luôn tham chiếu [`../templates/RESEARCH.md`](../templates/RESEARCH.md) khi tạo ghi chú nghiên cứu mới.

## Báo cáo Drift EGM (`2026-11-21` – `2026-11-26`)

- [Spec 1 Drift Report (2026-11-21)](2026-11-21_SPEC1_DRIFT_REPORT.md)
- [Spec 2 S01–S03 Drift Report (2026-11-21)](2026-11-21-spec2-closure/2026-11-21_DRIFT_REPORT.md)
- [Spec 2 Post-Conformance Drift Report (2026-11-22)](2026-11-22-spec2-closure/2026-11-22_DRIFT_REPORT.md)
- [Admin Style A Drift Report (2026-11-22)](2026-11-22_ADMIN_STYLE_A_DRIFT_REPORT.md)
- [Declarative Block Engine Drift Report (2026-11-22)](2026-11-22_DECLARATIVE_BLOCK_ENGINE_DRIFT_REPORT.md)
- [OpenDash Studio Drift Report (2026-11-22)](2026-11-22_OPENDASH_STUDIO_DRIFT_REPORT.md)
- [WordPress Permalinks Drift Report (2026-11-22)](2026-11-22_WORDPRESS_PERMALINKS_DRIFT_REPORT.md)
- [Starter URL Delta — Goldfish Review (2026-11-23)](2026-11-23-starter-url-delta/goldfish_review_report.md)
- [Studio UX Upgrade Drift Report (2026-11-23)](2026-11-23_STUDIO_UX_UPGRADE_DRIFT_REPORT.md)
- [Tailwind Starter Drift Report (2026-11-23)](2026-11-23_TAILWIND_STARTER_DRIFT_REPORT.md)
- [Multilingual Content & Theme L10n Drift Report (2026-11-24)](2026-11-24_MULTILINGUAL_DRIFT_REPORT.md)
- [Spec 2 Plugin Hooks & Projections Drift Report (2026-11-24)](2026-11-24_SPEC2_PLUGIN_HOOKS_DRIFT_REPORT.md)
- [Spec 3 Dual SDK Drift Report (2026-11-24)](2026-11-24_SPEC3_DUAL_SDK_DRIFT_REPORT.md)
- [Starter Specs Drift Report (2026-11-24)](2026-11-24_STARTER_SPECS_DRIFT_REPORT.md)
- [Theme Ergonomics & C-SEC Helpers Drift Report (2026-11-24)](2026-11-24_THEME_ERGONOMICS_DRIFT_REPORT.md)
- [Admin i18n & Multilingual Settings Drift Report (2026-11-25)](2026-11-25-admin-i18n-drift-report.md)
- [CMS README Bootstrap Drift Report (2026-11-25)](2026-11-25_CMS_README_BOOTSTRAP_DRIFT_REPORT.md)
- [Theme Chrome, Cache & Safe Icons Drift Report (2026-11-25)](2026-11-25-theme-chrome-cache-icons-drift-report.md)
- [Trusted Theme JS/SVG & Asset Enqueue Drift Report (2026-11-25)](2026-11-25-trusted-theme-js-svg-enqueue-drift-report.md)
- [Phase 2 Legacy Retirement Drift Report (2026-11-26)](2026-11-26-phase2-legacy-retirement-drift-report.md)
- [Unified JS Runtime, Render/Route Hooks & Dev Mode Drift Report (2026-11-26)](2026-11-26-unified-js-runtime-drift-report.md)
- [Entry Lifecycle, Bulk Actions & Quick Edit Drift Report (2026-11-26)](2026-11-26-entry-lifecycle-drift-report.md)

## Ghi chú CoS Dispatch & EGM Pilot

- [CoS One-Shot Adapter (2026-11-12)](2026-11-12-cos-one-shot-adapter.md)
- [CoS PR Dispatch Plan (2026-11-13)](2026-11-13-cos-pr-dispatch-plan.md)
- [Aster CoS Post-Review (2026-11-19)](2026-11-19-aster-cos-post-review.md)
- [CoS Resume Protocol (2026-11-19)](2026-11-19-cos-resume.md)
- [EGM Builder Pilot (2026-11-20)](egm-builder-pilot-2026-11-20/README.md)

> Các tài liệu nghiên cứu G1/G2 và POC trước EGM (2026-11-11 – 2026-11-18) đã được dọn về Git history.

- [Admin UX Gói 1 Drift Report (2026-11-29)](2026-11-29-admin-ux-safety-bugfixes-drift-report.md) — 0 Blocker / 0 Major; đã kiểm tra lại sau Implemented và đóng Verified tại PR #639 (`9606d7d9`).

- [Admin UX Gói 2 Drift Report (2026-11-30)](2026-11-30-admin-editor-dashboard-media-ux-drift-report.md) — đối chiếu phạm vi thiết kế đã duyệt sau các sửa lỗi review.

- [Studio, Themes & Patterns UX Gói 3 Drift Report (2026-11-30)](2026-11-30-studio-themes-patterns-ux-polish-drift-report.md) — scoped review sau S01–S04; Major ở Pattern Library đã đóng sau lượt E2E sạch 15/15; xem biên bản kiểm chứng.

- [Gói 4 scoped drift report (2026-11-30)](2026-11-30-admin-ops-contact-settings-plugins-ux-drift-report.md) — no open design Blocker/Major after remediation; two historical Minor limitations have S06 remediation Verified after PR #644 (`9a6e2d9f`), tested source `9d669e9f` (see [follow-up verification](../../docs/verification/2026-11-30-package4-ux-followups.md)); final runtime verification completed (Chrome 19/19), Verified after PR #642 (`cf952dc4`). Tier 2 not run; SMTP/plugin schema acceptance limits are recorded in the verification report.
