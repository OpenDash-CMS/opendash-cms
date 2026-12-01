# Studio Builder editable components — feature verification

Status: implementation and final acceptance in progress; no merge or demo deployment.

Branch `feat/studio-builder-layout-editing`, base `b20dab9b3ca04bb6b0ad721ef322913a3a3f2ed0`.
Design: [approved S01–S08 spec](../designs/studio-builder-editable-components-and-ux.md).

## Environment and boundaries

Intel macOS, native Rust debug binary with built Admin bundle; isolated temporary site and dedicated dynamic port50693. Browser checks used Codex's native in-app browser. Two packages keep their exact IDs: `opendash-starter-theme` (A) and `opendash-starter` (B), both version1.2.0. Live-main/demo was not changed. A fixture-only typed Category declaration supplies a competing Taxonomy candidate; production package inventory is unchanged.

## Direct Studio and public-page checks

| Check | Observed result |
| --- | --- |
| Header | Opened actual native tree, edited Brand title, saved, public header readback matched. |
| Footer | Edited Brand title, saved, public footer readback matched. |
| Hero interior | Opened shared Hero from Index, changed title and font source/custom size56px; validated preview, Save, return, Studio reload and public page retained both. Theme typography originally measured45.585px; unset size no longer becomes10px. |
| Post Card children | Double-clicked third rendered title; selected occurrence2 stayed on story1 after preview swap. Changed title to3XL (computed28px), selected parent Card, changed imageLeft and Archive appearance. Columns became175.594px/263.406px; shadow changed. Saved Index, reloaded Studio and public page retained the layout and child setting. |
| Mobile and interaction | Card collapsed to one331px column; native Header Menu opened in Interaction mode. Theme scripts remain confined to public pages and preview submissions stay blocked. |
| Parent/child drafts | Kept dirty Index, opened and saved Hero, returned with Card changes and Undo/Redo intact. An explicit child-source baseline refresh retained parent edits and then enabled valid Save. No second discard prompt. |
| Single | Generic Single disclosed `single:type:post`; Open layout selected that actual public winner. Changed its native Entry Title to2XL (computed24px), saved and checked the public post. |
| Archive | Generic Archive disclosed `archive:type:post`; opened it, changed Card imageRight, saved; public `/posts` columns208.391px/138.922px and Studio reload retained the change. |
| Saved theme A/B/A | Activated B through Themes UI; it showed its own Header and default layouts. Edited/saved HeaderB. Reactivated A: its Header, Footer, Hero and Card changes returned in Studio and publicly. |
| Local-draft theme A/B/A | Kept an unsaved HeaderA draft through TemplateList→Keep. B showed HeaderB with Undo disabled. Returning to A restored the exact draft and Undo; public still showed saved HeaderA. Undo returned to saved baseline and disabled Save. |

## API, package and automated checks

- Final isolated matrix: A40/B28 declared surfaces; editable documents, valid preview, no diagnostics, one full HTML envelope. This is67 shipped surfaces plus one fixture-only typed Category root.
- Invalid content-slot PUT rejected400 with node-addressable issues and no write.
- Page assigned `full_width` and generic Taxonomy with selected Category disclose their actual public layout, including the canonical same-site URL.
- Newly referenced component changed after preview: parent PUT rejected412; regression originally reproduced an accepted stale write.
- Contextual Hero preserves surrounding Card image/terms projections; original regression replaced them with placeholder text.
- Both current package folders pass CLI `--check-theme` at1.2.0.
- Node Studio lifecycle/UX/components/policy:30/30 PASS. Field engine:13/13 PASS. Admin production build PASS, with existing bundle-size warning.
- Standards and self-test, plans and self-test, agent artifacts, strict i18n and diff checks PASS in scoped runs; final receipt still being assembled.
- Rust first repaired run: core195 and SDK6 PASS; server424 PASS/1 transient503 failure because concurrent fixture installs share the process package gate. The exact failed test passed alone1/1. The fixture now retries only that documented transient503, bounded to1second; all CAS/semantic errors remain visible. Production gate is unchanged. Final full Rust rerun is pending.

## Review and limits

One fresh whole-branch review covered base through `02ca60ae5`. It reported no Critical and8 Important groups; all were taken into one continuing fix pass. Review reproductions and native checks are recorded above. No second reviewer was dispatched.

Tier2 release tests, Windows/Linux browser checks and deployment: NOT RUN. Documentation indexing was attempted but the configured CodeGraph engine is absent. No index was fabricated and no dependency was installed for that optional operation.
