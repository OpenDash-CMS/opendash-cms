---
name: opendash-theme
description: Start here to create, convert, redesign, extend, customize, audit, repair, resume or release an editable OpenDash CMS theme or website from a brief, design or existing site over MCP or REST.
---

# OpenDash theme workflow

Accept ordinary language. A URL, authorized connection and goal are enough to begin. Never require a checkout, binary, shell or local site for remote work. Keep one short progress record. Load sibling documents as instructions for the current step. Do not recursively invoke this skill.

## Choose the narrowest route

Connect and Discover apply to every site route. For offline design, label assumptions unverified and stop before writing. Identify whether delivery is a theme package or a populated site.

| Intent | Continue with | Write boundary and stop |
| --- | --- | --- |
| create | Brief → Design → Architecture → Foundation → Home → Build → Verify | New inactive theme. Stop at Home review and again at QA. |
| convert | Same as create with sanitized design inputs | New theme. Retain the reference only with permission. |
| redesign | Same as create after comparing current overrides | Reviewed fork. Keep existing content and editing controls. |
| extend | Brief → Architecture → Build → Verify | Only the requested addition. Test unaffected routes. |
| customize | Brief → Build → Verify | Only selected settings, tokens or parts. Read back and compare. |
| audit | Verify | Read only. Report evidence, severity and proposed remedies. Skip tests that write. |
| repair | Brief → Build → Verify | Reproduce first. Apply the smallest authorized fix and retest. |
| resume | Compare checkpoint to fresh site state, then return to original route | Continue only unchanged authorized work. Stop on revision drift. |
| release | Verify → Release | Only approved delivery actions. Stop on missing evidence or failed checks. |

## Execute the selected phases

1. **Connect** — Confirm target origin, environment, active theme, target slug and granted access without echoing secrets. Use the user's configured transport. Read [authoring](../opendash-theme-authoring/SKILL.md) for operations. Treat unknown visibility as public. Keep credentials in the connection manager.
2. **Discover** — Capture version if exposed, available tools/routes, scopes, Commerce state, relevant block and field schemas, assets and overrides. Save a baseline of touched files/settings and revisions or content hashes privately. If access is insufficient, give the exact missing operation and complete read-only work.
3. **Brief** — Agree on audience, pages, languages, data, brand, editing expectations and acceptance criteria. Clarify only decisions affecting scope, rights or recovery.
4. **Design** — Use [design](../opendash-theme-design/SKILL.md) to turn inputs into an editable map. For Stitch use the adapter's extraction reference directly if needed. Never redirect a converted brief back to the adapter.
5. **Architecture** — Assign each section to an editing surface and live schema. Record unsupported needs. Get a decision before adding dependencies or changing the data model.
6. **Foundation** — Use authoring to establish a recoverable inactive target, manifest, tokens, shared parts, navigation and asset paths. Keep site data changes separate. Never seed production.
7. **Home** — Build one representative Home with real bindings and empty states. Show desktop/mobile evidence, editing map and gaps. Pause for approval before scaling unless already authorized for this design. A missing preview is a gap to disclose.
8. **Build** — Apply small scoped changes. Check for concurrent edits immediately before writing. Re-read each result. Never erase Studio overrides to make templates appear. For public effects including active files, immediate Builder saves or activation, require explicit authorization for the target and effect, a baseline and a recovery path.
9. **Verify** — Use [QA](../opendash-theme-qa/SKILL.md). Check validation, routes, responsive reflow, keyboard use, editing round-trip on a permitted test copy, dynamic data and relevant Commerce states. No real orders. Report each check as PASS, FAIL, BLOCKED (missing prerequisite), NOT RUN or NOT APPLICABLE with reason and evidence. Never infer browser success from schema validation.
10. **Release** — Until a dedicated release skill ships, hand off manually. For a portable theme, exclude secrets, site data and private references, document dependencies and require clean-install evidence before claiming readiness. For a site, confirm exact target, prior theme, restore steps and deployment authority. Stop if a required check lacks a pass. After an authorized activation, smoke-test critical routes. If broken, halt further writes and restore the previous theme only within rollback authorization. Reverting activation alone cannot restore content.

## Handoff and resume

Return a redacted record in chat. Exclude tokens, query strings, private source links, customer data and raw backups.

    Origin / environment / theme / active theme / intent / phase
    Capabilities / gaps / constraints / approved scope and gates
    Baseline → current revision or digest per touched resource / changes
    Checks and evidence / recovery steps / next action and blocker

On resume re-read capabilities, target, overrides and revisions. On drift preserve both versions, explain differences and reconcile before writing. Renew approval for changed scope. If the last write timed out, read back before deciding whether any retry is necessary.
