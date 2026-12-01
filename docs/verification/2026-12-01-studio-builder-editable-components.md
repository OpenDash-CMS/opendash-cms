# Studio Builder editable components — feature verification

Status: **Verified**; merged [PR #652](https://github.com/thientran2359/opendash-cms/pull/652) at `f21deb90f21d679c300a2ab914a53d0d3294ae4c` after Owner approval on 2026-12-01. The acceptance checks below used isolated sites; the subsequent authorized demo rollout is handled by the workspace manual-update procedure.

Final source/test commit `f1384553f7439564eaca35a0cb0b5457f9a9ff5c`. Production lifecycle/rendering fixes `fb1c6ce7e6bcdef73cbe386978a7d2d6c5207e59`; narrow sidebar `7bad027bdfedcff90907c09574e71eaef9f1b54f`; locale render-frame/copy repairs `be4ac72147d045864a80c820cecc272eeda2f226`. Subsequent closure changes contain documentation only. [Machine-readable checks](2026-12-01-studio-builder-checks.json).

Branch `feat/studio-builder-layout-editing`, base `b20dab9b3ca04bb6b0ad721ef322913a3a3f2ed0`.
Design: [approved S01–S08 spec](../designs/studio-builder-editable-components-and-ux.md).

## Environment and boundaries

Intel macOS, native Rust debug binary with built Admin bundle; isolated temporary site and dedicated dynamic port50693. Browser checks used Codex's native in-app browser. Two packages keep their exact IDs: `opendash-starter-theme` (A) and `opendash-starter` (B), both version1.2.0. Live-main/demo was not changed. A fixture-only typed Category declaration supplies a competing Taxonomy candidate; production package inventory is unchanged.

## Direct Studio and public-page checks

| Check | Observed result |
| --- | --- |
| Header | Opened actual native tree, edited Brand title, saved, public header readback matched. |
| Footer | Edited Brand title, saved, public footer readback matched. |
| Hero action/callout | Selected the separately authored callout and primary link, changed their text and URL through the inspector, saved each, reloaded Studio and public page; `Callout sửa trực tiếp trong Hero` and `Nút Hero qua Studio` linked to `/studio-information` persisted. |
| Hero interior | Opened shared Hero from Index, changed title and font source/custom size56px; validated preview, Save, return, Studio reload and public page retained both. Theme typography originally measured45.585px; unset size no longer becomes10px. |
| Post Card children | Double-clicked third rendered title; selected occurrence2 stayed on story1 after preview swap. Changed title to3XL (computed28px), selected parent Card, changed imageLeft and Archive appearance. Columns became175.594px/263.406px; shadow changed. Saved Index, reloaded Studio and public page retained the layout and child setting. |
| Mobile and interaction | Card collapsed to one331px column; native Header Menu opened in Interaction mode. Theme scripts remain confined to public pages and preview submissions stay blocked. |
| Parent/child drafts | Kept dirty Index, opened and saved Hero, returned with Card changes and Undo/Redo intact. An explicit child-source baseline refresh retained parent edits and then enabled valid Save. No second discard prompt. |
| Single | Generic Single disclosed `single:type:post`; Open layout selected that actual public winner. Changed its native Entry Title to2XL (computed24px), saved and checked the public post. |
| Archive | Generic Archive disclosed `archive:type:post`; opened it, changed Card imageRight, saved; public `/posts` columns208.391px/138.922px and Studio reload retained the change. |
| Saved theme A/B/A | Activated B through Themes UI; it showed its own Header and default layouts. Edited/saved HeaderB. Reactivated A: its Header, Footer, Hero and Card changes returned in Studio and publicly. |
| Keyboard and drag/drop | Shift+F10 → Move down swapped Hero/Featured; Undo restored the exact tree. Native drag/drop did the same; Undo restored the tree and disabled Save. |
| Inherited color | Hero title began with an empty color field and computedrgb(25,28,30); custom#e11d48 preview computedrgb(225,29,72). Clear restored inheritance. Undo returned exactly to saved baseline and disabled Save. |
| Visible insertion | Adding Heading at the end of Hero created Section→Row→Column→Heading; breadcrumb selected it and preview scrolled it into the viewport (top429px of681px). One Undo removed the complete insertion. |
| Catalog failure/retry | Browser network control blocked only `/api/admin/builder/blocks`: Studio showed an explicit Retry state with Save disabled instead of missing/delete-only blocks. Removed the block, clicked Retry: six Index roots returned, Save stayed disabled. Temporary network interception/block rules were cleared and QA tabs closed. |
| Sidebar/list | Screenshots inspected at280/320/420px. Header/Footer and source badges remain readable; source filter, editable-only and search narrowed to Footer. Vietnamese280px screenshot also inspected; untranslated catalog keys fall back to English. Default width stays320px. |
| Source and usage | Opened source details and Used by12 layouts for Footer; actual human labels and navigation were present. |
| Draft sample | Selected the actual draft post in Single; Open public page was disabled with an unavailable explanation. Restoring Auto does not dirty the document. |
| Footer normalization | A stored legacy label remained visible while a competing typed link label existed. Explicit normalization copied the visible label, preserved URL, supported Undo/Redo, Save and reload without changing appearance. |
| Contextual Hero | Opened Home Hero from Index on the final server: all four surrounding images loaded and three category links stayed present. Desktop/mobile screenshots inspected. |
| Local-draft theme A/B/A | Kept an unsaved HeaderA draft through TemplateList→Keep. B showed HeaderB with Undo disabled. Returning to A restored the exact draft and Undo; public still showed saved HeaderA. Undo returned to saved baseline and disabled Save. |

## API, package and automated checks

- Final isolated matrix ([machine-readable API receipt](2026-12-01-studio-builder-components-api.json)): A40/B28 declared surfaces; editable documents, valid preview, no diagnostics, one full HTML envelope. This is67 shipped surfaces plus one fixture-only typed Category root.
- Invalid content-slot PUT rejected400 with node-addressable issues and no write.
- Page assigned `full_width` and generic Taxonomy with selected Category disclose their actual public layout, including the canonical same-site URL.
- Newly referenced component changed after preview: parent PUT rejected412; regression originally reproduced an accepted stale write.
- Contextual Hero preserves surrounding Card image/terms projections; original regression replaced them with placeholder text.
- Both current package folders pass CLI `--check-theme` at1.2.0.
- Node Studio document/lifecycle/UX/components/policy:33/33 PASS. Field engine:13/13 PASS. Admin production build PASS, with existing bundle-size warning.
- Standards and self-test, plans and self-test, agent artifacts, strict i18n, rustfmt and diff checks PASS. Documentation links, status and receipts are included in the final closure checks.
- Rust unit coverage at `fb1c6ce7e`: core195, SDK6 and server425 PASS. The later narrow changes were verified by the scoped integration reruns below; unchanged suites were not repeated. Switcher interrupted the changed-tests run after340 server cases; the remaining85 were resumed on the exact same binary, checking the test list to ensure no test was hidden by skip prefixes. Server-unit binary SHA256: `af82046e86e36e0bb1477085a6d2541d68c35a6e0ec02337322c2e173623d804`.
- Earlier fixture failures are retained in the investigation history: obsolete preview identity assertions, invalid earlier embedded package content, process-global package-gate503, and a manual resumption missing the repository's canonical macOS TMPDIR. These were corrected at their owning fixture/runner boundaries. The final runner uses `run-tests.py::test_runner_env`; the fixture retries only bounded503, never CAS/semantic errors. The production package gate is unchanged.
- Final integration coverage: **284 PASS**, plus1 pre-existing ignored legacy-binary case. The target totals are builder24, content54, i18n19, ops34, plugin30, plugin_egress_ssrf1, site_media_seo22 and theme100. Rust workspace doc-test command PASS (two library targets, zero doctests).
- The first grouped runs had readiness timeouts under concurrent load. Ops2, Plugin17, locale1 and menu1 passed their complete scenarios on serial rerun, without weakening assertions or adding production retries. Exact skip lists were checked against the executable test list to avoid hiding any unfinished case. This is complete case coverage assembled from resumed/scoped runs, **not** an uninterrupted `run-tests.py --changed` PASS.
- The actual secondary-locale homepage stack overflow was reproduced at the default stack and passed after route-local future boxing, with no global stack increase. The localized404 description now reuses its original translation key. Embedded-Starter version, preview occurrence, computed source-receipt and latest-published assertions were updated to the intentional1.2.0/API behavior. Auto latest explicitly checks Second Post, excludes Secret Draft and excludes synthetic placeholder markup.

## Reproduction commands

The final source was built with `npm --prefix cms/admin run build` followed by `cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server`.

    node --test cms/admin/scripts/test-studio-ux.mjs cms/admin/scripts/test-studio-components.mjs cms/admin/scripts/test-studio-template-policy.mjs cms/admin/scripts/test-studio-lifecycle.mjs cms/admin/scripts/test-studio-template-document.mjs
    npm --prefix cms/admin run test:fields
    python3 cms/scripts/run-tests.py --changed
    cargo test --manifest-path cms/Cargo.toml --locked -p opendash-server --test builder --test content --test i18n --test ops --test plugin --test plugin_egress_ssrf --test site_media_seo --test theme
    cargo test --manifest-path cms/Cargo.toml --locked --workspace --doc

The scripted API matrix exposes `python3 cms/scripts/studio_template_components_e2e.py --help`; `--binary` and `--artifacts` are required, and `--serve` retains only an isolated fixture for native-browser checks. Native interactions used the browser tool in this session. The older Playwright-driven part/region scripts were not launched under the current computer-use tool policy; the five targets, full envelopes, parts and theme isolation were checked by the native/API paths described above.


## Review and limits

One fresh whole-branch review covered base through `02ca60ae5`. It reported no Critical and8 Important groups; all were taken into one continuing fix pass. Review reproductions and native checks are recorded above. No second reviewer was dispatched.

Rulings made during implementation, in order:

1. Owner's Tier0-only policy overrides per-slice runtime TDD from the execution skill. Tests were authored during slices and executed at final acceptance; cost: defects can surface later, compensated by the final regression run.
2. Extract declarative loop rendering into `page/loop_declarative.rs` to keep the owning file under600LOC. Cost: maintainers follow one additional feature-specific module.
3. Add a fixture-only typed Category root to prove competing public-source resolution. Cost: this does not claim a typed Category template ships in the default package; the production resolver is shared.
4. Use exact local fingerprint, echoed generation and a server SHA256 candidate receipt instead of independently duplicating canonical hashing in TypeScript. Cost: future independent hash interoperability requires a contract extension; server consistency does not trust client hashing.
5. Heap-box the home-render future at the two locale SEO dispatch calls rather than enlarge the global Tokio stack. The empty secondary-locale homepage reproducibly overflowed its debug worker stack; an8MiB diagnostic passed. Cost: one route-local heap allocation; the default-stack multilingual CUJ passed after the repair.

Deferred code-review minors: none. New UI strings can use English fallback in an installed Vietnamese catalog that lacks those keys; this receipt does not claim a complete translation refresh.

Tier2 release tests, Windows/Linux browser checks and deployment: NOT RUN. The default-ignored `actual_old_new_old_binary_roundtrip_preserves_data_and_cas` requires external `OPENDASH_STARTER_V100_BIN`; no old binary was supplied or downloaded. Documentation indexing was attempted but the configured CodeGraph engine is absent. No index was fabricated and no dependency was installed for that optional operation.
