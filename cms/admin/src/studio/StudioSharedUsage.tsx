import { __ } from '../i18n/index.tsx';
import type { StudioTargetItem, StudioTemplateDocument } from '../api/studio.ts';
export function StudioSharedUsage({ snapshot, targets, onOpen }: { snapshot: StudioTemplateDocument | null; targets: StudioTargetItem[]; onOpen: (key: string) => void }) {
  const usage = snapshot?.parent_usage;
  return <div className="space-y-2 text-xs">
    <p>{__('Shared component: saving updates every template that uses this part in the active theme.')}</p>
    {usage && <details><summary className="cursor-pointer">{__('Used by {{count}} layouts', { count: usage.total })}</summary>
      <ul className="mt-2 space-y-1">{usage.items.map(key => <li key={key}><button type="button" className="text-left text-blue-700 underline" onClick={() => onOpen(key)}>{targets.find(target => target.canonical_target_key === key)?.label ?? key}</button></li>)}</ul>
      {usage.total > usage.items.length && <p>{__('Showing the first 50 uses.')}</p>}
    </details>}
  </div>;
}
