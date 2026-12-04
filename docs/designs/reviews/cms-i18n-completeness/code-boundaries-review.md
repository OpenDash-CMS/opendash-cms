# Goldfish boundary review — targeted round 2

Reviewed source at `96b7e67c8260073710f8b66cf8603a06b138344c` (code checkpoint `2d5cc9eb9` plus main sync); working changes observed only in inventory/ownership documentation. This is a read-only source review: no code edits, builds or tests were performed. Coordinator test results and final Chrome/workspace checks were not independently rerun or treated as completed here.

## Remaining finding: P2 — content/before_save upgrades opaque runtime failures to Core

**Location:** `cms/crates/opendash-server/src/hooks/types/dispatch_core.rs:329`, in `dispatch_content_before_save`'s `Err((_status, resp))` branch.

The manager now correctly returns `PluginRunResponse.core_origin=false` for payload-bearing actual `PluginError` variants and `GuestFailed`. However this hook adapter discards that origin and constructs `ContentBeforeSaveVeto { core_origin: true, message: err_msg, ... }` unconditionally. `veto_response` then marks `/message` CoreJson, so the middleware recognizes the registered plugin-error templates and translates the runtime failure that was explicitly classified opaque.

Concrete path: a before-save extension exits with a nonzero guest status (`PluginError::GuestFailed(n)`) or emits invalid output (`PluginError::InvalidOutput(detail)`). Registration sets false origin. This adapter changes it to true. The registered `Plugin kết thúc với mã lỗi {n}.` or `Dữ liệu đầu ra từ plugin không hợp lệ: {detail}` matcher localizes it in the entry save response. For payload-bearing failures, guest-associated detail is incorrectly admitted to the Core text recognizer. This is an origin-policy violation; I did not establish authorization escalation or content loss.

**Required fix:** carry `core_origin: resp.core_origin` through this branch, matching the already-correct prepare-save adapter. Add a focused runtime-error-veto false-origin regression if existing l10n tests do not exercise this adapter, while retaining a true-origin host timeout/disabled control.

**Release assessment:** do not close provenance review until this final adapter preserves origin. The issue is confined and does not require redesigning the ApiError tuple or wire format.

## Closed: original P2 host-error localization regression

- PluginRunResponse has server-owned `#[serde(skip)] core_origin`; it is not deserialized from a guest response or a wire code.
- Runtime classification checks actual PluginError variants. Only payload-free Disabled/NotFound/OutOfFuel/Timeout/BadPointer/ConcurrencyLimit become Core; payload-bearing variants stay opaque.
- Plugin/theme action adapters localize `/error` only for true origin and retain opaque guest fields.
- Prepare-save propagates origin and correctly treats its own invalid-output diagnostic as host text.
- Guest verdicts set false origin, and veto_response uses an empty pointer list for those verdicts. The remaining finding above concerns the separate runtime-error-to-veto adapter.

## Closed: 11 Core JSON producer gaps from first-phase advice

Inspected precise CoreJson adapters for revision missing refs (`/message`), referenced-pattern delete (`/error`), blueprint validation/conflict/internal wrappers (`/error` and enumerated `/field_errors/N/message`), plugin-run malformed JSON and manager origin adapters, active-theme malformed JSON, invalid template layout (`/error`), retired package revision (`/message`), and Builder mutation veto through veto_response. No recursive guest/data traversal was introduced by these adapters. Blueprint paths and authored values, reference reports, template message_key/message_params, guest data and protocol identifiers remain outside the marked leaves.

## Other reviewed boundaries

- New cms.message./cms.template. references keep status/host fallback HTTP error-code identity; existing named registered identities remain distinguishable.
- Metadata adaptation is a display sidecar. It retains raw values and original response bytes on bounded-body/parse/source/epoch failures; authorized safe reads may retry once, while mutation requests are not replayed.
- Package-source cache is bound to coordinator identity and epoch. Manifest domain scoping and complete reference equality prevent label-only legacy inference. Core taxonomy recognition includes a full typed signature and Core owner.
- Job display adapters keep raw historical OperationJob data flattened unchanged; the recognized code list includes snapshot/archive/actor-revocation failures. Unknown messages stay literal.
- Read CORE_FOUNDATION sections 4–5: no new Core I/O/SQL dependency, route SQL, mutation authorization/lease change or schema/value mutation was identified in the scoped boundary changes. No additional concrete security/data-integrity blocker was established.

This report is source closure evidence for the reviewed boundaries, not final feature verification or merge approval.

## Targeted resolution — final P2 closed by source inspection

Reviewed the targeted working-tree fix on top of `96b7e67c8260073710f8b66cf8603a06b138344c`. `dispatch_core.rs` now delegates the runtime failure branch to `ContentBeforeSaveVeto::from_run_failure(resp)`. The factory in `hooks/types/definitions.rs:124` assigns `core_origin: response.core_origin` directly, retains the existing fallback code, and preserves the 256-character sanitization. No message/code recognition establishes trust.

The added `before_save_execution_failure_carries_origin_through_the_http_veto_adapter` test in `l10n/completeness_tests.rs:227` covers both origins using a colliding known Core message/code; it asserts origin preservation, `/message` pointer inclusion only for true origin, and the host error identity. I inspected this test but did not run it. Focused test execution remains the coordinator's pending verification.

**Boundary closure:** the remaining round-2 P2 is closed. No concrete unresolved security/provenance/data-integrity blocker remains from this scoped review. This closure applies to the inspected targeted diff and does not claim final feature verification, test success or merge approval.
