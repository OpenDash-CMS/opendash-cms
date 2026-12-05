import React, { useEffect, useRef, useState } from 'react';
import type { PluginAdminPageItem } from '../../api/plugins.ts';
import { AdminAlert } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import { DeclarativePluginUi } from './DeclarativePluginUi.tsx';

export interface PluginAdminPageViewProps {
  pluginId?: string;
  pageKey?: string;
  pluginPages: PluginAdminPageItem[];
  pagesLoaded: boolean;
  csrfToken: string | null;
  onUnauthorized: () => void;
  onNavigateHash: (hash: string) => void;
}

const MIN_FRAME_HEIGHT = 240;
const MAX_FRAME_HEIGHT = 4000;
const DEFAULT_FRAME_HEIGHT = 640;

export const PluginAdminPageView: React.FC<PluginAdminPageViewProps> = ({
  pluginId,
  pageKey,
  pluginPages,
  pagesLoaded,
  csrfToken,
  onUnauthorized,
  onNavigateHash,
}) => {
  const { __ } = useI18n();
  const iframeRef = useRef<HTMLIFrameElement | null>(null);
  const navigateRef = useRef(onNavigateHash);
  navigateRef.current = onNavigateHash;
  const [frameHeight, setFrameHeight] = useState(DEFAULT_FRAME_HEIGHT);

  const page = pluginId && pageKey
    ? pluginPages.find(item => item.plugin_id === pluginId && item.local_key === pageKey) ?? null
    : null;

  useEffect(() => {
    setFrameHeight(DEFAULT_FRAME_HEIGHT);
  }, [pluginId, pageKey, page?.route_path]);

  useEffect(() => {
    if (!page || page.render_mode !== 'iframe') return;
    const onMessage = (event: MessageEvent) => {
      if (event.origin !== window.location.origin) return;
      const win = iframeRef.current?.contentWindow;
      if (!win || event.source !== win) return;
      const data = event.data;
      if (!data || typeof data !== 'object') return;
      const msg = data as { type?: unknown; height?: unknown; hash?: unknown };
      if (msg.type === 'od:resize' && typeof msg.height === 'number' && Number.isFinite(msg.height)) {
        const clamped = Math.max(MIN_FRAME_HEIGHT, Math.min(MAX_FRAME_HEIGHT, Math.round(msg.height)));
        setFrameHeight(clamped);
      } else if (msg.type === 'od:navigate' && typeof msg.hash === 'string' && msg.hash.startsWith('#/')) {
        navigateRef.current(msg.hash);
      }
    };
    window.addEventListener('message', onMessage);
    return () => window.removeEventListener('message', onMessage);
  }, [page]);

  if (!pagesLoaded) {
    return (
      <p role="status" className="text-sm text-zinc-500">
        {__("Loading plugin page…")}
      </p>
    );
  }

  if (!page) {
    return (
      <AdminAlert tone="error">
        {__("Plugin page not found or access denied.")}
      </AdminAlert>
    );
  }

  if (page.render_mode === 'declarative') {
    const titleText = metadataLabel(page, 'title', page.title);
    return (
      <div className="space-y-4" data-testid={`plugin-page-declarative-${page.plugin_id}-${page.local_key}`}>
        <div className="border-b border-zinc-200 pb-3">
          <h2 className="text-base font-semibold text-zinc-950">{titleText}</h2>
        </div>
        <DeclarativePluginUi
          key={`${page.plugin_id}:${page.local_key}:${page.route_id ?? 'default'}`}
          pluginId={page.plugin_id}
          routeId={page.route_id ?? undefined}
          initialScreenId={page.screen_id ?? undefined}
          csrfToken={csrfToken}
          onUnauthorized={onUnauthorized}
        />
      </div>
    );
  }

  if (!page.route_path) {
    return (
      <AdminAlert tone="error">
        {__("Plugin page route is not configured.")}
      </AdminAlert>
    );
  }

  const frameTitle = metadataLabel(page, 'title', page.title);
  return (
    <div className="space-y-3" data-testid={`plugin-page-iframe-wrap-${page.plugin_id}-${page.local_key}`}>
      <div className="border-b border-zinc-200 pb-3">
        <h2 className="text-base font-semibold text-zinc-950">{frameTitle}</h2>
      </div>
      <iframe
        ref={iframeRef}
        src={page.route_path}
        title={frameTitle}
        data-testid={`plugin-page-iframe-${page.plugin_id}-${page.local_key}`}
        className="w-full rounded-lg border border-zinc-200 bg-white"
        style={{ height: `${frameHeight}px` }}
      />
    </div>
  );
};
