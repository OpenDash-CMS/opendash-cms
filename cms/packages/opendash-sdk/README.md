# `@opendash/sdk`

TypeScript definitions, offline Node.js test harness (`createTestHost`), and AssemblyScript guest SDK (`@opendash/sdk/as/opendash`) for OpenDash CMS plugins and themes.

## Usage

### Offline JS Plugin Testing

```js
import { createTestHost } from "@opendash/sdk/test-harness";

const host = createTestHost({ kv: { count: 1 } });
host.loadModule((od) => {
  od.onCron("sync", async () => {
    const n = Number(od.kv.get("count") ?? 0);
    od.kv.set("count", n + 1);
    od.log.info("synced");
    return { count: n + 1 };
  });
});

const res = await host.runCron("sync");
// res => { ok: true, value: { count: 2 } }
```
