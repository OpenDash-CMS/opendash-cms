# Resume with fresh evidence

Use this workflow at the start of work, after a confirmed change and when resuming. Stay read-only until the current target and permissions are verified. Keep one private history per target and project. An accepted checkpoint records observations only. It cannot grant access or restore a previous authorization.

## Normalize before comparing

Use the [operation matrix](../../opendash-theme-authoring/references/remote-operations.md) with the configured transport. Confirm the environment independently. Never pipe raw responses to the script. Exclude secrets, user data, bodies, URLs, paths and signed links. Hash sensitive identifiers locally before building the input. Hashing predictable identifiers alone is not anonymization.

| v1 key | What to record |
| --- | --- |
| target, theme, active | Stable site/environment identifier, candidate slug and active slug. Verify with site_overview and list_themes or GET /site/overview and /themes under /api/v1. |
| runtime, transport, commerce | Verified build/version, mcp, rest or stdio, and a verified boolean. Absent blocks alone do not prove Commerce is off. |
| capabilities | Map effective tool or operation IDs to scope or contract revisions. Use tools/list or OpenAPI and confirmed permissions. Never test write access by mutating data. |
| blocks, fields, sets | For the planned scope use list_blocks/get_block_schema and field discovery or GET /blocks, /field-types and /field-sets plus details. Map IDs to full schema digests or ordered arrays of component digests. Hash canonical JSON with sorted object keys and original nested field order. |
| icons, overrides | Map names to resolved icon revisions and override IDs to version or source token digests. Use paged list_theme_icons or GET /themes/{slug}/icons, list_theme_files or GET /themes/{slug}/files and get_template_document or POST /template-document. Empty maps are valid only after verified absence. |
| resources | Map each touched resource to current ETag, revision or digest. Include the manifest, relevant options, content and site settings. Record a verified absence for planned creations. |
| phase, intent | Lowercase phase connect, discover, brief, design, architecture, foundation, home, build, verify or release. Retain the original create, convert, redesign, extend, customize, audit, repair, resume or release intent when continuing. |

All keys are required, including integer version 1. Map IDs and revision strings must be nonempty. Use stable input IDs. Sort unordered values before hashing and keep nested schema order. Do not supply placeholders for unavailable facts. An incomplete discovery, unknown revision or unconfirmed permission blocks dependent writes even if a digest matches. For stdio consult its advertised tools only.

Illustrative fixture with shortened synthetic revisions, never substitute these for site evidence:

```json
{"version":1,"target":"test-a","theme":"coast","active":"starter","phase":"home","intent":"create","transport":"rest","runtime":"build-5","commerce":false,"capabilities":{"read":"granted"},"blocks":{"core/heading":["title-v1","style-v2"]},"fields":{"text":"v1"},"sets":{"core/box_spacing":"v2"},"icons":{},"overrides":{},"resources":{"manifest":"v7"}}
```

## Optional offline CLI

From this skill directory use Python 3. Create a dedicated private directory outside any checkout with mode 0700. Use its physical path. On systems without private POSIX storage or locking, use the manual procedure. Feed the same reviewed normalized input via stdin for each observation. Never save raw input in the project.

```bash
python3 scripts/checkpoint.py snapshot
python3 scripts/checkpoint.py history "$PRIVATE_DIR"
python3 scripts/checkpoint.py diff "$PRIVATE_DIR"
python3 scripts/checkpoint.py accept "$PRIVATE_DIR" "$BASE" "$OBSERVATION"
```

- snapshot emits only sanitized data and its digest. Each map entry becomes SHA-256 of the compact UTF-8 JSON array [category, id, revision]. Sort resulting digests. Scalar hashes include their category. Phase and intent remain visible.
- history reads the chain of accepted records. diff returns the prior base, observation digest and changes. Neither advances history. Exit 0 for unchanged, 1 for changes or missing baseline, 2 for invalid data, storage or history. Stop on any nonzero result. Repeated changes remain visible.
- Compare IDs privately, reconcile edits, confirm permissions and renew approval for changed scope. Only then explicitly accept with the exact base and observation returned by diff. Use base none only for a confirmed first record. Never initialize over lost history. Re-observe before acceptance. Concurrent changes reject stale acceptance. A different target needs its own directory. Evidence of a missing or truncated record versus the last known receipt requires recovery, even if local validation passes.
- Keep the new base digest in a separate private handoff receipt. The chain detects accidental corruption, not malicious rewriting. Save phase, verified actions, open issues and next action separately without credentials. Before each write check live preconditions again.

## Without scripts

In a private session record the same normalized categories and approved phase using opaque references. Re-read the target and compare each category with the last explicitly confirmed record. Keep proposed and accepted records separate. If evidence cannot be compared, report BLOCKED and perform only independent read-only work. Never treat a fresh observation as accepted automatically.

