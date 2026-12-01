# Goldfish Annotated Review Report

**Status:** Resolved at design level; implementation and Owner approval pending.
**Date:** 2026-12-01
**Target:** [Editable Starter Parts and Full Documents](../../studio-editable-theme-parts-and-full-documents.md)
**Baseline:** `54469b669` plus the Draft document in `feat/studio-editable-theme-parts`.

## Scope and independence

Round 1 reviewed the full 221-line draft. Two fresh-context reviewers read their bundled EGM personas/standards and selected source/contracts; neither received the parent conversation. The design critic read the feature-spec standard, PRD, Core Foundation and document/part composition source. The codebase reviewer read the readiness standard, PRD, Core Foundation, Unified Field Schema, M8 writer rules, codec/Studio/starter/renderer source. Both reported completed reviews and performed no edits, builds or tests.

Round 2 re-read the revised 233-line target, restricted to the reviewers' prior Major findings and owning implementation inventory. Both reported no remaining Major within those repaired scopes. This is two bounded rounds per AGENTS.md; it is not a claim of whole-feature test verification or two completely clean full-document rounds.

## Prioritized Findings and Resolutions

### design-1-1 — Major: source identity must fence every save

**Affected scope:** Original section 4, line 100.
**Finding:** Version-only updates may edit a different theme's equal-version row after a theme switch. Current storage resolves the active theme dynamically.
**Decision:** PROPOSE FIX, applied.
**Repair:** Require the source token on every save/reset; bind theme scope, digest, target and override identity/version, compare under the admitted transaction, preserve drafts on mismatch. Test equal-version cross-theme saves and reset/recreate.
**Round 2:** Resolved, no remaining Major in this scope.

### codebase-1-1 — Major: declarative leaves lack site/locale/search context

**Affected scope:** Original section 3, lines 84-88, slice ownership lines 165-195.
**Finding:** Existing BlockRenderInputs passes props/options/menus without the site/locale/search data used by the current Header.
**Decision:** PROPOSE FIX, applied.
**Repair:** Specify read-only PartBlockContext, allowlisted projected fields, public/preview forwarding, route-aware locale links, escaped current search query, URL provenance and concrete renderer owners. The language leaf renders the resolved link list directly.
**Round 2:** Resolved, no remaining Major in this scope.

### codebase-1-2 — Major: native layout fields and owners unspecified

**Affected scope:** Original section 3, line 90 and slice ownership.
**Finding:** Section renderer hardcodes section; planned semantic/spacing controls did not identify persisted keys or owning files.
**Decision:** PROPOSE FIX, applied.
**Repair:** Reuse existing spacing/layout controls. Add only Section tag enum, default section, validate header/footer at the matching part root. Native renderer emits the sole landmark; part resolver adds no wrapper. Inventory schema, renderer and validator.
**Round 2:** Resolved, no remaining Major in this scope.

### codebase-1-3 — Major: token transport and old-client behavior unspecified

**Affected scope:** Original section 4, lines 94-100 and S03.
**Finding:** Existing save input denies unknown fields and did not accept the proposed token. Missing/malformed and old-client behavior were undecided.
**Decision:** PROPOSE FIX, applied.
**Repair:** Require JSON source_token on saves/resets, define digest tuple/format and 428/400/412 responses, renew token on successful saves, retain If-Match, migrate all callers to read-token-write, inventory request types.
**Round 2:** Resolved, no remaining Major in this scope.

## Outcome and Limits

All four reported Major findings were repaired. No Blocker was reported. No findings were contested or escalated. Owner design approval remains required by AGENTS.md step 4 before implementation. Feature behavior, visual parity, concurrency and compatibility still require the implementation verification plan.
