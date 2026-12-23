# OpenDash CMS

[Tiếng Việt](README.vi.md) · [Live demo](https://playground.opendashcms.com/) · [Download](https://github.com/OpenDash-CMS/opendash-cms/releases/latest) · [Documentation](https://opendashcms.com/docs) · [Source](https://github.com/OpenDash-CMS/opendash-cms)

Build a blog, company website or online store on your own computer or server. OpenDash brings the visual editor, website server and admin dashboard together in one Rust executable. SQLite stores your content on your machine. You can start locally without an OpenDash account.

- Write posts, preview drafts, recover revisions and publish in multiple languages.
- Design pages in Studio, install themes and extend the site with plugins.
- Turn on commerce when you need products, orders and inventory.
- Configure guest page caching and image loading, then inspect what visitors receive.

![The Vietnamese admin dashboard showing page cache settings](docs/verification/performance-media/vi-cache-1440.png)

## Run your first site

1. Get the archive for your computer and **SHA256SUMS.txt** from the [same release](https://github.com/OpenDash-CMS/opendash-cms/releases/latest). Use Linux musl or macOS for x86_64 or arm64, or Windows x86_64.
2. Check the archive before opening it. Replace FILE with the archive name. Run `sha256sum FILE` on Linux, `shasum -a 256 FILE` on macOS or `Get-FileHash FILE -Algorithm SHA256` in PowerShell. Stop if the hash differs from its line in SHA256SUMS.txt.
3. Extract into a writable directory, open a terminal there and run the commands below. On Windows use `.\opendash.exe` in place of `./opendash`.

~~~sh
./opendash init ./my-site
./opendash serve --site ./my-site --open
~~~

Open [local admin](http://127.0.0.1:18766/admin/), create the first administrator, publish a page and visit [your site](http://127.0.0.1:18766/). Stop with Ctrl+C. Repeat only the serve command to use the same data. Keep the whole my-site folder separate from the executable when upgrading.

Prefer Docker? Download [compose.local.yml](https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/compose.local.yml) and run `docker compose -f compose.local.yml up -d`. Open [localhost](http://localhost:18766/admin/). For public hosting, configure HTTPS and verify an encrypted backup before upgrades. See [deployment and rollback](cms/deploy/QUICKSTART.md). Hosting and optional external services may cost money.

## Build and extend

For a clean checkout install Git, a native C/C++ toolchain, Rust via rustup and Node.js 22.16.0 with npm. From the repository root run the following commands.

~~~sh
npm --prefix cms/admin ci
npm --prefix cms/admin run build
cd cms
cargo build --locked --release -p opendash-server --bin opendash
~~~

The executable is in cms/target/release. Use the matching tag for older versions. For releases that include SOURCE.md, follow its commit, archive and checksum. [Developer guide](cms/README.md) · [Theme development](https://github.com/OpenDash-CMS/opendash-skills) · [Plugin SDK](cms/crates/opendash-plugin-sdk/README.md) · [Roadmap](docs/ROADMAP.md)

## Community and license

[Contribute](CONTRIBUTING.md) · [Community rules](CODE_OF_CONDUCT.md) · [Report a vulnerability privately](SECURITY.md) · [License review](docs/operations/licensing/README.md)

The source is publicly readable. The project is preparing GPL version 2 or later for original Core code and GPL version 3 for the combined executable. This proposal does not grant redistribution rights. Check the terms supplied with your version. The plugin SDK declares MIT OR Apache-2.0. Independent extensions, fonts and other third-party materials have separate terms. You retain control of your site data.
