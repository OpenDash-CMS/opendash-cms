# Design Tokens, Self-Hosted Assets, `functions.js` & Localization

## 1. `design_tokens` Compilation (Singular `--od-<group>-<key>`)

Declare brand tokens in `theme.json` under `design_tokens` (`colors`, `fonts`, `radii`, `spacing`, `shadows`). OpenDash automatically emits **singular** CSS variable prefixes (`color`, `font`, `radius`, `spacing`, `shadow`):

```html
<style id="od-theme-tokens">
  :root {
    --od-color-surface: #f7f9fb;
    --od-color-primary: #091426;
    --od-font-heading: OpenDash Display, system-ui, sans-serif;
    --od-radius-card: 8px;
    --od-spacing-container: 1200px;
    --od-shadow-card: 0 8px 24px rgba(9, 20, 38, 0.08);
  }
</style>
```

Reference `var(--od-color-primary)` or Tailwind's bridged `var(--od-token-color-primary)` inside `assets/style.css` — never plural `--od-colors-*`/`--od-fonts-*`/`--od-radii-*` — so site owners and `blueprint.json` (`design_tokens_override`) re-skin themes without editing CSS files.

### Canonical `--od-token-*` Bridge Keys (`tailwind-public.css`)

| `design_tokens` Path | Emitted CSS Variable | `tailwind-public.css` Bridge Variable |
| --- | --- | --- |
| `colors.primary` | `--od-color-primary` | `--od-token-color-primary` / `--od-token-primary` |
| `colors.primary-text` *(or `primary_text`)* | `--od-color-primary-text` | `--od-token-color-primary-text` |
| `colors.surface` | `--od-color-surface` | `--od-token-color-surface` / `--od-token-surface` |
| `colors.surface-alt` *(or `surface_alt`)* | `--od-color-surface-alt` | `--od-token-color-surface-alt` / `--od-token-surface-alt` |
| `colors.text` *(or `ink`)* | `--od-color-text` | `--od-token-color-text` / `--od-token-text` |
| `colors.muted` | `--od-color-muted` | `--od-token-color-muted` / `--od-token-muted` |
| `colors.border` | `--od-color-border` | `--od-token-color-border` / `--od-token-border` |
| `colors.contrast` | `--od-color-contrast` | `--od-token-color-contrast` / `--od-token-contrast` |
| `colors.contrast-text` *(or `contrast_text`)* | `--od-color-contrast-text` | `--od-token-color-contrast-text` / `--od-token-contrast-text` |
| `colors.accent` | `--od-color-accent` | `--od-token-accent` |
| `fonts.heading` / `fonts.body` | `--od-font-heading` / `--od-font-body` | `--od-token-font-heading` / `--od-token-font-body` |
| `radii.card` *(or `lg`)* / `radii.button` *(or `md`)* | `--od-radius-card` / `--od-radius-button` | `--od-token-radius-card` / `--od-token-radius-button` |
| `spacing.container-narrow` *(or `container_narrow`)* | `--od-spacing-container-narrow` | `--od-token-container-narrow` *(default `45rem`)* |
| `spacing.container-boxed` *(or `container_boxed` / `container`)* | `--od-spacing-container-boxed` | `--od-token-container-boxed` *(default `76rem`)* |
| `spacing.container-wide` *(or `container_wide`)* | `--od-spacing-container-wide` | `--od-token-container-wide` *(default `92rem`)* |
| `spacing.container-gutter` *(or `container_gutter`)* | `--od-spacing-container-gutter` | `--od-token-container-gutter` *(default `1rem` / `1.5rem` / `2rem`)* |

> **Container Contract Rules:**
> - `core/section` applies `--od-token-container-gutter` as `padding-inline` on the outer `<{tag}>` (keeping surfaces/backgrounds full-bleed) and `--od-token-container-{narrow,boxed,wide}` + `margin-inline: auto` on `> .od-section-inner`, while user `padding` on `.od-section-inner` never disables the viewport gutter.
> - Use single-element `.od-container` only for `<main>` containers whose child `core/section`s use `content_width: "full"` (avoid nesting `boxed` sections inside `.od-container`). Use `"bleed": true` or `"content_width": "full"` for true edge-to-edge sections, and declare length units (e.g. `"1200px"`, `"76rem"`, `"0px"`) for `container-*` tokens.

---

## 2. Offline Zero-Node Tailwind CSS v4 Runtime & Self-Hosted Assets

1. **Tailwind CSS v4 Offline Runtime (Recommended for Stitch Conversions!):**
   - Set `"tailwind": "runtime"` in `theme.json` to load OpenDash's bundled **100% offline zero-Node Tailwind CSS v4 browser runtime** (`/assets/opendash-tailwind-runtime.js`).
   - Supports arbitrary Stitch classes (`aspect-[4/5]`, `lg:grid-cols-[7fr_5fr]`, custom colors) and `<style type="text/tailwindcss">@theme { --color-surface: #f7f9fb; }</style>` in both Public Frontend and Studio Live Preview — with **zero** `cdn.tailwindcss.com` requests and **zero** Node.js build step!
   - Use `"tailwind": "core"` (default via `core_tailwind: true`) for lightweight pre-compiled `opendash-tailwind.css`, or `"tailwind": "none"` for standalone custom CSS.
2. **Zero External Font/Icon CDNs:**
   - Package `.woff2` subsets (including Latin + Vietnamese coverage when targeting `en`/`vi`) in `assets/fonts/` with `FONT-LICENSES.txt`.
   - Use relative URLs inside `assets/style.css`: `url('./fonts/inter-latin-vietnamese.woff2') format('woff2')` with `font-display: swap`.
3. **Enqueuing Styles & Scripts in `theme.json`:**
   ```json
   "styles": [
     { "handle": "theme-main", "src": "assets/style.css" }
   ],
   "scripts": [
     { "handle": "theme-site", "src": "assets/site.mjs", "location": "footer", "strategy": "defer", "module": true }
   ]
   ```
   - Relative ES module imports (`import { initDrawer } from './drawer.mjs'`) inside `assets/*.mjs` work seamlessly when `"module": true`.

---

## 3. `functions.js` (Boa JS Runtime)

Use `functions.js` at the theme root only when server-side hooks, filters, custom actions, or extension routes are needed.

1. **Bidirectional Manifest & Size Requirement:**
   - If `functions.js` exists (`<= 2 MiB`), `theme.json` **must** declare `"functions": { ... }` (at minimum `"functions": {}`).
   - If `functions.js` does **not** exist, `theme.json` **must omit** `"functions"`.
2. **Boa Script Mode, Top-Level Rules & Exact Callback Signatures:**
   - `functions.js` runs in **Boa script mode** inside `--plugin-worker`, **not** as an ES module. **Never write `export` or `import` syntax!**
   - Register handlers at top level only; **never invoke Host Ops (`od.kv.*`, `od.content.*`, `od.emit`, etc.) at top level** (`top_level_host_call_forbidden`). All Host Ops run **synchronously** (do **not** write `await od.kv.get(...)`).
   - Use canonical slash event names (`"content/after_save"`, `"filter:seo/head"`), and match each dispatch mode's exact callback signature:
     - **Lifecycle Hooks, Actions, Routes & Built-in Core Filters** (`od.on`, `od.addAction`, `od.addRoute`, plus core filters in `_CORE_FILTERS`) receive **`(env)`** (`OdEnvelope`: `{ envelope_version, kind, event, occurred_at_ms, correlation_id, locale, principal, dispatch_depth, payload }`).
     - **Custom Filters (`filter:<namespace>/<event>` via `od.applyFilters`)** receive **3 arguments `(value, context, env)`** and return the transformed value *(note: `cms/sdk/js/opendash.d.ts` currently types the 1-arg `OdEnvelope` signature; JS runtime passes `(out, context, env)` for custom filters)*.
     ```javascript
     od.on("content/after_save", (env) => {
       const p = (env && env.payload) || {};
       od.kv.set("last_saved_slug", p.slug || "");
     });

     od.addFilter("filter:seo/head", (env) => {
       const p = (env && env.payload) || {};
       return Object.assign({}, p.head || {}, { robots: "index,follow" });
     });

     // Package 4 priority + custom filter (value, context, env):
     od.addFilter("filter:acme_theme/card_badge", (value, context, env) => {
       return value || "Featured";
     }, 5);
     ```
3. **Built-in Hooks/Filters, Package 4 Custom Bus & Theme Boundaries:**
   - **12 Core Hooks:** `page/after_save`, `content/before_save`, `content/after_save`, `content/after_delete`, `content/after_publish`, `content/after_unpublish`, `contact/after_submit`, `plugin/manual_run`, `plugin/after_enable`, `plugin/after_disable`, `settings/after_save`, `theme/after_activate`.
   - **7 Core Filters:** `filter:content/prepare_save`, `filter:contact/before_submit`, `filter:seo/head`, `filter:entry/view`, `filter:render/head`, `filter:render/footer`, `filter:render/slot`.
   - **Package 4 Capabilities:** `HookSubscriptionDecl` accepts plain strings or `{ "event": "<ns>/<name>", "priority": 5 }`; `od.emit(event, payload)` and `od.applyFilters(filterName, value, context?)` require `functions.permissions.custom_hooks_emit` + capability `"custom_hooks"` (custom hooks/priority automatically upgrade the runtime envelope schema to `4`). `od.customer.*`, `od.media.*`, `od.taxonomy.*`, rich `od.content.list`, `od.mail.send`, and `od.crypto.*` are also supported when declared.
   - **Effective Permissions & Strict Theme Limits:** Active Theme `functions.js` automatically receives public content/taxonomy/media/site-options read and theme-scoped `kv_read`/`kv_write`. Sensitive capabilities (`http`, content mutations, `customer_read`/`customer_write`, `media_write`, `taxonomy_write`, `mail_send`) must be declared in `functions.permissions`. Themes **forbid** `od.db.*`, `cron` / `od.onCron`, `admin_extensions.admin_pages`, and `content_trash_read` / `content_restore` / `content_purge`.

---

## 4. Theme Localization (`languages/`)

1. Keep English (`"default_locale": "en"`) as the source `msgid` in templates (`{{ __("Read Quickstart", "my-theme") }}`) and `theme.json` / `block.json` labels.
2. **Local CLI Compilation & Automatic Server `.po` → `.mo` Sync:**
   - **Offline / Local:**
     ```bash
     opendash --l10n-extract themes/<slug> --out themes/<slug>/languages/<slug>.pot --domain <slug>
     opendash --l10n-compile themes/<slug>/languages/<slug>-vi.po --out themes/<slug>/languages/<slug>-vi.mo --pot themes/<slug>/languages/<slug>.pot
     ```
   - **Remote MCP / REST (`/api/v1/themes/{slug}/files/*` & `reload_theme`):** Whenever you write/update `languages/<stem>.po` (single or batch) or run `reload_theme`, the server automatically compiles and merges the sibling `languages/<stem>.mo` binary into the package and `CatalogRegistry` before validation runs; deleting a `.po` automatically deletes its sibling `.mo`. Direct raw `.mo` uploads over remote APIs are not needed (`32`-file limit under `languages/`).
