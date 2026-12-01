# Readable public URLs for theme, plugin and media assets

- **Status:** Approved
- **Approved By:** Owner
- **Approval Evidence:** Owner in this chat, 2026-12-01, approved URLs matching the filesystem path for theme, plugin and media, retained legacy routes and requested Chrome relative-import verification.
- **Goldfish Review:** One scoped independent round on the preceding versioned design. Publication guards and compatibility findings were carried into the Owner-approved unversioned design. No second independent round was run.
- **Author:** Orion / Elephant
- **Baseline:** `origin/main@ca6e8fd9f`
- **Migration:** None. Reuse format 2 package descriptors, media path metadata and existing content IDs.
- **Feature branch:** `feat/readable-public-asset-urls`
- **Predecessor:** [Direct Package and Calendar Media Storage](direct-package-and-calendar-media-storage.md)

## Problem and scope

Demo HTML still emits the digest-first URLs for a theme's enqueued CSS and JS even though format 2 stores the package by slug. The CSS/JS resolver in `opendash-core/src/theme/enqueue.rs` builds that URL independently of the active theme's template asset map. The route in `routes/themes/package_assets.rs` supports the newer package-key URL, but a query on a JS module or CSS stylesheet does not propagate to its relative dependencies. Media delivery routes are still keyed by ID and already enforce published references. There is no current general public plugin asset route or public-file declaration.

Deliver readable routes without exposing the site filesystem. Preserve existing public URLs, content IDs and access decisions. Only plugins that explicitly declare public files gain a public asset URL. Existing packages remain valid. Existing site data and backup layouts stay in place.

## URL contract

| Asset | URL generated for new HTML and public URL fields | Resolution |
| --- | --- | --- |
| Theme | `/themes/opendash-starter-theme/assets/preferences.mjs` | Read current descriptor by registered folder slug and verify the current file. |
| Plugin | `/plugins/example-plugin/assets/widget.mjs` | Read current descriptor by registered folder slug, require enabled/ready and require an exact public declaration. |
| Media | `/uploads/2026/12/phong-khach-a7f3c921-thumbnail.png` | Resolve the exact stored filename to a media ID and derivative, then invoke the existing public delivery policy. |

Public URLs match the site-relative file paths. Resolve theme and plugin slugs from their persisted descriptors. Keep both existing `/theme/...` families and the media ID routes. Existing pages and redirects under `/plugins/` retain precedence if they match the exact URL. An asset at a conflicting URL is unavailable and the plugin detail response reports the conflict. Other paths under `/plugins/` retain their current behavior.

Serve current package files with `Cache-Control: public, no-cache` and a per-file ETag. Check availability, allowlist and file integrity before returning bytes or a 304. Use 404/no-store when the current file is unavailable. Keep the established cache and integrity behavior of the existing immutable aliases.

Relative imports and CSS references resolve in the same directory. No added URL segment, query, JS rewriting or version coordination is required. A page that spans a package update may need a refresh. Each request reads the current installed package. Keep existing behavior for development, fallback and unregistered snapshots.

## Files, permissions and compatibility

- Theme enqueues, template asset helpers, CSS tags, shell and preview producers all use the same framework-generated URL for a registered current package. Read the package descriptor under the existing integrity model. Keep the existing template URL validation and per-file allowlist boundary. Supporting a route also requires the document and composition policies to recognize only the exact valid shape. Keep the old digest URL and the existing encoded-key URL with their established validation.
- For plugins, add optional exact-path `public_assets` to host package metadata in manifest schema 4, with an explicit `min_host_version` checked by the existing semver gate. Schema 1–3 packages keep their existing rules and serialization. An absent declaration is empty. Wasm imports and runtime ABI are unchanged. Restrict additions to ordinary static files under `assets/`, with a MIME allowlist for CSS/JS/fonts/raster images. Keep HTML, SVG, manifests, WASM, worker JS, admin files, and arbitrary filesystem paths outside this surface. Use the existing file-count and total-byte limits. Reject duplicate, missing or invalid declarations during ZIP and folder validation. An update that adds public files is blocked by the same guarded update policy as a permission expansion and requires explicit uninstall/reinstall. Show the declared paths during package review. Return server-generated public hrefs for those paths on the authenticated plugin detail response once the plugin is enabled and ready. A folder registration must validate the same allowlist. An update may remove entries without reinstalling. Carry and revalidate the declaration and digests during restore, with existing restore safe mode in effect. Place these files and their digests in package/backup inventories using one bounded accepted file map for validation, inventory and hashing of schema 4 ZIP and folder packages. Keep existing descriptor digests for packages that retain their existing metadata. Changes to a public dependency must change that file’s ETag.
- Public plugin file serving is a host operation and does not execute the plugin. Serving requires current enabled intent, ready descriptor, manifest allowlist and matching recorded bytes at the same publication snapshot. Safe mode denies plugin asset delivery, and the handler hashes the exact bytes it returns from the guarded read rather than hashing one open and serving another. Keep the existing package gate so disable/delete/update cannot expose mixed snapshots. No automatic script injection into the site or Admin. Any future enqueue of plugin scripts needs its own integration with composition policy.
- For media, match normalized `YYYY/MM/filename` against current stored original/thumbnail/variant metadata. Query an indexed original-path candidate or the owning asset then verify the exact derivative path. Recheck the requested path, asset version and public reference under the same media read lease before serving, so a concurrent replace cannot retarget a path. Ambiguous lookup fails closed. Never fall back to opening the supplied URL path on disk. Revalidate readable media URLs through the existing public cache policy. Only emit the readable form where a verified current public file mapping is available. Keep RichText storage, sanitization and reference extraction ID-based. Convert authorized URLs in final public rendering using the resolved media identity, including srcset and permitted structured fields. Extend render policies to accept only the exact new route grammar, and keep private preview URL generation ID-based. A missing derivative or private/unreferenced/draft asset retains the same response policy as the ID endpoint. Reuse existing range, HEAD, MIME, cache and version behavior when applicable. The private/Admin URLs remain unchanged. When a replacement changes the filename or extension, the former readable path may return 404. Previously issued ID URLs still resolve under their original contract.
- Existing `/media/<id>/file`, `/thumbnail`, `/variant/...`, `/theme/<digest>/...` and `/theme/package/<key>/...` remain reachable with their original contracts. Existing stored HTML/JSON/IDs need no rewrite. New public render output uses readable URLs. No public static mount for `uploads/`, `plugins/` or `themes/`.
- Paths must reject traversal, encoded separators, directory requests, symlinks and unsafe file types through validated keys, guarded resolvers and owned descriptors. Test existing content and manual redirects under `/plugins/`. Test route registration against the existing `/media/{id}/variant/{spec_ext}` route and both theme compatibility routes. Verify an exact plugin path collision preserves content or redirects.

## Alternatives considered

- Versioned directories can pin an import graph to one package generation. They add a segment to every URL and stale paths have to expire after an update. The requested path-based URLs serve the installed package and revalidate ordinary browser requests.
- Static directory mounts would expose files independently of their CMS visibility. Guarded routes keep the same readable URL while honoring existing access rules.
- Prefixing plugin paths with `/assets/` avoids conflicts but differs from the disk path. Limit the new plugin route to the exact declared asset shape and give existing content and redirects precedence.

## Detailed Implementation Plan

| Slice | Work and owning modules | Exit condition |
| --- | --- | --- |
| S01 | Add pure path validation in `opendash-core::package_storage`. Wire current theme descriptor, shared enqueue resolver, render and preview callers, and document/composition validation. Add slug resolution to `routes/themes/package_assets.rs`. | CSS/JS producers emit one canonical family and compatibility aliases retain previous behavior. |
| S02 | Extend plugin package validation, descriptor inventory and update admission. Add guarded lookup and static delivery using the plugin enabled/state snapshot. Update plugin package docs with explicit declarations. | ZIP and folder tests agree on exposed files and requests after update, disable and deletion fail closed. |
| S03 | Add path-to-identity lookup in `storage/media` and share ID delivery handlers and public URL builders. Update published theme/content/Builder/SEO producers that expose public media URLs. | Readable image original/thumbnail/variant URLs serve the same authorized bytes as the ID forms. |
| S04 | Run focused drift review, Tier 1 and Chrome E2E in isolated sites. Add verification receipt and link it at approval/closure. | One feature PR with SHA, fixture coverage, and actual browser evidence. |

### Verification Plan

1. Use a fresh site to seed the current Starter. Check the emitted HTML, then open it in Chrome with cache enabled. Require content from the expected CSS and execution of `starter.mjs`, its static relative imports and a fixture dynamic import, plus an actual CSS relative dependency. Check response URLs and browser errors. Repeat on a site with migrated digest aliases.
2. Update a theme and a plugin with changed dependent asset bytes. Assert URLs stay the same and an old ETag returns current bytes after update. Reload in Chrome and verify the updated dependency executes. Verify old digest aliases still return recorded bytes when allowed. Cover slash-shaped paths, encoded separators, unregistered or missing packages.
3. Install equivalent ZIP and folder plugins with public declarations, run relative import checks, and assert disabled/unregistered/undeclared/private files are unreachable. Verify legacy plugin packages still install and their worker/Admin behavior remains covered.
4. Check real media bytes for an original, thumbnail and responsive variant through both URL families. Verify publication and depublication, draft/private denial, replacement, cache versioning, direct-file path rejection and old references. Verify DB/media/backup roundtrip without schema migration.
5. Run repository Tier 1 checks, including affected Rust groups, standards, plan and artifact checks, formatting and the Chrome scenarios above. Record any skipped platform cases.

## Design review

A scoped independent Goldfish round identified collisions with existing `/plugins/` content, plugin admission and inventory gaps, media replacement and RichText concerns, and cache validation requirements. The review concerned the former versioned draft. The current draft removes versioned paths and instead checks stable URLs, cache revalidation and competing content routes.
