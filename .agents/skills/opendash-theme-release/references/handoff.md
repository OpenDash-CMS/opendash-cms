# Private handoff record

Use opaque references to evidence and backups. Never include credentials, customer records or signed links.

| Record | Example for theme | Example for site |
| --- | --- | --- |
| Requested action and destination | Deliver ZIP to owner, publication excluded | Activate candidate on approved store |
| Artifact and revision | coast-2.zip, r7, full SHA-256 from final file | coast, r7, current active coast-1 |
| Dependencies and rights | CMS compatibility, required extensions, license inventory | Commerce configuration, media rights, data impact |
| QA and evidence | clean-install-7 and editing-7 on isolated target | preview-7, recovery-7 and route matrix |
| Decision | HOLD until matching distribution permission | HOLD until owner approves exact activation |
| Recovery | retain previous approved ZIP, document upgrade path | operator reference, backup ID, recovery rehearsal, prior theme |
| Outcome | delivery receipt, hash verified by recipient | activation readback, smoke evidence, rollback decision |

Replace examples with actual observed evidence. State missing tests and next action. Keep readiness, authorization, execution and smoke results separate.

- **Failed smoke** — if checkout fails after activation, halt changes. Confirm current selection and revision. With rollback approval and no conflicting edit, reactivate the previous theme and verify checkout again. Record unresolved data impact.
- **Permission loss** — on 401 or 403 keep the proposed change private, check state where permitted and ask the named operator to restore authorized access. Never retry with broader credentials.
- **Intervening edit** — on a newer override, order or revision preserve both states, stop any restore and reconcile with the owner. Recheck affected QA before requesting changed scope.
