import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export interface ProductAssignments {
  attributes?: Record<string,string[]>;
  axes?: Record<string,string>;
  variant_attributes?: Record<string,Record<string,string>>;
}
export interface CommerceAttribute {
  code:string;
  labels:Record<string,string>;
  version:number;
  position?:number;
  unit?:string|null;
  kind:'product'|'variant';
  filterable:boolean;
  values:{code:string;labels:Record<string,string>;color?:string|null;image_id?:string|null}[];
}
export const listAttributes=()=>requestJson<{items:CommerceAttribute[]}>('/api/admin/commerce/attributes',{defaultErrorMessage:__("Could not load commerce settings.")});
export const saveAttribute=({version,...input}:CommerceAttribute,csrfToken:string)=>requestJson<{version:number}>('/api/admin/commerce/attributes',{
  method:'PUT',csrfToken,contentType:'application/json',body:JSON.stringify({...input,expected_version:version}),
  defaultErrorMessage:__("Could not save commerce settings."),
});
