# ADR-0020 — Open-by-Default Trusted Extensions & AI-First CMS Architecture

**Owner:** Owner / Orion · **Date:** 2026-11-28 · **Status:** ACCEPTED (Owner approved Phase 1 on 2026-11-28; [Phase 1 spec](../designs/open-theme-engine-and-p0-dx.md)).

## Context

Up through baseline `4bd2427` (migrations `0001`–`0063`), OpenDash CMS treated Admin-installed Themes, Declarative Blocks, and Plugins with a **Zero-Trust Sandbox** model inherited from M5/M6 ([`M5_THEME_TEMPLATES.md`](../archive/contracts/M5_THEME_TEMPLATES.md), [`M6_PLUGIN_EXTENSIONS.md`](../archive/contracts/M6_PLUGIN_EXTENSIONS.md), [`CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md)):

- Theme templates and declarative blocks were constrained by paranoid C-SEC bans (`UndefinedBehavior::Strict`, no `{% include %}`/`{% extends %}`/`{% macro %}`, no `tojson`, no `<form method="post">`, no `<style>`/`style="..."` interpolation, no relative CSS `url('./...')` or `data:image/svg+xml`, hardcoded 48-icon set, build-time frozen Tailwind CSS, opaque `&'static str` errors stripping line/column context, strict `default-src 'none'` CSP omitting `font-src` and `connect-src`).
- Plugins were locked behind single-file packaging without static assets, strict `ERR_MIXED_WRITE_SCOPE` / 1-write caps, no Cron, no SMTP host op, ephemeral process-per-call overhead, and minimal Admin UI surfaces.
- On 2026-11-28, following a full codebase DX audit, the Owner approved transitioning OpenDash to an **Open-by-Default Trusted Extension Model** so third-party developers and AI Agents can build themes, plugins, and complete websites effortlessly in a few prompts while preserving core data integrity and deployment simplicity.

## Decision

Adopt the **Open-by-Default, Safe-at-the-Right-Boundary** security and extensibility architecture across a 4-Phase roadmap:

### 1. Explicit Trust Boundary Matrix

| Surface / Actor | Trust Classification | Enforcement & Guardrails |
|---|---|---|
| **Active Themes, Folder Themes, Theme/Plugin `block.json` + `render.html`, `functions.js`, Plugins (`plugins/<slug>/` or ZIP)** | **Trusted (Admin-installed extensions)** | Full standard MiniJinja (`macro`, `include`, `extends`, `block`, `tojson`, lenient undefined, `AutoEscape::Html` default), unrestricted standard HTML5/CSS/JS/SVG/forms/embeds, relative CSS URLs, custom icons, folder discovery, and structured `file:line:col` diagnostics. Guarded against **DoS & host filesystem escape** via resource caps (fuel, recursion depth, memory, file size), path-traversal/symlink checks, and **1-click Safe Mode recovery**. |
| **Visitor / Anonymous Inputs** (`contact`, `?s=`, public extension POST bodies, comment/form inputs) | **Untrusted** | Strict server-side validation, HTML escaping/sanitization, rate limiting, and honeypot/dedup protections unchanged. |
| **Editor Content (`RichText` fields, classic body HTML, Media ACL, Auth/RBAC/CSRF, SQLite layer)** | **Core-Enforced Invariant** | `opendash_core::richtext::sanitize_richtext` unchanged for untrusted content; `require_session`/`require_admin` + CSRF (`require_*_with_csrf`); `AdmittedMutation` (`SiteCoordinator`); 100% SQL in `storage/`; `draft` vs `published` and Media ACL preserved; data preservation across theme switch / plugin disable (`RegistryCatalog`); single-binary Rust + SQLite (`opendash`) with zero external infrastructure; encrypted Backup/Restore durability preserved. |

### 2. Supersession Scope (Incremental per Verified Phase)

- **Phase 1 ([`open-theme-engine-and-p0-dx.md`](../designs/open-theme-engine-and-p0-dx.md)):** Supersedes paranoid theme/block C-SEC HTML/CSS/MiniJinja/form restrictions in [`M5_THEME_TEMPLATES.md`](../archive/contracts/M5_THEME_TEMPLATES.md) and [`CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md) §6 (`C-SEC`), replaces build-time/ZIP-only theme workflow with Folder-Based Themes + Dev Auto-Reload + `file:line:col` diagnostics, opens practical Public CSP defaults (`font-src`, `connect-src`, configurable extra origins), fixes P0 bugs (backup `plugins/revisions/`, plugin & theme l10n, AS/Rust SDK parity, duplicate `ContentAfterSave`, starter JS), and adds Plugin Logs UI + Theme/Plugin Uninstall (`DELETE`).
- **Phase 2 (AI-First Website Engine — future spec):** Admin API Tokens (Bearer), declarative `Site Blueprint` (`blueprint.json` + `opendash apply`), built-in MCP Server (`opendash mcp` + `/mcp`), JSON Schemas (`*.schema.json`), `opendash docs --ai`, and Design Tokens for Starter/Core Blocks.
- **Phase 3 (Open Plugin Platform — future spec):** Folder-based `plugins/<slug>/`, Plugin static `assets/**`, Warm Worker Pool, Boa JS standard helpers (`console`, `od.crypto`, `URL`, multi-file/async), batch writes / scoped storage / `content.query` / `email.send` / `Cron` / persistent SQLite job queue / Full REST routes / functional Admin UI & Dashboard Widgets (updating [`PLUGIN_ABI.md`](../contracts/PLUGIN_ABI.md), [`M6_PLUGIN_EXTENSIONS.md`](../archive/contracts/M6_PLUGIN_EXTENSIONS.md), and [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md) §7).
- **Phase 4 (Dev CLI & SDK Distribution — future spec):** Subcommands (`--help`, `new`, `pack`, `check`, `serve --dev`, `logs --follow`), JS offline test harness, and standalone publishable `opendash-plugin-sdk` + `@opendash/sdk`.

## Consequences

- **Positive:** Theme/block authors and AI Agents can write standard HTML5/CSS/MiniJinja immediately without fighting artificial template bans or opaque error strings; Folder Themes enable instant filesystem authoring + live browser reload; P0 production bugs (broken plugin backups, blocked `.woff2` fonts, dropped plugin l10n, missing plugin logs/uninstall) are eliminated.
- **Trade-offs:** Admins are responsible for trusting themes/plugins they install (identical to WordPress/Ghost/Astro). Anti-DoS budgets (`TEMPLATE_FUEL_LIMIT`, worker memory/deadline limits, file caps) and Safe Mode (`recovery_safe_mode` / `--safe-mode` rescue) mitigate accidental infinite loops or broken templates without locking down valid web features.
- **Compatibility:** Existing Theme Format V1 ZIP packages (`opendash-starter`, `sample-theme`, `theme-moc-studio`), Studio 41 Core Blocks, Unified Field Schema V1, and Backup/Restore archives remain 100% compatible.

---

## Amendment (2026-12-05) — Complete Open Extension & Content Freedom (3-Package Roadmap)

Theo chỉ đạo ngày 2026-12-04/2026-12-05 của Owner nhằm đưa OpenDash đạt độ mở tương đương WordPress/Craft cho developer, user và AI Agent dựng theme, nội dung và plugin quy mô lớn (bao gồm e-commerce kiểu WooCommerce) mà không bị cản trở bởi các lớp kiểm duyệt tĩnh hay giới hạn runtime chặt:

1. **Trusted Extensions & Declarative Blocks Open-by-Default (`Package 1` — [open-theme-content-and-query-freedom.md](../designs/open-theme-content-and-query-freedom.md), đã được Owner duyệt Bước 4 ngày 2026-12-05):**
   - Gỡ bỏ các luật chặn tĩnh còn sót của C-SEC (`template_sec` HTML/CSS/URL/filter/event/`@import` ngoài/`| safe` trong block) đối với code do Admin cài đặt (Theme & Theme/Plugin Declarative Blocks), chỉ giữ kiểm tra cú pháp MiniJinja kèm chẩn đoán `file:line:col`, `AutoEscape::Html` mặc định (hỗ trợ `| safe` tường minh), chống path-traversal/symlink và `Safe Mode`. Giữ nguyên đường `untrusted` cho input của khách vãng lai (`contact`, `?s=`, public forms).
   - Đặt mặc định Public Frontend CSP sang `Off` (cấu hình được `Off | Permissive | Strict`), giữ nguyên CSP chặt trên `/admin/*` và `/api/admin/*`.
   - Nới lỏng `<!-- od:layout -->` (cho phép đặt ở bất kỳ phần tử HTML/khối MiniJinja hoặc viết thuần `{{ od_content() }}`), mở `core/template-part` trong Page Builder, tích hợp `@tailwindcss` v4 browser runtime offline (`/assets/opendash-tailwind-runtime.js`), bổ sung hàm query toàn cục (`od_query`, `od_entry`, `od_terms`, `od_menu`, `od_option`, `od_site_option`), alias `featured_image`, và bật chế độ `unfiltered_html` (mặc định bật cho `Admin` và `Editor`, cấu hình được; nâng trần RichText từ `32 KiB`/`64 KiB` lên `4 MiB` / Builder `8 MiB`).
2. **High-Speed Open Plugin Engine, SQLite & Full HTTP/Mail/Crypto (`Package 2` — Spec tiếp theo):** Warm Worker Pool / in-process JS+Wasm, multi-file ESM, bỏ trần quota cứng, bảng SQLite riêng `od.db` (migrations + transaction), bỏ `ERR_MIXED_WRITE_SCOPE`, custom clean HTTP routes/cookies/`302`/webhooks/binary, `od.mail.send`, `od.crypto`, và Live-Editable Folder Plugins + Admin Code Editor/MCP.
3. **Plugin Admin UI, Metaboxes, Customer Accounts & Plugin Templates (`Package 3` — Spec tiếp theo):** Custom Admin Pages trên sidebar, Entry/Product Metaboxes tùy biến, vai trò `Customer` + Guest Session tách biệt `/admin`, và cơ chế Plugin Fallback Templates cho phép Theme ghi đè (`Theme Override → Plugin Default → Core Fallback`).

### Amendment (2026-12-15 — Pre-V1 Retirement of `render_trusted_html: false` / `TemplateTrustMode`)

- Per Owner-approved spec [`pre-v1-legacy-retirement.md`](../designs/pre-v1-legacy-retirement.md), `TemplateTrustMode` and the plugin opt-out flag `functions.render_trusted_html: false` (`validate_untrusted_extension_html_fragment`, `render_untrusted_html`, `argon2` dependency in `opendash-template-sec`) have been **retired**.
- All validated Theme and Plugin template surfaces execute through the single trusted MiniJinja policy in `opendash-template-sec` (`AutoEscape::Html`, fuel/recursion caps, AST allowlists, HTML5/CSS normalizer), while visitor/anonymous inputs (`contact`, `?s=`, public forms/requests) and `sanitize_richtext` remain untrusted and sanitized on every boundary.
