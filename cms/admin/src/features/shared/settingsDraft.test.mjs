import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
const { outputFiles:[{text}] }=await build({entryPoints:[new URL('./settingsDraft.ts',import.meta.url).pathname],bundle:true,write:false,platform:'node',format:'esm'});
const { rebaseSettingsDraft }=await import(`data:text/javascript;base64,${Buffer.from(text).toString('base64')}`);
test('settings conflict rebase keeps edits and accepts concurrent changes to untouched fields',()=>{
 const merged=rebaseSettingsDraft({host:'old',port:587,enabled:false},{host:'edited',port:587,enabled:false},{host:'concurrent',port:465,enabled:true});
 assert.deepEqual(merged,{host:'edited',port:465,enabled:true});
});
test('plugin settings rebase preserves entered secret and clear markers without mutating snapshots',()=>{
 const base={note:'old',token:{configured:true},removed:'old'};
 const draft={note:'edited',token:'replacement-secret',removed:{clear:true}};
 const latest={note:'concurrent',token:{configured:true},removed:'new',new_key:7};
 assert.deepEqual(rebaseSettingsDraft(base,draft,latest),{...draft,new_key:7});
 assert.deepEqual(latest,{note:'concurrent',token:{configured:true},removed:'new',new_key:7});
});
const model=await build({entryPoints:[new URL('../settings/permalinkDraftPreviewModel.ts',import.meta.url).pathname],bundle:true,write:false,platform:'node',format:'esm'});
const {previewContentTypeBase}=await import(`data:text/javascript;base64,${Buffer.from(model.outputFiles[0].text).toString('base64')}`);
test('inherited CPT preview never reuses the removed site override',()=>{
 assert.equal(previewContentTypeBase('book','user',{}),'book');
 assert.equal(previewContentTypeBase('book','plugin',{}),null);
 assert.equal(previewContentTypeBase('book','plugin',{book:null}),'book');
 assert.equal(previewContentTypeBase('book','plugin',{book:'library'}),'library');
});
