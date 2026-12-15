import { ThemeFunctionsSection } from '../src/features/themes/ThemeFunctionsSection.tsx';
import React, { useState } from 'react';
import { PanelFieldSliceForm } from '../src/features/editor/PanelFieldSliceForm.tsx';
import { TermMetaFieldGroups } from '../src/features/taxonomy/TermMetaFieldGroups.tsx';
import { ProductGallerySidebarCard } from '../src/features/commerce/ProductGallerySidebarCard.tsx';
import { OwnerOptionsForm, buildOwnerOptionsSubmitPayload } from '../src/features/shared/OwnerOptionsForm.tsx';
import { UnifiedFieldForm } from '../src/fields/UnifiedFieldForm.tsx';

const ignore = () => {};
const common = {csrfToken:'test', onApiError:ignore, locale:'vi', siteTimezone:'UTC'};
const fields = [
  {type:'text',key:'title',label:'Tiêu đề',width:50},
  {type:'text',key:'name',label:'Long name with several words in a small panel',width:50},
  {type:'text',key:'fallback',label:'Fallback',width:100},
  {type:'group',key:'details',label:'Details',fields:[
    {type:'text',key:'caption',label:'Caption',width:25},
    {type:'text',key:'intro',label:'Introduction',width:75},
  ]},
];

function Owner({kind,locked}) {
  const [baseline, save] = useState({key:{configured:true}, amount:0, name:'Initial'});
  const [values, set] = useState(baseline);
  const [result, report] = useState('');
  const specs = [
    {type:'text', key:'name', label:'Name'},
    {type:'number', key:'amount', label:'Amount'},
    ...(kind==='theme' ? [] : [{type:'secret', key:'key', label:'Key'}]),
  ];
  return <section id={kind} style={{width:300}}>
    <OwnerOptionsForm {...common} ownerKind={kind} ownerId="demo" fields={specs}
      title={kind} values={values} savedValues={baseline} version={1}
      csrfToken={locked ? null : common.csrfToken} onChange={set}
      onDiscard={()=>set(baseline)} onSubmit={()=>{
        const data = buildOwnerOptionsSubmitPayload(specs,values);
        const status = data.key === null ? 'keep' : data.key?.clear ? 'clear' :
          data.key === 'fake-replacement' ? 'replace' : kind==='theme' && !('key' in data) ? 'theme' : 'unexpected';
        report(status);
        const next = {...values,key:{configured:status!=='clear'}};
        save(next);
        set(next);
      }}/>
    <output>{result}</output>
  </section>;
}

export function HostFixture() {
  const [values,set] = useState({title:'Ấm trà',name:'Test',fallback:'Locked',details:{}});
  const [images, change] = useState(['one','two','three','four']);
  const locked = location.search.includes('locked');
  const panel = {...common,values,fieldErrors:{}};
  const effective_fields = Object.fromEntries(fields.map(definition=>[definition.key,
    {definition,editable:definition.key!=='fallback',effective_required:true,effective_status:'active'}]));
  return <>
    {!locked && <ThemeFunctionsSection csrfToken="test" reloadEpoch={1} onApiError={ignore}/>}
    <section id="content">
      <PanelFieldSliceForm {...panel} config={{effective_fields,type_key:'post'}} proj={{}}
        fieldKeys={Object.keys(values)} clearedFields={[]} labelPlacement="left"
        onFieldChange={(key,v)=>set({...values,[key]:v})} onFieldClear={ignore}/>
    </section>
    <section id="term">
      <TermMetaFieldGroups {...panel} config={{groups:[{group_id:'sample',fields,title:'Group',
        presentation:{style:'seamless', label_placement:'left'},read_only_keys:['fallback']}]}}
        onChange={set} disabled={false}/>
    </section>
    <section id="options" style={{width:300}}>
      <UnifiedFieldForm {...panel} context="options" layoutMode="sidebar" fields={[
        {type:'richtext',key:'body',label:'HTML'},
      ]} onChange={set}/>
    </section>
    <section id="product" style={{width:290}}>
      <ProductGallerySidebarCard {...common} galleryMediaIds={images} disabled={locked}
        onChange={change} onToggleCollapse={ignore}/>
    </section>
    {['theme','plugin','theme_functions'].map(kind=><Owner key={kind} kind={kind} locked={locked}/>)}
  </>;
}
