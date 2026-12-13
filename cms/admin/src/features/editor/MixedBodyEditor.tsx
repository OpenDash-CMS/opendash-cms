import { policyProjection } from './mixedBodyCodec.ts';
import { allowsChange } from '../../builder/document/nodePolicy.ts';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { Editor } from 'tinymce';
import type { BlockCatalogItemDto } from '../../types.ts';
import { editorDraftStore } from './EditorDraftStore.ts';
import { useUnfilteredHtmlEnabled } from '../../auth/unfilteredHtmlContext.tsx';
import { getBlockSchemas } from '../../api/builder.ts';
import { useI18n } from '../../i18n/index.tsx';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useConfirmDialog } from '../../components/useConfirmDialog.ts';
import { TinyMceEditor } from '../../fields/controls/TinyMceEditor.tsx';
import { cleanRichText, sanitizeRichHtmlForVisual, registerRichTextFlush } from '../../fields/controls/richTextHtml.ts';
import { BLOCK_BODY_BYTES } from './mixedBodyCodec.ts';
import {
  bodySlotLabel,
  refreshProjectionLabels,
  bindProjection,
  extractMixedBody,
  projectMixedBody,
  resolveMixedBodyMedia,
} from './mixedBodyProjection.ts';

export interface MixedBodyEditorProps {
  value: string;
  onChange: (body: string) => void;
  disabled: boolean;
  csrfToken: string | null;
  scopeKey: string;
  discardEpoch?: number;
  onSourceDirtyChange?: (dirty: boolean) => void;
  onOpenBuilder?: () => void;
  canOpenBuilder?: boolean;
}

export function MixedBodyEditor({
  value,
  onChange,
  disabled,
  csrfToken,
  scopeKey,
  discardEpoch = 0,
  onSourceDirtyChange,
  onOpenBuilder,
  canOpenBuilder = false,
}: MixedBodyEditorProps) {
  const { __, metadataEpoch } = useI18n();
  const { confirm: confirmDialog, confirmDialogNode } = useConfirmDialog();
  const unfiltered = useUnfilteredHtmlEnabled();
  const labels = {
    content: __('Content'),
    text: __('Text'),
    add: __('Add text'),
    preserved: __('Preserved Builder region'),
    html: 'HTML',
  };
  const recoveryKey = scopeKey;
  const retainedSource = (canonical: string, knownCatalog?: BlockCatalogItemDto[]): string => {
    try {
      const saved = JSON.parse(editorDraftStore.getPendingRichText(recoveryKey) ?? 'null');
      if (
        saved?.canonical === canonical &&
        typeof saved.source === 'string' &&
        Array.isArray(saved.keys) &&
        Array.isArray(saved.edits) &&
        new TextEncoder().encode(saved.source).length <= BLOCK_BODY_BYTES
      ) {
        if (!knownCatalog) return saved.source;
        const probe = projectMixedBody(saved.source, knownCatalog, { unfiltered });
        const keys = probe.slots.map(slot =>
          JSON.stringify({
            id: slot.block?.payload.id,
            path: slot.path,
            start: slot.start,
            end: slot.end,
            insertion: slot.insertion,
          }),
        );
        if (JSON.stringify(keys) === JSON.stringify(saved.keys) && keys.length === saved.edits.length) {
          return saved.source;
        }
      }
    } catch {
      /* Never replace a canonical draft with unbound recovery data. */
    }
    return canonical;
  };

  const [catalog, setCatalog] = useState<BlockCatalogItemDto[]>([]);
  const [catalogError, setCatalogError] = useState(false);
  const [ready, setReady] = useState(false);
  const [loadSeq, setLoadSeq] = useState(0);
  const [base, setBase] = useState(value);
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState('');
  const [sourceToken, setSourceToken] = useState('');
  const [sourceValue, setSourceValue] = useState('');
  const editor = useRef<Editor | null>(null);
  const lastEmitted = useRef(value);
  const invalid = useRef(false);
  const sourceDirty = useRef(false);
  const replacing = useRef(false);
  replacing.current = value !== lastEmitted.current;
  const latestChange = useRef(onChange);
  latestChange.current = onChange;
  const onSourceDirtyChangeRef = useRef(onSourceDirtyChange);
  onSourceDirtyChangeRef.current = onSourceDirtyChange;
  const prevDiscardEpochRef = useRef(discardEpoch);

  const setSourceDirtyState = (next: boolean) => {
    sourceDirty.current = next;
    onSourceDirtyChangeRef.current?.(next);
  };

  const projection = useMemo(
    () => (ready ? projectMixedBody(base, catalog, { unfiltered }) : null),
    [base, catalog, revision, ready, unfiltered],
  );

  useEffect(() => {
    const root = editor.current?.getBody();
    if (root && projection) refreshProjectionLabels(projection, root, labels);
  }, [metadataEpoch, __, projection]);

  useEffect(() => {
    let live = true;
    void Promise.all([
      getBlockSchemas().catch(() => {
        if (live) setCatalogError(true);
        return [];
      }),
      resolveMixedBodyMedia(value),
    ])
      .then(async ([items]) => {
        await resolveMixedBodyMedia(retainedSource(lastEmitted.current));
        if (live) {
          setCatalog(items);
          setBase(retainedSource(lastEmitted.current, items));
          setReady(true);
        }
      })
      .catch(() => {
        if (live) setError(__('Could not resolve an image. Original content is retained.'));
      });
    return () => {
      live = false;
    };
  }, [loadSeq]);

  useEffect(() => {
    let live = true;
    if (value !== lastEmitted.current) {
      invalid.current = true;
      void resolveMixedBodyMedia(value)
        .then(() => {
          if (!live) return;
          setBase(value);
          lastEmitted.current = value;
          invalid.current = false;
          setError('');
          setSourceToken('');
          setSourceValue('');
          setSourceDirtyState(false);
        })
        .catch(() => {
          if (live) setError(__('Could not resolve an image. Original content is retained.'));
        });
    }
    return () => {
      live = false;
    };
  }, [value]);

  useEffect(() => {
    if (discardEpoch === prevDiscardEpochRef.current) return;
    prevDiscardEpochRef.current = discardEpoch;
    invalid.current = false;
    lastEmitted.current = value;
    setBase(value);
    setSourceToken('');
    setSourceValue('');
    setError('');
    setSourceDirtyState(false);
    setRevision(n => n + 1);
  }, [discardEpoch, value]);

  useEffect(
    () =>
      registerRichTextFlush(() => {
        if (sourceDirty.current) {
          setError(__('Apply the HTML edit before saving.'));
          return false;
        }
        return !invalid.current && !replacing.current;
      }),
    [],
  );

  const slotKeys = () =>
    projection?.slots.map(slot =>
      JSON.stringify({
        id: slot.block?.payload.id,
        path: slot.path,
        start: slot.start,
        end: slot.end,
        insertion: slot.insertion,
      }),
    ) ?? [];

  const retainPending = (pendingSource?: { token: string; html: string }) => {
    const root = editor.current?.getBody();
    if (!root || !projection) return;
    // Recovery is RAM-only and shares the draft authority/clear lifecycle. No DOM tokens are retained.
    const edits = projection.slots.map(slot =>
      pendingSource?.token === slot.token
        ? pendingSource.html
        : root.querySelector(`[data-od-slot="${slot.token}"]`)?.innerHTML ?? slot.value,
    );
    try {
      editorDraftStore.setPendingRichText(
        recoveryKey,
        JSON.stringify({ source: projection.source, canonical: lastEmitted.current, keys: slotKeys(), edits }),
      );
    } catch {
      /* Live editor remains available. */
    }
  };

  const commit = () => {
    const root = editor.current?.getBody();
    if (!root || !projection || disabled) return;
    if (replacing.current) throw new Error('The entry content is being replaced. Wait for the current version.');
    try {
      const next = extractMixedBody(projection, root, { unfiltered });
      if ((projection.source.includes('edit_policy') || next.includes('edit_policy'))
        && !allowsChange(policyProjection(projection.source), policyProjection(next))) {
        throw new Error(__("This change would affect a protected block."));
      }
      invalid.current = false;
      setError('');
      lastEmitted.current = next;
      latestChange.current(next);
      try {
        editorDraftStore.deletePendingRichText(recoveryKey);
      } catch {
        /* optional recovery storage */
      }
    } catch (cause) {
      invalid.current = true;
      setError(String(cause));
      retainPending();
      throw cause;
    }
  };

  const handleSelectSlot = async (nextToken: string) => {
    if (!projection || nextToken === sourceToken) return;
    if (sourceDirty.current) {
      const confirmed = await confirmDialog({
        title: __('Confirm action'),
        description: __('Discard unapplied HTML edits in this slot?'),
        confirmLabel: __('Confirm'),
        cancelLabel: __('Cancel'),
        tone: 'danger',
      });
      if (!confirmed) return;
    }
    setSourceDirtyState(false);
    setError('');
    if (!invalid.current) {
      try {
        editorDraftStore.deletePendingRichText(recoveryKey);
      } catch {
        /* optional */
      }
    }
    setSourceToken(nextToken);
    const slot = projection.slots.find(item => item.token === nextToken);
    setSourceValue(
      slot
        ? editor.current?.getBody().querySelector(`[data-od-slot="${slot.token}"]`)?.innerHTML ?? slot.value
        : '',
    );
  };

  const handleCancelHtmlEdit = () => {
    setSourceToken('');
    setSourceValue('');
    setError('');
    setSourceDirtyState(false);
    if (!invalid.current) {
      try {
        editorDraftStore.deletePendingRichText(recoveryKey);
      } catch {
        /* optional */
      }
    }
  };

  if (!projection) {
    return (
      <div role="status" className="rounded-lg border border-zinc-200 bg-zinc-50 p-3 text-xs text-zinc-600">
        {error ? __('Could not resolve an image. Your original content is retained.') : __('Loading text editor…')}
        {error && (
          <AdminButton
            variant="secondary"
            size="sm"
            className="ml-2"
            onClick={() => {
              setError('');
              setLoadSeq(n => n + 1);
            }}
          >
            {__('Retry')}
          </AdminButton>
        )}
        {error && (
          <textarea
            readOnly
            value={value}
            aria-label={__('Original content')}
            className="mt-2 w-full rounded-lg border border-zinc-300 bg-white p-2 font-mono text-xs text-zinc-900"
          />
        )}
      </div>
    );
  }

  const selected = projection.slots.find(slot => slot.token === sourceToken);

  return (
    <div data-testid="mixed-body-editor" className="min-w-0">
      {(projection.diagnostic || catalogError) && (
        <AdminAlert
          tone="warning"
          role="status"
          className="mb-2 flex flex-wrap items-center justify-between gap-2 text-xs"
        >
          <div className="flex flex-wrap items-center gap-2">
            {catalogError && (
              <AdminButton
                variant="secondary"
                size="sm"
                onClick={() => {
                  setBase(lastEmitted.current);
                  setReady(false);
                  setCatalogError(false);
                  setLoadSeq(n => n + 1);
                }}
              >
                {__('Retry')}
              </AdminButton>
            )}
            <span>
              {projection.diagnostic
                ? __('A damaged Builder region is preserved. Repair it in Studio before editing that region.')
                : __('Block details could not be loaded. Existing blocks are retained.')}
            </span>
          </div>
          {projection.diagnostic && canOpenBuilder && onOpenBuilder && (
            <AdminButton
              variant="secondary"
              size="sm"
              data-testid="mixed-body-open-studio-btn"
              disabled={disabled}
              onClick={onOpenBuilder}
            >
              {__('Open Visual Studio')}
            </AdminButton>
          )}
        </AdminAlert>
      )}
      <TinyMceEditor
        key={`${revision}-${catalog.length}`}
        projected
        hideLabel
        label={__('Content')}
        value={projection.html}
        disabled={disabled || replacing.current}
        csrfToken={csrfToken}
        unfilteredHtml={unfiltered}
        onChange={commit}
        validate={() => !invalid.current && !replacing.current && !sourceDirty.current}
        onReady={instance => {
          editor.current = instance;
          bindProjection(projection, instance.getBody(), { unfiltered });
          queueMicrotask(() => {
            if (!instance.removed) refreshProjectionLabels(projection, instance.getBody(), labels);
          });
          try {
            const saved = JSON.parse(editorDraftStore.getPendingRichText(recoveryKey) ?? 'null');
            if (
              !sourceDirty.current &&
              saved?.source === projection.source &&
              saved.canonical === lastEmitted.current &&
              JSON.stringify(saved.keys) === JSON.stringify(slotKeys()) &&
              Array.isArray(saved.edits) &&
              saved.edits.length === projection.slots.length
            ) {
              saved.edits.forEach((html: unknown, i: number) => {
                if (typeof html === 'string') {
                  const slot = projection.slots[i];
                  const node = instance.getBody().querySelector(`[data-od-slot="${slot.token}"]`);
                  if (node) node.innerHTML = sanitizeRichHtmlForVisual(cleanRichText(html, { unfiltered }), { unfiltered });
                }
              });
              commit();
            }
          } catch {
            /* A mismatched recovery cannot replace the canonical body. */
          }
        }}
      />
      <div className="mt-2 flex flex-wrap gap-2 text-xs">
        <select
          aria-label={__('HTML source')}
          className="h-8 rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-800 focus-visible:outline-2 focus-visible:outline-od-accent"
          disabled={disabled || replacing.current}
          value={sourceToken}
          onChange={event => void handleSelectSlot(event.target.value)}
        >
          <option value="">{__('HTML source')}</option>
          {projection.slots.map((slot, index) => (
            <option key={slot.token} value={slot.token}>
              {index + 1}. {slot.insertion ? __('Add text') : bodySlotLabel(slot, labels)}
            </option>
          ))}
        </select>
      </div>
      {selected && (
        <div className="mt-2 space-y-2">
          <textarea
            aria-label={__('Selected text HTML')}
            value={sourceValue}
            disabled={disabled || replacing.current}
            onChange={event => {
              setSourceDirtyState(true);
              setSourceValue(event.target.value);
              retainPending({ token: sourceToken, html: event.target.value });
            }}
            className="min-h-28 w-full rounded-lg border border-zinc-300 bg-zinc-50/40 p-2.5 font-mono text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
          />
          <div className="flex flex-wrap items-center gap-2">
            <AdminButton
              variant="secondary"
              size="sm"
              disabled={disabled || replacing.current}
              onClick={() => {
                const node = editor.current?.getBody().querySelector(`[data-od-slot="${selected.token}"]`);
                if (!node) return;
                // Shared sanitizer is applied by extraction before any canonical draft update.
                const parsed = new DOMParser().parseFromString(
                  sanitizeRichHtmlForVisual(cleanRichText(sourceValue, { unfiltered }), { unfiltered }),
                  'text/html',
                );
                node.replaceChildren(...Array.from(parsed.body.childNodes));
                try {
                  commit();
                  setSourceDirtyState(false);
                  editor.current?.undoManager.add();
                } catch {
                  /* preserve invalid pending edits */
                }
              }}
            >
              {__('Apply')}
            </AdminButton>
            <AdminButton
              variant="ghost"
              size="sm"
              data-testid="mixed-body-cancel-html"
              disabled={disabled || replacing.current}
              onClick={handleCancelHtmlEdit}
            >
              {__('Cancel HTML edit')}
            </AdminButton>
          </div>
        </div>
      )}
      {error && (
        <AdminAlert
          tone="error"
          role="alert"
          className="mt-2 flex flex-wrap items-center gap-2 text-xs"
        >
          <span>{error === __('Apply the HTML edit before saving.') ? error : __('The last edit could not be saved. Undo it or restore the last valid content.')}</span>
          <AdminButton
            variant="secondary"
            size="sm"
            onClick={() => editor.current?.undoManager.undo()}
          >
            {__('Undo')}
          </AdminButton>
          <AdminButton
            variant="secondary"
            size="sm"
            onClick={() => {
              setBase(lastEmitted.current);
              setRevision(n => n + 1);
              invalid.current = false;
              setSourceDirtyState(false);
              setSourceToken('');
              setSourceValue('');
              setError('');
              try {
                editorDraftStore.deletePendingRichText(recoveryKey);
              } catch {
                /* optional */
              }
            }}
          >
            {__('Restore last valid content')}
          </AdminButton>
        </AdminAlert>
      )}
      {confirmDialogNode}
    </div>
  );
}
