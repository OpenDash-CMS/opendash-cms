import { useCallback, useRef, useState } from 'react';
import { listPluginPages, type PluginAdminPageItem } from '../../api/plugins.ts';

export function usePluginPages() {
  const [pluginPages, setPluginPages] = useState<PluginAdminPageItem[]>([]);
  const [pluginPagesLoaded, setPluginPagesLoaded] = useState(false);
  const reqIdRef = useRef(0);

  const loadPluginPages = useCallback(async () => {
    const reqId = ++reqIdRef.current;
    try {
      const items = await listPluginPages();
      if (reqId === reqIdRef.current) {
        setPluginPages(items);
        setPluginPagesLoaded(true);
      }
    } catch {
      if (reqId === reqIdRef.current) {
        setPluginPages([]);
        setPluginPagesLoaded(true);
      }
    }
  }, []);

  const clearPluginPages = useCallback(() => {
    reqIdRef.current += 1;
    setPluginPages([]);
    setPluginPagesLoaded(false);
  }, []);

  return { pluginPages, pluginPagesLoaded, loadPluginPages, clearPluginPages };
}
