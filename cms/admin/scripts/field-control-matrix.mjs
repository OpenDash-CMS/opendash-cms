// Synthetic values only. Resolve reference IDs against the disposable test site before persistence.
const file1 = 'a'.repeat(64), file2 = 'b'.repeat(64);
const options = [{value:'a',label:'Alpha'}, {value:'b',label:'Beta'}];
const choices = { options };
const source = { options_source:'content_types' };
const many = { multiple:true };
const responsive = { responsive:true };
const entry = { target_types:['post'] };
const term = { taxonomy:'category' };
const ui = ['message','accordion','tab'];
function sample(key, type, next, config={}, before=null) {
  return { field:{key,type,label:key,...config}, before, next };
}
const nested = [
  sample('multiple','select',['b'],{...choices,...many},[]),
  sample('types','select','page',source,'post'),
  sample('many_types','select',['post'],{...source,...many},[]),
];
const cases = [
  sample('content','tab'), sample('help','message',undefined,{body:'Help'}),
  sample('title','text','Title'), sample('summary','textarea','Intro'),
  sample('story','richtext','<p>Intro</p>'), sample('mail','email','a@example.org'),
  sample('site','url','https://example.org'), sample('action','link',{url:'/info',label:'Link',new_tab:false,nofollow:false}),
  sample('day','date','2026-01-01'), sample('hour','time','09:00'),
  sample('starts','datetime','2026-01-01T09:00:00Z'), sample('quantity','number',0,{},1),
  sample('percent','range',50,{min:0,max:100,step:1},0), sample('visible','boolean',false,{},true),
  sample('kind','select','a',choices), sample('size','radio_buttons','b',choices),
  sample('checks','checkbox',['a'],choices,[]),
  sample('nested','group',Object.fromEntries(nested.map(x=>[x.field.key,x.next])),{fields:nested.map(x=>x.field)},{}),
  sample('photo','media',file1), sample('photos','gallery',[file2,file1],{},[file1,file2]),
  sample('symbol','icon','home'), sample('post','entry_ref',1,entry),
  sample('posts','entry_ref',[2,1],{...entry,...many},[1,2]),
  sample('category','term_ref',1,term), sample('categories','term_ref',[2],{...term,...many},[]),
  sample('color','color','#abcdef80',{allow_alpha:true}),
  sample('space','spacing',{top:4},{property:'padding'}),
  sample('items','repeater',[{caption:'Item'}],{fields:[{type:'text',key:'caption',label:'Caption'}]},[]),
  sample('devices','accordion',undefined,{open_by_default:true}),
  sample('scale','number',{desktop:2,mobile:0},responsive),
  sample('ratio','range',{desktop:1},{min:0,max:10,...responsive}),
  sample('align','select',{desktop:'b'},{...choices,...responsive}),
  sample('side','radio_buttons',{desktop:'a'},{...choices,...responsive}),
  sample('padding','spacing',{tablet:{top:4}},{property:'padding',...responsive}),
];
// Another group exercises repeated paths without introducing an extra control variant.
export const fixture = [...cases.map(c=>c.field), {
  key:'byline',type:'group',label:'Byline',fields:[
    {key:'name',type:'text',label:'Name'}, {key:'role',type:'text',label:'Role'},
  ],
}];
export const matrix = [...cases,...nested].map(({field:f,before,next})=>({
  path:(nested.some(c=>c.field===f)?'nested.':'')+f.key,
  id:[f.type, f.multiple?'many':'single', f.options_source||'static', f.responsive?'responsive':'base'].join('/'),
  type:f.type, before, operation:ui.includes(f.type)?'navigate':'replace', expected:next,
}));
