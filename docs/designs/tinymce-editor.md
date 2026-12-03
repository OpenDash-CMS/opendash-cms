# TinyMCE Editor and Studio HTML Fields

**Author:** Aster / Elephant
**Date:** 2026-12-03
**Status:** Draft
**Baseline:** `b956d3ac8`
**Goldfish Review:** Compact independent design review on 2026-12-03 against
`b956d3ac8`; actual Studio dispatch and disabled-Builder fallback findings fixed
and independently rechecked: 0 remaining Blocker/Major. Pattern visibility wording
clarified to follow public expansion rules. Overall design awaits Owner approval.

## Overview

Replace the custom rich text editor with one shared, locally bundled TinyMCE
integration. Remove the blanket Editor lock for entries containing Builder
blocks. In Studio, show an editable HTML textarea and an Edit with Editor button
that opens TinyMCE in a modal.

Owner confirmed in chat on 2026-12-03 that Studio must display editable HTML
source, rather than a formatted preview. Owner also selected “Chuyển toàn bộ sang HTML thường” in chat: conversion
replaces Builder structure with ordinary editable HTML after an explicit local
conversion and subsequent save.

## The Problem

`PanelRegionRenderer.tsx:244-293` hides the body editor whenever the body includes
`<!-- od:`. This protects block data but prevents ordinary text editing after a
Studio save. `InlineRichTextEditor.tsx` and `StudioRichTextLightbox.tsx` implement
separate contenteditable/execCommand editors. The Studio trigger in
`StudioFieldControls/link_richtext.tsx:105-160` currently shows stripped text.

Builder bodies are structured data: core/text uses HTML between comment
boundaries; other leaf props, node IDs, metadata and nesting live in comment JSON.
Passing this body directly through TinyMCE or the HTML sanitizer can erase it.
See `opendash-core/src/builder_blocks/tokens/{parse,serialize}.rs` and
`builder_blocks/parser.rs:44-59` for canonical comment encoding.

## Goals

- TinyMCE for ordinary entry body and existing richtext field editing.
- Entries remain editable from the Editor after using Studio.
- Studio richtext fields expose editable HTML and the TinyMCE modal.
- Preserve save/publish semantics, permissions, media references, drafts and
  optimistic concurrency through existing save APIs.
- Bundle editor assets into the embedded Admin; no CDN/runtime internet dependency.

## Non-Goals

No SQL migration, new writer endpoint, automatic data migration, theme editor,
layout editing inside TinyMCE, premium TinyMCE plugins or cloud subscription.
Do not change existing server sanitization or trusted-theme boundaries.

## Builder to Ordinary HTML Conversion

The Editor no longer shows a dead-end locked notice. For a structured body it
shows a Convert to HTML and edit action. Conversion is explicit and is not run
merely by opening the entry or changing metadata. The Owner selected ordinary
HTML, accepting loss of Section/Row/Column structure and dynamic block behavior.

Prepare a conversion preview on the server from the exact current draft body,
then show the final sanitized HTML as formatted content with a source tab, and
explain that layouts are removed and dynamic content becomes a static snapshot.
List unsupported/removed block types, media or content. Empty/failed rendering
cannot silently replace the original body; fatal diagnostics stop conversion.
Cancel leaves the current body and mode untouched. Apply changes local values.body
and content_mode=editor together; the existing Save/Publish persists both in one
composite save with existing entry-version and schema fences. No automatic save.
An in-session Undo conversion restores the original local body/mode until save.
After saving, existing revision recovery is available where supported; do not
promise a permanent lossless Editor-to-Builder round trip.

Add a read-only POST conversion preview beside the existing entry Builder preview:
`/api/admin/entries/:type_key/:id/editor-conversion-preview`, final registration
matching the actual entry route conventions. Input: exact raw_body, expected entry
version and schema token; bounded to the current 384 KiB block-body limit. Response:
canonical sanitized html, source digest, entry version, schema token, diagnostics
and structured losses. Authenticate with session+CSRF, check body view/edit ACL
before rendering, reject trash and pattern resources, and reuse current entry
read/validation helpers. Conversion must remain available for retained Builder
bodies after Builder support is disabled: separate body edit/visibility permission
from the capability to enter Studio. The existing entry_builder_snapshot helper
requires Builder support, so do not reuse its capability gate for conversion.
When a missing provider prevents faithful rendering, retain source and show a
blocking diagnostic rather than silently converting missing blocks. All DB work belongs in storage. No persistence, mutation
lease, hooks that write data, or new SQL schema. Existing composite save remains
the sole writer and must continue updating revisions, search and media pins.

Do not reuse previewEntryBuilder.html: it includes a full theme shell, Studio
annotations and preview-only context. Reuse the lower-level body renderer with
no annotations or shell, public-equivalent list/reference/field visibility and
normal render budgets. The explicitly edited entry may be a draft, but referenced
lists/media must follow public eligibility and must not expose private data
or draft list entries through the static result. Pattern CPT resources are
private management entities whose authorized rendered output may be expanded
according to public-renderer rules; never include their private fields or source. Finalize richtext/image/icon nonces; remove render-hook placeholders
without executing extension side effects. Expand referenced resources only within
the same public-equivalent constraints and report snapshot semantics in losses.
Render no Header/Footer, public admin bar, theme scripts or full page document.

Produce the final result with the existing server richtext sanitizer and ordinary
body 200 KiB limits. Preserve semantic separation between blocks when layout
wrappers are removed. Canonicalize recognized internal image URLs to supported
media IDs before sanitizing, using the media resolver rather than URL guessing;
unsupported images must be reported. Keep server sanitization authoritative and
do not widen its allowlist. Tables, links, images, lists and headings only survive
where supported. Forms/video/interactive widgets become supported static content
or an explicit reported loss, never an apparently live control.

Bind each response to the exact input draft, entry identity/version and schema.
The UI discards stale requests when typing, switching entries or restoring drafts;
revalidate this binding when Apply is clicked. Preserve both modes and bodies in
EditorDraftStore so 401/412 recovery cannot restore only half the conversion.
Permission/schema changes and 412 require reload/rebase before saving; never
retry by overwriting the newer server version. Save without converting keeps the
original block body intact. Existing Editor-to-Studio wrapping still works for
ordinary HTML but cannot reconstruct the former layout or dynamic references.

## Studio and TinyMCE Integration

The current UnifiedFieldForm richtext branch always renders RichTextControl;
LightboxRichTextTrigger has no current caller. Route actual sidebar richtext
fields through the HTML+modal control in UnifiedFieldForm/RichTextControl, using
an explicit presentation/context prop that propagates through nested fields.
Do not infer Studio solely from field names or URL fragments.

Studio sidebar: labeled monospace textarea showing actual current HTML, byte
feedback, existing disabled/ACL state, and Edit with Editor action. The textarea
and modal operate on the same field; opening the modal loads the latest source.

The modal uses a local working copy with Apply and Cancel. Apply updates the
Studio draft only; the existing Studio Save persists it. Cancel/Escape leaves
the pre-modal field intact. Confirm discarding dirty modal edits; restore focus
to the trigger, trap keyboard focus, and support TinyMCE nested dialogs without
premature Escape handling. Closing/reopening and switching nodes cannot carry
content into a different node. Failed initialization retains the source and
provides retry. Read-only fields cannot be mutated from either surface.

Extract existing HTML/media helpers out of StudioRichTextLightbox to a shared
module before replacing its implementation. Preserve the server-supported HTML
subset, UTF-8 byte limits, field.toolbar minimal/standard, MediaPicker, selection
bookmark restoration, canonical media IDs and public-vs-admin media URLs. Inspect
the current readable media URL support when implementing; do not assume only
hash-based legacy URLs. Preserve SEO proposal updates, draft recovery and external
value changes without resetting focus/undo on each keystroke. Flush the latest
TinyMCE value synchronously before saving or changing editing surface.

Load TinyMCE code and skin/plugin assets on demand from embedded same-origin
assets. Pin the selected supported release and update the lockfile; keep all
existing dependency pins. Verify asset base paths in the packaged binary and
current Admin CSP. No wholesale CSP relaxation. Toolbar actions must produce
HTML the existing server sanitizer accepts; unsupported formatting is excluded.

## Dependency and Licensing Decision

Owner selected GPLv2+ in chat on 2026-12-03. Use the self-hosted GPL edition,
explicit `license_key: 'gpl'`, bundle required license notices and record the exact
pinned release. No commercial key or cloud dependency. Existing repository
licensing is not otherwise changed by this feature; distribution must include
TinyMCE's applicable GPL notices/source obligations.
Sources: [TinyMCE license key documentation](https://www.tiny.cloud/docs/tinymce/latest/license-key/)
and [TinyMCE npm installation](https://www.tiny.cloud/docs/tinymce/7/npm-projects/).
Recheck the chosen release's official installation instructions at implementation.

## Alternatives Considered

- Simply remove hasOdBlocks: rejected because generic HTML editing strips structure.
- Flatten all Builder content automatically: rejected as a default because it loses
  dynamic blocks, responsive layout and future Studio editing fidelity.
- Load TinyMCE from a CDN: rejected for the embedded/offline product contract.
- Keep two custom editors: rejected because Owner explicitly requested TinyMCE.

## Critical User Journeys (CUJs)

1. Given an ordinary HTML post, edit with TinyMCE, save draft, reload, then publish.
2. Given a nested Studio layout, preview conversion, Apply, edit in TinyMCE and
   save: ordinary HTML and editor mode reload together; Cancel keeps all blocks.
3. Given Studio richtext, type HTML, open TinyMCE, format and Apply: sidebar shows
   updated HTML, preview refreshes, and Studio Save/reload retains it.
4. Cancel dirty modal edits, switch nodes, recover a draft after 401/412, or retry
   failed asset initialization: no content is lost or applied to the wrong target.

## Approval Gate

Studio HTML source, ordinary-HTML conversion and GPLv2+ are Owner-selected.
The complete design and implementation plan await the step-4 direction approval.

## Detailed Implementation Plan

### Slice S01: Shared TinyMCE and Studio HTML control

- **Dependencies:** Owner direction approval; GPLv2+ selected; compact Goldfish.
- **File Ownership:** `cms/admin/package.json`, lockfile; new shared editor and HTML/media
  helper modules in `cms/admin/src/fields/controls/`; `InlineRichTextEditor.tsx`,
  `RichTextControl.tsx`, `builder/StudioRichTextLightbox.tsx`,
  `builder/StudioFieldControls/link_richtext.tsx`; `cms/admin/src/fields/UnifiedFieldForm.tsx` and RichTextControl context
  dispatch, including nested/repeater richtext fields; `cms/admin/vite.config.ts` and asset build
  configuration as required; Admin/builder READMEs; `cms/l10n/{opendash.pot,vi.po}`.
- **Acceptance Criteria:** Ordinary HTML uses TinyMCE; Studio shows editable source
  and modal; Apply/Cancel, media, limits, ACL and packaged asset loading work.
- **Rollback:** Revert UI/dependency changes; stored HTML remains backward compatible.

### Slice S02: Explicit body conversion and full acceptance

- **Dependencies:** S01; Owner-selected conversion direction; review of rendering scope.
- **File Ownership:** New conversion preview route beside `routes/builder.rs`, route
  registration, storage projection under `storage/builder/`, existing rendering
  context helpers only as necessary; new conversion API in `cms/admin/src/api/`;
  new conversion UI under `cms/admin/src/features/editor/`, `PanelRegionRenderer.tsx`,
  `SingleEditWorkspace.tsx`, `EditorDraftStore.ts`; scoped Rust tests and browser
  acceptance script; this spec, SITEMAP and `docs/verification/tinymce-editor.md`.
- **Acceptance Criteria:** No dead-end lock; preview/Apply/Cancel/Undo conversion;
  current-draft binding, ACL and sanitizer enforced; body and editor mode save
  atomically; original body unchanged on cancel/failure; converted output reloads
  in TinyMCE; private content is excluded and losses disclosed.
- **Rollback:** Revert feature changes; converted entries remain valid ordinary
  HTML. Recover original layouts through pre-conversion revision where available.

### Verification Plan

Between slices: only `run-tests.py --check` and Admin typecheck, then checkpoint.
After all code: standards/self-test, plans/self-test, agent artifacts, cargo fmt,
Admin build, strict i18n, `run-tests.py --changed`, `git diff --check`; focused
conversion tests and disposable-site E2E, then compact drift review and one PR.

Rust tests cover nested blocks, semantic paragraph separation, tables, links,
images/pins, readable/legacy media URLs, dynamic snapshots, private/draft references,
unknown/invalid blocks, disabled Builder capability, missing providers, nonce finalization, no shell/admin chrome/scripts, budgets,
200 KiB output/384 KiB input, ACL, trash, version/schema mismatch, no DB writes,
and atomic body+mode save. Browser checks cover ordinary HTML and explicit Builder
conversion from current local draft, preview/Cancel/Apply/Undo, stale responses,
latest keystroke save, metadata-only save preserving blocks, read-only/401/412,
SEO proposals, reload/draft/publish, actual Studio sidebar/nested field dispatch, modal Apply/Cancel/Escape/focus, node switches,
byte limits, minimal/standard toolbar, offline packaged assets and mobile overflow.
Use an isolated site and port; preserve the live demo. Record actual results/SHA
and NOT RUN items; Tier 2 remains release-scoped.
