import React, { useEffect, useRef, useState } from 'react';
import type { MetaboxFieldDecl } from '../content/types.ts';
import type { MetaboxBridgeRegistry } from './metaboxHelpers.ts';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';

export interface PluginMetaboxPanelProps {
  panelId: string;
  pluginId: string;
  title: string;
  renderRoutePath?: string | null;
  fields: MetaboxFieldDecl[];
  height?: number | null;
  editable: boolean;
  typeKey: string;
  entryId: number | null;
  values: Record<string, unknown>;
  error?: string;
  registry?: MetaboxBridgeRegistry;
  onValuesChange: (panelId: string, next: Record<string, unknown>) => void;
  onMarkDirty: () => void;
}

export const PluginMetaboxPanel: React.FC<PluginMetaboxPanelProps> = ({
  panelId,
  pluginId,
  title,
  renderRoutePath,
  fields,
  height,
  editable,
  typeKey,
  entryId,
  values,
  error,
  registry,
  onValuesChange,
  onMarkDirty,
}) => {
  const { __ } = useI18n();
  const iframeRef = useRef<HTMLIFrameElement | null>(null);
  const [frameHeight, setFrameHeight] = useState<number>(() =>
    height && height >= 120 && height <= 2000 ? height : 260,
  );
  const onValuesChangeRef = useRef(onValuesChange);
  onValuesChangeRef.current = onValuesChange;
  const onMarkDirtyRef = useRef(onMarkDirty);
  onMarkDirtyRef.current = onMarkDirty;

  useEffect(() => {
    if (height && height >= 120 && height <= 2000) setFrameHeight(height);
  }, [height]);

  useEffect(() => {
    const iframe = iframeRef.current;
    if (!iframe || !registry || !renderRoutePath) return;
    registry.registerIframe(panelId, iframe);
    const onMessage = (event: MessageEvent) => {
      if (event.origin !== window.location.origin) return;
      if (!iframe.contentWindow || event.source !== iframe.contentWindow) return;
      const data = event.data;
      if (!data || typeof data !== 'object') return;
      const msg = data as { type?: unknown; height?: unknown; data?: unknown; dirty?: unknown };
      if (msg.type === 'od:resize' && typeof msg.height === 'number' && Number.isFinite(msg.height)) {
        setFrameHeight(Math.max(120, Math.min(2000, Math.round(msg.height))));
      } else if (msg.type === 'od:metabox:state' && msg.data && typeof msg.data === 'object' && !Array.isArray(msg.data)) {
        const nextObj = msg.data as Record<string, unknown>;
        registry.updateIframeState(panelId, nextObj);
        onValuesChangeRef.current(panelId, nextObj);
        if (msg.dirty !== false) onMarkDirtyRef.current();
      }
    };
    window.addEventListener('message', onMessage);
    return () => {
      window.removeEventListener('message', onMessage);
      registry.unregisterIframe(panelId, iframe);
    };
  }, [panelId, registry, renderRoutePath, entryId, typeKey]);

  const updateField = (key: string, nextVal: unknown) => {
    if (!editable) return;
    const next = { ...values, [key]: nextVal };
    registry?.setNativeValues(panelId, next);
    onValuesChange(panelId, next);
    onMarkDirty();
  };

  const iframeSrc = renderRoutePath
    ? `${renderRoutePath}${renderRoutePath.includes('?') ? '&' : '?'}entry_id=${entryId ?? ''}&content_type=${encodeURIComponent(typeKey)}&editable=${editable ? '1' : '0'}&panel_id=${encodeURIComponent(panelId)}`
    : null;
  const frameTitle = metadataLabel({ title }, 'title', title);

  return (
    <div className="space-y-3" data-testid={`metabox-panel-${panelId}`} data-plugin-id={pluginId}>
      {!editable && (
        <p className="inline-block rounded bg-zinc-100 px-2 py-0.5 text-[11px] font-medium text-zinc-600">
          {__("Read-only")}
        </p>
      )}
      {error && (
        <div
          role="alert"
          data-testid={`metabox-error-${panelId}`}
          className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-800"
        >
          {error}
        </div>
      )}
      {fields.length > 0 && (
        <div className="space-y-2.5">
          {fields.map(field => {
            const val = values[field.key] !== undefined ? values[field.key] : field.default_value;
            const fieldLabel = metadataLabel(field, 'label', field.label);
            const ph = field.placeholder ?? undefined;
            const helpText = field.help ?? null;
            const inputId = `metabox-${panelId}-${field.key}`;
            if (field.field_type === 'checkbox') {
              return (
                <label key={field.key} htmlFor={inputId} className="flex items-center gap-2 text-xs font-medium text-zinc-800">
                  <input
                    id={inputId}
                    type="checkbox"
                    disabled={!editable}
                    checked={Boolean(val)}
                    onChange={e => updateField(field.key, e.target.checked)}
                    data-testid={`metabox-field-${panelId}-${field.key}`}
                    className="rounded border-zinc-300"
                  />
                  <span>{fieldLabel}</span>
                </label>
              );
            }
            if (field.field_type === 'textarea') {
              return (
                <label key={field.key} htmlFor={inputId} className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{fieldLabel}{field.required ? ' *' : ''}</span>
                  <textarea
                    id={inputId}
                    rows={3}
                    disabled={!editable}
                    placeholder={ph}
                    value={typeof val === 'string' ? val : (val == null ? '' : String(val))}
                    onChange={e => updateField(field.key, e.target.value)}
                    data-testid={`metabox-field-${panelId}-${field.key}`}
                    className="w-full rounded-md border border-zinc-300 bg-white px-2.5 py-1.5 text-sm text-zinc-900 disabled:bg-zinc-50"
                  />
                  {helpText && <span className="text-[11px] font-normal text-zinc-500">{helpText}</span>}
                </label>
              );
            }
            if (field.field_type === 'select') {
              const strVal = typeof val === 'string' ? val : (field.options?.[0]?.value ?? '');
              return (
                <label key={field.key} htmlFor={inputId} className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{fieldLabel}{field.required ? ' *' : ''}</span>
                  <select
                    id={inputId}
                    disabled={!editable}
                    value={strVal}
                    onChange={e => updateField(field.key, e.target.value)}
                    data-testid={`metabox-field-${panelId}-${field.key}`}
                    className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 disabled:bg-zinc-50"
                  >
                    {(field.options ?? []).map(opt => (
                      <option key={opt.value} value={opt.value}>{metadataLabel(opt, 'label', opt.label)}</option>
                    ))}
                  </select>
                  {helpText && <span className="text-[11px] font-normal text-zinc-500">{helpText}</span>}
                </label>
              );
            }
            if (field.field_type === 'number') {
              return (
                <label key={field.key} htmlFor={inputId} className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{fieldLabel}{field.required ? ' *' : ''}</span>
                  <input
                    id={inputId}
                    type="number"
                    step="any"
                    disabled={!editable}
                    placeholder={ph}
                    value={val == null ? '' : String(val)}
                    onChange={e => {
                      const raw = e.target.value;
                      updateField(field.key, raw === '' ? '' : Number(raw));
                    }}
                    data-testid={`metabox-field-${panelId}-${field.key}`}
                    className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 disabled:bg-zinc-50"
                  />
                  {helpText && <span className="text-[11px] font-normal text-zinc-500">{helpText}</span>}
                </label>
              );
            }
            return (
              <label key={field.key} htmlFor={inputId} className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                <span>{fieldLabel}{field.required ? ' *' : ''}</span>
                <input
                  id={inputId}
                  type="text"
                  disabled={!editable}
                  placeholder={ph}
                  value={val == null ? '' : String(val)}
                  onChange={e => updateField(field.key, e.target.value)}
                  data-testid={`metabox-field-${panelId}-${field.key}`}
                  className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 disabled:bg-zinc-50"
                />
                {helpText && <span className="text-[11px] font-normal text-zinc-500">{helpText}</span>}
              </label>
            );
          })}
        </div>
      )}
      {iframeSrc && (
        <iframe
          ref={iframeRef}
          src={iframeSrc}
          title={frameTitle}
          data-testid={`metabox-iframe-${panelId}`}
          className="w-full rounded-md border border-zinc-200 bg-white"
          style={{ height: `${frameHeight}px` }}
        />
      )}
    </div>
  );
};
