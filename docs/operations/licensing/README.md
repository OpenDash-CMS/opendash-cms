# Release rights review

The policy records proposed distribution terms. It does not grant a license. See the [technical inventory](../../verification/open-source-foundation-v1/README.md) for scope. Do not infer permission from a public Git repository, author name or package description.

## Reproduce the review

From a clean checkout, run the following commands with Python 3.11 or later. Use a private directory outside the repository for evidence.

~~~sh
python3 cms/scripts/license_inputs.py "$PRIVATE/vendor" > "$PRIVATE/inventory.json"
python3 cms/scripts/audit_licenses.py --check --policy docs/operations/licensing/policy.json --receipt "$PRIVATE/receipt.json"
~~~

The first command verifies each Cargo and npm archive against the lock before reading notices. npm uses SHA-512 integrity and Cargo uses SHA-256. An archive without a matching filename requires manual review of headers and upstream terms. Even a full set of filenames does not establish compatibility. The second command compares exact input identities and requires an external receipt. Exit 1 indicates drift or pending review. Exit 2 indicates invalid evidence or an I/O error.

## Record decisions

Keep private records outside Git. For each item record origin, author or rights holder, evidence reference, file and hash, declared terms, chosen terms, modifications, attribution text, preferred source, applicable targets and reviewer. Check every AND clause and exception. For example, preserve ISC alongside Apache for ring, choose Apache for self_cell 1.3.0 and retain CDLA terms for root data. Inspect the vendored code, generated JavaScript and native libraries individually. Review the separate font and icon notices and modified font names. Never infer GPL terms for third-party assets, independent packages or user content.

The owner confirmed original work on 2026-12-23. Verify third-party contributions and media individually. The plugin SDK has its own declaration. Keep evidence for the two historical GitHub identities separate from claims about code ownership. Only mark a review area cleared after the responsible reviewer signs its complete inventory. Use an opaque evidence reference and reviewer role in rights.json. Never commit personal attestations. Review diffs in policy, lock inputs and notices before every update.

The owner reviews the final local tree before any public grant. The external JSON receipt contains commit, tree, policy (SHA-256 of policy.json) and owner_review (private decision reference). Store that receipt in a protected environment controlled by the release owner. It is a binding to reviewed bytes, not an identity signature. Recheck on every merge or release SHA. An approval for a different tree is unusable.

Keep prior terms, public source and signed ZIPs intact. For each earlier tag, investigate missing material separately, retain the matching source and add corrective information only after confirmation. Never edit existing package bytes. See [the package inventory](../../verification/open-source-foundation-v1/packages.tsv).
