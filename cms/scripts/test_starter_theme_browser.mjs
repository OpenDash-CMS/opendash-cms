import test from 'node:test';
import assert from 'node:assert/strict';
import { buildHeadingIds, codeText } from '../examples/themes/opendash-starter-theme/assets/reader-tools.mjs';
import { bookmarkTarget, bookmarkPath, readBookmarks, toggleBookmark, colorPreference } from '../examples/themes/opendash-starter-theme/assets/preferences.mjs';

const memory = (initial = null) => ({value:initial,getItem(){return this.value;},setItem(_key,value){this.value=value;}});
test('TOC anchors avoid existing IDs and duplicate Vietnamese headings',()=>{
 assert.deepEqual(buildHeadingIds(['Nền tảng','Nền tảng','Đọc chậm','!!!'],['nen-tang']),['nen-tang-2','nen-tang-3','doc-cham','section']);
});
test('code copy reads the visible code rather than a canned snippet',()=>{
 assert.equal(codeText({textContent:'const a = "<&>";\nconsole.log(a);'}),'const a = "<&>";\nconsole.log(a);');
});
test('bookmark paths reject external, credentials, preview and administrative URLs',()=>{
 for(const url of ['https://other.test/post','https://user:pass@site.test/post','/admin/','/api/admin/x','/post?preview_theme=x','javascript:alert(1)'])assert.equal(bookmarkPath(url,'https://site.test'),null);
 assert.equal(bookmarkPath('/posts/doc-cham#heading','https://site.test'),'/posts/doc-cham');
});
test('corrupt browser state and blocked storage never break reading',()=>{
 assert.deepEqual(readBookmarks(memory('{bad'),'https://site.test'),[]);
 assert.deepEqual(readBookmarks({getItem(){throw Error('denied');}},'https://site.test'),[]);
 assert.equal(colorPreference(memory('invalid')),'system');
 assert.throws(()=>toggleBookmark({getItem(){return null;},setItem(){throw Error('quota');}},'/post','https://site.test'),/quota/);
});
test('bookmarks persist, toggle off, deduplicate and remain bounded',()=>{
 const store=memory(JSON.stringify(['/p','/p','https://other.test/no']));
 assert.deepEqual(readBookmarks(store,'https://site.test'),['/p']);
 assert.equal(toggleBookmark(store,'/p','https://site.test').saved,false);
 assert.equal(toggleBookmark(store,'/new','https://site.test').saved,true);
 for(let i=0;i<110;i++)toggleBookmark(store,`/p-${i}`,'https://site.test');
 const items=readBookmarks(store,'https://site.test');assert.equal(items.length,100);assert.equal(items[0],'/p-109');assert.equal(items.at(-1),'/p-10');
});

test('declarative cards derive bookmarks from their typed title anchor',()=>{
 const button={dataset:{odsBookmark:''},closest(){return {querySelector(){return {href:'https://site.test/posts/card'};}};}};
 assert.equal(bookmarkTarget(button),'https://site.test/posts/card');
 button.dataset.odsBookmark='/posts/explicit';
 assert.equal(bookmarkTarget(button),'/posts/explicit');
 assert.equal(bookmarkPath(bookmarkTarget({dataset:{},closest(){return null;}}),'https://site.test'),null);
});
