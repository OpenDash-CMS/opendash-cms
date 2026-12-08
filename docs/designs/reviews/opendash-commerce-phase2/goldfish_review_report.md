# Goldfish Review Report — `opendash-commerce-phase2` (Rounds 1–2)

- **Spec:** [`../../opendash-commerce-phase2.md`](../../opendash-commerce-phase2.md)
- **Date:** 2026-12-05
- **Reviewers:** `egm-design` (Phase 2 Architecture Critic), `egm-codebase-details` (Phase 2 Codebase Auditor), `egm-implementation-readiness` (Phase 2 Tech Lead Auditor), `egm-structural` (Phase 2 Structural Validator)
- **Outcome:** Round 1 & targeted Round 2 complete; **all Blocker, Major, and Minor findings resolved (`0` remaining Blockers/Majors)** ahead of Step 4 Owner approval.

---

## Summary Counts (Round 1 → Round 2)

| Reviewer | Round 1 (B / M / m) | Round 2 After Polish | Status |
| --- | --- | --- | --- |
| `egm-design` | 5 / 7 / 3 | 0 Blocker / 1 Major + 4 Minor → **All Resolved** | Resolved in spec |
| `egm-codebase-details` | 5 / 5 / 3 | 0 Blocker / 3 Major + 1 Minor → **All Resolved** | Resolved in spec |
| `egm-implementation-readiness` | 5 / 5 / 1 | 0 Blocker / 1 Major + 2 Minor → **All Resolved** | Resolved in spec |
| `egm-structural` | 0 / 2 / 3 | **`Approve` (0 remaining)** | Approved |

---

## Round 2 Final Polish Resolutions

9. **REST API v1 & Admin Product `DefaultBodyLimit` Overrides (`egm-design` R2 Major #1):**
   - Explicitly attached `.layer(DefaultBodyLimit::max(crate::routes::entries::MAX_CONTENT_ENTRY_JSON_BYTES))` (`12 MiB`) to `/api/v1/commerce/products*` in `routes/api_v1/commerce.rs` and `.layer(DefaultBodyLimit::max(1024 * 1024))` (`1 MiB`) to `PUT /api/admin/commerce/products/{entry_id}` and `POST /api/admin/commerce/products/bulk` in `routes/commerce/mod.rs` to override `app.rs` outer `MAX_ZIP_BYTES` (`64 KiB`).
10. **`core/related-products` Valid `allowed_contexts` & `render_entry_builder_preview.rs` Threading (`egm-implementation-readiness` R2 Major #1, `egm-codebase-details` R2 Major #3 & Minor #1):**
    - Replaced invalid `"entry"` token in `allowed_contexts` with `["single:product", "single_custom", "singular", "entry_body", "page", "part_entry"]` per `BlockSchema::validate`.
    - Added `storage/builder/context_and_lists/render_entry_builder_preview.rs` (`current.opened.entry_id`) and fixed `overrides/public_render.rs` (`template_data.and_then(|td| td.entry.map(|e| e.id))`) + `redirect_canonical_taxonomy` (`matches!(kind.as_str(), "tag" | "product_tag")`).
11. **Customer `commerce_addresses` Isolation Across Register / `merge_meta == false` (`egm-codebase-details` R2 Major #1, `egm-design` R2 Minor #2):**
    - Blocked `"commerce_addresses"` in both `POST /api/customer/register` and `PATCH /api/customer/me`, preserved existing `current.meta["commerce_addresses"]` on `merge_meta == false` in `customers::update_customer`, and mandated resilient parsing in `account.rs` / `customers_admin.rs`.
12. **Consistent `forbid_bearer_token` Fence on `SiteBlueprintV1.commerce`, HTTP MCP Resource & `ApiV1ProductUpsertInput` (`egm-codebase-details` R2 Major #2, `egm-design` R2 Minor #4, `egm-implementation-readiness` R2 Minor #1):**
    - Restricted `commerce.{enabled, settings, shipping_zones, discounts}` strictly to Cookie Admin Session (`routes/operations/blueprint.rs`) and CLI `opendash blueprint apply`; all Bearer tokens carrying those admin fields fail with `BlueprintApplyError::Forbidden` (`403` HTTP / `err_text` MCP). Enforced `ApiScope::ContentPublish` on both REST v1 products and MCP HTTP `commerce_upsert_product`, scoped `opendash://commerce/overview` exclusively to HTTP MCP (`routes/mcp_http/dispatch.rs`), and pinned `ETag`/`If-Match: "vN"` on `content_entries.version` for `ApiV1ProductUpsertInput`.
13. **Dual Content-Type & Proof Precedence on `POST /api/public/commerce/downloads/{grant_id}` + Atomic Blob Quota (`egm-design` R2 Minor #3 & #5, `egm-implementation-readiness` R2 Minor #2):**
    - Specified `HostBytes` extraction after `let _lease = admit_public_commerce_mutation(...).await?;`, JSON vs form-urlencoded parsing, explicit body proofs (`token`, `order_number + lookup_token`) before `od_customer_session` + `require_customer_session_with_csrf`, transactional `SUM(byte_size) + payload.len() <= 256 MiB` quota check inside `BEGIN IMMEDIATE`, and uniform `current_customer.is_none()` caching rules for `/shop`, `/product-category/*`, and `/product-tag/*`.

---

## Consolidated Findings & Resolutions

1. **Outer `64 KiB` `DefaultBodyLimit` & Axum Multipart Feature Trap (`egm-design #1`, `egm-implementation-readiness #1` — Blocker):**
   - *Finding:* `cms/crates/opendash-server/src/app.rs` wraps `mount_commerce_routes` with `DefaultBodyLimit::max(MAX_ZIP_BYTES)` (`64 * 1024`), and `cms/Cargo.toml` pins `axum = "=0.8.9"` without `multipart`.
   - *Resolution:* Digital binary upload (`POST /api/admin/commerce/products/{entry_id}/digital-files/upload`) uses raw `HostBytes` + `X-File-Name` + `Content-Type` + query metadata (matching `media_upload`) with per-route `.layer(DefaultBodyLimit::max(8 * 1024 * 1024 + 64 * 1024))`. CSV import (`POST /api/admin/commerce/import/products.csv`) uses JSON `CommerceCsvImportRequest` (`<= 4 MiB` `csv_text`) with `.layer(DefaultBodyLimit::max(5 * 1024 * 1024))`.

2. **SQLite `inline_blob` Size vs `1 GiB` Backup & `120s` Maintenance Window (`egm-design #9` — Blocker):**
   - *Finding:* `16 MiB` per-file blobs without a site quota threaten `MAX_BACKUP_DB_BYTES` (`1 GiB`), `120s` snapshot lockouts, and concurrent download memory.
   - *Resolution:* Lowered `inline_blob` cap to `8 MiB` per file with a hard site-wide cumulative cap of `256 MiB` (`SUM(byte_size)`) + semaphore-bounded concurrent blob reads; larger assets use gated HTTPS `external_url`.

3. **Mutating `GET /api/public/commerce/downloads/{grant_id}` CSRF / Scanner Quota Exhaustion & Leak (`egm-design #2, #6, #15`, `egm-implementation-readiness #10` — Blocker/Major):**
   - *Finding:* State-mutating `GET` with `SameSite=Lax` cookies allows cross-site quota exhaustion and email security scanner prefetch burn, skips existence check before incrementing `download_count`, and omits RFC 5987 filename safety / `od_receipt` logout cleanup.
   - *Resolution:* Eliminated mutating `GET`; email links go to static read-only `GET /downloads/claim` (`no-store`, `no-referrer`, `noindex`). Actual downloads execute on `POST /api/public/commerce/downloads/{grant_id}` (`PUBLIC_COMMERCE_MUTATIONS`, `admit_public_commerce_mutation`, `x-customer-csrf` required for session downloads, rejects `Range` header), check `digital_file_id` existence before incrementing (`410 download_file_unavailable`), emit RFC 5987 `Content-Disposition` + `CSP: default-src 'none'; sandbox` + `nosniff`, validate `external_url` against private/loopback IPs and userinfo, clear `od_receipt` in `customer_logout`, and clear `email_token_hash` on restore in `sanitize_restored_commerce_in_conn`.

4. **Customer Auth Route Paths (`/api/customer/*`), `app_origin.rs` Origin Bypass, `customers.rs` `BEGIN IMMEDIATE`, JS Injection & Cache Headers (`egm-design #3, #11, #14`, `egm-codebase-details Major #3`, `egm-implementation-readiness #2` — Blocker/Major):**
   - *Finding:* `/api/public/customers/*` does not exist (`app.rs` mounts `/api/customer/{register,login,me,logout}`); `app_origin.rs` skips outer Origin checks on `/api/public/commerce/*`; `document_compose.rs` omits an `/account` JS marker; `customers.rs` used deferred `db.begin()` and `PATCH /api/customer/me` allowed overwriting `meta_json["commerce_addresses"]`.
   - *Resolution:* Corrected all customer auth routes to `/api/customer/*`; `PUT /api/public/commerce/account/addresses` enforces both `admit_public_commerce_mutation` and `require_customer_session_with_csrf` (with `GET /api/customer/me` runtime CSRF bootstrap and `data-od-account-page` in `document_compose.rs`); `customers.rs` switched to `BEGIN IMMEDIATE` and `PATCH /api/customer/me` rejects `commerce_addresses`; `/account*` & `/downloads/claim` explicitly set all 4 private/noindex/no-referrer headers after `rendered_layout_with_effective_csp`, and `/shop` checks `current_customer.is_none()`.

5. **Cumulative Partial Refunds, Per-Item Restock & 0-Total Digital Checkout (`egm-design #8, #10`, `egm-codebase-details Blocker #3, #4`, `egm-implementation-readiness #3` — Blocker):**
   - *Finding:* `0078` lacked `order_item_id` in `commerce_inventory_ledger` and `requires_shipping_snapshot` on items, `orders.rs` blocked partial restocks with a whole-order `LIMIT 1` check, `checkout.rs` (`0`-total) bypassed digital grant issuance/auto-delivery, and `Returned` failed to revoke grants.
   - *Resolution:* Added `requires_shipping_snapshot` and `restocked_qty` via `ALTER TABLE commerce_order_items` (`0` net `sqlite_schema` objects, keeping `454 / 1,024`); shared `issue_digital_grants_and_deliver_in_tx` across `transition_order_payment` and `0`-total `checkout.rs`; updated both refund & fulfillment restock paths to use per-item `qty - restocked_qty`; revoked grants on `Refunded`, `Cancelled`, and `Returned`.

6. **Shop Taxonomy Template Fallback & Filter Query Parsing + Cache Keys (`egm-design #13`, `egm-codebase-details Blocker #1, #2`, `egm-implementation-readiness #4` — Blocker):**
   - *Finding:* Active themes with `archive.html`/`index.html` silently dropped `fallback_html`, and `public_context::parse_query` / `cache::canonicalize_public_query` / `pages_and_render::redirect_canonical_taxonomy` stripped `sort`, `min_price`, `max_price`, `in_stock`.
   - *Resolution:* Added `public_context.rs`, `cache.rs`, `pages_and_render.rs`, `routes/seo.rs`, and `types.rs` to S03; bypass generic `archive`/`index` unless explicit `taxonomy-product_*` / `commerce/taxonomy-product.html` exists; implemented recursive CTE descendant resolution for hierarchical `product_cat` and `in_stock` filter in `related.rs`/`storefront.rs`.

7. **`core/related-products` `current_entry_id` Threading & Pre-Existing `upsert_product_commerce_in_tx` Caller (`egm-codebase-details Blocker #5, Major #1`, `egm-implementation-readiness #5, #9` — Blocker/Major):**
   - *Finding:* `BuilderRenderContext` lacked `current_entry_id`, `render_default_single_product_section` lacked related products input, and changing `upsert_product_commerce_in_tx` to take `actor_label` affected `commit_composite_entry_save.rs`.
   - *Resolution:* Threaded `current_entry_id: Option<i64>` into `BuilderRenderContext` & `hydrate_commerce_blocks_in_conn` and passed `&related_products` from `render_entry_response_with_cache.rs`; added `commit_composite_entry_save.rs` to S01 File Ownership.

8. **`SiteBlueprintV1.commerce` Privilege Fence, REST v1 `ContentPublish`, Analytics Net Revenue, Print CSP, CSV & LOC Splits (`egm-design #4, #5, #7, #12`, `egm-codebase-details Major #2, #4`, `egm-implementation-readiness #6, #7, #8`, `egm-structural #1–#5` — Major/Minor):**
   - *Resolution:* Locked `SiteBlueprintV1.commerce.{enabled,settings,discounts,shipping_zones}` behind Admin/CLI/`LegacyAdmin` (blocking `DesignWrite`), gated product publishing on `ApiScope::ContentPublish`, placed `"commerce"` first in `record_bearer_audit`, documented CLI `--assets-dir` boundary, fixed negative net revenue SQL via per-order correlated refund subtraction, added `script-src 'none'; object-src 'none'; frame-ancestors 'none'` + `internal_note` exclusion on Print HTML, specified streaming UTF-8 CSV import + 25 columns + paginated export, split new storage/mail/admin files (`product_ops.rs`, `order_ops.rs`, `order_print.rs`, `related.rs`, `account.rs`, `smtp/commerce_mail.rs`, `commercePhase2.ts`) to stay `<= 600` LOC, fixed `router.ts` RBAC for `customers` + `SingleEditWorkspace.tsx` `entryId`, and aligned all `SITEMAP.md` / `Target Files` / `S01`–`S06` paths (`cms/scripts/commerce_core_e2e.py`).
