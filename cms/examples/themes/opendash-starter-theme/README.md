# OpenDash Starter Theme

Theme Format V1 (`opendash-starter-theme` 1.0.0). The built-in fallback Starter is a different package. Installing this package never imports demo data.

From the repository root, use the built `opendash check theme cms/examples/themes/opendash-starter-theme` and `opendash pack theme cms/examples/themes/opendash-starter-theme --out /absolute/path/starter.zip`. Install the ZIP in Appearance → Themes and activate explicitly. Dev mount: `opendash serve --dev-theme cms/examples/themes/opendash-starter-theme` on an isolated site and a port other than 18766.

Configure primary/footer menus and public theme options in Studio. Missing optional links, term references and media are omitted. The blog, topics directory, article tools and introduction page follow the approved design spec. Demo content is supplied separately in `cms/fixtures/starter-blog/`.

No newsletter, comments, analytics, subscriber counts, RSS, reader login, MDX or server functions are included. Bookmarks are browser-local. Keep live-main updates under Owner control. See [ASSETS.md](ASSETS.md) for font and image provenance.
