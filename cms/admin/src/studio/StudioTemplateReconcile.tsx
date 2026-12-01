import { __ } from '../i18n/index.tsx';
export function StudioTemplateReconcile({ canRefresh, onRefresh }: { canRefresh: boolean; onRefresh: () => void }) {
  return <div role="alert" className="border-t border-amber-200 bg-amber-50 p-3 text-xs text-amber-950">
    <p>{canRefresh ? __('A shared component changed. Your layout edits are retained.') : __('The template source changed. Your draft is retained; review or reload before saving.')}</p>
    {canRefresh && <button type="button" className="mt-2 rounded border border-amber-400 px-2 py-1" onClick={onRefresh}>{__('Refresh component baseline and keep edits')}</button>}
  </div>;
}

export function StudioTemplateSource({ snapshot }: { snapshot: import('../api/studio.ts').StudioTemplateDocument | null }) {
  const resolution = snapshot?.resolution;
  return resolution ? <details className="px-3 py-1 text-xs text-zinc-600"><summary>{__('Template source details')}</summary>
    <p>{resolution.requested_key} → {resolution.resolved_root_key ?? __('Core default')} · {resolution.source_kind}</p>
    {resolution.read_only_reason && <p>{resolution.read_only_reason}</p>}
    <ol>{resolution.candidates.map(candidate => <li key={candidate.target_key}>{candidate.target_key}: {candidate.reason === 'selected' ? __('Selected') : candidate.reason === 'lower_priority' ? __('Lower priority') : candidate.reason === 'incompatible_override' ? __('Incompatible customization') : __('No matching source')}</li>)}</ol>
  </details> : null;
}
