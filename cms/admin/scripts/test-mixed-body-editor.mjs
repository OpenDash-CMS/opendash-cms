import assert from 'node:assert/strict';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
const { outputFiles: [{ text }] } = await build({
  entryPoints: [fileURLToPath(new URL('../src/features/editor/mixedBodyCodec.ts', import.meta.url))],
  bundle: true, write: false, platform: 'node', format: 'esm', target: 'es2022',
});
const codec = await import('data:text/javascript;base64,' + Buffer.from(text).toString('base64'));
if (process.argv[2] === '--browser-bundle') {
  await build({ stdin: { contents: "export * from './mixedBodyCodec.ts'; export * from './bodyPreview.ts'; export * from './mixedBodyProjection.ts'; export * from './mixedBodyHtml.ts';", resolveDir: fileURLToPath(new URL('../src/features/editor/', import.meta.url)), loader: 'ts' },
    bundle: true, platform: 'browser', format: 'iife', globalName: 'MixedBodyFixture', outfile: process.argv[3] });
  process.exit(0);
}
const textNode = (id, html) => `<!-- od:core/text {"id":"${id}","props":{"align":{"desktop":"left","mobile":"center"}}} -->\r\n${html}\r\n<!-- /od:core/text -->`;
const nested = html => `before<!-- od:core/section {"id":"section-one","props":{"bg_color":"blue"}} --><!-- od:core/row {"id":"row-one"} --><!-- od:core/column {"id":"column-one"} -->${html}<!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->after`;
test('mixed spans retain exact original source, hierarchy, Unicode and JSON values', () => {
  const source = nested(textNode('text-one', '<p>Tiếng Việt 😀 &amp; HTML</p>'));
  const parsed = codec.parseMixedBody(source);
  assert.equal(parsed.diagnostic, null);
  assert.equal(parsed.source, source);
  assert.equal(parsed.spans.map(s => source.slice(s.start, s.end)).join(''), source);
  const section = parsed.spans[1]; const row = section.children[0]; const col = row.children[0]; const leaf = col.children[0];
  assert.equal(leaf.payload.id, 'text-one');
  assert.equal(source.slice(leaf.inner.start, leaf.inner.end), '<p>Tiếng Việt 😀 &amp; HTML</p>');
  assert.deepEqual(leaf.payload.props.align, { desktop: 'left', mobile: 'center' });
});
test('self-closing JSON Text and unknown blocks retain props and metadata', () => {
  const source = '<!-- od:vendor/widget {"id":"widget-one","props":{"content":"opaque"},"meta":{"name":"custom"}} /-->';
  const parsed = codec.parseMixedBody(source);
  assert.equal(parsed.diagnostic, null);
  assert.deepEqual(codec.blockNode(parsed.spans[0]).meta, { name: 'custom' });
  assert.equal(parsed.spans[0].end, source.length);
});
test('duplicate identities, malformed JSON and broken nesting preserve opaque source', () => {
  for (const source of [textNode('same-id', 'a') + textNode('same-id', 'b'), '<!-- od:core/text broken /-->', '<!-- od:core/row {"id":"row-one"} --><!-- /od:core/column -->']) {
    const parsed = codec.parseMixedBody(source);
    assert.ok(parsed.diagnostic); assert.equal(parsed.source, source);
    assert.equal(parsed.spans.map(s => source.slice(s.start, s.end)).join(''), source);
  }
});
test('comment JSON cannot inject a closing boundary', () => {
  const payload = { id: 'text-one', props: { content: '</div><!-- od:core/image {"id":"evil"} /--> ---' } };
  const encoded = codec.commentJson(payload);
  assert.ok(!encoded.includes('<') && !encoded.includes('>') && !encoded.includes('--'));
  assert.deepEqual(JSON.parse(encoded), payload);
});
test('bounded codec rejects oversized input', () => {
  assert.throws(() => codec.parseMixedBody('a'.repeat(codec.BLOCK_BODY_BYTES + 1)), /Body exceeds 8 MiB/);
});

test('pending rich text recovery is RAM-only and cleared on discard/quarantine', async () => {
  const bundled = await build({ entryPoints: [fileURLToPath(new URL('../src/features/editor/EditorDraftStore.ts', import.meta.url))], bundle: true, write: false, platform: 'node', format: 'esm', target: 'es2022' });
  const { EditorDraftStore } = await import('data:text/javascript;base64,' + Buffer.from(bundled.outputFiles[0].text).toString('base64'));
  const store = new EditorDraftStore();
  store.setPendingRichText('page:1', '{"source":"private draft"}');
  assert.ok(store.getPendingRichText('page:1'));
  assert.equal(store.hasAnyDirty(), true); assert.equal(store.hasDirtyKey('page:1'), true);
  store.delete('page:1'); assert.equal(store.getPendingRichText('page:1'), null); assert.equal(store.hasAnyDirty(), false);
  store.setPendingRichText('page:1', 'pending'); store.quarantineAll();
  assert.equal(store.getPendingRichText('page:1'), null);
  store.setPendingRichText('page:1', 'pending'); store.clear();
  assert.equal(store.getPendingRichText('page:1'), null);
});
test('nested error points at the offending marker and retains the entire suffix', () => {
  const source = nested('<!-- od:core/heading {"id": /-->') + '<p>After</p>';
  const parsed = codec.parseMixedBody(source);
  assert.equal(parsed.issue.code, 'Invalid block JSON.');
  assert.equal(parsed.issue.offset, source.indexOf('<!-- od:core/heading'));
  assert.ok(parsed.spans.at(-1).raw.endsWith('<p>After</p>'));
});
test('structural limits and exact nested closing errors', () => {
  const item = i => '<!-- od:core/stack {"id":"id-' + i + '"} -->';
  const end = '<!-- /od:core/stack -->';
  const tree = n => Array.from({length:n}, (_,i)=>item(i)).join('') + end.repeat(n);
  assert.equal(codec.parseMixedBody(tree(8)).diagnostic, null);
  assert.ok(codec.parseMixedBody(tree(9)).issue);
  const many = Array.from({length:512}, (_,i)=>item(i)+end).join('');
  assert.equal(codec.parseMixedBody(many).diagnostic, null);
  assert.ok(codec.parseMixedBody(many+item(512)+end).issue);
  const bad = item(1) + item(2) + '<!-- /od:core/row -->';
  const { issue } = codec.parseMixedBody(bad);
  assert.equal(issue.opening, item(1).length);
  assert.equal(issue.offset, item(1).length+item(2).length);
});

test('body recovery stays isolated until authorized, and a newer version is copy-only', async () => {
  const { outputFiles: [{ text: js }] } = await build({
    entryPoints: [fileURLToPath(new URL('../src/features/editor/EditorDraftStore.ts', import.meta.url))],
    bundle: true, write: false, platform: 'node', format: 'esm', target: 'es2022',
  });
  const { EditorDraftStore } = await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));
  const store = new EditorDraftStore();
  const key = 'page:29';
  const draft = { site: 'site', user: 1, version: 5, canonical: 'ok', raw: 'incomplete', copyOnly: false };
  const restore = (editable, version) => store.restoreAuthorizedDraft(key, 'site', 1,
    { effective_fields: { body: { editable, effective_status: 'active', definition: { type: 'richtext' } } } },
    2, { id: 29, version }, true, true);
  store.retainBody(key, draft, store.getSessionEpoch());
  assert.equal(store.readBody(key, 'another', 1), undefined);
  assert.equal(store.readBody(key, 'site', 2), undefined);
  store.quarantineAll();
  assert.equal(store.readBody(key, 'site', 1), undefined);
  restore(true, 6);
  assert.equal(store.readBody(key, 'site', 1).copyOnly, true);
  store.quarantineAll();
  restore(false, 6);
  assert.equal(store.readBody(key, 'site', 1), undefined);
  store.retainBody(key, draft, store.getSessionEpoch());
  store.clear();
  assert.equal(store.readBody(key, 'site', 1), undefined);
});

test('historical IDs remain readable when new imports use the stricter Core rules', async () => {
  const { readFile } = await import('node:fs/promises');
  const cases = JSON.parse(await readFile(new URL('../../contracts/blueprint-builder-cases.json', import.meta.url), 'utf8'));
  for (const { id, legacy, accept } of cases) {
    const open = () => codec.parseMixedBody(`<!-- od:core/heading ${JSON.stringify({ id })} /-->`);
    if (legacy || accept) assert.doesNotThrow(open, id);
    else assert.throws(open, undefined, id);
  }
});
