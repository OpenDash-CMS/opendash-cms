import { metadataLabel } from '../i18n/metadata.ts';
import React, { useState } from 'react';
import type { StudioTargetGroup, StudioTargetItem } from '../api/studio.ts';
import { __ } from '../i18n/index.tsx';
import { StudioFlatMenuRow, StudioGroupSection } from './StudioFlatMenuList.tsx';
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
  const [showFilters, setShowFilters] = useState(false);
  const [advanced, setAdvanced] = useState(false);
  const [source, setSource] = useState('all');
  const [editable, setEditable] = useState(false);
  const activeFilterCount = (source !== 'all' ? 1 : 0) + (editable ? 1 : 0) + (advanced ? 1 : 0);
  const filtered = targets.filter(item => (advanced || item.part_editor?.group !== 'advanced')
    && (source === 'all' || (source === 'inherited' ? Boolean(item.inherited_target_key) : !item.inherited_target_key && item.effective_source.kind === source))
    && (!editable || item.editor_kind === 'builder' && !item.inherited_target_key && (item.has_theme_source || item.override_id !== null || item.target.kind === 'page_layout'))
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
    <div className="flex h-full flex-col overflow-y-auto bg-zinc-50 pb-6" data-testid="studio-panel-templates">
      <div className="border-b border-zinc-200 bg-white p-3">
        <div className="flex items-center gap-2">
          <input
            type="search"
            value={query}
            onChange={event => setQuery(event.target.value)}
            placeholder={__("Search templates")}
            aria-label={__("Search templates")}
            className="min-w-0 flex-1 rounded-md border border-zinc-300 bg-white px-2.5 py-1.5 text-xs text-zinc-900 focus:border-od-accent focus:outline-none"
          />
          <button
            type="button"
            onClick={() => setShowFilters(v => !v)}
            aria-expanded={showFilters}
            className={`shrink-0 rounded-md border px-2.5 py-1.5 text-xs font-medium transition-colors ${
              showFilters || activeFilterCount > 0
                ? 'border-zinc-900 bg-zinc-900 text-white'
                : 'border-zinc-300 bg-white text-zinc-700 hover:bg-zinc-50'
            }`}
          >
            {activeFilterCount > 0 ? `${__("Filters")} (${activeFilterCount})` : __("Filters")}
          </button>
        </div>
        {showFilters ? (
          <div className="mt-3 space-y-2 border-t border-zinc-100 pt-2.5">
            <label className="block text-xs text-zinc-700">
              {__("Template source")}
              <select className="mt-1 w-full rounded border border-zinc-300 bg-white p-1.5 text-xs" value={source} onChange={event => setSource(event.target.value)}>
                <option value="all">{__("All sources")}</option>
                <option value="active_theme">{__("Theme")}</option>
                <option value="db_override">{__("Customized")}</option>
                <option value="inherited">{__("Inherited")}</option>
                <option value="core_fallback">{__("Core default")}</option>
              </select>
            </label>
            <label className="flex items-center gap-2 text-xs text-zinc-700">
              <input type="checkbox" checked={editable} onChange={event => setEditable(event.target.checked)} />
              {__("Editable only")}
            </label>
            <label className="flex items-center gap-2 text-xs text-zinc-700">
              <input type="checkbox" checked={advanced} onChange={event => setAdvanced(event.target.checked)} />
              {__("Show advanced parts")}
            </label>
          </div>
        ) : null}
      </div>

      {targets.length > 0 && filtered.length === 0 ? (
        <p className="px-4 py-4 text-xs text-zinc-500">{__("No templates match these filters.")}</p>
      ) : null}

      {targets.length === 0 ? (
        <p className="px-4 py-4 text-xs text-zinc-500">{__("Loading templates…")}</p>
      ) : (
        STUDIO_TARGET_GROUP_ORDER.map(group => {
          const groupItems = filtered.filter(item => item.group === group);
          if (groupItems.length === 0) return null;
          return (
            <StudioGroupSection key={group} label={groupLabels[group]}>
              {groupItems.map(item => {
                const badge = studioTargetSourceBadge(item);
                return (
                  <StudioFlatMenuRow
                    key={item.canonical_target_key}
                    title={item.part_editor?.label ?? item.label}
                    badge={metadataLabel(badge, 'label', badge.label)}
                    tooltip={item.canonical_target_key}
                    testId={`studio-target-${item.canonical_target_key}`}
                    onClick={() => onSelectTarget(item.canonical_target_key)}
                  />
                );
              })}
            </StudioGroupSection>
          );
        })
      )}
    </div>
  );
};
