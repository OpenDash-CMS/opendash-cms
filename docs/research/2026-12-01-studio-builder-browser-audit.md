# Studio Builder browser audit — 2026-12-01

- Baseline: deployed b20dab9b3 after PR #651.
- Method: actual browser UI on the Starter demo; temporary edits undone, no Save.
- Scope: 14 editable target screens, Category/Tag read-only screens, three HTML parts.
- Evidence origin: preceding Owner chat audit and local ops/reports/studio-builder-audit-20261201 artifacts outside Git. No credentials or runtime DB are included.
- This is a UX/functional observation record, not full acceptance or a root-cause proof.
- Numbering follows the final user-facing F01–F14 list; the earlier machine JSON grouped some items differently.

| ID | Observation |
| --- | --- |
| F01 | Hero only exposes the part selector; Post Card exposes Skip Featured, not its children. |
| F02 | home-hero, archive-heading, article-meta previews report Full document requires exactly one complete main element (2:1). Hero and Article Meta reproduced after reload. |
| F03 | Index permits Entry Content insertion; preview reports invalid content slots while Save remains enabled. Header Section offers an invalid Footer landmark. No invalid Save was submitted. |
| F04 | Unsaved notice remains after Undo to baseline with Save disabled; old errors remain across target navigation or recovery. |
| F05 | Generic and typed Single/Archive targets lack visible winning-source guidance. Category/Tag are read-only with a technical fallback message. |
| F06 | Long source badges compress Header/Footer names to almost one letter; many internal parts precede common templates. |
| F07 | Header/Footer source selectors show an empty choice, effective text is absent, and inactive Custom inputs accept edits. Footer contact labels have competing controls. |
| F08 | Optional color control shows arbitrary blue while effective rendered text is dark. |
| F09 | Canvas picks do not reveal the tree path; inspector/toolbar selection can disagree; many identical Section labels. |
| F10 | Root Heading is inserted far below the viewport without reveal. Root leaves are legal under recursive AST; the observation does not establish an invalid AST. |
| F11 | Browse links still intercepts mobile summary Menu with a block action menu; disabled theme-JS controls lack a clear static-preview explanation. |
| F12 | Auto latest on entry templates shows synthetic content despite real entries being available; explicit post selection works. |
| F13 | While catalogs load, valid blocks/options temporarily appear delete-only or no longer available. |
| F14 | Mixed technical English/Vietnamese and block IDs in primary UI; editor action button becomes part of a content heading's accessible name. |

Working actions observed: Header/Footer Custom titles; Header color and padding; Single Entry Title alignment with real post #1; Archive columns 3→2; Heading text/alignment/duplicate/move; Undo; desktop/mobile preview width. These actions do not establish that every block or Save path works.

Not tested in this audit: persisted Save/reload, public publishing, destructive replacement/reset, every block type, actual drag-and-drop, A/B/A theme switching. One 401 interrupted the session; normal reauthentication recovered. Its cause was not established and it is not counted as a confirmed sample-picker defect.

Follow-up: [editable components and UX design](../designs/studio-builder-editable-components-and-ux.md).
