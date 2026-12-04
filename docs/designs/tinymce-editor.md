# TinyMCE Editor and Studio HTML Fields

**Author:** Aster / Elephant
**Date:** 2026-12-03
**Updated:** 2026-12-04
**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner chat on 2026-12-04: “Ok, mình duyệt spec. Bạn triển khai theo hướng này, kiểm thử chuyển qua lại Editor và Builder không mất cấu trúc rồi mở PR nhé.”
**Baseline:** `b956d3ac8`
**Goldfish Review:** Independent mixed-content design review and focused follow-up
on 2026-12-04 against `b956d3ac8`: initial 0 Blocker / 3 Major; all 3 fixed and
independently rechecked, 0 remaining Blocker/Major in reviewed scope. Persona and
implementation-readiness standard read in follow-up. [Review report](reviews/tinymce-editor/goldfish_review_report.md).
This is design review closure, not runtime verification or two clean review rounds.

**Implementation:** [feature acceptance](../verification/tinymce-editor.md),
[independent diff review](reviews/tinymce-editor/implementation_review.md), and
[scoped drift report](../research/2026-12-04-tinymce-editor-DRIFT_REPORT.md).
Product source `18c6b3d07`; Owner authorized [PR #672](https://github.com/thientran2359/opendash-cms/pull/672) merge in chat on 2026-12-04: “chốt và merge luôn”.

## Overview

Replace the custom rich text editor with one shared, locally bundled TinyMCE
integration. Remove the blanket Editor lock for entries containing Builder
blocks. In Studio, show an editable HTML textarea and an Edit with Editor button
that opens TinyMCE in a modal.

Owner direction on 2026-12-04 supersedes the earlier flattening proposal:
“Giữ nguyên các block Builder, HTML từ TinyMCE thì Builder tự bọc thành block Text,
chuyển qua lại không làm mất cấu trúc.” Studio editable HTML source and GPLv2+
self-hosting remain selected. No conversion-to-static-HTML action is planned.

## The Problem and Owning Sources

- `cms/admin/src/features/editor/PanelRegionRenderer.tsx:244-293` hides the body
  editor whenever the body includes `<!-- od:`.
- `fields/controls/InlineRichTextEditor.tsx` and `builder/StudioRichTextLightbox.tsx`
  implement separate contenteditable/execCommand editors.
- `fields/UnifiedFieldForm.tsx:289-290` actually dispatches richtext to
  RichTextControl, including Studio; LightboxRichTextTrigger currently has no caller.
- `opendash-core/src/builder_blocks/tokens/serialize.rs:28-107` stores IDs, props,
  metadata and hierarchy in comment JSON. core/text may carry HTML between markers;
  other richtext props may be JSON-encoded. Rendered HTML is not the canonical body.
- `builder_blocks/tokens/parse.rs:20-160` and `parser_state.rs:148-174` already wrap
  freeform HTML in core/text; `attach_text_with_hoist` moves invalid text placements
  to an accepting ancestor. The text chunk limit is 16,384 characters, whole block
  body limit 384 KiB, and ordinary body validation uses 200 KiB.
- `storage/entries/body_and_refs/{prepare_composite_entry_save,forbid_generic_pattern_write}.rs`
  validate block references and update media pins through composite saves. Editor
  body support is independent of Builder capability. Pattern writes are separate.

## Goals and Non-Goals

- TinyMCE edits ordinary HTML, freeform HTML around Builder blocks, and supported
  richtext fields inside existing blocks without erasing block structure.
- Preserve node IDs, order, parents, props, metadata, responsive settings, media,
  Pattern/component references, unknown/provider-inactive blocks and dynamic behavior.
- Builder automatically represents new HTML as Text blocks at valid positions.
- Preserve save/publish, ACL, revisions, SEO, drafts and optimistic concurrency.
- Bundle assets into the single executable; use no CDN/runtime internet dependency.

No flattening, conversion preview endpoint, new writer endpoint, SQL migration,
layout editing in TinyMCE, premium plugins, automatic saves, or changes to server
sanitization/trusted-theme rules. Pattern CPT keeps its dedicated editing protocol.

## User-Facing Behavior

Ordinary HTML entries use a full-width TinyMCE editor. Mixed bodies use the same
editing surface with editable HTML/text regions and labeled protected Builder
structure. Containers retain their hierarchy. Text/richtext regions can be edited;
non-text blocks remain recognizable protected items with Edit in Studio. They are
not expanded into editable static snapshots. Add text at available valid insertion
positions; Builder later sees this content as Text. Changing layouts, deleting or
moving Builder blocks continues in Studio; ordinary text deletion is supported.

Opening Editor, switching to Studio, opening a richtext modal, or saving metadata
must not convert or flatten the body. No Convert to HTML button or destructive
conversion warning. Switching surfaces first flushes the current editor value,
then uses the existing save/discard/cancel navigation flow; no implicit persistence.
Do not load a fresh saved body over an unsaved Editor/Studio draft.

## Technical Plan: Canonical Mixed Body and TinyMCE Projection

### Source model and protected data

Keep the existing values.body wire format: ordinary HTML or HTML mixed with
`<!-- od:... -->` blocks. content_mode is editing-surface metadata, never authority
to discard or reinterpret blocks. Preserve its existing value on ordinary saves;
use existing explicit surface-mode transitions only where currently required.
Public rendering must keep following body structure, including mixed bodies with
content_mode=editor; verify this path before implementation is accepted.

Add a bounded Admin body codec/projection module. Parse source into raw spans,
container/leaf skeleton, field paths and HTML slots; retain original source in a
sidecar outside TinyMCE. Follow the Rust grammar, including core/text paired and
self-closing representations, JSON escaping, freeform spans, depth and size limits.
Do not parse nested comment grammar with a single regex or a generic HTML parser.

Create ephemeral opaque slot tokens bound to the current entry, exact draft
revision and field path. Project containers as non-editable shells and richtext
slots as editable islands; non-text/unknown blocks use inert labels/placeholders.
Never put raw comment JSON, unknown block markup, theme scripts, or unsanitized
HTML into the editable DOM. Dynamic/reference blocks remain references, with no
expansion into editable content and no change to the owning referenced resource.

Use TinyMCE's documented editable/noneditable regions, with explicit insertion
slots at parents allowed to contain core/text. Root text follows the existing
parser's supported wrapping policy. No insertion into a Section/Row or other
restricted container if that would trigger hoisting: offer a valid adjacent/root
position instead. Do not guess child placement when the catalog is unavailable;
retain structure and keep root freeform/known-safe slots editable.

For schema-declared richtext props, expose only active, supported richtext paths
from the block catalog (including supported nested groups/repeaters). Retain all
other props exactly. Do not infer editable fields from arbitrary strings. Unknown,
inactive or unsupported nodes stay opaque; failure to render them cannot delete
them. Existing core/text remains identifiable from the canonical format even if
Builder capability is disabled. Any field binding or unsupported responsive value
stays protected unless the existing field engine resolves an unambiguous editable
literal; never replace a binding/variant object with an edited preview string.

### Extracting an edit without changing structure

Read TinyMCE slot values into a candidate, never persist its raw getContent output
as the canonical mixed body. Verify every protected token appears exactly once
with the same identity, parent and sibling order, and that editable/insertion slots
are in their allowed position. Reject missing/duplicated/forged/reparented tokens,
unknown wrappers or edits crossing protected boundaries. Noneditable is a UI aid;
source-model invariants enforce preservation. Cut/paste, select-all, drag/drop,
undo/redo, toolbar actions and source mode must pass the same extraction checks.

Reconstruct from original source plus validated slot edits. Unchanged spans remain
byte-identical in Editor; a no-op open/close/save returns the original body. Only
an intentionally edited HTML fragment or richtext JSON property may change.
JSON replacement preserves unrelated properties/metadata and escapes `<`, `>` and
`--` using the canonical codec rules. Protected wrappers/tokens never enter body,
requests, drafts, public output or clipboard data offered as ordinary HTML.

Source editing for a mixed body targets the selected HTML slot, never the raw
whole-body block syntax. Ordinary HTML retains full source editing. Pasted ordinary
HTML is sanitized content; pasted Builder markers or forged projection attributes
cannot create or mutate protected blocks. Copying between entries copies editable
HTML only, not tokens or underlying block JSON. Same-entry text undo/redo uses the
matching projection revision; a model replacement resets its token set atomically.

Emptying an editable Text slot leaves its existing node/ID/configuration intact.
Removing freeform text affects only that span. Ordinary HTML may be normalized
according to the shared richtext policy after an actual edit; structural equality,
not byte identity, applies after an intentional Studio serialization or first-time Text wrapping of new HTML. Stable node
IDs, parent/order and effective untouched configuration are mandatory across Studio
save/reload. The existing Builder writer strips only active-schema properties
strictly equal to declared defaults (storage/builder/mutations_and_save.rs:97-122).
That existing default elision is an enumerated allowed semantic equivalence, not
permission to drop unknown/inactive props, explicit non-defaults, responsive values
or metadata. Tests compare defaults using the same pinned catalog snapshot and
still compare all other properties exactly. Catalog changes trigger a conflict or
fresh validation, never a retroactive relaxation of the preservation assertions.

### HTML wrapping, size limits and save lifecycle

New HTML remains a freeform span in the Editor body and is wrapped through the
existing Builder open/parser path; do not rewrap existing blocks or create a
second canonical document. Ensure catalog-valid placement and stable IDs after
the first wrapping/save. Repeated toggling must not add nested Text wrappers,
duplicate nodes or change existing IDs.

Respect the 200 KiB ordinary HTML and 384 KiB mixed body limits, plus per-field
UTF-8 byte limits and 16,384-character core/text limit. The current parser chunks
freeform by character/newline, which may split a long HTML element. Before accepting
new long freeform content in Studio, prepare equivalent Text nodes with a shared
Admin helper that splits only at valid DOM boundaries, preserving/reopening inline
ancestors and content order. Existing IDs must not be regenerated; new chunks get
unique IDs through existing node ID helpers. If one indivisible element cannot be
represented within the existing limit, keep the original draft and show a specific
error; never truncate or silently split tags. Ordinary Editor save remains available
within its limit. No core parser/limit change is included in this design.

Wire this preparation into the common Mode 2 StudioWorkspace hydration path, not
only the Editor's Open Builder button. It covers direct links, reload, browser
history and saved/restored Studio drafts. The current getEntryBuilder response is
already leniently parsed/chunked; never use its document to recover original HTML.
Use matching-identity/version raw getContentEntry.values.body and the shared
lossless codec to build the local candidate before setEntryDoc. Keep original source,
source digest, catalog and entry-version binding; discard stale responses or request
a coherent reload on mismatched versions. Do not combine two unrelated read snapshots.
The Builder GET's capability/ACL/conflict checks still apply for entering Studio.
Preparing a candidate is local and performs no implicit save. Preserve a retained
Studio draft only when its recorded source/version binding matches; otherwise show
conflict recovery instead of replacing it. A clean no-op visit must not persist a
normalized candidate. Only an explicit Save writes newly wrapped/chunked HTML,
then adopts the returned authoritative version/document and stable generated IDs.
Test prepared candidates against the actual Rust parser and Builder save validation.

Apply the same preparation before committing an edited long freeform fragment in
a mixed Editor body: public rendering also uses the Rust block parser, so waiting
until Studio opens would be too late. Replace only that newly added/edited over-limit
span with safely chunked canonical core/text nodes at the validated position,
allocate IDs once when forming the valid draft, and preserve those IDs on retries,
autosave/draft recovery and later toggles. This automatic representation change
is Text wrapping, never flattening an existing Builder node. Short freeform spans
may stay freeform. Existing unchanged block spans remain byte-identical. Pure HTML
stays ordinary HTML within its limit until common Studio hydration prepares it.
If safe chunking fails, preserve the pending edit and block mixed-body save and
Studio transition; do not allow Save to publish a malformed/silently chunked result.

The body adapter must work with the locally restored/current draft, including
unsaved/new entries; it must not depend on getEntryBuilder returning a fresh saved
body. Existing entry Builder gates cannot block Editor access when Builder support
was disabled but Editor body editing is still authorized. Existing ACL/capability
checks remain in force; enabling both body supports to false is not bypassed.

Synchronous flush creates one candidate body for EditorDraftStore and composite
save, through api/client.ts. Preserve the source model and latest valid candidate
across initialization failures, 401/412, schema changes and node/entry switches.
On extraction failure, retain live edits in a recoverable editor session, block
saving/navigating as though a successful flush occurred, and offer Undo/retry or
explicitly discard back to the last valid candidate; never silently save stale text.
Retain draft/source/slot recovery in RAM only via EditorDraftStore, never browser
localStorage/sessionStorage. Session reset/quarantine clears pending richtext recovery;
explicit discard clears it with the entry draft. Do not persist ephemeral DOM tokens; recover valid canonical drafts plus ordinary
pending slot edits bound to the source digest/path. Invalid edits cannot be restored
onto a different source. No automatic retry against a newer entry version.

### Scoped media reference reader correction

The current mixed-body media reader has a concrete gap: field_media_refs.rs skips
ordinary field scanning when body contains block markers, while
builder_blocks/tokens/refs.rs:55-190 scans comment payloads and skips the paired
core/text HTML and freeform gaps. Thus an Editor composite save can remove public
media-reference rows even when an untouched image remains in the body. This must
be fixed as part of compatibility, not worked around by rewriting all Text blocks.

Extend the existing bounded canonical reference scanner to collect recognized
richtext media from paired core/text inner HTML and freeform gaps at the current
stack position, with the existing richtext extractor and actual catalog/ACL rules.
Use the same supported HTML/image URL limits and canonical media ID resolver;
no arbitrary string/URL matches grant access. For paired core/text, merge its HTML
content with the decoded props before schema collection; preserve its other props.
Freeform gaps are treated as the Text nodes the parser would create: respect the
active Text schema and effective ancestor after valid-placement handling. Do not
hoist private/inactive source into a public reference: inactive_depth, withdrawn,
unknown-provider gates remain conservative. Non-schema fallback/delete-pin scanners
keep their existing responsibilities; no new public eligibility is inferred from
mere preservation. Existing public reference rows may legitimately disappear under
current ACL/provider policy; preservation promises must not bypass that policy.

Existing server validation, composite transaction, hooks, revisions, search,
admission/version/schema fences and publication policy remain authoritative. No new
SQL/schema/writer or save logic is duplicated. This scoped reader correction must
be used by the existing composite reference-validation/sync path; include direct
save tests, not only pure codec fixtures. Keep existing opaque block refs and new
HTML image refs, test removing the final image removes only its eligible refs, and
verify draft/private/missing-provider/inactive-parent cases do not gain public ACL.
No changes to sanitizer allowlists, private media access or extension trust policy.
Core context adds the existing unified field schema for catalog/reference rules;
Goldfish follow-up includes this scoped core reader correction and privacy tests.

## Studio and Shared TinyMCE Integration

Route actual Studio fields through UnifiedFieldForm/RichTextControl with an
explicit presentation prop propagated through nested/repeater fields. Do not infer
Studio from field names or URLs; updating the unused trigger alone is insufficient.

Studio sidebar: labeled editable HTML textarea, byte feedback, existing disabled
state and Edit with Editor button. This field contains richtext HTML, never an
entire block body. Opening the modal loads the latest field source. Use a local
working copy: Apply updates that field in the Studio draft; Studio Save persists
it. Cancel/Escape leaves its pre-modal value intact. Dirty close confirms discard;
restore trigger focus, trap focus and respect TinyMCE nested dialog Escape. Switching
nodes cannot move modal edits to another node. Init failure leaves source available.

Extract existing HTML/media helpers into a shared module before replacing both
custom editors. Preserve server-supported formatting, toolbar minimal/standard,
MediaPicker, selection bookmarks, canonical media IDs and public/admin media URLs.
Resolve readable URLs through current media metadata; do not assume only legacy
hash URLs. Preserve external updates/SEO proposals without repeatedly resetting
focus/undo. An externally replaced body invalidates the whole old projection.

Load TinyMCE code, skins and plugins on demand from embedded same-origin assets.
Pin the chosen supported release and lockfile while keeping existing pins. Verify
packaged binary base paths and existing Admin CSP without wholesale relaxation.
Use only formatting the server supports. Keep the current untrusted HTML boundary;
never solve preservation by disabling XSS sanitization or widening it to raw blocks.

## Dependency and Licensing Decision

Owner selected GPLv2+ on 2026-12-03. Use self-hosted GPL mode, explicit
`license_key: 'gpl'`, required notices/source obligations, and a pinned release.
No commercial keys/cloud dependency or incidental change to repository licensing.

Official references (recheck for the selected release during implementation):
- [TinyMCE licensing](https://www.tiny.cloud/docs/tinymce/latest/license-key/).
- [Editable and noneditable regions](https://www.tiny.cloud/docs/tinymce/latest/non-editable-content-options/).
- [HTML filtering](https://www.tiny.cloud/docs/tinymce/latest/content-filtering/).

## Alternatives Considered

- Flatten/render the whole Builder document: rejected by the latest Owner direction;
  loses hierarchy, configuration and dynamic references.
- Preserve comments only through TinyMCE configuration: insufficient; HTML DOM
  normalization, paste/delete and JSON props still need an authoritative adapter.
- Hide/lock the entire body: rejected; valid text must remain editable.
- Allow TinyMCE to edit layouts directly: outside this feature's scope.
- Separate stored Editor/Builder copies: rejected; diverging sources risk overwrite.

## Critical User Journeys (CUJs)

1. Ordinary HTML → TinyMCE edit/save → Builder wraps HTML as Text → save → Editor
   edits it again; content persists, wrapping/IDs stabilize.
2. Nested Section/Row/Column plus Text, images, responsive props and dynamic refs →
   Editor edit Text/add HTML → save/reload → Builder: untouched structure/refs and
   behavior preserved; new HTML is Text at the intended valid position.
3. Repeat Editor↔Builder several times, including metadata-only saves and no-op
   visits: no flattening, duplicate wrappers, ID churn or configuration loss.
4. Studio HTML source → TinyMCE modal → Apply/Cancel → Studio Save/reload preserves
   the intended field only; keyboard/focus and node changes remain safe.
5. Missing providers, malformed regions, disabled Builder, 401/412, draft restore
   or stale external updates retain source and expose usable authorized text slots.

Malformed/ambiguous regions are locally protected with an actionable diagnostic;
never run recovery serialization over them just because Editor opened. If a safe
boundary cannot be established, preserve the full ambiguous range, keep independent
valid regions editable and explain the scoped limitation. Do not claim malformed
input is a lossless editable document.

## Approval Gate

Owner approved the revised mixed-content design and implementation on 2026-12-04.
Implementation, scoped verification and one Feature PR are authorized. Merge remains
subject to the separate step-7 Owner decision.

## Detailed Implementation Plan

### Slice S01: Shared TinyMCE and actual Studio HTML controls

- **Dependencies:** Owner direction approval; GPLv2+ selected; independent Goldfish.
- **File Ownership:** `cms/admin/package.json` and lockfile; shared TinyMCE/HTML/media
  helpers under `cms/admin/src/fields/controls/`; InlineRichTextEditor.tsx,
  RichTextControl.tsx, UnifiedFieldForm.tsx; builder/StudioRichTextLightbox.tsx,
  StudioFieldControls/link_richtext.tsx and real callers; SingleEditWorkspace.tsx
  synchronous flush at save/navigation; vite.config.ts/embedded
  asset configuration as required; Admin/builder READMEs; l10n catalogs.
- **Acceptance Criteria:** ordinary HTML uses TinyMCE; actual Studio richtext fields
  expose editable source and modal, including nested fields. Apply/Cancel, media,
  toolbar/byte limits, ACL and packaged offline asset loading work.
- **Rollback:** revert UI/dependency changes; canonical stored HTML is compatible.

### Slice S02: Lossless mixed-body projection and Editor/Studio integration

- **Dependencies:** S01; source-span codec fixtures verified against Rust grammar.
- **File Ownership:** new bounded codec, projection, slot/extraction/HTML wrapping
  modules under `cms/admin/src/features/editor/` (Create); PanelRegionRenderer.tsx,
  SingleEditWorkspace.tsx and EditorDraftStore.ts; shared TinyMCE props; existing
  StudioWorkspace.tsx common Mode 2 hydration/retained-draft handoff and node ID helper reuse; focused Admin fixtures.
- **Acceptance Criteria:** no blanket body lock; known text slots editable; opaque
  blocks/layout preserved. New HTML safely wraps; extraction enforces token/structure
  invariants, stale updates and source-mode/paste safety. No destructive conversion.
- **Rollback:** revert integration; mixed body format stays server-compatible.

### Slice S03: Media compatibility and round-trip verification

- **Dependencies:** S02 complete; scoped reference-reader correction approved with the design.
- **File Ownership:** `cms/crates/opendash-core/src/builder_blocks/tokens/refs.rs`
  and focused reference tests (Modify); `storage/entries/` tests exercising existing composite
  validation/sync (production storage callers only if needed to thread the same
  existing limits/catalog policy); `cms/admin/src/studio/StudioWorkspace.tsx` common
  hydration and retained-draft handoff; focused Rust/Node interoperability tests using canonical
  parser/serializer and validation; browser acceptance script under cms/scripts/;
  docs/designs/tinymce-editor.md, SITEMAP, review report and
  docs/verification/tinymce-editor.md; related feature READMEs.
- **Acceptance Criteria:** repeated Editor→Builder→Editor browser acceptance preserves
  hierarchy/IDs/refs while edits persist; packaged offline load and recovery verified.
  paired/freeform media refs survive eligible composite saves with privacy gates
  unchanged. Drift reviewed, one feature PR prepared with actual results and NOT RUN items.
- **Rollback:** revert feature commits; do not rewrite site bodies as cleanup.

### Target File Actions

Selected dependency: `tinymce =8.11.1` (GPL self-hosted).

Create these feature modules (each <=600 LOC):
- `cms/admin/src/fields/controls/tinyMceBundle.ts`: lazy same-origin TinyMCE code/skin/plugin bundle.
- `cms/admin/src/fields/controls/TinyMceEditor.tsx`: shared lifecycle/toolbar/media integration.
- `cms/admin/src/fields/controls/richTextMedia.ts`: authenticated calendar-path to canonical-ID resolution; fail without losing source.
- `cms/admin/src/fields/controls/richTextHtml.ts`: existing HTML/media helper extraction.
- `cms/admin/src/features/editor/mixedBodyCodec.ts`: bounded spans/grammar/JSON escaping.
- `cms/admin/src/features/editor/mixedBodyProjection.ts`: sidecar/skeleton/token checks.
- `cms/admin/src/features/editor/mixedBodyHtml.ts`: safe HTML chunks/wrapping/slot sanitization.
- `cms/admin/src/features/editor/MixedBodyEditor.tsx`: actual mixed Editor surface.
- `cms/admin/scripts/test-mixed-body-editor.mjs`: focused frontend interoperability fixtures.
- `cms/scripts/tinymce_editor_e2e.py`: disposable-site/browser acceptance entry point.
- `docs/verification/tinymce-editor.md`: actual implementation/test evidence, created after implementation.

Modify these existing owning files as described in the slices:
- `cms/admin/src/api/media.ts` (expose existing original/thumbnail path metadata in the Admin type).
- `cms/admin/package.json`, `cms/admin/package-lock.json`, `cms/admin/vite.config.ts`.
- `cms/admin/src/fields/controls/{InlineRichTextEditor,RichTextControl}.tsx`.
- `cms/admin/src/fields/UnifiedFieldForm.tsx` (propagate presentation to nested fields).
- `cms/admin/src/builder/BuilderInspector.tsx` (key field controls by selected node/viewport to scope modal lifetime).
- `cms/admin/src/builder/StudioRichTextLightbox.tsx` and `StudioFieldControls/link_richtext.tsx`.
- `cms/admin/src/features/editor/{PanelRegionRenderer,SingleEditWorkspace}.tsx` and `EditorDraftStore.ts`.
- `cms/admin/src/studio/StudioWorkspace.tsx` (common Mode 2 hydration).
- `cms/crates/opendash-core/src/builder_blocks/tokens/refs.rs` and existing
  `cms/crates/opendash-core/src/builder_blocks/tests/tests/suite_02.rs` for reader fixtures.
- `cms/crates/opendash-server/src/storage/entries/tests/tests/suite_01.rs` for composite reference regressions.
- `cms/admin/src/builder/README.md`, `cms/admin/src/features/README.md`, `cms/l10n/opendash.pot`, `cms/l10n/vi.po`.
- This spec, `docs/designs/SITEMAP.md`, and
  `docs/designs/reviews/tinymce-editor/goldfish_review_report.md`; create
  `docs/designs/reviews/tinymce-editor/implementation_review.md` and
  `docs/research/2026-12-04-tinymce-editor-DRIFT_REPORT.md` for implementation review/drift evidence.

No new server route, migration, write protocol or core parser modification. Reuse
reference scanner callers unchanged; if an integration requires changing another
production file, amend its explicit ownership/reason before implementation.

### Verification Plan

Between slices: only run-tests.py --check and Admin typecheck, then checkpoint.
After all code: standards/self-test, plans/self-test, agent artifacts, cargo fmt,
Admin build, strict i18n, run-tests.py --changed and git diff --check. Run focused
codec/projection interoperability tests and disposable-site E2E, then compact
implementation/drift review before one PR. No Tier 2 outside release scope.

Codec tests: paired/self-closing core/text, nested containers, JSON escaping and
comment boundaries, unknown/inactive/provider-less blocks, CRLF/Unicode, malformed
spans, duplicate IDs, depth/byte/character limits, long HTML with inline markup,
empty text, valid insertion placement, token forgery/missing/duplicate/reorder,
clipboard/source mode, full-selection deletion/paste, undo/redo, stale projections.
Test paired Text/freeform image reference collection and composite save pins with
active/inactive/missing providers and private/draft eligibility. Assert no-op exact
source identity in Editor; post-Studio semantic equality of all
untouched IDs/parents/order/props/meta plus stable one-time HTML wrapping. Compare
frontend-produced bodies with real Rust parsing and actual Builder save validation.

Browser acceptance: at least three repeated round trips, edits to existing Text and
schema richtext props, new HTML before/between/after blocks, mixed media pins,
responsive props and dynamic/Pattern refs retained, missing provider/disabled
Builder fallback, direct Studio links/reloads, matching/mismatching hydration versions,
new/unsaved and restored entries, metadata-only/no-op save,
current keystroke flush, extraction failure recovery, 401/412/schema conflict,
SEO proposal replacement, draft/publish, real Studio nested field dispatch,
modal Apply/Cancel/Escape/nested dialogs/focus and node switches, toolbar/limits,
packaged binary without network, mobile overflow. No live demo writes. Record
source SHA, actual tests and remaining limitations; do not claim runtime proof
from design review alone.
