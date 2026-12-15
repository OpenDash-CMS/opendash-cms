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
import '../src/styles.css';

const ignore = () => {};
function Workspace() {
  const [revision, remount] = useState(0);
  React.useEffect(() => { window.remount = () => remount(r=>r+1); }, []);
  const [view, setView] = useState('properties');
  const [viewport, setViewport] = useState('desktop');
  const [doc, change] = useState({schema_version:1,blocks:[{
    id:'hero', block_id:'core/section', meta:{name:'Home hero'}, children:[],
    props:{photos:['one','two','three'], color:'#11335580', posts:Array.from({length:12},(_,i)=>i+1),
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
createRoot(document.getElementById('app')).render(
  <I18nProvider loadBootstrap={async()=>({effective_locale:'en',configured_locale:'en',catalog_etag:'test'})}>
    <AdminConfirmProvider><IncompleteFields.Provider value={new Map()}><FieldUiSession.Provider value={new Map()}>{location.search === '?admin' ? <AdminFixture/> : <Workspace/>}</FieldUiSession.Provider></IncompleteFields.Provider></AdminConfirmProvider>
  </I18nProvider>
);
