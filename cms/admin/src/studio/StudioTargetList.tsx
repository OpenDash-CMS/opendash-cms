import { metadataLabel } from '../i18n/metadata.ts';
import React, { useState } from 'react';
import type { StudioTargetGroup, StudioTargetItem } from '../api/studio.ts';
import { AdminBadge } from '../components/AdminPrimitives.tsx';
import { __ } from '../i18n/index.tsx';
export const STUDIO_TARGET_GROUP_ORDER: StudioTargetGroup[] = [
  'parts',
  'core',
  'content_types',
  'taxonomies',
  'page_layouts',
  'custom_templates',
  'overrides',
];

export function studioTargetSourceBadge(
  item: Pick<StudioTargetItem, 'effective_source'> & { editor_kind?: 'builder' | 'html'; inherited_target_key?: string | null },
): { label: string; tone: 'success' | 'neutral' | 'warning' } {
  if (item.inherited_target_key) return { label: __('Inherited'), tone: 'neutral' };
  if (item.effective_source.kind === 'db_override') {
    return { label: __("Customized"), tone: 'success' };
  }
  if (item.effective_source.kind === 'active_theme') {
    return { label: (item.editor_kind === 'html' ? __("Theme HTML") : __("Theme")), tone: 'neutral' };
  }
  return { label: __("Core default"), tone: 'warning' };
}

interface StudioTargetListProps {
  targets: StudioTargetItem[];
  onSelectTarget: (targetKey: string | null) => void;
}

export const StudioTargetList: React.FC<StudioTargetListProps> = ({
  targets,
  onSelectTarget,
}) => {
  const [query, setQuery] = useState('');
  const [advanced, setAdvanced] = useState(false);
  const [source, setSource] = useState('all');
  const [editable, setEditable] = useState(false);
  const filtered = targets.filter(item => (advanced || item.part_editor?.group !== 'advanced')
    && (source === 'all' || (source === 'inherited' ? Boolean(item.inherited_target_key) : !item.inherited_target_key && item.effective_source.kind === source))
    && (!editable || item.editor_kind === 'builder' && !item.inherited_target_key && (item.has_theme_source || item.override_id !== null))
    && `${item.label} ${item.part_editor?.label ?? ''} ${item.canonical_target_key}`.toLowerCase().includes(query.toLowerCase()));
  const groupLabels: Record<StudioTargetGroup, string> = {
    parts: __("Shared components (Parts)"),
    core: __("Core templates"),
    content_types: __("Content types (CPT)"),
    taxonomies: __("Taxonomies"),
    page_layouts: __("Page layouts"),
    custom_templates: __("Custom detail templates"),
    overrides: __("Other database overrides"),
  };

  return (
    <div className="flex h-full flex-col overflow-y-auto" data-testid="studio-panel-templates">
      <div className="space-y-4 p-3">
        <input type="search" value={query} onChange={event => setQuery(event.target.value)} placeholder={__("Search templates")} aria-label={__("Search templates")} className="w-full rounded border p-2 text-sm" />
        <label className="block text-xs">{__("Template source")}
          <select className="mt-1 w-full rounded border p-2" value={source} onChange={event => setSource(event.target.value)}>
            <option value="all">{__("All sources")}</option><option value="active_theme">{__("Theme")}</option>
            <option value="db_override">{__("Customized")}</option><option value="inherited">{__("Inherited")}</option><option value="core_fallback">{__("Core default")}</option>
          </select>
        </label>
        <label className="flex items-center gap-2 text-xs"><input type="checkbox" checked={editable} onChange={event => setEditable(event.target.checked)} />{__("Editable only")}</label>
        <label className="flex items-center gap-2 text-xs"><input type="checkbox" checked={advanced} onChange={event => setAdvanced(event.target.checked)} />{__("Show advanced parts")}</label>
        {targets.length > 0 && filtered.length === 0 && <p className="text-xs text-zinc-500">{__("No templates match these filters.")}</p>}
        {targets.length === 0 ? (
          <p className="px-1 text-xs text-zinc-500">{__("Loading templates…")}</p>
        ) : (
          STUDIO_TARGET_GROUP_ORDER.map(group => {
            const groupItems = filtered.filter(item => item.group === group);
            if (groupItems.length === 0) return null;
            return (
              <div key={group} className="space-y-1">
                <p className="px-2 text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
                  {groupLabels[group]}
                </p>
                <ul className="m-0 list-none space-y-1 p-0">
                  {groupItems.map(item => {
                    const badge = studioTargetSourceBadge(item);
                    return (
                      <li key={item.canonical_target_key}>
                        <button
                          type="button"
                          data-testid={`studio-target-${item.canonical_target_key}`}
                          onClick={() => onSelectTarget(item.canonical_target_key)}
                          className="flex w-full items-center justify-between gap-2 rounded-lg border border-zinc-200 bg-white px-2.5 py-2 text-left transition-colors hover:border-zinc-300 hover:bg-zinc-50"
                        >
                          <span className="min-w-0">
                            <span className="block break-words text-xs font-semibold text-zinc-900">{item.part_editor?.label ?? item.label}</span>
                            <code className="mt-0.5 block truncate font-mono text-[10px] text-zinc-500">
                              {item.canonical_target_key}
                            </code>
                          </span>
                          <AdminBadge tone={badge.tone}>{metadataLabel(badge, 'label', badge.label)}</AdminBadge>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
};
