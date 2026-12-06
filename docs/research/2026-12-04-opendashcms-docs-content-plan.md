# Content Architecture & Rollout Plan for `opendashcms.com/docs`

- **Date:** 2026-12-04
- **Target Platform:** Live `https://opendashcms.com/docs` (OpenDash CMS single-binary site, theme `opendashcms-theme`)
- **Truth Baseline:** Verified against repository `origin/main` (`6126d3f9a`) and `opendashcms-theme`
- **Owner Decisions Approved:** English (`en`) first for Wave 1 (`18` pages); Diataxis 6-pillar IA (`user-guide` and `reference` renamed cleanly with `301` redirects); `opendashcms-theme/docs-code` Studio block + real WebP screenshots + 0-CDN ASCII/layout diagrams.

---

## 1. Documentation Mission & Technical Constraints

Unlike internal specifications inside this repository ([`docs/product/PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md), [`docs/contracts/`](../contracts/CORE_FOUNDATION.md), [`docs/architecture/CMS_ARCHITECTURE.md`](../architecture/CMS_ARCHITECTURE.md)), `opendashcms.com/docs` is public user and developer documentation running directly on OpenDash CMS (`doc` hierarchical CPT with `rewrite_base: "docs"`, `default_sort: "menu_order_asc"`, and `doc_section` taxonomy with `rewrite_base: "docs-section"`).

Every guide must satisfy these platform invariants observed in the live codebase and theme:

1. **Zero Drift from Implemented V1 Behavior:** No invented benchmarks (RPS/latency), no fabricated social proof, no unverified license names (refer cleanly to Open Source), and explicit labeling of **Out of Scope for V1** boundaries (e-commerce, screenshot-to-page AI generation, multi-step editorial approval workflows, Mode 1 Template Override revisions/autosave, `flexible_content`, nested repeaters deeper than 1 level, public multi-facet filtering beyond search, and multi-domain/subdomain locale routing).
2. **Authoring Mode Split (`Studio Mode 2` vs `TinyMCE RichText`):**
   - [`sanitizer.rs`](../../cms/crates/opendash-core/src/richtext/sanitizer.rs) strips `class` attributes and non-whitelisted tags in classic HTML, so classic TinyMCE preserves `h2`-`h4`, `table`, `blockquote`, `pre>code`, links, and media only.
   - Use **Studio Mode 2** (`content_mode: "builder"`) when a guide needs `opendashcms-theme/docs-callout`, `opendashcms-theme/docs-code` (filename + language badge + copy button), or interactive `core/tabs` (`core/tab-panel`).
   - Use **TinyMCE RichText** (`content_mode: "editor"`) for narrative conceptual docs, tables, and plain `<pre><code>` blocks (which `code-copy.mjs` automatically enhances with a copy header).
3. **Reader Infrastructure (`opendashcms-theme`):**
   - Left sidebar pulls from the hierarchical `odc_docs_sidebar` Menu (`8` levels max, `200` items max, drafts hidden automatically, active/ancestor auto-expanded).
   - Right TOC (`docs-reader.mjs`) dynamically extracts `h2` and `h3` headings inside `.odc-doc-content` when `>= 2` headings exist, folding Vietnamese/diacritic slugs cleanly. Every doc should include at least 3-5 structured `h2`/`h3` sections.
   - Bottom Previous/Next pagination derives from leaf order in `odc_docs_sidebar`, so `menu_order` and sidebar ordering must match the curriculum sequence.
   - Live search queries `GET /api/public/search?s=<q>&limit=10&locale=<code?>&type=doc` backed by SQLite FTS5.
4. **C-SEC Compliance:** Zero inline `<script>`, zero inline `<style>`, zero external JS/CSS CDN dependencies (`0` Mermaid CDN script tags). Visual architecture uses HTML/CSS schematic cards, pure ASCII trees, or locally hosted optimized WebP screenshots in the Media Library.

---

## 2. Information Architecture (6 Diataxis Pillars)

Canonical slugs standardize User Guide and Reference alongside the four existing sections:

| Order | `doc_section` Slug | Title | Diataxis Role | Previous Slug Redirect (`301`) |
| --- | --- | --- | --- | --- |
| 10 | `getting-started` | Getting Started | Tutorials & Core Concepts | `/docs/self-hosting-backup` -> `/docs/self-hosting-linux` |
| 20 | `user-guide` | User Guide | How-to (Content, Studio, Media, SEO) | `/docs-section/content-studio` -> `/docs-section/user-guide` |
| 30 | `themes` | Theme Development | Tutorial + How-to (V1 Themes, MiniJinja, Blocks) | - |
| 40 | `plugins` | Plugin Development | Tutorial + How-to (Boa JS & Wasmi Wasm) | - |
| 50 | `ai-api` | AI Agents & API | Tutorials & Workflows (MCP, REST v1, Blueprints) | - |
| 60 | `reference` | Reference & Architecture | Reference & Explanation (CLI, Schemas, Internals) | `/docs-section/operations` -> `/docs-section/reference` |

---

## 3. Reading Flows by User Role

### Track A: Owner / Editor (Publish & Design Without Touching Code)
1. [Introduction & Comparison](https://opendashcms.com/docs/introduction) (`/docs/introduction`)
2. [Core Concepts: Draft vs Published & Portable Data](https://opendashcms.com/docs/core-concepts) (`/docs/core-concepts`)
3. Authoring & TinyMCE (`/docs/posts-pages-revisions`) -> OpenDash Studio Mode 1 & Mode 2 (`/docs/opendash-studio`) -> Media, SEO & Search (`/docs/media-seo-search`)

### Track B: Content Architect / Theme Developer
1. [Quickstart in 5 Minutes](https://opendashcms.com/docs/quickstart) (`/docs/quickstart`)
2. Content Models & Unified Field Schema (`/docs/content-models-fields`)
3. Theme Quickstart (`/docs/theme-quickstart`) -> [Theme Format V1](https://opendashcms.com/docs/theme-format-v1) -> Custom Blocks & Patterns (`/docs/custom-blocks-patterns`) -> Starter Theme Walkthrough (`/docs/starter-theme-walkthrough`)

### Track C: Plugin & AI Engineer
1. [Quickstart in 5 Minutes](https://opendashcms.com/docs/quickstart) (`/docs/quickstart`)
2. [Plugin Sandbox: Boa JS vs Wasmi Wasm](https://opendashcms.com/docs/plugin-sandbox) (`/docs/plugin-sandbox`) -> Plugin Quickstart (`/docs/plugin-quickstart`) -> Hooks, Routes, Admin UI & SecretStore (`/docs/plugin-hooks-routes-ui`)
3. [Built-in MCP & 30-Second AI Setup](https://opendashcms.com/docs/built-in-mcp-api) (`/docs/built-in-mcp-api`) -> Agent REST API v1 & Recursive AST (`/docs/agent-rest-ast`) -> Site Blueprints (`/docs/site-blueprints`)

### Track D: Ops / Platform Architect
1. [Self-Hosting on Linux & Nginx TLS](https://opendashcms.com/docs/self-hosting-linux) (`/docs/self-hosting-linux`)
2. Encrypted Backup, Restore & Safe Mode (`/docs/backup-safe-mode`)
3. Architecture & V1 Scope Boundaries (`/docs/architecture-v1-scope`) + CLI Reference (`/docs/cli-reference`) + `site.json` & Environment Variables (`/docs/configuration-reference`)

---

## 4. Complete 36-Page Documentation Catalog (Wave 1 vs Wave 2)

**Wave 1 (`18` pages, English `en`)** launches full end-to-end onboarding and core coverage across all 6 pillars before **Wave 2 (`18` pages + Vietnamese `vi` translations)**.

### Pillar 1: `getting-started` (4/4 in Wave 1 — Batch 1)

| `menu_order` | Slug | Title | `doc_type` | Mode | Wave | Repo Truth Sources |
| --- | --- | --- | --- | --- | --- | --- |
| 101 | `introduction` | What Is OpenDash CMS? | Explanation | Studio Mode 2 | **Wave 1** | [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md), [`CMS_ARCHITECTURE.md`](../architecture/CMS_ARCHITECTURE.md) |
| 102 | `quickstart` | Quickstart in 5 Minutes | Tutorial | Studio Mode 2 | **Wave 1** | [`cli_dev.rs`](../../cms/crates/opendash-server/src/cli_dev.rs), [`config.rs`](../../cms/crates/opendash-engine/src/config.rs), [`PortableRuntimeConfigV1`](../../cms/crates/opendash-core/src/backup.rs) |
| 103 | `core-concepts` | Core Concepts: Drafts, Roles & Data Portability | Explanation | TinyMCE | **Wave 1** | [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md), [`CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md) |
| 104 | `self-hosting-linux` | Self-Hosting on Linux, systemd & Nginx TLS | How-to | Studio Mode 2 | **Wave 1** | [`cms/deploy/README.md`](../../cms/deploy/README.md), [`cms/deploy/opendash.service`](../../cms/deploy/opendash.service), [`cms/deploy/nginx.conf.example`](../../cms/deploy/nginx.conf.example) |

### Pillar 2: `user-guide` (4 Wave 1 + 4 Wave 2 — Batch 2)

| `menu_order` | Slug | Title | `doc_type` | Mode | Wave | Repo Truth Sources |
| --- | --- | --- | --- | --- | --- | --- |
| 201 | `posts-pages-revisions` | Editing Posts, Pages, Revisions & Trash | How-to | Studio Mode 2 | **Wave 1** | [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md), [`routes/revisions`](../../cms/crates/opendash-server/src/routes/revisions) |
| 202 | `content-models-fields` | Content Models: CPTs, Taxonomies & 25 Field Types | How-to | Studio Mode 2 | **Wave 1** | [`UNIFIED_FIELD_SCHEMA.md`](../contracts/UNIFIED_FIELD_SCHEMA.md) |
| 203 | `opendash-studio` | OpenDash Studio: Mode 1 Customizer & Mode 2 Visual Builder | Tutorial | Studio Mode 2 | **Wave 1** | [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md), [`builtin_blocks`](../../cms/crates/opendash-server/src/builtin_blocks) |
| 204 | `media-seo-search` | Media Library, SEO Foundation, Redirects & FTS5 Search | How-to | Studio Mode 2 | **Wave 1** | [`routes/media`](../../cms/crates/opendash-server/src/routes/media), [`routes/seo.rs`](../../cms/crates/opendash-server/src/routes/seo.rs), [`routes/redirects`](../../cms/crates/opendash-server/src/routes/redirects) |
| 205 | `custom-options-pages` | Custom Options Pages & Site Settings | How-to | TinyMCE | Wave 2 | [`UNIFIED_FIELD_SCHEMA.md`](../contracts/UNIFIED_FIELD_SCHEMA.md) |
| 206 | `multilingual-hreflang` | Multilingual Content & CMS Locale Switching | How-to | Studio Mode 2 | Wave 2 | [`routes/l10n.rs`](../../cms/crates/opendash-server/src/routes/l10n.rs), [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md) |
| 207 | `contact-forms-smtp` | Contact Forms, Submissions & SMTP Delivery | How-to | Studio Mode 2 | Wave 2 | [`routes/contact.rs`](../../cms/crates/opendash-server/src/routes/contact.rs) |
| 208 | `users-roles-activity` | Users, Roles & Activity History Audits | How-to | TinyMCE | Wave 2 | [`routes/users.rs`](../../cms/crates/opendash-server/src/routes/users.rs) |

### Pillar 3: `themes` (3 Wave 1 + 3 Wave 2 — Batch 3)

| `menu_order` | Slug | Title | `doc_type` | Mode | Wave | Repo Truth Sources |
| --- | --- | --- | --- | --- | --- | --- |
| 301 | `theme-quickstart` | Build & Live-Reload a Theme (`--dev-theme`) | Tutorial | Studio Mode 2 | **Wave 1** | [`opendash-starter-theme/README.md`](../../cms/examples/themes/opendash-starter-theme/README.md), [`cli_dev.rs`](../../cms/crates/opendash-server/src/cli_dev.rs) |
| 302 | `theme-format-v1` | Theme Format V1, `od:layout` & Full HTML Documents | Reference | Studio Mode 2 | **Wave 1** | [`opendash-starter-theme/theme.json`](../../cms/examples/themes/opendash-starter-theme/theme.json), [`template_sec`](../../cms/crates/opendash-template-sec/src/template_sec) |
| 303 | `custom-blocks-patterns` | Custom Studio Blocks, Tailwind Tokens & Patterns | How-to | Studio Mode 2 | **Wave 1** | [`opendashcms-theme/blocks`](../../cms/examples/themes/opendashcms-theme/blocks), [`M5_THEME_TEMPLATES.md`](../contracts/M5_THEME_TEMPLATES.md) |
| 304 | `minijinja-helpers` | MiniJinja Context, `od_head()`, `od_footer()` & Filters | Reference | TinyMCE | Wave 2 | [`template_sec`](../../cms/crates/opendash-template-sec/src/template_sec) |
| 305 | `theme-functions-l10n` | Theme `functions.js` (Boa) & `.pot`/`.po`/`.mo` L10n | How-to | Studio Mode 2 | Wave 2 | [`opendash-starter-theme/README.md`](../../cms/examples/themes/opendash-starter-theme/README.md) |
| 306 | `starter-theme-walkthrough` | Walkthrough: Inside `opendash-starter-theme` | Explanation | TinyMCE | Wave 2 | [`opendash-starter-theme`](../../cms/examples/themes/opendash-starter-theme) |

### Pillar 4: `plugins` (3 Wave 1 + 3 Wave 2 — Batch 4)

| `menu_order` | Slug | Title | `doc_type` | Mode | Wave | Repo Truth Sources |
| --- | --- | --- | --- | --- | --- | --- |
| 401 | `plugin-sandbox` | Isolated Plugin Sandbox: Boa JS vs Wasmi WebAssembly | Explanation | Studio Mode 2 | **Wave 1** | [`PLUGIN_ABI.md`](../contracts/PLUGIN_ABI.md) |
| 402 | `plugin-quickstart` | Create, Test & Package Your First Plugin | Tutorial | Studio Mode 2 | **Wave 1** | [`opendash-sdk/README.md`](../../cms/packages/opendash-sdk/README.md), [`cli_dev.rs`](../../cms/crates/opendash-server/src/cli_dev.rs) |
| 403 | `plugin-hooks-routes-ui` | Permissions, Hooks, Custom Routes, Admin UI & SecretStore | How-to | Studio Mode 2 | **Wave 1** | [`PLUGIN_ABI.md`](../contracts/PLUGIN_ABI.md) |
| 404 | `plugin-projections-cron` | Projections, KV Storage & Cron Scheduled Jobs | How-to | Studio Mode 2 | Wave 2 | [`PLUGIN_ABI.md`](../contracts/PLUGIN_ABI.md) |
| 405 | `plugin-rust-wasm-sdk` | Writing Plugins in Rust (`opendash-plugin-sdk`) | How-to | Studio Mode 2 | Wave 2 | [`cms/crates/opendash-plugin-sdk`](../../cms/crates/opendash-plugin-sdk) |
| 406 | `plugin-abi-reference` | Plugin Manifest Schema (`1..=3`) & Capability Reference | Reference | TinyMCE | Wave 2 | [`PLUGIN_ABI.md`](../contracts/PLUGIN_ABI.md), [`schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs) |

### Pillar 5: `ai-api` (2 Wave 1 + 4 Wave 2 — Batch 5)

| `menu_order` | Slug | Title | `doc_type` | Mode | Wave | Repo Truth Sources |
| --- | --- | --- | --- | --- | --- | --- |
| 501 | `built-in-mcp-api` | Built-in MCP Server: Connect AI Agents in 30 Seconds | Tutorial | Studio Mode 2 | **Wave 1** | [`routes/mcp_http`](../../cms/crates/opendash-server/src/routes/mcp_http), [`cms/admin`](../../cms/admin) |
| 502 | `agent-rest-ast` | Agent REST API v1 & Recursive Block AST Manipulation | How-to | Studio Mode 2 | **Wave 1** | [`routes/api_v1/openapi.rs`](../../cms/crates/opendash-server/src/routes/api_v1/openapi.rs) |
| 503 | `scoped-tokens-audit` | Scoped API Tokens, Hard Deny-Lists & Audit Logs | How-to | Studio Mode 2 | Wave 2 | [`routes/api_v1`](../../cms/crates/opendash-server/src/routes/api_v1) |
| 504 | `site-blueprints` | Declarative Site Blueprints (`blueprint.json`) | How-to | Studio Mode 2 | Wave 2 | [`schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs), [`cli_dev.rs`](../../cms/crates/opendash-server/src/cli_dev.rs) |
| 505 | `ai-cli-schemas` | Grounding AI Coding Tools with `docs --ai` & `schema` | Reference | TinyMCE | Wave 2 | [`cli_dev.rs`](../../cms/crates/opendash-server/src/cli_dev.rs), [`schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs) |
| 506 | `mcp-tools-catalog` | MCP Resources, Tools & Prompts Catalog | Reference | TinyMCE | Wave 2 | [`routes/mcp_http`](../../cms/crates/opendash-server/src/routes/mcp_http) |

### Pillar 6: `reference` (2 Wave 1 + 4 Wave 2 — Batch 5/6)

| `menu_order` | Slug | Title | `doc_type` | Mode | Wave | Repo Truth Sources |
| --- | --- | --- | --- | --- | --- | --- |
| 601 | `cli-reference` | `opendash` CLI Reference | Reference | TinyMCE | **Wave 1** | [`cli_dev.rs`](../../cms/crates/opendash-server/src/cli_dev.rs), [`cli.rs`](../../cms/crates/opendash-server/src/cli.rs) |
| 602 | `architecture-v1-scope` | Single-Binary Architecture, C-SEC & V1 Scope Boundaries | Explanation | TinyMCE | **Wave 1** | [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md), [`CMS_ARCHITECTURE.md`](../architecture/CMS_ARCHITECTURE.md), [`C-SEC` checks](../../cms/scripts/check-standards.py) |
| 603 | `backup-safe-mode` | Encrypted Backup, Restore & Safe Recovery Mode | How-to | Studio Mode 2 | Wave 2 | [`routes/operations`](../../cms/crates/opendash-server/src/routes/operations) |
| 604 | `core-blocks-catalog` | Core Blocks Catalog (40+ Built-in Studio Blocks) | Reference | TinyMCE | Wave 2 | [`builtin_blocks/*/block.json`](../../cms/crates/opendash-server/src/builtin_blocks) |
| 605 | `field-types-reference` | Unified Field Types Reference (25 Types + 3 UI Layout) | Reference | TinyMCE | Wave 2 | [`UNIFIED_FIELD_SCHEMA.md`](../contracts/UNIFIED_FIELD_SCHEMA.md) |
| 606 | `configuration-reference` | `config/site.json`, Environment Variables & JSON Schemas | Reference | TinyMCE | Wave 2 | [`config.rs`](../../cms/crates/opendash-engine/src/config.rs), [`schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs) |

---

## 5. Page Templates & Metadata Rules

Every `doc` entry must carry:
- `meta.badge`: Short pill label (e.g., `CORE V1`, `TUTORIAL`, `PRODUCTION`, `REFERENCE`).
- `meta.doc_type`: Diataxis label (`Tutorial`, `How-to`, `Reference`, `Explanation`).
- `meta.reading_time`: Honest reading estimate (e.g., `5 min read`, `8 min read`).
- `excerpt`: <= 160 chars concise summary used in section grids, `/docs` cards, and FTS5 search results.
- `edit_url`: Optional GitHub source pointer inside `opendash-cms`.

### Standard Diataxis Structures
- **Tutorial:** Outcome upfront (`What You Will Build`) -> `Prerequisites` -> numbered `Step 1..N` with runnable commands/code (`docs-code`) & expected output check -> `Verify It Works` -> `Next Steps`.
- **How-to:** Problem & Goal -> `Prerequisites & Roles` -> Task steps (`Step 1..N`) with `docs-callout` warnings on irreversible operations (`purge`, ETag conflicts, Safe Mode) -> `Verification` -> `Troubleshooting`.
- **Reference:** Overview & Availability (`binary` / `API` / `capability`) -> Parameter/Flag/Schema tables (`table`) -> Minimal copy-paste example -> Error codes / edge cases -> `Related Guides`.
- **Explanation:** Concept overview -> Architecture diagram (ASCII / semantic HTML table — never Mermaid CDN) -> Design trade-offs -> **What V1 Does Not Include** boundary callout -> `Where to Go Next`.

---

## 6. Batch Execution Sequence

- **Batch 1 (Current):** Theme `opendashcms-theme/docs-code` block + docs CSS polish (`style.css`), 6 standardized `doc_section` terms + `301` redirects, and **Pillar 1 (`getting-started`, 4 complete docs)** published live to `https://opendashcms.com/docs`.
- **Batch 2:** Pillar 2 (`user-guide`, 4 Wave 1 docs) + real Admin & Studio WebP screenshots captured from live headless Chromium.
- **Batch 3:** Pillar 3 (`themes`, 3 Wave 1 docs).
- **Batch 4:** Pillar 4 (`plugins`, 3 Wave 1 docs).
- **Batch 5:** Pillar 5 (`ai-api`, 2 Wave 1 docs) + Pillar 6 (`reference`, 2 Wave 1 docs) + `docs/verification/` evidence for Wave 1 `18/18` docs.
- **Batch 6:** Wave 2 remaining 18 docs + Multilingual Vietnamese (`vi`) translation pass.
