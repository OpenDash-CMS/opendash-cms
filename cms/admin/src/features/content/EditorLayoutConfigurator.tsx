import React, { useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import {
  getEditorLayout,
  getEffectiveEditorConfig,
  putEditorLayout,
} from '../../api/content.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { __, useI18n } from '../../i18n/index.tsx';
import { EditorLayoutSchematic } from './EditorLayoutSchematic.tsx';
import { EditorLayoutSubgroups } from './EditorLayoutSubgroups.tsx';
import type {
  EditorLayoutConfigV1,
  EditorLayoutSnapshot,
  EffectiveEditorConfigProjection,
  LayoutFieldSubgroup,
  PanelKind,
  PanelPlacementConfig,
} from './types.ts';

interface EditorLayoutConfiguratorProps {
  typeKey: string;
  csrfToken: string | null;
  onApiError: (error: unknown, fallback: string) => void;
  onVersionChange?: (version: number | null) => void;
  onDirtyChange?: (dirty: boolean) => void;
}

type RegionKey = 'main_top' | 'main_primary' | 'main_bottom' | 'sidebar';

const REGION_KEYS: readonly RegionKey[] = ['main_top', 'main_primary', 'main_bottom', 'sidebar'];

function renumberRegion(list: PanelPlacementConfig[]): PanelPlacementConfig[] {
  return list.map((p, idx) => ({ ...p, order: (idx + 1) * 10 }));
}

function serializeLayout(layout: EditorLayoutConfigV1 | null): string {
  return layout ? JSON.stringify(layout.regions) : '';
}

function panelKindLabel(kind: PanelKind['kind'] | undefined): string {
  if (kind === 'content_fields') return __("Field group");
  if (kind === 'action') return __("Plugin action");
  if (kind === 'plugin_metabox') return __("Plugin metabox");
  return __("Core");
}

export const EditorLayoutConfigurator: React.FC<EditorLayoutConfiguratorProps> = ({
  typeKey,
  csrfToken,
  onApiError,
  onVersionChange,
  onDirtyChange,
}) => {
  useI18n();
  const [loadError, setLoadError] = useState('');
  const [saveError, setSaveError] = useState('');
  const [saveConflict, setSaveConflict] = useState(false);
  const [snapshot, setSnapshot] = useState<EditorLayoutSnapshot | null>(null);
  const [effectiveCfg, setEffectiveCfg] = useState<EffectiveEditorConfigProjection | null>(null);
  const [layout, setLayout] = useState<EditorLayoutConfigV1 | null>(null);
  const [expandedSubgroupsPanel, setExpandedSubgroupsPanel] = useState<string | null>(null);
  const [newSubgroupTitles, setNewSubgroupTitles] = useState<Record<string, string>>({});
  const [movedNotices, setMovedNotices] = useState<Record<string, string>>({});
  const [dragItem, setDragItem] = useState<{ panelId: string; from: RegionKey } | null>(null);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [liveStatus, setLiveStatus] = useState('');
  const onVersionChangeRef = useRef(onVersionChange);
  onVersionChangeRef.current = onVersionChange;

  const dirty = Boolean(
    snapshot && layout && serializeLayout(snapshot.layout) !== serializeLayout(layout),
  );

  useEffect(() => {
    onDirtyChange?.(dirty);
  }, [dirty, onDirtyChange]);

  const load = async () => {
    setLoadError('');
    setSaveError('');
    setSaveConflict(false);
    try {
      const [data, eff] = await Promise.all([
        getEditorLayout(typeKey),
        getEffectiveEditorConfig(typeKey).catch(() => null),
      ]);
      setSnapshot(data);
      setLayout(structuredClone(data.layout));
      setEffectiveCfg(eff);
    } catch (err) {
      setLoadError(__("Could not load editor layout configuration."));
      onApiError(err, __("Could not load editor layout configuration."));
    }
  };

  useEffect(() => {
    setMessage(null);
    setSaveError('');
    setSaveConflict(false);
    setExpandedSubgroupsPanel(null);
    setNewSubgroupTitles({});
    setMovedNotices({});
    void load();
  }, [typeKey]);

  useEffect(() => {
    onVersionChangeRef.current?.(snapshot?.version ?? null);
  }, [snapshot?.version]);

  const handleSave = async () => {
    if (!csrfToken || !layout || !snapshot) return;
    setSaving(true);
    setMessage(null);
    setSaveError('');
    setSaveConflict(false);
    try {
      const updated = await putEditorLayout(typeKey, snapshot.version, layout, csrfToken);
      setSnapshot(updated);
      setLayout(structuredClone(updated.layout));
      setMessage(__("Editor layout saved (v{{value1}}).", { value1: updated.version }));
    } catch (err) {
      if (err instanceof ApiClientError && (err.status === 412 || err.status === 409)) {
        setSaveConflict(true);
        setSaveError(__("The editor layout changed on the server ({{value1}}). Your unsaved changes are retained; reload the latest layout before saving.", { value1: err.status }));
      } else {
        setSaveError(err instanceof Error ? err.message : __("Could not save the editor layout."));
      }
      onApiError(err, __("Could not save the editor layout."));
    } finally {
      setSaving(false);
    }
  };

  useAdminSaveShortcut(Boolean(dirty && !saving && csrfToken), () => void handleSave());

  if (loadError) {
    return (
      <AdminAlert tone="error" className="flex flex-wrap items-center justify-between gap-2">
        <span>{loadError}</span>
        <AdminButton variant="secondary" size="sm" onClick={() => void load()}>{__("Retry")}</AdminButton>
      </AdminAlert>
    );
  }
  if (!snapshot || !layout) {
    return <p className="text-sm text-zinc-600">{__("Loading editor layout configuration...")}</p>;
  }

  const movePanelToRegion = (panelId: string, from: RegionKey, to: RegionKey, targetIndex?: number) => {
    const def = snapshot.panels.find(p => p.panel_id === panelId);
    if (def && !def.allowed_regions.includes(to)) return;

    setLayout(prev => {
      if (!prev) return prev;
      const item = prev.regions[from].find(p => p.panel_id === panelId);
      if (!item) return prev;
      if (from === to) {
        const list = prev.regions[from].filter(p => p.panel_id !== panelId);
        const insertAt = targetIndex !== undefined ? Math.max(0, Math.min(targetIndex, list.length)) : list.length;
        list.splice(insertAt, 0, item);
        return { ...prev, regions: { ...prev.regions, [from]: renumberRegion(list) } };
      }
      const nextFrom = renumberRegion(prev.regions[from].filter(p => p.panel_id !== panelId));
      const destList = [...prev.regions[to]];
      const insertAt = targetIndex !== undefined ? Math.max(0, Math.min(targetIndex, destList.length)) : destList.length;
      destList.splice(insertAt, 0, item);
      return {
        ...prev,
        regions: { ...prev.regions, [from]: nextFrom, [to]: renumberRegion(destList) },
      };
    });
    setLiveStatus(__("Moved panel {{value1}} to {{value2}}.", { value1: def?.title ?? panelId, value2: enumLabel(to) }));
  };

  const stepPanel = (panelId: string, region: RegionKey, delta: -1 | 1) => {
    const idx = layout.regions[region].findIndex(p => p.panel_id === panelId);
    if (idx < 0) return;
    const nextIdx = idx + delta;
    if (nextIdx < 0 || nextIdx >= layout.regions[region].length) return;
    movePanelToRegion(panelId, region, region, nextIdx);
  };

  const updatePlacement = (panelId: string, region: RegionKey, patch: Partial<PanelPlacementConfig>) => {
    setLayout(prev => {
      if (!prev) return prev;
      return {
        ...prev,
        regions: {
          ...prev.regions,
          [region]: prev.regions[region].map(p => (p.panel_id === panelId ? { ...p, ...patch } : p)),
        },
      };
    });
  };

  const availableFieldKeysForPanel = (panelId: string): string[] => {
    if (!effectiveCfg) return [];
    const allProjs = [
      ...effectiveCfg.regions.main_top,
      ...effectiveCfg.regions.main_primary,
      ...effectiveCfg.regions.main_bottom,
      ...effectiveCfg.regions.sidebar,
    ];
    return allProjs.find(p => p.panel.panel_id === panelId)?.field_keys ?? [];
  };

  const addSubgroup = (panelId: string, region: RegionKey) => {
    const title = (newSubgroupTitles[panelId] ?? '').trim();
    if (!title) return;
    const pl = layout.regions[region].find(p => p.panel_id === panelId);
    if (!pl) return;
    const subgroup: LayoutFieldSubgroup = { subgroup_id: `sg_${Date.now().toString(36)}`, title, field_keys: [] };
    updatePlacement(panelId, region, { subgroups: [...pl.subgroups, subgroup] });
    setNewSubgroupTitles(prev => ({ ...prev, [panelId]: '' }));
    setLiveStatus(__("Added subgroup {{value1}}.", { value1: title }));
  };

  const renameSubgroup = (panelId: string, region: RegionKey, subgroupId: string, nextTitle: string) => {
    const pl = layout.regions[region].find(p => p.panel_id === panelId);
    if (!pl) return;
    updatePlacement(panelId, region, {
      subgroups: pl.subgroups.map(sg => (sg.subgroup_id === subgroupId ? { ...sg, title: nextTitle } : sg)),
    });
  };

  const moveSubgroup = (panelId: string, region: RegionKey, subgroupId: string, delta: -1 | 1) => {
    const pl = layout.regions[region].find(p => p.panel_id === panelId);
    if (!pl) return;
    const idx = pl.subgroups.findIndex(sg => sg.subgroup_id === subgroupId);
    const nextIdx = idx + delta;
    if (idx < 0 || nextIdx < 0 || nextIdx >= pl.subgroups.length) return;
    const copy = [...pl.subgroups];
    const [moved] = copy.splice(idx, 1);
    copy.splice(nextIdx, 0, moved);
    updatePlacement(panelId, region, { subgroups: copy });
  };

  const toggleSubgroupField = (panelId: string, region: RegionKey, subgroupId: string, fieldKey: string, checked: boolean) => {
    const pl = layout.regions[region].find(p => p.panel_id === panelId);
    if (!pl) return;
    let movedFromTitle = '';
    const nextSubs = pl.subgroups.map(sg => {
      if (sg.subgroup_id === subgroupId) {
        const nextKeys = checked ? Array.from(new Set([...sg.field_keys, fieldKey])) : sg.field_keys.filter(k => k !== fieldKey);
        return { ...sg, field_keys: nextKeys };
      }
      if (checked && sg.field_keys.includes(fieldKey)) {
        movedFromTitle = sg.title;
        return { ...sg, field_keys: sg.field_keys.filter(k => k !== fieldKey) };
      }
      return sg;
    });
    updatePlacement(panelId, region, { subgroups: nextSubs });
    if (movedFromTitle) {
      const targetTitle = pl.subgroups.find(s => s.subgroup_id === subgroupId)?.title ?? '';
      setMovedNotices(prev => ({
        ...prev,
        [panelId]: __("Moved field {{value1}} from \"{{value2}}\" to \"{{value3}}\".", {
          value1: fieldKey,
          value2: movedFromTitle,
          value3: targetTitle,
        }),
      }));
    }
  };

  const removeSubgroup = (panelId: string, region: RegionKey, subgroupId: string) => {
    const pl = layout.regions[region].find(p => p.panel_id === panelId);
    if (!pl) return;
    updatePlacement(panelId, region, { subgroups: pl.subgroups.filter(sg => sg.subgroup_id !== subgroupId) });
  };

  const handleReset = () => {
    setLayout(structuredClone(snapshot.layout));
    setMessage(null);
    setSaveError('');
    setSaveConflict(false);
    setMovedNotices({});
  };

  const renderRegionCard = (region: RegionKey) => (
    <AdminSubPanel
      key={region}
      className="p-3.5"
      onDragOver={e => {
        if (!dragItem) return;
        const def = snapshot.panels.find(p => p.panel_id === dragItem.panelId);
        if (!def || def.allowed_regions.includes(region)) e.preventDefault();
      }}
      onDrop={e => {
        e.preventDefault();
        if (dragItem) {
          movePanelToRegion(dragItem.panelId, dragItem.from, region);
          setDragItem(null);
        }
      }}
    >
      <div className="mb-2.5 flex items-center justify-between gap-2">
        <span className="text-xs font-semibold uppercase tracking-wider text-zinc-600">{enumLabel(region)}</span>
        <span className="text-xs text-zinc-400">{layout.regions[region].length}</span>
      </div>
      <ul className="list-none space-y-2 pl-0">
        {layout.regions[region].map((pl, idx) => {
          const def = snapshot.panels.find(p => p.panel_id === pl.panel_id);
          const allowedRegions = def?.allowed_regions?.length ? def.allowed_regions : [...REGION_KEYS];
          const isContentFieldsPanel = def?.kind.kind === 'content_fields';
          const fieldGroupId = def?.kind.kind === 'content_fields' ? def.kind.field_group_id : null;
          const panelFieldKeys = isContentFieldsPanel ? availableFieldKeysForPanel(pl.panel_id) : [];
          const subgroupsOpen = expandedSubgroupsPanel === pl.panel_id;
          return (
            <li
              key={pl.panel_id}
              draggable={Boolean(csrfToken && !saving)}
              onDragStart={() => setDragItem({ panelId: pl.panel_id, from: region })}
              onDragOver={e => {
                if (dragItem && allowedRegions.includes(region)) e.preventDefault();
              }}
              onDrop={e => {
                e.preventDefault();
                e.stopPropagation();
                if (dragItem && dragItem.panelId !== pl.panel_id) {
                  movePanelToRegion(dragItem.panelId, dragItem.from, region, idx);
                  setDragItem(null);
                }
              }}
              className="space-y-2.5 rounded-lg border border-zinc-200 bg-white p-3 text-xs"
            >
              <div className="flex min-w-0 flex-col gap-2">
                <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                  <span className="cursor-grab text-zinc-400 select-none" aria-hidden="true">⋮⋮</span>
                  <span className="font-semibold text-zinc-900">{def?.title ?? pl.panel_id}</span>
                  <AdminBadge tone="neutral">{panelKindLabel(def?.kind.kind)}</AdminBadge>
                  <span className="font-mono text-zinc-400">({pl.panel_id})</span>
                  {fieldGroupId && (
                    <a
                      href={`#/content-structure/field-groups/${encodeURIComponent(fieldGroupId)}`}
                      className="text-xs font-medium text-od-accent hover:underline"
                    >
                      {__("Edit field group")}
                    </a>
                  )}
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <AdminButton
                    type="button"
                    variant="secondary"
                    size="sm"
                    disabled={saving || idx === 0}
                    aria-label={__("Move panel {{value1}} up", { value1: def?.title ?? pl.panel_id })}
                    onClick={() => stepPanel(pl.panel_id, region, -1)}
                  >
                    ↑
                  </AdminButton>
                  <AdminButton
                    type="button"
                    variant="secondary"
                    size="sm"
                    disabled={saving || idx === layout.regions[region].length - 1}
                    aria-label={__("Move panel {{value1}} down", { value1: def?.title ?? pl.panel_id })}
                    onClick={() => stepPanel(pl.panel_id, region, 1)}
                  >
                    ↓
                  </AdminButton>
                  <label className="inline-flex items-center gap-1.5 text-zinc-700">
                    <input
                      type="checkbox"
                      checked={pl.enabled}
                      disabled={Boolean(def?.required_core)}
                      className={ADMIN_CHECKBOX_CLASS}
                      onChange={() => updatePlacement(pl.panel_id, region, { enabled: !pl.enabled })}
                    />
                    {__("Show")}
                  </label>
                  {def?.collapsible !== false && (
                    <label className="inline-flex items-center gap-1.5 text-zinc-700">
                      <input
                        type="checkbox"
                        checked={pl.collapsed_by_default}
                        className={ADMIN_CHECKBOX_CLASS}
                        onChange={e => updatePlacement(pl.panel_id, region, { collapsed_by_default: e.target.checked })}
                      />
                      {__("Collapsed")}
                    </label>
                  )}
                  <select
                    aria-label={__("Region for {{value1}}", { value1: pl.panel_id })}
                    className={`${ADMIN_CONTROL_CLASS} h-8 w-auto text-xs`}
                    value={region}
                    onChange={e => movePanelToRegion(pl.panel_id, region, e.target.value as RegionKey)}
                  >
                    {allowedRegions.map(rk => (
                      <option key={rk} value={rk}>{enumLabel(rk)}</option>
                    ))}
                  </select>
                  {isContentFieldsPanel && (
                    <AdminButton
                      type="button"
                      variant="secondary"
                      size="sm"
                      onClick={() => setExpandedSubgroupsPanel(prev => (prev === pl.panel_id ? null : pl.panel_id))}
                    >
                      {__("Subgroups ({{value1}})", { value1: pl.subgroups.length })}
                    </AdminButton>
                  )}
                </div>
              </div>

              {isContentFieldsPanel && subgroupsOpen && (
                <EditorLayoutSubgroups
                  panelId={pl.panel_id}
                  subgroups={pl.subgroups}
                  panelFieldKeys={panelFieldKeys}
                  effectiveCfg={effectiveCfg}
                  newTitle={newSubgroupTitles[pl.panel_id] ?? ''}
                  movedNotice={movedNotices[pl.panel_id]}
                  disabled={saving}
                  onChangeNewTitle={val => setNewSubgroupTitles(prev => ({ ...prev, [pl.panel_id]: val }))}
                  onAddSubgroup={() => addSubgroup(pl.panel_id, region)}
                  onRenameSubgroup={(sgId, title) => renameSubgroup(pl.panel_id, region, sgId, title)}
                  onMoveSubgroup={(sgId, delta) => moveSubgroup(pl.panel_id, region, sgId, delta)}
                  onRemoveSubgroup={sgId => removeSubgroup(pl.panel_id, region, sgId)}
                  onToggleField={(sgId, fk, checked) => toggleSubgroupField(pl.panel_id, region, sgId, fk, checked)}
                />
              )}
            </li>
          );
        })}
      </ul>
    </AdminSubPanel>
  );

  return (
    <div className="space-y-5 pt-1" data-testid="editor-layout-configurator">
      <div className="flex flex-wrap items-start justify-between gap-3 border-b border-zinc-100 pb-3">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h3 className="text-base font-semibold text-zinc-950">{__("Single Edit layout")}</h3>
            <AdminBadge tone="neutral">v{snapshot.version}</AdminBadge>
            {dirty && <AdminBadge tone="warning">{__("Unsaved changes")}</AdminBadge>}
          </div>
          <p className="mt-0.5 text-xs text-zinc-500">
            {__("Drag or reorder core and field-group panels across the four editor regions, toggle default collapse state, and organize subgroups.")}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {dirty && (
            <AdminButton type="button" variant="secondary" size="md" onClick={handleReset} disabled={saving}>
              {__("Discard changes")}
            </AdminButton>
          )}
          <AdminButton variant="primary" size="md" loading={saving} onClick={() => void handleSave()} disabled={!dirty || saving || !csrfToken}>
            {saving ? __("Saving layout...") : __("Save layout")}
          </AdminButton>
        </div>
      </div>

      <span className="sr-only" aria-live="polite">{liveStatus}</span>
      {message && <AdminAlert tone="success">{message}</AdminAlert>}
      {saveError && (
        <AdminAlert tone={saveConflict ? 'warning' : 'error'} role="alert" className="flex flex-wrap items-center justify-between gap-2">
          <span>{saveError}</span>
          {saveConflict && (
            <AdminButton variant="secondary" size="sm" onClick={() => void load()}>
              {__("Reload latest layout")}
            </AdminButton>
          )}
        </AdminAlert>
      )}

      <EditorLayoutSchematic layout={layout} panels={snapshot.panels} />

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(280px,1fr)]">
        <div className="space-y-4">
          {(['main_top', 'main_primary', 'main_bottom'] as const).map(renderRegionCard)}
        </div>
        <div className="space-y-4">
          {renderRegionCard('sidebar')}
        </div>
      </div>
    </div>
  );
};
