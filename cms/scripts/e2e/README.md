# Browser E2E Suites & Helpers (`cms/scripts/e2e/`)

All Playwright browser suites (`*_e2e.py`), runnable E2E baselines/checks, and their shared step modules live under `cms/scripts/e2e/` grouped by domain:

- [`admin/`](admin): Admin navigation, RBAC, i18n/L10n, auth security/2FA, redirects/404, Contact/Google Sheets, direct storage, data import (WXR & Wave 2 Commerce), Update Center, SEO & ops journeys (`23` files).
- [`content/`](content): Entries, Single Edit, Quick Edit, Bulk Actions, Trash/Restore, Revisions/Autosave, TinyMCE, Media Library, ACF Content Structure & Field Controls (`18` files).
- [`studio/`](studio): OpenDash Studio Builder V2, recursive AST, template parts/regions/components, Core blocks, block experience (BX01–BX12), Field Sets Waves 1–3, patterns, interactive pack & tokens (`22` files).
- [`themes/`](themes): Live-editable folder themes, theme lifecycle, portability/Blueprints, builder queries, layouts, source media, remote discovery & theme safety (`11` files).
- [`commerce/`](commerce): Commerce core/Phase 2/3, transactions, attributes, context, storefront UX, baseline fixtures, conditional shop media & baseline SQLite check (`12` files).
- [`plugins/`](plugins): Open Plugin Platform, extensibility P4 hooks/jobs/media, plugin admin UI/metaboxes/customer accounts & plugin icons (`4` files).
- [`ecosystem/`](ecosystem): Agent REST API v1, MCP v2, OAuth 2.1/DCR, Cloud Template Library, Hub Publisher & Remote Website Builder (`6` files).

## Running Suites

Always run E2E scripts against isolated temporary `OPENDASH_SITE_ROOT` servers—never against the root demo database (`database/`) or port `18766`.

```bash
# Discover suites across all 7 domains
python3 cms/scripts/run-e2e.py --list

# Validate syntax, __file__ depths, and module imports
python3 cms/scripts/run-e2e.py --check-imports
python3 cms/scripts/run-e2e.py --self-test

# Run a single suite or domain through the unified runner
python3 cms/scripts/run-e2e.py --suite direct_storage --binary cms/target/debug/opendash
python3 cms/scripts/run-e2e.py --domain plugins --binary cms/target/debug/opendash

# Or invoke a domain script directly (`_env.py` configures sys.path automatically)
python3 cms/scripts/e2e/admin/direct_storage_e2e.py --binary cms/target/debug/opendash
```
