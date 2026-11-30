/** Accept concurrent changes to untouched fields while retaining explicit edits. */
export function rebaseSettingsDraft<T extends Record<string, unknown>>(base:T,draft:T,latest:T):T {
  const merged={...latest};
  for(const key of new Set([...Object.keys(base),...Object.keys(draft)])) {
    if(JSON.stringify(draft[key])===JSON.stringify(base[key]))continue;
    if(Object.prototype.hasOwnProperty.call(draft,key))Object.assign(merged,{[key]:draft[key]});
    else delete merged[key];
  }
  return merged;
}
