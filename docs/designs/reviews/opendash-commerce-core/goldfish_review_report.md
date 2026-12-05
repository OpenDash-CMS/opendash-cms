# Goldfish Review Report — `opendash-commerce-core.md`

- **Spec Reviewed:** [`docs/designs/opendash-commerce-core.md`](../../opendash-commerce-core.md)
- **Baseline:** `origin/main@5e72a5238` *(post-Packages 1–4 `#690`/`#691`/`#694`/`#696`, Admin UI Batch 1 `#692`, CodeGraph CLI `#695`; initial Goldfish audit at `origin/main@39706d2f3`)*
- **Reserved Migration:** `0078_commerce_core.sql` (`+38` net `sqlite_schema` objects -> `447 / 1,024`, sequential after `0077_plugin_jobs.sql`)
- **Review Date:** 2026-12-05
- **Reviewers:** `egm-design` (inherit), `egm-codebase-details` (inherit), `egm-implementation-readiness` (inherit), `egm-structural` (flash)
- **Final Result:** **0 Blocker / 0 Major remaining** across all 4 reviewers after Round 2 verification (`Status: Draft` pending Step 4 Owner review).

---

## Round 1 Summary & Resolution Ledger

### Structural (`egm-structural`) — Round 1 PASS
- **Result:** `0 Blocker / 0 Major / 2 Minor` (`check-plans.py` + `--self-test` PASS).
- **Minors Resolved:** Aligned `Target Files to Create/Modify` vs `File Ownership` (`page/render.rs`, `cms/l10n/error_codes.json`, `qr_matrix.rs`/`qr_svg.rs`, `rate_limit.rs`) and unified wording (`5 storefront fallback templates + single-product.html / archive-product.html`).

### Architecture, Security & Codebase Audit (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`)

| ID | Category | Severity (R1) | Finding Summary | Resolution in Spec (Verified in R2) |
| :--- | :--- | :--- | :--- | :--- |
| **G1** | Schema / Permalinks | **Blocker** | `provider_rewrite_defaults` (`0041`) enforces `owner_kind IN ('plugin','theme')` & `owner_id NOT NULL`; `content_types` stores `publication`/`supports` inside `definition_json`; `/products` archive conflicted with `/shop`. | Switched to seeding `site_permalink_settings` (`content_type_bases_json` / `taxonomy_bases_json`) only when absent + route collision check (`409 commerce_route_conflict`), serialized `ContentTypeSettings` in `definition_json.settings`, set `has_archive: false`, toggled `content_type_taxonomy_eligibility.provider_status`, and allowed core `product` settings updates. |
| **G2** | SQLite `0079` & Concurrency | **Blocker** | Missing `commerce_inventory_ledger`, missing `commerce_product_meta.version`, `countries_json` vs `country_codes_json` mismatch, `+32` vs `+34`/`+36` schema count, reservation double-subtraction risk, `0079` merge-gate behind `0076`–`0078`, and missing raw `BEGIN IMMEDIATE`. | Added `commerce_inventory_ledger`, `commerce_product_meta.version`, `commerce_orders.locale`, unified `countries_json`, counted exact `+36` objects (`14` tables + `15` indexes + `7` `UNIQUE` autoindexes), added `json_type` + numeric `CHECK`s, dropped `allow_backorder` (`stock_qty >= 0`), enforced `order_id IS NULL` + deleting caller hold in raw `BEGIN IMMEDIATE`, and documented `0076`–`0078` merge gate. |
| **G3** | Theme & Block Packaging | **Blocker** | `theme/package.rs` & `theme/types.rs` rejected `commerce/*.html`; S04 lacked `routes/builder.rs`, `api_v1/overview.rs`, `mcp_http/dispatch.rs`, `storage/page/read.rs`, `storage/seo/home_seo.rs`, `render_entry_response_with_cache.rs`. | Added all theme package, block catalog (`provider_inactive` status when Commerce is OFF), and JSON-LD/`EntryView.product` wiring files to S04 File Ownership. |
| **G4** | Guards & Standards | **Blocker** | `app_origin.rs` only exempts `/api/public/contact/` and `/api/public/p/`, breaking DB `public_origin` on `/api/public/commerce/*`; `check-standards.py` only scanned `app.rs` and hardcoded `contact::public_submit`. | Exempted `/api/public/commerce/` mutations in `app_origin.rs`; updated `check-standards.py` in S02 (scan `routes/commerce/mod.rs`) and S03 (`PUBLIC_COMMERCE_MUTATIONS` + `--self-test` fixtures); gated all public commerce mutations on Safe Mode (`503`). |
| **G5** | Mail & Hooks | **Blocker / Major** | `SmtpService::spawn_initial_attempt` is coupled to `contact_submissions`; `HookDispatcher::enqueue_async` consumes closed `HookEvent` enum. | Added `SmtpService::spawn_commerce_order_email` (`smtp/service.rs` in S03) and extended `opendash_core::hooks::HookEvent` (`CommerceOrder*` in `hooks.rs`). |
| **G6** | Wire DTOs, Pricing, Lookup & Security | **Blocker / Major** | Missing request/response DTO table, error catalog, shipping/coupon bps math, `OrderStatusTransition` state machine, `_commerce_order_seq`, `GET /orders/lookup` URL token/PII exposure, and `idempotency_key` replay token loss. | Added §4.1 Wire DTOs & Error Codes table, `i128` bps coupon/tax/shipping rules, 2-axis state machine + single restock guard, atomic `_commerce_order_seq`, `od_cart` anti-bloat + `od_receipt` `HttpOnly` cookie, `POST /orders/lookup` PII masking + `no-store`/`no-referrer`/`noindex`, and Admin-only RBAC on settings/discounts/payment + `forbid_bearer_token`. |
| **G7** | LOC Ratchet & Atomic Editor Save | **Blocker / Major** | `contenttypeapiitem.rs` (`600`), `seo.rs` (`597`), `AdminShell.tsx` (`594`), `restore.rs` (`585`), `SingleEditWorkspace.tsx` (`1354`) had insufficient headroom; sequential two-request product save risked orphan entries and `EditorDraftStore` loss. | Embedded optional `commerce?: ProductCommerceInput` inside `CompositeEntrySaveInput` (`translationlinksummary.rs#L189`) for 1-tx atomic save; specified extractions (`delete_content_type.rs`, `not_found_fallback.rs`, `AdminShellMenu.tsx`, `useEditorMediaPicker.ts`, `sanitize_restored_commerce_in_conn` inside `validate_and_rebase_copy`). |
| **G8** | Storefront Caching & Offline VietQR | **Major** | `od_cart()` lacked request cookie plumbing / `no-store` isolation; `qr_svg.rs` 280-LOC estimate too tight; storefront JS missing Strict CSP asset path; `product` CPT leaked if `provider_inactive`. | Threaded `cart_token_hash` + `cart_used` (`Cache-Control: private, no-store` + `Vary: Cookie`) into `TemplateQueryBridge`; added `/assets/opendash-commerce.js`; split `qr_matrix.rs` + `qr_svg.rs` (`<= 450` LOC) + non-VND currency guard; hid `'product'` unconditionally from generic CPT menu in `AdminShellMenu.tsx`. |

---

## Round 2 Targeted Verification

| Reviewer | Model | Scope Checked | Result |
| :--- | :--- | :--- | :--- |
| `egm-design` | `inherit` | Security, reservations, ledger, idempotency, `0079`, `app_origin`, `SmtpService`, VietQR, caching | **PASS (`0 Blocker / 0 Major`)** |
| `egm-codebase-details` | `inherit` | Codebase parity, symbols, line ranges, LOC ratchet, schema counts, `theme/package.rs`, S04 wiring | **PASS (`0 Blocker / 0 Major / 0 Minor`)** |
| `egm-implementation-readiness` | `inherit` | S01–S06 actionability, Wire DTOs, state machine, LOC extractions, `CompositeEntrySaveInput` | **PASS (`0 Blocker / 0 Major`)** |
| `egm-structural` | `flash` | EGM sections, Slice Contract fields, Markdown links, `SITEMAP.md` parity (`check-plans.py`) | **PASS (`0 Blocker / 0 Major`)** *(R1 PASS)* |

*(Note: 4 non-blocking Round 2 implementation nits — exact `translationlinksummary.rs`/`validate_filter_in_tx.rs` paths for `CompositeEntrySave*`, `seo.rs` `not_found_fallback.rs` extraction, inline `AdminShellMenu` extraction wording, and `idempotency_scope_hash` pre-cart check + `/checkout/reserve` / `od_receipt` format — were polished directly into `opendash-commerce-core.md` after Round 2.)*

---

## Post-Merge Verification Addendum (`origin/main@5e72a5238`)

After rebasing `feat/opendash-commerce-core` onto `origin/main@5e72a5238` (post-Packages 2–4 `#691`/`#694`/`#696`, Admin UI Batch 1 `#692`, and CodeGraph CLI `#695`), 6 codebase alignments were verified and applied with **`0` Blocker / `0` Major remaining**:

1. **Sequential Migration `0078_commerce_core.sql` (`+38` -> `447 / 1,024`):** `0076_customer_accounts.sql` and `0077_plugin_jobs.sql` are already on `main` (`409 / 1,024`). Reassigned `0079` -> `0078` and added `78` to `budget_tests.rs#L177`.
2. **Storefront Customer Foreign Keys & Cookie Isolation (`0076`):** Added `REFERENCES customers(id) ON DELETE SET NULL` + indexed `idx_commerce_orders_customer` / `idx_commerce_carts_customer` on `commerce_orders` and `commerce_carts` (attaching `customer_id` via `storage::customers::resolve_customer_session_from_headers` when signed in while keeping Guest Checkout default), and reserved `"od_cart"` / `"od_receipt"` in `is_reserved_auth_cookie` (`routes/extensions/response_fmt.rs#L30-L39`).
3. **Package 4 Dynamic Custom Hooks & Filters Bus:** Removed `opendash-core::hooks::HookEvent` mutation in favor of `HookDispatcher::emit_custom_hook` (`commerce/order_{created,paid,fulfilled,cancelled}`) and `HookDispatcher::apply_custom_filters` (`filter:commerce/{payment_methods,shipping_rates}`) in `hooks/types/dispatch_custom.rs`.
4. **Package 2 Multi-Provider `SmtpService` Reuse:** Delegated `SmtpService::spawn_commerce_order_email` to reuse `self.send_plugin_email` (`smtp/service.rs#L393-L459`, supporting all 6 mail providers when `site_smtp_settings.enabled == true` and `!safe_mode`).
5. **Storefront Route Precedence & Theme Template Alignment:** Placed `try_render_commerce_fallback` before `extensions::try_serve_static_or_root_get` in `routes/seo.rs#L284-L319` (preventing root plugins from intercepting `/checkout`), aligned `theme/package.rs` alongside Package 3 `templates/plugins/<slug>/*.html`, and aligned `TemplateQueryBridge::with_commerce_cart` with `with_customer`.
6. **Updated Post-Merge LOC Baselines & Hooks:** Updated `app.rs` (`870/883`, mounted before `finalize_app_router`), `seo.rs` (`593/600`), `restore.rs` (`591/600`), `AdminShell.tsx` (`587/600`), `PanelRegionRenderer.tsx` (`591/781`), and `SingleEditWorkspace.tsx` (`1342/1354`, reusing Package 3's extracted `entrySavePayload.ts` `105` LOC).
