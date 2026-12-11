# Goldfish Review Report — `section-container-tokens`

* **Spec:** [`section-container-tokens.md`](../../section-container-tokens.md)
* **Worktree / Baseline:** `feat/section-container-tokens` (từ `origin/main` @ `5f08711d`)
* **Goldfish Context Used:** `docs/product/PRODUCT_REQUIREMENTS.md`, `docs/contracts/CORE_FOUNDATION.md`, `docs/designs/SITEMAP.md` + pre-scoped `cms/` line ranges.

---

## Round 1 Summary (5 Independent Goldfish Personas)

| Reviewer | Model | Verdict Summary | Counts |
| --- | --- | --- | --- |
| `egm-structural` | `flash` | Structural headings/tables compliant; caught nonexistent `page-layouts/single.html` path, omitted verification commands, and SITEMAP parity. | `0 Blocker, 2 Major, 2 Minor, 4 Nit` |
| `egm-zoom-out` | `inherit` | Endorsed 2-element separation; flagged Storefront `.od-container` double-gutter Blocker, YAGNI trim from 15 token spellings to 4 canonical tokens, unused `.od-container-{narrow,wide}`, Starter gutter drift, and `SpacingProperty` type safety. | `1 Blocker, 3 Major, 1 Minor, 1 Nit` |
| `egm-implementation-readiness` | `inherit` | Flagged stale PR #751 references, Storefront/Starter/404 double-gutter ambiguities, missing `suite_03.rs#L172` & `suite_03.rs` 600-LOC limit, exact `:root` gutter CSS, `PUT /api/v1/design-tokens` `If-Match` contract, and `validate_safe_scoped_block_css` symbol name. | `3 Blocker, 4 Major, 3 Minor, 0 Nit` |
| `egm-design` | `inherit` | Flagged nested section/container gutter contraction (`entry-content`/`template-part`/`pattern-ref`), kebab/snake alias shadowing in `ThemeDesignTokens::merge`, unitless `"0"` invalidating `calc(...)`, `opendash-starter` mobile drawer `position: static`, `w-full` horizontal margin overflow, and `suite_03.rs#L172`. | `2 Blocker, 4 Major, 2 Minor, 1 Nit` |
| `egm-codebase-details` | `inherit` | Verified real `main` baseline, caught `suite_04.rs#L127-L130` vs `#L96-L97` explicit `0rem` contradiction, missing `apply_design_tokens_override` in `public_storefront.rs#L336-L340`, `opendash-starter/page|single|search|404.html`, and `suite_03.rs` 582/600 LOC budget. | `3 Blocker, 5 Major, 1 Minor, 1 Nit` |

### Key Round 1 Findings & Resolutions Applied Before Round 2

1. **Nested & Double Horizontal Gutters:** Added `:is(.od-container, .od-section-narrow, .od-section-boxed, .od-section-wide) :is(.od-section-narrow, .od-section-boxed, .od-section-wide) { padding-inline: 0; }`, removed `.od-sf-container` from `<main>` across all 9 existing `opendash-storefront-theme` templates (`default.html#L12` -> `"boxed"`), and updated `opendash-starter/404.html#L13` to `"full"`.
2. **Baseline Reconciliation & Exact Paths:** Fixed nonexistent `page-layouts/single.html` -> root `single.html`, anchored all citations strictly to `main` @ `5f08711d`, marked explicit `Modify` / `Create` actions across every row, and added conditional PR #751 follow-up notes.
3. **YAGNI Trim to 4 Canonical Tokens & Explicit CSS:** Reduced 15 token spellings to `container-narrow`, `container-boxed` (+ `container` fallback), `container-wide`, and `container-gutter`; dropped `.od-container-{narrow,wide}`, per-breakpoint tokens, `container_x`, and redundant `.od-section-{full,bleed}` rules; wrote complete non-cyclic `:root` + `@media 640px/1024px` CSS.
4. **Alias Shadowing, `calc()` `"0px"` Safety & Token Validation:** Added `ThemeDesignTokens::merge` alias cleanup, `"0"` -> `"0px"` normalization, `<length>` / self-cycle guards on `container*` keys, and wired `apply_design_tokens_override` into `public_storefront.rs`.
5. **Type-Safe `format_css_longhands`, Test Fixtures & 600-LOC Split:** Switched to `SpacingProperty` enum sharing `format_css_scalar`, guarded `!n.is_finite()` / negative padding, fixed `validate_safe_scoped_block_css`, aligned `suite_04.rs#L127-L130` to `#L96-L97`, added `suite_03.rs#L172` (`S02`), moved new expanded tests to `suite_05.rs`, and removed outer `w-full` when horizontal margin is set.
6. **Theme Parity & Ordered Verification:** Added `.od-starter-header > .od-section-inner { position: static; }` mobile fix in `opendash-starter/assets/style.css`, aligned `opendash-starter-theme` (`container_boxed: "1140px", container_gutter: "2rem"` + `.ods-container` + removing `.max-w-7xl` overrides), ordered `cargo build` before `check_theme_quality.py` (all 3 themes), and documented `If-Match: "vN"` + `{"tokens": ...}` for `S04`.

---

## Round 2 Summary & Final Closure (`0 Blocker / 0 Major` Remaining)

| Reviewer | Model | Round 2 Verdict | Round 2 Notes & Final Closure |
| --- | --- | --- | --- |
| `egm-structural` | `flash` | **`0 Blocker / 0 Major`** | Verified 1:1 Target/Slice parity, SITEMAP match & complete Verification Plan. |
| `egm-zoom-out` | `inherit` | **`0 Blocker / 0 Major`** (`1 Minor, 1 Nit`) | Noted sibling `enqueued_assets` at `public_storefront.rs#L511-L513` (`taxonomy`) and optional `extensions/theme_layout.rs#L310-L314`, plus omitting redundant `od-section-inner` safelist entry -> **both applied cleanly**. |
| `egm-design` | `inherit` | **`0 Blocker / 0 Major`** (`2 Minor`) | Noted `public_storefront.rs#L511-L513` and symmetric `"container"` vs `"container-boxed"` alias cleanup in `ThemeDesignTokens::merge` -> **both applied cleanly**. |
| `egm-implementation-readiness` | `inherit` | **`0 Blocker / 0 Major`** (`1 Minor, 1 Nit`) | Noted `public_storefront.rs#L511-L513` and removing `studio_editable_parts_e2e.py` parenthetical (`--baseline-binary` pixel parity) -> **both applied cleanly**. |
| `egm-codebase-details` | `inherit` | `0 Blocker / 1 Major` (`1 Nit`) *(before final closure)* | Verified 9/10 resolved; flagged `public_storefront.rs#L511-L513` (commerce taxonomy routes) and `extensions/theme_layout.rs#L310-L314` -> **both wired in `S02` + `Target Files` + `SITEMAP.md`, closing the sole remaining Major**. |

### Post-Round 2 Final Amendments (All Closed)
- Added `cms/crates/opendash-server/src/routes/commerce/public_storefront.rs#L511-L513` (`wrap_commerce_fragment_to_response` for `/product-category/*` & `/product-tag/*`) and `cms/crates/opendash-server/src/routes/extensions/theme_layout.rs#L310-L314` to Section 1 #4, CUJ-3, `Target Files`, `Slice S02`, and `SITEMAP.md`.
- Added symmetric `"container"` <-> `"container-boxed"` / `"container_boxed"` cleanup in `ThemeDesignTokens::merge`.
- Removed redundant `od-section-inner` from `tailwind-public-safelist.txt` (`6` safelisted classes) and clarified `studio_editable_parts_e2e.py` exclusion in `S04` AC-3.
- Confirmed `python3 cms/scripts/check-plans.py`, `check-plans.py --self-test`, and `git diff --check` pass (`0` `TODO`/`TBD`/open questions).
