import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
import { fileURLToPath } from 'node:url';

async function load(path) {
  const result = await build({ entryPoints: [fileURLToPath(new URL(path, import.meta.url))],
    bundle: true, write: false, platform: 'node', format: 'esm' });
  return import('data:text/javascript;base64,' + Buffer.from(result.outputFiles[0].text).toString('base64'));
}
const {patchStyleTokens: patch, readStyleTokens: read, binding, changeKey, normalized, lowContrast} =
  await load('../src/studio/commerceStyleTokens.ts');
const source = '{"theme_id":"one","design_tokens":{"colors":{"ink":"#112233","primary_text":"#FFEEDD"},"radii":{"card":"0","button":"2rem"}},"other": [ 123456789123456789, "café\\"}",1e8 ]}\n';
test('only edit canonical keys, preserving source spans and aliases', () => {
  const {tokens} = read(source);
  assert.equal(binding(tokens,'text').fallback, '#112233');
  assert.equal(patch(source, {text:null,button:'2px', card:'0px'}),source.replace('2rem','2px'));
  assert.equal(patch(source, {card:'0px',text:null}),source);
  const next = patch(source, {'primary-text':'#abcdef',text:'#112233',primary:'#222222',button:'0'});
  assert.ok(next.endsWith(source.slice(source.indexOf('"other"'))));
  assert.deepEqual(read(next).tokens.colors, {...tokens.colors,'primary-text':'#ABCDEF',text:'#112233',primary:'#222222'});
  assert.equal(read(next).tokens.radii.button,'0px');
  assert.deepEqual(read(patch(next, {text:null,'primary-text':null,primary:null})).tokens.colors, tokens.colors);
  assert.deepEqual(changeKey(tokens,{card:'5px',primary:'#ABCDEF'},'card','0px'),{primary:'#ABCDEF'});
});
test('null, missing groups, escaped keys and contiguous deletions', () => {
  for (const input of ['{"theme_id":"a"}','{"theme_id":"a","design_tokens":null}','{"theme_id":"a","design_tokens":{}}']) {
    assert.equal(patch(input,{primary:null}),input);
    const result=patch(input,{primary:'#abcdef',card:'48px'});
    assert.deepEqual(read(result).tokens,{colors:{primary:'#ABCDEF'},radii:{card:'48px'}});
  }
  const s = '{"theme_id":"x","design_tokens":{"colors":{"prim\\u0061ry":"#aaaaaa", "surface":"#bbbbbb", "text":"#cccccc"}}}';
  assert.equal(patch(s,{primary:'#AAAAAA'}),s);
  assert.deepEqual(read(patch(s,{primary:null,surface:null,text:null})).tokens.colors,{});
});
test('invalid input, nested duplicates, depth and token budget', () => {
  for (const input of ['{}','{"theme_id":"a","design_tokens":{"colors":[]}}','{"theme_id":"a","arr":[{"x":0,"\\u0078":1}]}',
    '{"theme_id":"a","x":'+'['.repeat(64)+'1'+']'.repeat(64)+'}']) assert.throws(()=>read(input));
  for (const value of ['1em','01px','49px','-1px','10.5px','']) assert.throws(()=>patch(source,{card:value}));
  for (const value of ['#123','red','var(--x)','url(x)']) assert.equal(normalized('primary',value),undefined);
  const many = JSON.stringify({theme_id:'a',design_tokens:{colors:Object.fromEntries(Array.from({length:999},(_,i)=>['k'+i,'red']))}});
  assert.equal(read(patch(many,{card:'1px'})).count,1000);
  assert.throws(()=>patch(many,{card:'1px',primary:'#abcdef'}),RangeError);
  assert.equal(lowContrast('#000000','#FFFFFF'),false);
  assert.equal(lowContrast('#DDDDDD','#FFFFFF'),true);
});

test('global style drafts stay separate from localized layouts and stale sessions', async () => {
  const {EditorDraftStore} = await load('../src/features/editor/EditorDraftStore.ts');
  const store = new EditorDraftStore();
  const draft = {original: source, etag:'"v1"', draft:'{"button":"10px"}'};
  const epoch = store.getSessionEpoch();
  store.retainStyles('owner1:one:theme.json',draft,epoch);
  store.retainCommerce({...draft, owner:'owner1',theme:'one',locale:'vi',path:'cart.json'},epoch);
  store.clearLayout();
  assert.equal(store.restoreStyles('owner1:one:theme.json',epoch).draft,draft.draft);
  assert.equal(store.restoreStyles('owner2:one:theme.json',epoch),undefined);
  store.quarantineAll();
  assert.equal(store.restoreStyles('owner1:one:theme.json',epoch),undefined);
  store.retainStyles('owner1:one:theme.json',{...draft,draft:'stale'},epoch);
  const next = store.getSessionEpoch();
  assert.equal(store.restoreStyles('owner1:one:theme.json',next).draft,draft.draft);
  store.clear();
  assert.equal(store.restoreStyles('owner1:one:theme.json',store.getSessionEpoch()),undefined);
});
