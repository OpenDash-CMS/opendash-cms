# QA report v1

Determine the approved scope from the brief and current site independently of any report. Use opaque target and revision IDs, never credentials. Revision identifies the full candidate including relevant overrides and data changes. Supply every route under review using unique stable labels. Keep the label → actual URL and evidence map private. Include all relevant templates, error and empty states. Do not downgrade a shop or drop routes to pass. For a shop or content site with forms, pass --forms on both commands to require the forms row. Service always requires forms. Never mark this row optional.

Run from the QA skill if Python is available. Without a shell use the same matrix manually. Missing evidence holds release.

```bash
python3 scripts/verification.py template --profile service --delivery site --target staging --revision r7 --route home --route contact > report.json
python3 scripts/verification.py evaluate --profile service --delivery site --target staging --revision r7 --route home --route contact < report.json
```

For theme delivery pass --delivery theme and --zip with the final archive in both commands. Compute the SHA-256 independently at installation and check against the report. Regenerate the report and repeat the affected checks after changing the candidate. Hashing alone does not validate package structure.

Report keys are version (1), target, revision, profile, delivery, forms (boolean), routes (array), sha256 (lowercase hex or null for site), checks (array). Use 1–128 character labels beginning with an ASCII letter or digit, then letters, digits, dot, dash or underscore. Example row:

```json
{"id":"editing","status":"PASS","evidence":"roundtrip-17","reason":""}
```

For each row record PASS with a resolvable evidence ID, FAIL for observed failure, BLOCKED for unavailable prerequisites or NOT RUN for an unperformed check. Add custom rows as optional:label. Only those can use NOT APPLICABLE with a nonblank reason. Keep reasons under 241 characters. Never put personal data in the report. Exit 0 means template generated or QA eligible, 1 means hold (including missing checks, evidence or mismatched inputs), 2 means malformed input or inaccessible file. Evidence is asserted by the reviewer. Verify it before release. No status grants deployment authority.

| Scope | Required IDs and evidence |
| --- | --- |
| Every route | render:label:width at 1440×900, 1024×768, 390×844 and 320×568. Capture expected status, loaded assets, overflow, layout and responsive interactions at each width. |
| All | validation for schema and diagnostics, navigation for working menus and links, design for separate visual review against approved references, editing for save/reload persistence in Builder |
| All | accessibility for keyboard, focus, labels and contrast, seo for title, indexability, headings and canonical, performance for measured loading against an agreed budget |
| content | Common rows, exercise archive, detail, search and missing routes where applicable |
| service | forms for validation, error and successful test delivery to a controlled sink |
| shop | catalog for filters and empty results, product for price, variants and stock, cart for quantity and totals, checkout for validation and sandbox payment, account for isolation, order for authorized confirmation and denial |
| theme | install for a clean install of the exact ZIP, rights for redistribution, contents for archive review, dependencies for required versions and extensions |
| site | backup for destination snapshot, recovery for verified restore rehearsal, preview for candidate, impact for affected data, settings and prior theme |

Apply the [browser checklist](visual-qa-checklist.md). Runner success covers its own observations only. Record technical and design decisions independently. For read-only audits never submit forms, place orders or save edits. Test writes require confirmed isolation and authorization. Without both, mark BLOCKED. Treat saves of overrides, immediate types, settings or published entries as potentially public and require prior explicit approval. Never create a real order.
