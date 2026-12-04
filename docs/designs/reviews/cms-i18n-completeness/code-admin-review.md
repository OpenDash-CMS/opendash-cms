# Goldfish Admin correctness — targeted round 2

Read-only source review on 2026-12-04 of the coordinator's active worktree changes. No builds, tests, browser operations, repository edits, or merge performed. Browser acceptance matrix remains in progress; this is not final test approval.

## Original findings — source changes address all three

- TinyMCE carried language draft now stores expected value and checks exact latest value plus projected mode before restoring. Together with keyed entry/user ownership, this closes the reported external-value replacement race in the reviewed code.
- Metadata-bearing PUT/PATCH response objects now enter refresh tracking; refresh-only requestJson calls disable tracking and use GET, avoiding mutation replay and disposable refresh snapshots.
- MixedBody validation includes sourceDirty; language cleanup skips emit when validation fails; onReady skips pending-source recovery/commit while sourceDirty. These changes preserve explicit Apply semantics through language recreation.

Actual sidecar-owning item roots are tracked with JSON paths. Exact raw matching sibling fallback addresses array reorder without copying pointers onto changed records. Protected captions update only textContent and preserve projection tokens. The additional test cases cover PUT refresh and nested-field lifetime across a successful ordinary refresh, but do not cover disappearance followed by recovery/GC below. Tests were inspected, not run.

## P2 — Clearing display labels also removes the lifetime anchor needed for A/B/A recovery

Location: `cms/admin/src/i18n/metadata.ts:90-92`.

The new provenanceRoot Symbol deliberately keeps the sidecar-owning DTO alive while an adapter/component retains only nested raw field objects. However, every refresh deletes that Symbol together with displayLeaves. It is recreated only if the fresh response has a matching sidecar binding. A provider disappearance, sidecar-free generation fallback, or changed DTO therefore removes the anchor while nested raw fields can still be mounted. After GC, metadataRefresh's WeakRef to the root dies, so a later restored provider/identical raw DTO cannot apply its sidecar to the surviving fields.

Concrete extension of the new lifetime fixture: register and track root; retain only field; refresh with an identical raw DTO lacking display_i18n; drop root and allow GC; refresh again with the original raw DTO plus translated sidecar. The live field should regain the translation, but the owning root is no longer reachable and its tracked WeakRef is removed/skipped. This breaks the explicit A/B/A/current-catalog behavior precisely in the unwrapped-object lifecycle the Symbol was introduced to support.

Keep lifetime/provenance retention independent of current translated-leaf bindings. Removing stale display text does not require removing the nonenumerable Symbol anchor. The root/child cycle remains collectible once no child or root is live. Add a targeted disappearance -> GC -> recovery assertion when tests are authorized.

## Targeted resolution — remaining P2 closed in source

Scoped follow-up inspection confirms refreshMetadataDisplay no longer deletes provenanceRoot while clearing displayLeaves/sidecars. The nested raw field therefore continues to retain the tracked owner across absent/mismatching overlays, while stale labels are still cleared. This resolves the remaining P2 lifecycle finding.

The unwrapped-item regression now includes overlay withdrawal, an event-loop boundary plus optional forced GC, a live-root assertion, and A/B/A translated-label restoration. The coordinator runs it with --expose-gc; this reviewer inspected the sequence but did not execute tests. All findings from rounds 1 and 2 are now closed by source inspection. No full review round or final runtime verification approval is implied.
