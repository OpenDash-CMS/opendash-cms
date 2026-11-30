# Starter blog fixture

Versioned Vietnamese content for `opendash-starter-theme`: 24 published posts, two drafts, three pages, six categories (one child), ten tags, twelve local images and one contact form. SMTP remains disabled.

From the repository root, after building the native binary:

```sh
python3 cms/scripts/starter-blog-demo.py seed --run-name first-demo
python3 cms/scripts/starter-blog-demo.py inspect --run-name first-demo
python3 cms/scripts/starter-blog-demo.py serve --run-name first-demo --port 18767
```

Only `runtime/starter-blog/<run-name>` is accepted. Seed refuses existing paths and symlinks. A failed seed preserves its partial root and private receipt; use a new name after diagnosing. There is no reset or force option. Credentials are generated per run and stored in `seed-meta.json` with mode 0600; do not publish that file or the database.

The blueprint applies only basic site metadata. All media, entries, taxonomy assignments, publication, forms, menus and theme options are written using authenticated CMS APIs. Stages are recorded honestly; activation and content writes do not form one transaction.

`inspect` exposes counts, logical routes and the corpus hash, never credentials. Compare hashes/counts from two fresh runs for deterministic content; IDs, password hashes and timestamps vary.

Port 18766 and live-main are Owner-managed; see [live-main runbook](../../../docs/operations/live-main-demo.md).
