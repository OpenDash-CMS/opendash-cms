# Offline V1 database conversion

Use the CLI from the reviewed build. Keep the source server and its exact executable available for rollback. This command never switches the active site. A plan and receipt contain private operational metadata.

## Prepare an offline extraction

1. Finish browser edits, confirm server autosaves, suspend all writers and check pending delivery, payment and background jobs. Take a consistent encrypted capture including separate auth and extension keys. Record the binary and Admin asset checksums.
2. Verify the archive independently, restore into an unused private directory and compare every extracted file to its original inventory. Do not supply a repository or a running or merely stopped site. Do not remove WAL or journals to bypass validation. Capture again with SQLite backup and verified file consistency.
3. Outside that directory prepare an owner-only JSON manifest with `version` equal to 1, `offline` equal to true, `source` equal to the canonical absolute extraction directory and `files` mapping every UTF-8 relative path with slash separators to its lowercase SHA-256 hex digest. The manifest attests to capture consistency. An offline flag alone cannot prove it. Keep the original digest independently.
4. Choose canonical absolute paths under a private writable parent outside the snapshot. Unset `OPENDASH_SITE_ROOT` and `OPENDASH_DB_PATH`. Leave PLAN and NEW_ROOT absent. The initial publication targets are macOS and Linux with atomic no-replace rename. Other platforms fail closed.

## Plan, build and verify

```sh
opendash migrate-v1 plan --snapshot-manifest FILE --source SOURCE --plan PLAN
opendash migrate-v1 build --snapshot-manifest FILE --source SOURCE --plan PLAN --expect-plan-sha256 DIGEST --out NEW_ROOT
opendash migrate-v1 verify --snapshot-manifest FILE --source SOURCE --plan PLAN --expect-plan-sha256 DIGEST --candidate NEW_ROOT
```

Use the digest retained from plan stdout. Review every exclusion and transformation. Only profiles 0072, 0080, 0084 and 0086 in layout 2 can build. A validated V1 database returns `already_v1`. Exit 2 blocks an unsupported or changed input, 3 signals a usage or I/O error and 4 signals a failed verification. Treat any nonzero exit as a stop. Resolve the first reported blocker and use fresh paths.

Keep the private sibling `.migrate-v1` with the sealed output. If the process stopped after publication but before the receipt was committed, run the same verify command with `--recover-receipt`. It requires the original prepared record and matching directory identity. Never manufacture, edit or replace a receipt. After a failed staging run, keep failure evidence and retry with a new destination name.

## Rehearse and decide per site

- Confirm exact document, user, order, sequence and file comparisons. Check local language and permalink selection. A missing historical-only image must remain unavailable. Inspect the restoration warning on a disposable copy.
- Keep the verified output sealed. Clone it into a separate private root with network egress disabled. Check Safe Mode first. After separate approval for isolated writes, test login and MFA, revisions and autosaves, unpublished visibility, theme overrides, translated URLs, galleries, delivery suppression and Commerce totals. Use authorized credentials for REST/MCP discovery. Confirm desktop and mobile behavior. Destroy only disposable copies owned by this rehearsal.
- Sessions, bearer tokens, OAuth registrations and grants must be replaced. Reconfigure SMTP and Sheets explicitly. Never replay an order. A COD or bank transfer payment created by checkout without an external transaction remains an accounting record. Unresolved external actions block migration.
- Repeat verification of the original sealed output. Record per-site go or no-go. Before any coordinated cutover, freeze writers again, recapture current sources and regenerate affected plans and candidates. Account for every site using the shared executable. Obtain explicit approval before replacing its binary, assets or any active root.
- Before new writes, rollback restores the matching old root, configuration, binary and Admin assets together. After new writes, preserve both copies and reconcile the delta before rollback. Retain encrypted backups separately.

## Maintainer rehearsal

Run `python3 cms/scripts/check-v1-migration-profiles.py` with the pinned historical Git object available. Only maintainers regenerating reviewed metadata use `--write`. Run `python3 cms/scripts/rehearse-v1-migration.py /absolute/path/to/opendash` to create synthetic databases in temporary directories. No historical SQL is embedded in the runtime reader.
