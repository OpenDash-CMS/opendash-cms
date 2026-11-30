## admin-ops-contact-settings-plugins-ux.md

- Minor: the live CPT preview deliberately marks inherited Theme/Plugin provider prefixes as unresolved when the current DTO does not expose the provider default. System and Custom previews remain deterministic; canonical paths are still server-owned. This avoids incorrectly reusing a removed site override.
- Minor: filesystem-discovered folders with no installed DB record (`cas_version=0`) still show an Uninstall action, whose confirmation requests reload without mutation. Existing folder source deletion remains explicit through `delete_files=true`.

## S06 follow-up (2026-11-30)

Hai Minor ở snapshot PR #642 bên trên đã được xử lý trong feature source `9d669e9f`: read-only provider base tách khỏi site override và điều kiện CAS nguyên dương cho Uninstall. [Biên bản kiểm chứng](../../docs/verification/2026-11-30-package4-ux-followups.md): native/Node/Chrome PASS; Owner đã chốt, follow-up Verified sau [PR #644](https://github.com/thientran2359/opendash-cms/pull/644) (`9a6e2d9f`). Đây là scoped reconciliation sau review độc lập, không phải một lượt Goldfish toàn bộ Gói 4 mới.
