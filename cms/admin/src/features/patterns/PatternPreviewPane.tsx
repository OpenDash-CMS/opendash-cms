import { useEffect, useRef, useState } from 'react';
import * as builder from '../../api/builder.ts';
import { BuilderPreviewFrame } from '../../builder/BuilderPreviewFrame.tsx';
import type { BuilderDocument, BuilderViewport } from '../../builder/document.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';

interface PatternPreviewPaneProps {
  active: boolean;
  patternId: number;
  document: BuilderDocument | null;
  jsonError: string | null;
  csrfToken: string | null;
  onApiError: (cause: unknown, fallback: string) => void;
}

const VIEWPORTS: Array<{ id: BuilderViewport; label: () => string }> = [
  { id: 'desktop', label: () => __("Desktop") },
  { id: 'tablet', label: () => __("Tablet") },
  { id: 'mobile', label: () => __("Mobile") },
];

export function PatternPreviewPane({
  active,
  patternId,
  document,
  jsonError,
  csrfToken,
  onApiError,
}: PatternPreviewPaneProps) {
  const [viewport, setViewport] = useState<BuilderViewport>('desktop');
  const [previewHtml, setPreviewHtml] = useState('');
  const [loading, setLoading] = useState(false);
  const [previewError, setPreviewError] = useState('');
  const [refreshTick, setRefreshTick] = useState(0);
  const seqRef = useRef(0);
  const lastRefreshRef = useRef(0);
  const docJson = document ? JSON.stringify(document) : '';

  useEffect(() => {
    if (!active || !csrfToken || !document || jsonError) return;
    const seq = ++seqRef.current;
    const controller = new AbortController();
    const immediate = !previewHtml || refreshTick !== lastRefreshRef.current;
    lastRefreshRef.current = refreshTick;
    const timer = window.setTimeout(() => {
      setLoading(true);
      setPreviewError('');
      void builder.previewEntryBuilder('pattern', patternId, document, csrfToken, controller.signal)
        .then(result => {
          if (controller.signal.aborted || seq !== seqRef.current) return;
          setPreviewHtml(result.html);
        })
        .catch(cause => {
          if (controller.signal.aborted || seq !== seqRef.current) return;
          const msg = cause instanceof Error ? cause.message : __("Could not render live preview.");
          setPreviewError(msg);
          onApiError(cause, __("Could not render live preview."));
        })
        .finally(() => {
          if (seq === seqRef.current) setLoading(false);
        });
    }, immediate ? 0 : 350);

    return () => {
      window.clearTimeout(timer);
      controller.abort();
    };
  }, [active, patternId, docJson, jsonError, csrfToken, refreshTick]);

  return (
    <div className="space-y-3" data-testid="pattern-live-preview-pane">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="inline-flex flex-wrap items-center gap-1.5" role="group" aria-label={__("Preview viewport")}>
          {VIEWPORTS.map(item => (
            <AdminButton
              key={item.id}
              variant={viewport === item.id ? 'primary' : 'secondary'}
              size="sm"
              aria-pressed={viewport === item.id}
              data-testid={`pattern-preview-viewport-${item.id}`}
              onClick={() => setViewport(item.id)}
            >
              {item.label()}
            </AdminButton>
          ))}
        </div>
        <AdminButton
          variant="secondary"
          size="sm"
          loading={loading}
          disabled={!document || Boolean(jsonError) || !csrfToken}
          data-testid="pattern-preview-refresh"
          onClick={() => setRefreshTick(v => v + 1)}
        >
          {__("Refresh preview")}
        </AdminButton>
      </div>

      {jsonError && (
        <AdminAlert tone="error">
          {__("Fix the Builder JSON syntax or schema errors before previewing.")}
        </AdminAlert>
      )}
      {previewError && <AdminAlert tone="error">{previewError}</AdminAlert>}

      {!jsonError && previewHtml ? (
        <div className="overflow-hidden rounded-lg border border-zinc-200 bg-zinc-100/70 p-2 sm:p-3">
          <BuilderPreviewFrame
            html={previewHtml}
            viewport={viewport}
            interactive={false}
            allowTrustedScripts={true}
            title={__("Pattern live preview")}
            onApiError={onApiError}
            className="w-full"
            frameClassName="!h-[480px] !border border-zinc-200 rounded-md"
          />
        </div>
      ) : !jsonError ? (
        <div className="rounded-lg border border-dashed border-zinc-200 bg-zinc-50/50 px-4 py-12 text-center text-sm text-zinc-500">
          {loading ? __("Rendering live preview…") : __("Live preview updates automatically as you edit.")}
        </div>
      ) : null}
    </div>
  );
}
