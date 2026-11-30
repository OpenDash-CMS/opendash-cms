## admin-ops-contact-settings-plugins-ux.md

- Minor: the live CPT preview deliberately marks inherited Theme/Plugin provider prefixes as unresolved when the current DTO does not expose the provider default. System and Custom previews remain deterministic; canonical paths are still server-owned. This avoids incorrectly reusing a removed site override.
- Minor: filesystem-discovered folders with no installed DB record (`cas_version=0`) still show an Uninstall action, whose confirmation requests reload without mutation. Existing folder source deletion remains explicit through `delete_files=true`.
