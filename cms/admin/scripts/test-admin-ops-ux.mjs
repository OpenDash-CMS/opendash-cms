/** Regression: plugin drafts preserve numeric JSON types and bounded data nodes. */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { transform } from 'esbuild';
const source=(await readFile(new URL('../src/features/plugins/declarativeSchema.ts',import.meta.url),'utf8')).replace(/import \{ __ \}[^;]+;/,"const __ = (s: string) => s;");
const {code}=await transform(source,{loader:'ts',format:'esm',target:'es2022'});
const {InMemoryDraftStore,validateDeclarativeSchemaV1}=await import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`);
const wrap=nodes=>({schema_version:1,plugin_id:'ops-test',screens:[{id:'main',title:'Main',nodes}]});
test('numeric drafts remain numbers and reject non-finite inputs',()=>{const store=new InMemoryDraftStore();store.setField('key','quantity',7);assert.deepEqual(store.get('key'),{quantity:7});assert.throws(()=>store.setField('key','quantity',NaN));});
test('tables carry typed rows and declared read action',()=>{const schema=wrap([{kind:'table',id:'records',columns:['title','count'],rows:[{title:'Example',count:3}],data_action:'read_items',page_size:20}]);assert.deepEqual(validateDeclarativeSchemaV1(schema).screens[0].nodes[0].rows,[{title:'Example',count:3}]);});
test('data nodes reject oversized row collections',()=>{ assert.throws(()=>validateDeclarativeSchemaV1(wrap([{kind:'list',id:'records',rows:Array.from({length:101},()=>({title:'Record'}))}]))); });
test('data nodes reject nested objects instead of rendering raw JSON',()=>{ assert.throws(()=>validateDeclarativeSchemaV1(wrap([{kind:'table',id:'records',rows:[{title:{html:'bad'}}]}]))); });
test('invalid collection shape and fractional page size rejected',()=>{assert.throws(()=>validateDeclarativeSchemaV1(wrap([{kind:'table',id:'bad',rows:'not-array'}])));assert.throws(()=>validateDeclarativeSchemaV1(wrap([{kind:'table',id:'bad',page_size:1.5}])));});
