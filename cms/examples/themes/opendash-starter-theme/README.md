# OpenDash Starter Theme

Theme Format V1 (`opendash-starter-theme` 1.2.0). The built-in Starter is a different package. Installing this package never imports demo data.

From the repository root, after building `cms/target/debug/opendash` (`.exe` on Windows), validate and create the supported ZIP:

```sh
cms/target/debug/opendash --check-theme cms/examples/themes/opendash-starter-theme
python3 -c "import sys; sys.path.insert(0, 'cms/scripts'); from pathlib import Path; from starter_blog.seed import package_theme; Path('starter.zip').write_bytes(package_theme())"
cms/target/debug/opendash --check-theme starter.zip
```

The helper excludes source documentation from the archive. Folder validation permits README.md; runtime ZIPs contain only declared package files.

Install the validated ZIP in Appearance → Themes and activate explicitly. `python dev.py --starter-blog` mounts the source theme on the isolated Starter site at port 18767 and preserves edited content. For a manual mount, set `OPENDASH_SITE_ROOT` and `OPENDASH_PORT` to an isolated root and a port other than 18766 before `opendash serve --dev-theme cms/examples/themes/opendash-starter-theme`.

Configure primary/footer menus and public theme options in Studio. Missing optional links, term references and media are omitted. The blog, topics directory, article tools and introduction page follow the approved design spec. Demo content is supplied separately in `cms/fixtures/starter-blog/`.

No newsletter, comments, analytics, subscriber counts, RSS, reader login, MDX or server functions are included. Bookmarks are browser-local. Keep live-main updates under Owner control. See the asset provenance below for font and image provenance.

## Asset provenance

Fonts are OFL-1.1 derivatives subset for Latin/Vietnamese, renamed internally to OpenDash Sans/Display/Mono. Full notices accompany the package. Vietnamese coverage includes the horn-letter bases Ơ/ơ/Ư/ư and precomposed tone marks; it is verified on each packaged subset.

- `assets/fonts/inter-latin-vietnamese.woff2`: [upstream](https://raw.githubusercontent.com/google/fonts/5026800714d07231937d92eb4cceabf06e05d74e/ofl/inter/Inter%5Bopsz%2Cwght%5D.ttf), SHA-256 `8fc1479b5d95ff19677fa35c8c6c5b03b5def787934bbbbb72bf2fa61e45e65b`.
- `assets/fonts/space-grotesk-latin-vietnamese.woff2`: [upstream](https://raw.githubusercontent.com/google/fonts/5026800714d07231937d92eb4cceabf06e05d74e/ofl/spacegrotesk/SpaceGrotesk%5Bwght%5D.ttf), SHA-256 `bfb95a1a2e87af3d3d9d03fc005f51c4199591349b92029068f1a0dbeb3209ab`.
- `assets/fonts/jetbrains-mono-latin-vietnamese.woff2`: [upstream](https://raw.githubusercontent.com/google/fonts/5026800714d07231937d92eb4cceabf06e05d74e/ofl/jetbrainsmono/JetBrainsMono%5Bwght%5D.ttf), SHA-256 `0ffa2342405599b542e16f767ffe9d1a90e4f98c726654a9b539a4e71b3fba2c`.

Demo media are original procedural editorial illustrations drawn for this project; the package screenshot is an actual native-browser capture. No remote design image is required at runtime. Source illustrations replace Stitch remote photos whose redistribution terms were not established. This documented visual deviation preserves the neutral workspace palette and crop; it is not presented as pixel-identical photography.

## Design rules

Source: Owner-provided Stitch project 15442330291275010182 (four desktop references pinned under `cms/fixtures/starter-blog/design/`).

Use neutral gray surfaces, white editorial cards, dark navy controls and blue-gray accents. Display: Space Grotesk-derived OpenDash Display; body: Inter-derived OpenDash Sans; labels: JetBrains Mono-derived OpenDash Mono. Container maximum 1140px; 64px header; spacing 4/8/16/24/40/64/96px. Three/two/one columns on desktop/tablet/mobile. Never hide scrollbars or obscure focused content.

Restore text missing from source captures. Replace prototype routing/counts/actions with core URLs, actual public data and accessible controls. Original local workspace illustrations replace remote generated photos; see the asset provenance above. About introduces real CMS/theme capabilities. No fabricated license, performance or audience badges.

## Rendering contracts

Route and Page Layout files own complete HTML documents, with one native `od:layout` main region and literal `od_head()`/`od_footer()` integrations. Header/Footer live in `template-part/` as editable block sources. Main regions use native layout/query blocks and explicit Template Part references to context-only article tools. HTML parts use literal `od_part("key")` composition with typed core URLs.

A selected `entry_ref` is a public summary, so its featured panel omits full-entry metadata. Draft/unresolved references fall back to the first entry on page one. Separate selections never remove an ordinary paginated card.

For classic posts, one native Entry Content block renders the sanitized body, separately from Entry Title and metadata. No duplicated fallback chrome/title/body is hidden to simulate the layout. Generic entries retain core field presentation. Studio edits the selected main region or Header/Footer source; the surrounding document stays in the theme file. Saved layouts belong to the exact theme ID.

When a local site has no configured SEO origin/canonical tag, the copy tool uses the current entry's core-resolved permalink anchor. It validates same-origin HTTP(S) and strips no content into a fabricated destination. No SEO tags are added by the theme.
