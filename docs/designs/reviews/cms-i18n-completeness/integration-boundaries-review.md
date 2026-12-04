# Goldfish — targeted main-integration boundaries

Read-only review of the uncommitted merge candidate: prior feature HEAD `2c7ca1cda6c4446681bdd4b96f57639e57600aa3`, upstream `origin/main=1761884e46fd01142e6052f06e0ba160b195913b`. Compared scoped conflict files to current upstream and prior feature; CodeGraph unavailable, used scoped source/diff reads. No source edits, builds or tests performed by reviewer. Candidate compiler/native checks remain coordinator verification.

**Result: no unresolved concrete merge-preservation, provenance or data-integrity blocker identified in the inspected integration scope.** This source receipt applies to the current merge working tree, not an as-yet-uncreated final commit or merge approval.

## Upstream behavior retained

- The separated backup package_collection module and root-relative ignored-file handling are retained; snapshot collection still calls the extracted helper and preserves its symlink checks/recursive collection behavior. Scoped differences from upstream are human diagnostic text.
- Public theme package_assets matches upstream source in the final inspected tree, including ordinary Axum Path/Query extractors and request-header handling. It is not enrolled into Admin host extractor translation.
- Theme directory/dev collection still enforces current file caps and64MiB decoded totals, uses upstream autodiscovery and parser-stack wrappers. JS syntax parsing continues on run_on_parser_stack with runtime limits. The8MiB dev parser thread stack is retained.
- Trusted-theme C-SEC branches/options and sensitive-variable checks survive in block_url_scopes/theme_validator; inspected differences from upstream are human messages, not permissive-condition changes.
- Folder loading continues to delegate to the upstream theme file loader with slug/symlink validation. Theme package/types preserve structured diagnostics and the new upstream source validation behavior.

## Closed merge artifact

The first inspected theme/types.rs had duplicated .po compile_po_to_mo and .pot PotDocument::parse calls: upstream structured-diagnostic calls plus leftover older V2ZipError calls. Reported immediately. Latest source confirms each branch now invokes its parser once and retains the upstream structured bad_request_err mapping (`invalid_po`/`invalid_pot`). The redundant work/type-error artifact is closed by source inspection; compiler success is not inferred.

## New Admin file editor adaptation

file_editor.rs aliases HostPath as RoutePath and HostBytes as Bytes only for Admin endpoints, destructuring the input bytes without changing their content. Existing session/admin/CSRF, writable/safe-mode, precondition, path/symlink and atomic write checks remain in their upstream positions; authored file content is not catalog-translated.

file_editor_fs::validation_error_response removes the inaccurate Prelocalized bypass and explicitly marks only /error plus each /diagnostics/N/message and optional /diagnostics/N/hint as CoreJson. HostErrorCode preserves theme_validation_error. Diagnostic file, code, locations and snippet are outside the pointer list; parser/user snippets remain raw. These diagnostics originate in host validators, not guest-returned verdicts. The new unit test asserts the exact pointer allowlist and raw authored filename/code/snippet preservation; it was inspected, not executed here.

New display_warnings arrays are separate localized copies of host-produced validator warnings. Raw warnings are preserved in response receipts. Their templates interpolate authored paths as opaque data; neither file content nor package metadata is rewritten.

No additional runtime write, auth bypass, public/protocol expansion, hidden schema exposure or data normalization was identified. Focused post-merge compiler/validator/native editor checks must still be reported from actual outputs, and Owner merge acceptance remains separate.

## Final committed integration receipt

**Reviewed integration production SHA: `31eba5ed73bbdce0c02c664edb4f7fb253630de0`.** Confirmed the commit identity and no working-tree difference in the13 inspected conflict/editor boundary files relative to this commit: dev service/types, JS bootstrap, public package assets, folder loader, block URL scopes/theme validator, theme package/types, backup snapshot/package collection and editor/editor-fs adapters. The earlier uncommitted integration closure is now pinned to this exact committed source; no additional broad review was performed.

The later exact Parts catalog/POT/VI entry and negative guard/script coverage do not alter those reviewed boundaries. Coordinator-reported post-main cargo check --tests, strict/Admin checks and still-running integrated --changed verification are not independently certified by this source receipt. No additional scoped blocker or merge approval is implied.
