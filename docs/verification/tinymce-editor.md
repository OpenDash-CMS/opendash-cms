# TinyMCE Editor — Feature Acceptance

**Date:** 2026-12-04
**Product source:** `18c6b3d07` (`feat/tinymce-editor`)
**Status:** Implemented; scoped native/browser acceptance passed. Owner authorized PR #672 merge on 2026-12-04: “chốt và merge luôn”.
**Design:** [approved mixed-content specification](../designs/tinymce-editor.md).
**Review:** [independent implementation review and closed findings](../designs/reviews/tinymce-editor/implementation_review.md).

## Resulting behavior

TinyMCE 8.11.1 is pinned, loaded lazily with local skins/plugins, GPL notice and
unminified distribution source. Entry HTML and Builder data share the existing
body field. The mixed-body codec retains original Builder data outside TinyMCE;
only validated richtext slots are reconstructed into the canonical source.
Section/Row/Column, IDs, responsive configuration, metadata and dynamic references
survive transitions. New HTML becomes Text without flattening existing blocks.

Studio richtext shows editable HTML and opens a TinyMCE modal. Apply changes the
Studio draft and Cancel discards the modal buffer. Save/publish remain explicit.
Readable media URLs resolve through authenticated exact path metadata into canonical
IDs. The bounded core media reader now includes paired Text HTML and mixed freeform
gaps while retaining provider/ancestor/public gates. No SQL schema, writer endpoint,
sanitizer allowlist or CSP change.

Draft recovery remains RAM-only under EditorDraftStore authority. Pending slot
recovery is source/field-bound, cleared on discard/quarantine/session changes and
never written to localStorage/sessionStorage. External replacements fence stale
asynchronous editor/media work.

## Executed checks

| Check | Result |
| --- | --- |
| Admin TypeScript/Vite production build | PASS |
| Standards and standards self-test | PASS |
| Plans and plans self-test | PASS |
| Agent artifacts; strict i18n; rustfmt; diff whitespace | PASS |
| Node codec and RAM recovery tests | PASS — 6/6 |
| Final Rust core tests | PASS — 208/208 |
| Selected server Builder/Content unit tests | PASS — 77/77 before final reference-reader hardening |
| Final mixed media composite regression | PASS — 1/1, paired image plus unchanged >32 KiB freeform gap |
| Builder integration tests | PASS — 24/24 |
| Content integration final canonical-path rerun | PASS — 54/54 |
| Detached executable with source dist hidden | PASS — all 6 Admin/asset responses byte-identical |
| Real Chrome acceptance | PASS — three round trips, modal/no-op/structure/media/mobile, 401 and 412 recovery, no runtime errors |

Tier 0 checkpoint checks ran with cargo check and Admin typecheck. The initial
worktree lacked the rust-embed input, so an existing main Admin dist was copied
read-only for compile checking only. Feature Admin assets were then freshly built
for actual runtime verification; no feature runtime claim uses that copied bundle.

The initial `run-tests.py --changed` selected core, Builder and Content. It passed
core/server units/Builder but one Content sitemap timing assertion failed under
load; its isolated rerun passed. A direct Content rerun without the runner's macOS
canonical TMPDIR produced five existing path-guard fixture failures. All five failures were path-sensitive fixture launches. The three initially
rechecked fixtures passed with `TMPDIR=/private/tmp`; the final complete Content
suite then passed 54/54 with canonical TMPDIR and two threads (188.63 seconds).
These attempts are recorded separately rather than described as one green run.
No production sitemap or unrelated test assertions were changed. Final results
are recorded for each selected target; the original aggregate attempt remains a
failed attempt rather than being relabeled green.

## Browser acceptance

Command (temporary site/account, separate random port, no live demo changes):

```bash
python cms/scripts/tinymce_editor_e2e.py \
  --binary cms/target/debug/opendash --artifacts /tmp/tinymce-e2e-final
```

The final real Chrome matrix passed three Editor→Builder→Editor cycles with
editable Text and new HTML; protected original IDs, parent hierarchy, props/meta
and Pattern reference remain. The harness explicitly checks
relative block order, uniqueness and the exact Studio text. The matrix covers:

- Actual TinyMCE DOM no-op identity, valid Text update, new Text wrapping, Unicode
  HTML chunks bounded by characters/bytes, deleted-shell refusal and readable image retention.
- Actual Studio HTML field, popup Cancel with confirmation, popup Apply and explicit Save.
- Editor no-op save returns exactly the original canonical body; deletion of a
  protected shell is refused without changing the server body.
- Mixed image pins, mobile width without horizontal overflow, same-origin resource
  loading with external requests blocked, and no browser runtime errors.

Final fault checks additionally passed 412 draft retention and 401 same-account
reauthentication recovery through the actual shared TinyMCE input.

## Packaging

The packaging qualification enables the existing rust-embed `debug-embed` feature
in a native dev build (not a Tier 2/release qualification), copies the executable
outside the worktree, temporarily hides its source Admin dist, and compares every
served Admin asset byte-for-byte with the built manifest. The dist is restored in
`finally`. This tests real embedded assets without relying on debug filesystem
fallback or a CDN; all 6 responses matched exactly. The detached binary SHA-256 was
`e0881d9dd8470ea0e5dd649bbaa4c17a271cca824482137cf65e7511f79f4cb6`.

```bash
cargo build --manifest-path cms/Cargo.toml --locked -p opendash-server \
  --bin opendash --features rust-embed/debug-embed
python cms/scripts/tinymce_editor_e2e.py --packaged-smoke \
  --binary cms/target/debug/opendash --artifacts /tmp/tinymce-packaged-smoke
```

## Limits and NOT RUN

- Tier 2/full release suite and Windows/Linux native/browser qualification: NOT RUN.
- Complex field-binding/responsive-object values remain protected and are edited
  through Studio. An indivisible HTML element over Text limits is retained with an
  error rather than truncated or split through markup.
- Existing Builder normalization may omit active-schema default props; invariants
  compare effective defaults and preserve all non-default/unknown configuration.
- Owner authorized merge of [PR #672](https://github.com/thientran2359/opendash-cms/pull/672); deployment remains outside this acceptance. CodeGraph documentation indexing is
  unavailable locally (engine missing); no successful index refresh is claimed.
