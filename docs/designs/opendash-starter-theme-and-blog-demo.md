# OpenDash Starter Theme, Reproducible Blog Demo & Reference Test Suite

- **Author:** Aster
- **Date:** 2026-11-30
- **Status:** Implemented
- **Implementation baseline:** `origin/main@a8b1119b7581ffa5321436d00a22f5f35c0fe870`; the approved drafting baseline below is retained as history.
- **Baseline:** `fc4ac1331b514dd8a76a9acdd38a145cfe0779f1` (PR #643).
- **Owner request:** Analyze the four supplied Stitch screens and draft a Starter Theme with a blog demo and tests that remain useful for future CMS features.
- **Approved By:** Owner
- **Approval Evidence:** Owner chat confirmation on 2026-11-30: “mình thấy oke rồi”; same message directs retirement of the old demo and inspection of the main live preview before implementation. Direction is approved; the requested documentation/audit happens first. Merge retains its separate final gate under [the seven-step workflow](../../AGENTS.md).
- **Goldfish Review:** Initial scoped fresh-context implementation-readiness/design review + bounded fix confirmation, 2026-11-30, baseline `fc4ac133`; 2 Major + 1 Nit resolved. [Initial report](../research/2026-11-30-opendash-starter-spec-review.md). Retirement/live-main addendum received scoped confirmation in the [audit report](../research/2026-11-30-demo-retirement-and-live-main-audit.md).
- **Verification:** [Executed feature acceptance](../verification/opendash-starter-theme-and-blog-demo.md); Owner approved merge on 2026-11-30; merged in [PR #645](https://github.com/thientran2359/opendash-cms/pull/645) at `8d076ac04e5d3c5a1ff8c5752f55eff4555ed27b`.
- **Feature lane after approval:** `feat/opendash-starter-theme-and-blog-demo`, one feature worktree and one PR.
- **SQL migrations:** None reserved or required. No new dependency, API endpoint, core field type, plugin ABI or schema change.
- **Design source:** [Stitch project](https://stitch.google.com/projects/15442330291275010182?pli=1) and [four-screen analysis with export hashes](../research/2026-11-30-opendash-starter-stitch-analysis.md).

## Overview

Create a separately installable **OpenDash Starter Theme** based on the supplied blog designs. Include a reproducible demo site and a reference suite that exercises actual CMS behavior. Future features can extend this fixture and its coverage instead of rebuilding an ad hoc demonstration or depending on the old Mộc Studio runner.

The theme is the presentation package. Demo content is an explicit, separate operation. Tests create their own disposable sites. Installing or activating the theme must never seed, publish, replace or delete site content.

## The Problem

The existing embedded Starter demonstrates basic templates and marketing blocks. It does not represent the supplied editorial design or provide one complete blog fixture for future testing. Mộc Studio has useful historical scenarios, but its runner still contains legacy assumptions, including comments about V2 themes and old content/builder shapes. The replacement should use the current contracts, not copy that runner wholesale.

Stitch exports also contain static data and prototype actions. They are visual input, not a working CMS implementation: the category filter only hides six local cards, newsletter/comment submissions have no durable backend, the contact form reports success without submitting, and product/performance/license claims are inconsistent. A useful reference theme must expose real CMS state and state every intentional difference from the mockups.

## Goals

1. Ship the four principal designs: home/posts, topics/tags, article detail and an editable introduction/showcase page, with responsive layouts and working navigation.
2. Support core archive, taxonomy, search, generic page/single and 404 surfaces with the same visual system.
3. Let an Owner edit content, menus, theme options, the introduction page and template overrides through the existing Admin/Studio.
4. Recreate the demo from versioned fixtures in two clean site roots without manual DB edits, external design services or remote media dependencies.
5. Make this the default local **demo** used by the development launcher, and remove the previous demo runner, fixtures, build inputs and active setup instructions together during cutover. Keep the embedded fallback Starter unchanged.
6. Maintain a stable contract for future tests: fixed logical slugs, resource keys, route discovery, feature coverage, fixture version and result evidence tied to a source SHA and binary hash.

## Non-Goals

- Deleting an existing runtime website/database/uploads or importing an arbitrary existing database. Retiring committed demo code and instructions does not authorize destruction of runtime data. Historical dated evidence remains historical.
- Replacing the embedded `opendash-starter`, automatically switching existing sites, or changing bootstrap revision cleanup.
- Server-side comments, reactions, analytics/view counts, reader accounts, newsletter delivery, RSS generation, MDX or a project CPT.
- A global category+tag+text filter engine or popularity ranking. This remains separate CMS product work.
- Four independently shipping theme variants, external newsletter integrations, production hosting, publishing the package to a registry, or claiming a license/performance score absent verified evidence.

## Approved Direction and Scope

The Owner approved the theme direction on 2026-11-30 and then required full retirement of the previous demo. The retirement/live-preview addendum below supersedes the earlier proposal to keep a legacy demo option. The Owner clarified that live-main is documented only: they will update the demo server themselves; updater development and live deployment are outside this feature.

| Decision | Proposed behavior | Reason and tradeoff |
| --- | --- | --- |
| Package identity | `theme_id: opendash-starter-theme`, display name `OpenDash Starter Theme`, version `1.0.0`, Theme Format V1 | Avoids the embedded Starter identity's restart-driven revision replacement. This is the reference demo theme; becoming the embedded default is separate work. |
| Source of truth | `cms/examples/themes/opendash-starter-theme/` holds the only editable theme package | Development and ZIP release use the same files; fixtures contain content, not another theme copy. |
| Fourth screen | “Giới thiệu OpenDash Starter Theme”, with editable showcase/contact sections | The supplied HTML describes the product, not a named author's life. A personal biography can be entered later without inventing one now. |
| Discovery | Curated category cards and tag links backed by hydrated term references; complete results use native taxonomy archives | Preserves the directory design and canonical URLs. Combined prototype filtering is deliberately narrowed. Counts are omitted where core supplies no authoritative total. |
| Rich interactions | Light/dark preference, mobile menu, TOC, copy/share and local bookmarks | These need no server subsystem. Local bookmarks are per browser and never presented as account-synced state. |
| Newsletter/discussion | Replace newsletter-sized bands with configurable contact/reading CTAs; omit comments, likes, views and RSS links | Preserves layout rhythm without false successful actions or fabricated metrics. |
| Demo lifecycle | Explicit create, inspect, serve and capture commands; fresh-root recreation, no destructive reset command | Longer setup than one opaque seed transaction, but failures are inspectable and user data is protected. |

## Critical User Journeys (CUJs)

### CUJ 1: Install without importing a demo

- **Given:** An existing site with published posts, media and a different active theme.
- **When:** Admin installs/activates the Starter package, or mounts a development copy.
- **Then:** Content counts, values, terms and existing drafts do not change. Real posts render in the new templates, missing optional configuration has usable fallbacks, and switching back restores the prior theme and its scoped overrides.

### CUJ 2: Recreate a complete blog

- **Given:** A built native binary and an unused demo run name.
- **When:** The demo runner seeds a new site and checks its receipt.
- **Then:** Four reference surfaces and their supporting archives/search/404 work, assets are local, fixture identities are recorded, and a second fresh run has the same logical content and relationships. No Owner runtime path is touched.

### CUJ 3: Browse and find content

- **Given:** The blog has more than one core archive page of published posts.
- **When:** A visitor opens home, moves to the next page, opens a category or tag, or searches with/without Vietnamese diacritics.
- **Then:** Results come from the full public corpus; pagination uses core URLs; refresh/back preserve route state; no draft, trashed item or private field appears. Directory filtering is explicitly limited to directory labels, not hidden articles across pages.

### CUJ 4: Read and use article tools

- **Given:** A long published article with repeated headings, images, code, a quotation and related posts.
- **When:** A visitor follows a TOC link, copies displayed code/a canonical URL, bookmarks the article or selects dark mode.
- **Then:** Anchors remain unique and below the fixed header, copied code equals displayed text, preference survives navigation where storage is available, related content is public, and ordinary reading/navigation still works without JavaScript.

### CUJ 5: Edit through Admin and Studio

- **Given:** A seeded site, an Admin and an Editor.
- **When:** They edit a draft/post, intro page blocks, menu, colors, featured-entry selection or a template override.
- **Then:** Role checks apply; publishing alone makes drafts public; content survives theme changes; Studio reflects edits; `401`/`412` preserves the unsaved draft under existing contracts. Restricted actions remain restricted.

### CUJ 6: Contact and error handling

- **Given:** The demo has a real core contact form with SMTP disabled.
- **When:** A visitor submits valid/invalid data, encounters a request failure, or navigates to an unknown URL.
- **Then:** Valid contact data is stored once and appears in Admin, failures never report success or clear the message, no mail is sent by tests, and unknown URLs have an HTTP 404 with useful navigation.

### CUJ 7: Upgrade, restart and recover

- **Given:** Content and scoped overrides in the reference theme plus a second package revision.
- **When:** Admin installs/activates the update, restarts the server, switches themes and restores an encrypted backup into a new root.
- **Then:** Saved content/relationships survive, activation follows CAS, the package is not treated as the embedded Starter, restored Safe Mode is respected and nothing is auto-published or sent externally.

## Technical Plan (Architecture)

### Package, runtime and ownership

```text
Stitch HTML + screenshots (pinned evidence)
                  |
                  v
cms/examples/themes/opendash-starter-theme/   -> validate / pack -> installable ZIP
                  |
            native CMS rendering + Studio
                  ^
                  |
cms/fixtures/starter-blog/ -> demo runner -> runtime/starter-blog/<run-name>/
                                                    |
                                       HTTP + Chrome + visual tests
```

The package has no `functions.js` and no plugin dependency. Use MiniJinja templates/parts, existing declarative blocks, native core data and one browser ES module. Retain `core_tailwind: true` so user-added core blocks keep their utility styling; compile no Tailwind CDN runtime. Theme CSS is namespaced with `ods-*` component classes and `--ods-*` derived variables, and reads public `--od-*` design tokens.

Use existing `od_part`, `od_content()`, `od_image(media, sizes, classes, alt)` and `od_icon(name, classes)` with core SEO/document composition. Render menu items from `menus.primary.items` / `menus.footer.items`, using each resolved `item.url` and `item.label`, as the current embedded header does. Do not inject a second title/canonical/robots/JSON-LD set or construct URLs from slugs. Header/footer are rendered once. Optional references must have null/empty fallbacks. On the implementation baseline, the strict validator accepts only `od_part("literal-key")`; runtime keyword support is not accepted by that validator. Use literal calls for parts whose inputs are inherited core context. Render per-entry loop cards and the independent featured summary inline using typed core values, keeping their declared fragments as reference snippets. Do not enable loader mode or widen C-SEC to work around the mismatch. Keep literal composition within the depth-3 and 32-expansion limits. Search uses a normal GET form (`search.action_url`, `search.query`, optional `type`) and `entries`/escaped `snippet_segments`, as the existing `search.html` does; there is no new generic search helper.

No SQLite access in runner or theme; all mutations use existing authenticated APIs and their CAS/schema tokens. No new server route, SQL migration or generic public context projection is planned. If implementation discovers an essential API gap, record a bounded spec amendment and obtain Owner direction before expanding these boundaries.

### Design fidelity and responsive behavior

Use the measured tokens in the [analysis](../research/2026-11-30-opendash-starter-stitch-analysis.md). Map primary/surface/ink/muted/accent to validated `design_tokens`; keep the finer surface/border/spacing scale in package CSS. Offer public color options rather than arbitrary CSS input. Package Vietnamese-capable WOFF2 fonts with provenance and redistribution terms; if those cannot be established, use a documented system-font fallback and record the visual deviation before acceptance.

- Header: 64px, brand from site identity/options, primary navigation from core menus, search trigger, appearance button and an optional editorial avatar linked to the intro page. The avatar is not a login indicator.
- Desktop (`>=1024px`): 1140px maximum container; three-column cards; two-column featured block; article layout has a readable main column (target 65–75 characters) and right TOC.
- Tablet (`768–1023px`): two-column cards; compact header/menu; TOC becomes an in-flow disclosure.
- Mobile (`<768px`): one-column cards, stacked heroes/forms, keyboard-accessible menu, no sticky social rail, at least 44px interactive targets. Test at 390px and reflow at 320px.
- Do not hide scrollbars. Respect reduced motion, visible focus, semantic heading order, labels and contrast in both palettes. Sticky elements must not overlap content at 200% zoom.
- The export's blank regions, broken logo, false performance badges and missing text are not accepted visual baselines. Complete all intended content first.

### Surface and data mapping

| Surface | Theme file / data | Contract |
| --- | --- | --- |
| `/` in posts-index mode | `index.html`, core `entries`/`pagination`, theme hero/options | Hero/featured presentation only on page 1; subsequent pages show the normal list. All page entries remain represented. |
| Post archive | `archive-post.html`, core archive URL and entries | Actual dates, excerpt, primary category, image and reading time. No popularity selector. |
| Category/tag archive | `taxonomy.html`, `term`/taxonomy context and entries | Same cards, truthful total from route pagination when present, reset link to the configured posts destination. |
| Topics page | `page.html` recognizes `entry.id == options.topics_page.id`; calls `topic-directory` part before `od_content()` | Real page entry, curated hydrated category/tag options, case/diacritic-insensitive local name filter, native term URLs. Below it the saved page body contains a bounded `core/list` plus an explicit “all posts” link. No fake pagination for that bounded list. |
| Introduction/showcase | Ordinary `page.html` + saved Builder body | Editable split hero/features/four showcase cards/tools/contact sections; title and copy describe actual CMS features. The editable showcase section carries the `du-an` anchor; the shared navigation uses core menu entry URLs. |
| Post detail | `single-post.html`, `entry`, `breadcrumbs`, `related_entries` | Main body rendered exactly once by `od_content()`. Use `entry.author.username` or an editorial fallback; optional avatar/bio are site editorial options, not claimed user-profile data. |
| Other page/single/archive | `page.html`, `single.html`, `archive.html` | Content-first fallback; no assumption that every entry is a blog post. No automatic dump of every public custom field. |
| Search | `search.html`, existing search form/result rendering | SSR `/?s=...` and locale routes; native search semantics and noindex behavior, empty-query/no-result states, type facets and previous/next URLs from the embedded search template. |
| Not found | `404.html` | Preserve core 404 status; offer home/search/navigation without fake successful response. |

Part contracts: `post-card` and `featured-post` are validated reference fragments for their inline public renderings. `pagination`, `topic-directory`, `article-tools`, `editorial-profile` and `contact-cta` use their inherited core context/options through literal calls. The independent selected featured panel reads summary fields only and omits date/author/reading metadata. All `od_part` keys remain literal manifest keys. This implementation adjustment avoids a new core helper or a weaker template-validation path.

Featured selection: `featured_post` is a public `entry_ref` to `post`. Render it only if the hydrated reference has a public URL. Otherwise present the first entry of page 1 as featured. Do not remove a separately selected featured post from the paginated list, or alter offsets/counts. If the first entry is featured as fallback, omit only its duplicate card in that same first-page grid; the entry is still represented. A hydrated `entry_ref` is a summary (`id`, `title`, `slug`, `type_key`, `url`, `cover_url`, `excerpt`), not a full `EntryView`. For an independent selection, render only those fields and omit date/author/reading metadata; full metadata is optional and omitted by this implementation’s summary panel. Never show a draft's title, image or excerpt through a stale selected reference.

Directory: `topic_cards` is a max-12 repeater with `term` (`term_ref`, category, single), `description` (textarea), and `icon` (core icon). `tag_links` is a max-20 multi `term_ref` to tag. Use hydrated name/URL; omit invalid/unroutable references, descriptions/icons are editorial. Show no per-topic post count because hydrated term options do not contain one. Editors add/reorder cards through Theme Options; creating a term does not automatically promote it to the curated directory. This replaces the prototype's inconsistent hardcoded category totals.

### Theme options and localization

`theme.json` declares English source labels/messages plus Vietnamese translations (`default_locale: vi`, text domain `opendash-starter-theme`). Options use current `FieldSpec` types and public/translatable flags only where supported. Group related controls with tabs, not nested repeaters.

| Option keys | Types and defaults |
| --- | --- |
| `hero_eyebrow`, `hero_title`, `hero_description` | Public translatable text/textarea with honest blog copy; no “official release” claim. |
| `hero_primary`, `hero_secondary`, `posts_link`, `contact_cta`, `repository_link` | Public `link`; absent links hide their controls. Demo supplies resolved same-site URLs or the actual repository URL. |
| `featured_post` | Single `entry_ref`, target `post`, unset by default. |
| `topics_page`, `intro_page` | Single `entry_ref`, target `page`, unset by default; optional route roles, not hardcoded page slugs. |
| `topic_cards`, `tag_links` | Curated term references as defined above; empty by default. |
| `editorial_name`, `editorial_bio`, `editorial_avatar` | Text/textarea/media; used only as explicit site editorial identity. No invented per-user relationship. |
| `social_links` | Max-6 repeater with label, icon and link; omit missing targets. No default RSS destination. |
| `color_primary`, `color_surface`, `color_accent` | Validated public color fields with the Stitch-derived light palette defaults; dark palette derives accessible pairs in CSS. |
| `enable_bookmarks`, `enable_toc`, `enable_color_mode` | Public booleans, true by default; no reader account or telemetry. |
| `footer_text` | Public translatable text; year from `site.current_year`, no unapproved license badge. |

Browser behavior lives in `assets/starter.mjs` with small responsibility modules. Initialize once per rendered root; use an AbortController for listeners and clean up before a rebind. Do not install iframe parent listeners or access Admin state. Core Studio may strip author scripts from transient HTML swaps; all content must remain usable without theme JS, and enhanced tools are accepted on public full-page loads. Do not promise script execution after every Studio DOM swap.

Light/dark mode stores only `system|light|dark` under a versioned package key; storage failures fall back to `prefers-color-scheme`. Bookmarks store only canonical same-origin relative paths (max 100, deduplicated) in this browser, with `aria-pressed`, no global counts and no network requests. A bookmark failure is announced and must not prevent reading. No saved-items page is introduced.

TOC scans only article `h2/h3`, excludes chrome/headings in unrelated cards and creates deterministic collision-free DOM IDs without mutating stored content. Inline and sidebar TOCs share the result; hide the tool when fewer than two headings. With JS disabled the article still reads normally. Code-copy reads the actual selected `pre > code.textContent`; clipboard rejection offers selection/manual copy. Share uses the core canonical URL, never preview/query credentials, with an accessible link fallback.

### Demo fixture and seed lifecycle

`cms/fixtures/starter-blog/manifest.json` has `fixture_version: 1`, theme identity/version, media checksums, expected logical resource keys and feature coverage. `content.json` holds human-readable sample content; `blueprint.json` holds only operations supported by current SiteBlueprintV1. A separate relation plan identifies references by logical slugs, never assumed numeric IDs.

Default corpus: 24 published Vietnamese posts, two Vietnamese drafts, three published pages (`chu-de`, `gioi-thieu`, `lien-he`), five top-level categories plus one child category, ten tags, primary/footer menus, one contact form and 12 local media assets. No CPT or fake user-profile table. Keep enough posts in one category to exceed the runtime's actual archive page size; if 24 no longer spans two pages after a future core change, fail with a fixture maintenance message rather than silently passing.

Include a long article with H2/H3, duplicate headings, code, table, quotation, wide image and gallery; title/excerpt length extremes; one published post without an image; Vietnamese diacritics; uncategorized content; a sparse category; and draft-only media. Use built-in publication/field schema APIs. A separate optional `i18n` scenario creates an enabled English locale and linked translations through the existing locale/translation APIs; it is not mixed into baseline cardinalities.

All 12 media files are repo-owned, locally served and checksum-pinned. Reuse design imagery only after provenance/redistribution is established; otherwise prepare local replacements that preserve crop/tone and record the deviation. Never download images at seed/test time. Font/image licenses and source attribution go in `ASSETS.md`; no blanket MIT claim. Keep fixture media below 12 MiB and each source below 2 MiB.

The runner interface is `starter-blog-demo.py seed|inspect|serve|capture --binary <path> --run-name <name>`, with a capture output argument. Run names are bounded `[a-z0-9][a-z0-9-]{0,47}` and resolve only beneath `runtime/starter-blog/`. `seed` requires an absent target; an existing, partial or symlinked target is rejected before mutation. There is no `--force`, reset, arbitrary site-root or remote seeding flag. `serve`/`inspect` require an existing matching fixture receipt.

Seed sequence:

1. Verify target safety and binary/theme/fixture checksums, create the isolated root, launch native CMS via existing E2E helpers and wait for health. Never inherit another site's DB path, public origin or SMTP credentials.
2. Create demo-only Admin/Editor credentials at run time and store a private local receipt (0600); never print passwords/tokens or include them in screenshots/reports.
3. Validate/pack/install/activate the standalone theme explicitly; verify the expected theme ID. No built-in revision replacement.
4. Upload pinned media, discover IDs, configure locale/timezone and required field groups, then dry-run/apply the supported blueprint portions. This operation is not promised to be atomic with theme activation or subsequent requests.
5. Resolve slug→ID mappings through authenticated APIs, then attach media/terms, menus and theme references through ordinary APIs with current ETags. Create the real contact form and resolve its ID for Builder content. Set post body/cover/SEO and explicit publication using current save/publication endpoints; treat blueprint `fields` and normal API `values` as different payload contracts.
6. Assemble/save Builder page bodies only after dynamic IDs exist. `core/list` and `core/contact-form` belong in saved pages, not reusable theme patterns, where they are prohibited. Keep `/` in posts-index mode; use the actual post archive destination and core-resolved page/term URLs in menus/options.
7. Validate semantic content/relationships/publication and public HTTP routes, write `seed-receipt.json` only on complete success, stop the process in `finally`. Failure leaves a private partial receipt naming the failed stage; it does not claim a usable demo. Retry requires a different fresh run name.

Rerunning `inspect` is read-only. Reproducibility compares logical resource keys, content, relationships, media checksums and route behavior, not generated IDs, auth hashes or DB bytes. Publication times are real API values; tests assert ordering/format and mask dates in visual comparisons rather than writing directly to SQLite.

`dev.py` uses Starter for a new default demo root (`runtime/starter-blog/dev-local/`), keeps `--no-demo` and explicit `--site-root`, and removes the previous demo selection/seed path completely. There is no legacy demo opt-in. The development launcher defaults to port `18767` and rejects port `18766` before starting a build or stopping any process; the live service owns that port. Add the standalone theme and Starter fixture input paths to `WATCH_PATHS`, so local theme edits are observed too. An existing default legacy Mộc root is neither deleted nor reused. Restart verifies the fixture version and receipt; it never silently reseeds or overwrites edited content. An outdated receipt produces actionable instructions to create a new named run.

### Long-term test contract

Version fixture content separately from the theme package. A fixture upgrade includes its logical-key change notes, coverage matrix and reviewed visual baselines. New CMS features add a focused scenario to this corpus when relevant; this theme is a shared test input, not a reason to replace dedicated core invariant tests.

Each suite emits JSON with source SHA, dirty-state flag, fixture/theme versions, binary SHA-256, browser/platform versions, route/check names, timings and PASS/FAIL/NOT RUN. Store logs/screenshots/results in an explicit artifact directory under an ignored runtime/temp location; scrub credentials and runtime-only auth data. Reports must identify the actual binary SHA rather than inferring it from a filename.

Core contract tests verify install/activation, null-reference fallbacks, no seed-on-activation, URL handling, draft visibility and restart/switch-back. Browser tests verify reader and Admin journeys. Visual tests compare fixed logical fixtures and typography/layout; do not use full-HTML snapshots, generated IDs or CSS class ordering as correctness oracles.

## Alternatives Considered

| Alternative | Benefit | Cost / why not proposed for this feature |
| --- | --- | --- |
| Replace the embedded Starter under its existing identity | One visible Starter package | Current bootstrap removes other non-folder revisions under that ID. A safe revision/upgrade redesign would enlarge scope into shared lifecycle behavior. |
| Upgrade Mộc Studio in place | Reuses demo scaffolding | Carries an unrelated architectural studio design and stale runner assumptions into the new reference. Reuse only current helpers and selected scenarios. |
| Copy Stitch HTML unchanged | Fast screenshot similarity | Remote assets/CDN runtime, fake forms/counts, no complete CMS pagination and limited Owner editing. |
| Implement every prototype widget as a CMS subsystem | Maximum mockup behavior | Comments/newsletter/analytics/faceted search add data, moderation, privacy and product decisions beyond a reference theme. |
| Use one blueprint as the entire installer | Short Agent workflow | Current schema lacks media upload, contact forms and term assignments; activation occurs outside the content transaction. Explicit stages and receipts reflect actual behavior. |

These are engineering proposals, not claims that the Owner already rejected the alternatives.

## Non-Functional Requirements

- **Data preservation:** Theme install/activation/switching changes no content. Seed operates only on a fresh isolated root. Deactivation must preserve page/post/field-group data and media. Re-activation resolves saved references without manual repair.
- **Security:** Preserve current CSRF/Origin/RBAC/CAS, public field/media visibility and escaping. No CSP changes, Admin tokens in browser assets, arbitrary remote fetches, raw public field dumps or untrusted `safe` promotion. No external requests in default public/demo tests.
- **Assets and size:** One plain browser module entry with relative imports; total theme browser JS <=20 KiB minified uncompressed, theme CSS <=60 KiB uncompressed excluding existing core CSS, packaged fonts <=500 KiB total, demo media <=12 MiB. Record measured sizes. Avoid a frontend framework or runtime code highlighter. Every new source module stays within the repository LOC limits; keep Python responsibility modules bounded too.
- **Performance:** No new per-card queries or whole-corpus client download. Archive pagination remains server-owned; page lists remain bounded. Do not publish a Lighthouse score as product fact until measured with environment and date.
- **Accessibility:** Automated semantic/focus/reflow assertions plus manual keyboard and light/dark contrast checks. Check the implemented controls; this is not a claim of external accessibility certification.
- **Compatibility/rollback:** Existing site themes and built-in Starter are untouched. Install a new standalone version via existing CAS activation; rollback selects the prior revision/theme and restores its scoped overrides. Stop demo processes before manual disposal; do not delete historical runtime data in this feature.

## Detailed Implementation Plan

### Target Files to Create/Modify

All paths below are repository-relative. Existing files are modified only for the stated integration. The retirement list below names the committed legacy files to remove after their references are replaced; runtime roots are excluded. Before implementation, verify the baseline and create the one feature worktree; no production file is changed by drafting this spec.

**Theme package (new):**

| Paths | Purpose |
| --- | --- |
| `cms/examples/themes/opendash-starter-theme/{README.md,theme.json}` | Install/dev usage, supported surfaces/options, schema/version, asset provenance and design rules/deltas. |
| `cms/examples/themes/opendash-starter-theme/{index.html,archive-post.html,archive.html,taxonomy.html,single-post.html,single.html,page.html,search.html,404.html}` | Exact surface mapping above; full native-data fallbacks. |
| `cms/examples/themes/opendash-starter-theme/{header.html,footer.html}` | Shared chrome, core menus/identity and configured CTAs. |
| `cms/examples/themes/opendash-starter-theme/template-part/{post-card.html,featured-post.html,pagination.html,topic-directory.html,article-tools.html,editorial-profile.html,contact-cta.html}` | Reusable rendering with explicit `od_part` arguments and escaped optional values. |
| `cms/examples/themes/opendash-starter-theme/page-layouts/{default.html,full-width.html,canvas.html}` | Content wrappers and canvas `chrome: none`; preserve core Builder content. |
| `cms/examples/themes/opendash-starter-theme/patterns/{blog-hero.json,feature-grid.json,showcase-grid.json,tools-grid.json,contact-intro.json}` | Editable, context-valid static layout sections; no embedded live list/contact form or site-specific IDs. |
| `cms/examples/themes/opendash-starter-theme/assets/{style.css,starter.mjs,reader-tools.mjs,preferences.mjs,screenshot.webp}` | Visual system, scoped initialization, TOC/copy/share/bookmarks and preference handling. |
| `cms/examples/themes/opendash-starter-theme/assets/fonts/{inter-latin-vietnamese.woff2,space-grotesk-latin-vietnamese.woff2,jetbrains-mono-latin-vietnamese.woff2,FONT-LICENSES.txt}` | Locally packaged licensed font subsets and attribution; validate coverage before accepting. |
| `cms/examples/themes/opendash-starter-theme/languages/{opendash-starter-theme.pot,opendash-starter-theme-vi.po}` | Source strings and complete Vietnamese catalogue; compiled `.mo` generated during package preparation with pinned output. |

**Demo and design evidence (new):**

| Paths | Purpose |
| --- | --- |
| `cms/fixtures/starter-blog/{README.md,manifest.json,content.json,blueprint.json,relations.json,screen-inventory.md,coverage.md,ASSETS.md}` | Versioned corpus, staged seed inputs, logical identity/dependency map and explicit expected journeys. |
| `cms/fixtures/starter-blog/media/{cover-design.webp,cover-web-vitals.webp,cover-typography.webp,cover-quiet-work.webp,cover-ai.webp,cover-local-first.webp,cover-reading.webp,cover-css.webp,avatar-editorial.webp,showcase-editorial.webp,showcase-studio.webp,draft-only.webp}` | Twelve checksum-pinned local images, including an isolated draft-only asset. |
| `cms/fixtures/starter-blog/design/source-manifest.json` | Stitch project/screen IDs, decoded export hashes, observed dimensions, capture date and approved deltas; no credentials/download URLs. |
| `cms/fixtures/starter-blog/design/{home.html,topics.html,post.html,about.html,home.jpg,topics.png,post.jpg,about.jpg}` | Pinned original decoded exports, reference data only and excluded from runnable theme assets; scan for secrets and third-party text/asset provenance. |
| `cms/fixtures/starter-blog/visual-baselines/{manifest.json,home-desktop.png,topics-desktop.png,post-desktop.png,about-desktop.png,home-mobile.png,topics-mobile.png,post-mobile.png,about-mobile.png}` | Reviewed implementation screenshots with environment metadata; update only by explicit baseline update mode. |

**Runner, tests and integrations:**

| Paths | Action / purpose |
| --- | --- |
| `cms/scripts/starter-blog-demo.py` | Create: CLI contract above; import helpers rather than copy Mộc runner. |
| `cms/scripts/starter_blog/{__init__.py,fixtures.py,seed.py,api.py,receipts.py,capture.py}` | Create: fixture validation, ordered stages, authenticated CAS transport, safe roots/receipts, captures; responsibilities stay separate. |
| `cms/scripts/starter_blog_e2e.py` | Create: public/negative reader and publishing tests on an isolated native site. |
| `cms/scripts/starter_blog_admin_e2e.py` | Create: Owner/Editor, Studio/options/menu, drafts/conflicts and contact verification. |
| `cms/scripts/starter_blog_visual_e2e.py` | Create: responsive screenshots/comparisons with explicit update mode and diff artifacts. |
| `cms/scripts/test_starter_blog_demo.py` | Create: path/symlink/partial receipt rejection, fixture links/checksums, failure stages and secrets redaction. |
| `cms/scripts/test_starter_theme_browser.mjs` | Create: pure JS TOC IDs, exact code copy input, corrupted/blocked storage, bookmark cap and listener cleanup tests. |
| `cms/crates/opendash-server/tests/theme/starter_blog.rs` | Create: package validation, public rendering, no seed-on-activation, unsafe data exclusion and restart/switch-back contracts. |
| `cms/crates/opendash-server/tests/theme.rs` | Modify: register the new theme test module in the existing integration target. |
| `cms/scripts/run-tests.py` | Modify: replace the old demo-website mapping with standalone theme/Starter fixture paths in existing theme and relevant ops groups; update mapping self-tests. |
| `dev.py`, `cms/scripts/test_dev_launcher.py` | Modify: Starter-only default seed path, no reseed on restart, watch theme/fixture inputs, default development port 18767 and reject reserved live port 18766 before takeover/build; preserve `--no-demo`/`--site-root`, remove all old demo paths; regression tests. |
| `.gitignore` | Modify only if necessary: ignore `runtime/starter-blog/` and runtime artifacts without hiding source fixtures/baselines. |
| `README.md`, `cms/README.md`, `cms/scripts/README.md`, `cms/fixtures/README.md`, `cms/fixtures/m7/README.md`, `cms/examples/plugins/sample-plugin/README.md`, `docs/README.md`, `docs/architecture/CMS_ARCHITECTURE.md`, `docs/contracts/ADMIN_NAVIGATION_AND_SINGLE_EDIT.md`, `cms/deploy/README.md`, `docs/operations/live-main-demo.md` | Modify: one supported Starter workflow and separate live-preview runbook; remove old demo instructions/credentials/operational links, replace generic contract example identity, retain dated evidence. |
| `docs/research/2026-11-30-opendash-starter-stitch-analysis.md`, this spec, `docs/designs/SITEMAP.md` | Maintain research, scope and implementation/verification status. |
| `docs/verification/opendash-starter-theme-and-blog-demo.md` | Create at final acceptance: source/binary hashes, actual gates/results, deviations and NOT RUN items. |

Brace lists enumerate exact filenames, not open-ended write permission. Generated `.mo` has the fixed path `languages/opendash-starter-theme-vi.mo`. No modifications to `cms/admin/src`, server production Rust, embedded theme source files or DB migrations are authorized by this plan; only the explicitly listed generated core CSS and generic ID test example are allowed exceptions in the addendum. If a required font cannot be redistributed, amend the exact file list to the documented system-font choice before implementation acceptance.

### Retirement and live-main addendum (Owner direction 2026-11-30)

The [live-main audit/runbook](../operations/live-main-demo.md) found a persistent service on port 18766, an external detached `opendash-live-main` worktree, an hourly updater and a separate Quick Tunnel. It does not use this chat's branch or the default local-demo launcher. The current updater misses standalone theme/fixture paths; `deployed_sha` also advances for docs-only changes without rebuilding the binary. Do not promise instant updates or 24/7 tunnel availability.

**Remove in S04 after replacement wiring:** `cms/scripts/demo-website-runner.py`; `cms/fixtures/demo-website/{README.md,screen-inventory.md}`; `cms/fixtures/demo-website/theme-moc-studio/{theme.json,header.html,footer.html,page.html,single.html,archive.html,taxonomy.html,assets/style.css}`. No legacy CLI option remains. Existing `runtime/demo-website/`, root SQLite, uploads and historical screenshots are not in this deletion list.

**Documentation bookkeeping:** `docs/verification/README.md` indexes the final evidence; `.agents/research/2026-11-24_STARTER_SPECS_DRIFT_REPORT.md` retains historical text with its deleted-file link converted to an archival path. The scoped final drift report is `docs/research/2026-11-30_STARTER_DRIFT_REPORT.md`.

**Additional S04 file ownership:** `cms/scripts/codegraph-index-docs.mjs` (register `docs/operations/live-main-demo.md` in the canonical documentation source list), `cms/admin/scripts/build-public-tailwind.mjs` (remove old fixture scan input and use the new reference theme/fixture paths); `cms/crates/opendash-core/src/id.rs` (only replace the old theme-ID test example, no runtime domain behavior); the active documentation paths listed above. The generated CSS `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind.css` may change only through its existing generator during final verification; this is the sole generated embedded asset exception to the unchanged embedded-theme boundary. Avoid unneeded core CSS expansion because the standalone theme has its own CSS.

**Retirement acceptance:** No executable/config/test fixture reference to `demo-website` or `moc-studio` remains in current code, build inputs or supported setup commands. Historical design/verification prose may retain names/paths as evidence and is marked historical where a command could be mistaken for current guidance. Active documents point to Starter and the live runbook; retired pointers can be removed with their source directory once inbound operational links are gone.

**Live-main documentation only (Owner clarification, 2026-11-30):** Keep the [runbook](../operations/live-main-demo.md) describing the source checkout, port 18766 and tunnel. The Owner updates the demo server themselves. This feature does not create or extend an updater, scheduler, deployment template, SHA receipt system or live-server test suite; it does not switch site roots, install/activate a theme on the live server, restart services or manage the tunnel. Existing hourly-update observations are historical audit facts, not requirements for this implementation. A running live-main demo or its freshness is not an acceptance gate for the Starter feature.

Provide the ordinary validated theme package and local-demo instructions. The Owner chooses when and how to use them on the existing demo server. Preserve the earlier source-retirement and local port/site-isolation requirements; do not modify external `ops/` files or the live worktree as part of this work.

**Implementation ruling:** Theme V1 accepts only root `README.md` as package documentation. Asset provenance and design notes are consolidated there; separate root ASSETS/DESIGN files are omitted so directory and ZIP validation use the existing contract. No core allowlist is widened.

### Slice S01: Package foundation and shared chrome

- **Dependencies:** Owner-approved spec, one feature worktree, pinned source evidence and fixture manifest.
- **File Ownership:** Theme README/ASSETS/DESIGN/manifest, header/footer, layouts, base CSS/fonts, localization, generic templates and source evidence paths enumerated above.
- **Acceptance Criteria:** Theme validates under V1; package installs separately from built-in; chrome/options/local fonts load without external requests; generic page/single/archive/search/404 preserve native data and statuses; optional links/references hide safely. No content seeding or new core API.
- **Rollback:** Revert this slice's files; no DB change. Any disposable test site is retained or manually discarded separately.

### Slice S02: Editorial blog and reader interactions

- **Dependencies:** S01.
- **File Ownership:** Index/post archive/taxonomy/detail templates, post/featured/pagination/tools/profile/CTA parts, browser modules and corresponding theme CSS/localization entries.
- **Acceptance Criteria:** Complete native pagination; featured policy does not lose entries; long-form typography and related posts use real context; TOC/copy/share/bookmark/light-dark have explicit fallbacks; no fake counters, forms or unsupported sort controls.
- **Rollback:** Revert S02 and select the prior theme revision if activated on a disposable site; preserve content.

### Slice S03: Topics, editable introduction and reproducible seed

- **Dependencies:** S01–S02.
- **File Ownership:** Topic-directory part, static patterns, option declarations, fixture corpus/media, demo runner/helper package, demo/fixture documentation.
- **Acceptance Criteria:** Four reference surfaces are populated using current APIs; topic references resolve canonical URLs; about/showcase body is editable in Studio; real contact form persists submissions; new seed rejects existing roots; failed stages leave an honest partial receipt; two fresh runs match semantically. No unsupported block in theme-pattern context.
- **Rollback:** Revert slice files; no live site reset or database rollback command. Keep isolated failed-run evidence.

### Slice S04: Development launcher cutover and reference tests

- **Dependencies:** S03.
- **File Ownership:** `dev.py`, launcher tests, ignore rule if needed, all proposed Rust/Python/Node/browser tests and routing registration, public/developer READMEs, coverage/inventory documents, and the exact retirement files in the addendum; live-main changes are documentation only.
- **Acceptance Criteria:** New default creates only the Starter demo root; no legacy seed/selection path remains; no-demo and explicit site-root paths remain usable; port 18766 is rejected without stopping its owner; existing edited demo is not reseeded; test runner includes the theme/fixture scope; assertions cover CUJ1–CUJ7 and failure cases. Write tests now; defer execution/build to S05 under the repository's single final test batch rule.
- **Rollback:** Select the prior commit or revert the whole S04 wiring/removal together, keeping all runtime roots intact. Do not silently restore old setup instructions as the supported default.

### Slice S05: Final build, acceptance, visual baselines and closure

- **Dependencies:** S01–S04 complete.
- **File Ownership:** Test corrections within listed paths, fixed visual baseline files/manifest, package screenshot, fixture coverage/README, verification report, spec/SITEMAP.
- **Acceptance Criteria:** Tier 1 and feature matrix below pass, two clean demo seeds match, a scoped drift review has no open Blocker/Major, and one Feature PR is ready for Owner merge approval. Baselines contain complete intended text and declared deviations, not the source capture defects. Status remains Implemented until the actual stated verification scope justifies Verified.
- **Rollback:** Keep PR unmerged and prior package usable; revert scoped defects or select the prior package. Never mask a failing journey or overwrite a visual baseline merely to make checks pass.

### Verification Plan

**This drafting task:** Check Markdown links/plans, agent artifacts, whitespace, source-evidence hashes and documentation indexing. No implementation build or behavioral tests are claimed by the spec.

**Tier 0 between S01–S04:** Only `python3 cms/scripts/run-tests.py --check`, plus `npm --prefix cms/admin run typecheck` if an explicitly approved amendment touches Admin. Commit a checkpoint per slice; no intermediate binary build, tests or PR.

**Tier 1 once after all implementation:**

- `python3 cms/scripts/check-standards.py` and `--self-test`.
- `python3 cms/scripts/check-plans.py` and `--self-test`.
- `python3 .agents/scripts/check-agent-artifacts.py`.
- `cargo fmt --manifest-path cms/Cargo.toml --all --check`.
- `python3 cms/scripts/run-tests.py --changed` and runner mapping self-tests.
- Build Admin before native binary embedding: `npm --prefix cms/admin run build`; run `node cms/scripts/check-i18n.mjs --strict`. This verifies the shipped demo artifact even though no Admin source change is planned.
- After the Admin build, run `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server --bin opendash` once. Use that binary to compile the theme Vietnamese `.mo`, validate and pack the exact theme directory. Record commands/binary hash; do not use an unknown stale binary.
- `python3 cms/scripts/test_starter_blog_demo.py`; `python3 cms/scripts/test_dev_launcher.py`; `node cms/scripts/test_starter_theme_browser.mjs`.
- `python3 cms/scripts/starter-blog-demo.py seed --binary <built-binary> --run-name acceptance-a`, then the same with `acceptance-b`; `inspect` both and compare semantic receipts.
- `python3 cms/scripts/starter_blog_e2e.py --binary <built-binary> --artifact-dir <artifacts>`.
- `python3 cms/scripts/starter_blog_admin_e2e.py --binary <built-binary> --artifact-dir <artifacts>`.
- `python3 cms/scripts/starter_blog_visual_e2e.py --binary <built-binary> --artifact-dir <artifacts>` with an explicit reviewed baseline-creation run before its first comparison. No ordinary run updates baselines.
- `git diff --check`, scoped drift review, `node cms/scripts/codegraph-index-docs.mjs` and one Feature PR.

The seed/check commands above are planned interfaces, not commands already available at the drafting baseline. After a fix or final main sync, rerun only affected checks unless shared behavior or uncertain impact requires the full batch.

| Test layer | Mandatory assertions |
| --- | --- |
| Fixture/runner | Reject traversal, absolute names, symlinks, existing/partial roots and wrong fixture receipts; redact credentials; checksum failure occurs before seed; failure leaves honest state; no direct DB SQL. |
| Package/native | V1 validation, folder/ZIP parity, no auto import/publication, real menu/entry URLs after permalink changes, optional references null, drafts/private fields/media excluded, restart and theme switch-back preserve data. |
| Reader E2E | Home + second page, archive + sparse/empty taxonomy, search accents/no matches, detail/related, intro/topics/contact, unknown URL status, JS-disabled reading/navigation, local tools' honest failure states. |
| Admin E2E | Content save vs publish, menu reorder, Theme Options/term picker, Studio intro and template override, Editor restrictions, `401`/`412` draft recovery, media replacement, real stored contact + duplicate prevention. |
| Recovery scenario | Encrypted backup and restore to a new isolated root, Safe Mode, then explicit activation; no real email or network calls. Run on feature acceptance/relevant ops changes, not on every template edit. |
| Responsive/visual | All four references at 1440×1000 and 390×844; reflow/keyboard checks at 320px and 768px; dark mode on home/detail. Font readiness and image decoding before capture; mask runtime dates/IDs only, disable animations. |
| Visual comparison | Same pinned browser/OS/fonts, fixed fixture and per-image manifest; per-pixel threshold 0.2 (after compositing alpha onto the page surface, count a pixel when any normalized RGB channel differs by more than 0.2), max differing pixels 1%, emit expected/actual/diff; compare decoded pixels using a Playwright browser canvas so no image-diff dependency is added. A version mismatch fails with instructions, not an automatic baseline overwrite. Review meaningful deltas even below threshold. |
| Runtime health | No unexpected page error, CSP violation, broken local asset or unhandled 4xx/5xx; explicitly allow only deliberately tested validation/auth/not-found responses. |

**Tier 2:** Keep `python3 cms/scripts/run-tests.py --group all --release` for the next release batch or an explicit Owner request. It covers Rust only; record Admin/browser/visual/recovery results separately. Do not add a release suite to every future theme edit.

## Maintenance and Completion Criteria

A theme/template edit runs relevant package/reader/visual checks; a fixture edit also runs two fresh seeds and the affected negative scenarios; a CMS schema/API change runs the relevant native and Admin paths against this fixture. Future features add coverage only when the shared demo benefits; keep subsystem-specific tests where they belong.

The feature is complete when an unfamiliar Agent can validate/package the theme, create a clean demo, run the documented checks and explain every omitted Stitch widget from this spec. The Owner can then approve the single PR and the agent can merge, record evidence/status and remove the feature branch/worktree/target under the repository workflow. Implementation and executed acceptance are recorded in the linked verification evidence; Owner approval is still required for merge.

*Drafted with EGM.*
