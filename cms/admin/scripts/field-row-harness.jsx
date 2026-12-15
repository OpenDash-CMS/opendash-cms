// Chrome fixture for the three shared layouts, including JSON copies made by Studio.
import React, { useState } from 'react';
import { UnifiedFieldForm } from '../src/fields/UnifiedFieldForm.tsx';
import { useFieldValidation } from '../src/fields/useFieldValidation.ts';
import { clone } from '../src/builder/document/types_and_tree.ts';

const title = { type:'text', key:'title', label:'Question' };
const pair = { answer:'An answer', title:'Same question' };
export function RowFixture() {
  const params = new URLSearchParams(location.search);
  const layout = params.get('rows');
  const fields = [{type:'group', key:'content', label:'Content', fields:[
    { type:'repeater', key:'faq', label:'FAQ', layout, item_label_field:layout === 'accordion' ? undefined : 'title', min_items:1, max_items:3,
      fields:[title, {type:'textarea', key:'answer', label:'Answer'}] },
  ]}];
  const [history, setHistory] = useState([{content:{faq:[pair,{...pair}]}}]);
  const [position, setPosition] = useState(0);
  const values = history[position];
  const validation = useFieldValidation('faq', values);
  const [request, setRequest] = useState(null);
  const [previous, setPrevious] = useState(null);
  return <div id="rows" style={{width:281}}>
    <button onClick={()=>setPosition(position-1)} disabled={!position}>Undo</button>
    <button onClick={()=>setPosition(position+1)} disabled={position===history.length-1}>Redo</button>
    <button onClick={()=>{setPrevious(()=>request);setRequest(()=>validation.begin(fields))}}>Submit</button>
    <button onClick={()=>previous({'content.faq[1].title':'Old'})}>Old response</button>
    <button onClick={()=>request({'content.faq[1].title':'Check this'})}>Respond</button>
    <button onClick={()=>request({title:'Ambiguous'})}>Short</button>
    {validation.form.map(message=><div key={message} role="alert">{message}</div>)}
    <UnifiedFieldForm fields={fields} context={params.get('context') || 'term'} nodeKey="test"
      readOnlyKeys={params.has('readonly')?new Set(['content']):undefined}
      values={values} onChange={next=>{
        setHistory([...history.slice(0,position+1),clone(next)]);
        setPosition(position+1);
      }} fieldErrors={validation.messages} onApiError={console.error}/>
    <output hidden>{JSON.stringify(values)}</output>
  </div>;
}
