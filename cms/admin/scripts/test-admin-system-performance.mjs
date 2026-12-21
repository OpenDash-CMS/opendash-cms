import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';

const { outputFiles: [file] } = await build({
  entryPoints: [fileURLToPath(new URL('../src/api/updates.ts', import.meta.url))],
  bundle: true, format: 'esm', write: false,
  plugins: [{ name: 'api-fixture', setup(b) {
    b.onResolve({ filter: /(client\.ts|i18n\/index\.tsx)$/ }, args => ({ path: args.path, namespace: 'fixture' }));
    b.onLoad({ filter: /.*/, namespace: 'fixture' }, () => ({
      contents: 'export const __=x=>x;export const requestJson=async()=>globalThis.responseData;'
    }));
  }}],
});
const { getUpdatesStatus, updateCount } = await import('data:text/javascript;base64,' + Buffer.from(file.contents).toString('base64'));
test('unknown or missing inventory never exposes packages or preferences', async () => {
  for (const inventory_status of [undefined, 'unavailable', 'unknown']) {
    globalThis.responseData = { inventory_status, feed_status: 'fresh', policy_guard:{}, policy:{auto_update_packages:['plugin:absent']}, packages:[{name:'absent'}] };
    const result = await getUpdatesStatus();
    assert.deepEqual(result.packages, []);
    assert.deepEqual(result.policy.auto_update_packages, []);
    assert.equal(result.policy_guard, null);
  }
});
test('count only fresh packages and independent core', () => {
  const row={inventory_status:'ready', feed_status:'fresh', package_updates_count:2,core_update_available:false};
  assert.equal(updateCount(row),2);
  assert.equal(updateCount({...row,core_update_available:true}),3);
  assert.equal(updateCount({...row,feed_status:'stale'}),0);
  assert.equal(updateCount({...row,inventory_status:'unavailable',core_update_available:true}),1);
});
