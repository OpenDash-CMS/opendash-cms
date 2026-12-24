# OpenDash Studio — Block Tree & Field Controls UX (`studio-tree-and-field-controls-ux`)

**Status:** Implemented
**Approved By:** Owner
**Approval Evidence:** Owner confirmed "làm cả 3 mục đi" in chat on 2026-12-02
**Goldfish Review:** Exempt (Owner-requested UI-only Studio Builder enhancement)
**Date:** 2026-12-02
**Author:** Orion / Elephant
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Adopts the highest-value Block Tree and Element Inspector field control patterns observed in Flatsome UX Builder for OpenDash Studio (`cms/admin/src/`), with 0 backend/schema changes.

## The Problem

1. `StudioBlockTree` shows only block type names without inline summaries (`4/12`, text snippet, `48px`), visibility badges, or 1-click child insertion for single-child containers (`Row → Column`, `Tabs → Tab Panel`, `Accordion → Accordion Item`, `Slider → Slide`).
2. Inspector fields stack vertically in narrow sidebars, use `<select>` for short 2–4 option choices, lack a 1-click visual reset affordance on `ResponsiveDot`, and lack 12-column visual sliders, horizontal scrubbing, and thumbnail focal point controls.

## Goals & Non-Goals

- **Goals:** Inline summary & visibility badge on `StudioBlockTree`; 1-click contextual insert for single-child containers; compact 2-column layout & segmented controls for short options; 1-click responsive override reset; 12-column visual slider, scrubbable range/number, and thumbnail focal point picker.
- **Non-Goals:** 0 SQL migrations, 0 new dependencies, 0 Rust changes.

---

## Detailed Implementation Plan

### Target Files to Create/Modify
- `cms/admin/src/studio/blockTreeSummary.ts` (new helper `<= 600` LOC)
- `cms/admin/src/studio/StudioBlockTree.tsx`, `cms/admin/src/builder/BuilderEditorCore.tsx`
- `cms/admin/src/builder/StudioFieldControls/{shared.tsx,basic.tsx,color_media.tsx}`
- `cms/admin/src/fields/controls/{ChoiceControls.tsx,BasicControls.tsx,LayoutPrimitives.tsx}`

### Slice S01: Block Tree Inline Summary, Visibility Badge & 1-Click Child Insert
- **Dependencies:** None
- **File Ownership:** `blockTreeSummary.ts`, `StudioBlockTree.tsx`, `BuilderEditorCore.tsx`
- **Acceptance Criteria:** Tree rows display muted inline summaries and visibility badges; single-child containers support 1-click child insertion.
- **Rollback:** Revert S01 commit.

### Slice S02: Compact 2-Column Layout, Segmented Controls & 1-Click Responsive Reset
- **Dependencies:** S01
- **File Ownership:** `shared.tsx`, `ChoiceControls.tsx`, `BasicControls.tsx`, `LayoutPrimitives.tsx`
- **Acceptance Criteria:** Short 2–4 option selects render as segmented controls; short numeric/select fields use compact 2-column rows; `ResponsiveDot` shows 1-click reset affordance.
- **Rollback:** Revert S02 commit.

### Slice S03: 12-Column Visual Slider, Scrubbing & Focal Point Picker
- **Dependencies:** S02
- **File Ownership:** `basic.tsx`, `color_media.tsx`
- **Acceptance Criteria:** `1..12` range renders 12-step visual grid; range/number supports horizontal scrubbing; `MediaCardControl` supports optional draggable focal point dot.
- **Rollback:** Revert S03 commit.

### Verification Plan
- **Tier 1:** `check-standards.py`, `check-plans.py`, `check-agent-artifacts.py`, `npm --prefix cms/admin run build`, `check-i18n.mjs --strict`, `test-studio-ux.mjs`, `git diff --check`.
