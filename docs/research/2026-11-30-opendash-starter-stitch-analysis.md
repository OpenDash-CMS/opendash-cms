# OpenDash Starter Theme — Stitch design analysis (2026-11-30)

- **Author:** Aster
- **Source:** [OpenDash Starter Modern Personal Blog](https://stitch.google.com/projects/15442330291275010182?pli=1), private project, read through the Owner-provided Stitch MCP connection.
- **Method:** Retrieved all four `get_screen` results, decoded each HTML export and image download, inspected all four screenshots and read their HTML text, layout classes, token configuration and interaction scripts. No Stitch design was modified. Credentials and signed/download URLs are excluded from this document.
- **Code baseline:** `fc4ac1331b514dd8a76a9acdd38a145cfe0779f1`.
- **Export caveat:** MCP screen dimensions and downloaded image dimensions differ. Screens 1/3/4 have 1280px-wide JPEG captures; screen 2 has a 2560px-wide PNG. These are desktop references, not four responsive variants. Screenshots 1 and 4 contain missing/blank text regions and a broken logo; the HTML contains the omitted text. Restore intended content rather than copying those capture defects.

## Source inventory

Hashes cover decoded UTF-8 HTML bytes captured on 2026-11-30; a later Stitch edit requires a new capture and design review.

| Screen | Title | Screen ID | HTML SHA-256 |
| --- | --- | --- | --- |
| 1 | Trang chủ & Bài viết - OpenDash | `15a49ef1de2f4d488e2a88192d3f687a` | `9c0fab26ebfc30fe36cdba7c90162ca0736e7ed8ae0b95e5ae8ba7d1387cb92e` |
| 2 | Chủ đề & Thẻ - OpenDash | `cfe767810840437681c457b7ebea7eb6` | `947ae60b871fc20ee848f347ae1f993c6d326a964765f746c84c9bb6ad0caf39` |
| 3 | Chi tiết bài viết - OpenDash | `6263b86de291402cad165d0a6179b10b` | `d02a1f2cd4f973434cc1d3afee9d66d3c556db42265cbc97a8eb7c7ac2596de3` |
| 4 | Giới thiệu tác giả - OpenDash | `74c3675828ab405a890b5d7acaee9c43` | `4e26888f303033fdf721e385c1b34df19bc63a2ab6b244e771113a2ff6242e30` |

## Shared visual system

The four screens share a fixed 64px header, a centered `max-w-[1140px]` container, light gray page surfaces, white cards, dark navy primary controls, subdued blue/gray labels and generous vertical spacing. Headings use Space Grotesk, prose uses Inter and metadata uses JetBrains Mono. The exported spacing scale is 4/8/16/24/40/64/96px, with horizontal margins 20px mobile, 32px tablet and 48px desktop. Display text is 56px/1.1 on desktop and 36px/1.15 on mobile; large headings are 36px/1.2 and 28px/1.25. Prose is 16px/1.65 and article lead text is 18px/1.75.

Observed colors: `surface #f7f9fb`, `surface-container-lowest #ffffff`, `surface-container-low #f2f4f6`, `surface-container #eceef0`, `primary #091426`, `primary-container #1e293b`, `on-surface #191c1e`, `on-surface-variant #45474c`, `outline #75777d`, `outline-variant #c5c6cd`, `secondary-container #d5e3fc`. Cards generally use 8–12px radii and low-contrast shadows. Some generated class names such as `rounded-full` have customized values; copy the visual intent rather than assuming Tailwind defaults.

The exports load Tailwind's CDN runtime, Google Fonts and Material Symbols, and remote image URLs. They contain placeholder `href="#"`, prototype `data-path` routing and static counts. Production must replace these with packaged CSS/fonts/icons/media, CMS-resolved URLs and actual data. Do not preserve hidden scrollbars, inaccessible icon-only controls, missing alt text or fake telemetry.

## Screen 1 — Trang chủ & Bài viết

Structure: shared header → split editorial hero (headline, description, two CTAs and version card) → large image/text featured post → category pills and sorting label → three-column post cards → mid-grid newsletter band → additional cards → pagination → newsletter/social footer.

The HTML supplies the full headline “Nền tảng Blog / Tối giản & Hiện đại.” where the screenshot is incomplete. The category script only hides cards already present in the exported HTML; it does not query a complete blog or paginate filtered results. Counts such as 42 posts, category totals and “1,840+” subscribers are fixed sample text. The sort control does not establish a supported CMS sort contract. Card bookmarks and the global light/dark button require explicit behavior.

Production mapping: core index/archive pagination and post data; a first-page featured presentation; category archive navigation; real publication dates and reading time; responsive cards; optional local bookmarks; an honest contact CTA in the newsletter-sized band until a newsletter provider exists. No hardcoded performance score or subscriber count.

## Screen 2 — Chủ đề & Thẻ

Structure: directory heading and search input → five topic cards (three columns, then one normal and one double-width card) → tag-chip band → post grid → empty result state and reset control → pagination → shared footer.

The five topic names are Frontend, UI/UX, Product Thinking, AI, and Life/Reading. The 10 tags include React, TailwindCSS, Typography, NextJS, Productivity, Sách hay, Design Systems, LLM, Kỷ luật and UI Architecture. These are editorial sample values, not a requirement to add technologies to OpenDash. Card counts differ from screen 1 and are not a consistent dataset.

The prototype supports in-memory category + tag + text filtering over six hardcoded cards. A server implementation cannot infer complete results from the current page. Proposed first release: curated topic cards referencing real category terms, tag archive links, local directory-name filtering, a clearly labeled bounded recent-post section, and complete browsing on core taxonomy archives. Combined global faceted search and popularity ranking remain separate CMS work.

## Screen 3 — Chi tiết bài viết

Structure: breadcrumbs → long title and author/date/read-time row → social rail + main article + sticky right TOC → cover/caption → lead/drop-cap → inline TOC → four sections with quotation, token diagram, code example and stats → tags → author card → discussion form/comments → three related posts → footer.

The screenshot contains fixed 2.4k views, 142 likes and a discussion count inconsistent with the visible comments. The code-copy script uses a hardcoded snippet instead of copying the displayed code. Both TOCs must be generated from the same live heading list and handle duplicate headings. Related posts must use public core context, not hardcoded cards.

Production mapping: `entry`, `breadcrumbs`, `related_entries`, `od_content()` and responsive media; accessible code-copy of actual `pre > code`; canonical URL share/copy; local bookmarks without a server account; no view/like counters or comment form without a working backend. Editorial statistics inside article content must be labeled examples and must not be presented as measured OpenDash results.

## Screen 4 — Giới thiệu tác giả

Despite its title, the current HTML introduces OpenDash Starter Theme rather than an author's biography. Structure: product/profile split hero with version/performance badges → feature grid → four template/showcase cards → three-column tools list → contribution/contact section → footer. Large screenshot gaps are capture defects; the HTML includes the missing hero and feature text.

The copy claims Astro/Next.js, Markdown/MDX, KaTeX/Shiki, dynamic OG images, RSS, four shipping theme variants, MIT licensing and perfect Lighthouse scores. These claims are not established by this repository and must be rewritten. This proposal uses an editable “Giới thiệu OpenDash Starter Theme” demo page explaining actual Rust/SQLite, Theme Format V1, Studio, content and SEO features. It does not invent a personal biography. The “Dự án” header link targets the showcase section on that page, not a new project CPT or archive.

The contact prototype reveals a success notice and resets the form without submitting anything. Replace it with `core/contact-form`, persistent submissions and real pending/error/success states. “Information is 100% private” must become a factual, bounded statement about who can access the stored submission. Newsletter and RSS links stay absent until configured with a real destination.

## Code findings that constrain the design

- `builtin_themes/mod.rs:19–25` identifies the existing embedded `opendash-starter` 1.0.0.
- `storage/theme/types.rs:151–268` installs that built-in at bootstrap; lines 167–216 delete mismatched non-folder revisions and may clear active selection. Reusing that identity for a separately versioned showcase theme would couple normal restart to upgrade behavior. Use `opendash-starter-theme` for this package and keep embedded fallback unchanged.
- `content_render/page_render.rs:164–199` provides URLs, excerpt, dates, cover, reading time and taxonomy views. `entry_author.rs:4–7` only provides author ID/username, not a full user profile.
- `storage/public_content/entry_lookup.rs:525–569` exposes directory terms without canonical URL or public post count; do not fabricate URLs or counts. Hydrated `term_ref` options carry the resolved term URL (`field_hydrate/media_and_links.rs:116–130`).
- `opendash-core/src/blueprint/mod.rs:98–119` has term/entry basics but no term assignments, media upload or contact form definitions. `storage/blueprint/mod.rs:115–136` activates a theme before the content transaction. Demo seeding cannot promise one atomic blueprint operation.
- `builtin_blocks/list/block.json` supports bounded content lists (1–24) and excludes reusable theme-pattern context; `contact-form/block.json` similarly excludes `theme_pattern`. Assemble those page nodes after import; reusable patterns must not contain unsupported context-dependent nodes.

## Scope proposal for Owner review

Preserve the visual system and four principal journeys, add honest search/archive/404/mobile states, package demo data separately from theme activation, and test the running native CMS. Introduce no DB migration, generic filtering engine, user-profile system or server newsletter/comments in this feature. The detailed proposal and explicit differences from Stitch are in [the design spec](../designs/opendash-starter-theme-and-blog-demo.md).
