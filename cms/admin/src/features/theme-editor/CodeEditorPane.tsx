import React, { useMemo, useRef, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import type { TemplateDiagnostic } from '../../api/client.ts';
import type { ThemeEditorFileEntry } from '../../api/themeEditor.ts';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';

interface CodeEditorPaneProps {
  selectedPath: string | null;
  entry: ThemeEditorFileEntry | null;
  content: string;
  dirty: boolean;
  editable: boolean;
  etag: string | null;
  saving: boolean;
  diagnostics: TemplateDiagnostic[];
  conflictLatest: { etag: string; content: string } | null;
  onChange: (next: string) => void;
  onSave: () => void;
  onReloadConflict: () => void;
  onOverwriteConflict: () => void;
}

function offsetForLineCol(text: string, targetLine: number, targetCol: number): number {
  const lines = text.split('\n');
  const rowIdx = Math.max(0, Math.min(lines.length - 1, targetLine - 1));
  let offset = 0;
  for (let i = 0; i < rowIdx; i += 1) {
    offset += lines[i].length + 1;
  }
  const colOffset = Math.max(0, Math.min(lines[rowIdx].length, targetCol - 1));
  return offset + colOffset;
}

export const CodeEditorPane: React.FC<CodeEditorPaneProps> = ({
  selectedPath,
  entry,
  content,
  dirty,
  editable,
  etag,
  saving,
  diagnostics,
  conflictLatest,
  onChange,
  onSave,
  onReloadConflict,
  onOverwriteConflict,
}) => {
  const { __ } = useI18n();
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const gutterRef = useRef<HTMLDivElement | null>(null);
  const [cursor, setCursor] = useState<{ line: number; col: number }>({ line: 1, col: 1 });

  const lineCount = useMemo(() => Math.max(1, content.split('\n').length), [content]);
  const errorLines = useMemo(() => {
    const set = new Set<number>();
    for (const d of diagnostics) {
      if (typeof d.line === 'number' && d.line > 0) set.add(d.line);
    }
    return set;
  }, [diagnostics]);

  const updateCursor = () => {
    const el = textareaRef.current;
    if (!el) return;
    const before = el.value.slice(0, el.selectionStart ?? 0);
    const parts = before.split('\n');
    setCursor({ line: parts.length, col: (parts.at(-1)?.length ?? 0) + 1 });
  };

  const syncGutterScroll = () => {
    if (textareaRef.current && gutterRef.current) {
      gutterRef.current.scrollTop = textareaRef.current.scrollTop;
    }
  };

  const jumpToLineCol = (line: number, col: number) => {
    const el = textareaRef.current;
    if (!el) return;
    const pos = offsetForLineCol(el.value, line, col);
    el.focus();
    el.setSelectionRange(pos, pos);
    const lineHeight = 20;
    const targetTop = Math.max(0, (line - 4) * lineHeight);
    el.scrollTop = targetTop;
    if (gutterRef.current) gutterRef.current.scrollTop = targetTop;
    setCursor({ line, col });
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') {
      e.preventDefault();
      if (editable && dirty && !saving) onSave();
      return;
    }
    if (e.key === 'Tab' && editable) {
      e.preventDefault();
      const el = e.currentTarget;
      const start = el.selectionStart ?? 0;
      const end = el.selectionEnd ?? start;
      const val = el.value;
      if (start === end && !e.shiftKey) {
        const next = `${val.slice(0, start)}  ${val.slice(end)}`;
        onChange(next);
        requestAnimationFrame(() => el.setSelectionRange(start + 2, start + 2));
        return;
      }
      const lineStart = val.lastIndexOf('\n', Math.max(0, start - 1)) + 1;
      const block = val.slice(lineStart, end);
      const lines = block.split('\n');
      const adjusted = e.shiftKey
        ? lines.map(l => (l.startsWith('  ') ? l.slice(2) : l.startsWith('\t') ? l.slice(1) : l))
        : lines.map(l => `  ${l}`);
      const nextBlock = adjusted.join('\n');
      const next = `${val.slice(0, lineStart)}${nextBlock}${val.slice(end)}`;
      onChange(next);
      const delta = nextBlock.length - block.length;
      requestAnimationFrame(() => el.setSelectionRange(start, Math.max(start, end + delta)));
    }
  };

  if (!selectedPath) {
    return (
      <div className="flex min-h-[24rem] flex-1 items-center justify-center rounded-xl border border-dashed border-zinc-300 bg-zinc-50/40 p-6 text-sm text-zinc-500">
        {__('Select a file from the tree to inspect or edit.')}
      </div>
    );
  }

  if (entry?.binary) {
    const isImage = /\.(png|jpe?g|webp|gif|ico|avif)$/i.test(entry.path);
    return (
      <div className="flex flex-1 flex-col gap-4 rounded-xl border border-zinc-200 bg-zinc-50/40 p-5" data-testid="theme-editor-binary-preview">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-200 pb-3">
          <div className="flex items-center gap-2">
            <span className="font-mono text-sm font-semibold text-zinc-900">{entry.path}</span>
            <AdminBadge tone="neutral">{__('Binary asset (Read-only)')}</AdminBadge>
          </div>
          <span className="font-mono text-xs text-zinc-500">{entry.size} B</span>
        </div>
        {entry.preview_url && isImage && (
          <div className="rounded-md border border-zinc-200 bg-zinc-50 p-4">
            <img src={entry.preview_url} alt={entry.path} className="max-h-80 max-w-full rounded object-contain" />
          </div>
        )}
        {entry.preview_url && (
          <p className="break-all font-mono text-xs text-zinc-600">
            {__('Public URL: {{url}}', { url: entry.preview_url })}
          </p>
        )}
      </div>
    );
  }

  const byteSize = new Blob([content]).size;

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-3">
      {conflictLatest && (
        <AdminAlert tone="warning" data-testid="theme-editor-conflict-banner">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span>{__('This file changed on disk since you opened it (412 ETag mismatch).')}</span>
            <div className="flex gap-2">
              <AdminButton size="sm" variant="secondary" onClick={onReloadConflict}>
                {__('Reload from Disk')}
              </AdminButton>
              <AdminButton size="sm" variant="danger" onClick={onOverwriteConflict}>
                {__('Overwrite with latest ETag')}
              </AdminButton>
            </div>
          </div>
        </AdminAlert>
      )}

      <div className="flex flex-col overflow-hidden rounded-xl border border-zinc-200 bg-white transition-colors focus-within:border-od-accent focus-within:ring-1 focus-within:ring-od-accent lg:h-[34rem]">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-200 bg-zinc-50 px-3 py-1.5 text-xs text-zinc-600" data-testid="theme-editor-status-bar">
          <div className="flex flex-wrap items-center gap-2">
            <span className="font-mono font-medium text-zinc-900">{selectedPath}</span>
            {dirty && <AdminBadge tone="warning">{__('Unsaved')}</AdminBadge>}
            {!editable && <AdminBadge tone="neutral">{__('Read-only')}</AdminBadge>}
          </div>
          <div className="flex flex-wrap items-center gap-2 font-mono text-[11px] text-zinc-500">
            <span>{__('Ln {{line}}, Col {{col}}', { line: cursor.line, col: cursor.col })}</span>
            <span aria-hidden="true">·</span>
            <span>{byteSize} B</span>
            {etag && <><span aria-hidden="true">·</span><span title={etag}>{etag.slice(0, 14)}…</span></>}
          </div>
        </div>

        <div className="flex h-[26rem] bg-white font-mono text-[13px] leading-[20px] lg:min-h-0 lg:flex-1">
          <div
            ref={gutterRef}
            aria-hidden="true"
            className="w-12 shrink-0 select-none overflow-hidden border-r border-zinc-200 bg-zinc-50 py-2 pb-6 text-right text-xs text-zinc-400"
          >
            {Array.from({ length: lineCount }, (_, i) => {
              const ln = i + 1;
              const hasErr = errorLines.has(ln);
              return (
                <div
                  key={ln}
                  className={`h-[20px] px-2 leading-[20px] ${
                    hasErr ? 'bg-rose-100 font-semibold text-rose-700' : ''
                  }`}
                >
                  {ln}
                </div>
              );
            })}
          </div>
          <textarea
            ref={textareaRef}
            wrap="off"
            spellCheck={false}
            readOnly={!editable || saving}
            value={content}
            onChange={e => onChange(e.target.value)}
            onScroll={syncGutterScroll}
            onKeyDown={handleKeyDown}
            onClick={updateCursor}
            onKeyUp={updateCursor}
            onSelect={updateCursor}
            aria-label={selectedPath}
            data-testid="theme-editor-textarea"
            className="min-w-0 flex-1 resize-none overflow-x-auto whitespace-pre border-0 bg-white px-3 py-2 pb-6 font-mono text-[13px] leading-[20px] text-zinc-900 focus:outline-none"
          />
        </div>
      </div>

      {diagnostics.length > 0 && (
        <div className="space-y-2 rounded-xl border border-rose-200 bg-rose-50/70 p-3" data-testid="theme-editor-diagnostics">
          <div className="text-xs font-semibold text-rose-800">
            {__('Validation diagnostics ({{count}})', { count: diagnostics.length })}
          </div>
          <ul className="list-none space-y-2 pl-0">
            {diagnostics.map((d, idx) => (
              <li key={`${d.code}-${idx}`}>
                <button
                  type="button"
                  onClick={() => jumpToLineCol(d.line ?? 1, d.column ?? 1)}
                  className="w-full rounded-md border border-rose-200 bg-white p-2 text-left text-xs hover:border-rose-400 focus-visible:outline-2 focus-visible:outline-od-accent"
                  data-testid={`theme-diagnostic-${idx}`}
                >
                  <div className="font-mono font-semibold text-rose-800">
                    {d.file ?? selectedPath}:{d.line ?? 1}:{d.column ?? 1} — {d.code}
                  </div>
                  <div className="mt-0.5 text-zinc-800">{d.message}</div>
                  {d.snippet && (
                    <pre className="mt-1 overflow-x-auto rounded bg-zinc-100 px-2 py-1 font-mono text-[11px] text-zinc-700">
                      {d.snippet}
                    </pre>
                  )}
                  {d.hint && <div className="mt-1 text-[11px] text-zinc-600">{d.hint}</div>}
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
};
