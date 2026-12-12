import React, { useEffect, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { ADMIN_CONTROL_CLASS, ADMIN_CHECKBOX_CLASS, AdminButton } from '../../components/AdminPrimitives.tsx';
import { listAttributes, saveAttribute, type CommerceAttribute } from '../../api/commerceAttributes.ts';
import type { ProductCommerceInput } from '../../api/commerce.ts';

type Props = { onApiError: (error:unknown, fallback:string)=>void };
function useDictionary(onApiError:Props['onApiError']) {
  const [items,setItems]=useState<CommerceAttribute[]>([]);
  const reload=()=>listAttributes().then(result=>setItems(result.items)).catch(error=>onApiError(error,__('Could not load commerce settings.')));
  useEffect(()=>{void reload()},[]);
  return {items,reload};
}

const blank = ():CommerceAttribute=>({code:'',labels:{},kind:'product',filterable:true,values:[],version:0});
export function CommerceAttributes({csrfToken,onApiError}:Props & {csrfToken:string|null}) {
  const {items,reload}=useDictionary(onApiError);
  const [draft,setDraft]=useState(blank);
  const [locale,setLocale]=useState('vi');
  const [busy,setBusy]=useState(false);
  const submit=async(event:React.FormEvent)=>{
    event.preventDefault();
    if(!csrfToken||busy)return;
    setBusy(true);
    try{
      await saveAttribute(draft,csrfToken);
      await reload();
      setDraft(blank());
    }catch(e){onApiError(e,__('Could not save commerce settings.'))}
    finally{setBusy(false)}
  };
  return <details className="border-t border-zinc-200 py-4">
    <summary className="font-semibold cursor-pointer">{__('Product Attributes')}</summary>
    <form className="space-y-3 mt-3" onSubmit={submit}>
      <select aria-label={__('Product Attributes')} className={ADMIN_CONTROL_CLASS} value={draft.version?draft.code:''} onChange={e=>{
          const next=items.find(x=>x.code===e.target.value)??blank();
          setDraft(next);
          setLocale(Object.keys(next.labels)[0]||'vi');
        }}>
        <option value="">{__('Add')}</option>{items.map(x=><option key={x.code} value={x.code}>{x.labels[locale]||x.labels.vi||x.labels.en||x.code}</option>)}
      </select>
      <div className="grid gap-2 sm:grid-cols-3">
        <label>{__('Locale')}<input required list="commerce-locales" maxLength={32} pattern="[A-Za-z0-9_\-]+" className={ADMIN_CONTROL_CLASS} value={locale} onChange={e=>setLocale(e.target.value)}/></label>
        <datalist id="commerce-locales">{Array.from(new Set(['vi','en',...Object.keys(draft.labels)])).map(key=><option key={key} value={key}/>)}</datalist>
        <label>{__('Unit')}<input maxLength={48} className={ADMIN_CONTROL_CLASS} value={draft.unit??''} onChange={e=>setDraft({...draft,unit:e.target.value||null})}/></label>
        <label>{__('Position')}<input type="number" className={ADMIN_CONTROL_CLASS} value={draft.position??0} onChange={e=>setDraft({...draft,position:Number(e.target.value)})}/></label>
      </div>
      <div className="grid gap-2 sm:grid-cols-3">
        <label>{__('Code')}<input required readOnly={draft.version>0} className={ADMIN_CONTROL_CLASS} maxLength={64} pattern="[a-z0-9\-]+" value={draft.code} onChange={e=>setDraft({...draft,code:e.target.value})}/></label>
        <label>{__('Label')}<input required className={ADMIN_CONTROL_CLASS} value={draft.labels[locale]??''} onChange={e=>setDraft({...draft,labels:{...draft.labels,[locale]:e.target.value}})}/></label>
        <label>{__('Type')}<select disabled={draft.version>0} className={ADMIN_CONTROL_CLASS} value={draft.kind} onChange={e=>setDraft({...draft,kind:e.target.value as CommerceAttribute['kind']})}>
          <option value="product">{__('Product')}</option><option value="variant">{__('Product Variants')}</option>
        </select></label>
      </div>
      <label><input type="checkbox" className={ADMIN_CHECKBOX_CLASS} checked={draft.filterable} onChange={e=>setDraft({...draft,filterable:e.target.checked})}/> {__('Filter')}</label>
      {draft.values.map((v,i)=>{
        const update=(next:typeof v)=>setDraft({...draft,values:draft.values.map((x,j)=>i===j?next:x)});
        return <div key={i} className="grid gap-2 sm:grid-cols-4">
          <label>{__('Code')}<input required className={ADMIN_CONTROL_CLASS} readOnly={i<(items.find(x=>x.code===draft.code)?.values.length??0)} value={v.code} onChange={e=>update({...v,code:e.target.value})}/></label>
          <label>{__('Label')}<input required className={ADMIN_CONTROL_CLASS} value={v.labels[locale]??''} onChange={e=>update({...v,labels:{...v.labels,[locale]:e.target.value}})}/></label>
          <label>{__('Media ID')}<input className={ADMIN_CONTROL_CLASS} value={v.image_id??''} onChange={e=>update({...v,image_id:e.target.value||null})}/></label>
          <label>{__('Color')}<input className={ADMIN_CONTROL_CLASS} placeholder="#336699" value={v.color??''} onChange={e=>update({...v,color:e.target.value||null})}/></label>
        </div>;
      })}
      <div className="flex gap-2">
        <AdminButton type="button" variant="secondary" onClick={()=>setDraft({...draft,values:[...draft.values,{code:'',labels:{}}]})}>{__('Add')}</AdminButton>
        <AdminButton type="submit" disabled={busy||!csrfToken||!draft.values.length}>{__('Save')}</AdminButton>
      </div>
    </form>
  </details>
}

export function ProductAttributes({value,onChange,onApiError,disabled}:Props & {value:ProductCommerceInput;onChange:(v:ProductCommerceInput)=>void;disabled:boolean}) {
 const {items}=useDictionary(onApiError);
 if(!items.length)return null;
 const axes=value.axes??{};
 const mappings=value.variant_attributes??{};
 return <fieldset className="border-0 space-y-3" disabled={disabled}><legend>{__('Product Attributes')}</legend>
 {items.filter(x=>x.kind==='product').map(x=><label className="block" key={x.code}>{x.labels.vi||x.code}
   <select className={ADMIN_CONTROL_CLASS} multiple value={value.attributes?.[x.code]??[]} onChange={e=>{
     const attributes={...value.attributes};
     const selected=Array.from(e.currentTarget.selectedOptions,o=>o.value);
     if(selected.length)attributes[x.code]=selected;else delete attributes[x.code];
     onChange({...value,attributes});
   }}>{x.values.map(v=><option key={v.code} value={v.code}>{v.labels.vi||v.code}</option>)}</select></label>)}
 {value.options.map((opt,index)=>{
  const axis=String(index+1);
  const attr=items.find(x=>x.code===axes[axis]);
  return <div key={axis} className="space-y-2">
   <label>{opt.name}<select className={ADMIN_CONTROL_CLASS} value={axes[axis]??''} onChange={e=>{
     const next={...axes};
     if(e.target.value)next[axis]=e.target.value;else delete next[axis];
     const links:Record<string,Record<string,string>>={};
     if(Object.keys(next).length)for(const [sku,map] of Object.entries(mappings)){
       links[sku]={...map};delete links[sku][axes[axis]];
     }
     onChange({...value,axes:next,variant_attributes:links});
   }}><option value="">—</option>{items.filter(x=>x.kind==='variant').map(x=><option key={x.code} value={x.code}>{x.labels.vi||x.code}</option>)}</select></label>
   {attr&&opt.values.map(label=>{
     const group=value.variants.filter(v=>[v.option1,v.option2,v.option3][index]===label);
     return <label className="block" key={label}>{label}<select className={ADMIN_CONTROL_CLASS} disabled={!group.length||group.some(v=>!v.sku)} value={mappings[group[0]?.sku??'']?.[attr.code]??''} onChange={e=>{
       const next={...mappings};
       for(const v of group)if(v.sku)next[v.sku]={...next[v.sku],[attr.code]:e.target.value};
       onChange({...value,variant_attributes:next});
     }}><option value="">—</option>{attr.values.map(v=><option key={v.code} value={v.code}>{v.labels.vi||v.code}</option>)}</select></label>
   })}
  </div>;
 })}
 </fieldset>
}
