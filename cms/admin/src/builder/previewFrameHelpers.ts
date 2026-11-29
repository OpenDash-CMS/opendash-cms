import { useEffect, useState, type RefObject } from 'react';

export function previewScale(available: number, width: number): number {
  return Number.isFinite(available) && available > 0 && width > 0 ? Math.min(1, available / width) : 1;
}

export function usePreviewScale(ref: RefObject<HTMLElement>, width: number, enabled: boolean): number {
  const [scale, setScale] = useState(1);
  useEffect(() => {
    const node = ref.current;
    if (!node || !enabled) { setScale(1); return; }
    const measure = () => setScale(previewScale(node.clientWidth, width));
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, [ref, width, enabled]);
  return scale;
}

export function sameSitePreviewHref(raw: string, origin: string): URL | null {
  try {
    const url = new URL(raw, origin);
    return url.origin === origin && /^https?:$/.test(url.protocol) ? url : null;
  } catch { return null; }
}
