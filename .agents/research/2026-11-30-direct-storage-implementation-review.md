# Direct storage implementation review

Scope: `cfde2e819..7a1e67087` plus the reviewed working changes on `feat/direct-site-storage`; approved design: [direct-package-and-calendar-media-storage](../../docs/designs/direct-package-and-calendar-media-storage.md).

A fresh-context, read-only whole-branch reviewer reported 11 Important findings, no Critical findings:

1. Pre-0069 validation used a newly introduced view. Fixed to inspect the actual legacy table; migration regression reproduced `no such table: runtime_theme_revisions`.
2. V2 restored copies retained source migration-run pointers. Restore conversion now detaches the source run even for already-calendar storage; native startup regression added.
3. Tombstone generation could authorize replacing an unregistered preserved folder. Install operations now always reject existing destinations; preservation regression observed RED before fix.
4. Folder-theme runtime-digest aliases were omitted. Planning records the exact folder runtime digest alongside the registered digest.
5. Calendar dispatch bypassed dev-theme assets. Explicit dev routes now retain the existing guarded resolver.
6. Warm theme-function caches survived file corruption. Calendar execution revalidates the entire descriptor and bypasses stale byte snapshots; a warm-cache corruption regression observed RED.
7. Activation raced inactive-theme replacement/deletion. Activation now holds the package read gate through its SQL transaction.
8. Enable/disable generation changes bypassed package publication serialization. They now acquire the same package write gate.
9. Embedded old-path audit was absent. A bounded read-only audit records exact locations/URLs. Unknown physical paths or unsupported digests block migration pending explicit content correction; it never rewrites opaque strings. This conservative deviation is documented for Owner review.
10. Interrupted random streaming-copy temporaries could block resume. Deterministic per-target/hash temporary names are recognized only for journal-owned copy intentions; partial-copy regression added.
11. Cleanup confused prefix inventory with ownership. Only DB-owned legacy paths can be retired; unknown old files block cleanup and remain intact.

Minor deferred: plugin list computes its filesystem root from environment instead of coordinator configuration. Normal CLI/server roots agree; custom embedded routers may report incorrect availability.

Reviewer declined to claim measured power-loss/platform durability, measured concurrency, native/Chrome/encrypted-archive results, or verification of subsequent fixes. Those claims depend on the author's actual final verification evidence, not this review. No second reviewer or fabricated convergence is recorded.

Author's subsequent native integration checks additionally found and fixed:

- Current plugin installation wrapped every storage failure as Internal; it now preserves BadRequest/Conflict through the existing mapper. The taxonomy rejection test supplied the failing HTTP500 evidence.
- Folder plugins kept validated host-local `admin_extensions` in the descriptor, but execution consumers require the core ABI projection. The `plugins` row and runtime read view now expose the parsed core manifest; the descriptor and package file keep the full validated metadata. The folder action test supplied the failing `corrupt_manifest` evidence.
- Document normalization stripped current theme CSS URLs because of their digest query. It now accepts the exact shared current URL contract and CSS suffix, retaining the existing rejection of other query/fragment forms. A native public-page test supplied the missing CSS evidence; a document normalization regression covers allow/deny cases.

These are author fixes and test evidence, not an additional independent review.

Final author contract/recovery audit additionally moved install-only collision checks under the package gate, rechecks selection/plugin CAS in the deletion transaction, exposes current package metadata on mutations, and implements explicit plugin unregister with safe folder re-registration. Cleanup keeps its journal until payload cleanup finishes; pending journals block a later generation from superseding that witness, and reserved `journal.tmp` writes can recover without prefix-based ownership guesses. The added lifecycle witness unit, native wire test and expanded CLI/Chrome run passed on the final code tree. The exhaustive regression receipt remains the linked feature verification record.
