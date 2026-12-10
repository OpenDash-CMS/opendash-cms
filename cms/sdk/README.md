# JavaScript Extension SDK (`cms/sdk/`)

## Overview

`cms/sdk/` contains the canonical TypeScript/JavaScript contract ([`js/opendash.d.ts`](js/opendash.d.ts)) for OpenDash CMS themes (`functions.js`) and plugins (`plugin.js`) running on `boa_engine = "=0.22.0"`, plus Rust WASM guest bindings in [`opendash-plugin-sdk`](../crates/opendash-plugin-sdk/src/lib.rs).

For npm distribution, type definitions, and the offline Node.js test harness (`createTestHost`), see [`cms/packages/opendash-sdk/`](../packages/opendash-sdk/README.md). *(The legacy AssemblyScript SDK `cms/sdk/as/` and `sample-plugin` were retired in `legacy-m5-m8-cleanup`.)*

## Interface

- [`js/opendash.d.ts`](js/opendash.d.ts) — Type contract for `globalThis.od.*`, `PluginEnvelopeV2`, `od.addAction`, `od.addRoute`, `od.on`, `od.addFilter`, `od.onCron`, `od.onJob`, `od.kv`, `od.db`, `od.content`, `od.taxonomy`, `od.media`, `od.site`, `od.settings`, `od.secret`, `od.customer`, `od.commerce`, `od.mail`, `od.http`, `od.i18n`, `od.log`, and `od.escape*`.
- [`cms/crates/opendash-plugin-sdk`](../crates/opendash-plugin-sdk/README.md) — Rust WebAssembly Guest SDK implementing `opendash_v1` ABI v1/v1.1 and `MockHost` for `plugin.wasm`.

## Verification

```bash
node cms/packages/opendash-sdk/test.mjs
cargo test --manifest-path cms/Cargo.toml --locked -p opendash-plugin-sdk
```
