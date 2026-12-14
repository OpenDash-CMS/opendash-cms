import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useCallback, useEffect, useRef, useState } from 'react';
import { useI18n } from '../../i18n/index.tsx';
import { ApiClientError, type TemplateDiagnostic } from '../../api/client.ts';
import { getThemes, type ThemeRevisionSummary } from '../../api/themes.ts';
import {
  deleteThemeFile,
  listThemeFiles,
  readThemeFile,
  reloadThemeFromDisk,
  saveThemeFile,
  type ThemeEditorFileEntry,
} from '../../api/themeEditor.ts';
import { AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';
import { CodeEditorPane } from './CodeEditorPane.tsx';
import { buildPresetFiles } from './presets.ts';
import { ThemeEditorAlerts } from './ThemeEditorAlerts.tsx';
import { ThemeFileTree, type NewFilePreset } from './ThemeFileTree.tsx';

interface ThemeCodeEditorPageProps {
  themeId?: string;
  csrfToken: string | null;
  devTheme: string | null;
  themeRevision: number;
  onNavigateHash: (hash: string) => void;
  onDirtyChange: (dirty: boolean) => void;
  onApiError: (err: unknown, fallback: string) => void;
  onThemeChanged: () => void;
}

export const ThemeCodeEditorPage: React.FC<ThemeCodeEditorPageProps> = ({
  themeId,
  csrfToken,
  devTheme,
  themeRevision,
  onNavigateHash,
  onDirtyChange,
  onApiError,
  onThemeChanged,
}) => {
  const { __ } = useI18n();
  const [themes, setThemes] = useState<ThemeRevisionSummary[]>([]);
  const [selectedThemeId, setSelectedThemeId] = useState<string>(themeId ?? '');
  const [files, setFiles] = useState<ThemeEditorFileEntry[]>([]);
  const [editableTheme, setEditableTheme] = useState(true);
  const [readonlyReason, setReadonlyReason] = useState<string | null>(null);
  const [isActiveTheme, setIsActiveTheme] = useState(false);

  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  const [savedContent, setSavedContent] = useState('');
  const [draftContent, setDraftContent] = useState('');
  const [etag, setEtag] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [reloading, setReloading] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [confirmDeleteOpen, setConfirmDeleteOpen] = useState(false);
  const [pendingAction, setPendingAction] = useState<{ label: string; run: () => void } | null>(null);

  const [notice, setNotice] = useState('');
  const [warnings, setWarnings] = useState<string[]>([]);
  const [errorMsg, setErrorMsg] = useState('');
  const [diagnostics, setDiagnostics] = useState<TemplateDiagnostic[]>([]);
  const [conflictLatest, setConflictLatest] = useState<{ etag: string; content: string } | null>(null);

  const selectedEntry = files.find(f => f.path === selectedPath) ?? null;
  const dirty = Boolean(selectedEntry && !selectedEntry.binary && draftContent !== savedContent);

  const onApiErrorRef = useRef(onApiError);
  const tRef = useRef(__);
  onApiErrorRef.current = onApiError;
  tRef.current = __;

  const reportError = useCallback((err: unknown, fallback: string): ApiClientError | null => {
    if (err instanceof ApiClientError) {
      setErrorMsg(err.message);
      if (err.diagnostics?.length) setDiagnostics(err.diagnostics);
      onApiErrorRef.current(err, fallback);
      return err;
    }
    setErrorMsg(fallback);
    onApiErrorRef.current(err, fallback);
    return null;
  }, []);

  useEffect(() => {
    onDirtyChange(dirty);
    return () => onDirtyChange(false);
  }, [dirty, onDirtyChange]);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const summary = await getThemes();
        if (cancelled) return;
        const folderThemes = summary.revisions.filter(r => r.source_kind === 'folder');
        setThemes(folderThemes);
        const preferred =
          (themeId && folderThemes.some(r => r.theme_id === themeId) ? themeId : null) ??
          (themeId || null) ??
          summary.selection.theme_id ??
          folderThemes[0]?.theme_id ??
          '';
        setSelectedThemeId(preferred);
        if (!preferred) setLoading(false);
      } catch (err) {
        if (!cancelled) {
          setLoading(false);
          onApiErrorRef.current(err, tRef.current('Could not load themes.'));
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [themeId, themeRevision]);

  const openFile = useCallback(async (tid: string, path: string, knownEntry?: ThemeEditorFileEntry) => {
    setErrorMsg('');
    setDiagnostics([]);
    setConflictLatest(null);
    if (knownEntry?.binary) {
      setSelectedPath(path);
      setSavedContent('');
      setDraftContent('');
      setEtag(knownEntry.etag);
      return;
    }
    const resp = await readThemeFile(tid, path);
    setSelectedPath(resp.path);
    setSavedContent(resp.content);
    setDraftContent(resp.content);
    setEtag(resp.etag);
  }, []);

  const loadThemeTree = useCallback(async (tid: string, preferredFile?: string) => {
    if (!tid) return;
    setLoading(true);
    setErrorMsg('');
    setDiagnostics([]);
    setConflictLatest(null);
    try {
      const list = await listThemeFiles(tid);
      setFiles(list.files);
      setEditableTheme(list.editable);
      setReadonlyReason(list.readonly_reason);
      setIsActiveTheme(list.is_active);
      const target =
        (preferredFile && list.files.find(f => f.path === preferredFile)) ??
        list.files.find(f => f.path === 'theme.json') ??
        list.files.find(f => f.editable && !f.binary) ??
        list.files[0];
      if (target) {
        await openFile(tid, target.path, target);
      } else {
        setSelectedPath(null);
        setSavedContent('');
        setDraftContent('');
        setEtag(null);
      }
    } catch (err) {
      reportError(err, tRef.current('Could not load theme files.'));
    } finally {
      setLoading(false);
    }
  }, [openFile, reportError]);

  useEffect(() => {
    if (selectedThemeId) void loadThemeTree(selectedThemeId);
  }, [selectedThemeId, loadThemeTree]);

  const guardDirty = (action: () => void) => {
    if (!dirty) {
      action();
      return;
    }
    setPendingAction({
      label: __('Discard unsaved changes in the current file and continue?'),
      run: action,
    });
  };

  const handleSave = async (overrideEtag?: string) => {
    if (!selectedThemeId || !selectedPath || !csrfToken || saving) return;
    setSaving(true);
    setErrorMsg('');
    setNotice('');
    setWarnings([]);
    setDiagnostics([]);
    try {
      const res = await saveThemeFile(selectedThemeId, selectedPath, draftContent, csrfToken, {
        ifMatch: overrideEtag ?? etag ?? undefined,
      });
      setSavedContent(draftContent);
      setEtag(res.etag);
      setConflictLatest(null);
      setWarnings(res.display_warnings ?? res.warnings);
      setNotice(__('Saved {{path}}.', { path: res.path }));
      const list = await listThemeFiles(selectedThemeId);
      setFiles(list.files);
      onThemeChanged();
    } catch (err) {
      const apiErr = reportError(err, __('Could not save theme file.'));
      if (apiErr?.status === 412 && selectedPath) {
        try {
          const latest = await readThemeFile(selectedThemeId, selectedPath);
          setConflictLatest({ etag: latest.etag, content: latest.content });
        } catch { /* ignore */ }
      }
    } finally {
      setSaving(false);
    }
  };

  const handleCreatePreset = async (preset: NewFilePreset, slug: string) => {
    if (!selectedThemeId || !csrfToken) return;
    const toCreate = buildPresetFiles(preset, slug, selectedThemeId);
    let lastWarnings: string[] = [];
    for (const item of toCreate) {
      const res = await saveThemeFile(selectedThemeId, item.path, item.content, csrfToken, {
        ifNoneMatch: '*',
      });
      lastWarnings = res.display_warnings ?? res.warnings;
    }
    setNotice(__('Created {{path}}.', { path: toCreate[0].path }));
    setWarnings(lastWarnings);
    await loadThemeTree(selectedThemeId, toCreate[toCreate.length - 1].path);
    onThemeChanged();
  };

  const handleConfirmDelete = async () => {
    if (!selectedThemeId || !selectedPath || !etag || !csrfToken || deleting) return;
    setDeleting(true);
    setErrorMsg('');
    setDiagnostics([]);
    try {
      await deleteThemeFile(selectedThemeId, selectedPath, etag, csrfToken);
      setConfirmDeleteOpen(false);
      setNotice(__('Deleted {{path}}.', { path: selectedPath }));
      await loadThemeTree(selectedThemeId, 'theme.json');
      onThemeChanged();
    } catch (err) {
      setConfirmDeleteOpen(false);
      reportError(err, __('Could not delete theme file.'));
    } finally {
      setDeleting(false);
    }
  };

  const handleReloadDisk = async () => {
    if (!selectedThemeId || !csrfToken || reloading) return;
    setReloading(true);
    setErrorMsg('');
    setNotice('');
    setDiagnostics([]);
    try {
      const res = await reloadThemeFromDisk(selectedThemeId, csrfToken);
      setNotice(__('Reloaded theme {{theme}} ({{version}}).', { theme: res.theme_id, version: res.version }));
      setWarnings(res.display_warnings ?? res.warnings);
      await loadThemeTree(selectedThemeId, selectedPath ?? undefined);
      onThemeChanged();
    } catch (err) {
      reportError(err, __('Could not reload theme from disk.'));
    } finally {
      setReloading(false);
    }
  };

  const legacy = selectedPath?.startsWith('templates/commerce/') && selectedPath.endsWith('.json');
  const slug = selectedPath?.split('/').pop()?.replace(/\.json$/, '');
  const route = slug === 'order-lookup' ? 'orders/lookup' : slug === 'account-orders' ? 'account/orders'
    : slug === 'download-claim' ? 'downloads/claim' : slug;
  const canWriteFile = Boolean(!legacy && editableTheme && csrfToken && selectedEntry?.editable && !selectedEntry.binary);
  const canDeleteFile = Boolean(!legacy && editableTheme && csrfToken && selectedPath && selectedPath !== 'theme.json');

  return (
    <section className="min-w-0 space-y-5" data-testid="theme-code-editor-page">
      <header>
        <h2 className="text-2xl font-bold tracking-tight text-zinc-950">{__('Theme code editor')}</h2>
      </header>
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 pb-3">
        <div className="flex flex-wrap items-center gap-2.5">
          {themes.length > 0 && (
            <select
              aria-label={__('Select theme')}
              value={selectedThemeId}
              data-testid="theme-editor-theme-select"
              onChange={e => {
                const nextId = e.target.value;
                guardDirty(() => onNavigateHash(`#/appearance/themes/editor/${encodeURIComponent(nextId)}`));
              }}
              className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent sm:w-auto sm:min-w-[220px]"
            >
              {themes.map(t => (
                <option key={t.theme_id} value={t.theme_id}>
                  {metadataLabel(t, 'name', t.name)} ({t.theme_id})
                </option>
              ))}
            </select>
          )}
          {isActiveTheme && <AdminBadge tone="success">{__('Active')}</AdminBadge>}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <AdminButton variant="secondary" size="sm" onClick={() => guardDirty(() => onNavigateHash('#/appearance/themes'))}>
            {__('Back to Themes')}
          </AdminButton>
          <AdminButton variant="secondary" size="sm" loading={reloading} disabled={!editableTheme || !csrfToken || saving} onClick={() => guardDirty(() => void handleReloadDisk())} data-testid="theme-editor-reload-btn">
            {__('Reload from Disk')}
          </AdminButton>
          <AdminButton variant="danger" size="sm" disabled={!canDeleteFile || saving || deleting} onClick={() => setConfirmDeleteOpen(true)} data-testid="theme-editor-delete-btn">
            {__('Delete')}
          </AdminButton>
          <AdminButton variant="primary" size="sm" loading={saving} disabled={!canWriteFile || !dirty} onClick={() => void handleSave()} data-testid="theme-editor-save-btn">
            {__('Save')}
          </AdminButton>
        </div>
      </div>

      <ThemeEditorAlerts
        readonlyReason={readonlyReason}
        devTheme={devTheme}
        selectedThemeId={selectedThemeId}
        errorMsg={errorMsg}
        notice={notice}
        warnings={warnings}
        __={__}
      />

      {legacy && <p role="note" className="text-sm text-zinc-600">
        <code>/{route}</code> — {__('Legacy store layout. This read-only file takes precedence over HTML. Back up the theme and remove the JSON from a working copy to test the HTML or default page.')}
      </p>}
      {!selectedThemeId && !loading ? (
        <div className="rounded-xl border border-dashed border-zinc-300 bg-zinc-50/40 p-8 text-center text-sm text-zinc-600">
          {__('No folder themes found on disk.')}
        </div>
      ) : (
        <div className="flex flex-col gap-4 lg:flex-row">
          <ThemeFileTree
            files={files}
            selectedPath={selectedPath}
            dirtyPath={dirty ? selectedPath : null}
            writable={editableTheme && Boolean(csrfToken)}
            busy={loading || saving || deleting || reloading}
            onSelectFile={path => {
              const entry = files.find(f => f.path === path);
              guardDirty(() => void openFile(selectedThemeId, path, entry));
            }}
            onCreatePreset={handleCreatePreset}
          />
          <CodeEditorPane
            selectedPath={selectedPath}
            entry={selectedEntry}
            content={draftContent}
            dirty={dirty}
            editable={canWriteFile}
            etag={etag}
            saving={saving}
            diagnostics={diagnostics}
            conflictLatest={conflictLatest}
            onChange={setDraftContent}
            onSave={() => void handleSave()}
            onReloadConflict={() => {
              if (conflictLatest) {
                setSavedContent(conflictLatest.content);
                setDraftContent(conflictLatest.content);
                setEtag(conflictLatest.etag);
                setConflictLatest(null);
                setErrorMsg('');
              }
            }}
            onOverwriteConflict={() => {
              if (conflictLatest) void handleSave(conflictLatest.etag);
            }}
          />
        </div>
      )}

      <ConfirmDialog
        open={confirmDeleteOpen}
        title={__('Delete theme file')}
        description={__('Delete {{path}} from disk? This cannot be undone.', { path: selectedPath ?? '' })}
        confirmLabel={__('Delete')}
        tone="danger"
        busy={deleting}
        testId="theme-editor-confirm-delete"
        onCancel={() => setConfirmDeleteOpen(false)}
        onConfirm={() => void handleConfirmDelete()}
      />
      <ConfirmDialog
        open={pendingAction !== null}
        title={__('Unsaved changes')}
        description={pendingAction?.label ?? ''}
        confirmLabel={__('Discard & continue')}
        tone="danger"
        onCancel={() => setPendingAction(null)}
        onConfirm={() => {
          const run = pendingAction?.run;
          setPendingAction(null);
          run?.();
        }}
      />
    </section>
  );
};
