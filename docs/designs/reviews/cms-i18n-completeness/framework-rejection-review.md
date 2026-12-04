# Goldfish — framework rejection provenance closure

Read-only targeted source review of new l10n/host_extractors.rs and representative auth, content, backup/restore, template-path handlers, plus direct-call compatibility. No builds/tests or source edits performed. Compiler and native regression results remain pending.

## Assessment

The producer-based approach is sound: HostJson/HostQuery/HostPath delegate to the pinned Axum extractors and add server-only metadata only to an actual typed extraction rejection. No guest string, HTTP header, supplied code or arbitrary Response can construct this policy. Successful extraction values are untouched. JsonSyntaxError/JsonDataError get the existing request.invalid_json identity; other rejection statuses/body/headers come directly from Axum. Under existing eligible-path middleware this fixes the native /auth/login malformed-JSON missing provenance without broad phrase-based trust.

Representative handler diffs preserve parameter ordering, body-consuming extraction position, authorization/CSRF checks, AdmittedMutation position, storage operations, CAS checks and response DTOs. Extractor delegation retains the existing DefaultBodyLimit body extension. As before, extraction may reject before a guard inside the handler executes; this change does not move a guard later or introduce a new write. Host parser messages may quote input, but captured values remain opaque within the registered template mapping.

## Concrete compatibility issue to fix before test completion

**P2 — direct unit-test calls still pass the old Path wrapper.** `routes/themes/tests/tests.rs:69` and `:113` call `theme_asset` using `Path((revision_digest, path))`. `theme_asset` in `routes/themes/packages_and_overrides/override_if_match.rs:341` now requires `HostPath<(String,String)>`. These distinct tuple structs do not implicitly convert, so cfg(test) compilation will fail until the direct callers use HostPath (or an equivalent compatibility adapter). A normal production-only cargo check can miss this. The broad mechanical diff otherwise changes handler inputs rather than public HTTP schema; no production direct caller of the sampled handlers was found.

## Scope/factual qualification

The statement that protocol-specific handlers are unchanged is too broad in the inspected diff: `routes/seo_authoring.rs` api_context/api_analyze/api_diagnostics/api_explain and `routes/seo_proposals.rs` API handlers also acquired Host extractors even though they serve /api/v1 paths. Existing is_localized_admin_path excludes /api/v1, so this internal metadata does not currently alter those protocol rejection bodies/status/headers. Prefer retaining original Axum extractors in these API handlers to match the stated scope, or document the intentionally inert adaptation. No new blanket protocol localization is justified.

The adjusted theme_l10n bundled-version expectation1.2.0→1.2.1 matches the approved bundled update; it does not remove or normalize genuine legacy1.2.0 fixture assertions.

## Verification still needed

Run the queued compiler check including affected cfg(test) callers after fixing the wrapper mismatch, the new extractor tests, and the native malformed-login regression. HostPath currently has no dedicated parity test in the new module; a focused invalid numeric path/missing-path parity assertion would usefully cover the third new adapter without a broad new suite. No evidence in this review supports claiming tests already pass.

No additional concrete origin, wire, authorization or data-preservation blocker was identified in this narrow closure.

## Targeted follow-up — direct-call P2 closed

Confirmed `theme_asset` again accepts ordinary Axum Path<(String,String)>; both existing direct test call sites are compatible by source inspection. The P2 identified above is closed. No tests/compiler were run by reviewer; queued cargo check --tests remains executable verification.

The sampled seo_authoring api_context/api_analyze/api_diagnostics/api_explain and seo_proposals api_patch signatures now use their original Axum extractors. Public-content and extension GET signatures inspected are likewise restored. Two nonblocking scope/factual leftovers remain in the inspected source: seo_proposals::create still uses HostPath/HostJson and is mapped only by api_router to /api/v1/seo/entries/{type_key}/{id}/proposals; extensions/mod.rs::extension_public_post_root and extension_public_post still use HostPath. Existing middleware path exclusion means no current protocol/public wire change, but a claim that all protocol/public signatures have been restored should either restore these last cases or explicitly record their inert inclusion.

No unresolved concrete compatibility/security/data-integrity blocker remains from this scoped source check.

## Final targeted producer-family closure — HostBytes and scope exceptions

Source inspection confirms the two remaining scope notes are closed: seo_proposals::create again accepts ordinary Axum Path/Json, and extension_public_post_root/post use ordinary Path/Bytes. public_submit likewise retains its ordinary Path/Bytes signature. No Host extractor appears in the inspected api_v1, mcp_http or public_content directories. This supersedes the earlier nonblocking scope leftovers.

HostBytes delegates directly to Axum Bytes::from_request and marks only its actual buffering rejection CoreText. Successful bytes are returned untouched; they are not parsed as UTF-8, JSON, catalog messages or provenance. The new focused test verifies non-UTF8 bytes [0,255,65] and compares a genuine failing HttpBody's status/body to the pinned Axum extractor. The test was read, not run by reviewer.

Representative plugin install/run/action, media upload and SMTP test handler changes replace the byte input wrapper in place. Their existing guards, body-size checks, parsing, mutation admission and guest-output handling remain in the same positions. No sampled direct Rust caller of those changed handlers was found. The ownership amendment explicitly includes the byte-body producer paths and public/protocol exclusions. No additional concrete origin, wire, ACL, data-integrity or direct-call compatibility blocker was identified. Compiler --tests and focused/native regression execution remain coordinator verification; this source closure does not claim those pass.

Performance fixture correction/status is a separate qualification item. The earlier Core-only optimized run must not be represented as final full Core+Starter evidence; no new benchmark result was reviewed here.

## Final code receipt

**Reviewed code SHA: `1443fa3c7b8c02cea36f4a4c8d8494134763be28`.** Inspected the commit scope against the preceding targeted source closure: production changes are the HostBytes and qualified-extractor family already reviewed, with the authorized ownership/spec amendment. The later direct-call compatibility adjustment in `routes/media/regenerate.rs` changes only the existing test argument from `Bytes::from_static(b"{}")` to `HostBytes(Bytes::from_static(b"{}"))`; payload and maintenance-rejection assertions are preserved. No new production behavior outside that reviewed family is introduced by this adjustment.

This receipt pins the existing targeted source closure to the exact committed code. No build/test was run here; coordinator-reported cargo check --tests, partial Rust sweep, Chrome and TinyMCE results are not independently certified by this receipt. Remaining integration completion and Owner merge acceptance remain separate. No additional concrete scoped blocker identified.

## Test-only receipt — restore polling tolerance

Inspected commit `52ecabfb78abd292bf36afee71b16c50add15d19`. Scope is only `tests/ops/restore_admin_safe_mode.rs` and the owning contract note. The helper replaces a150-iteration polling budget with a120-second monotonic polling deadline, retains100ms spacing/status/JSON assertions, and includes interrupted among terminal states. Both callers still explicitly require state=succeeded, so failed/cancelled/interrupted cannot silently pass and now fail at the caller immediately. Timeout diagnostics retain last observed state/error code. Product source, worker deadlines, backup limits and assertions about restoration/activation were not weakened or changed.

No new scoped blocker identified. No builds/tests were run here; coordinator's reported isolated pass, partial sweep and continuing integration runs are not independently certified by this test-only source receipt. This does not approve merge.

## Test-only receipt — plugin fixture startup/cleanup

Inspected commit `78544e3760e1e36c1434f38fa4803b7710c5b5e2`. All six plugin fixture diffs are confined to spawn_server readiness:10/15-second budget becomes120 seconds, child exit is detected via try_wait, and the existing ServerHandle is mutable for that check. Pipelines/projections and taxonomy now construct their existing Drop guard before readiness polling; its kill+wait cleanup therefore also runs on timeout/panic. Other fixtures already owned that guard during polling. The owning contract enumerates these exact six paths.

No test body, success/security/isolation/data assertion, product source, runtime plugin deadline or resource limit changes appear in this commit. Startup failure is not converted into test success: readiness must still return a healthy response, and early child exit fails immediately. No assertion weakening or new scope was identified. This is a source-only receipt; reviewer did not run builds/tests or independently certify the coordinator-reported corrected plugin pass. Remaining integration completion and merge approval remain separate.

## Targeted test receipt — bundled Starter version expectations

Inspected the working diff on test-only HEAD `78544e376` (production source receipt remains1443fa3c7). `tests/theme/starter_theme.rs` changes only two fresh-install/export manifest version equality expectations from1.2.0 to the approved bundled1.2.1. `tests/theme/starter_typed_urls.rs` changes only the fresh-install version equality at line195 to1.2.1. These remain strict equality assertions; no assertion is removed, broadened or skipped. The actual_old_new_old_binary_roundtrip_preserves_data_and_cas assertion at line451 explicitly remains1.2.0 for the genuine old binary.

No assertion weakening, legacy-fixture normalization or product-source change identified in this narrow diff. No builds/tests were run here, and this receipt does not certify the remaining theme/integration reruns or approve merge.

## Targeted test receipt — catalog restore/reload matrix

Inspected the working restore_admin_safe_mode diff and current l10n_packs_list producer. The new fixture writes a compiled one-entry Core Vietnamese site MO into languages/core/opendash-vi.mo before the real encrypted backup, then checks the restored bytes exactly after restore/start/login. The native authenticated packs-list response is a {domains:[...]} object of domain summaries with packs; source_label(SiteOverride) is site_override, has_override checks the canonical on-disk path, and entries is the loaded snapshot catalog length. Therefore the assertions scope=core/domain=opendash/locale=vi/source=site_override/has_override=true/entries=1 match the actual response shape after the corrected packs["domains"].as_array() access and jointly establish byte preservation plus loading into the restored process's catalog registry, rather than file presence alone.

The addition does not remove or weaken existing safe-mode/security/restore/data assertions or change production code. It does not by itself assert rendered Save text or locale-switch behavior; its focused claim is the required restored-catalog reload boundary. No new scoped blocker identified. The targeted execution is pending at review time; no test/build was run here and no pass or merge approval is inferred.

### Response-envelope correction

The initial review incorrectly described the top-level packs response as an array; the route returns `{domains: items}`. Coordinator caught this before execution, and the inspected latest fixture now accesses `packs["domains"].as_array()` before selecting Core. The shape mismatch is corrected. This supersedes the initial top-level-array description; all other registry-source/count and byte-preservation reasoning remains applicable. No test execution result is certified here.
