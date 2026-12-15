import { HostFixture } from './field-host-harness.jsx';
// Loaded only by field_controls_matrix_e2e.py. Never imported by the Admin entry point.
import React, { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { I18nProvider } from '../src/i18n/index.tsx';
import { AdminConfirmProvider } from '../src/components/AdminConfirmProvider.tsx';
import { UnifiedFieldForm } from '../src/fields/UnifiedFieldForm.tsx';
import { BuilderEditorCore } from '../src/builder/BuilderEditorCore.tsx';
import { FieldUiSession, IncompleteFields } from '../src/fields/fieldUiState.ts';
import { useEditorSaveShortcut } from '../src/features/editor/useEditorSaveShortcut.ts';
import { prepareFields } from '../src/fields/usePendingInput.ts';
import { useDiscardToast } from '../src/features/revisions/useDiscardToast.tsx';
import '../src/styles.css';
import { RowFixture } from './field-row-harness.jsx';

const ignore = () => {};
function Workspace() {
  const [revision, remount] = useState(0);
  React.useEffect(() => { window.remount = () => remount(r=>r+1); }, []);
  const [view, setView] = useState('properties');
  const [viewport, setViewport] = useState('desktop');
  const [doc, change] = useState({schema_version:1,blocks:[{
    id:'hero', block_id:'core/section', meta:{name:'Home hero'}, children:[],
    props:{photos:['one','two','three','four','five','six','seven'], color:'#11335580', posts:Array.from({length:12},(_,i)=>i+1),
      padding:{desktop:{top:7,left:4,right:2,bottom:3},tablet:{top:0},mobile:{top:8}}}
  }]});
  useEditorSaveShortcut(false, () => {
    if (prepareFields()) window.shortcut = doc.blocks[0].props;
  });
  return <div data-testid="studio-workspace">
    <div className="flex gap-3">
      {['desktop','tablet','mobile'].map(v=><button key={v} onClick={()=>setViewport(v)}>{v}</button>)}
      <button onClick={()=>{if (prepareFields()) window.saved=doc.blocks[0].props}}>Save</button>
    </div>
    <div data-studio-field-scroll="" id="scroll" className="overflow-y-auto" style={{height:610,width:307}}>
      <BuilderEditorCore key={revision} builderView={view} onBuilderViewChange={setView} document={doc}
        selectedId="hero" onSelect={ignore} clipboard={null} onClipboardChange={ignore}
        onChangeDocument={next=>{change(next);return true}} viewport={viewport}
        addTargetParentId={null} onAddTargetParentIdChange={ignore} themeRevision={1}
        csrfToken="fixture" contextTarget="entry" onApiError={console.error}/>
    </div>
    <output hidden>{JSON.stringify(doc.blocks[0].props)}</output>
  </div>;
}
function AdminFixture() {
  const [values, change] = useState({photos:['one','two','three']});
  return <div id="admin">
    <UnifiedFieldForm context="options" labelPlacement="left" fields={[
      {type:'tab',key:'first',label:'Content'},
      {type:'text',key:'title',label:'Tiêu đề rất dài cho chiều rộng nhỏ',instructions:'Read me'},
      {type:'tab',key:'second',label:'Media'},
      {type:'gallery',key:'photos',label:'Photos'},
    ]} values={values} onChange={change} fieldErrors={{title:'Required'}}
      readOnlyKeys={new Set(['title'])} onApiError={console.error} csrfToken="fixture" />
  </div>;
}
function Inputs() {
  const [values, change] = useState({title:'Trà',bio:'Một dòng',story:'<p>Gốm</p>',rate:1.25,span:4,
    choice:'a',many:['a','old'],remote:'gone',remote_many:['a'],radio:'a',checks:['b'],active:true});
  const toast = useDiscardToast('fixture');
  const choices = [{value:'a',label:'Alpha'},{value:'b',label:'Beta'}];
  const optionCounts = [1,4,5,15].map(count=>({type:'select',key:'opt_'+count,label:'List '+count,
    options:Array.from({length:count},(_,i)=>({value:String(i),label:'Item '+i}))}));
  const fields = [
    {type:'text',key:'title',label:'Title',max_chars:8},
    {type:'textarea',key:'bio',label:'Biography'},
    {type:'richtext',key:'story',label:'Văn bản định dạng'},
    {type:'email',key:'email',label:'Email'},
    {type:'url',key:'url',label:'URL'},
    {type:'number',key:'rate',label:'Rate',min:-2,max:4,step:.25},
    {type:'range',key:'span',label:'Columns',min:1,max:12,step:1},
    {type:'date',key:'day',label:'Date'},
    {type:'time',key:'hour',label:'Time'},
    {type:'datetime',key:'when',label:'Appointment'},
    {type:'boolean',key:'active',label:'Show label'},
    {type:'select',key:'choice',label:'Single',options:choices},
    {type:'select',key:'many',label:'Multiple',multiple:true,options:choices,max_items:2},
    {type:'select',key:'remote',label:'Source',options_source:'content_types'},
    {type:'select',key:'remote_many',label:'Sources',options_source:'content_types',multiple:true},
    {type:'select',key:'position',label:'Position',responsive:true,options:choices,display:'buttons'},
    {type:'radio_buttons',key:'radio',label:'Material',options:choices},
    {type:'radio_buttons',key:'long',label:'Long options',layout:'radio',options:[...choices,{value:'c',label:'A very long option that must wrap inside the field'}]},
    {type:'checkbox',key:'checks',label:'Pick up to two',max_items:2,layout:'horizontal',options:[...choices,{value:'c',label:'Gamma'}]},
    ...optionCounts
  ];
  useEditorSaveShortcut(false, () => { if (prepareFields()) window.committed = values; });
  return <div id="inputs" style={{width:307,padding:6}}>
    <button onClick={toast.show}>Discard notice</button>{toast.toast}
    <UnifiedFieldForm fields={fields} context="studio_block" layoutMode="sidebar"
      nodeKey="demo" siteTimezone="America/New_York" values={values} onChange={change} onApiError={ignore} />
    <output hidden>{JSON.stringify(values)}</output>
  </div>;
}

function Pickers() {
  const [values, change] = useState({
    link:{label:'Custom name',url:'/original',new_tab:true,nofollow:true},
    icon:'shop:parcel', terms:[12,99], single:22, tags:[22], dropdown:12, posts:[1,2],
  });
  const fields = [
    {type:'link',key:'link',label:'Destination'},
    {type:'icon',key:'icon',label:'Symbol'},
    {type:'term_ref',key:'terms',label:'Categories',taxonomy:'category',multiple:true,max_items:3},
    {type:'term_ref',key:'tags',label:'Tags',taxonomy:'category',multiple:true,picker_style:'tags'},
    {type:'term_ref',key:'single',label:'Single',taxonomy:'category',picker_style:'radio'},
    {type:'term_ref',key:'dropdown',label:'Dropdown',taxonomy:'category',picker_style:'select'},
    {type:'entry_ref',key:'posts',label:'Posts',target_types:['post'],multiple:true},
  ];
  return <div id="pickers" style={{width:307,padding:6}}>
    <UnifiedFieldForm fields={fields} context="studio_block" layoutMode="sidebar" nodeKey="pickers"
      locale="vi" values={values} onChange={change} onApiError={ignore} />
    <output hidden>{JSON.stringify(values)}</output>
  </div>;
}

createRoot(document.getElementById('app')).render(
  <I18nProvider loadBootstrap={async()=>({effective_locale:'en',configured_locale:'en',catalog_etag:'test'})}>
    <AdminConfirmProvider><IncompleteFields.Provider value={new Map()}><FieldUiSession.Provider value={new Map()}>{location.search.startsWith('?hosts') ? <HostFixture/> : location.search.startsWith('?rows=') ? <RowFixture/> : location.search === '?pickers' ? <Pickers/> : location.search === '?inputs' ? <Inputs/> : location.search === '?admin' ? <AdminFixture/> : <Workspace/>}</FieldUiSession.Provider></IncompleteFields.Provider></AdminConfirmProvider>
  </I18nProvider>
);
