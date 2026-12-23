# Review of the licensing candidate

The owner confirmed sole authorship of the original contributions and permission to distribute the twelve original media files under the proposed terms. Personal attestations stay outside Git. The [asset list](assets.json) records exact paths and digests. The [policy](policy.json) describes the intended terms. This review grants no rights.

## Scope

In [rights.json](rights.json), a cleared dependency records a technical review of the indicated license choice and source evidence. It does not sign the release, claim ownership or certify legal compliance. The owner must review the exact candidate tree separately. The role column describes handling for this inventory. Build inputs include locked alternatives that may be absent from a particular build. The source bundle conservatively preserves all 570 inputs, including optional and development dependencies.

## Vendor

The [archive index](../../verification/open-source-foundation-v1/archive-inventory.json) records original archive and notice hashes. We retained 864 notice files from 496 archives and reviewed the 74 remaining inputs as follows.

| Count | Evidence and selection |
| ---: | --- |
| 52 | Platform builds use the matching esbuild or Rollup package notice and pinned upstream source, including nested notices. |
| 19 | Rust packages use MIT text from their exact Cargo VCS revisions. Identical files share a digest in the [supplement](supplement.json). |
| 1 | bech32 0.9.1 carries MIT in the first 19 lines of src/lib.rs. |
| 1 | r-efi 6.0.0 includes the license options in AUTHORS. We chose MIT. |
| 1 | io_tee 0.1.1 offers the Apache option in README.md. We include that declaration and the full Apache text. |

Six SQLx packages carry relative pointers. The root sqlx 0.9.0 package provides the full text at the same source commit. Legacy slash declarations were checked against the accompanying license files. Combined requirements retain both terms, including Unicode data and ISC. We chose Apache for self_cell 1.3.0. See the [Apache compatibility guidance](https://www.apache.org/licenses/GPL-compatibility.html).

## Native

libwebp-sys declares MIT for the Rust bindings in Cargo.toml.orig. The supplement identifies the upstream authors and supplies MIT terms without inventing a copyright year. The bundled Google library retains COPYING and PATENTS. Preserve libsqlite3-sys notices, SQLite source headers, ring's BoringSSL, fiat, other-bits and polyfill files, and MiniJinja's vendored self_cell terms. The source archives retain original files. Verify actual native build outputs and toolchain runtime linkage for each release target before distribution.

## Data

Keep webpki-roots under CDLA-Permissive-2.0 and ICU data under Unicode-3.0. caniuse-lite is build data under CC-BY-4.0. Preserve its attribution, source link and conditions. The three renamed OFL subsets are OpenDash Sans, Display and Mono. Their character maps were checked against the pinned Inter, Space Grotesk and JetBrains Mono originals. The supplement includes those originals and the Lucide source package. Lucide and Feather retain their respective ISC and MIT notices.

## Generated

The TinyMCE 8.11.1 npm license offers GPL version 2 or later. Use its GPL option and retain notices. The source supplement includes the editor source tagged 8.11.1, lightningcss 1.30.2 under MPL-2.0, Rollup, esbuild and caniuse-lite at pinned revisions. Keep the editable Admin source, locks and build scripts with the corresponding release. The generator includes third-party notices independently of whether a given module survived bundling.

## Image

[Distroless evidence](distroless.json) records the pinned nonroot index, both platform manifests, ordered layers, Debian copyright files, common licenses and package metadata. Reviewed architectures are amd64 and arm64. The final image inherits those files. Alpine is a preparation stage only. A new base index requires a new review. These records do not identify a final release image.

## Source

The proposed grant covers original Core work and documentation. Keep the SDK under MIT OR Apache-2.0. The proposed combined executable uses GPLv3. The notices and source supplement ship with the candidate. The owner must approve the tree, base commit, exceptions and policy digest before the grant can be pushed. A change to any path invalidates that approval. Existing releases and external theme and plugin packages retain their own terms.
