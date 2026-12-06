# Goldfish Review Report — OpenDash Commerce Core Phase 3 (`opendash-commerce-phase3.md`)

- **Design Document:** [`opendash-commerce-phase3.md`](../../opendash-commerce-phase3.md)
- **Branch:** `feat/opendash-commerce-core` ([PR #698](https://github.com/thientran2359/opendash-cms/pull/698))
- **Review Panel:**
  - `egm-design` (Phase 3 Architecture Critic)
  - `egm-codebase-details` (Phase 3 Codebase Auditor)
  - `egm-implementation-readiness` (Phase 3 Tech Lead Auditor)
  - `egm-structural` (Phase 3 Structural Validator)

---

## Round 1 (2026-12-06)

| Reviewer | Blockers | Majors | Minors | Observations |
| --- | --- | --- | --- | --- |
| `egm-design` | 5 | 6 | 4 | 2 |
| `egm-codebase-details` | 4 | 6 | 4 | 4 |
| `egm-implementation-readiness` | 3 | 4 | 4 | 2 |
| `egm-structural` | 0 | 2 | 4 | 3 |

### Key Findings & Dispositions (All Resolved in Spec Revision)

1. **`commerce_orders` & `commerce_payments` Column Alignment (`S01` Blocker — Design #1, Codebase #1, Impl #1):**
   - *Disposition:* **Fixed.** Removed non-existent `commerce_orders.{gateway_id, paid_at}` and `commerce_payments.{kind, provider, provider_ref}` columns; aligned `orders_gateway.rs` strictly with existing `0078` (`0081`) columns (`commerce_payments(order_id, gateway_id, external_tx_id, amount_minor, status, raw_meta_json)`), deriving `gateway_id` & `paid_at` on `PluginOrderView` from `commerce_payments` (`payment_status` instead of `status`).
2. **Cross-Order Replay, Cancelled Order Guard & Indexed Idempotency (`S01` Blocker — Design #2):**
   - *Disposition:* **Fixed.** Guarded `markOrderPaid` first against `commerce_payments` `UNIQUE (gateway_id, external_tx_id)` index (`gateway_conflict:` on cross-order replay or mismatched replay amount, `idempotent: true` on matching `status = 'succeeded'`), then rejected `fulfillment_status IN ('cancelled', 'returned')` (`order_cancelled:`), then verified `validate_payment_transition` & `expected_amount_minor == total_minor`.
3. **Host Runtime Plumbing, `policy.rs` LOC Cap & Hook Recursion (`S01` Blocker — Design #3, Codebase #2/#3, Impl #2, Major #1/#7):**
   - *Disposition:* **Fixed.** Replaced imaginary `ExtensionRuntimeDeps`/`CustomHookDispatcher`/`AppState.smtp_service` references with exact `MAIN` `PluginRuntime` + `HostReadExtras` (`runtime/store_limits/types.rs` adding `recovery` & `public_origin`, routed via `host_read_ext.rs`, wired via `PluginManager::{with_recovery_state, with_public_origin}` in `lifecycle.rs`/`worker_pool.rs`/`cli_main.rs`/`app_setup.rs`); added matching variants to both `HostReadRequest` and `HostOperationRequest`; replaced `customer_ops` dispatch tail in `policy.rs` with `commerce_ops::try_dispatch_customer_or_commerce_host_op` so `policy.rs` stays `~591 <= 600` LOC; enforced `ExtensionOwnerKind::Plugin`, Safe Mode `503`, `MutationLease` reuse/acquisition rules, `types_ext::extra_action_cap_allowed`, and `HookDispatcher::spawn_commerce_custom_hook_with_depth` (`dispatch_depth <= 4`).
4. **`vietqr-webhook-plugin` SDK & `AdminPageDecl` Contract (`S02` Blocker — Design #5, Impl #3, Codebase Major #10):**
   - *Disposition:* **Fixed.** Corrected `od.secrets.get` to `od.secret.get("webhook_secret")?.value` and `PluginEnvelopeV2` (`env.payload.{raw_body, signature_headers, body}`); corrected `admin_pages` to `local_key`, `render_mode: "iframe"`, `route_id: "reconcile_status_page"` backed by a declared scoped GET route; removed conflicting `amount_tolerance_minor`; switched `webhook_receipts` to idempotent check strictly on `status = 'paid'` + matching `(order_number, amount_minor)` with `ON CONFLICT DO UPDATE` retry support on failures; added boundary-safe regex escaping; documented `signature_headers` & `30 req/60s` limits in `README.md`.
5. **Product Reviews Security, `verified_purchase` Anti-Spoofing & `16 KiB` JSON-LD Cap (`S03` Blocker — Design #4, Major #1/#2/#5, Codebase #5/#9, Impl Major #2):**
   - *Disposition:* **Fixed.** Prohibited assigning `verified_purchase = 1` or `auto_approve_verified` from unauthenticated guest `author_email` — required `od_customer_session` (`+ x-customer-csrf`, or `email_verified`) or constant-time `od_receipt`/`order_number + lookup_token` proof; required `published` & non-trashed `product` + `reviews.enabled`; isolated `24h` per-user rate limit in SQLite (`storage/commerce/reviews.rs`); added `GET /api/public/commerce/products/{entry_id}/reviews` and `customers::delete_customer` PII clearing; split Admin API into `commerceReviews.ts`; masked `author_email` in Public/REST v1/MCP (`ApiScope::ContentRead`/`ContentPublish`, wiring both `mcp/tools.rs` & `routes/mcp_http/`); capped JSON-LD `reviewBody <= 300` chars & total size `<= 12 KiB` (`< 16 KiB`) preserving `Product`/`Offer`/`AggregateRating`.
6. **Complete 7-Crate Move Inventory, Filter Timeout, Theme/Skill Quality Scripts & Structural Template (`S00`, `S01`, `S04` — Codebase #4/#6/#8, Design Major #3/#4, Impl Major #3/#4, Structural Major #1/#2, Minors #1–#4):**
   - *Disposition:* **Fixed.** Added missing `S00` files (`app_setup.rs`, `builtin_themes.rs`, `routes/builder.rs`, `package_limits.rs`, `auto_discover.rs`, `smtp/service.rs`, `routes/api_v1/openapi.rs`, `routes/mcp_http/*`, `run-tests.py` `UNIT_FILTER_SERVER_PREFIXES`); clarified `65` blocks in `S00` -> `66` in `S03`; added `6s` timeout & `Replayed` support on `filter:commerce/checkout_redirect` + stricter URL/JS guards; aligned `storefront-demo/blueprint.json` to existing `BlueprintProductSpec` fields; updated `S04` to patch `check_theme_quality.py` (`BUILTIN_CORE_BLOCKS = 66`, `PATTERN_DISALLOWED_CORE_BLOCKS`, `templates/commerce/*.html`), `check_plugin_quality.py` (`PERMISSION_KEYS = 27`), `check-i18n-inventory.json`, and skill references; added `## Alternatives Considered`, `## Non-Functional Requirements`, fixed future links to backticks, fixed table/slice symmetry & `S01` -> `S03` dependency.

---

## Round 2 Verification (2026-12-06)

| Reviewer | Initial Round 2 Result | Final Disposition After Final Spec Patch |
| --- | --- | --- |
| `egm-structural` | `0` Blocker · `0` Major · `1` Minor nit | **Closed.** Removed stray `orders_gateway.rs` from `Target Files` row `S03`. |
| `egm-implementation-readiness` | `2` Blocker · `0` Major · `4` Minor | **Closed.** Fixed kebab-case `route.id` (`reconcile-status-page`), aligned `min_host_version` gate to workspace version (`manifest.min_host_version.is_some()` without `"0.2.0"` deadlock against `"0.1.1"`), reused `resolve_commerce_public_origin`, documented standalone iframe HTML, required private `author_email` on guest review submission for deterministic `24h` DB limits, and aligned `check_plugin_quality.py` `commerce_read`/`commerce_write` V4 gate. |
| `egm-codebase-details` | `2` Blocker · `2` Major · `2` Minor | **Closed.** Same kebab-case & `min_host_version` fixes, added `runtime_exec.rs`/`runtime_lifecycle.rs`/`checkout.rs`/`order_types.rs`/`routes/extensions/{mod.rs,root_fallback.rs}`/`admin_orders.rs` to `S01`, reused `resolve_commerce_public_origin` (with `settings::get_public` fallback in `commerce_ops`), required `check-standards.py` to scan both `routes/commerce/mod.rs` and `routes/api_v1/commerce.rs`, updated SQLite `24h` query to `strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-24 hours')`, and mapped `commerce_payments.created_at AS paid_at`. |
| `egm-design` | `0` Blocker · `1` Major · `2` Minor · `1` Observation | **Closed.** Propagated `active_mutation_lease: Option<MutationLease>` (`MutationLease: Clone`) across `RuntimeExecExtras`/`WorkerExecParams`/`HostReadExtras` (decoupling `SmtpService` delivery from `dispatch_depth`), aligned `resolve_commerce_public_origin` / `runtime_exec.rs` ownership, and added case-insensitive `/i` flag on the VietQR regex boundary check. |

**Final Round 2 Conclusion:** `0` Blocker / `0` Major remaining across all 4 reviewers (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural`). Ready for Step 3 Owner presentation & Step 4 approval.

