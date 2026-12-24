# Release rights review

This directory holds the technical licensing inventory and distribution records accompanying the repository's shipped terms (`LICENSE` GPLv2+ for original Core, `LICENSES/GPL-3.0.txt` GPLv3 for the combined executable, and `MIT OR Apache-2.0` for `opendash-plugin-sdk`). See the [technical inventory](../../verification/open-source-foundation-v1/README.md), [`NOTICE`](../../../NOTICE), and [`THIRD_PARTY_NOTICES.txt`](../../../THIRD_PARTY_NOTICES.txt) for scope. Do not infer broader rights than those stated in each component's license file or external theme/plugin package manifest.

## Reproduce the review

From a clean checkout, run the following commands with Python 3.11 or later. Use a private directory outside the repository for evidence.

~~~sh
python3 cms/scripts/license_inputs.py "$PRIVATE/vendor" > "$PRIVATE/inventory.json"
python3 cms/scripts/audit_licenses.py --check --policy docs/operations/licensing/policy.json --receipt "$PRIVATE/receipt.json"
~~~

The first command verifies each Cargo and npm archive against the lock before reading notices. npm uses SHA-512 integrity and Cargo uses SHA-256. An archive without a matching filename requires manual review of headers and upstream terms. Even a full set of filenames does not establish compatibility. The second command compares exact input identities and requires an external receipt. Exit 1 indicates drift or pending review. Exit 2 indicates invalid evidence or an I/O error.

## Record decisions

Keep private records outside Git. For each item record origin, author or rights holder, evidence reference, file and hash, declared terms, chosen terms, modifications, attribution text, preferred source, applicable targets and reviewer. Check every AND clause and exception. For example, preserve ISC alongside Apache for ring, choose Apache for self_cell 1.3.0 and retain CDLA terms for root data. Inspect the vendored code, generated JavaScript and native libraries individually. Review the separate font and icon notices and modified font names. Never infer GPL terms for third-party assets, independent packages or user content.

The project owner confirmed authorship of the original work and distribution rights for the twelve original media files. See the [technical review](review.md). Technical decisions cover the recorded inputs. Only the owner can approve the final tree. Keep private confirmations outside Git.

The owner reviews the final local tree before publishing a tagged release and its `SOURCE.md` / notice bundle. An external JSON receipt captures the commit, tree, policy digest (`policy.json`) and owner review reference; store that receipt in a protected environment controlled by the release owner. Recheck the tree and dependency notices on every release SHA.

Keep prior terms, public source and signed ZIPs intact. For each earlier tag, investigate missing material separately, retain the matching source and add corrective information only after confirmation. Never edit existing package bytes. See [the package inventory](../../verification/open-source-foundation-v1/packages.tsv).

## Private preparation and packaging

The reference texts in texts/ come from [SPDX license-list-data](https://github.com/spdx/license-list-data/tree/main/text). They are review inputs. Prepare a private overlay with the command below. Never copy REVIEW-ONLY.md into a distribution.

~~~sh
python3 cms/scripts/prepare_license_review.py --out "$PRIVATE/proposal" --cache "$PRIVATE/vendor"
~~~

Review each exception, missing file, source attribution, bundled native component, image and exact SDK copyright before updating notices or shipping a release bundle. Supply any missing notices and preferred sources. The automatic collection is deliberately overinclusive. A reviewer must resolve license choices and remove irrelevant material. A full review also covers paths outside the main source package. Use an approved clean tree and separately approve its release commit. The public distribution job requires a fresh protected OPENDASH_RELEASE_RIGHTS receipt for that commit and all review categories cleared. External theme and plugin packages retain their own declared licenses.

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
