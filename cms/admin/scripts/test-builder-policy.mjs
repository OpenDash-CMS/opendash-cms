import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const src = new URL('../src/builder/document/nodePolicy.ts', import.meta.url);
const { outputFiles: [out] } = await build({
  entryPoints: [fileURLToPath(src)], bundle: true, write: false, platform: 'node', format: 'esm',
});
const { allowsChange, policySource, setPolicy } = await import('data:text/javascript;base64,' + Buffer.from(out.text).toString('base64'));
const { before, cases } = JSON.parse(readFileSync(new URL('../../contracts/builder-policy-cases.json', import.meta.url)));
for (const item of cases) test(item.name, () => assert.equal(allowsChange(before, item.after), item.allowed));
test('a parent full lock wins over descendants without mutating the draft', () => {
  assert.equal(policySource(before.blocks, 'copy').id, 'section');
  const next = setPolicy(before, 'root', 'locked');
  assert.equal(policySource(next.blocks, 'fixed').id, 'root');
  assert.equal(allowsChange(before, next), false);
  assert.deepEqual(setPolicy(next, 'root', ''), before);
});
