# Offline theme demo packages

Use a local copy of the author site and a separate empty destination. Stop each server before operating on it. Back up the destination. Install and activate the matching theme and enable Commerce first if the sample includes products. No command installs a theme, enables a provider or sends data to a server.

Prepare a private directory containing only the selected public Blueprint as `blueprint.json` and its relative image files under `assets/`. See the [V1 contract](../designs/theme-demo-package-master-plan.md#package-format). Use published content, explicit sample stock, active forms, logical references and public non-translatable options only. Check rights to redistribute images and inspect literal URLs and HTML manually. Exclude accounts, order history, real customer data, costs, tokens, settings and schema definitions.

```sh
opendash --site "$AUTHOR" theme demo export "$DEMO" --target index --target single:type:product --target part:header --json
opendash --site "$DESTINATION" theme demo preview "$DEMO" --json
opendash --site "$DESTINATION" theme demo apply "$DEMO" --expect "$DIGEST" --json
```

Use one `--target` per compatible saved layout (up to 64). Omit every target for content only. Export writes layouts.json for the explicit selection and creates demo.json without overwriting an existing manifest. Preview the destination, inspect counts and warnings and copy the returned digest into DIGEST. The digest is specific to this site, theme, inputs and dependencies. Preview again after changes. A conflict requires a clean destination or a new selection. Do not retry with upsert. The standalone Blueprint limit remains 64 images.

Groups close before 64 files or 48 MiB would be exceeded. Every declaration counts against 512 files and 192 MiB, including aliases. Each local PNG, JPEG or WebP is limited to 8 MiB. Aliases need matching metadata. Inspect the batch counts and any cleanup_error on failure. If the command was interrupted or cleanup is incomplete, keep the server stopped, inspect the backup and verify the database and uploads before retrying. There is no crash recovery or automatic uninstall.

After success reopen the imported documents, check menus, gallery order, product links and form configuration. Publication times, sales and automatic sorting can differ. This procedure does not publish a package or deploy to Panel.
