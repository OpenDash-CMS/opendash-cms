/** Resolve only known draft inputs; a provider default is not a saved site override. */
export function previewContentTypeBase(key:string, ownerKind:string, bases:Record<string,string|null|undefined>):string|null {
  if (Object.prototype.hasOwnProperty.call(bases,key)) return bases[key] ?? key;
  return ownerKind==='user'||ownerKind==='core' ? key : null;
}
