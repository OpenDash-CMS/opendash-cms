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

## Private preparation and packaging

The reference texts in texts/ come from [SPDX license-list-data](https://github.com/spdx/license-list-data/tree/main/text). They are review inputs. Prepare a private overlay with the command below. Never copy REVIEW-ONLY.md into a distribution.

~~~sh
python3 cms/scripts/prepare_license_review.py --out "$PRIVATE/proposal" --cache "$PRIVATE/vendor"
~~~

Review each exception, missing file, source attribution, bundled native component, image and exact SDK copyright before applying the proposed files locally. Supply any missing notices and preferred sources. The automatic collection is deliberately overinclusive. A reviewer must resolve license choices and remove irrelevant material. A full review also covers paths outside the main source package. Use an approved clean tree and separately approve its release commit. The public distribution job requires a fresh protected OPENDASH_RELEASE_RIGHTS receipt for that commit and all review categories cleared.

Generate a local archive outside a clean checkout with the following commands. A local preview includes a warning instead of a grant.

~~~sh
export OPENDASH_VENDOR_CACHE="$PRIVATE/vendor"
python3 cms/scripts/release_licenses.py source --tag "$TAG" --out "$PRIVATE/source"
python3 cms/scripts/release_licenses.py stage --preview --source "$PRIVATE/source/opendash-source-$TAG.tar.gz" --bundle "$BUNDLE"
python3 cms/scripts/release_licenses.py verify --preview --source "$PRIVATE/source/opendash-source-$TAG.tar.gz" --bundle "$BUNDLE"
~~~

The source contains pinned dependency archives indexed under vendor/. Omitted test-only data includes the SQLite migration fixture and the SMTP test module containing a private test key. Use the full matching checkout for those tests. The release build consumes the extracted source without Git. Supply OPENDASH_SOURCE_TAG and OPENDASH_SOURCE_SHA from the reviewed tag, OPENDASH_SOURCE_ARCHIVE as an absolute path and OPENDASH_SOURCE_DIGEST from an independent checksum. Set OPENDASH_VENDOR_CACHE to the extracted vendor directory. Build tools may fetch their own pinned dependencies unless their caches are prefilled.

Retry only the failed publication job against the saved reviewed-release artifact. Never rerun staging to reconstruct missing receipts. Check both public pointers and all tagged assets. For a partial promotion, freeze feed and website sync, reconcile the release ID and image digest with the receipt, and resume only the missing step. If recovery requires moving a pointer back, require explicit owner approval, verify both pointers immediately before writing and preserve source, old and new tags and all archive bytes. An unexpected value or missing evidence requires a new review.

## Reviewing individual dependencies

Join each key in `rights.json` across `inputs` (origin and lockfile digest), `records` (review and target scope) and the [archive inventory](../../verification/open-source-foundation-v1/archive-inventory.json) (archive and notice paths). The notice index hashes the sorted JSON map of paths to digests. Target membership describes the recorded dependency graph. An Admin development dependency can still contribute bytes to generated JavaScript. Review the built output before classifying its role.

Each decision needs an evidence reference, reviewer role, component role and preferred source. Record selected terms for clearance or a reason for exclusion. A match between downloaded bytes and the lockfile alone leaves the decision pending. Rebuild and review the target tables when dependencies, targets or build settings change.
