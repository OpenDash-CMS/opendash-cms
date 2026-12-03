# TinyMCE Implementation Review

**Date:** 2026-12-04
**Baseline:** `b956d3ac8`
**Reviewer:** independent fresh-context Goldfish (`goldfish_tinymce_diff`), read-only.
**Result:** 0 remaining Blocker/Major within the reviewed implementation/fix scope.
This is source review, not runtime evidence. Runtime evidence will be recorded in `docs/verification/tinymce-editor.md`.

## Findings and resolutions

1. **Major: readable images lost on surrounding edits.** The original HTML helper
   accepted hash URLs only. Added authenticated media metadata resolution before
   visual loading/canonical serialization, exact original/thumbnail path checks,
   and explicit failure with source retention instead of image deletion. The server
   sanitizer and media access policy remain unchanged.
2. **Major: delayed catalog arrival replaces edited content.** Mixed-body controls
   now wait for initial catalog/media preparation before exposing editable slots.
   Retry uses the latest valid canonical source, not the initial render's body.
3. **Major: large unchanged freeform gaps lose media refs.** Existing Text field
   limits are smaller than an entire mixed freeform gap. Reference collection now
   uses the existing HTML media extractor over a complete body-bounded gap, retaining
   active Text/provider/ancestor gates. Paired Text inner HTML also contributes refs.
4. **Major found in focused fix review: stale async resolution overwrites external
   replacement.** Source work is invalidated on external values and owner changes;
   originating callbacks are captured. Pending external replacements freeze old
   projections/commits and synchronous flush until the matching source is ready.
   Field/modal lifetimes are keyed to entry or node/viewport identity.

The reviewer independently rechecked these corrections and closed the remaining
finding. No additional broad review round or two-clean-round convergence is claimed.
Subsequent primary hardening binds pending slot recovery to exact canonical/source
and field addresses, bounds Unicode Text chunks by both characters and bytes, and
compacts empty insertion regions. Pending richtext recovery uses the existing
RAM-only EditorDraftStore lifecycle (clear/quarantine/discard); no browser storage
is used, following the Single Edit R5 contract. Runtime acceptance is recorded separately.
