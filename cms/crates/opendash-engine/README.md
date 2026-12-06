# OpenDash Engine (`opendash-engine`)

Core runtime engine crate containing SQLite storage (`src/storage/`), plugin Wasm/JS worker isolation (`src/plugin/`), theme/page/media systems, authentication, backup/restore, i18n/l10n registries, and `AppState` (`src/state.rs`).

Re-exports `document` and `template_sec` from [`opendash-template-sec`](../opendash-template-sec/README.md) while keeping HTTP routers, Axum middleware, CLI commands, and MCP stdio transport cleanly isolated inside [`opendash-server`](../opendash-server/README.md).
