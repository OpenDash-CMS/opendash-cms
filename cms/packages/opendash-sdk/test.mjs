import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createTestHost } from "./test-harness.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));

// 1. Top-level Host Op forbidden, but escapeHtml/escapeAttr allowed
{
  const host = createTestHost();
  assert.throws(
    () =>
      host.loadModule((od) => {
        od.kv.get("forbidden");
      }),
    /top_level_host_call_forbidden/
  );
  host.loadModule((od) => {
    assert.equal(od.escapeHtml("<a>"), "&lt;a&gt;");
    assert.equal(od.escapeAttr("`x`"), "&#96;x&#96;");
  });
}

// 2. Async/await cron, kv.get null on miss, kv.set/log return undefined
{
  const host = createTestHost({ kv: { count: 2 } });
  host.loadModule((od) => {
    od.onCron("sync", async () => {
      assert.equal(od.kv.get("missing"), null);
      const cur = Number(od.kv.get("count"));
      assert.equal(od.kv.set("count", cur + 3), undefined);
      assert.equal(od.log.info("cron ran"), undefined);
      return { total: od.kv.get("count") };
    });
  });
  const res = await host.runCron("sync");
  assert.deepEqual(res, { ok: true, value: { total: 5 } });
  assert.deepEqual(host.state.logs, [{ level: "info", message: "cron ran" }]);
}

// 3. content/before_save veto short-circuit & route/action/filter dispatch
{
  const host = createTestHost({
    httpHandler: (req) => ({ status: 201, body: `ok:${req.method}` }),
  });
  let secondHookCalled = false;
  host.loadModule((od) => {
    od.on("content/before_save", () => ({ decision: "veto", code: "invalid", message: "bad" }));
    od.on("content/before_save", () => {
      secondHookCalled = true;
      return { decision: "allow" };
    });
    od.addAction("ping", (env) => {
      const r = od.http.request({ method: "POST", url: "https://example.com/hook" });
      return { status: r.status, body: r.body, id: env.payload.id };
    });
    od.addRoute("hello", () => ({ status: 200, body: "hi" }));
    od.addFilter("filter:seo/head", () => ({ title: "Custom" }));
  });

  const vetoRes = await host.dispatch({ kind: "hook", event: "content/before_save" });
  assert.equal(vetoRes.value.decision, "veto");
  assert.equal(secondHookCalled, false);

  const actRes = await host.runAction("ping", { id: 7 });
  assert.deepEqual(actRes, { ok: true, value: { status: 201, body: "ok:POST", id: 7 } });

  const routeRes = await host.runRoute("hello");
  assert.deepEqual(routeRes, { ok: true, value: { status: 200, body: "hi" } });

  const filterRes = await host.dispatch({ kind: "filter", event: "filter:seo/head" });
  assert.deepEqual(filterRes, { ok: true, value: { title: "Custom" } });
}

// 4. Parity check: as/opendash.ts and index.d.ts match cms/sdk/ canonical files
{
  const pkgAs = fs.readFileSync(path.join(__dirname, "as/opendash.ts"), "utf8");
  const srcAs = fs.readFileSync(path.resolve(__dirname, "../../sdk/as/opendash.ts"), "utf8");
  assert.equal(pkgAs, srcAs, "as/opendash.ts must stay in sync with cms/sdk/as/opendash.ts");

  const pkgDts = fs.readFileSync(path.join(__dirname, "index.d.ts"), "utf8");
  const srcDts = fs.readFileSync(path.resolve(__dirname, "../../sdk/js/opendash.d.ts"), "utf8");
  assert.equal(pkgDts, srcDts, "index.d.ts must stay in sync with cms/sdk/js/opendash.d.ts");
}

console.log("PASS @opendash/sdk offline test harness (4/4)");
