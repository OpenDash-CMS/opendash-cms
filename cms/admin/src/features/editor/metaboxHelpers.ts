import { runPluginAction } from '../../api/plugins.ts';
import type {
  ContentEntryRecord,
  EffectiveEditorConfigProjection,
  EffectivePanelProjection,
} from '../content/types.ts';

export interface PendingMetaboxState {
  valuesByPanel: Record<string, Record<string, unknown>>;
  errorsByPanel: Record<string, string>;
}

const pendingStore = new Map<string, PendingMetaboxState>();

export const metaboxPendingStore = {
  key(typeKey: string, entryId: number): string {
    return `${typeKey}:${entryId}`;
  },
  set(typeKey: string, entryId: number, state: PendingMetaboxState): void {
    pendingStore.set(`${typeKey}:${entryId}`, state);
  },
  take(typeKey: string, entryId: number): PendingMetaboxState | null {
    const k = `${typeKey}:${entryId}`;
    const found = pendingStore.get(k) ?? null;
    if (found) pendingStore.delete(k);
    return found;
  },
  clear(): void {
    pendingStore.clear();
  },
};

export interface PluginMetaboxPanelInfo {
  panelId: string;
  pluginId: string;
  saveActionId: string | null;
  renderRoutePath: string | null;
  editable: boolean;
}

export function collectPluginMetaboxPanels(
  config: EffectiveEditorConfigProjection,
): PluginMetaboxPanelInfo[] {
  const all: EffectivePanelProjection[] = [
    ...config.regions.main_top,
    ...config.regions.main_primary,
    ...config.regions.main_bottom,
    ...config.regions.sidebar,
  ];
  const out: PluginMetaboxPanelInfo[] = [];
  for (const proj of all) {
    if (!proj.placement.enabled || proj.panel.kind.kind !== 'plugin_metabox') continue;
    out.push({
      panelId: proj.panel.panel_id,
      pluginId: proj.panel.kind.plugin_id,
      saveActionId: proj.panel.kind.save_action_id ?? null,
      renderRoutePath: proj.panel.kind.render_route_path ?? null,
      editable: proj.panel.kind.editable,
    });
  }
  return out;
}

interface RegisteredIframe {
  iframe: HTMLIFrameElement;
  state: Record<string, unknown>;
  waiters: Array<() => void>;
}

export class MetaboxBridgeRegistry {
  private nativeValues = new Map<string, Record<string, unknown>>();
  private iframes = new Map<string, RegisteredIframe>();

  clear(): void {
    this.nativeValues.clear();
    this.iframes.clear();
  }

  hydrateValues(valuesByPanel: Record<string, Record<string, unknown>>): void {
    this.nativeValues.clear();
    for (const [panelId, data] of Object.entries(valuesByPanel)) {
      this.nativeValues.set(panelId, { ...data });
    }
  }

  setNativeValues(panelId: string, values: Record<string, unknown>): void {
    this.nativeValues.set(panelId, { ...values });
  }

  registerIframe(panelId: string, iframe: HTMLIFrameElement): void {
    const existing = this.iframes.get(panelId);
    this.iframes.set(panelId, {
      iframe,
      state: existing?.state ?? {},
      waiters: [],
    });
  }

  unregisterIframe(panelId: string, iframe: HTMLIFrameElement): void {
    const existing = this.iframes.get(panelId);
    if (existing && existing.iframe === iframe) {
      for (const resolve of existing.waiters) resolve();
      this.iframes.delete(panelId);
    }
  }

  updateIframeState(panelId: string, data: Record<string, unknown>): void {
    const existing = this.iframes.get(panelId);
    if (!existing) return;
    existing.state = { ...data };
    const waiters = existing.waiters.splice(0, existing.waiters.length);
    for (const resolve of waiters) resolve();
  }

  async flushAll(
    currentNative: Record<string, Record<string, unknown>>,
    timeoutMs = 250,
  ): Promise<Record<string, Record<string, unknown>>> {
    const merged: Record<string, Record<string, unknown>> = {};
    for (const [panelId, vals] of Object.entries(currentNative)) {
      merged[panelId] = { ...vals };
    }
    for (const [panelId, vals] of this.nativeValues.entries()) {
      merged[panelId] = { ...(merged[panelId] ?? {}), ...vals };
    }

    const flushTasks: Array<Promise<void>> = [];
    for (const [panelId, reg] of this.iframes.entries()) {
      const win = reg.iframe.contentWindow;
      if (!win) continue;
      flushTasks.push(
        new Promise<void>((resolve) => {
          let settled = false;
          const finish = () => {
            if (settled) return;
            settled = true;
            window.clearTimeout(timer);
            resolve();
          };
          const timer = window.setTimeout(finish, timeoutMs);
          reg.waiters.push(finish);
          try {
            win.postMessage({ type: 'od:metabox:requestState', panelId }, window.location.origin);
          } catch {
            finish();
          }
        }).then(() => {
          merged[panelId] = { ...(merged[panelId] ?? {}), ...reg.state };
        }),
      );
    }
    if (flushTasks.length > 0) await Promise.all(flushTasks);
    return merged;
  }

  notifyEntrySaved(entry: ContentEntryRecord): void {
    const payload = {
      type: 'od:entry:saved',
      entry: {
        id: entry.id,
        content_type_key: entry.content_type_key,
        slug: entry.slug,
        title: entry.title,
        version: entry.version,
      },
    };
    for (const reg of this.iframes.values()) {
      try {
        reg.iframe.contentWindow?.postMessage(payload, window.location.origin);
      } catch {
        // Ignore detached iframe postMessage failure.
      }
    }
  }
}

export async function runMetaboxSaveActions(
  config: EffectiveEditorConfigProjection,
  entry: ContentEntryRecord,
  valuesByPanel: Record<string, Record<string, unknown>>,
  csrfToken: string,
  fallbackError: string,
): Promise<{ errors: Record<string, string> }> {
  const errors: Record<string, string> = {};
  const panels = collectPluginMetaboxPanels(config);
  for (const panel of panels) {
    if (!panel.editable || !panel.saveActionId) continue;
    const panelData = valuesByPanel[panel.panelId] ?? {};
    try {
      const res = await runPluginAction(
        panel.pluginId,
        panel.saveActionId,
        {
          panel_id: panel.panelId,
          entry_id: entry.id,
          content_type_key: entry.content_type_key,
          slug: entry.slug,
          title: entry.title,
          values: entry.values,
          data: panelData,
        },
        csrfToken,
      );
      if (!res.success) {
        errors[panel.panelId] = res.error || res.code || fallbackError;
      }
    } catch (err) {
      errors[panel.panelId] = err instanceof Error ? err.message : fallbackError;
    }
  }
  return { errors };
}

export function applyMetaboxSaveOutcome(opts: {
  typeKey: string;
  entryId: number | null;
  navigateOnCreate: boolean;
  savedEntry: ContentEntryRecord;
  flushedMetabox: Record<string, Record<string, unknown>>;
  errors: Record<string, string>;
  hasNewerChanges: boolean;
  listHashPrefix: string;
  messages: { mbFailed: string; snapshot: string; ok: string };
  setMetaboxValues: (v: Record<string, Record<string, unknown>>) => void;
  setMetaboxErrors: (e: Record<string, string>) => void;
  setMetaboxDirty: (d: boolean) => void;
  setDirty: (d: boolean) => void;
  onDirtyChange: (d: boolean) => void;
  setStatusNote: (s: string | null) => void;
  onNavigateHash: (h: string) => void;
}): number {
  const mbFailed = Object.keys(opts.errors).length > 0;
  if (opts.entryId === null && opts.navigateOnCreate) {
    if (mbFailed) {
      metaboxPendingStore.set(opts.typeKey, opts.savedEntry.id, {
        valuesByPanel: opts.flushedMetabox,
        errorsByPanel: opts.errors,
      });
    }
    opts.setStatusNote(mbFailed ? opts.messages.mbFailed : opts.messages.ok);
    opts.onNavigateHash(`${opts.listHashPrefix}/${opts.savedEntry.id}/edit`);
    return opts.savedEntry.id;
  }
  opts.setMetaboxValues(opts.flushedMetabox);
  opts.setMetaboxErrors(opts.errors);
  opts.setMetaboxDirty(mbFailed);
  if (mbFailed) {
    opts.setDirty(true);
    opts.onDirtyChange(true);
  }
  opts.setStatusNote(mbFailed ? opts.messages.mbFailed : opts.hasNewerChanges ? opts.messages.snapshot : opts.messages.ok);
  return opts.savedEntry.id;
}
