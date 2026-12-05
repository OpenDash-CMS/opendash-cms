# Design Tokens, Self-Hosted Assets, `functions.js` & Localization

## 1. `design_tokens` Compilation (`--od-<group>-<key>`)

Declare brand tokens in `theme.json` under `design_tokens` (`colors`, `fonts`, `radii`, `spacing`, `shadows`). OpenDash automatically emits:

```html
<style id="od-theme-tokens">
  :root {
    --od-colors-surface: #f7f9fb;
    --od-colors-primary: #091426;
    --od-fonts-heading: OpenDash Display, system-ui, sans-serif;
    --od-radii-card: 8px;
    --od-spacing-container: 1200px;
  }
</style>
```

Reference `var(--od-colors-primary)` inside `assets/style.css` so site owners and `blueprint.json` (`design_tokens_override`) can re-skin the theme without editing CSS files.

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

1. **Bidirectional Manifest Requirement:**
   - If `functions.js` exists, `theme.json` **must** declare `"functions": { ... }` (at minimum `"functions": {}`).
   - If `functions.js` does **not** exist, `theme.json` **must omit** `"functions"`.
2. **Boa Script Mode (NO ES Module `export`):**
   - `functions.js` runs in Boa script mode inside the isolated worker, **not** as an ES module.
   - **Never write `export function ...` or `export default`!** Register handlers via the global `od` object:
     ```javascript
     od.on("content.after_save", async (ctx) => {
       await od.kv.set("last_saved_slug", ctx.slug);
     });

     od.addFilter("seo.title", (title, ctx) => {
       return title;
     });
     ```
3. **Effective Permissions:**
   - Active Theme `functions.js` automatically receives public content/taxonomy/media/site-options read and theme-scoped `kv_read`/`kv_write`.
   - Sensitive capabilities (`http` egress hosts, content mutations) must be explicitly declared in `functions.permissions` (note: `content_trash_read`, `content_restore`, and `content_purge` are plugin-only and forbidden on themes).

---

## 4. Theme Localization (`languages/`)

1. Keep English (`"default_locale": "en"`) as the source `msgid` in templates (`{{ __("Read Quickstart", "my-theme") }}`) and `theme.json` / `block.json` labels.
2. Extract and compile catalogs via OpenDash CLI:
   ```bash
   opendash --l10n-extract themes/<slug> --out themes/<slug>/languages/<slug>.pot --domain <slug>
   opendash --l10n-compile themes/<slug>/languages/<slug>-vi.po --out themes/<slug>/languages/<slug>-vi.mo --pot themes/<slug>/languages/<slug>.pot
   ```
