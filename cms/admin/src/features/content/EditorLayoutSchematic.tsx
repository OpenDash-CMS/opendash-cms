import React from 'react';
import { AdminBadge, AdminSubPanel } from '../../components/AdminPrimitives.tsx';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { __, useI18n } from '../../i18n/index.tsx';
import type { EditorLayoutConfigV1, PanelDefinition } from './types.ts';

type SchematicRegionKey = keyof EditorLayoutConfigV1['regions'];

interface EditorLayoutSchematicProps {
  layout: EditorLayoutConfigV1;
  panels: PanelDefinition[];
}

export const EditorLayoutSchematic: React.FC<EditorLayoutSchematicProps> = ({
  layout,
  panels,
}) => {
  useI18n();
  const panelMap = new Map(panels.map(panel => [panel.panel_id, panel]));

  const renderSchematicRegion = (region: SchematicRegionKey) => {
    const items = layout.regions[region];
    return (
      <div
        key={region}
        data-schematic-region={region}
        className="rounded-lg border border-zinc-200 bg-white/90 p-2.5"
      >
        <div className="mb-1.5 flex items-center justify-between gap-2 text-[11px] font-semibold uppercase tracking-wide text-zinc-600">
          <span>{enumLabel(region)}</span>
          <span className="tabular-nums text-zinc-400">{items.length}</span>
        </div>
        {items.length === 0 ? (
          <p className="text-[11px] italic text-zinc-400">{__("No panels assigned")}</p>
        ) : (
          <div className="flex flex-wrap gap-1.5">
            {items.map(item => {
              const title = panelMap.get(item.panel_id)?.title ?? item.panel_id;
              return (
                <AdminBadge
                  key={item.panel_id}
                  tone={item.enabled ? 'neutral' : 'warning'}
                  className={item.enabled ? '' : 'opacity-65 line-through'}
                >
                  {title}
                </AdminBadge>
              );
            })}
          </div>
        )}
      </div>
    );
  };

  return (
    <AdminSubPanel className="space-y-2.5" data-testid="editor-layout-schematic">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h4 className="text-xs font-semibold uppercase tracking-wide text-zinc-700">
          {__("Live editor layout preview")}
        </h4>
        <span className="text-[11px] text-zinc-500">
          {__("2-column editor structure reflecting panel visibility and order")}
        </span>
      </div>
      <div className="grid grid-cols-1 gap-2.5 lg:grid-cols-[minmax(0,2fr)_minmax(220px,1fr)]">
        <div className="space-y-2">
          {(['main_top', 'main_primary', 'main_bottom'] as const).map(renderSchematicRegion)}
        </div>
        <div>{renderSchematicRegion('sidebar')}</div>
      </div>
    </AdminSubPanel>
  );
};
